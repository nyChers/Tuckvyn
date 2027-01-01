# 02 · 总体架构（v2.1）

- 版本：v2.1（2027-01-02，新增编解码核心复用分层与 suite 装配，详见 09；v2.0 rev4（2026-12-31，评审修订；rev4：密码本 v1.1、虚拟拖放所有权统一 tuckvyn-platform（D-R2-15..17）；第二轮：双模式 codec 端口、并行数据流、编辑/预览/拖出/原地解压、编码检测、壳集成与 MCP 的架构落点；rev2：按第二轮分析员证据与 00/01/06/07/08 rev2 对齐功能分档版本——编辑 P1 v1.1/P2 v2.0、MCP P2 v2.0、预览分档、拖出流式 P1 v1.1；rev3：共享纯 Rust 实现抽为 `tuckvyn-codec-common`（HP/PR 同源）、macOS 流式改 v1.1、每算法最优改目标选择待 S-COD 认证）；v2.1：`tuckvyn-codec-suite` 为模式装配/默认 provider、格式层只依赖 codec API、app 为产品装配根。
- 配套：[00-prd.md](./00-prd.md)｜[01-mvp.md](./01-mvp.md)｜[03-security-and-formats.md](./03-security-and-formats.md)｜[04-tech-selection.md](./04-tech-selection.md)｜[05-roadmap-and-testing.md](./05-roadmap-and-testing.md)｜[06-dual-mode.md](./06-dual-mode.md)｜[07-feature-plan.md](./07-feature-plan.md)｜[08-ai-delivery-plan.md](./08-ai-delivery-plan.md)
- 本文所有 trait/struct 为设计契约与签名级说明（非实现代码）；与 06 冲突处，双模式细节以 06 为准；与 07 冲突处，功能流程以 07 为准。

## 0. v2.0 修订摘要

1. **新增编解码端口层 `tuckvyn-codec`**：`CodecProvider` trait + `tuckvyn-codec-common`（共享纯 Rust 实现）+ `tuckvyn-codec-rust`（纯 Rust provider）+ `tuckvyn-codec-hp`（高性能 provider）+ `tuckvyn-codec-suite`（v2.1 模式装配/默认 provider）+ `tuckvyn-codec-conformance`（一致性套件）。**编解码核心产品无关、可被其他项目复用**：格式 crate 只依赖 API，provider 由参数注入；产品侧唯一依赖 suite 的是 `tuckvyn-app`。**同一种算法允许 HP/PR 选不同实现，但共享全部容器逻辑**。详见 06 与 09。
2. **两种构建变体**：HP（默认）与 PR（纯 Rust，一等变体）。旧 §2.1 的"标准构建 / pure-rust 档关闭 zstd"矩阵作废，替换为 §2.1 新矩阵（zstd 读在 PR 可用、写按能力；lzma 两模式 lzma-rust2；bzip2 两模式 libbz2-rs-sys）。**特性名以 06 §3 为准**（`mode-hp`/`mode-rust`）。
3. **并行**：v0.4 起非固实 ZIP/TAR 支持条目级并行（HP 与 PR 均适用），由应用层任务内的条目调度器驱动（`tuckvyn-app::parallel`），格式层不改接口；固实 7z 与 LZMA2 多线程压缩 v1.x 评估。旧"默认单线程流式、P1 再评估"作废。
4. **功能模块落点**（rev2 分档）：`tuckvyn-app::preview`（P0：文本/hex v0.3；P1：图片预览 v1.1；P2：媒体元数据 v2.0）、`tuckvyn-app::encoding`（P0，v0.3 自动/ v0.2 手动）、`tuckvyn-app::edit`（P1：ZIP v1.1 / P2：7z v2.0，原子重写）、`tuckvyn-app::dragout`（P0：v0.3 缓存 / P1：v1.1 Windows 流式、macOS 流式）、`tuckvyn-inplace`（P1 独立 crate，仅实验 PoC v1.1 / GA 门槛 v2.0）、`tuckvyn-shell`（壳集成抽象，Win 注册表/MSIX、macOS Services/Finder 扩展、Linux .desktop）、`tuckvyn-mcp`（P2，v2.0：只读+写，写默认关闭）；CLI 产品化（P0，v0.4 beta/v1.0 GA）。
5. **TaskKind/Phase/ErrorCode 扩展**：新增 `Edit/InPlaceExtract/DragOut/ExtractDetect` 等任务类型与 `Verifying`/`Committing` 阶段；错误码新增 `E_UNSUPPORTED_FEATURE`（能力门禁，如 PR 的 zstd 写）、`E_EDIT_*`、`E_PREVIEW_*`、`E_INPLACE_*`、`E_ENCODING_*`。
6. **编码检测数据流**：Reader 层新增 `NameDecoder`（手动/自动两路径，原始字节永不丢失；检测置信度与来源进入 `EntryMeta.name_source`），旧 `ArchPath{raw,display,encoding}` 语义扩展。
7. **修改入口语义**：旧 §4.3.7"替换/更新/删除 P2、P0/P1 不暴露入口"作废 → §4.3.7 改为编辑（P1：ZIP v1.1 / P2：7z v2.0）；RAR 只读并提示"转换为 ZIP/7z"；旧"AddSource 的 EntryRef 包内复制（P2）"→ 编辑重写器直接 raw-copy 未改条目（不经 add/EntryRef）。

## 1. 架构原则（v2.0）

1. **引擎与 UI 解耦**：`tuckvyn-app` 不依赖 CPUI；命令/事件、视图模型、任务队列可无头测试。UI 仅 CPUI 0.4.3。
2. **格式插件化**：`ArchiveReader`/`ArchiveWriter` trait + FormatFactory；格式 crate 只依赖 `tuckvyn-core` 与 `tuckvyn-codec`。
3. **安全在引擎路径**：格式层永不直接写最终目标；任何落盘经过 `tuckvyn-security`（ExtractPlan/AtomicCommit/name freeze）；拖出缓存、编辑临时包、in-place 暂存同样走安全层规则（03 §3.9–§3.11）。
4. **编解码实现可替换、能力可门禁**：同一算法通过 `CodecProvider` 提供；**声明能力 ≠ 实际可用**——每个压缩/解压入口先查 `CodecCaps`，不支持返回 `E_UNSUPPORTED_FEATURE` 并置灰，**不静默回退**到另一实现（06 §2/§6）。
5. **纯 CPU、有界资源、协作式取消、背压**；每任务内存预算固定，不按声明大小预分配。
6. **无静默降级**：降级必须显式、可发现、写进结果/报告/UI（如 RAR 路径 2、Linux 拖出缓存、PR zstd 写不可用、7z 写入条件 S-9）。
7. **可测试性与可复现**：契约测试、编解码一致性套件、外部工具对照矩阵、基准协议（05 §4 / 06 §5.1）。

## 2. Workspace 结构（v2.0）

