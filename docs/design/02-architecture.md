# 02 · 总体架构、数据流与接口模型

- 版本：v1.1（2026-12-30，按设计评审 D-P1-2/3 与 P2 修订）　相关：[00-prd.md](./00-prd.md)｜[01-mvp.md](./01-mvp.md)｜[03-security-and-formats.md](./03-security-and-formats.md)｜[04-tech-selection.md](./04-tech-selection.md)｜[05-roadmap-and-testing.md](./05-roadmap-and-testing.md)
- 本文所有 `trait`/`struct` 为**设计契约与签名级说明，不是实现**；具体字段以任务实现时的 PR 评审为准，但语义不得改变。

---

## 1. 架构原则

1. **引擎与 UI 严格解耦**：`archive-app`（命令、任务、事件、视图模型）不依赖 CPUI；`desktop-cpui` 是唯一依赖 `cpui` 的 crate。UI 只发命令、收事件、渲染。
2. **格式实现是插件化的 trait 实现**：`archive-core` 定义读写与元数据模型；`archive-format-*` 实现之；feature 控制启用与分发。
3. **安全在引擎路径里，不在 UI 里**：任何写盘都经过 `archive-security` 的计划器与写入器；禁用 `zip` 等库的自带 `extract()` 落盘。
4. **纯 CPU、单进程、有界资源**：不做 WebView/Node 运行时；线程数/队列/内存有界；取消与背压是一等公民。
5. **默认最小依赖、可替换边界**：默认构建只用许可宽松的纯 Rust + 1 个 C 后端（标准版 zstd；bzip2 已确认为纯 Rust `libbz2-rs-sys`）；C++ 后端（7-Zip/unrar）一律 opt-in 且不进默认分发。
6. **可测试性优先**：所有业务流程可在无 GUI 的 `archive-app` 层以命令+事件驱动测试。

## 2. Workspace 与 crate 边界

```
rust-workspace (Cargo workspace, edition 2024, rust-version 1.93)
├── crates/archive-core        # 契约：模型、trait、错误码、能力描述；无格式、无 IO 实现、无 UI
├── crates/archive-security    # 路径规范化与包含校验、ExtractPlan、配额、链接策略、临时文件/原子写、名称清洗
├── crates/archive-platform    # OS 抽象：文件系统能力、原子替换、锁、临时目录、可用空间、路径字节↔显示、壳集成 trait（无 GUI 类型）
├── crates/archive-format      # façade：根据探测结果返回具体 Reader/Writer 实现（feature gate）
│   ├── archive-format-zip
│   ├── archive-format-tar     # TAR + 单流包装(gz/bz2/xz/zst/lz4)
│   ├── archive-format-sevenz  # sevenz-rust2
│   ├── archive-format-rar     # rars (默认候选) / unrar (opt-in feature, 不进默认分发) （P1）
│   └── archive-format-stream  # 单流压缩格式的读/解压（gz/bz2/xz/zst）
├── crates/archive-app         # 应用服务：AppService、命令/事件、任务队列、取消/背压、视图模型、设置、密码 broker、预览服务(P1)、诊断
├── crates/archive-cli         # 内部/后续产品 CLI（P0 用于测试与自动化；P2 对外稳定）
├── crates/archive-testkit     # 测试夹具、合成数据生成、恶意样本构建、兼容运行器（仅 dev）
└── apps/desktop-cpui          # 唯一依赖 cpui = "=0.4.3" 与 cpui-desktop：视图、CPUI 适配、主题、i18n、壳集成
```

**依赖方向**（只能向下，禁止反向与环）：

```
apps/desktop-cpui ──► archive-app ──► archive-core
   │                    │  ├────────► archive-security ──► archive-core, archive-platform
   │                    │  ├────────► archive-platform
   │                    │  └────────► archive-format ──► archive-format-*
   │                    └──────────► (事件/命令模型定义在 archive-app, 不依赖 cpui)
   └──► cpui / cpui-desktop (仅此 crate)
archive-cli ──► archive-app (无 GUI)
archive-format-* ──► archive-core (+ archive-security 供只读校验? 否：安全只在校验/计划层；格式层不做安全写盘)
```

- `archive-core` **不得**依赖任何格式 crate、`cpui`、`std::fs` 写入；只含数据模型、trait、错误、能力枚举。
- `archive-security` 不依赖格式 crate；输入是 `EntryMeta` + 目标根 + 策略，输出 `ExtractPlan`/判定。UI 与格式层都不得绕过它。
- `archive-app` 不依赖 `cpui`，`cargo test -p archive-app` 可在 CI 无头运行。
- `desktop-cpui` 不直接调用 `archive-format-*` 或 `zip`/`sevenz-rust2`；只调用 `archive-app`。

