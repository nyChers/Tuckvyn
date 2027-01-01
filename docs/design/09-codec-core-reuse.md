# 09 · 编解码核心分层与复用设计（v2.1）

> 版本：v2.1（2027-01-02，新增）· 状态：设计定稿候选，待实现期验证 · 关联：[02-architecture.md](./02-architecture.md) §2/§2.1、[06-dual-mode.md](./06-dual-mode.md) §2/§3/§7、[04-tech-selection.md](./04-tech-selection.md) 附录 A、[08-ai-delivery-plan.md](./08-ai-delivery-plan.md) K-0.1-04/05
> 本文只定义模块边界、命名、feature/版本/发布与验收口径，**不包含任何实现代码，也不创建 Cargo.toml**。双模式的算法选择与 benchmark 门槛仍以 06 为准；本文不改变任何 `mode-hp`/`mode-rust` 的能力承诺。

## 0. 结论摘要

1. **编解码核心是独立的产品无关层**：由 `tuckvyn-codec`（API 契约）、`tuckvyn-codec-common`（共享纯 Rust 实现）、`tuckvyn-codec-rust` / `tuckvyn-codec-hp`（两个 provider）、新增 `tuckvyn-codec-suite`（装配与默认 provider）、`tuckvyn-codec-conformance`（仅 dev 验证）六个 crate 组成；集中放在 `crates/codec/`，仍属于同一个 Cargo workspace。
2. **外部项目只依赖 `tuckvyn-codec` + 需要的 provider（或 suite）即可复用**，无需 `tuckvyn-app`/`tuckvyn-format-*`/UI/安全层的任何 crate。编解码器不处理路径、权限、配额、容器或 UI。
3. **装配与产品解耦**：格式 crate 只依赖 `tuckvyn-codec` API 并通过参数接收 `&dyn CodecProvider`；`tuckvyn-app` 是产品内唯一依赖 `tuckvyn-codec-suite` 的装配根，负责取 provider 注入格式工厂；桌面 CLI/MCP 仍只依赖 `tuckvyn-app`。
4. **门面归位**：原 `tuckvyn_codec()` 改为 `tuckvyn_codec_suite::provider()` 与 `tuckvyn_codec_suite::caps()`；provider 各自导出 `RustCodec`/`HpCodec` 与 `provider()`。
5. **feature 只属于拥有它的 crate**：`mode-hp`/`mode-rust` 由 `tuckvyn-codec-suite` 定义（默认 `mode-hp`，互斥），产品包（app/desktop/cli/mcp）转发；provider 的算法子 feature 默认 `full`；common 默认关闭、由 provider 按需启用。**suite 不提供双后端 feature**；双 provider 对比只在 conformance/bench 测试二进制中直接依赖两者。
6. 编解码 crate 独立版本线（从 0.1.0 起步），`tuckvyn-codec` API crate 是唯一稳定契约；common 虽发布但属内部实现，不承诺 API。发布前执行 crates.io 所有权核查与 `cargo package` 干跑（见 §6/§8）。

## 1. 目标与非目标

### 1.1 目标

- **可复用**：其他 Rust 项目可以只取一套编解码能力（例如只要 zlib-rs Deflate、或只要 HP 的 zstd 解码），通过稳定 trait 使用，不被产品数据结构、配置、文件系统或 UI 依赖拖入。
- **可替换**：同一算法的实现可按构建变体替换；调用方只认 `CodecProvider`/`CodecCaps`，不直接依赖 flate2/zstd/libdeflater 等具体 crate。
- **同源、可审计**：HP 与 PR 共享 `tuckvyn-codec-common` 中已有纯 Rust 实现，不复制两份；PR 的 C 断言、feature 断言与 SBOM 分变体继续成立。
- **产品侧装配单一**：产品只在一处决定“本构建用哪个 provider”，其余模块通过注入获得，不散落 `cfg` 分支。

### 1.2 非目标（本轮不做）

- **不把容器格式做成可复用库**：`tuckvyn-format-*` 依赖 `tuckvyn-core` 的数据模型（归档条目、安全元信息、错误码），仍视为产品内部层；如未来要开放 ZIP/TAR 等容器复用，另立设计，不在本次借 codec 之名提前承诺。
- **不提供 C ABI/动态插件**：没有运行时加载第三方 `.dll`/`.so` 的 codec 插件协议；Rust 编译期依赖是 v1.x 的唯一复用方式。
- **不提供运行时在 HP/PR 之间切换**（06 §3.2 不变）。
- **不新增第三方算法或改变现有性能/许可选择**；也不改变容器层“raw 流 + 端口”的 SPIKE-COD-0 验证义务。
- 本次不发布、不创建 Cargo 包、不写实现代码。