```
rust-workspace (Cargo workspace, edition 2024, rust-version 1.93)
├── crates/tuckvyn-core          # 契约：模型、ArchiveReader/Writer trait、错误码、能力描述；无格式、无 IO 实现、无 UI、无编解码实现
├── crates/codec/                 # 编解码核心，产品无关、可复用（09）
│   ├── tuckvyn-codec             # API 契约：CodecId、CodecProvider trait、CodecCaps、CodecError；无实现、无 C、不依赖产品 crate
│   ├── tuckvyn-codec-common      # HP/PR 共享的纯 Rust 实现（lzma-rust2/bzip2/brotli/lz4_flex/RustCrypto/crc32fast + 流适配/错误映射），按算法 feature 可选；不含任何 C 绑定
│   ├── tuckvyn-codec-rust        # 纯 Rust provider：common + flate2(zlib-rs)/ruzstd；导出 RustCodec/provider()
│   ├── tuckvyn-codec-hp          # 高性能 provider：common + libdeflater/zstd C，按 S-COD 判定 C 覆盖 lzma/brotli/lz4；导出 HpCodec/provider()
│   ├── tuckvyn-codec-suite       # 【新，v2.1】模式装配/默认 provider：mode-hp 或 mode-rust 二选一，导出 provider()/caps()
│   └── tuckvyn-codec-conformance # 双 provider 一致性/差分测试套件（dev，publish=false；唯一直接依赖两者的 crate）
├── crates/tuckvyn-security      # 路径规范化与包含校验、ExtractPlan、配额、链接策略、临时文件/原子写、名称清洗、journal（in-place 用）、安全名冻结
├── crates/tuckvyn-platform      # OS 抽象：文件系统能力（fsync/rename/truncate/hole punch）、原子替换、锁、临时目录、可用空间、路径字节↔显示、拖放/剪贴板、OS keychain
├── crates/tuckvyn-format        # façade：按探测结果返回具体 Reader/Writer（feature gate + 参数注入 CodecProvider；不依赖具体 provider）
│   ├── tuckvyn-format-zip       # zip 容器（解压 deflate/压缩走端口；07 显示 zstd 读在 PR 走 ruzstd）
│   ├── tuckvyn-format-tar       # TAR + 单流包装(gz/bz2/xz/zst/lz4，经端口)
│   ├── tuckvyn-format-sevenz    # sevenz-rust2（容器与 LZMA2/bzip2/copy 纯 Rust；Zstd 经端口注入，六见 06 §4）
│   ├── tuckvyn-format-rar       # rars（默认候选/S-10）/ unrar（opt-in 路径2，不进默认分发；P0 只读）
│   └── tuckvyn-format-stream    # 单流压缩格式 (gz/bz2/xz/zst/lz4)
├── crates/tuckvyn-inplace       # 【新，P1，v1.1 仅实验 PoC（feature lowspace-poc，默认不含）】低磁盘原地解压：unit 规划、peak check、profile 内 journal + OS 身份绑定、resume/restore；GA 门槛 v2.0（07 §3.6）
├── crates/tuckvyn-shell         # 【新】壳集成抽象：verbs、文件关联、SFX 识别、launch 协议（平台实现分别在 apps/tuckvyn-desktop 下）
├── crates/tuckvyn-app           # 应用服务：AppService、命令/事件、任务队列、取消/背压、视图模型、设置、密码 broker、预览(P0/P1/P2)、编码检测(P0)、编辑(P1/P2)、拖出(P0/P1)、任务报告、诊断；**唯一依赖 tuckvyn-codec-suite 的产品 crate**，把 provider 注入格式工厂并转发能力
├── crates/tuckvyn-cli           # 产品 CLI（P0：v0.4 beta / v1.0 GA）：子命令、--json、退出码、--password-stdin、--allow-write
├── crates/tuckvyn-mcp           # 【新】MCP server（P2，v2.0：只读+写工具；写默认关闭、显式开启、每次确认+本地审计）
├── crates/tuckvyn-testkit       # 测试夹具、合成数据、恶意样本、兼容运行器、编码语料（dev）
└── apps/tuckvyn-desktop            # 唯一依赖 cpui = "=0.4.3" 与 cpui-desktop：视图、CPUI 适配、主题、i18n、壳集成（Win/macOS/Linux 平台实现）、拖出
```

**依赖方向**（只能向下；禁止反向与环）：

```
apps/tuckvyn-desktop ──► tuckvyn-app ──► tuckvyn-core
   │                    │  ├────────► tuckvyn-security ──► tuckvyn-platform
   │                    │  ├────────► tuckvyn-platform
   │                    │  ├────────► tuckvyn-codec-suite ──► tuckvyn-codec（API）
   │                    │  │                              └──► 选中 provider（mode-hp 或 mode-rust）
   │                    │  ├────────► tuckvyn-inplace（P1）──► tuckvyn-security, tuckvyn-format
   │                    │  ├────────► tuckvyn-format ──► tuckvyn-format-* ──► tuckvyn-codec（API）, tuckvyn-core
   │                    │  └────────► tuckvyn-shell（trait）
   │                    └──────────► (命令/事件模型定义在 tuckvyn-app)
   └──► cpui / cpui-desktop（仅此 crate；不依赖 tuckvyn-codec*）
tuckvyn-cli ──► tuckvyn-app（无 GUI）
tuckvyn-mcp ──► tuckvyn-app（无 GUI；路径白名单）
tuckvyn-codec-{hp,rust} ──► tuckvyn-codec + tuckvyn-codec-common（均不依赖对方；由 suite 二选一链接）
tuckvyn-codec-conformance ──► tuckvyn-codec-{hp,rust}（dev 专用，不进产品依赖图）
```

- `tuckvyn-core` 不依赖任何格式 crate、`cpui`、`std::fs` 写入、编解码实现；只含数据模型、trait、错误、能力枚举。
- `tuckvyn-codec` 只定义 trait/类型/能力/错误，不依赖任何具体实现与产品 crate；`tuckvyn-codec-hp` 与 `tuckvyn-codec-rust` **互不依赖**，二者都依赖 `tuckvyn-codec` 与 `tuckvyn-codec-common`（纯 Rust 实现：lzma-rust2 / bzip2 / brotli / lz4_flex / RustCrypto / crc32fast，按算法 feature 可选；HP = common + C 覆盖，PR = common + 纯 Rust 加速，共享实现不复制两份）。`tuckvyn-codec-suite` 拥有互斥 feature `mode-hp`/`mode-rust`，同一构建只链接一个 provider；`tuckvyn-codec-common` 不得依赖任何 06 §7.4 的 C 绑定 crate（CI 断言）。
- `tuckvyn-security` 不依赖格式 crate；输入是 `EntryMeta` + 目标根 + 策略，输出 `ExtractPlan`/判定。UI 与格式层都不得绕过。
- 格式 crate 只经注入的 `CodecProvider`（`tuckvyn-codec` API）取编解码器；**不得依赖具体 provider、不得在默认调用路径直接调用 C 后端**（06 §7.3 断言）。
- 外部项目复用编解码核心时只依赖 `tuckvyn-codec`（自行实现 provider）或 `tuckvyn-codec-suite`（获取默认内置 provider）；不得依赖 `tuckvyn-format-*` 或产品 crate（09）。
- `tuckvyn-app` 不依赖 `cpui`；`cargo test -p tuckvyn-app` 可在 CI 无头运行。
- `tuckvyn-desktop` 不直接调用 `tuckvyn-format-*`、`zip`、`sevenz-rust2`、`tuckvyn-codec*`；只调用 `tuckvyn-app`（C 能力查询/版本展示也由 app 转发）。
- `tuckvyn-inplace` 不依赖 `tuckvyn-app`；由 `tuckvyn-app` 的 `InPlaceExtract` 任务驱动（P1）。

### 2.1 能力与 feature 矩阵（v2.0，取代旧矩阵；细节以 06 §3/§4 为准）

**构建变体（模式 feature 由 `tuckvyn-codec-suite` 拥有并保持互斥，app/desktop/cli/mcp 只转发；`cargo build` 默认 HP；禁止 `--all-features`；命令示例见 09 §4.2）**

| feature | 含义 | 打包名 |
|---|---|---|
| `mode-hp`（default） | 按算法目标选择实现（待 S-COD 认证）；允许 C 编解码（06 §4）；默认 feature 为 `mode-hp` | `Tuckvyn`（默认，NSIS/dmg/AppImage） |
| `mode-rust` | 纯 Rust 编解码；零第三方 C/C++ 编解码 crate；zstd 读 via ruzstd、zstd 写不可用（直到 G4 达标） | `Tuckvyn-rust`（PR，一等变体） |
| `gui` / `cli` | **v2.1 取消这两个 feature**；桌面应用、CLI、MCP 均由包名（`-p tuckvyn-desktop` / `-p tuckvyn-cli` / `-p tuckvyn-mcp`）区分 | — |
| `tuckvyn-codec-conformance` 双 provider（仅 dev） | 同一进程链接双后端做差分基准/一致性测试；**不发布**，suite 不提供双后端 feature | — |
| `format-rar-rars` | rars 只读（P0 起始，过 S-10 后默认；未过→路径 2 opt-in unrar 组件） | — |
| `format-rar-unrar` | opt-in 路径 2（独立组件/显式启用；永不默认） | — |
| `backend-7z-cpp` | ❌ 永不默认；仅触发条件后评估 | — |