### 2.1 能力与 feature 矩阵（与 03 §2、04 §3 一致）

| feature / crate | 默认构建 | pure-rust 档 | 说明 |
|---|---|---|---|
| `format-zip` | ✅ | ✅ | `zip` 9.10.1，`default-features=false` + 显式特性（见 04 §3.1） |
| `format-tar` / `format-stream` | ✅ | ✅ | tar + flate2(miniz/zlib-rs) + lzma-rust2 + lz4_flex |
| `bzip2`（`libbz2-rs-sys`，纯 Rust） | ✅ | ✅ | `zip` 默认特性 `bzip2`→`bzip2/default`→`libbz2-rs-sys`（纯 Rust，许可 bzip2-1.0.6）；**禁用 `bzip2-rs`（→C `bzip2-sys`）**；两档均可读写 bz2 |
| `zstd`（标准构建 C 后端） | ✅ | ❌ | `zstd`/`zstd-sys`；pure-rust 档无 zst（或改用 rust-backend，S-8 后决定） |
| `format-sevenz` | ✅ | ✅ | `sevenz-rust2`（MSRV 1.93） |
| `format-rar-rars` | P1 起默认（过 S-10） | ✅ | `rars` Apache-2.0 |
| `format-rar-unrar` | ❌（永不默认） | ❌ | `unrar`/`unrar-sys`；仅显式启用、不进默认分发、随附 UnRAR 许可 |
| `backend-7z-cpp` | ❌（仅触发条件后评估） | ❌ | 7-Zip C++ 封装（动态库/独立进程），LGPL + unRAR restriction |

> 构建名：`cargo build`（标准，默认开 C zstd；bzip2 已是纯 Rust）与 `cargo build --no-default-features --features pure-rust,...`（纯 Rust 档，无 C zstd；若 S-8 验证 `zstd-rs`/`rust-backend` 可用则可保留 zstd 能力）。CI 需对两档跑依赖审计与许可检查（04 §6）。**"默认构建无 C"不成立**：默认含 zstd C 后端（许可宽松）；bzip2 不在此列。

## 3. 进程与线程模型

**单进程**（P0–P2）。不设后台守护进程；壳集成扩展/右键菜单通过安装器注册的独立动词调用 `desktop-cpui --extract ...`（P1，若采用 Sparse MSIX 则其入口是同二进制 CLI 模式）。

```
┌───────────────────────────── 进程: desktop ─────────────────────────────┐
│ UI 主线程（CPUI 事件循环 / 渲染 / 输入 / DnD / 文件对话框）              │
│   │  Command (无阻塞)                     ▲ AppEvent (drain per frame)     │
│   ▼                                        │                              │
│ AppController (主线程持有) ──► TaskManager ──► bounded job queue ──► Worker 池 (N=min(4, cores-1)) │
│                                    │                                   │   │
│                                    │ 每任务: Reader/Writer + 安全计划      │   ▼
│                                    └── EventChannel (bounded, 背压) ◄──┘ 格式 crate / 线程内并行(可选) │
│ 预览服务(P1): 低优先级 worker 池（或同池低权）                            │
│ 设置/密码 broker（仅内存 + 可选 OS keychain）                             │
└──────────────────────────────────────────────────────────────────────────┘
```