## 2. 分层与命名（v2.1 定稿口径）

### 2.1 crate 一览

| 层 | crate | 目录 | 职责 | 允许依赖 | 发布 |
|---|---|---|---|---|---|
| API 契约 | `tuckvyn-codec` | `crates/codec/tuckvyn-codec` | `CodecProvider`、`CodecCaps`、`CodecMode`、`CodecError`、`CodecEncoder`/`CodecDecoder` 及选项类型（AES/校验/并行接口）；不实现算法 | 仅 Rust 标准库与不引入本地代码的纯工具 crate；**不依赖**任何产品 crate、算法 crate、C 绑定 | 是（semver 契约） |
| 共享实现 | `tuckvyn-codec-common` | `crates/codec/tuckvyn-codec-common` | HP/PR 共用的纯 Rust 算法与流适配/错误映射：lzma-rust2、bzip2（libbz2-rs-sys）、brotli、lz4_flex、RustCrypto AES/ZipCrypto、crc32fast | `tuckvyn-codec` + 上述纯 Rust 算法 crate；按 feature 可选；**不含任何 C 绑定** | 是（内部实现，不承诺 API） |
| 纯 Rust provider | `tuckvyn-codec-rust` | `crates/codec/tuckvyn-codec-rust` | 把 common 的纯 Rust 实现与 flate2+zlib-rs（Deflate）、ruzstd（Zstd 读）组装为 `CodecProvider`；实现 `RustCodec`/`provider()` | `tuckvyn-codec` + `tuckvyn-codec-common`（按 feature）+ flate2/ruzstd（按 feature） | 是 |
| 高性能 provider | `tuckvyn-codec-hp` | `crates/codec/tuckvyn-codec-hp` | 在 common 基础上对 Deflate/Zstd 使用 libdeflate/zstd C；按 S-COD-3/4/5 结果可用 C 覆盖 LZMA/Brotli/LZ4；实现 `HpCodec`/`provider()` | `tuckvyn-codec` + `tuckvyn-codec-common`（按 feature）+ C 绑定（按 feature） | 是 |
| 装配/默认 provider | `tuckvyn-codec-suite` | `crates/codec/tuckvyn-codec-suite` | 按 `mode-hp`/`mode-rust` 二选一链接对应 provider；对外 `provider()`/`caps()`；不做算法、不做产品策略 | `tuckvyn-codec` + 被选中的 provider（optional，default-features=false，features=["full"]） | 是 |
| 一致性验证 | `tuckvyn-codec-conformance` | `crates/codec/tuckvyn-codec-conformance` | 同一向量集/互操作/属性/差分测试驱动任意 provider；内部基准 `bench-both` 使用双 provider | 两个 provider（dev）+ `tuckvyn-codec` + 测试工具 | 否（`publish = false`） |

**产品侧**（不在编解码核心内）：`tuckvyn-core`（归档契约）、`tuckvyn-security`、`tuckvyn-platform`、`tuckvyn-format`/`tuckvyn-format-*`、`tuckvyn-inplace`、`tuckvyn-shell`、`tuckvyn-app`、`tuckvyn-cli`、`tuckvyn-mcp`、`tuckvyn-testkit`、`apps/tuckvyn-desktop` 的名称不变。**名称变更史**：v2.0 的 `archive-*` 前缀已于 2027-01-02 全仓统一为 `tuckvyn-*`；本轮新增的只有 `tuckvyn-codec-suite`，其余为语义与 feature 归属调整，不重复改名。

### 2.2 目录结构

```
crates/
├── tuckvyn-core/                 # 归档契约（产品）
├── codec/                        # 可复用编解码核心（本设计）
│   ├── tuckvyn-codec/            # API 契约
│   ├── tuckvyn-codec-common/     # 共享纯 Rust 实现
│   ├── tuckvyn-codec-rust/       # PR provider
│   ├── tuckvyn-codec-hp/         # HP provider
│   ├── tuckvyn-codec-suite/      # 装配/默认 provider
│   └── tuckvyn-codec-conformance/# 仅 dev
├── tuckvyn-security/
├── tuckvyn-platform/
├── tuckvyn-format/  + tuckvyn-format-{zip,tar,sevenz,rar,stream}/
├── tuckvyn-inplace/
├── tuckvyn-shell/
├── tuckvyn-app/
├── tuckvyn-cli/
├── tuckvyn-mcp/
└── tuckvyn-testkit/
apps/
└── tuckvyn-desktop/              # 唯一依赖 cpui/cpui-desktop
```