**每算法实现归属（构建期固定；细节见 06 §4）**

| 算法 | HP（默认） | PR（纯 Rust） | 说明 |
|---|---|---|---|
| Deflate | libdeflate（libdeflater；1.27） | flate2 + zlib-rs 0.6.10（`zlib-rs` backend） | 解压与压缩（level 1/6/9 最优）；两模式均不启用 zip 的 `deflate64`（v1.x 评估） |
| Zstd | C zstd 1.6.0（zstd 0.14.6） | 读：ruzstd 0.9.1（成熟后 libzstd-rs）；**写：v1.0 前关闭**（v0.4+ `zstd-rs` 0.1 不满足门槛） | PR 的 zstd 写能力由 `CodecCaps.zstd_encode` 门禁；06 §5.3 |
| LZMA/LZMA2/XZ | lzma-rust2 0.27（自述≥liblzma；若 S-COD-1 未达 → liblzma 0.4.9） | lzma-rust2 0.27 | 7z 容器两模式同实现；该算法纯 Rust 已是最优或等价 |
| BZip2 | libbz2-rs-sys 0.2.8（经 bzip2 0.6.1，纯 Rust；默认路径） | 同 HP | 6.10 S-COD 判定（6 倍速版本）未到，否则保持 G8 ≥100% 门槛 |
| Brotli | brotli 9.1.6（纯 Rust）；HP 是否切 brotli-sys 由 S-COD-5 判定 | brotli 9.1.6 | 仅用于 tar.br 扩展（v1.x）；ZIP 不写 Brotli（ZIPX 不做） |
| LZ4 | lz4_flex 1.0.1；HP 是否切 lz4-sys 由 S-COD-4 判定 | lz4_flex 1.0.1 | 帧格式，两模式均支持 |
| Store | 透传 | 透传 | — |
| AES / ZipCrypto / CRC | RustCrypto（aes/ctr/cbc/hmac/sha1/sha2/pbkdf2）+ crc32fast | 同 HP | 两模式一致；AES-NI 运行时探测 |

> 注：旧"pure-rust 档无 zst"作废——**PR 的 zstd 读可用（ruzstd）**、写不可用；HP 的 bzip2 已是纯 Rust，不再是 C 后端。PR 禁用的 crate 清单与许可断言见 06 §7.3 / AC-P-01。

## 3. 进程与线程模型（v2.0）

**单进程**（P0–P2）。不设后台守护进程。壳集成：Windows 经典动词/MSIX 入口、macOS Services/Finder 扩展、Linux .desktop 均以独立进程调用 `tuckvyn --extract ...`（或 MSIX 同二进制 CLI 模式），不复用正在运行的 GUI 进程状态；单实例锁（S-7）仅保证同一时刻一个 GUI（07 §3.3）。

```
┌───────────────────────────── 进程: desktop ──────────────────────────────────────────┐
│ UI 主线程（CPUI 事件循环/渲染/输入/DnD/文件对话框/壳扩展桥）                            │
│   │ Command(无阻塞)                               ▲ AppEvent(drain per frame)          │
│   ▼                                               │                                   │
│ AppController → TaskManager → bounded queue → Worker 池 N=min(4,max(1,cores-1))       │
│      │                          │                 │  每任务: Reader/Writer + 计划/安全   │
│      │                          │                 │   ▼                               │
│      │                          │                 │  格式 crate + CodecProvider        │
│      │                          │                 │  + 任务内条目并行池(≤min(4,cores-1))│
│      │                          └── EventChannel(bounded, 背压) ◄───┘                  │
│      │                                                                                │
│      ├── 预览服务（低优先级 worker 池；P0）                                             │
│      ├── 拖出缓存管理器（配额/LRU/清理；v0.3+）                                         │
│      ├── 编码检测（worker 内；v0.3 自动）                                               │
│      └── 设置/密码 broker（仅内存 + 可选 OS keychain）                                  │
└───────────────────────────────────────────────────────────────────────────────────────┘
```

- **UI 主线程**：仅 CPUI 渲染/输入/事件 drain/视图模型/拖放发起与壳桥接；禁止文件 IO、解压、格式解析、哈希、长计算（含预览解码、编码检测、拖出 prepare 内的解压）。目标单帧 ≤16.7ms。
- **Worker 池**：固定 `min(4, max(1, cores-1))`（可配 1–8）；任务队列有界（128）；每任务独占一个 worker；不默认 async/tokio。
- **任务内并行（v0.4 起；旧"默认单线程、P1 评估"作废）**：
  - 适用：非固实 ZIP（Deflate/Store 等可独立条目）、TAR（及 tar.gz 若为独立条目流不可并行——单流 tar.gz 不并行）；**不适用**：固实 7z、单大条目；LZMA2 多线程压缩 v1.x 评估。
  - 方式：`tuckvyn-app::parallel` 调度器按条目把 `open_entry → decode → 暂存写` 分派到任务内子池（上限 `min(4,cores-1)`），共享任务取消标志与配额原子计数；条目完成事件按序合并；错误/警告按条目汇总；预分配目标不按声明大小；全局内存预算不变（§7：每任务流式缓冲 4 MiB × 并行度 ≤16 MiB 的条目缓冲预算；超过则限流）。
  - 格式层接口不变（`ArchiveReader` 每实例单线程；并行由多个独立 Reader 实例或按条目解压实现，设计期决定：ZIP 用独立 central directory 读实例、按索引随机读本地头；TAR 预扫描偏移后按偏移读）；并行默认开启但遵守 AC-Q-04 门槛（≥1.6×）与内存预算；PR/HP 均适用。
- **取消**：`TaskHandle{ id, cancel_flag: Arc<AtomicBool> }`；每条目/每 64 KiB 块/每次解码调用后检查；取消为协作式，格式库不可中断长调用记入 05 §5 风险；条目并行时取消广播到子池。
- **背压**：事件通道有界 1024 条/4 MiB 估算；行/进度事件按批合并（10Hz）；列表事件不可丢。
- **线程安全**：Reader/Writer `Send` 不要求 `Sync`；每任务独占；AppService 命令通道单线程化；拖出缓存管理器由 app 层串行化。
- **进程退出**：取消所有任务、join 上限 2s、超时 abort；启动时清扫 `.tuckvyn-partial-*` 与过期拖出缓存；in-place journal 恢复仅在 `lowspace-poc` feature 下存在（v1.1 实验 PoC，由 `tuckvyn-inplace::recover` 检查 token/身份/校验和，07 §3.6）。
- **壳集成进程**：右键动词/扩展→`tuckvyn --extract <args>`（或 MSIX 入口）；参数经白名单/转义（无 shell 拼接）；不自动解压到默认目录（用"解压到 <包名>/"规则，07 §3.3）。

## 4. 任务模型、事件流与数据流

### 4.1 任务模型（`tuckvyn-app`）

