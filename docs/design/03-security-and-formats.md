# 03 · 格式与编解码策略、安全模型、跨平台抽象

- 版本：v1.1（2026-12-30，吸收评审员 tech-research 评审与 bzip2 更正）　相关：[tech-research.md](./tech-research.md)｜[02-architecture.md](./02-architecture.md)｜[04-tech-selection.md](./04-tech-selection.md)
- 证据：库版本/许可的逐条来源见 [tech-research.md](./tech-research.md) §2、§6（访问日期 2026-12-29/30）；本文只引用结论与设计影响。未实测项以 **[待验证]** 标注。

---

## 1. 格式能力矩阵（P0/P1/P2 与回退）

> 读/写能力以"目标能力"列出；"实现"列给出技术路径；"降级/回退"是当实现不满足或未通过 Spike 时的行为。

| 格式族 | 变体/方法 | 读 | 写 | 实现路径（版本见 04 §3） | 降级/回退 |
|---|---|---|---|---|---|
| **ZIP** | Store / Deflate | P0 | P0 | `zip` 9.10.1（写：Store/Deflate，`flate2` 后端可配） | — |
| | Deflate64 | P0 读 | 不写 | `zip` `deflate64` 特性（纯 Rust `deflate64`） | 读取失败→报 `UnsupportedMethod`（每条目），不崩溃 |
| | Bzip2 | P0 读 | P1（写） | `zip` `bzip2` → `bzip2/default` → `libbz2-rs-sys`（**纯 Rust**，两档均可用）；**禁止 `bzip2-rs`（C）** | 解码失败→逐条错误；写不承诺 P0 |
| | Zstd | P0 读（标准构建）；`pure-rust` 档视 S-8 | P1（写） | `zip` `zstd`（标准版 C `zstd-sys`）；`pure-rust` 档 `zstd-rs`/`rust-backend` [待验证] | pure-rust 档未过 S-8 关闭 zstd→明确提示"本构建不支持"，不静默失败 |
| | LZMA / XZ | P0 读 | P1（写） | `zip` `lzma`/`xz` → `lzma-rust2`（纯 Rust） | 写不承诺 P0 |
| | PPMd | P0 读 | 不写 | `zip` `ppmd` → `ppmd-rust` | 解码失败→逐条错误 |
| | ZipCrypto | P0 读 | 不写 | `zip` 内置（`aes-crypto` 之外的 legacy 解密） | — |
| | AES-256 (AE-2) | P0 读 | **P0 写** | `zip` `aes-crypto` | `AE-1` 读支持[待验证]，不支持则明确报错 |
| | ZIP64 | P0 | P0 | `zip`（`large_file` 等） | — |
| | 分卷（split） | P1 读 | P2 | `zip` 分卷 API[待验证]；自研拼接保底 | P0 打开分卷→明确提示"P1 支持"；不能误当损坏 |
| **TAR** | ustar / PAX / GNU 长名 | P0 | P0 | `tar` 0.4.47（MIT OR Apache-2.0，纯 Rust；只手写 header/entry，落盘走安全管道） | — |
| | tar.gz | P0 | P0 | `tar` + `flate2`（miniz_oxide 默认；可选 zlib-rs） | — |
| | tar.xz / tar.bz2 / tar.zst | P0 读 | P1（zst/xz/bz2 写） | `lzma-rust2`（纯 Rust）/ `bzip2`→`libbz2-rs-sys`（纯 Rust）/ `zstd`（标准版 C）+ `tar` | pure-rust 档仅 zst 可能降级（S-8）；bz2 两档可用 |
| | tar.lz4 | P1 读 | P2 | `lz4_flex`（纯 Rust） | P0 不支持时明确报错 |
| **单流** | gz / bz2 / xz / zst | P0 读（解压） | P0 仅 gz；bz2/xz/zst 写 P1 | `flate2`（纯 Rust）/ `bzip2`→`libbz2-rs-sys`（纯 Rust）/ `lzma-rust2`（纯 Rust）/ `zstd`（标准版 C） | pure-rust 档 zst 写降级；其余同上 |
| **7z** | LZMA / LZMA2 / COPY | P0 | P0（写 LZMA2；COPY 可） | `sevenz-rust2` 0.30 | 若 S-9 发现互通缺陷→按 7z 回退策略（§2.2） |
| | BZIP2 / PPMd / DEFLATE / LZ4 / ZSTD | 读：按 crate 特性（默认含 bzip2/ppmd/compress） | 不承诺 | 同上 | 未启用/失败→逐条错误 |
| | BCJ / DELTA | 读 P0（按 crate 支持）；BCJ2 仅解压 | 不承诺 | 同上 | — |
| | 固实（solid） | P0 | P0（默认 true） | 同上 | — |
| | AES-256（数据） | P0 | P0 | `sevenz-rust2` `aes256` | 实际互通以 S-9 为准 |
| | 加密头 | P1 | P1（若 crate 支持；否则 P2/不做） | 同上 [待验证] | 不支持→明确提示 |
| | 多卷 / 恢复记录 | P1/P2 | 不做（P0/P1 不承诺） | [待验证] | — |
| **RAR / RAR5** | 读（含分卷、加密头） | **P1**（P0 不含） | **不做**（任何阶段不承诺） | 默认候选 `rars` 0.13.6（自述纯 Rust，Apache-2.0）**须过 S-10 四门槛**；备选 `unrar` 仅 opt-in feature | 见 §2.2；S-10 未过→默认构建不含 RAR 读取 |
| **其他** | ISO/CAB/LZH/WIM/ALZ/EGG… | 不做（P2 评估） | 不做 | — | 明确"不支持此格式" |

