# ADR：归档内浏览（archives-as-folders）

- 状态：已接受（实现于 `crates/tuckvyn-app/src/browse.rs`，CLI `browse`/`cat`）
- 关联：task-29；契约由 Lead 定义，GUI 依赖
- 范围：只涉及 `tuckvyn-app` 的浏览层、`tuckvyn-cli` 的两个命令；核心格式层、安全管道、GUI 不在本 ADR 的修改范围

## 1. 背景与目标

用户希望把归档当成一个只读的文件夹树来浏览：先看根目录，再一层层进入子目录，并且能按需读取单个条目（供预览使用），必要时再把单个条目落盘。需要覆盖的格式是 ZIP（store/deflate/zstd、ZIP64）、7z（LZMA2、AES-256）、TAR、TAR.GZ 与 GZ 单条；加密归档允许在打开时提供密码。

关键约束是**既不能为了浏览把所有内容解压到内存，也不能另起一套写盘逻辑**：抽取必须复用既有的安全管道（路径校验、配额、staging、原子提交、链接策略），浏览层只负责“把归档解释成树”和“决定读多少”。

非目标：归档内编辑、写入新条目、增量刷新、缩略图解码。

## 2. 决策摘要

1. 在 `tuckvyn-app` 新增只读 VFS 层（`browse` 模块），**不改变** `tuckvyn-core` 的 trait；core 只补了一个 `Result<T>` 别名。
2. 打开归档时一次性枚举全部条目（格式层已有的 `iter_entries`），在内存中合成目录树、建立索引：`list_dir` 是纯内存操作，稳定且 O(children)。
3. 条目内容**按需**读取：ZIP/7z/TAR 通过 `ArchiveReader::open_entry` 重新定位并流式解码；GZ（流式单条）是一次性流。
4. `read_entry` 有硬上限（默认 256 MiB），先看声明大小、再在读取过程中逐块校验，超出即返回可恢复错误，会话继续可用。
5. `extract_entry`/`extract_all` 一律走 `tuckvyn-security` 的 `ExtractSession`；浏览层从不自己拼路径、不自己建文件。
6. CLI 增加 `browse` 与 `cat`；`cat` 默认写文件而不是终端，避免二进制污染。

## 3. 虚拟路径模型

- 归档内路径是 **POSIX 风格、无前导/尾随斜杠、以 `/` 分隔** 的字符串；根目录用 `""` 或 `"/"` 表示。
- `normalize_path` 负责入口归一化：`\` 转 `/`；丢弃空段与 `.` 段；`..` 弹栈并在根处夹紧（不能越过根）；结果无首尾斜杠，空串即根。
- 尾随斜杠（`docs/`）、绝对式内部路径（`/docs`）、重复斜杠（`docs//a`）都映射到同一个节点。
- 归一化把 `..` 夹紧在归档根，**不表示**“拒绝”：路径穿越的拒绝发生在抽取阶段（见第 7 节），浏览只是把它们当成根下的相对节点，绝不越过归档边界。
- 只接受完整路径查找（`entry`/`list_dir` 的入参是虚拟路径）；`ArchiveEntry.path` 一律是归一化后的形式，调用方不需要再自己清理。

## 4. 目录合成与排序

归档不保证包含目录项（很多 ZIP 与 tar 打包工具都不写目录条目），因此展示前必须合成：

- 对每个归一化后的条目路径，逐个向上补齐父目录；缺失的父目录合成为 `is_dir: true`、`size/packed_size/modified` 为 `None`、`encrypted: false` 的节点。
- 同路径去重：第一次出现的条目获胜；如果同一路径既有文件条目又有目录条目，**目录语义获胜**（一个被当作目录使用的路径绝不能同时作为文件被读出来）。
- 空目录：归档里只有目录项、没有孩子的路径照样出现，`list_dir` 返回空列表，不是错误。
- 排序稳定：目录在前、文件在后；同类型按 `to_lowercase()` 的路径次序，大小写不完全相同的再按原始字节次序打破平局。不依赖枚举顺序，也不依赖文件系统排序。
- Unicode：路径按 UTF-8 字符串处理，不做 NFC/NFD 归一化（归一会改变 ZIP 中同名字节，破坏保真）；不可见/控制字符只在展示层（CLI `printable`）转义。

## 5. 公共 API 契约

签名与 Lead 定义一致（`tuckvyn-app` 根导出）：