```rust
pub type TaskId = u64;

pub enum TaskKind {
    Open { archive: PathBuf },                                       // 解析元数据/列
    Extract { archive: PathBuf, plan: ExtractRequest },
    Create { sources: Vec<SourceItem>, dest: PathBuf, spec: CreateSpec },
    Test { path: PathBuf },                                          // P0（v0.3 报告）
    Preview { archive: PathBuf, entry: EntryId, kind: PreviewKind }, // P0（文本/hex v0.3）；P1（图片 v1.1）；P2（媒体 v2.0）
    Hash { path: PathBuf },                                          // P1（v1.1）
    Edit { archive: PathBuf, ops: Vec<EditOp>, plan: EditPlan },     // P1（ZIP v1.1）；P2（7z v2.0）
    DragOut { archive: PathBuf, entries: Vec<EntryId>, mode: DragOutMode }, // P0（v0.3 缓存）；P1（v1.1 流式）
    OpenSystem { archive: PathBuf, entry: EntryId },                 // P2（v2.0 媒体/其他：有界缓存+系统打开）
    InPlaceExtract { archive: PathBuf, plan: InPlaceRequest },       // P1（v1.1 ZIP/TAR；v1.2 7z 评估）
    ReadStream { … },                                                // 内部辅助（拖出流式/预览）
}

#[derive(Clone)]
pub enum PreviewKind { Text, Hex, Image, Media, Unsupported }
pub enum DragOutMode { Cache, StreamPlatform }   // 运行期由平台能力/目标决定；Linux 仅 Cache
pub struct EditPlan { ops: Vec<EditOp>, rewrite: bool, raw_copy: bool } // raw_copy=true 表示未改条目原压缩字节复制

pub struct TaskSpec {
    pub id: TaskId,
    pub kind: TaskKind,
    pub priority: Priority,        // Interactive / Normal / Background(预览/哈希)
    pub password: Option<Zeroizing<Vec<u8>>>, // 仅存在于 worker 任务内；不序列化、不进日志
}
pub enum TaskState { Queued, Running, Cancelling, Done(TaskOutcome), Failed(TaskError), Cancelled }
```

- 任务 ID 单调递增；UI 持 `TaskId → 显示模型`。
- 密码：`PasswordRequired`（含 for_write/hint）→ `resume_with_password(task_id, secret)`；入队即转 `Zeroizing<Vec<u8>>`；不落盘不落日志；"记住在本次会话"仅内存（可选 keychain 密码本 v1.1，F-15 / K-1.1-06）。
- 调度：交互任务优先；预览/哈希最低；同目标目录任务与同归档编辑互斥（AC-S-08、AC-F-Edit-7）；预览/拖出与编辑并发时编辑使旧包句柄保持有效（重写新包后 rename，旧句柄继续读旧包）——设计说明：编辑提交后新任务需重新打开。
- 能力门禁在入队前/任务初始化时检查（`CodecCaps`、格式能力、S-9/S-10 开关）；不可用直接返回 `E_UNSUPPORTED_FEATURE` + UI 置灰/说明，不创建任务。

### 4.2 事件流（`AppEvent`）

```rust
pub enum AppEvent {
    TaskQueued { task: TaskId, kind: TaskKind },
    TaskStarted { task: TaskId, total_entries: Option<u64>, total_bytes: Option<u64> },
    RowsChunk { task: TaskId, rows: Vec<EntryRow>, more: bool },
    Progress { task: TaskId, phase: Phase, entries_done: u64, entries_total: Option<u64>,
               bytes_done: u64, bytes_total: Option<u64>, current: Option<String>, rate_bps: Option<u64> },
    PasswordRequired { task: TaskId, hint: Option<String>, for_write: bool },
    SecretProvided { task: TaskId, accepted: bool },
    ConflictDetected { task: TaskId, entry: EntryLocator, kind: ConflictKind, op: ConflictOp },
    ConflictResolved { task: TaskId, entry: EntryLocator, decision: ConflictDecision },
    EntryWarn { task: TaskId, entry: EntryLocator, code: ErrorCode, message: String },
    PreviewReady { task: TaskId, entry: EntryLocator, preview: PreviewPayload },   // 文本/hex/图片RGBA/媒体元数据
    EncodeGuess { task: TaskId, entry: EntryLocator, guess: Option<EncodingGuess> }, // 自动检测结果（v0.3）
    EditCommitted { task: TaskId, archive: PathBuf, summary: EditSummary },         // 编辑提交（rename 完成）
    InPlaceProgress { task: TaskId, unit: u64, units_total: u64, reclaimed_bytes: u64, phase: InPlacePhase }, // P1
    TaskFinished { task: TaskId, outcome: TaskOutcome },
    TaskFailed { task: TaskId, error: ArchiveError },
    TaskCancelled { task: TaskId },
    Toast { level: ToastLevel, text: String },
}

pub enum Phase { Probing, Listing, Planning, Extracting, Reading, Writing, Verifying, Hashing, Detecting, Rendering, Committing, Recovering, Finalizing }
pub enum ConflictKind { ExistingFile, ExistingDir, CaseCollision, NameCollision }
pub enum ConflictOp { Write, Rename, Skip, Overwrite, MergeDir }
pub enum ConflictDecision { Overwrite, Rename, Skip, ApplyToAll(Box<ConflictDecision>) }
pub enum InPlacePhase { Check, Extracting, Verifying, Truncating, Renaming, JournalCommit }
```

- 事件带 `task`；UI 按视图过滤。进度可丢旧值；列表/预览/警告不可丢。
- 事件通道满 → worker 阻塞（背压）；UI 每帧 drain 上限 500 条或 2ms。

### 4.3 关键数据流

#### 4.3.1 打开 / 浏览
1. UI `OpenPath`（菜单/对话框/拖入/CLI）→ `AppService::enqueue(Open)`。
2. Worker：`probe_format(path)`（magic + 扩展名，不读全文件）→ 构造 Reader（注入 `CodecProvider` 与 `NameDecoder` 配置）→ `list_entries()` 流式迭代，每 2,000 条或 50ms 发 `RowsChunk`。
3. 名称解码（`tuckvyn-app::encoding`，P0）：`bit11=1` 或字节合法 UTF-8 → UTF-8（来源 Utf8/Flag）；否则 v0.2 手动编码（默认 CP437 显示 + 来源，用户可切）；**v0.3 起自动**：`chardetng` + `encoding_rs`（GBK/GB18030/Big5/Shift-JIS/CP437/EUC-KR 候选），置信度 ≥0.75 才采用，否则回退 CP437 并标低置信；原始字节 `raw` 永不改写，切换编码仅重算 `display`（07 §3.2）。`EntryMeta.name_source` 记录来源与置信度。
4. UI 累积到 `ArchiveViewModel`（虚拟列表）；100k 条目内存预算见 §7。
5. 不支持格式/损坏 → `TaskFailed` 稳定错误码（`E_UNSUPPORTED_FORMAT`/`E_CORRUPT_*`）。

#### 4.3.2 解压（默认安全路径）
1. UI 收集请求（条目/全部、目标目录、冲突策略、是否校验、智能解压规则）→ `ExtractRequest` → 任务。**智能解压规则**（v0.3，07 §3.2）在应用层决定目标根与是否建夹：单顶层目录提升 / 否则 `<包名>/`；显式"解压到此处/到文件夹"不走智能规则。
2. Worker：元数据 → `tuckvyn-security::build_extract_plan(entries, target_root_fd, policy)` → `ExtractPlan { accepted, rejected, totals }`；名称/链接/路径规则 03 §3.1，拒绝即不改写。
3. 冻结规则：rejected 非空 → 拒绝这些条目并 `EntryWarn`，继续 accepted；全部被拒或致命 → Failed；无"忽略安全"模式。
4. 写入按 03 §3.5：可信锚点逐级 no-follow；私有暂存根 `.tuckvyn-partial-<task_id>` + `.tuckvyn-owner`；条目在暂存根内 `O_CREAT|O_EXCL|O_NOFOLLOW`（Win 句柄相对 + reparse tag==0）；路径预检不提供 TOCTOU 保护。
   - 流式读取 → 解码头/校验（CRC/HMAC）→ 计数 → 写暂存文件（0600，完成设去特殊位权限）；每块检查取消与配额；超配额任务级中止并删暂存根（不截断）。
   - 校验失败 → 该条目失败，删暂存文件、不提交，继续其余。
   - v0.4 起条目并行（§3）：每条目独立暂存写入，事件/校验/计数按序合并。