> 注：ZIP 写入的方法集合 P0 固定为 Store/Deflate/AES-256；其余写方法（bzip2/zstd/lzma/xz/ppmd）一律"解析到但不在 UI 提供写入"，避免跨工具兼容风险。ZIP 写入参数：Deflate 级别映射 `flate2::Compression` 0–9；`large_file` 触发 ZIP64；UTF-8 文件名标志位设置，见 §4。

### 1.1 编码/解码后端边界

- **纯 Rust crate 优先（默认）**：`miniz_oxide`（flate2 默认）、`zlib-rs`、`lzma-rust2`、`lz4_flex`、`deflate64`、`ppmd-rust`、`zopfli`、`tar`、`sevenz-rust2`、`rars`（过 S-10 后）；**`bzip2` 默认后端 = `libbz2-rs-sys`（纯 Rust 重实现，许可 bzip2-1.0.6），标准版与 `pure-rust` 档都用它**。
- **接受宽松许可的 C 后端（仅标准构建）**：`zstd-sys`（BSD-3-Clause，随源码静态编译）。**`bzip2-sys`（C）不启用**；`zip` 的 `bzip2-rs` 特性（名字有迷惑性）实际启用 C，**禁用**；纯 Rust 档仅关闭/替换 zstd。
- **不引入**：`xz2`/`liblzma`（前者停更、后者 C 绑定且无必要）、`lz4` C；zstd C 在 pure-rust 档禁用。
- **C++ 后端**：`unrar`（UnRAR restriction）、7-Zip C++（LGPL2.1+unRAR restriction+BSD）**仅 opt-in、不进默认分发**（§2.2、§2.3）。每个 C/C++ 依赖必须记录"封装层许可"与"内嵌源码/二进制许可"两层（04 §5）。

## 2. 7z 与 RAR 的边界

### 2.1 7z 写入策略：`sevenz-rust2` 唯一默认实现

**决定**：默认构建只使用 `sevenz-rust2` 0.30（Apache-2.0，纯 Rust，MSRV 1.93），**不默认引入 7-Zip C++**。P0 对用户开放的 7z 写入范围是 **LZMA2 压缩 + 可选 AES-256 加密 + 固实缺省**；其他方法/加密头/多卷/恢复记录按下列分期。