- **UI 主线程**：只做 CPUI 渲染、输入处理、事件 drain、视图模型更新。**禁止**在主线程做文件 IO、解压、格式解析、哈希、长计算。Spike S-1 将实测，目标单帧 ≤16.7ms。
- **Worker 池**：固定大小 `min(4, max(1, cores-1))`（可配 1–8）；任务队列有界（如 128）。每个任务独占一个 worker 执行至完成/取消；任务内部可选并行（如 ZIP 条目级并行、分块压缩）由格式 crate 决定，默认单线程流式（P0），性能需要时 P1 再评估（避免过度并行导致磁盘争用与内存膨胀）。
- **为什么不默认 async**：任务是 CPU+IO 混合流式，`std::thread` + 有界 channel + `AtomicBool` 取消已足够；不把 `tokio` 引入核心依赖（体积/复杂度）。网络仅存在于更新检查（P2/P1 可选），可单独 `ureq`/`reqwest` 小模块或直接不内置（待定）。**待验证**：CPUI 0.4.3 的事件唤醒机制（是否有 `Ui::request_repaint`/通道唤醒）——若只有输入驱动重绘，则 worker→UI 通知需通过 `EventLoopProxy`/定时器；S-1/S-2 验证（[待验证]，不阻塞设计）。
- **取消**：`TaskHandle { id, cancel_flag: Arc<AtomicBool>, … }`；取消请求置位 + 向事件通道发 `CancelRequested`；worker 在每条目/每 64 KiB 块/每次解码调用后检查；`zip`/`sevenz` 等的不可中断长调用需用小块流式读取（阅读器按块产出）保证取消延迟目标；取消是协作式，不能被取消的点（格式库内部单次调用）需记录并在 05 风险登记。
- **背压**：事件通道容量有界（如 1024 条消息 或 4 MiB 估算）；生产者 `send` 在满时阻塞等待 UI drain；行/进度事件按批合并（见 §4.3），不逐行发事件。
- **线程安全**：`archive-core` 的 Reader/Writer 为 `Send`（不要求 `Sync`），每任务独占；`AppService` 通过命令通道单线程化访问（或 `Mutex` 保护的队列），避免跨线程共享格式库内部状态。
- **进程退出**：取消所有任务、等待 worker join（上限如 2s，超时则 abort 并让临时文件清理依赖启动时清扫 `.kestrel-partial-*`）；防止残留临时目录。

## 4. 任务模型、事件流与数据流

### 4.1 任务模型（`archive-app`）

```rust
pub type TaskId = u64;

pub enum TaskKind {
    Open { archive: PathBuf },                      // 解析元数据/列
    Extract { archive: PathBuf, plan: ExtractRequest },
    Create { sources: Vec<SourceItem>, dest: PathBuf, spec: CreateSpec },
    Test { path: PathBuf },
    Preview { archive: PathBuf, entry: EntryId, kind: PreviewKind }, // P1
    Hash { path: PathBuf },                          // P1
    Update { archive: PathBuf, ops: Vec<EditOp> },   // P2
    ReadStream { … },                                // 拖出/预览等辅助（P1）内部任务
}

pub struct TaskSpec {
    pub id: TaskId,
    pub kind: TaskKind,
    pub priority: Priority,        // Interactive / Normal / Background(预览/哈希)
    pub password: Option<Zeroizing<Vec<u8>>>, // 仅存在于 worker 任务内；不序列化、不进日志（UI 层用 SecretString，入队边界立即转为 Zeroizing，二者不跨层混用）
}

pub enum TaskState { Queued, Running, Cancelling, Done(TaskOutcome), Failed(TaskError), Cancelled }
```

- 任务 ID 单调递增；UI 持 `TaskId → 显示模型`。
- 密码：UI 在 `PasswordRequired`（文案含 `for_write`/`hint`）后经 `AppService::resume_with_password(task_id, secret: SecretString)` 提供；入队即转 `Zeroizing<Vec<u8>>`（`TaskSpec.password`），UI 层用 `secrecy::SecretString`、worker 只用 `Zeroizing`，类型不跨层混用；任务结束/失败即清零；可选"记住在本次会话"仅存内存（`SecretString`）。
- 队列调度：交互任务（解压/创建）优先；预览/哈希最低；同目标目录的任务串行（按规范化目标路径加互斥，见 AC-S-08）。

### 4.2 事件流（`AppEvent`）

```rust
pub enum AppEvent {
    TaskQueued { task: TaskId, kind: TaskKind },
    TaskStarted { task: TaskId, total_entries: Option<u64>, total_bytes: Option<u64> },
    RowsChunk { task: TaskId, rows: Vec<EntryRow>, more: bool },            // 列表分批
    Progress { task: TaskId, phase: Phase, entries_done: u64, entries_total: Option<u64>,
               bytes_done: u64, bytes_total: Option<u64>, current: Option<String>, /// 仅 UI 显示名；不写入日志、不落盘
               rate_bps: Option<u64> },                                     // 节流 ~10 Hz
    PasswordRequired { task: TaskId, hint: Option<String>, for_write: bool },
    SecretProvided { task: TaskId, accepted: bool },                          // 密码回执（不携带密码）
    ConflictDetected { task: TaskId, entry: EntryLocator, kind: ConflictKind, op: ConflictOp }, // 目标冲突，等待 UI 回复
    ConflictResolved { task: TaskId, entry: EntryLocator, decision: ConflictDecision },
    EntryWarn { task: TaskId, entry: EntryLocator /* 索引+名称 */, code: ErrorCode, message: String },
    TaskFinished { task: TaskId, outcome: TaskOutcome },                   // 成功/部分成功(含跳过与警告)
    TaskFailed { task: TaskId, error: ArchiveError },
    TaskCancelled { task: TaskId },
    Toast { level: ToastLevel, text: String },                             // UI 提示（可选）
}

pub enum Phase { Probing, Listing, Planning, Extracting, Reading, Writing, Verifying, Hashing, Finalizing }
pub enum ConflictKind { ExistingFile, ExistingDir, CaseCollision, NameCollision }
pub enum ConflictOp { Write, Rename, Skip, Overwrite, MergeDir }
pub enum ConflictDecision { Overwrite, Rename, Skip, ApplyToAll(Box<ConflictDecision>) }
```