> 物理分组（`crates/codec/`）只是可读性组织，不等于独立仓库或独立 workspace；版本线与 CI 仍由根 workspace 管理。是否独立仓库、是否拆分发布节奏归 §8 的待决项。

### 2.3 依赖方向（硬规则）

```
                         tuckvyn-codec  (API；无实现、无产品依赖)
                         ▲       ▲        ▲
          ┌──────────────┘       │        └───────────────┐
 tuckvyn-codec-common           │                 tuckvyn-codec-suite
   ▲              ▲              │                 (mode-hp | mode-rust)
   │              │              │                        ▲
 tuckvyn-codec-rust   tuckvyn-codec-hp ◄─────────────────┘ (optional, 只链接其一)
   ▲              ▲              ▲
   └──────┬───────┴──────────────┘
          │ conformance/bench 测试二进制直接依赖两者（仅 dev，不进产品）
          │
 tuckvyn-format-* ──► tuckvyn-codec（只依赖 API；provider 由参数注入）
          ▲
 tuckvyn-app ──► tuckvyn-codec-suite（装配根，取 provider 注入格式工厂）
          ▲
 tuckvyn-cli / tuckvyn-mcp / apps/tuckvyn-desktop
```

- **API 层无实现**：`tuckvyn-codec` 中不得出现任何具体压缩库类型、C 绑定、文件系统/网络/环境访问、全局可变状态、`unsafe`。
- **provider 互不依赖**：`tuckvyn-codec-rust` 与 `tuckvyn-codec-hp` 之间无依赖；两者只依赖 `tuckvyn-codec` 与 `tuckvyn-codec-common`（以及各自的算法 crate）。同一产品构建只编译/链接其一。
- **suite 极薄**：`tuckvyn-codec-suite` 只做 feature 选择与返回静态 provider 引用，不含算法、不读环境变量、不做运行时探测切换、不依赖任何产品 crate。
- **common 纯 Rust**：`tuckvyn-codec-common` 不得依赖 06 §7.4/§7.3 的 C 绑定 crate（`zstd-sys`、`libdeflater`、`brotli-sys`、`lz4-sys`、`liblzma-sys`、`bzip2-sys` 等）；HP 的 C 覆盖只在 `tuckvyn-codec-hp` 内。
- **格式层只认端口**：`tuckvyn-format-*` 不得依赖 `tuckvyn-codec-rust`/`-hp`/`-suite`，不得直接调用 `flate2`/`zstd`/`libdeflater`/`zip` 的压缩能力；从 `tuckvyn-app` 经 `FormatFactory`/`ArchiveReader::open` 注入 `&dyn CodecProvider`（或等价参数）。具体注入签名在 02 §5 的 `FormatFactory` 中保持设计级描述。
- **app 是装配根**：`tuckvyn-app` 调用 `tuckvyn_codec_suite::provider()` 取得 `&'static dyn CodecProvider`，再把它传给格式层；`tuckvyn-codec-suite` 不依赖 `tuckvyn-app`/`tuckvyn-core`/`tuckvyn-security`/`tuckvyn-format`。
- **UI/CLI/MCP 不直接依赖编解码**：`tuckvyn-desktop` 仍不依赖任何 `tuckvyn-codec*`；能力展示经 `tuckvyn-app` 的视图模型/能力接口转发。`tuckvyn-cli`/`tuckvyn-mcp` 从 app 取能力表（`--version --json` 输出一致）。
- **安全层无反向依赖**：`tuckvyn-security` 不依赖 codec，配额/取消包装由 app/格式层在 I/O 管道外层完成（06 §2.2 不变）。
- **外部复用**：外部项目只允许依赖 `tuckvyn-codec` + `tuckvyn-codec-rust`/`-hp`（或 `tuckvyn-codec-suite`）；不得要求它们依赖 `tuckvyn-app` 或任何产品 crate。

## 3. 编解码 API 契约（与 06 §2.2 一致，不重复全文）