理由（证据见 tech-research §2.2、§3）：
1. **许可**：7-Zip 主体 LGPL-2.1+，含 unRAR restriction 代码与 BSD；即便动态链接，分发方也需提供 7-Zip 源代码/重链接义务，且 unRAR 部分会带来 RAR 相关义务；静态链接/修改更复杂。`sevenz-rust2` 为 Apache-2.0，无这些牵连。
2. **构建**：MSVC/MinGW/GCC 跨平台构建 7-Zip C++ 的成本高（需维护 C++ 工具链/编译缓存），与"Rust + CPUI 小团队"不匹配。
3. **能力**：对比 `sevenz-rust`（0.6.1，停更、无有效维护、**禁用**），`sevenz-rust2` 活跃维护并支持写入、过滤、AES-256、固实写入——是唯一可行的纯 Rust 默认路径。**[B] 自述能力，未实测 → S-9。**

**回退/触发条件（何时才考虑 7-Zip C++ 后端）**：满足全部：
- S-9 显示 P0 必需写入场景与 7-Zip 26.06/Bandizip 8.03 互通失败 > 0，或存在不可接受的损坏/性能差距（如 >2×）；且
- 上游 30 天内无修复/无可行绕过；且
- 产品评审确认该场景为 P0 必需（LZMA2+AES-256 基础场景几乎不可能，故实际触发概率低）。
触发后的做法：**可选 feature `backend-7z-cpp`，通过动态库或独立进程（更隔离许可/崩溃）封装；不进默认分发；法务确认 LGPL 合规（随附许可/源码获取方式）**；默认仍走 `sevenz-rust2`。前端 `ArchiveWriter` trait 不变，迁移成本限于一个 writer 实现（~1–2 人周，估）。
- 若 S-9 证明 `sevenz-rust2` 的 **AES-256 写入** 或 **固实写入** 不满足 P0：优先收窄 P0 承诺（加密头/多卷本就不在 P0），并把"7z AES-256 写入"降为 P1/已知限制；**不因此引入 C++**（除非同时满足上述触发）。这避免"为小场景背上 C++ 许可/维护负担"。

### 2.2 RAR 解压的合法路径与分发边界

**事实基线**（2026-12-29，见 tech-research §2.4）：
- `rars` 0.13.6（Apache-2.0，纯 Rust，MSRV 1.89，仓库 2026-05 创建）README 自述支持 RAR14–RAR70 的读、写、修复；`docs/writer-limits.md` 给出各版本写入能力表；自述"could use more testing at volume"。**是否可写不是"不可能"，成熟度未验证**。
- `unrar` / `unrar-sys` 0.5.8 封装 RARLAB UnRAR C++；crate 封装代码 MIT OR Apache-2.0，但内嵌 UnRAR 源码受 **UnRAR restriction**（禁止用其开发 RAR 兼容压缩器；可再分发但须保留限制声明；不得称原版）。需 C++ 工具链；能力限于 list/extract/test/memory，不支持创建/随机访问。
- UnRAR restriction 的**间接获得**：7-Zip、NanaZip、ZipLark、Ziplyn 等包含/引用 UnRAR 派生代码的组件，与直接链接 `unrar` 承担相同的分发义务——"用别人的二进制"不隔离义务。因此**默认构建的依赖树不得包含任何 UnRAR 派生件**（CI 检查，04 §6）。
- crates.io `unar` 0.1.2 是 unix `ar` 归档工具（2021 年停更），**与 RAR 无关**，不选；The Unarchiver 的 `unar` CLI 是另一项目，许可/分发条款待法务，不进 P0/P1。
- WinRAR EULA 禁止用 RAR/WinRAR/UnRAR 源码或二进制重建 RAR 压缩器；这是对**UnRAR 派生路径**的约束，不是对所有独立实现的数学不可能声明。