- 每条 `AppEvent` 带 `task`；UI 只根据当前视图过滤。
- 列表事件（`RowsChunk`）与进度事件分离；进度事件允许丢弃旧值（UI 只显示最新），列表事件不可丢。
- 事件通道满 → worker 阻塞（背压）；UI 每帧 drain 上限（如 500 条/帧，或 2ms 预算），剩余留到下一帧；保证渲染不被事件洪泛拖垮。

### 4.3 关键数据流

#### 4.3.1 打开 / 浏览
1. UI `OpenPath`（菜单、文件对话框、拖入、命令行）→ `AppService::enqueue(Open)`。
2. Worker：`probe_format(path)`（magic + 扩展名，`format` façade；不读全文件）→ 构造 Reader → `list_entries()` 流式迭代；每 2,000 条（或 50ms）发 `RowsChunk`。
3. UI 累积行到 `ArchiveViewModel`（虚拟列表只渲染可见行）；随后 `TaskFinished(outcome: Listed { count })`。
4. 100k 条目：元数据内存预算（见 §7）；若超预算，分批存储/简化列（P1 设计细化，S-1 测）。
5. 不支持格式/损坏：`TaskFailed` 带稳定错误码（如 `UnsupportedFormat`、`CorruptArchive`）；UI 显示可行动提示。

#### 4.3.2 解压
1. UI 收集请求（选中条目或全部、目标目录、冲突策略、是否校验）→ `ExtractRequest` → 任务。
2. Worker：重新读取（或复用已解析的）归档元数据 → `archive-security::build_extract_plan(entries, target_root_fd, policy)` → `ExtractPlan { accepted: Vec<PlannedEntry>, rejected: Vec<RejectedEntry{index, name, reason}>, totals: Totals }`。名称/链接/路径规则见 03 §3.1，**拒绝即不改写**。
3. 冻结规则（P0，无 `Strict` 开关）：`rejected` 非空时**拒绝这些条目、记录 `EntryWarn`/`RejectedEntry`，继续处理 accepted 条目**；结果 `CompletedWithWarnings`（全部被拒或致命错误则 `Failed`）。没有"忽略安全"或"自动改名"模式。
4. 写入按 03 §3.5：从可信锚点逐级 no-follow 打开目标根句柄；私有暂存根 `mkdirat(root_fd, ".kestrel-partial-<task_id>", 0700)` + `.kestrel-owner` 标记；逐条目在暂存根内以 `openat(O_CREAT|O_EXCL|O_NOFOLLOW)`（Windows 句柄相对 + 校验 reparse tag==0）物化；**路径预检不提供 TOCTOU 保护**。
   - 流式读取 → 解码头/校验（CRC/HMAC）→ 计数 → 写暂存文件（权限先 0o600，完成后设去特殊位的最终权限）。
   - 每块检查取消与配额；超配额 → `LimitExceeded` 任务级中止，删除暂存根；**不截断**。
   - 校验失败（CRC/认证）→ 该条目失败，删除该条目暂存文件、不进入提交；继续其余。