- `CodecProvider: Send + Sync + 'static`，`CodecCaps` 为其能力声明；方法签名维持 06 §2.2：Deflate/Zstd/LZMA2/XZ/BZip2/Brotli/LZ4 block/frame、AES、ZipCrypto、校验、并行可选能力。**本轮不变更 trait 方法**，只调整门面和 feature/模块归属。
- `CodecMode { HighPerformance, PureRust }` 仍随 `CodecCaps` 暴露；它是**构建/实现声明**，不是安全认证。第三方自行实现 provider 时须如实声明（含 C 实现的应报 `HighPerformance`；纯 Rust 报 `PureRust`）；产品默认只构建两个自有 provider，不加载第三方实现。
- 能力的唯一事实源是 `caps()`；某个算法 feature 未开启时，对应能力为 `false`，对应构造方法返回 `CodecError::Unsupported`（错误文案不含具体压缩库细节；产品将其映射为 `E_UNSUPPORTED_FEATURE`），**不静默回退到另一个 provider**。
- `CodecEncoder`/`CodecDecoder` 仍为 `Write`/`Read` + 显式 `finish()`；`finish()` 未成功不得提交；不接触路径与文件系统。流/取消/配额包装在产品侧。
- 公共 API 中的 `CodecCaps`、`CodecError`、选项结构在出现新增字段/变体时按 semver 处理；设计上建议 `#[non_exhaustive]`（供实现期评审确认，不改变现有字段）。
- 门面函数：
  - `tuckvyn_codec_suite::provider() -> &'static dyn CodecProvider`（本构建选中的 provider）
  - `tuckvyn_codec_suite::caps() -> CodecCaps`（等价于 `provider().caps()`）
  - `tuckvyn_codec_rust::provider()` / `tuckvyn_codec_hp::provider()`（直接依赖 provider 时的入口）
  - 具体类型 `RustCodec`/`HpCodec` 实现 `Default`/`new()`，供测试与基准构造；推荐外部优先用 `provider()`。
  - 原 `tuckvyn_codec()` 这一产品级混称门面**取消**（不再在任何 crate 中出现）；产品只经 suite 取 provider，格式层只经 trait 使用。

## 4. feature 模型（Cargo feature 只属于定义它的包）

> 下表中的 feature 名是**公开契约的一部分**（外部项目会用），改名需按 semver 处理。依赖版本与算法选择沿用 04 附录 A/06 §4；此处只写归属与开关，不复制全部版本号。

### 4.1 矩阵

| crate | feature | 默认 | 含义/门禁 |
|---|---|---|---|
| `tuckvyn-codec-common` | `lzma` / `bzip2` / `brotli` / `lz4` / `crypto` / `checksum` | 空 | 按算法启用 shared 实现；provider 按需开启；**不得**出现 C |
| `tuckvyn-codec-rust` | `deflate` | `full` | flate2 + zlib-rs；纯 Rust |
| | `zstd` | `full` | ruzstd 只读；写关闭直到 G4（`zstd_encode=false`）；G4 达标后的候选路径按 06 §5.3 替换，不提前改变 caps |
| | `lzma` / `bzip2` / `brotli` / `lz4` / `crypto` | `full` | 打开 common 对应能力；`crypto` 同时开 `checksum` |
| | `full`（默认） | `default = ["full"]` | `deflate,zstd,lzma,bzip2,brotli,lz4,crypto` |
| `tuckvyn-codec-hp` | `deflate` | `full` | libdeflater（libdeflate C） |
| | `zstd` | `full` | C zstd |
| | `lzma` / `bzip2` / `brotli` / `lz4` / `crypto` | `full` | shared 纯 Rust（common）；`crypto` 同时开 `checksum` |
| | `lzma-c` / `brotli-c` / `lz4-c` | 非默认 | 仅在 S-COD-3/5/4 判定通过后，把对应算法从纯 Rust 覆盖为 C；与同名纯 Rust feature 互斥；`full` 在判定通过后改选 C 变体（版本记录中注明），未通过不得启用 |
| | `full`（默认） | `default = ["full"]` | 当前默认 `deflate,zstd,lzma,bzip2,brotli,lz4,crypto` |
| `tuckvyn-codec-suite` | `mode-hp`（默认） | `default = ["mode-hp"]` | 仅链接 `tuckvyn-codec-hp`（`default-features=false, features=["full"]`） |
| | `mode-rust` | 非默认 | 仅链接 `tuckvyn-codec-rust`（同上） |
| | 互斥 | — | 两者同时开启或都不开启 → `compile_error!`；**不提供** `bench-both` 之类的双后端 feature |
| `tuckvyn-app` | `mode-hp`（默认） | `default = ["mode-hp"]` | 转发 `tuckvyn-codec-suite/mode-hp` |
| | `mode-rust` | 非默认 | 转发 `tuckvyn-codec-suite/mode-rust`；互斥由 suite 强制（app 同时 `compile_error!` 给更早报错） |
| `tuckvyn-desktop` / `tuckvyn-cli` / `tuckvyn-mcp` | `mode-hp`（默认） / `mode-rust` | 默认 hp | 各自转发 `tuckvyn-app/mode-*`；产品包不再有 `gui`/`cli` feature（见 §4.3） |
| `tuckvyn-format-*` | 无 variant feature | — | 只依赖 API；不按 mode 编译分支 |
| `tuckvyn-codec-conformance` | 无 variant feature（dev） | — | 直接依赖两 provider；`publish = false`；不参与产品依赖图 |