5. 提交段：冲突处理（`ConflictDetected`/`ConflictResolved` 或预置 `ConflictPolicy`）→ 从 root_fd no-follow 打开/创建目标父句柄并单条目 rename（03 §3.5 第 4 条）。
6. 失败语义（非回滚）：提交前失败 → 删除暂存根，旧文件不变；提交阶段失败/取消/强杀 → 已提交保留并逐条报告，未提交留待清扫，`CompletedWithWarnings`/`Interrupted`。
7. `TaskFinished(Completed{...})` 或 `CompletedWithWarnings`；清扫暂存根（仅匹配 `.tuckvyn-partial-*` 且 `.tuckvyn-owner` 合法）；UI 摘要+"打开目录"。

#### 4.3.3 压缩
1. UI：`CreateSpec { format, level, encrypt, solid(7z), … }`；能力门禁：所选算法在 PR 是否可写（如 zstd 写关闭→置灰）。
2. Worker：目标目录句柄相对 no-follow 创建私有临时 `<dest_dir>/.<dest_name>.tuckvyn-partial-<task_id>`；构造 Writer（注入 CodecProvider）；递归遍历来源（不跟随符号链接，跳过并警告，03 §3.6）；流式写入 + 节流进度；`Finish` 关闭并写中央目录/尾。v0.4 起非固实 ZIP/TAR 条目级并行压缩（§3）。
3. 自检：`verify_after_create` 默认对 ≤256 MiB 归档开启 → 原子 rename（`RENAME_NOREPLACE`/`ReplaceFileW`）；失败删临时包，旧目标不变。
4. 冲突：目标已存在 → 询问（覆盖/重命名/取消），绝不静默覆盖。
5. 结果摘要（条目数、字节、耗时、输出路径）。

#### 4.3.4 拖入（Drop-in，P0）
- CPUI 窗口拖入路径（0.1.0+ dropped files；S-3 验证 0.4.3 API）。
- 单归档文件 → 打开；多个/文件夹 → 作为压缩来源（默认）或可切换打开（对多归档不做隐式批量解压）。
- 目录递归在 worker；符号链接不跟随；循环（junction/硬链接）检测；深度限制。

#### 4.3.5 拖出（Drag-out；P0 v0.3 缓存 / P1 v1.1 Windows 流式与 macOS 流式 / Linux 缓存）
1. **缓存路径（v0.3 起所有平台基线）**：`tuckvyn-app::dragout` 把被拖条目按安全规则（复用 ExtractPlan 命名冻结）预解压到 `<cache>/dragout/<session>/<task_id>/`，配额默认 1 GiB（可配 256 MiB–8 GiB，S-4 校准）；CPUI `DragOut::files_later(count, prepare)` 的 `prepare` **只返回路径并登记清理**（0.4.3 在窗口线程同步执行），不在其中解压；会话结束/退出/LRU 清理。缓存目录属自有命名空间，不为每条目重复建目录树（保持原相对路径）。
2. **Windows 流式（P1，v1.1）**：`IDataObject`（`CFSTR_FILEDESCRIPTORW`/`CFSTR_FILECONTENTS`，`Tymed=TYMED_ISTREAM`）直接由归档条目提供 `IStream`，Explorer 读多少解码多少；不写临时文件（目标必需 `IStream` 时）；损坏条目使该文件流 `Read` 失败（目标显示失败，无半文件）；取消置位使流失败；每文件独立 reader 实例，solid/随机访问代价高时仍走流式（顺序读一遍）或回退缓存并提示（07 §3.5）。实现放 `apps/tuckvyn-desktop/src/dnd/windows_stream.rs`（`windows` crate COM 绑定，unsafe 受控），通过 `tuckvyn-app::dragout::open_stream(archive, entry)` 取流式读取。
3. **macOS 流式（v1.1，P1）**：`NSFilePromiseProvider` + `NSFilePromiseProviderDelegate`（文件 promise；`writePromiseToURL:completionHandler:` 内后台解码写 URL）；objc2 或小型 Swift shim（01/07：平台集成例外）；目标不接受 promise → 回退缓存。
4. **Linux**：GTK/Qt/Nautilus 无标准虚拟文件拖放协议（`text/uri-list` 为本地路径）；走缓存并在 UI 标注"已预解压到缓存"；不做 FUSE/虚拟挂载。
5. 失败/取消清理缓存；缓存目录防路径穿越；不在 `prepare` 内做长任务（硬约束）。

#### 4.3.6 预览（P0：文本/hex v0.3；P1：图片 v1.1；P2：媒体 v2.0）
- UI 选中条目 → `Preview { entry, kind }` 低优先级任务 → worker 打开归档读该条目，最多 `min(entry_size, limit)`：文本 1 MiB → 编码探测（§4.3.1 同源）+ 文本；hex 64 KiB；图片（P1，v1.1）按白名单 PNG/JPEG/GIF 首帧/WebP/BMP（BMP 为纯 Rust）解码到 RGBA，**限额 64 MP 像素/256 MiB 内存**（image 解码限 + 应用自检），不可限流则拒绝；不写盘；不渲染 HTML/不执行脚本；不预览 SVG。
- 大文件/不可预览 → "不可预览（过大/类型不支持）"；解码在 worker，结果经 `PreviewReady`（有界 payload；大图可降采样到屏幕尺寸内）。
- 媒体元数据（P2，v2.0）：MP3/MP4/OGG/FLAC（如 `symphonia` 元数据、MP4 `mp4` crate；选型 04 复核）读取时长/标签/编码参数；不播放；"用系统程序打开"走 `OpenSystem`：解压到有界缓存（≤256 MiB/≤10 文件，同拖出缓存配额）后以系统默认程序打开，MOTW 传播；缓存按配额清理。
- 预览/媒体缓存与拖出共用 `dragout` 缓存管理器（单一配额与清理器）。

#### 4.3.7 包内编辑（P1：ZIP v1.1 / P2：7z v2.0；原子重写）
1. UI：进入编辑模式（选中条目 → 删除/重命名/添加/替换；拖入或"添加文件"对话框）→ 生成 `EditOp` 列表 → `Edit { archive, ops }` 任务。
2. 能力/边界检查（07 §3.4）：格式可重写（ZIP/7z；TAR 仅能整体重写/不支持随机编辑→UI 置灰并说明）；分卷包拒绝编辑并说明解压后新建；加密包需密码；固实 7z 整块重写且恢复记录会丢失（明示）；RAR 拒绝并提示"转换为 ZIP/7z 后编辑"；名称规则（03 §3.3 冻结规则 + 重名/大小写冲突/目录冲突）在规划阶段全部预检并报 `E_EDIT_NAME_*`。
3. 重写器（`tuckvyn-app::edit`）：
   - 在旧包同目录创建临时新包 `.tuckvyn-partial-edit-<task_id>`（同盘以便原子 rename）；写容器头。
   - 按 ops 重排条目：未修改条目 **raw-copy**（ZIP：复制本地头+压缩数据不改压缩字节；7z：复制 coder 数据块；CRC/大小/加密参数原样）；新增/替换条目经 Write 路径（CodecProvider）流式写入；删除/重命名只改目录元数据（名称冻结规则校验通过后）。
   - `finish` 写中央目录/EOCD（或 7z 头）；完整性自检（重开读取目录 + 对新增/替换条目校验；raw-copy 条目校验不重解压时读目录 CRC）。
   - 提交：flush/fsync 临时包 → fsync 目录 → 原子 rename 覆盖旧包（Windows `ReplaceFileW`，POSIX rename）→ fsync 目录 → 发 `EditCommitted`；**旧包在 rename 前始终完整**；rename 后旧包不可恢复（除非用户自行备份或 03 §3.9 的 `.bak` 选项——v1.0 不默认留备份；改回旧内容由重做操作承担）。临时包清理在失败/取消时进行。
   - 并发/占用：旧包被其他进程锁定/无写权限 → 失败且旧包不变；编辑器持有旧包读句柄与目标目录锁（AC-F-Edit-7）；同包其他读任务继续读旧句柄。
   - 取消语义：rename 前任意时刻取消 → 删临时包，旧包不变；rename 完成后取消被忽略并报告成功（`EditCommitted`）。
   - 失败语义：任何阶段失败 → 旧包不变；临时包可能残留供诊断（启动清扫）。**不做原地字节修改**（非 in-place）。