**产品决定**（本项目）：
1. **RAR 写入不进入 P0/P1/P2 承诺**。理由：① `rars` 写入成熟度/测试量不足（自述），② RAR 算法为专有技术，商业分发前的法务评估未完成 **[待验证]**。这是产品/法务决定，而非"绝不能"；未来若要做，必须重新评估（不在本设计范围）。
2. **默认分发 RAR 只读，候选 `rars`**：
   - feature `format-rar-rars`（Apache-2.0 元数据；自述纯 Rust）。**在 S-10 四项门槛全部通过后进入 P1 默认构建**；P0 阶段可先以 feature 形式随 P1 开发，不进 P0 验收。
   - **S-10 四项门槛（缺一不进默认构建）**：①**兼容性**：对参考集（RAR4/RAR5、普通/固实、ZipCrypto/AES 加密头、分卷、Unicode 名、链接）与 UnRAR 对照，解压结果 ≥99% 无静默错误（字节级一致）；任何 panic/越界为阻断项。②**许可与来源**：crate LICENSE 与仓库 LICENSE 一致、提交者/代码来源可追溯、确认非 UnRAR 派生（源码比对/声明）。③**纯 Rust 验证**：`cargo tree -e features` 无 C/C++ 构建依赖，可复现构建。④**法务/专利**：RAR 算法为专有；取得法务对"rars 独立实现可分发、RAR 只读边界、不提供 RAR 写入"的签署意见。**纯 Rust 兼容性通过 ≠ 法务通过**。
   - 若任一未过：默认构建**不含 RAR 读取**（GUI 对 RAR 显示"此格式需可选组件，未随附"），不静默降级、不把 RAR 计入已支持格式；不自动用 `unrar` 顶替。
3. **`unrar` 仅作可选 feature `format-rar-unrar`**：不进默认分发；启用时须：随附 UnRAR 许可文本与 restriction 声明；源码注释与 README 醒目声明"含 UnRAR 派生代码"；法务确认；发布产物/SBOM 标明。若法务不通过，此 feature 也不发布。
4. **`no-rar` 构建**：同时关闭两种 feature，完全不含 RAR 相关代码；`cargo tree -e features` 检查通过。
5. 间接路径隔离：`backend-7z-cpp`（若未来启用）同样不得进默认分发；默认依赖树 CI 断言无 `unrar`/`libunrar`/`p7zip`/`7z-sys` 等。

## 3. 安全模型（解压/创建/预览统一）

> 威胁模型：恶意归档（路径穿越、链接、炸弹、名称欺骗、AES 篡改）、损坏归档、不可信文件名/编码、并发与半写状态、密码泄露、凭证/隐私。目标是**默认不写越界、不写链接、不静默截断、不留半成品、不漏密码**。

### 3.1 路径校验（Zip Slip / 路径穿越）

对每个条目路径（原始字节解码为字符串后）：
1. 统一分隔符：`\` → `/`（仅用于解析；写入时按 OS 规则）；拒绝空组件（除尾随 `/` 表示目录）。
2. 拒绝绝对路径：以 `/`、`\`、`~`（仅作为首组件时按字面处理，不展开）、Windows 盘符 `X:`、UNC `\\server\share` 开头的条目 → `Rejected(AbsolutePath)`。
3. 词法归一化：逐组件处理 `.`（跳过）与 `..`（弹出；若弹出越过根 → 拒绝 `PathTraversal`）。**仅词法，不解析符号链接**（因为不跟随链接）。
4. 根包含校验：以 `target_root` 的规范化绝对路径 + 归一化相对路径拼接后，校验结果仍在 `target_root` 之下（逐组件比较，不依赖 `canonicalize` 对不存在路径的失败）；最终写入路径必须 `starts_with(root)` 且**没有任何路径组件是符号链接**（`symlink_metadata` 检查父目录链；若发现已存在的链接组件 → 拒绝 `TargetOutsideRoot`/`LinkInTarget`）。
5. 名称清洗（Windows 及三平台统一策略，默认开）：
   - 拒绝/改写 Windows 保留设备名（`CON, PRN, AUX, NUL, COM1..9, LPT1..9`，含带扩展名与大小写变体）→ 拒绝并报告（不自动改写以免语义混淆）；尾随点/空格 → 拒绝或安全改名（设计：拒绝并报告 `WindowsNameInvalid`）。
   - 拒绝 ADS：含 `:` 的组件（除 TAR 的 `./` 前缀语义外）→ 拒绝 `AlternateDataStream`（Unix 上 `:` 合法，但为跨平台一致与防 NTFS ADS 欺骗，默认拒绝；可在高级设置放开，P2）。
   - 控制字符（< 0x20）、保留字符（`<>:"|?*`）在 Windows 目标上拒绝/按策略；Unix 上对 `/` 与 NUL 外的字符允许但记录警告。
   - 每个组件长度/全路径长度：超过平台限制（Windows 260 需长路径支持或拒绝；组件 ≤255 字节）→ 拒绝 `NameTooLong` 或按策略截断并加哈希后缀（设计：默认拒绝并报告，避免静默改名冲突）。