### 4.2 关键约束（工程上必须写进 Cargo/CI 的）

- **default-features 的传递**：`tuckvyn-app`、`tuckvyn-desktop`、`tuckvyn-cli`、`tuckvyn-mcp` 对下游依赖（app/suite）使用 `default-features = false`，由自身 `mode-hp`/`mode-rust` 明确开启；suite 对 provider 使用 `default-features = false, features = ["full"]`，避免套件默认再拉出另一个模式。示意：

```toml
# crates/codec/tuckvyn-codec-suite/Cargo.toml（示意，不落盘）
[features]
default = ["mode-hp"]
mode-hp = ["dep:tuckvyn-codec-hp"]
mode-rust = ["dep:tuckvyn-codec-rust"]

[dependencies]
tuckvyn-codec = { path = "../tuckvyn-codec" }
tuckvyn-codec-hp = { path = "../tuckvyn-codec-hp", optional = true, default-features = false, features = ["full"] }
tuckvyn-codec-rust = { path = "../tuckvyn-codec-rust", optional = true, default-features = false, features = ["full"] }
```

```toml
# crates/tuckvyn-app/Cargo.toml（示意）
[features]
default = ["mode-hp"]
mode-hp = ["tuckvyn-codec-suite/mode-hp"]
mode-rust = ["tuckvyn-codec-suite/mode-rust"]

[dependencies]
tuckvyn-codec-suite = { path = "codec/tuckvyn-codec-suite", default-features = false }
```

```toml
# apps/tuckvyn-desktop/Cargo.toml（示意）
[features]
default = ["mode-hp"]
mode-hp = ["tuckvyn-app/mode-hp"]
mode-rust = ["tuckvyn-app/mode-rust"]

[dependencies]
tuckvyn-app = { path = "../../crates/tuckvyn-app", default-features = false }
```

- **命令口径**（产品构建；在仓库根执行）：

```text
# HP（默认）
cargo build --locked -p tuckvyn-desktop --features mode-hp
cargo build --locked -p tuckvyn-cli --features mode-hp
# PR（纯 Rust）
cargo build --locked -p tuckvyn-desktop --no-default-features --features mode-rust
cargo build --locked -p tuckvyn-cli --no-default-features --features mode-rust
```

  - `cargo test --workspace`（默认 HP）用于常规回归；PR 的测试/构建必须按产品包显式选 `--no-default-features --features mode-rust`。
  - **禁止使用 `--all-features`**（会把 suite 的 `mode-hp` 与 `mode-rust` 同时打开而触发 `compile_error!`）；CI 脚本与贡献者文档必须写明。若某工具需要 `--all-features` 的 lint，需排除 suite/产品包或逐包执行。
  - 一个产品内不得混用两种模式：同一发布物的 desktop/CLI/MCP 使用同一组 `mode-*` 构建；安装包只携带一致模式的产物。
- **provider 的 feature 组合**：外部可用 `default-features=false, features=["deflate"]` 只编所需算法；provider 必须能对未启用算法正确给出 `caps=false` 与 `Unsupported`（不是链接失败）。`full` 是 provider 的默认，等同于当前产品所需全部算法；`lzma-c`/`brotli-c`/`lz4-c` 与纯 Rust 同名 feature 的互斥在 provider 内 `compile_error!` 或由设计保证二选一（实现期评审决定），且不得被 `full` 自动同时拉入。
- **common 默认空**：`tuckvyn-codec-common` 无默认算法；它不对外提供“一键全开”的承诺（`full` 只定义在 provider）。这样任何外部/内部构建都不会因依赖 common 而隐式带入全部算法。
- **为什么把 Brotli/LZ4 放入 common**：HP 默认也使用纯 Rust 的 Brotli/LZ4（是否切 C 由 S-COD-5/4 判定），若只放在 PR provider，HP 会缺这两个能力或被迫重复依赖；放入 common 后 HP/PR 同源，与 06 §4 表格一致。这是对 v2.0 “common 仅 lzma/bzip2/crypto/crc”的修正，已同步 06 §2.1/§3.1。
- **复用边界检验**：产品包 `tuckvyn-app` 不得把 provider 的具体类型写进公开 API（其公开 API 只出现 `tuckvyn-codec` 类型，若需要暴露 provider 选择结果则用能力表/视图模型）；`tuckvyn-codec` 不依赖任何算法 crate。

### 4.3 产品包装 feature 清理