4. 7z 差异：固实块重写（新增条目会改变固实块——属于"重写"，不算 raw-copy 未改块）；恢复记录（若有）不保留 → 结果提示"恢复记录已移除"；加密头（v2.0 不写加密头，读时保留密码参数）。v2.0 限定：单固实块、非分卷、非加密头；多卷/加密头/恢复记录边界见 07 §3.4。
5. TAR：不支持条目级编辑（流式格式）；"转换为 ZIP/7z"入口 P1。

#### 4.3.8 低磁盘原地解压（P1，v1.1 仅实验性 PoC、独立 `lowspace-poc` feature；GA 门槛 v2.0）
- **不进入默认解压路径**；v1.0 不含；v1.1 仅实验：独立 feature `lowspace-poc`（默认构建不含、入口隐藏），设置显式打开 + 二次确认（显示 check 预测、journal 位置（用户私有 profile）、不可恢复警告）；对不支持的归档/文件系统拒绝并解释（07 §3.6、03 §3.11）。普通解压路径与失败语义不变（失败时原包不变）。
- `check` 预演：峰值 = 未解压大小 + 最大不可分 unit + FS 分配单元/元数据常数 + 运行自身 sidecar + 保留余量（默认 ≥2 GiB 或可用空间 10% 取大），**保守过报（不低估；过报 ≤10% 初值，S-14 标定）**；可用不足则拒绝并回落普通解压。v1/v1.x 默认提供的 O6 空间预算预检（标准解压：归档 + 输出 + 余量 vs 可用，差多少 + 建议）在 `tuckvyn-app` 规划层，与 in-place 无关。
- 每 unit 流程：解压到 `.tuckvyn-inplace-<id>.part` → flush/fsync → 读回校验（CRC/认证）→ rename 最终名 → fsync 目录 → 原子写 journal（profile 目录；tmp→fsync→rename→fsync 目录；含 committed_len/archive 截断位置、版本、run_id、archive 身份、output 路径）→ fsync journal → **才** truncate 归档到该 unit 起点 → fsync 归档；循环。不变量与信任锚见 03 §3.11；崩溃后 `recover` 校验 token/身份/校验和后三选一：继续 / restore 为普通归档 / 放弃并保留剩余归档（不静默删数据）。
- 白名单（v1.1）：ZIP(stored/deflate 单文件、未加密) + 未压缩 TAR；7z 仅 v1.2 评估 spike；先拒绝清单（加密/链接/覆盖/跨盘/网络盘/云同步/分卷/压缩 tar/solid 7z/RAR/SFX/折叠名/保留名/重名/unit>可用 50%）见 03 §3.11/07 §3.6。输出字节与标准路径逐字节相同（AC-S-10）；GA 门槛在 v2.0（G1–G12 + A1–A12 全过），未过则 v1.1 不提供实验开关、永久不做。
#### 4.3.9 编码检测（v0.2 手动 / v0.3 自动）
- 检测器输入：名称原始字节 + 上下文（ZIP bit11、UTF-8 合法性、TAR 编码规则）；候选集 {UTF-8, GB18030(含 GBK), Big5, Shift_JIS, CP437, EUC-KR}；`chardetng` 给出候选与置信度（阈值 0.75，07 §3.2）；显示名由 `encoding_rs` 解码；**不确定时回退 CP437 + 来源标记**；用户可对单条目/整包切换编码，切换仅重算显示（不改 raw、不触发写盘）；失败/非法序列替换为 U+FFFD 并标 `EncodingIssue`。
- 检测在 worker（列表任务内或按需）；`RowsChunk` 携带 `encoding` 与 `name_source`；UI 列"名称编码"可排序列；设置中可关自动检测（默认开，v0.3）。
- 编辑/新建：写入名称用用户输入的 UTF-8（ZIP bit11=1）；编辑保留未改条目原始名称字节（raw-copy）；重命名写入按格式规则（UTF-8 + bit11 或 CP437），冲突检查。

#### 4.3.10 壳集成（v0.3 基础 / v1.0 增强，07 §3.3）
- `tuckvyn-shell` trait：`verbs()`、`install/uninstall`、`assoc_query`、`launch_args`；平台实现位于 `apps/tuckvyn-desktop` 平台模块。启动命令统一转 `tuckvyn --extract <archive> --to <dir> --smart|--here|--folder` 与 `--add <paths...>`；参数数组化，不经 shell；路径含空格/`&`/引号/Unicode 的用例进 AC-F-Shell-1..3。
- Windows：HKCU（`Software\Classes\*\shell\Tuckvyn`、`Directory\shell`、`Directory\Background\shell`、`CompressedFolder` 等）→ v0.3；Win11 顶层菜单 IExplorerCommand 通过签名的 Sparse MSIX（S-Shell-1 验证；不可行则经典菜单展开项，不阻塞）；卸载清理；文件关联（.zip .7z .rar .tar .gz 等）可被资源管理器/应用选中，v0.3 可选、v1.0 默认询问。
- macOS：Info.plist `CFBundleDocumentTypes`（v0.3）+ `NSServices`（服务菜单，v0.3）+ Finder 扩展（v1.0，SF 10）；用快照/动作而非默认应用劫持；`NSFilePromise` 仅拖出。
- Linux：`.desktop` + `Terminal=false` 动作 + 关联 mime；无 root 写入 `~/.local/share`；inode 安全相关（无）。

#### 4.3.11 CLI 与 MCP（P0）
- CLI（`tuckvyn-cli`，v0.4 beta / v1.0 GA）：子命令 `list/extract/create/test/info`（`edit` 随 ZIP 编辑 v1.1；`repair` v2.0）；`--json`（NDJSON，schema 版本化，字段契约见 07 §3.8）；退出码 0 成功、1 部分成功/警告、2 用法/参数、3 格式不支持、4 安全拒绝/权限；`--password-stdin`；写操作必须 `--allow-write` 且交互确认或 `--yes`；与 GUI 同 `tuckvyn-app` 服务，无分叉逻辑。
- MCP（`tuckvyn-mcp`，P2 / v2.0）：stdio JSON-RPC；只读工具 `list_archive/preview/info` 与写工具 `extract_archive/edit_archive` 同列 v2.0；写工具默认关闭、显式开启、每次调用确认 + 本地审计日志（04 §3）；路径白名单配置（目录前缀，规范化后校验）；输出上限（条目数/字节）；默认不访问网络。
- 两者都不改变核心路径：同一 AppService 无头 API，错误码统一。

## 5. 核心接口与数据模型（`tuckvyn-core` 与 `tuckvyn-codec`）