6. 最大路径深度（组件数）默认 16（与 `max_depth` 一致；另设嵌套归档深度单独限额，P1 嵌套预览）。
7. 路径比较/大小写：Windows/macOS 默认大小写不敏感，两个条目解析到同一目标（`A.txt`/`a.txt`）→ 检测冲突并报告 `CaseCollision`（按策略：后者拒绝或重命名），避免覆盖攻击。

**实现位置**：`archive-security::validate_entry_path`；任何写盘路径必须来自 `SafeRelPath`（不透明类型，无法从外部构造绕过）。

### 3.2 符号链接 / 硬链接 / 特殊条目

- **全阶段（P0/P1/P2）唯一策略：拒绝所有符号链接、硬链接、设备/块/字符/FIFO 条目**——不创建入磁盘，写入 `rejected` 列表（`EntryKind` 来自元数据，判断在规划阶段）。**不再规划 `SafeRelativeOnly`**；`LinkPolicy` 只保留 `RejectAll`（枚举保留为将来扩展位的类型，但不存在第二个可用取值）。**理由**：与 A v2「整体拒绝」口径统一（评审 TR-P1-2 二选一）；链接链/TOCTOU/绝对链接/跨根链接的检查复杂，压缩工具核心场景不需要创建链接；创建归档时也跳过链接条目并警告。若未来要支持链接保留，属于产品范围变更，需重新安全评审，不在本设计内。
- **重解析点/Junction/挂载点**（Windows）：目标目录已存在链接组件 → 拒绝；不在根内创建。
- **文件属性**：P0 不恢复 xattr/ACL/Windows ADS/资源叉；POSIX mode 仅保留 `0o777`，清除 SUID/SGID/sticky（AC-S-07）；mtime 恢复（默认开；失败警告不致命）；只读属性按需。

### 3.3 压缩炸弹与配额（不信任声明）

- **不信任声明大小**：所有读取经流式计数（每 read 累加）；不为条目预分配 `Vec::with_capacity(declared_size)`（`zip` 9 条 RustSec 中多条与预分配相关——禁止 `extract()` 与按声明预分配）。
- 默认配额（`ExtractPolicy`，可配置，含"关闭"但需显式）：
  - `max_entries = 1_000_000`（总数，含目录；超出→拒绝剩余并报 `LimitExceeded`，已有产物回滚）。
  - `max_entry_bytes = 64 GiB`（单条目解压后；可配至无上限但不建议）。
  - `max_total_bytes = min(可用空间 − 1 GiB 预留, 500 GiB)`（默认；可配）；目标盘可用空间在开始时检查并在写入中持续检查 `ENOSPC`。
  - **比率策略（已裁决）**：字节配额是硬边界（硬拒）；比率触发的是"确认/拒绝"动作。压缩比 > 1000:1 且解压总量 > 1 GiB 时，任务达到警告阈值即以 `ConfirmRequired` 事件暂停等待用户确认（不静默继续）；默认 `Ask`，可配置为 `Reject`（继承企业/批量策略）或 `Allow`（仍受字节配额约束）。理由：硬拒比率会误伤零填充、日志等合法高压缩数据。任何情况下不得超过 `max_total_bytes`。
- 超限语义：**中止并回滚**（不是截断）；删除临时根；状态 `Failed(LimitExceeded)` 或 `CompletedWithWarnings` 若在开始前已判定的部分条目拒绝（如全为链接）——区分"安全规划阶段拒绝的条目（可继续其他条目）"与"运行时配额超限（任务级中止）"。README/Docs 写明。
- 内存：解码器的中间缓冲有界（由 crate 决定；如 PPMd 内存模型、7z 固实块字典——7z 字典大小可声明极大，需在打开时校验字典/内存预算并拒绝超预算归档，`MaxMemory` 策略）+ 单任务缓冲 ≤4 MiB。
- 嵌套归档：P0 不递归自动解压（用户手动），避免嵌套炸弹；P1 预览嵌套时同样限额与深度 ≤2。