- v2.0 表格中的 `gui`/`cli` feature 在本轮取消：`tuckvyn-desktop` 始终是桌面 GUI 包，`tuckvyn-cli`/`tuckvyn-mcp` 始终各有自己的二进制包；用包名（`-p`）区分产物，而不是再用 feature 开关。`format-rar-rars`/`format-rar-unrar`/`backend-7z-cpp` 仍按 02 §2.1/04 口径归格式与 opt-in 组件，不在本轮 codec feature 范围内。
- PR 的构建声明不受影响：`mode-rust` 下产品依赖图零第三方 C/C++ 编解码 crate；`tuckvyn-codec-conformance`/bench 的双 provider 二进制不是产品产物，不得随安装包发布。

## 5. 外部项目复用方式

### 5.1 只使用纯 Rust Deflate

```toml
[dependencies]
tuckvyn-codec = "0.1"
tuckvyn-codec-rust = { version = "0.1", default-features = false, features = ["deflate"] }
```

```rust
use tuckvyn_codec::CodecProvider;

let codec = tuckvyn_codec_rust::provider();
let caps = codec.caps();
assert!(caps.deflate_encode && caps.deflate_decode);
// 其余算法 caps 为 false；构造对应编解码器会返回 CodecError::Unsupported。
```

### 5.2 只要高性能 Deflate + Zstd（HP）

```toml
[dependencies]
tuckvyn-codec = "0.1"
tuckvyn-codec-hp = { version = "0.1", default-features = false, features = ["deflate", "zstd"] }
```

### 5.3 需要“按构建变体一键装配”（等价于产品使用的默认 provider）

```toml
[dependencies]
tuckvyn-codec-suite = { version = "0.1", default-features = false, features = ["mode-rust"] }
# 默认（不写 default-features=false）为 mode-hp；外部如要纯 Rust 必须显式关闭默认。
```

```rust
use tuckvyn_codec::CodecProvider;

let codec = tuckvyn_codec_suite::provider();
let caps = codec.caps(); // mode 为 PureRust 或 HighPerformance，与构建一致
```

### 5.4 外部使用须知

- 本核心**只做算法与流**：不负责归档容器、路径安全、解压配额、取消传播、落盘；这些须由调用方实现（产品内由 `tuckvyn-format-*` + `tuckvyn-security` + `tuckvyn-app` 承担）。
- 复用方应把 `CodecError` 映射为自身错误；不要依赖 C 库的原始错误文本。`backend_ids` 仅作为诊断/展示信息，不是稳定标识。
- 外部项目若自行实现 `CodecProvider`（实验性），需自行承担正确性/安全与许可；产品不加载外部 provider 动态库。
- 版本兼容：`tuckvyn-codec` 与 provider 的 minor 版本必须匹配发布矩阵；同 minor 内允许 patch 独立升级，跨 minor 升级需一并更新。具体矩阵随 0.1 发布写入各 crate README。

## 6. 版本、发布与许可

- **版本线**：codec 家族从 `0.1.0` 起步，共享版本号（API/common/rust/hp/suite 同版本发布；conformance 不发布）；产品（`tuckvyn-app`/桌面/CLI）使用独立产品版本线，二者不必同号；04 附录 A 的依赖以发布时 lock 为准。
- **稳定契约**：仅 `tuckvyn-codec` 的公共 API 与 provider/suite 的公共入口、feature 名视为对外契约；`tuckvyn-codec-common` 虽然发布（crates.io 需要依赖可达），但按内部实现对待（crate 文档标注“实现细节，不承诺 API”），版本可随家族一起跳。provider 的 `HpCodec`/`RustCodec` 公共类型如无必要可收窄，优先暴露 `provider()`。
- **发布顺序**：`tuckvyn-codec` → `tuckvyn-codec-common` → `tuckvyn-codec-rust` / `tuckvyn-codec-hp` → `tuckvyn-codec-suite`；每个包 `cargo package`/`cargo publish --dry-run` 通过后才可发布，依赖用 crates.io 版本（发布包不得依赖本地 path，path 仅用于工作区示意）。发布前核对 crates.io 名称所有权/可用性（`tuckvyn-*` 命名已定；所有权检查列入 v0.1 任务，若被占用则由 Lead 决策备用命名，**不改变内部模块语义**）。
- **许可**：每个 crate 带自己的 `LICENSE`/`NOTICE`（或工作区统一文本的副本）与来源声明；HP 追加的 libdeflate/zstd 等 C 许可与纯 Rust 许可分变体列出；SBOM 按 provider/构建变体生成（06 §7.1）。发布包与产品包一样遵守 bzip2-1.0.6 的署名/NOTICE 义务。
- **MSRV**：与全仓一致 `rust-version = "1.93"`；provider 的算法 crate 不得抬高 MSRV 而不评审（04 §4 的 MSRV 策略同样适用）。
- **文档**：`crates/codec/README.md`（编解码家族总览与对外复用入口）与各 crate 的 `README.md`/rustdoc 随 v0.1 实装补齐；根 README 只描述产品定位，不重复内部版本细节；`docs.rs` 文档中 API crate 的示例必须可编译。