5. 全部条目完成且校验通过后进入**提交段**：对每个 accepted 条目做目标冲突处理（worker 发 `ConflictDetected`，等待 UI 以 `ConflictResolved` 回复，或 UI 提前给出 `ConflictPolicy` 并对已知冲突应用）；从 `root_fd` 重新 no-follow 打开/创建目标父句柄，再到单条目 rename（03 §3.5 第 4 条）。
6. 失败语义（**不是回滚**）：提交前任何失败 → 删除暂存根，目标旧文件不变、无半成品；提交阶段失败/取消/强杀 → **已提交条目保留**并逐条报告，未提交条目留暂存根待清扫，任务 `CompletedWithWarnings`/`Interrupted`；结果摘要列出已提交/未提交/被拒/Skipped 清单。
7. 正常完成：`TaskFinished(Completed{extracted, skipped, rejected, warnings})`，清扫暂存根（仅匹配 `.kestrel-partial-*` 且 `.kestrel-owner` 合法），UI 显示摘要与"打开目录"。

#### 4.3.3 压缩
1. UI：拖入/选择来源（文件、文件夹递归、已选归档条目? P0 不做包内条目作来源）→ `CreateSpec { format, level, encrypt: Option<Aes256>, solid: bool(7z), … }`。
2. Worker：在目标目录以句柄相对 no-follow 创建私有临时 `<dest_dir>/.<dest_name>.kestrel-partial-<task_id>`（同盘，03 §3.5 第 6 条）；构造 Writer；递归遍历来源（**不跟随符号链接；遇到链接跳过该条目并警告、继续其余，见 03 §3.6**）；每文件流式写入、节流进度；`Finish` 关闭并写中央目录/尾。
3. 自检（`verify_after_create`）：P0 默认对 ≤256 MiB 的归档开启（可配置；大归档由用户"测试"）→ 通过则原子 rename 到最终目标（`RENAME_NOREPLACE` / `ReplaceFileW`）；失败则删除临时包，目标旧文件不变。
4. 冲突：目标已存在 → 询问（覆盖/重命名/取消）；绝不静默覆盖。
5. 结果摘要（条目数、字节、耗时、输出路径）。

#### 4.3.4 拖入（Drop-in，P0）
- CPUI 窗口事件给出拖入路径（0.1.0+ 支持 dropped files；具体 API 以 0.4.3 为准，S-3 验证）。
- 拖入到主窗口：若为归档文件 → 打开；若是多个文件/文件夹 → 询问"压缩"或直接进入创建对话框（默认作为压缩来源，可改）。
- 目录递归在 worker 进行，UI 不遍历；保护：符号链接不跟随；循环（junction/硬链接）检测；单目录限制深度。

#### 4.3.5 拖出（Drag-out，P1）
- 前置：`DragOut::files_later(count, prepare)`（0.4.1+）与 `DragOut::files`；**0.4.3 的 `prepare` 在窗口线程同步执行**（docs.rs 注解 + Unreleased #662），因此：
  - 拖出前必须先把被拖条目预解压到缓存目录（`<cache>/dragout/<taskid>/`），`prepare` 只做"路径返回 + 触发清理"级别的轻量操作；**绝不在 `prepare` 内解压**。
  - 拖入文件管理器成功后复制（Explorer/Finder 默认复制语义）由系统完成；被拖文件保留在缓存，按策略清理（删除任务后、退出时、或 24h 惰性清理；设置可配）。
- 失败/取消时清理缓存；缓存目录需防路径穿越（复用 safety 命名规则）。
- 平台：Windows Explorer、macOS Finder、Linux Nautilus/Dolphin（S-4 验证各自行为与限制）。

#### 4.3.6 预览（P1）
- UI 选中条目 → `Preview { entry }` 低优先级任务 → worker 打开归档读取该条目，最多读取 `min(entry_size, preview_limit)`（如 1 MiB 文本、4096×4096 像素图片、64 KiB hex）；结果经事件返回（文本/图片 RGBA/hex 字节）；不写盘（除非图片解码器需要——不，用内存解码）。
- 图片：受限解码（`image` crate 限制像素/内存；不执行任何代码；只解码到 RGBA 缓冲）；文本编码探测（UTF-8/BOM、GB18030 回退；乱码时提示切换编码）；不渲染 HTML、不执行脚本。
- 大文件/不可预览类型 → 显示"不可预览（过大/类型不支持）"。

#### 4.3.7 替换 / 更新 / 删除（P2）
- 不做就地修改（避免半写坏包）：读旧包 → 写新临时包（复制未变条目 + 应用 add/mv/rm）→ 校验 → 原子替换旧包；失败保留旧包与临时包路径供诊断。
- 需旧包与新包同时打开（内存/句柄）；密码包需要密码；若格式不支持重写（7z 仅 P2 后评估；RAR 永不做）→ 明确拒绝。P0/P1 不暴露该入口（灰显或隐藏，依 P2 排期）。