```rust
pub struct ArchiveEntry {
    pub path: String,
    pub is_dir: bool,
    pub size: Option<u64>,
    pub packed_size: Option<u64>,
    pub modified: Option<i64>, // 秒（TimeStamp.secs）
    pub encrypted: bool,
}

pub const MAX_READ_ENTRY_BYTES: u64 = 256 * 1024 * 1024;

pub fn browse_open(archive: &Path, password: Option<&str>) -> tuckvyn_core::Result<ArchiveSession>;
// 增补（不替代）：给已持有 SecretBytes 的调用方（CLI/GUI），避免明文转 &str
pub fn browse_open_with_secret(archive: &Path, password: Option<&SecretBytes>) -> tuckvyn_core::Result<ArchiveSession>;

impl ArchiveSession {
    pub fn archive(&self) -> &Path;
    pub fn format(&self) -> FormatId;
    pub fn entries(&self) -> &[ArchiveEntry];
    pub fn entry(&self, path: &str) -> Option<&ArchiveEntry>;      // 无错误版本
    pub fn list_dir(&self, dir: &str) -> Vec<ArchiveEntry>;        // 未知路径 -> 空表
    pub fn try_list_dir(&self, dir: &str) -> tuckvyn_core::Result<Vec<ArchiveEntry>>; // 显式错误
    pub fn read_entry(&self, path: &str, limit: u64) -> tuckvyn_core::Result<Vec<u8>>;
    pub fn extract_entry(&self, path: &str, dest: &Path) -> tuckvyn_core::Result<()>;
    pub fn extract_all(&self, dest: &Path) -> tuckvyn_core::Result<ExtractSummary>;
}

pub struct ExtractSummary {
    pub entries_written: usize,
    pub entries_failed: usize,
    pub entries_skipped: usize,
    pub bytes_written: u64,
    pub warnings: Vec<String>,
}
```

增补项（允许，不破坏契约）：`try_list_dir`、`entry`、`archive`、`format`、`extract_entry_with`/`extract_all_with`（`CancelToken` + 进度回调）。`ArchiveSession` 是 `Send + Sync`（内部 `Mutex<Box<dyn ArchiveReader>>`），GUI 可以放在任意线程池里。

`browse_open` 的错误语义：

- 格式不支持 → `UnsupportedFormat`（`E_UNSUPPORTED_FORMAT`）
- 文件损坏/截断 → `CorruptArchive`（`E_CORRUPT_*`）
- 声明加密但没给密码 → `PasswordRequired`（`E_PASSWORD_REQUIRED`）
- 给了密码但校验失败 → `WrongPassword`（`E_WRONG_PASSWORD`）

密码校验在打开时**尽力提前**：从条目表里挑一个最小的加密文件条目（≤ 64 KiB，`PASSWORD_PROBE_LIMIT`），完整读一遍。这样错误密码在 `browse_open` 就失败，而不是等到第一次 `read_entry`。找不到可探测的小条目时保持惰性（密码错误会推迟到实际读取时报出），因为 7z 的 solid 块可能很大，打开时强行解码会违背“打开要快”的目标。

## 6. 读取策略：随机访问 vs 流式

| 形式 | 枚举 | 条目读取 | 定位方式 |
| --- | --- | --- | --- |
| ZIP | central directory | `open_entry` 流式解压 | 按条目偏移/压缩流，天然随机访问 |
| 7z | 头部的 file/folder 表 | `open_entry` 按需解出 solid block | 需要时解码所属块；解出的块不跨会话缓存 |
| TAR / TAR.GZ | 顺序扫描头部，一次性缓存到内存树 | `open_entry` 重新扫描/按偏移定位（压缩变体从头解压） | 目录信息来自扫描 |
| GZ 单条 | 合成一个条目 | 从头流式解压 | 只能顺序读，不能 seek |

原则：