```rust
// ---------- 标识与路径 ----------
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct EntryId(pub u64);

#[derive(Clone, Debug)]
pub struct ArchPath {
    pub raw: Vec<u8>,          // 原始字节（ZIP 文件名原始字节；TAR header name 字节；永不改写）
    pub display: String,       // 解码后的展示名（可切换编码重算）
    pub encoding: NameEncoding,
    pub source: NameEncodingSource, // Flag / Utf8 / Auto / Manual / Fallback
}
pub enum NameEncoding { Utf8, Cp437, Gbk, Big5, ShiftJis, EucKr, Other(&'static str), Raw }
pub enum NameEncodingSource { FlagUtf8, ValidUtf8, Auto { confidence: u8 }, Manual, FallbackCp437 }
pub struct EncodingGuess { pub name: NameEncoding, pub confidence: u8, pub alternatives: Vec<(NameEncoding, u8)> }
pub struct EncodingIssue { pub entry: Option<EntryId>, pub raw_offset: u32, pub reason: &'static str }

#[derive(Clone, Debug)]
pub struct EntryMeta {
    pub id: EntryId,
    pub path: ArchPath,
    pub kind: EntryKind,             // File / Dir / Symlink{target} / Hardlink{target} / Other
    pub size: Option<u64>,
    pub compressed_size: Option<u64>,
    pub mtime: Option<TimeStamp>,    // 秒+nanos, UTC
    pub crc32: Option<u32>,
    pub method: Option<String>,
    pub encrypted: Option<EncryptionKind>,
    pub attributes: Attributes,
    pub is_solid: bool,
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
    pub supports_edit: bool, pub supports_raw_copy: bool, pub supports_split_write: bool,
    pub supports_parallel_entries: bool, // 非固实条目可并行
}
// 实际可用方法 = 上述静态能力 ∩ CodecCaps（运行期由所选 CodecProvider 决定）；写入口先门禁。

// ---------- 编解码端口（tuckvyn-codec；完整见 06 §2） ----------
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum CodecId { Store, Deflate, Deflate64, Zstd, Lzma, Lzma2, Xz, Bzip2, Brotli, Lz4, Aes128, Aes256, ZipCrypto, Crc32 }
pub trait CodecProvider: Send + Sync {
    fn id(&self) -> ProviderId;                        // Hp | Rust
    fn caps(&self) -> CodecCaps;                       // 每算法 解/压/流 支持
    fn deflate(&self) -> &dyn DeflateCodec;            // 以 trait 对象暴露；或按需 forze
    fn zstd(&self) -> &dyn ZstdCodec;
    fn lzma(&self) -> &dyn LzmaCodec;                  // LZMA/LZMA2/XZ
    fn bzip2(&self) -> &dyn Bzip2Codec;
    fn brotli(&self) -> &dyn BrotliCodec;
    fn lz4(&self) -> &dyn Lz4Codec;
    fn crypto(&self) -> &dyn CryptoCodec;              // AES-128/256, ZipCrypto, CRC32
}
// 注：具体子 trait 的流式签名见 06 §2；本处仅示边界。CodecCaps 每项含 decode/encode 支持与流式模式。

// ---------- 读取 ----------
pub trait ArchiveReader: Send {
    fn format(&self) -> FormatId;
    fn capabilities(&self) -> FormatCapabilities;
    fn len(&self) -> u64;
    fn entry(&self, id: EntryId) -> Result<EntryMeta, ArchiveError>;
    fn iter_entries(&mut self) -> Box<dyn Iterator<Item = Result<EntryMeta, ArchiveError>> + '_>;
    /// 打开某条目的解压流；不落盘、不信任声明大小。格式库内部经 CodecProvider 解码。
    fn open_entry(&mut self, id: EntryId) -> Result<EntryStream<'_>, ArchiveError>;
    /// 供拖出/并行读使用：返回独立读实例（ZIP：按中央目录 index 随机读；TAR：偏移）。默认不支持。
    fn open_entry_stream(&self, id: EntryId, password: Option<SecretBytes>) -> Result<Box<dyn EntryStream + Send>, ArchiveError>
    { Err(ArchiveError::UnsupportedFeature("concurrent stream")) }
    fn test(&mut self, sink: &mut dyn TestSink) -> Result<(), ArchiveError>;
    fn password_hint(&self) -> Option<String>;
}
pub trait EntryStream: Read { fn meta(&self) -> &EntryMeta; }

// ---------- 写入 ----------
pub trait ArchiveWriter: Send {
    fn format(&self) -> FormatId;
    fn add(&mut self, src: AddSource, spec: AddSpec) -> Result<(), ArchiveError>;
    fn finish(self: Box<Self>) -> Result<WriteSummary, ArchiveError>;
    fn abort(self: Box<Self>);
}
pub struct CreateSpec {
    pub format: FormatId,
    pub method: MethodChoice,        // Auto / Specific（实际可用性 ∩ CodecCaps）
    pub level: CompressionLevel,
    pub encrypt: Option<EncryptionSpec>,
    pub solid: bool,
}
pub struct EncryptionSpec { pub kind: EncryptionKind, pub password: SecretBytes }

// ---------- 格式注册/facade ----------
pub trait FormatFactory: Send + Sync {
    fn id(&self) -> FormatId;
    fn probe(&self, path: &Path, head: &[u8]) -> Option<ProbeScore>;
    fn open(&self, path: &Path, ctx: &OpenCtx) -> Result<Box<dyn ArchiveReader>, ArchiveError>;
    fn create(&self, path: &Path, spec: &CreateSpec, ctx: &CreateCtx) -> Result<Box<dyn ArchiveWriter>, ArchiveError>;
    fn capabilities(&self) -> FormatCapabilities;
}
pub struct OpenCtx { pub password: Option<SecretBytes>, pub read_only: bool, pub codec: Arc<dyn CodecProvider>, pub decode_hint: Option<DecodeHint> }
pub struct CreateCtx { pub temp_path: PathBuf, pub codec: Arc<dyn CodecProvider> }

// ---------- 安全（tuckvyn-security） ----------
pub struct ExtractPolicy {
    pub link_policy: LinkPolicy,            // RejectAll（03 §3.2）
    pub max_entry_bytes: u64,               // 64 GiB
    pub max_total_bytes: u64,               // min(可用空间-1 GiB, 500 GiB)
    pub max_entries: u64,                   // 1_000_000
    pub max_depth: u32,                     // 16
    pub ratio_warn: u64,                    // 1000
    pub preserve_mtime: bool,               // true
    pub sanitize_names: bool,               // false：冻结规则下为拒绝而非改名；保留字段作兼容（见 03 §3.3）
}
pub enum LinkPolicy { RejectAll }
pub fn plan_extract(entries: &[EntryMeta], target_root: &Path, policy: &ExtractPolicy) -> ExtractPlan;
pub fn validate_entry_path(entry: &EntryMeta, target_root: &Path, policy: &ExtractPolicy) -> Result<SafeRelPath, RejectReason>;
pub struct SafeRelPath { /* … */ }

// ---------- 编辑（tuckvyn-app::edit，P0） ----------
pub enum EditOp { Add { source: SourceItem, dest: ArchPath }, Replace { entry: EntryId, source: SourceItem }, Delete { entry: EntryId }, Rename { entry: EntryId, to: ArchPath }, Mkdir { path: ArchPath } }
pub struct EditSummary { pub ops_applied: u32, pub raw_copied: u32, pub rewritten: u32, pub bytes_in: u64, pub bytes_out: u64, pub warnings: Vec<EditWarning> }
```

**关键设计约束**

- 格式层不做路径安全检查：`open_entry` 只信任字节流；安全在 `tuckvyn-security` 与写入器。
- 格式层不写最终目标：Writer 写应用层给的临时路径；最终原子改名由 `tuckvyn-security::AtomicCommit` 完成（编辑临时包同）。
- 编解码实现经 `CodecProvider` 注入（格式层只依赖 `tuckvyn-codec` API，不调用任何全局函数）；格式层不得持有全局/静态 C 后端；`CodecCaps` 是唯一能力判定来源（静态 `FormatCapabilities` 用于未注入时的展示），产品经 `tuckvyn-codec-suite::caps()`（由 app 转发）取得。
- `tuckvyn-security` 的 `sanitize_names` 字段保留但默认为 false：名称规则见 03 §3.3（拒绝而非改名）；摘要中的字段名不再代表"清洗"。
- 密码：`SecretBytes`（Zeroize/ZeroizeOnDrop）传入；任务结束清零；不打印、不序列化；MCP/CLI 不把密码放进 argv。
- 路径规则与名称清洗细则见 03 §3；新增可执行位解析/权限、链接拒绝、ADS 拒绝等同样覆盖编辑与新写入路径。

## 6. 错误模型（v2.0 扩展）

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