### 3.4 完整性与认证

- ZIP：CRC32 在写入完成后校验；AES 条目需校验认证码（HMAC；RUSTSEC-2026-0545 修复版本**待核实**，实现前以 RustSec 一手页确认；此外必须确认读取路径实际校验认证码，测试篡改样本）；错误 → 条目失败并回滚该条目，不提交。
- 7z：每个文件 CRC；固实块错误可能导致后续条目不可读（报告）。
- TAR/GZ：CRC/校验和（gzip trailer）校验；不通过则失败。
- 设计：`EntryStream` 在 EOF 暴露校验结果（或包装器读完后调用 `verify()`），安全写入器在**提交前**确认校验通过；不通过→删除临时文件、记录 `EntryIssue`。
- 测试归档 = 全量流式读取并校验，不落盘（`TestSink` 丢弃数据并计数）。

### 3.5 临时文件、原子写入与并发

- 临时目录：`<target_root>/.kestrel-partial-<task_id>/`（同盘保证 `rename` 原子）；若 target_root 不可写则失败早返回（不静默换盘）；任务结束/失败/取消后删除；启动时清扫遗留 `.kestrel-partial-*`（仅限自身命名模式且属本用户、非链接）。
- 创建压缩包：`<dest_dir>/.<dest_name>.kestrel-partial-<task_id>` → finish 校验 → 原子 rename 到 `<dest>`（目标已存在时按冲突策略：绝不静默覆盖）。
- 覆盖语义：Windows 用 `ReplaceFileW` 或 `MoveFileExW(MOVEFILE_REPLACE_EXISTING)`（同盘原子）；Unix `rename(2)` 原子替换；不使用先删除再写入。
- 提交阶段可能部分成功（多文件解压）：逐条目临时文件 → 逐个 rename；若中途失败，已完成条目保留（报告 `CompletedWithWarnings`）并给出清单；未完成删除临时。**不做跨目录事务**（成本/复杂度），文档说明；UI 报告哪些已写、哪些未写。
- 并发：同目标根互斥（进程内 registry：`Mutex<HashMap<PathBuf, TaskId>>`；若已有任务在写同根，后到任务排队或拒绝）；跨进程锁（`lockfile` 在 target_root，非阻塞或带 stale 检测）为 P1 加固。
- 磁盘满：写失败 → `Io(ENOSPC)` → 回滚当前条目/任务，保留旧文件；提示清理空间。

### 3.6 创建归档时的安全

- 源文件符号链接：**默认不跟随**（`lstat` 语义）；符号链接不加入归档（或作为链接条目存档？P0：跳过并警告；不跟随读取目标内容，防止意外打包敏感文件）。
- 源目录遍历：不跨挂载点？P0 跟随挂载目录但检测循环（inode/设备号 + junction 重解析点）；跳过无权限文件并报告，不静默丢弃（最终摘要列出跳过项）。
- 文件名编码：写入 UTF-8；ZIP 设置通用标志位 bit 11（UTF-8）当非 ASCII；TAR 用 PAX 扩展头存 UTF-8 长名；7z 内部 UTF-16。**读取**时文件名解码策略见 §4。
- 不打包隐藏文件？**默认包含**（用户选择目录即全部），UI 明示；可在设置提供排除项（P2）。
- 敏感文件（密钥等）不特殊处理（用户责任）；日志不记路径。

### 3.7 密码处理

- 输入：密码输入框（默认掩码、可显示切换）；不写入设置（除非密码本 P1 且用户显式）；不写日志/诊断/崩溃转储/任务报告；内存 `Zeroizing`；任务结束清零；不进入 `AppEvent`（只有 `PasswordRequired` 事件，由 UI 回调 `resume_with_password` 提供）。
- 错误密码：`WrongPassword`（ZIP 可能表现为 CRC 失败，需区分"密码错"与"数据损坏"：AES 认证失败通常意味着密码错或数据损坏，UI 文案"密码错误或文件损坏，重试？"）；重试次数不限但每次重新派生。
- 密码提示：`password_hint()` 由格式层提供（不保证可信，仅展示）。
- 写密码：要求两次输入确认；强度提示（不强制）；AES-256 覆盖 ZIP/7z；ZipCrypto 不提供写入。
- P1 密码本：OS keychain 存储（不落明文），或会话内内存；绝不写日志。