## 7. CI 与验收

### 7.1 CI 检查清单（落进 05 §4.6 与 08 WBS 的 K-0.1-04/05）

1. **依赖方向断言**（`cargo tree -p … -e normal` + 脚本；可用 `cargo-deny ban`/自研脚本）：
   - `tuckvyn-codec`：无任何算法/产品/本地代码 crate；
   - `tuckvyn-codec-common`：无 C 绑定、无产品 crate；
   - `tuckvyn-codec-rust`：无 C 绑定、无产品 crate；
   - `tuckvyn-codec-suite`：只含被选中 provider；HP/PR 各自只出现对应 provider；
   - `tuckvyn-format-*`：只依赖 `tuckvyn-codec`（API）与 core，无具体 provider/suite/算法 crate；
   - `tuckvyn-security`：不依赖 codec；
   - `tuckvyn-desktop`：不直接依赖任何 `tuckvyn-codec*`；
   - 产品 PR 构建（desktop/cli/mcp，逐包 `mode-rust`）：零 C/C++ 编解码依赖；`tuckvyn-codec-conformance` 不在依赖图。
2. **feature 组合矩阵**：`common` 每个算法 feature 单独编译；provider 每个算法 feature 单独编译（验证 `caps=false` 与 `Unsupported`）；两个 provider 的 `full`；suite `mode-hp`/`mode-rust`；app/desktop/cli/mcp 的两种转发；suite 双开/双关的 fail 编译测试（`trybuild` 或独立脚本断言 `compile_error!`）；**不运行 `--all-features`**。
3. **外部消费者冒烟**：在 CI 建一个不依赖任何产品 crate 的 `examples/external-consumer`（或 conformance fixture）分别以 `tuckvyn-codec-rust`（子集与 full）、`tuckvyn-codec-hp`、`tuckvyn-codec-suite`(hp/rust) 编译并通过各自能力断言；可另加 `cargo public-api` 检查 provider 公共 API 未泄漏算法 crate 类型。
4. **打包门禁**：`cargo package -p <每个发布的 codec crate>` 通过（含 README/license 字段、path 依赖已替换为 registry 版本）；发布前 `--dry-run`；这是 v0.1 的验收项，未通过不得正式发布。
5. **一致性与安全**：`tuckvyn-codec-conformance` 覆盖两 provider（同一向量集、互解、拒绝一致、`finish()` 语义）；`cargo tree -e features` 保存到 CI 工件；SBOM 分 provider。
6. **文档/版本**：每个发布 crate 的 `Cargo.toml` 包含 `version`/`edition`/`rust-version`/`license`/`repository`/`description`；家族版本一致；`cargo doc --no-deps` 成功。

### 7.2 验收标准（供 01/05/06 追踪）

- **AC-REUSE-01（分层）**：§2.3 全部依赖规则由 CI 自动断言；`tuckvyn-codec` 的依赖树中无算法/产品 crate；产品 PR 依赖图无 C 编解码 crate。
- **AC-REUSE-02（可复用）**：仅依赖 `tuckvyn-codec` + 一个 provider（或 suite）的示例工程可编译、可构造所选算法、未选算法返回 `Unsupported`；不依赖 `tuckvyn-app`/`tuckvyn-format-*`。
- **AC-REUSE-03（装配唯一）**：格式 crate 只经注入获得 provider；`tuckvyn-app` 是唯一依赖 suite 的产品 crate；`tuckvyn-desktop` 不依赖任何 codec crate；`tuckvyn-codec-suite` 不依赖产品 crate。
- **AC-REUSE-04（feature 互斥）**：suite 的 `mode-hp`/`mode-rust` 各能独立构建，双开/双关编译失败且错误信息明确；产品包转发正确；`--all-features` 禁用在贡献者文档与 CI 中可见。
- **AC-REUSE-05（能力门禁）**：provider 关闭某算法 feature 时 `caps=false` 且调用返回 `Unsupported`（不链接失败、不静默回退）；`full` 默认能力与 06 §4 表一致（PR 的 `zstd_encode=false` 不变）。
- **AC-REUSE-06（发布就绪）**：五个发布 crate 的 package/dry-run 通过，README/许可/版本/MSRV/registry 依赖齐全；crates.io 名称所有权核查完成并记录。
- **AC-REUSE-07（外部接口稳定）**：`tuckvyn-codec` 公共 API 经 `cargo public-api`（或等价）快照审查；provider 未把算法 crate 类型暴露到公共签名；破坏性变更在 minor 记录中列出。