- **打开只做枚举，不做全量解压**。TAR 的顺序扫描成本低；ZIP 只读目录区；7z 只读头部。
- 7z 的 solid block：读取单个条目需要解码它所在的块。实现由 `tuckvyn-format-sevenz` 的 `open_entry` 负责（必要时解到临时缓冲/内存，并受该格式自身的预算约束）；浏览层不缓存解码结果，连续读多个同块条目会重复解码，这是有意的取舍（浏览场景读得少，缓存整个块会让峰值内存不可控）。
- GZ、以及未来的“纯流式无索引”格式：条目 `size` 为 `None`，`read_entry` 靠上限截断，`extract_entry` 流式落盘后才知道大小。
- `read_entry` 的实际上限是 `min(limit, MAX_READ_ENTRY_BYTES)`：
  1. 声明大小 > 上限：**在解压任何数据之前**返回 `LimitExceeded`（`E_LIMIT_EXCEEDED`），会话保持可用；
  2. 声明大小缺失或偏小：边读边计数，一旦超过上限就丢弃已读内容并返回 `LimitExceeded`（防止“声明 1 KB、实际 4 GB”的压缩炸弹式条目）；
  3. 其他流错误按 `classify_stream_error` 映射为 `WrongPassword`/`corrupt`/`Io`，同样不破坏会话。
- 浏览层读取分块（64 KiB），不把整条内容额外复制到第二个缓冲：`read_entry` 的 `Vec` 是唯一的目的地。

**为什么 `read_entry` 返回 `Vec<u8>` 而不是 `Read`**：契约如此，且调用方（GUI 预览）需要一次性拿到有上限的字节；真正的“大条目”应当走 `extract_entry`（流式、有配额、原子提交）。这条边界写进文档，避免下载/预览路径把大文件读进内存。

## 7. 抽取：复用安全管道

浏览层**不实现**任何路径校验或写入逻辑：

- `extract_entry(path, dest)`：`dest` 是目标根目录；条目按它在归档里的完整虚拟路径重建（`dest/<entry.path>`）。内部创建 `ExtractSession::new(dest, ExtractPolicy::default())`，把 `open_entry` 得到的流交给 `session.extract_entry(...)`。
- `extract_all(dest)`：直接调用 `engine::extract_archive`（与 `tuckvyn extract` 完全同一条路径），`ConflictPolicy::Fail`，不覆盖已存在文件；被安全策略拒绝的条目计入 `entries_skipped`，读取/提交失败的计入 `entries_failed`，都出现在 `warnings` 里。
- 目录条目与合成目录：目录通过空 reader 走同一管道，交给 `tuckvyn-security` 创建目录（因此目录名同样受校验、深度上限和配额约束）。
- 符号链接/硬链接/特殊条目：路由到管道让它执行链接策略（默认拒绝），结果作为 `Security(LinkNotAllowed)` 等错误浮出，而不是被浏览层静默忽略。
- **恶意条目名**（`../evil.txt`、`C:\evil`、`a/b/../../x`、设备名、ADS、控制字符）在 `extract_entry`/`extract_all` 处失败：`ArchiveError::Security(...)`，磁盘上不产生任何文件。浏览（`list_dir`/`read_entry`）不会因此崩溃，因为名称在 VFS 里只是字符串。
- 取消：`extract_*_with` 接受 `CancelToken`；取消在流式复制过程中被检查，取消后 `extract_entry` 不落最终文件（staging 由安全管道清理），批量抽取可能已提交部分条目，`ExtractSummary` 如实报告。
- 错误码还原：安全管道内部把失败记录为稳定的 `E_*` 字符串；`extract_entry` 用 `archive_error_for_code` 把它还原成具体的 `ArchiveError` 变体，调用方拿到的错误类型与直接调用管道一致（CLI 因此能打印同一个 `E_*` 前缀）。

## 8. 格式边界

- **ZIP**（含 ZIP64、store/deflate/zstd）：`packed_size` 来自 central directory；目录项可能缺失、可能有尾部斜杠，由 VFS 归一化处理；AES 条目在 `encrypted: true`，密码错误/缺失在打开或读取时精确报错。
- **7z**（LZMA2、AES-256）：只信头部文件表；solid 块按需解码（见第 6 节）；`packed_size` 只在块粒度可得时填充，否则 `None`。
- **TAR / TAR.GZ**：顺序扫描一次得到目录；`.tar.gz` 的压缩层由格式层透明处理；`typ` 处理的链接/设备条目按 `EntryKind` 参与 VFS（显示为文件/目录/链接三类投影），抽取时由安全管道决定是否允许。
- **GZ 单条**：只有一个合成条目，名字取 gzip 头里的原始文件名，缺失时用归档文件名去扩展名；`size` 为 `None`；不可 `list_dir` 出多个子项（除根外没有目录）。
- 未支持格式：`browse_open` 直接 `UnsupportedFormat`，不尝试“猜目录”。