### 3.8 预览安全（P1）

- 不执行任何归档内内容（无脚本/宏/HTML 渲染）；图片仅在内存解码，限制像素（如 4096×4096）与内存；文本限制字节数；hex 限制；解码器崩溃隔离在 worker（panic 转错误）；不把预览内容写入磁盘缓存（拖出缓存另论，见 §5）。

## 4. 文件名编码与本地化

- **ZIP 文件名**：`zip` crate 9.x 解码策略（UTF-8 标志位、或非 UTF-8 时按 CP437 或编码探测；`zip` 提供 encoding 选项）。设计：读取时检测 bit 11；否则用启发式（UTF-8 合法→UTF-8；GB18030 常用中文环境→可配置"中文编码回退"；默认 CP437 与 GB18030 均需用户可切换）。`ArchPath { raw, display, encoding }` 保留原始字节，**写回/展示**不丢信息；显示乱码时 UI 可切换编码（P1）。日文/韩文回退同理（Shift_JIS/EUC-KR 可选，P2）。
- **TAR**：GNU/PAX（UTF-8）或 ustar 字段；UTF-8/ASCII 为主，非 UTF-8 罕见；保留 raw。
- **7z**：UTF-16LE；转 Rust String（lossy 替换 lone surrogate）。
- **压缩输出**：始终 UTF-8（ZIP bit 11；TAR PAX）。
- **i18n**：界面 zh-CN（完整）、en（完整）；文案 key 管理；日期/数字按 locale；P2 其他语言。CPUI 内置 i18n（Fluent）可复用，但应用文案由自有 i18n 表管理（避免绑定 GUI 库的翻译机制——锁版本迁移成本）。

## 5. 跨平台抽象（`archive-platform`）

**目标**：三平台同一套上层行为；OS 差异封装为 trait/函数，可注入测试。

```rust
pub trait FileSystem {
    fn metadata_no_follow(&self, p: &Path) -> io::Result<Meta>;
    fn symlink_metadata(&self, p: &Path) -> io::Result<Meta>;
    fn available_space(&self, p: &Path) -> io::Result<u64>;
    fn atomic_replace(&self, tmp: &Path, dest: &Path, overwrite: bool) -> io::Result<()>;
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;
    fn create_dir_all_nofollow(&self, root: &Path, rel: &SafeRelPath) -> io::Result<()>;
    fn set_permissions_sanitized(&self, p: &Path, mode: Option<u32>) -> io::Result<()>;
    fn set_mtime(&self, p: &Path, t: TimeStamp) -> io::Result<()>;
    fn temp_root_for(&self, target: &Path, task: TaskId) -> io::Result<PathBuf>;
}
```