## 5. 核心接口与数据模型（`archive-core` 契约）

```rust
// ---------- 标识与路径 ----------
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct EntryId(pub u64);                    // 归档内稳定索引（0..）

/// 归档内原始路径：保留原始字节 + 解码后的显示字符串 + 编码来源
#[derive(Clone, Debug)]
pub struct ArchPath {
    pub raw: Vec<u8>,          // 原始字节（ZIP 为文件名原始字节；TAR 为 header name 字节）
    pub display: String,       // lossy/解码后的展示名（已替换不可显示字符）
    pub encoding: NameEncoding, // Utf8 / Cp437 / Gbk / ShiftJis / Bytes(未知) / Tar(按 pax/ustar)
}
pub enum NameEncoding { Utf8, Cp437, Gbk, ShiftJis, Other(&'static str), Raw }

#[derive(Clone, Debug)]
pub struct EntryMeta {
    pub id: EntryId,
    pub path: ArchPath,              // 归档内完整路径（可能含 '/' 分隔）
    pub kind: EntryKind,             // File / Dir / Symlink{target} / Hardlink{target} / Other
    pub size: Option<u64>,           // 声明大小（不可信）
    pub compressed_size: Option<u64>,
    pub mtime: Option<TimeStamp>,    // 秒+ nanos, UTC；None=未知
    pub crc32: Option<u32>,          // 若格式提供
    pub method: Option<String>,      // 展示用，如 "Deflate" / "LZMA2:6"
    pub encrypted: Option<EncryptionKind>, // None / ZipCrypto / Aes256 / Aes128 / ...
    pub attributes: Attributes,       // dos / posix mode / readonly ...
    pub is_solid: bool,               // 7z 固实块内
    pub comment: Option<String>,
}
pub enum EntryKind { File, Dir, Symlink { target: ArchPath }, Hardlink { target: ArchPath }, Other }
pub struct Attributes { pub dos: Option<u32>, pub unix_mode: Option<u32>, pub readonly: bool }

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EncryptionKind { ZipCrypto, Aes128, Aes256, Unknown }

// ---------- 能力 ----------
#[derive(Clone, Debug)]
pub struct FormatCapabilities {
    pub can_read: bool, pub can_write: bool,
    pub read_methods: &'static [Method], pub write_methods: &'static [Method],
    pub supports_solid: bool, pub supports_encrypted_headers: bool,
    pub supports_multi_volume_read: bool, pub supports_multi_volume_write: bool,
    pub supports_aes256_write: bool, pub supports_fast_random_access: bool,
}

// ---------- 读取 ----------
pub trait ArchiveReader: Send {
    fn format(&self) -> FormatId;
    fn capabilities(&self) -> FormatCapabilities;
    fn len(&self) -> u64;                         // 条目数（已知）
    fn entry(&self, id: EntryId) -> Result<EntryMeta, ArchiveError>;
    fn iter_entries(&mut self) -> Box<dyn Iterator<Item = Result<EntryMeta, ArchiveError>> + '_>;
    /// 打开某条目的解压流（流式）；不落盘、不信任声明大小。
    fn open_entry(&mut self, id: EntryId) -> Result<EntryStream<'_>, ArchiveError>;
    /// 只读测试：解压并校验 CRC/认证码，不落盘。
    fn test(&mut self, sink: &mut dyn TestSink) -> Result<(), ArchiveError>;
    fn password_hint(&self) -> Option<String>;
}
pub trait EntryStream: Read { fn meta(&self) -> &EntryMeta; }

pub struct EntryStreamHandle { /* 内部：流、CRC/认证校验状态、已读字节计数 */ }
// 注：open_entry 的返回类型需允许在安全写入器内被包装——用 trait object 或泛型均在实现期决定；
// 设计约束：EntryStream 必须在 EOF 时验证 CRC/认证（或由包装器在每个 read 后推进校验），
// 以便安全写入器在提交前发现完整性问题。

// ---------- 写入 ----------
pub trait ArchiveWriter: Send {
    fn format(&self) -> FormatId;
    fn add(&mut self, src: AddSource, spec: AddSpec) -> Result<(), ArchiveError>;
    // AddSource: File{path}/Dir{path}/Bytes{…}（流式）、EntryRef（包内复制，P2）
    fn finish(self: Box<Self>) -> Result<WriteSummary, ArchiveError>;
    fn abort(self: Box<Self>);                    // 尽力关闭并删除临时目标
}

pub struct CreateSpec {
    pub format: FormatId,
    pub method: MethodChoice,        // Auto / Specific
    pub level: CompressionLevel,     // Store/Fast/Normal/Ultra 映射到具体 crate 参数
    pub encrypt: Option<EncryptionSpec>, // Zip: Aes256；7z: Aes256 + 是否加密头(P1)
    pub solid: bool,                 // 7z 默认 true；ZIP/TAR 忽略
}
pub struct EncryptionSpec { pub kind: EncryptionKind, pub password: SecretBytes }

// ---------- 格式注册/facade ----------
pub trait FormatFactory: Send + Sync {
    fn id(&self) -> FormatId;
    fn probe(&self, path: &Path, head: &[u8]) -> Option<ProbeScore>; // 扩展名+magic 评分
    fn open(&self, path: &Path, ctx: &OpenCtx) -> Result<Box<dyn ArchiveReader>, ArchiveError>;
    fn create(&self, path: &Path, spec: &CreateSpec, ctx: &CreateCtx) -> Result<Box<dyn ArchiveWriter>, ArchiveError>;
    fn capabilities(&self) -> FormatCapabilities;
}
pub struct OpenCtx { pub password: Option<SecretBytes>, pub read_only: bool }
pub struct CreateCtx { pub temp_path: PathBuf } // 由应用层提供临时目标；格式层不决定最终名
```