## 9. CLI

```text
tuckvyn browse <ARCHIVE> [--path <DIR>] [--json] [<password 选项>]
tuckvyn cat   <ARCHIVE> <ENTRY> [-o|--output <FILE>] [--limit <BYTES>] [--overwrite] [<password 选项>]
```

- `browse`：列 `--path` 的直接子项（默认 `/`）。文本模式为 `TYPE SIZE PACKED MODIFIED ENCRYPTED NAME`；`--json` 输出 `{"archive","format","path","entries":[{path,is_dir,size,packed_size,modified,encrypted}]}`。未知路径/文件路径 → `E_IO`。
- `cat`：读取单个条目。默认写到当前目录下**条目自己的文件名**（避免终端二进制污染），`-o` 指定路径，`-o -` 才输出到 stdout。目标已存在且没有 `--overwrite` → `E_CONFLICT`；超限 → `E_LIMIT_*`；条目不存在或是目录 → `E_IO`。`--limit` 默认 64 MiB（上限 256 MiB）。
- 复用现有 CLI 约定：错误统一经 `CliFailure::from_archive` 打印 `error [E_*]: ...`，退出码 0/1/3 不变；密码解析顺序保持 `--password` → `--password-stdin` → `TUCKVYN_PASSWORD`（旧 `TUCKUYN_PASSWORD` 作为 deprecated 别名，仅在新名未设或为空时回退）。

## 10. 安全与 DoS 边界

- 枚举阶段的内存与条目数量由格式层的既有上限约束；VFS 只按条目数线性增长（`path + 元数据`），不做内容缓存。
- 路径归一化在 **VFS 层**只是展示规则，不代替安全校验；是否可写盘完全由安全管道决定（`sanitize_entry_path_with_depth`、设备名/ADS/控制字符/深度/配额）。
- `..` 在 VFS 中被夹紧，所以 `browse --path ../..` 只会落在根，不会逃出归档；这可能让“看起来穿越”的路径返回根内容，属于展示语义，文档已说明。
- `read_entry` 的上限同时约束声明大小与实际字节；7z solid 块的解码内存由格式层自身预算控制，浏览层不额外放大。

## 11. 备选方案与未采用原因

- **每次 `list_dir` 重新扫描归档**：实现简单，但 TAR.GZ 会反复解压、7z 反复读头，交互延迟不可接受；改为打开时枚举一次。
- **`read_entry` 返回流/trait object**：更省内存，但契约要求 `Vec<u8>`，且 GUI 预览需要一次性字节；大文件用 `extract_entry` 表达。
- **浏览层自己校验路径再调用 `std::fs`**：重复实现且容易漏（设备名、ADS、符号链接竞态）；明确禁止，全部交给 `tuckvyn-security`。
- **把解码结果缓存到磁盘再浏览**：等价于“解压到临时目录”，引入清理与配额问题；浏览只需要元数据时没必要。

## 12. 测试覆盖（`crates/tuckvyn-app/src/browse.rs` 的 `mod tests` 与 `tuckvyn-cli` 单测）

- 根目录与子目录列目录、尾部斜杠、绝对式内部路径、目录项缺失时的隐式目录合成
- Unicode 文件名（读写往返）
- 空目录可列出（返回空表而非错误）
- 损坏归档、截断归档在 `browse_open` 失败
- 加密归档：缺密码 `E_PASSWORD_REQUIRED`、错误密码 `E_WRONG_PASSWORD`
- `read_entry` 上限：声明超限在读之前失败、流超限失败且会话仍可用
- 恶意条目名（`../` 穿越）在 `extract_entry` 失败且不落盘
- 7z/TAR/TAR.GZ/GZ 的列举与读取
- CLI：`browse`/`cat` 参数解析、根/子目录列表、`cat` 落盘与 `--overwrite`、超限与目录/缺失条目的错误码、损坏归档错误码

## 13. 后续工作

- 7z solid 块级别的读取缓存（按块 LRU，带字节预算），改善同块连续预览的延迟
- 大条目预览走 `extract_entry` + 临时文件 + 区间读取（GUI 侧）
- 归档内搜索（按名称/通配符）建立在已枚举的 VFS 上，属于纯增量
- 若未来引入“流式无索引”格式（如裸 BZ2），沿用 GZ 的“单条 + 未知大小”路径，不扩 API