- **路径**：内部统一 `/` 分隔 + `SafeRelPath`；OS 路径转换（Windows `\`、长路径 `\\?\` 前缀按需、保留非法字符拒绝）；显示用 UTF-8 lossy；不将 `OsStr` 假定为 UTF-8（Unix 非 UTF-8 文件名的创建：P0 写入时源文件名非 UTF-8 → 转 lossy 并警告或跳过？设计：源文件名非 UTF-8 时用 lossy 替换并写入警告，且归档内标志为 UTF-8；P1 可考虑原字节存储——ZIP 允许非 UTF-8 名但不互操作，故默认 lossy + 警告）。
- **原子替换**：见 §3.5；`atomic_replace` 由平台实现（Windows `MoveFileEx/ReplaceFile`；Unix `rename`）。
- **临时目录**：同盘（target 下隐藏目录）；清理策略。
- **默认目录/配置目录**：`project_dirs`（或 `directories`/`dirs`）为 P1/P0 设置与日志目录（许可待核，04 §3）。
- **Shell/桌面集成**（P1，见 05 里程碑 M3）：
  - **Windows**：安装器写 HKCU 经典 verbs（"解压到…"）；Win11 顶层菜单需 Sparse MSIX 包（或 `IExplorerCommand` 注册；Ziplyn 用 Sparse MSIX + HKCU verbs 的思路可参考，不抄代码）[待验证 S-5]。注意 MSIX 签名/证书与安装体验；卸载清理。
  - **macOS**：`CFBundleDocumentTypes`（文件关联）、`Services`/`NSApplicationDelegate application:openFile:` 接收打开请求（CPUI 的 SingleInstance 不覆盖 "Open With"/Dock drop，需 Spike S-5）；Quick Actions（P1）；Dock 拖放到图标要验证。
  - **Linux**：`.desktop` MIME 关联 + 文件管理器脚本/扩展（Nautilus/Dolphin/KDE 差异）；`FileManager1` D-Bus 可选；AppImage 与 deb 两种分发的关联差异。
- **拖出缓存**：`~/.cache/kestrel/dragout/<taskid>/`（或 `dirs::cache_dir`）；退出/定时清理；磁盘空间检查。
- **打开文件（默认程序）**：`opener` crate（许可待核）。
- **单实例**：`cpui-desktop` SingleInstance（0.4.3，lib.rs 明确 Windows/macOS）；若 S-5 显示不满足文件关联打开，应用层另做单实例转发（平台相关，P1）。

### 5.1 打包与分发（`cargo-packager`，证据见 tech-research §1.4、§1.6）

| 平台 | 产物（P0） | 签名/公证 | 备注 |
|---|---|---|---|
| Windows 10/11 x64 | NSIS `.exe`（安装器）；可选 MSI（`wix`，P1） | Authenticode（证书待验证）；未签名可运行但有 SmartScreen 警告 | Sparse MSIX（Win11 菜单可选包）P1，需 MSIX 签名 |
| macOS 13+（arm64 优先，x64 待 CI 成本） | `.app` 打包为 dmg | Developer ID + notarytool 公证 + staple（证书待验证）；无证书则临时 ad-hoc，仅开发分发 | CPUI 0.4.3 平台要求 macOS 13+（Verified）；arm64/x86_64 构建 |
| Linux x86_64 | `.deb` + AppImage | 无签名（P1：GPG 发布签名/校验和） | 构建环境 glibc ≥2.28（Debian 10/AlmaLinux 8 或容器），避免高版本 glibc 符号；CJK 字体（fonts-noto-cjk）依赖需声明/检测 |

- **CI 矩阵**：Win/Mac/Linux 三平台构建；`cargo-packager` 在 Linux 用 AppImage 打包、Windows NSIS、macOS .app（打包多为平台原生）。[待验证 as of 2026-12-29：是否新增独立 `cpui-packager` 名称以 docs 为准]
- **更新**：P1/P2 可选"检查更新"（HTTPS 获取签名清单/校验和，用户可关闭；不自带后台服务）；`cargo-packager-updater` 评估但不默认启用。
- **可复现/供应链**：提交 `Cargo.lock`、`rust-toolchain.toml`（1.93.x）、构建脚本记录工具链版本；发布产物附 SHA-256；SBOM（cargo-cyclonedx）；第三方许可（cargo-about）。
- **NOTICE/商标**：分发 CPUI 需随附其 LICENSE 与 NOTICE/归属（渲染器源自 Winc 等）并遵守 TRADEMARKS（衍生分发改名政策）——由 cargo-about 生成并人工核对；不把 CPUI 名称作产品名。产品名 Kestrel 商标检索待验证。
- **纯 Rust 档分发**：`pure-rust` 构建（仅关闭/替换 C zstd；bzip2 已是纯 Rust）作为可选发布物（Linux musl 静态包候选），P0 仅构建验证，发布 P2。未过 S-8 时该档不含 zstd，分发页与"关于"页写明能力差异。

## 6. 日志/隐私与合规（与 02 §8、04 §5 一致）

- 默认无遥测、无广告、无账号；离线可用。
- 本地日志与导出诊断均脱敏；用户可一键清空。
- 许可：SBOM 两层许可（封装 vs 内嵌 C/C++）；默认构建不含 UnRAR 派生件；CI 的 `cargo-deny`/`cargo-audit`/自定义依赖树断言（04 §6）。

---

*修订记录见 [REVISION.md](./REVISION.md)。*