**关键设计约束**

- 格式层**不做路径安全检查**：`open_entry` 只信任"字节流"，安全在 `archive-security` 与写入器。
- 格式层**不写最终目标**：Writer 写到应用层给的临时路径；最终原子改名由 `archive-security::AtomicCommit` 完成。
- 格式层**不解析/不持有密码**超过必要时长：密码以 `SecretBytes`（实现 `Zeroize`/`ZeroizeOnDrop`）传入，任务结束清零；不打印、不序列化。
- `archive-security` 接口：

```rust
pub struct ExtractPolicy {
    pub link_policy: LinkPolicy,            // 全阶段唯一：RejectAll（见 03 §3.2）
    pub max_entry_bytes: u64,               // 默认 64 GiB（可配）
    pub max_total_bytes: u64,               // 默认 min(可用空间-1 GiB, 500 GiB)（可配）
    pub max_entries: u64,                   // 默认 1_000_000
    pub max_depth: u32,                     // 默认 16（嵌套路径深度）
    pub ratio_warn: u64,                    // 1000（仅警告；>1000 且解压后 >1 GiB 需确认）
    pub preserve_mtime: bool,               // 默认 true
    pub sanitize_names: bool,               // 默认 true（Windows 保留名/ADS/尾随点）
}
pub enum LinkPolicy { RejectAll } // 唯一策略；不提供"允许链接"取值

pub fn plan_extract(entries: &[EntryMeta], target_root: &Path, policy: &ExtractPolicy) -> ExtractPlan;
pub fn validate_entry_path(entry: &EntryMeta, target_root: &Path, policy: &ExtractPolicy) -> Result<SafeRelPath, RejectReason>;
pub struct SafeRelPath { /* 已归一化、逐组件校验的可安全拼接的相对路径（仅字母数字等 + 非保留名组件） */ }
```

- 路径规则与名称清洗细则见 03 §3。

## 6. 错误模型

```rust
#[derive(Debug, thiserror::Error)]
pub enum ArchiveError {
    #[error("io: {0}")] Io(#[from] std::io::Error),
    #[error("unsupported format")] UnsupportedFormat,
    #[error("corrupt archive: {detail}")] CorruptArchive { detail: String },
    #[error("password required")] PasswordRequired,
    #[error("wrong password")] WrongPassword,
    #[error("security: {0}")] Security(#[from] SecurityError),
    #[error("limit exceeded: {0}")] LimitExceeded(String),
    #[error("cancelled")] Cancelled,
    #[error("conflict: {0}")] Conflict(String),
    #[error("permission denied: {0}")] PermissionDenied(String),
    #[error("unsupported feature: {0}")] UnsupportedFeature(&'static str),
    #[error("internal: {0}")] Internal(String),
}
#[derive(Debug, thiserror::Error)]
pub enum SecurityError { PathTraversal, AbsolutePath, WindowsDeviceName, AlternateDataStream, TooDeep, LinkNotAllowed, TargetOutsideRoot, … }
```