- **稳定错误码**（`ErrorCode(&'static str)`，UI i18n/CLI 退出码/测试断言）：保留既有 `E_UNSUPPORTED_FORMAT`、`E_PASSWORD_REQUIRED`、`E_WRONG_PASSWORD`、`E_SECURITY_*`、`E_LIMIT_*`、`E_CORRUPT_CRC`、`E_IO_PERMISSION`、`E_CANCELLED`、`E_CONFLICT`；新增 `E_UNSUPPORTED_FEATURE`（含 codec 能力门禁，如 PR zstd 写）、`E_EDIT_NAME_*`（重名/大小写/保留名/目录冲突）、`E_EDIT_LOCKED`、`E_EDIT_UNSUPPORTED`（格式/分卷/固实边界）、`E_ENCODING_UNKNOWN`（仅提示，不是失败）、`E_PREVIEW_TOO_LARGE`、`E_PREVIEW_UNSUPPORTED`、`E_DRAGOUT_CACHE_FULL`、`E_INPLACE_UNSUPPORTED_FS`、`E_INPLACE_SPACE`、`E_INPLACE_UNIT`、`E_REPAIR_NOTHING`（P1）。
- **分层**：`PerEntry`（条目拒/失败，任务继续）vs `TaskFatal`（取消/磁盘满/配额/密码错误可重试/编辑占用/原地空间不足）；`TaskOutcome { extracted, skipped, rejected: Vec<EntryIssue>, warnings, edit: Option<EditSummary>, inplace: Option<InPlaceSummary> }`。
- **无跨 FFI panic**：worker 以 `catch_unwind` 边界包裹格式与编解码调用（v0.3 起 P0 加固），panic → `Internal`；FFI 后端最外层 `catch_unwind`；HP 的 C 代码每日/每周 ASan/UBSan 任务（06 §8）。
- **用户可行动**：错误文案含"怎么办"（如错误密码→重输；权限→换目录；不支持→说明 P 级/替代路径：`RAR 请用可选组件/转换为 ZIP`、`PR 构建不支持 Zstd 压缩，请改用 HP 构建`）；UI 展示错误码便于反馈。

## 7. 资源预算与限制（初值，待 S 校准）

| 资源 | 预算 | 说明 |
|---|---|---|
| 列表元数据 | 100k 条目 ≤ 200 MB | EntryMeta 紧凑；名称共享 Arc；S-1 实测；新增编码来源/置信度字段不显著增加（≤8 B/条） |
| 流式缓冲 | 每任务 ≤ 4 MiB（1 MiB 读 + 写 + 格式库内部） | 不按声明大小预分配；并行条目时每并发分片 ≤1 MiB 读+写，任务内总条目缓冲 ≤16 MiB（并行度 ≤4） |
| 事件通道 | 有界 1024 条 / 4 MiB 估算 | 背压阻塞生产者 |
| 进度节流 | ≤10 Hz/任务 | — |
| 列表批次 | 2000 条/批 或 50ms | UI 每帧 drain 上限 |
| 并发任务 | worker = min(4, max(1, cores-1)) | 预览/哈希低优先级；任务内并行另计（共享总预算） |
| 预览 | 文本 ≤1 MiB；hex ≤64 KiB；图片 ≤64 MP/≤256 MiB；payload ≤8 MiB（降采样） | 不执行内容；不预览 SVG；图片解码后释放 |
| 拖出/媒体缓存 | 默认 1 GiB（可配 256 MiB–8 GiB）；单文件媒体打开 ≤256 MiB/≤10 文件；LRU+退出清理 | S-4 校准；UI 显示已用/上限；磁盘不足时拒绝并提示 |
| in-place（P1，v1.1 仅实验 PoC，GA 门槛 v2.0） | 峰值 = 未解压大小 + 最大不可分 unit + FS 分配单元/元数据/运行 sidecar + 保留空间（≥2 GiB 或 10% 取大），保守过报（不低估；过报 ≤10% 初值） | 只读/网络盘/云同步/FAT32/exFAT/分卷/加密/压缩 tar/solid 7z/RAR/SFX/覆盖拒绝；journal 在用户私有 profile + OS 身份绑定（不信任归档旁 sidecar）；restore 可恢复 |
| 内存总量 | 空闲 ≤150 MB；常规操作 ≤300 MB（解压 1 GiB/100k 列） | AC-Q-01/Q-03；并行时按任务总预算限额 |

## 8. 可观测性与诊断

- **日志**：`tracing`（结构化、本地、滚动文件 `logs/`）；级别默认 `info`；**红线**：不记密码、不记归档内容；**默认 info 不记任何文件名/路径（含显示名/basename）**；显式 `debug` 才允许 basename（仍不记完整路径/密码）。字段：`task_id`、`phase`、`format`、`provider`（Hp|Rust）、`codec`、`bytes_done`、`entries_done`、`error_code`。
- **指标（本地）**：任务耗时、吞吐、队列深度、帧时间（调试覆盖 F3）、缓存已用/上限、编码检测命中率；不采集不上传。
- **诊断包**：用户主动导出：版本（含构建模式 HP/PR 与 G 表摘要）、OS、脱敏日志、最近任务摘要、设置（不含密码/路径可选）；不上传。
- **崩溃**：默认不上传；可选本地 dump；不收集内容。
- **编辑/原地审计**：编辑任务记录操作类型计数与结果（不记名称）；in-place journal 自身即审计记录；MCP 写工具（v2.0）写本地审计日志（操作、时间、路径白名单命中；不记密码）。
- **遥测政策**：默认零遥测；`telemetry` 特性不启用。

## 9. 可测试性与架构层面验证

- `tuckvyn-app` 无头测试：命令→事件序列断言（MockFs/真实临时目录 + `tempfile`）；覆盖 Open/Extract/Create/Test/Preview/Edit/DragOut/Encoding。
- **编解码一致性套件**（`tuckvyn-codec-conformance`）：唯一直接依赖两个 provider 的 dev crate；每算法 HP 与 PR 差分（同输入同参数 → 解压输出逐字节一致；压缩输出互解；非法输入错误一致）；G1–G12 基准；`cargo test` 两变体跑；详见 06 §5/§8 与 09。
- **格式契约测试**（`tuckvyn-testkit`）：打开/列表/流读取/取消/错误码/密码；外部工具兼容矩阵（05 §4.2）；编辑 raw-copy 字节一致性；7z 边界（S-9）。
- `tuckvyn-security` 表驱动：路径规范化/拒绝原因、名称冻结规则、临时根/提交/不跟随链接、in-place journal 崩溃矩阵。
- UI：CPUI 组件视图模型单测；手工清单覆盖 IME/DnD/对话框/高 DPI/100k 行/预览/编码切换/拖出到 Explorer 与 Finder/壳菜单。
- 并发/时间敏感路径确定性测试（可控阻塞流）：取消、背压、队列调度、并行合并、编辑互斥。
- 依赖断言：CI 脚本检查 Cargo.lock/`cargo tree`/二进制符号（PR 无系统 zstd 动态库等；06 §7.3）；许可/SBOM 分变体。

## 10. 未决项与风险（v2.0，详见 07 §8 复评 / 06 §9）

- **S-COD-0**（zip raw codec 接口/spike fork）是双模式代码量的最大变量（+1–2 周）；S-COD-1..5（lzma-rust2 是否保留 HP、libdeflate/brotli/lz4 许可与性能、libzstd-rs 成熟度、zstd-rs 0.1 可用性）。
- **S-9**（sevenz-rust2 写能力）决定 7z 创建/编辑的降级路径；**S-10**（rars RAR 边界）决定 RAR 只读的默认路径。
- **S-4**（CPUI 拖出/DnD 事件在 0.4.3 的细节）与 **S-Shell-1**（Win11 MSIX 顶层菜单签名与可用性）；S-2 已过（CPUI API 核对）。
- **S-14**（in-place 设计/安全评审）与 kill-point 矩阵；**S-12**（取消延迟）；**S-11**（弱口令预检）。
- **S-1/S-13**（100k 行内存/帧时间、编码检测语料准确率 ≥95%）。
- 未决：zstd 写（PR）是否走 zstd+rust-backend 预发布路径（S-COD-2）或 ruzstd 1.5.9 过门槛；Brotli/LZ4 的 HP 切换是否值得；7z 多卷/分卷写能力；Win11 顶层菜单不可行时经典菜单展开项是否满足"右键自然"；MCP 写工具白名单与确认 UX 细化。

---

*修订记录见 [REVISION.md](./REVISION.md)（v2.0 第 6 轮 + v2.1 codec 复用分层）。*