### 7.3 与 08 WBS 的对应

- **K-0.1-04**（`tuckvyn-codec` / `-rust`，22 h）扩展为包含 `tuckvyn-codec`、`tuckvyn-codec-common`、`tuckvyn-codec-rust`、`tuckvyn-codec-suite` 的骨架/feature 门禁/外部复用示例；**不新增总工时**，先从 K-0.1-01 workspace 的 10 h 和既有 codec 任务中拆出，具体见 08 修订。
- **K-0.1-05**（`tuckvyn-codec-hp` / conformance，14 h）增加 suite ↔ HP 的依赖/feature 断言；bench 双 provider 二进制只在 conformance 内。
- **K-0.1-01** workspace/CI（10 h）增加：feature 矩阵脚本、`cargo tree` 断言脚本、`cargo package --dry-run` 占位检查（在实现期落地，本设计不写代码）。
- 发布正式 crates.io 版本不是 v0.1 的阻塞项，但 **package/dry-run 是 v0.1 验收项**；正式发布列入 v0.2 前的检查点（若届时未完成不影响产品开发）。

## 8. 决策、风险与待决项

1. **单 workspace 而非多仓库（决定）**：codec 家族与产品仍在同一 workspace，保证一次提交可同时改 trait/装配/调用方并统一 CI；代价是发布时需要 `cargo package` 与 registry 依赖替换验证。若未来复用方要求独立节奏，再评估拆分仓库，不在 v1.0 前做。
2. **suite 存在而非让 app 直接选 provider（决定）**：让“选哪个 provider”的 feature 逻辑只有一个所有者，外部复用者也能一键装配；suite 保持极薄，避免成为第二套产品门面。
3. **不提供双后端 suite feature（决定）**：避免 `--features` 统一与 `--all-features` 带来的模式混淆；对比测试用 conformance 直接依赖两个 provider，产品构建永不链接两者。
4. **common 归入纯 Rust 共享层并补入 Brotli/LZ4（决定）**：修正 HP 默认依赖缺口；common 仍然零 C。
5. **风险 R-REUSE-1：Cargo feature 统一**。同一解析图里若同时启用 `mode-hp`/`mode-rust` 会编译失败；CI 与贡献文档必须禁止 `--all-features`，并检查 dev-dependencies 没有意外把第二个 mode 拉入产品解析图。验证：AC-REUSE-04 的 feature 组合脚本。
6. **风险 R-REUSE-2：公开面扩大带来的 semver/兼容负担**。缓解：只把 API crate 与 feature 名作为稳定契约，common 标内部，provider 类型收窄；0.1.0 起建立 `cargo public-api` 快照与变更记录。
7. **风险 R-REUSE-3：crates.io 命名/所有权与发布顺序**。缓解：发布前 `cargo search`/所有权核查；若名称被占，由 Lead 决策替代命名（只影响发布名，不改变内部 crate 语义）；未完成发布准备不阻塞产品 v0.1。
8. **风险 R-REUSE-4：可选 C 覆盖 feature 的组合复杂度**。仅 HP 有 `lzma-c`/`brotli-c`/`lz4-c`，且与同名纯 Rust feature 互斥；由 S-COD-3/5/4 的结论决定 `full` 的默认选择；评测期可先只提供纯 Rust 覆盖，判定通过后再启用 C 变体，避免实现期同时维护多条路径。
9. **待决项 D-REUSE-1**：是否将 `tuckvyn-codec-common` 设置 `doc(hidden)`/降低文档可见性（倾向：文档标注内部但不隐藏，便于审计）；由实现期评审在 K-0.1-04 确认。
10. **待决项 D-REUSE-2**：provider 公共 API 是否对外暴露具体类型；倾向只承诺 `provider()`，具体类型仅用于测试/基准。实现期评审确认后可进一步收窄。

## 9. 修订记录

- v2.1（2027-01-02，新增）：基于用户要求“模块设计名称同步更新、编解码核心可被其他项目复用、可能调整模块层次”；新增 `tuckvyn-codec-suite`，明确 API/common/provider/suite/conformance 五层六 crate；格式层只依赖 API、app 为装配根；`tuckvyn_codec()` 取消，改 suite `provider()`/`caps()`；feature 归属与默认值、产品包 `gui`/`cli` feature 清理、外部复用示例、CI/验收 AC-REUSE-01..07、发布与风险记录。待评审。