- **稳定错误码**：每个变体映射到 `ErrorCode(&'static str)`（如 `E_UNSUPPORTED_FORMAT`、`E_PASSWORD_REQUIRED`、`E_WRONG_PASSWORD`、`E_SECURITY_PATH_TRAVERSAL`、`E_LIMIT_ENTRY_BYTES`、`E_LIMIT_TOTAL_BYTES`、`E_LIMIT_RATIO`、`E_CORRUPT_CRC`、`E_IO_PERMISSION`、`E_CANCELLED`、`E_CONFLICT`），供 UI 本地化（i18n key → 文案）、CLI 退出码（00 §7 的 P2）与测试断言使用。
- **分层**：`PerEntry`（某条目拒/失败，任务继续）vs `TaskFatal`（取消/磁盘满/配额超限/密码错误（可重试））；`TaskOutcome` 汇总 `{ extracted, skipped, rejected: Vec<EntryIssue>, warnings }`。
- **无跨 FFI panic**：格式 crate 的 `panic=unwind` 默认；worker 以 `catch_unwind` 边界包裹每个任务中的格式调用（P1 加固），panic 转为 `Internal` 错误并上报；FFI 后端（若有）需最外层 `catch_unwind`。不依赖 `unsafe` 自写代码（P0 零 `unsafe`；FFI 由成熟 crate 封装）。
- **用户可行动**：错误文案含"怎么办"（如错误密码→重新输入；权限→选择其他目录；不支持→说明 P 级/建议外部工具）。UI 展示错误码便于反馈。

## 7. 资源预算与限制（初值，待 S 校准）

| 资源 | 预算 | 说明 |
|---|---|---|
| 列表元数据 | 100k 条目 ≤ 200 MB（估算 ~1–2 KB/条 + 名称） | `EntryMeta` 紧凑；不为每行存显示字符串副本（共享 `Arc<str>` 或按需显示）；S-1 实测 |
| 流式缓冲 | 每任务 ≤ 4 MiB（1 MiB 读 + 写缓冲 + 格式库内部） | 不按声明大小预分配 |
| 事件通道 | 有界 1024 条 / 4 MiB 估算 | 背压阻塞生产者 |
| 进度节流 | ≤10 Hz/任务 | 避免事件洪泛 |
| 列表批次 | 2000 条/批 或 50ms | UI 每帧有 drain 上限 |
| 并发任务 | worker = min(4, max(1, cores-1)) | 预览/哈希低优先级 |

## 8. 可观测性与诊断

- **日志**：`tracing`（结构化、本地、默认写滚动文件 `logs/`）；级别 `error/warn/info/debug/trace`，默认 `info`（AC-P-03）；**红线**：不记密码、不记归档内容；**默认 `info` 不记任何文件名/路径（含显示名/basename）**，只记 `task_id`/`error_code`/计数与哈希；仅当用户显式开启 `debug` 诊断时允许记 basename（仍不记完整路径，不记密码内容）。日志字段：`task_id`、`phase`、`format`、`bytes_done`、`entries_done`、`error_code`。
- **指标（本地）**：任务耗时、吞吐、事件队列深度、帧时间（调试覆盖层，F3）；不采集、不上传。
- **诊断包**：用户主动导出（设置→导出诊断）：版本、OS、日志（已脱敏）、最近任务摘要、设置（不含密码/路径可选）；不上传。
- **崩溃**：默认不自动上传；可选本地 dump（平台原生），不收集内容。
- **审计**：更新检查（P1/P2）需 HTTPS + 签名/校验和验证；失败不回滚功能（可关闭）。
- **遥测政策**：默认零遥测；编译特性 `telemetry` 不启用；若未来企业版需要，默认关闭且显式同意。

## 9. 可测试性（架构层面）

- `archive-app` 纯逻辑可无头测试：命令→事件序列断言（`TestClock`/`MockFs` 可由 `archive-platform` trait 注入；或直接用真实临时目录 + `tempfile`）。
- `archive-core` 契约测试：对每个 `ArchiveReader` 实现跑同一套 conformance suite（`archive-testkit`）：打开/列表/流读取/取消/错误码/密码。
- `archive-security` 以表驱动测试：路径规范化/拒绝原因（见 05）。
- UI：CPUI 组件的交互状态在视图模型中单测（不依赖渲染）；手工清单覆盖 IME/DnD/对话框/高 DPI/100k 行。
- 时间/并发敏感路径：取消、背压、队列调度有确定性测试（使用可控阻塞流）。

---

*修订记录见 [REVISION.md](./REVISION.md)。*
