# 06 · 双模式架构：高性能模式与纯 Rust 模式

> 版本：v2.1（2027-01-02，在 v2.0 rev5 基础上更新编解码复用分层与 feature 归属）· 状态：第二轮设计 + v2.1 增量，待评审 · 关联：00 §3.2/§6、01 §2、02 §2/§4/§5、03 §1.1、04 §0/§2/§3、05 §2/§4、07、08、09（codec 复用分层）
> 口径变更提示：本文取代 v1.x 中"默认构建唯一 C 后端为 zstd-sys、pure-rust 档只是关闭 zstd"的单后端口径。v1.x 的纯 Rust 优先原则保留为"纯 Rust 是一等交付变体 + 条件满足后切换默认（条件目标，非时间承诺，§5.3）"的长期路线，不再描述为"默认构建只有一处 C"。

## 0. 一页结论

1. **两个构建变体，同一套代码**：
   - **高性能模式（High-Performance，HP）**：每个算法/每条路径（压缩、解压分别判断）选用**实测最优**实现，允许并实际使用 C/C++ 编解码库。桌面默认下载版即此模式。
   - **纯 Rust 模式（Pure Rust，PR）**：全链路不含任何第三方 C/C++ 编解码代码（含 GUI、安全层、容器层），只允许 OS 系统 API 的薄 FFI 绑定（白名单见 §7.3）。与 HP 共享同一份 `tuckvyn-*` 代码，仅替换 `CodecProvider` 实现与能力表。
2. **默认模式**：v0.x–v1.x 默认 HP（理由：v1.0 的产品承诺是"Bandizip 级体验 + 不慢于 7-Zip"的性能，而 Zstd 压缩/解压的纯 Rust 实现今天明显落后，见 §4）。PR 构建自 v0.2 公开发布、v0.3 起标注"合规/可审计推荐构建"，与 HP 同 UI、同安全管道、同测试套件。
3. **收敛目标（条件目标，不是时间承诺）**：纯 Rust 在**每个算法、压缩与解压两条路径**都达到 C 最优的 benchmark 门槛（§5）并连续两个 minor 保持后，纯 Rust 切换为默认，HP 降级为可选"加速/兼容后端"，最终在 v2.x 移除 C 后端。若到 v2.0 仍未达标，**不切换**，HP 继续默认，PR 长期作为受支持的可选变体保留——这是明确的终局口径（§5.3 末），不喊口号、不设新日期。
4. **现实判断（证据见 §4；rev2 按 analyst-b-r2 更新）**：LZMA/XZ、BZip2、AES、Store 上纯 Rust 今天已是最优或与 C 持平（数值多为 A 级自述，待复测）；Deflate 解压/压缩、Brotli、LZ4 的差距比旧文判断更不确定——`zlib-rs` 0.6.10 自述与 zlib-ng 持平，但 `sirocco` 0.4.3 自述解压比 libdeflate 1.26 快 25–95%、比 zlib-rs 0.6 快 55–155%，反推 zlib-rs 解码约为 libdeflate 的 51–80%，**G1≥95% 很可能不达标、G2 也悬**（C-2 改"存疑"）；**Zstd 仍是最大缺口但窗口比旧文窄**：Trifecta 的 `libzstd-rs-sys` 2026-06-01 公告首个预发布（0.0.1-prerelease.2），其官方 dashboard（2026-12-19 快照，vs zstd 1.5.7 gcc，级别 1/3/19，3 文件 re2/silesia/zip64）显示**编码内核吞吐≈C（压缩 cycles 0.98–1.01×、解压 1.03–1.09×）**，但仍是预发布、编码侧清理未完成、寻求资助；旧文"编码器路线图 2027 Q1"**未获一手材料核实，删除该说法**。因此「纯 Rust 成为默认」是**条件目标**（最快 v1.3、最后评估窗口 v2.0；到 v2.0 仍未达标即不切换），**不是时间承诺**；若 `zstd 0.14.6 + rust-backend`（=libzstd-rs-sys 预发布）在 S-COD-2 复测达标且许可/审计/fuzz 通过，PR 的 Zstd 读/写可提前开启（发布版前不 GA）。

## 1. 术语与"纯 Rust"的判定

| 术语 | 含义 |
|---|---|
| 编解码（codec） | Deflate、Zstd、LZMA/XZ、BZip2、Brotli、LZ4 的压缩/解压，Store 视为透传，AES/ZipCrypto 加密认证与 CRC/Adler 校验 |
| 高性能模式（HP） | 静态链接"算法级最优"实现；允许 C/C++；默认构建 |
| 纯 Rust 模式（PR） | 构建产物中**不存在**由 C/C++ 源码编译而来的第三方代码；所有算法实现来自 Rust crate（允许 crate 内部有界 `unsafe`/内联汇编，如 `lzma-rust2` 的 `optimization` 特性） |
| 纯 Rust 全链路 | 上述 PR 条件 + GUI 壳（CPUI 及其依赖）、安全层、容器层、应用层、CLI 全部为 Rust；**OS API 薄 FFI 不算违反**（`windows-sys`/`windows`、`objc2`、X11/Wayland 协议库、`libc` 等），但必须在 §7.3 白名单中逐项登记，新增需评审 |
| 最优 | 不是"看起来快"，而是 §5 的基准协议下，在参考机/参考语料上**实测**不慢于候选集合中的最快者（容差 ±2%）。**所有「最优」声明须经 S-COD 认证；认证前只能称「目标选择/TBD」**（D-R2-13） |

> 说明：`zip`/`flate2`/`zstd` 等 crate 的"backend feature"在本设计中不再直接决定产品后端；产品后端由 `CodecProvider` 选择（见 §2）。crate 自身的 feature 只用于把该 crate 编成对应的 provider 依赖。

## 2. CodecProvider 边界（唯一允许"模式差异"的地方）

### 2.1 新增 crate 与依赖方向

```
tuckvyn-codec              API 契约（原“端口”）：trait + 类型 + 能力表 + 错误；无任何后端实现、无 C、无产品依赖
tuckvyn-codec-common       共享的纯 Rust 实现与通用件（lzma-rust2 / bzip2 / brotli / lz4_flex / RustCrypto AES+ZipCrypto / crc32fast / 错误映射 / 流适配）；按算法 feature 可选，不含任何 C 编解码绑定
tuckvyn-codec-rust         纯 Rust provider：依赖 tuckvyn-codec + tuckvyn-codec-common + flate2/zlib-rs、ruzstd（Zstd 写候选待 G4）
tuckvyn-codec-hp           高性能 provider：依赖 tuckvyn-codec + tuckvyn-codec-common + libdeflater、zstd C，按 S-COD 判定用 C 覆盖 lzma/brotli/lz4
tuckvyn-codec-suite        装配/默认 provider：mode-hp 或 mode-rust 二选一，对产品导出 provider()/caps()
tuckvyn-codec-conformance  仅 dev：同一套测试向量/互操作矩阵驱动任意 provider；双 provider 对比只在此处直接依赖两者
tuckvyn-format-*           容器层：只依赖 tuckvyn-codec（API），provider 由调用参数注入；不直接依赖具体 provider/算法 crate
tuckvyn-app                产品装配根：唯一依赖 tuckvyn-codec-suite 的产品 crate，把 provider 注入格式工厂；能力查询经 app 转发
tuckvyn-cli / tuckvyn-mcp / apps/tuckvyn-desktop   只依赖 tuckvyn-app；不直接依赖 tuckvyn-codec*
tuckvyn-security / tuckvyn-platform                不依赖任何 codec crate
```

依赖方向：`tuckvyn-format-* → tuckvyn-codec`（只依赖 API，provider 通过参数注入）；`tuckvyn-codec-{rust,hp} → {tuckvyn-codec, tuckvyn-codec-common}`（common 只依赖 tuckvyn-codec + 纯 Rust 算法 crate，不含 C）；`tuckvyn-codec-suite → {tuckvyn-codec, 选中 provider}`；`tuckvyn-app → tuckvyn-codec-suite`；`tuckvyn-desktop/cli/mcp → tuckvyn-app`。任何 `tuckvyn-format-*`、`tuckvyn-app`、`tuckvyn-security` 中出现 `flate2|zstd|zstd-sys|libdeflater|bzip2|brotli|lz4|zip` 的直接压缩调用都视为违规（CI grep + 依赖断言）；`tuckvyn-codec-common` 不得依赖任何 §7.4 的 C 绑定 crate。完整分层、外部复用与 feature 归属见 09。

### 2.2 端口（设计级签名，非实现）

```rust
// tuckvyn-codec
pub enum CodecMode { HighPerformance, PureRust }

#[derive(Clone, Copy)]
pub struct CodecCaps {
    pub mode: CodecMode,
    pub deflate: bool, pub deflate_encode: bool, pub deflate_decode: bool,
    pub zstd_decode: bool, pub zstd_encode: bool,
    pub lzma_decode: bool, pub lzma_encode: bool, pub xz: bool,
    pub bzip2: bool, pub brotli_decode: bool, pub brotli_encode: bool,
    pub lz4: bool, pub aes: bool, pub zipcrypto: bool,
    pub parallel_decode: bool, pub parallel_encode: bool, // 仅表达能力，调度在 tuckvyn-app
    pub backend_ids: &'static [&'static str],             // 例：["zlib-rs 0.6.10", "libdeflate 1.27.1", ...]
}

pub trait CodecProvider: Send + Sync + 'static {
    fn mode(&self) -> CodecMode;
    fn caps(&self) -> CodecCaps;
    fn deflate_encoder(&self, level: DeflateLevel) -> Result<CodecEncoder>; // -> Box<dyn Write + Finish>
    fn deflate_decoder(&self) -> Result<CodecDecoder>;
    fn zstd_encoder(&self, level: i32) -> Result<CodecEncoder>;
    fn zstd_decoder(&self) -> Result<CodecDecoder>;
    fn lzma2_encoder(&self, opts: Lzma2Opts) -> Result<CodecEncoder>;
    fn lzma2_decoder(&self, props: Lzma2Props) -> Result<CodecDecoder>;
    fn xz_encoder(&self, opts: XzOpts) -> Result<CodecEncoder>;
    fn xz_decoder(&self) -> Result<CodecDecoder>;
    fn bzip2_encoder(&self, level: u8) -> Result<CodecEncoder>;
    fn bzip2_decoder(&self) -> Result<CodecDecoder>;
    fn brotli_encoder(&self, q: u8) -> Result<CodecEncoder>;
    fn brotli_decoder(&self) -> Result<CodecDecoder>;
    fn lz4_block_encoder(&self) -> Result<CodecEncoder>;
    fn lz4_block_decoder(&self) -> Result<CodecDecoder>;
    fn lz4_frame_encoder(&self) -> Result<CodecEncoder>;
    fn lz4_frame_decoder(&self) -> Result<CodecDecoder>;
    fn aes(&self) -> &dyn AesOps;       // WinZip AES-CTR+HMAC-SHA1；7z AES-256-CBC+SHA-256 KDF
    fn zipcrypto(&self) -> &dyn ZipCryptoOps;
    fn checksum(&self) -> &dyn ChecksumOps; // CRC-32 / CRC-64(未用) / Adler-32
    fn parallel(&self) -> &dyn ParallelOps; // 可选：块并行接口；缺省退化为单线程
}
```

- `CodecEncoder` = 写端（`Write` + 显式 `finish()`，`finish` 必须成功才可提交）与 `CodecDecoder` = 读端（`Read` + `finish()` 校验流末尾）。所有读写经 `tuckvyn-security` 的配额/取消包装，**编解码器本身不接触文件系统**。
- 端口不暴露任何具体 crate 类型；`tuckvyn-codec` 只定义 trait/类型/能力/错误。门面归位到装配 crate：`tuckvyn_codec_suite::provider() -> &'static dyn CodecProvider` 与 `tuckvyn_codec_suite::caps() -> CodecCaps`；provider 各自导出 `provider()`/`RustCodec`/`HpCodec`。原 `tuckvyn_codec()` 取消。格式层经参数接收 provider，不用全局函数。
- 可用性以 `caps` 为准：例如 PR 构建早期 `zstd_encode=false`、`zstd_decode=true`（默认 ruzstd 兜底；S-COD-2 通过后可切 `zstd 0.14.6 + rust-backend` 预发布实现）；`tuckvyn-format-zip`/`tuckvyn-app` 读取 `caps()` 决定 UI 是否置灰、CLI 是否返回 `E_UNSUPPORTED_FEATURE`，**绝不静默回退或静默失败**。
- 并行接口（`ParallelOps`）只被 HP 中已验证支持块并行的实现填充（lzma-rust2 的 Mt 读写器、zstd C 的 `CStream` 多线程、x86 多线程不存在于纯 Rust 时退化为条目级并行）。条目级并行在 `tuckvyn-app`，与模式无关。

### 2.3 容器层与"上游容器库自带编解码"的处理

`zip` 9.10.1 与 `sevenz-rust2` 0.30.0 都把编解码写在库内部，这是 `CodecProvider` 落地的最大工程风险，必须显式处理：

- **单流容器（.gz/.bz2/.xz/.zst/.lz4/.br）与 TAR**：完全由我们控制，直接走端口，无问题。
- **ZIP 容器（读/写/加密）**：采用"容器保留、编解码外置"：
  - 读取：用 `zip` 解析结构/metadata/加密头，取**原始压缩字节流**（`ZipArchive::by_index_raw` / `ZipFile::compressed_data` 一类 raw 接口）后交给端口解码；若 9.10.1 的 raw 接口不完整（例如 AES 条目只暴露解密后流），读取路径对 AES 条目改由 `tuckvyn-codec` 的 `AesOps` 解 WinZip AES 记录（salt、2 字节校验、密文、10 字节 HMAC）后再交端口。
  - 写入：优先用 `zip` 的"写入已压缩数据的条目"能力（`raw_copy_file`/shallow copy 一类接口）；若 9.10.1 不支持注入任意预压缩载荷，则在工作区维护**最小 fork `zip-tuckvyn`**（MIT，保留 LICENSE/NOTICE，仅替换压缩与加解密调用点，结构、Zip64、编码标志、extra field 处理不动；上游提 Codec trait PR；RustSec 公告逐条跟补丁，fork 差异登记在 `docs/design` 的 fork 说明并随版本发布）。
  - 编辑（07）：未改动条目一律 raw-copy（不重压缩），新/改条目经端口；这要求 fork 或 raw 写入口，已在 v0.4 编辑特性前完成。
- **7z 容器**：`sevenz-rust2` 的 LZMA/LZMA2/BZip2/PPMd/DEFLATE 是纯 Rust（lzma-rust2、bzip2）实现，HP 模式的 LZMA/XZ 最优也是 lzma-rust2、BZip2 最优是 libbz2-rs-sys，**因此 7z 容器在两种模式下使用同一实现，不构成模式差异**。真正需要 C 注入的 7z 可选项只有 ZSTD（`sevenz-rust2` 的 zstd feature）：PR 模式中 `sevenz-rust2` 的 zstd（其 `zstd` 特性是 `dep:zstd`，即 C）由 ruzstd 的 read-only 能力替换或禁用写（或 S-COD-2 通过后换 `zstd+rust-backend`），HP 模式直接用 C zstd（需 `sevenz-rust2` 的 feature 切换或 fork 同 zip 模式）；该分支在 v0.3 前以 SPIKE-COD-0 结论为准。
- **SPIKE-COD-0（v0.1，K-0.1-15，3 AI 活跃小时）**：验证上述 raw 读写入口在 `zip 9.10.1`/`sevenz-rust2 0.30.0` 的实际可用性，**并验证特性组合子项（DB-R2-14）**：`zip` 9.10.1 `default-features=false` + `zstd-rs` 特性、`sevenz-rust2` `zstd = dep:zstd`、以及 PR 侧 `zstd 0.14.6 + rust-backend`（libzstd-rs-sys 预发布）三组合的编译/依赖解析/能力断言；输出"直接复用 / 最小 fork / 自研记录层"三选一结论与差异清单。**结论前，不得在文档/发布说明中声称端口已解耦。**

## 3. 构建变体、feature flags 与运行时探测

### 3.1 构建变体（仅两种对外发布）

| 变体 | 产物名（示例） | cargo feature | 说明 |
|---|---|---|---|
| 高性能模式（默认） | `Tuckvyn-<ver>-win-x64.exe` / `Tuckvyn-<ver>.dmg` / `tuckvyn_<ver>_amd64.deb` | 产品包 default feature `mode-hp`（如 `cargo build -p tuckvyn-desktop --features mode-hp`） | 静态链接 §4 的 C 编解码库；默认下载；发布说明标注"高性能模式" |
| 纯 Rust 模式 | `Tuckvyn-rust-<ver>-...` | 产品包：`cargo build -p tuckvyn-desktop --no-default-features --features mode-rust` | 无任何 C/C++ 编解码/第三方本地代码；同版本号；"关于"页显示 `PureRust` 与能力缺口 |

Feature 结构（crate 级）：

```toml
# crates/codec/tuckvyn-codec-suite/Cargo.toml（示意）— 唯一决定模式/链接哪个 provider 的地方
[features]
default   = ["mode-hp"]
mode-hp   = ["dep:tuckvyn-codec-hp"]
mode-rust = ["dep:tuckvyn-codec-rust"]
[dependencies]
tuckvyn-codec = { path = "../tuckvyn-codec" }
tuckvyn-codec-hp = { path = "../tuckvyn-codec-hp", optional = true, default-features = false, features = ["full"] }
tuckvyn-codec-rust = { path = "../tuckvyn-codec-rust", optional = true, default-features = false, features = ["full"] }

# crates/tuckvyn-app/Cargo.toml（示意）— 转发模式并作产品装配根
[features]
default   = ["mode-hp"]
mode-hp   = ["tuckvyn-codec-suite/mode-hp"]
mode-rust = ["tuckvyn-codec-suite/mode-rust"]
[dependencies]
tuckvyn-codec-suite = { path = "codec/tuckvyn-codec-suite", default-features = false }

# apps/tuckvyn-desktop/Cargo.toml（示意）— 产品包转发；不再有 gui feature
[features]
default   = ["mode-hp"]
mode-hp   = ["tuckvyn-app/mode-hp"]
mode-rust = ["tuckvyn-app/mode-rust"]
[dependencies]
tuckvyn-app = { path = "../../crates/tuckvyn-app", default-features = false }

# crates/codec/tuckvyn-codec-common/Cargo.toml（示意）— HP/PR 共享纯 Rust，按算法 feature 可选
[features]
default = []
lzma = ["dep:lzma-rust2"]        # Apache-2.0；默认 optimization（内含 unsafe/内联汇编）
bzip2 = ["dep:bzip2"]            # → libbz2-rs-sys 0.2.8，bzip2-1.0.6 许可
brotli = ["dep:brotli"]          # 纯 Rust；HP 默认也用它，S-COD-5 通过后 HP 才可切 C 覆盖
lz4 = ["dep:lz4_flex"]           # frame 特性；S-COD-4 通过后 HP 才可切 C 覆盖
crypto = ["dep:aes", "dep:ctr", "dep:cbc", "dep:hmac", "dep:sha1", "dep:sha2", "dep:pbkdf2"] # AES-NI 运行时探测
checksum = ["dep:crc32fast"]     # 纯 Rust SIMD
# 不得出现任何 C 绑定 crate（libdeflater/zstd-sys/brotli-sys/lz4-sys/liblzma-sys/bzip2-sys 等）

# crates/codec/tuckvyn-codec-hp/Cargo.toml（示意）— common + C 覆盖（只放差异化实现）
[features]
default = ["full"]
full = ["deflate", "zstd", "lzma", "bzip2", "brotli", "lz4", "crypto"]
deflate = ["dep:libdeflater"]                 # libdeflate 1.27.1，MIT
zstd = ["dep:zstd"]                           # zstd-sys 2.2.1 + zstd 1.6.0，BSD-3-Clause
lzma = ["tuckvyn-codec-common/lzma"]
bzip2 = ["tuckvyn-codec-common/bzip2"]
brotli = ["tuckvyn-codec-common/brotli"]
lz4 = ["tuckvyn-codec-common/lz4"]
crypto = ["tuckvyn-codec-common/crypto", "tuckvyn-codec-common/checksum"]
# 以下仅 S-COD-3/5/4 判定通过后，把 full 的对应项替换为 C 变体；与同名纯 Rust feature 互斥、不得进默认
# lzma-c = ["dep:liblzma"]；brotli-c = ["dep:brotli-sys"]；lz4-c = { ... }（示意，版本按 04）

# crates/codec/tuckvyn-codec-rust/Cargo.toml（示意）— common + 纯 Rust 加速实现
[features]
default = ["full"]
full = ["deflate", "zstd", "lzma", "bzip2", "brotli", "lz4", "crypto"]
deflate = ["dep:flate2"]                      # flate2 1.2.0 + zlib-rs 0.6.10（纯 Rust）
zstd = ["dep:ruzstd"]                         # ruzstd 0.9.1：只读；zstd_encode=false（G4 前）
lzma = ["tuckvyn-codec-common/lzma"]
bzip2 = ["tuckvyn-codec-common/bzip2"]
brotli = ["tuckvyn-codec-common/brotli"]
lz4 = ["tuckvyn-codec-common/lz4"]
crypto = ["tuckvyn-codec-common/crypto", "tuckvyn-codec-common/checksum"]
# S-COD-2 候选（预发布，不启用）：zstd 0.14.6 + rust-backend；替换 zstd 实现须过门槛+审计+fuzz
# 共享算法（LZMA/BZip2/Brotli/LZ4/AES/CRC）由 tuckvyn-codec-common 提供，不在此重复依赖
```

- 互斥与缺省在编译期强制：在 `tuckvyn-codec-suite` 中 `#[cfg(all(feature="mode-hp", feature="mode-rust"))] compile_error!("...")`；两者都未开同样 `compile_error!`。`tuckvyn-app`/产品包同样转发并在自身重复互斥检查以提前报错。默认 feature 为 `mode-hp`，所以产品包不带 `--no-default-features` 时不会进入 PR。
- **feature 写法与共享归属（D-R2-11，v2.1 调整）**：模式 feature 只由 `tuckvyn-codec-suite` 拥有（`mode-hp = ["dep:tuckvyn-codec-hp"]`、`mode-rust = ["dep:tuckvyn-codec-rust"]`）；`tuckvyn-app`/desktop/cli/mcp 只做转发；格式层无模式 feature。`tuckvyn-codec-hp` 与 `tuckvyn-codec-rust` 各自**按算法 feature 选择** `tuckvyn-codec-common/<能力>`（默认 `full` 全开，外部可只开子集），因此 common 不再是无条件全量依赖；共享纯 Rust 实现只从 common 导入，HP 仅对 Deflate/Zstd（及 S-COD 判定后的 Brotli/LZ4/LZMA）追加 C 覆盖，不复制 common 的实现。PR 的 `cargo tree` 断言应阻断 C 绑定 crate（`zstd-sys`/`libdeflater`/`brotli-sys`/`lz4-sys`/`liblzma-sys`/`bzip2-sys` 等），**不阻断** `tuckvyn-codec-common` 及其纯 Rust 依赖。
- **feature 使用禁令**：不得运行 `--all-features`（会同时开启 suite 的两种 mode 并触发 `compile_error!`）；PR 构建按产品包使用 `--no-default-features --features mode-rust`（详见 09 §4.2）；`cargo test --workspace` 仅用于默认 HP 回归。产品包 v2.1 起取消 `gui`/`cli` feature，产物由包名（`-p`）区分。
- **不发布"双后端同二进制"**：运行时切换 provider 需要同时链接 C 与纯 Rust 实现，违背 PR 构建的洁净声明并增大体积，v1.x 不做；仅 `tuckvyn-codec-conformance`/bench 测试二进制直接依赖两个 provider（`publish = false`，不进产品依赖图），用于同机对比；suite **不提供**双后端 feature。
- `sevenz-rust2`、`zip`、`tar`、`encoding_rs`、`image` 等容器/功能 crate 的压缩 feature 由 provider 决定是否启用；PR 构建须经 `cargo tree -e features` 断言不含任何 C 编解码 crate（§7）。

### 3.2 运行时探测（不是运行时切模式）

- **CPU 特性**：AES-NI/PCLMULQDQ/AVX2/AVX-512/BMI2 由各 crate 运行时探测（zlib-rs、libdeflate、zstd、aes、crc32fast 均有）；分发包**禁止** `-C target-cpu=native`，保证跨机可执行。
- **能力探测**：`tuckvyn_codec_suite::caps()`（= `provider().caps()`；产品经 `tuckvyn-app` 转发）是 UI/CLI 的唯一事实源；"关于"页/`--version --json` 输出 `mode`、`capabilities`、`backend_ids`（含版本）。
- **降级**：PR 构建缺省 `zstd_encode=false` 时，压缩格式选择里不出现 Zstd；打开 ZIP-ZSTD 条目可读（ruzstd），创建/转换为 Zstd 返回 `E_UNSUPPORTED_FEATURE: zstd_encode (pure-rust build)`。HP 构建不会因 CPU 缺 AVX-512 而失去功能，只会变慢。
- **不做的事**：不自动下载/加载系统 DLL/dylib/so 作为"隐式后端"；外部工具后端（用户自装 7z/unrar）是 P2 的显式功能，与双模式正交。

## 4. 每算法实现选择表（目标选择；待 S-COD 认证）（压缩 / 解压分列）

选择依据：官方文档/README 的实测或性能声明（标注来源与访问日期），加上必做的 S-COD 复核（05 §2）。"HP 选择"是 v1.0 候选，**复核不通过时按备选列替换，不改变 PR 选择**。

**认证状态（D-R2-13）**：本表所有 HP/PR 单元格都是**目标选择**，不是已认证结论；只有 S-COD-1..6 在同一参考机复测通过后才可写「已认证」。具体：LZMA/XZ（G5–G6）、BZip2（G7）、AES（G11）、Store（G13）、CRC（G12）目前仅 A 级自述/未复测；Brotli（G8–G9）与 LZ4（G10）的 HP 选择未定（待 S-COD-4/5）；Deflate（G1–G2）与 Zstd（G3–G4）待 S-COD-1/2。产品文案不得写「每算法最优」，只能写「按算法目标选择，性能以 S-COD 实测为准」。

| 算法 | 路径 | HP 模式（默认） | PR 模式（纯 Rust） | 理由与证据 | 备选 / 待核 |
|---|---|---|---|---|---|
| **Deflate**（ZIP/gzip） | 解压 | `libdeflate` 1.27（经 `libdeflater` 1.27.1）；选「最快」时允许采用 `sirocco` 0.4.3（须 S-COD-1 实测更快 + fuzz + 第三方复现；基准仍 libdeflate 1.27.1，避免移动靶） | `zlib-rs` 0.6.10（经 `flate2` zlib-rs 后端） | libdeflate 自述在解压速度上领先 zlib/zlib-ng；zlib-rs 自述是"最快的 API 兼容 zlib 实现"（2025-02，0.4.2 起；2026-01 起 0.6 稳定 API；Firefox 151 采用）。两者都没在同一基准上直接对比 → S-COD-1 | HP 备选：zlib-rs（若 S-COD-1 显示解压更快，HP 解压也用它，PNG 之外的 raw deflate 场景 libdeflate 的 flush 行为需验证）；PR 备选：miniz_oxide（仅当 zlib-rs 许可/构建有问题） |
| Deflate | 压缩（level 1/6/9） | `libdeflate` 1.27；选「最快」时允许采用 `sirocco` 0.4.3（同上，S-COD-1 认证后） | `zlib-rs` 0.6.10 | libdeflate 以压缩速度著称（官方 benchmark 自述领先 zlib/zlib-ng）；zlib-rs 在多数压缩场景胜出，但 libdeflate 更快是业界共识级（[推断]，S-COD-1 实测确认） | 备选同上；HP 不启用 zopfli 最高档（P2 再评估，慢且纯 Rust） |
| **Zstd** | 解压 | `zstd` C 1.6.0（`zstd-sys` 2.2.1） | 候选 ① `zstd` 0.14.6 + `rust-backend`（=Trifecta `libzstd-rs-sys` 0.0.1-prerelease.2；zip 9.10.1 的 `zstd-rs` 特性即此路径）；② `ruzstd` 0.9.1（兜底） | ruzstd 自述 1.4–3.5× 慢（约 C 的 29–71%，未达门槛）；**dashboard（2026-12-19 快照，vs zstd 1.5.7 gcc，级别 1/3/19，re2/silesia/zip64）：压缩 cycles 0.98–1.01×、解压 1.03–1.09×**（A 级第三方 dashboard，未独立复核；预发布不可 GA） | S-COD-2 直接测 `zstd+rust-backend` 编+解（参照 zstd 1.6.0），同时测 ruzstd 兜底；见 §5 G3/G4 |
| Zstd | 压缩（level 1/3/9） | `zstd` C | 候选 ① `zstd` 0.14.6 + `rust-backend`（预发布）；② `zstd-rs` 0.1.0（Avarok，2026-09-28，MIT/Apache，forbid unsafe） | ruzstd 编码仅 Uncompressed+Fastest（约 level 1），Default/Better/Best 未完成；libzstd-rs 预发布编码内核吞吐≈C（压缩 cycles 0.98–1.01×），但编码侧清理未完成、寻求资助；`zstd-rs` 0.1.0 自述大帧压缩慢 1.5–2.3×、解码慢约 1.6×（vs zstd 1.5.7）→ 估达不到 G4（保留观察） | 备选顺序：`zstd+rust-backend`（S-COD-2）→ `zstd-rs` 0.1.0；失败退路：PR 构建长期只读 zstd（§6）；**不**计划自研 Zstd 编码器 |
| **LZMA / LZMA2 / XZ** | 解压 | `lzma-rust2` 0.27.0（纯 Rust） | 同左 | docs.rs 0.27.0 自述："与 liblzma crate 相比 improves decoding speed"（解码更快）；XZ/LZMA2 都有 Mt 读写器可用 | 若 S-COD-3 复测未达 100%，HP 解压切 `liblzma` 0.4.9（C，0BSD/公有领域），PR 仍用 lzma-rust2 并登记差距 |
| LZMA / LZMA2 / XZ | 压缩（level 0–9） | `lzma-rust2` 0.27.0 | 同左 | docs.rs 自述："编码在 level 0–3 超过 liblzma，level 4–9 持平"；即已满足门槛（待 S-COD-3 复核） | 若 level 4–9 未达 ≥95%，HP 压缩切 `liblzma` |
| **BZip2** | 压缩/解压 | `bzip2` 0.6.1 → `libbz2-rs-sys` 0.2.8（纯 Rust） | 同左 | Trifecta 2025-06-17 公告：bzip2 0.6.0 起默认切到 100% Rust；压缩 cycle 少 9.7–14.9%，解压少 4.5–10%（多数场景；macOS 有个别低值且方差大）；审计报告 2025 | C `libbz2` 仅作对照，不进产品；PR 同实现 |
| **Brotli** | 解压 | 待 S-COD-5：`brotli`（纯 Rust）或 C `libbrotli` | `brotli` 9.1.6（纯 Rust） | 纯 Rust `brotli` 是 C brotli 的移植；是否与 C 持平未核 → 门槛见 §5 | HP 备选：`brotli-sys`（MIT） |
| Brotli | 压缩（q5/q9） | 待 S-COD-5：`libbrotli` C 或纯 Rust | `brotli` 9.1.6 | 纯 Rust 编码在高 quality 上通常更慢（[推断]，待测） | 同上 |
| **LZ4**（block/frame） | 压缩/解压 | HP：`lz4` 1.28.1（lz4-sys 1.11.1 + lz4-1.10.0）或 `lz4_flex` 1.0.1；PR：`lz4_flex` 1.0.1 | `lz4_flex` 1.0.1（frame 特性） | `lz4_flex` 1.0.1 README bench vs C lz4 1.10.0（lzzzz，Zen5 66KB JSON）：压缩 2979 vs 2722 MiB/s、解压 11422 vs 11175 MiB/s（持平或更快；A 级自述，待复测） | HP 也可直接用 `lz4_flex`（若 S-COD-4 复测确认）；HP 备选 C `lz4`（BSD-2） |
| **Store** | 透传 | 无编解码：`copy` + CRC | 同左 | — | — |
| **AES / 加密** | WinZip AES-256-CTR + HMAC-SHA1 + PBKDF2；7z AES-256-CBC + SHA-256 KDF；ZipCrypto | RustCrypto `aes`/`ctr`/`cbc`/`hmac`/`sha1`/`sha2`/`pbkdf2`（纯 Rust，AES-NI 运行时探测）；ZipCrypto 纯 Rust | 同左 | AES-NI 由 `aes` crate 在 x86 上运行时启用；两模式同实现避免"加密路径两套实现"的审计面翻倍 | 若 S-COD-5 显示与 OpenSSL 差距 >10%：HP 评估 `aes-gcm`/OpenSSL 绑定（需许可与体积评审）；PR 不换 |
| CRC-32 / Adler-32 | 校验 | `crc32fast`（纯 Rust，SIMD，两模式同） | 同左 | 两模式一致，避免校验不一致 bug | — |

**"最优"的认证机制**：每次 minor 发布前用 05 §4.3 的参考机/语料重跑候选集（每算法 ≥2 个候选），结果表随发布记录归档；若 HP 选择的实现不再最快（例如 zlib-rs 新版本超过 libdeflate），下一 minor 调整 HP 选择——**调整只改 `tuckvyn-codec-hp` 的装配，不改任何调用方**。PR 的选择只在门槛通过时才会改变"是否可作默认"，其内部实现可随门槛数据替换（zlib-rs→libdeflate-rs 之类）。

## 5. 纯 Rust 收敛路线与每算法 benchmark 门槛

### 5.1 门槛定义（先定义，后测量）

- **测量协议**：同 05 §4.3：参考机 8 物理核 x64/32GB/NVMe、Win11 23H2 主 + macOS 14 arm64 + Ubuntu 24.04；单线程、绑核；语料 = 2GiB 混合集 + Silesia + 10k 小文件集；每配置 3 次中位数；冷/热缓存分别报告；吞吐 = 解压后/输入字节 ÷ 墙钟；压缩率 = 输出字节 ÷ 输入字节。
- **比值**：`纯 Rust 吞吐 ÷ 同机同语料 C 最优吞吐`；压缩率：`纯 Rust 输出 ≤ C 输出 × 1.01`（压缩率不劣化超过 1%）。
- **门槛（"达标"）**：某算法某路径"达标" = 解码吞吐 **≥95%**、编码吞吐 **≥90%**（LZMA 编码 level 0–3 ≥100%、4–9 ≥95%；BZip2 双向 ≥100%）、压缩率 ≤ C×1.01、互操作矩阵 100%、连续两个 minor 复查不回落超过 3 个百分点。**Zstd 编码门槛为 ≥90% 吞吐 + 压缩率 ≤ C×1.01（level 1/3/9 各测）**。
- 极端级别（zstd level 19、brotli q11、deflate level 9）允许略低（≥85%）但必须标注；日常默认级别（deflate 6、zstd 3、brotli q5、lzma 6、bzip2 9）必须满足上述主门槛。
- 门槛不达标**不得**通过改语料/改定义来"达标"；书面豁免只适用于 HP 模式内部，PR 变体的能力以实测为准。

### 5.2 每算法门槛表（"纯 Rust 达到 C 最优的百分比"）

| # | 算法 | 路径 | C 最优参照（2026-12-31 假设，S-COD 复核） | 门槛（PR / C 最优） | 当前判断（证据等级） | 责任阶段 |
|---|---|---|---|---|---|---|
| G1 | Deflate | 解压 | libdeflate 1.27 | ≥95% | `zlib-rs` 0.6.10 自述压缩 cycles 0.88–1.05×、解压 0.92–1.00×（vs zlib-ng，不含 libdeflate 对比）；`sirocco` 0.4.3 自述解压比 libdeflate 1.26 快 25–95%、比 zlib-rs 0.6 快 55–155%（反推 zlib-rs 解码约 libdeflate 的 51–80%）→ **G1≥95% 很可能不达标**；待 S-COD-1 用 libdeflate 1.27 实测 zlib-rs/sirocco | R1 · v0.4（S-COD-1） |
| G2 | Deflate | 压缩 1/6/9 | libdeflate 1.27 | ≥90%（9 级 ≥85%） | **未测/存疑**：`sirocco` 0.4.3 自述压缩 L1 477 MB/s≈2.6×zlib、L9 134 MB/s≈6.4×zlib、同 level 压缩率≈zlib，但 2026-10 新建未审计；`libdeflate_nrp` 0.4.0 纯 safe/零依赖、与 libdeflate 1.26 逐字节一致（levels 0,2–9），但 2026-11 新建且 **MSRV 1.100 与项目 1.93 冲突（仅观察）**；S-COD-1 复测对象：zlib-rs、sirocco、libdeflate_nrp（观察） | R1 · v0.4（S-COD-1） |
| G3 | Zstd | 解压 | zstd C 1.6.0 | ≥95% | ruzstd 约 29–71%（自述 1.4–3.5× 慢）；**首选候选 `zstd 0.14.6 + rust-backend`（libzstd-rs-sys 0.0.1-prerelease.2）**：Trifecta dashboard（2026-12-19）解压 cycles 1.03–1.09× vs zstd 1.5.7（≈C，A 级未复核）→ 达标可能性高；预发布不可 GA | R3 · v1.2（S-COD-2；候选经许可/审计/fuzz 且 S-COD 通过可提前） |
| G4 | Zstd | 压缩 1/3/9 | zstd C 1.6.0 | ≥90%（level 9 ≥85%） | 候选 ① `zstd+rust-backend`（预发布）：dashboard 压缩 cycles 0.98–1.01×（≈C），但编码侧清理未完成、寻求资助；② `zstd-rs` 0.1.0：自述大帧压缩慢 1.5–2.3×（估不达标，保留观察）；ruzstd 仅 ~level 1；旧文"2027 Q1"无一手核实 → 以 S-COD-2 实测 + 发布版为准 | R3 · v1.2（判定；达标则开放 PR `zstd_encode`） |
| G5 | LZMA2/XZ | 解压 | liblzma 5.x（0.4.9 crate） | ≥100% | lzma-rust2 自述解码更快（A 级自述，待复测） | R0 · v0.2（S-COD-3） |
| G6 | LZMA2/XZ | 压缩 0–3 / 4–9 | liblzma 5.x | ≥100% / ≥95% | lzma-rust2 自述 0–3 超过、4–9 持平（A 级自述，待复测） | R0 · v0.2（S-COD-3） |
| G7 | BZip2 | 压缩+解压 | libbz2 1.0.8 | ≥100% / ≥100% | libbz2-rs-sys 公告：cycle 少 9.7–14.9%（压）/4.5–10%（解）（A 级，待复测） | R0 · v0.2（S-COD-3） |
| G8 | Brotli | 解压 | libbrotli 1.x | ≥95% | **未测**；纯 Rust `brotli` 9.1.6 README 无 C 对比数据 | R1 · v0.4（S-COD-5） |
| G9 | Brotli | 压缩 q5/q9 | libbrotli 1.x | ≥90%（q9 ≥85%） | **未测**；`brotli` 9.1.6 优化 Q5–8 但 README 无 C 对比数据 | R2 · v1.0（S-COD-5） |
| G10 | LZ4 | block/frame 双向 | lz4 1.10.0（lz4-sys 1.11.1+lz4-1.10.0；crate 1.28.1） | ≥95% / ≥95% | `lz4_flex` 1.0.1 README bench vs C lz4 1.10.0（Zen5 66KB JSON）：压缩 2979 vs 2722 MiB/s、解压 11422 vs 11175 MiB/s（持平或更快，A 级自述，待 S-COD-4 复测） | R2 · v1.0（S-COD-4） |
| G11 | AES-256 CTR/CBC（含 HMAC/KDF） | 加密+解密 | OpenSSL AES-NI / C 实现 | ≥90% 且 ≥1.5 GB/s（参考机） | RustCrypto `aes` 使用 AES-NI；预期达标（待 S-COD-5） | R0 · v0.2（S-COD-5） |
| G12 | CRC-32 | 校验 | zlib-ng/crc32fast 对照 | ≥95% | crc32fast 为纯 Rust SIMD（预期达标） | R0 · v0.2（S-COD-5） |
| G13 | Store | 透传 | memcpy | ≥100%（同一实现） | 两模式相同 | R0 · v0.2（Store 透传，无动作） |

### 5.3 阶段里程碑与切换点

| 阶段 | 对应版本 | 纯 Rust 状态 | 触发器 / 动作 |
|---|---|---|---|
| 阶段 | 对应版本（08） | 纯 Rust 状态 | 判定/动作 |
|---|---|---|---|
| **R0 建立期** | v0.1–v0.2 | 两个构建都出；PR 为预览构建（Zstd 只读、Zstd 写关闭） | 端口/变体/一致性套件就绪；S-COD-0..6 出首轮数据；**判定 G5/G6/G7/G11/G12/G13（v0.2）** |
| **R1 差距收敛** | v0.3–v0.4 | PR 构建公开推荐（合规/审计场景）；Deflate/Brotli 差距与对策确定 | **判定 G1/G2/G8（v0.4）**。Deflate 差距若 >10%：先向 zlib-rs 上游提 SIMD/算法补丁（人工提交，遵守上游 AI 贡献政策，§5.4），并**评估 sirocco 0.4.3 / libdeflate_nrp 0.4.0 两条更便宜的路径**（都太新：需 fuzz + 第三方复现；libdeflate_nrp 待 MSRV 1.100 与项目 1.93 对齐后再谈）；最后才评估自研 libdeflate 级 Deflate 编码器（估算 150–250 AI 活跃小时，仅当上游 6 个月内无望且两条新路都不达标） |
| **R2 补齐非 Zstd** | v0.5–v1.0 | 除 Zstd 写外 PR 全功能 | **判定 G9/G10（v1.0）**：Brotli 压缩、LZ4 复测；不达标则 HP 保留 C 实现、PR 如实标注差距，不进入 R4 达标清单 |
| **R3 Zstd 破局** | v1.1–v1.2 | 候选取证；Zstd 读/写能力判定 | **判定 G3/G4（v1.2，S-COD-2）**：若 `zstd 0.14.6 + rust-backend`（Trifecta libzstd-rs-sys 预发布）已发布、许可合适、审计+fuzz 通过且 G3/G4 达标 → PR 在 Zstd 读/写上追平并开放 `zstd_encode`；未达标维持 PR Zstd 只读。`zstd-rs` 0.1.0（Avarok，自述慢 1.5–2.3×）保留观察；**不**自研 Zstd 编码器（除非上游失败且产品决定投入）。**R3 只判 G3/G4 与是否开放 PR Zstd 写，不决定默认切换** |
| **R4 切换默认** | v1.3 最早（判定数据来自 R3 v1.2）；否则 v2.0 | 当且仅当 G1–G12 **全部**达标且连续两个 minor 保持、S-COD 复测无回归、安全审计无未关闭高危 | **仅在 R3 判定通过、且 §5.3 六条硬条件全过时触发**：下一 minor 把默认下载切为 PR 构建（`Tuckvyn` 默认 = 纯 Rust）；HP 变体改名 `Tuckvyn-hp` 作为可选加速/兼容后端；发布说明与"关于"页明示。若到 v2.0 仍未触发 → 按本节末「终局口径」收束（HP 保持默认，PR 作为可选变体保留；不设新日期） |
| **R5 移除 C** | v2.x | PR 为唯一默认；HP 若仅剩 Zstd 且无用户需求则归档 | 仅在 R4 已触发后：删除 `tuckvyn-codec-hp` 或降为不发布的可选构建；保留 C 后端源码归档直到下一个 major |

**唯一 G→判定阶段→08 版本→动作映射（D-R2-03；§5.2 的「判定阶段」列与本表一致，冲突以本表为准）**：

| G | 算法/路径 | 判定阶段 | 08 版本（08 §3 日历估算窗口） | 动作（判定后） |
|---|---|---|---|---|
| G1 | Deflate 解压 | R1 | v0.4（约启动后 10.5–19.5 周） | ≥95% → PR 采用/保留 zlib-rs 或 sirocco（若 S-COD-1 认证）；<95% → 评估 sirocco/libdeflate_nrp（fuzz+复现+MSRV），再评估上游/自研；不改变 PR 能力 |
| G2 | Deflate 压缩 1/6/9 | R1 | v0.4（同上） | ≥90%（9 级 ≥85%）→ 认证；否则评估 sirocco/libdeflate_nrp 后再评估自研；不达标如实标注 |
| G3 | Zstd 解压 | R3 | v1.2（约启动后 19.0–34.5 周） | 候选发布版+审计+fuzz+S-COD-2 通过且 ≥95% → PR 解压改用 libzstd-rs；否则保留 ruzstd 并标注 |
| G4 | Zstd 压缩 1/3/9 | R3 | v1.2（同上） | 达标 → PR 开放 `zstd_encode`（release 版）；不达标 → PR 维持只读；v2.0 复核一次，仍不达标则永久只读。R3 只判定，R4 才在 G1–G12 全过时切换默认 |
| G5 | LZMA2/XZ 解压 | R0 | v0.2（约启动后 7.0–14.0 周） | ≥100% → PR 同实现；未达 → HP 解压切 liblzma（C），PR 保留 lzma-rust2 并标注 |
| G6 | LZMA2/XZ 压缩 0–3/4–9 | R0 | v0.2（同上） | 达标 → 两模式同实现；未达 → HP 压缩切 liblzma，PR 标注 |
| G7 | BZip2 压缩+解压 | R0 | v0.2（同上） | ≥100% → 两模式同实现；未达 → HP 可启用 C libbz2 备选（许可审查），PR 保留纯 Rust 并标注 |
| G8 | Brotli 解压 | R1 | v0.4（约启动后 10.5–19.5 周） | ≥95% → PR 可作默认；未达 → HP 用 C brotli，PR 标注差距 |
| G9 | Brotli 压缩 q5/q9 | R2 | v1.0（约启动后 14.0–25.0 周） | 达标 → 认证；未达 → HP 保持 C，PR 标注差距（不进 R4 达标清单） |
| G10 | LZ4 block/frame | R2 | v1.0（同上） | ≥95%/≥95% → 两模式可都用 lz4_flex；未达 → HP 保持 C lz4，PR 标注 |
| G11 | AES-256 CTR/CBC | R0 | v0.2（约启动后 7.0–14.0 周） | ≥90% 且 ≥1.5 GB/s → 两模式同实现；未达 → HP 评估 OpenSSL 绑定（许可/体积评审），PR 不换并标注 |
| G12 | CRC-32 | R0 | v0.2（同上） | ≥95% → 两模式同实现；未达 → 评估硬件加速实现，仍两模式同源，不阻断发布 |
| G13 | Store 透传 | R0 | v0.2（同上） | 同一实现（copy+CRC），无动作 |
| —（切换门） | R4 默认切换 | R4（仅在 R3 判定通过后） | v1.3 最早；否则 v2.0 | G1–G12 全过 + 六条硬条件 → 切换默认；未触发 → 按「终局口径」保持 HP 默认、PR 可选 |

> **G4 的 R3/R4 分工**：**R3（v1.2）负责判定 G4 是否达标并决定是否开放 PR 的 `zstd_encode`**；**R4（v1.3 最早，否则 v2.0）不判定 G4 本身**，只在 G1–G12 全部达标且六条硬条件满足时执行「默认切换」。若 G4 达标但其他 G 未达标 → PR 可写 Zstd，但默认仍 HP；若 G1–G12 全过但 G4 未过 → 不可能切换默认。

**终局口径（rev3，D-R2-10）**：到 v2.0 时若 G1–G4（Deflate 解压/压缩、Zstd 解压/压缩）仍未达标——按现有证据 G1 很可能不达标、G3/G4 的 `libzstd-rs-sys` 仍是预发布且编码侧清理/资助/发布时间未核实——则**产品状态为「HP 保持默认、PR 长期作为合规/可审计可选变体」**：不再排期默认切换、不再宣传「纯 Rust 默认/更快」，`zstd_encode=false` 在 PR 能力表如实标注；已投入的上游贡献继续按 §5.4 进行但不构成承诺。08 的 K-1.3-01（24 h，切换准备）与 K-2.0-01 中「纯 Rust 默认收尾」部分均为**条件触发**，未触发时不消耗预算、不入排期。v1.3/v2.0 的「纯 Rust 默认」只是条件目标，不是时间承诺。

**切换到纯 Rust 默认的硬条件（全部满足才算）**：
1. G1–G12 全部达标（含日常默认级别，Zstd 写是必须项，否则只能叫"纯 Rust 只读 Zstd"）；
2. 连续两个 minor 的 nightly bench 无 >3 个百分点的回落；
3. 互操作矩阵（7-Zip 26.06、Bandizip 8.03、WinRAR 7.30 读、系统 tar/xz/bzip2/zstd）在 PR 产物上 100% 通过；
4. 安全：`cargo audit/deny` 无未修复高危；C 相关迁移后 SBOM 无 C 编解码条目；
5. 体积/许可：PR 构建不含 GPL/LGPL/UnRAR 派生；法与合规复核通过。
6. 产品决定：Lead + 评审员书面确认（无自动切换）。

**失败退路**（任一触发，不切换）：
- 到 v2.0 G4（Zstd 写）仍未达 → 默认保持 HP；PR 继续作为"合规/可审计"变体发布，能力表如实标注 `zstd_encode=false`。
- 某个纯 Rust 实现出现正确性问题/安全公告且 30 天无修复 → 该算法在 PR 构建中降为"不支持"（不静默降级到 C），HP 不受影响。
- 上游停止维护（如 ruzstd/ lzma-rust2 30 天无提交且无 release）→ 触发 04 的依赖风险流程：寻找维护者/fork/替代；PR 能力表相应调整。
- 任何阶段都**不允许**为达标而修改 benchmark 定义或语料；不允许发布未实测的"纯 Rust 更快"宣传。

### 5.4 上游贡献与自研边界

- **优先上游**：zlib-rs（Trifecta）、libzstd-rs（Trifecta）、ruzstd（killingspark/zstd-rs）、libbz2-rs-sys、lzma-rust2 的优化 PR。贡献遵守各上游政策（例：ruzstd README 要求 AI 生成贡献必须由人类阅读、验证、决定并**由人类**发起 PR 与沟通——我们的流程是：AI 产出补丁与 benchmark → 人类维护者复核 → 人类提交/对话）。
- **自研触发条件**：仅当某算法门槛在对应阶段判定失败，且上游路线图无可接受时间点（>6 个月）时，才评估自研实现或自研 SIMD。评估顺序：贡献补丁给上游 → 自研同许可 crate（如 `tuckvyn-deflate`）→ 失败退路（保持 HP 默认）。
- 自研代码不得复制 GPL/LGPL/UnRAR 派生源码；参考公开论文/规范与 CPU 指令集手册；审计要求同 `tuckvyn-codec` 端口（fuzz、Miri、ASan 对 C 不适用但对自研 Rust 的 unsafe 必跑）。

## 6. 默认模式与用户体验

| 项 | v0.1–v0.2 | v0.3–v1.1 | 切换后（条件满足时：最早 v1.3，否则 v2.0；未达则不发生） |
|---|---|---|---|
| 默认下载 | HP | HP | PR（改名"标准版"）；HP 变体改为可选 |
| PR 构建定位 | 内部/预览（能力缺口明示） | "合规/可审计推荐"一等变体；Zstd 写缺省 | 默认；HP 仅作加速/兼容可选 |
| "关于"页 | 显示模式、后端列表与版本、能力缺口 | 同左 + "为什么此构建是纯 Rust"链接 | PR 显示"纯 Rust 全链路"；HP 标注"含 C 编解码，速度优先" |
| 升级路径 | 两变体同版本号、同数据格式/设置；用户可互换安装，设置兼容 | 同左 | HP → PR 可直接覆盖安装，设置保留，Zstd 写能力变化在更新说明列出 |

**风险提示**：用户混淆两种构建是主要体验风险。缓解：安装包文件名/标题/关于页/`--version` 四处一致标注；PR 构建首次启动"这是什么构建"一次提示（可关闭）；不支持的能力置灰并带解释，不静默失败。默认 HP 的取舍是产品决定：`Bandizip 级体验`要求 Zstd 写可用且快，而纯 Rust Zstd 目前只有预发布编码路径（未审计/未实测，ruzstd 写速度不足）；PR 作为合规/可审计选项从 v0.3 起就完整存在。

## 7. 许可、体积、供应链与安全

### 7.1 许可影响

| 组件 | 模式 | 许可 | 义务 |
|---|---|---|---|
| libdeflate（经 libdeflater） | HP | MIT | 保留版权与许可文本；NOTICE |
| zstd（经 zstd-sys） | HP | BSD-3-Clause（或 GPLv2 二选一，选 BSD-3） | 保留版权声明与免责声明 |
| brotli C（若启用） | HP | MIT | 保留声明 |
| lz4 C（若启用） | HP | BSD-2-Clause | 保留声明 |
| liblzma（仅若 G5/G6 不达标时 HP 启用） | HP | 0BSD/公有领域（以 crate 发布为准） | 保留声明；不得引入 GPL 的 xz 工具代码 |
| lzma-rust2 | 两模式 | Apache-2.0 | LICENSE/NOTICE |
| bzip2 0.6.1 / libbz2-rs-sys | 两模式 | bzip2-1.0.6（纯 Rust 实现） | NOTICE + 商标/署名条款（沿用 v1.3 法务确认结论） |
| brotli（纯 Rust）、lz4_flex、ruzstd、flate2、zip、sevenz-rust2、crc32fast、RustCrypto | 两模式 | MIT/Apache-2.0/BSD-3 等宽松 | 逐一列入 NOTICE/SBOM |
| **候选（未进默认）** sirocco 0.4.3（若 S-COD-1 认证并采纳） | HP 或 PR | MIT OR Apache-2.0（crates.io 已核） | 进 NOTICE/SBOM；2026-10 新建，须 fuzz + 第三方复现 + 审计后才能进默认构建 |
| **候选（未进默认）** libdeflate_nrp 0.4.0 | HP 或 PR | MIT（crates.io 已核） | 2026-11 新建、仅 5.7k 下载；**MSRV 1.100 与项目 1.93 冲突**，待对齐后再评估；须 fuzz + 复现审计 |
| **候选（未进默认）** libzstd-rs-sys 0.0.1-prerelease.2（`zstd + rust-backend` 路径） | PR（候选 Zstd 读/写；待 G3/G4） | BSD-3-Clause（crates.io + Cargo.toml 双证已核，去 [待验证]） | **预发布须 Cargo.lock 钉死**并在 SBOM 标注 `0.0.1-prerelease.2`；发布版前不得作为 GA 依赖；须发布版 + 审计 + fuzz + S-COD-2 通过 |
| **候选（观察）** zstd-rs 0.1.0（Avarok，纯 Rust） | PR（观察，未达标） | MIT OR Apache-2.0 | 自述大帧压缩慢 1.5–2.3×（vs zstd 1.5.7）→ 估不达 G4；仅观察，不进默认 |

- 默认 HP 构建不得包含 GPL/LGPL（含 7-Zip C++ 的 LGPL-2.1+）或 UnRAR 派生代码。纯 Rust 构建同样不得包含（PR 只删 C，不会引入新许可）。SBOM（CycloneDX）按变体分别生成；NOTICE 分"公共"与"HP 追加"两部分。**预发布/新库依赖必须 `Cargo.lock` 钉死，并在 SBOM 以实际解析版本标注（含 `-prerelease.N` 后缀）**；SCA 豁免只适用于白名单内的内存安全依赖（PR 构建），HP 的 C 绑定不适用。
- `bzip2-rs`/`bzip2-sys`/`legacy-zip`/`unrar`/`unrar-sys`/`zopfli` 默认路径的禁用规则沿用 04 §2（zopfli 仅 P2 最高档评估，不进 HP 默认选择）。

### 7.2 二进制体积与性能代价（估算，待 S-COD-6 实测）

| 项 | HP 相对 PR 的增量（估） | 说明 |
|---|---|---|
| C 编解码代码 | +1.5–3.5 MB/平台（strip 后） | libdeflate ≈0.1–0.3MB、zstd ≈0.6–1.0MB、brotli ≈0.5–1.0MB、lz4 ≈0.1MB（[推断]，以实测为准） |
| 编译时间 | +30–60%（C 编译、LTO 变慢） | CI 两条构建线并行 |
| 交叉编译/签名 | 更复杂（Windows MSVC CRT、macOS universal、Linux glibc 2.28 基线） | 沿用 04 §6 打包基线；PR 构建更易移植（musl 候选） |
| 启动内存/运行时 | 无显著差异 | 编解码器按需构造；并行缓冲受 02 §7 预算约束 |
| 攻击面 | C 解析器内存安全风险 | 见 §7.4 缓解；HP 不声称内存安全 |

### 7.3 纯 Rust 构建的允许清单（CI 强制）

- **禁止**：`zstd-sys`、`libdeflater`、`brotli-sys`、`lz4-sys`、`liblzma-sys`、`bzip2-sys`、`unrar-sys`、`unrar`、任何 `*-sys` 中会编译 C/C++ 的 crate、`cc` 构建脚本产物、`bindgen` 生成的本地库依赖。
- **允许（白名单，需逐项登记）**：OS API 绑定 `windows-sys`/`windows`、`objc2` 家族、`libc`、X11/Wayland 协议库（`x11rb`/`wayland-client` 等，若 CPUI 传递引入）、`web-sys` 不需要；`ring`/`aws-lc` 等不在 v1.x 依赖中（无 TLS）；**`tuckvyn-codec-common` 及其纯 Rust 依赖（lzma-rust2、libbz2-rs-sys、brotli、lz4_flex、RustCrypto、crc32fast）列为允许并登记**（PR/HP 两构建同源；禁止的是 C 绑定 crate，不是 common）。检查手段：`cargo tree --target <triple> -e normal` + 对 `*-sys` 清单人工/脚本比对白名单；`cargo build --locked` 后对构建脚本输出做审计；CI 失败即阻断 PR 发布。
- 说明：`zip`/`flate2` 在 PR 构建中只启用纯 Rust 特性（`flate2` → `zlib-rs`；`zip` 的 `deflate` 经 flate2/zlib-rs；不启用 `bzip2-rs`、`legacy-zip`、`zstd`（C））。`flate2` 传递带入 `zopfli` 的情况：PR 默认不启用 zip 的 zopfli 最高档，仅断言其不在默认压缩调用路径（沿用 01 AC-P-01 的 zopfli 口径）。

### 7.4 C 后端的安全缓解（HP 模式）

1. 版本钉死（`=x.y.z` 或 `~`），C 库安全公告（libdeflate/zstd/brotli/lz4 的 CVE、RustSec 对 zstd-sys 的公告）纳入月度审计与发版前检查。
2. 与 PR 相同的输入面：所有解压输出经 `tuckvyn-security` 配额/取消/校验；路径/名称规则在容器层，不依赖编解码器；损坏容器/畸形流由 fuzz 语料覆盖两后端。
3. CI 增加 C 后端的 ASan/UBSan 构建（Linux clang）跑安全语料与随机 fuzz 30 分钟/日；`cargo-fuzz` 目标分别链接两个 provider。
4. 解密/加解密在 HP 与 PR 共用一个纯 Rust 实现（RustCrypto），减少 C 代码处理密码材料的面积。
5. 发布前 SBOM 对照；C 库升级必须附上游 changelog 与安全说明；升级后重跑全量互操作 + 安全用例。
6. 失败处置：若某 C 库出现未修复高危且 30 天内无补丁 → 该算法在 HP 构建中临时切到备选（纯 Rust 或另一 C 实现），并在发布说明中说明；PR 构建不受影响。

## 8. 测试、验收与门禁

| 层级 | 内容 | 适用 |
|---|---|---|
| 端口一致性 | `tuckvyn-codec-conformance`：同一向量集（空/1B/随机/全零/高压缩/Silesia/损坏/截断/错 CRC）对两 provider 输出互解；压缩输出在解压后字节等价；拒绝路径一致；`finish()` 语义一致 | CI 每次 PR，两变体 |
| 互操作矩阵 | HP 产物与 PR 产物各自生成的包，由 7-Zip 26.06 / Bandizip 8.03（Win）、系统 tar/xz/bzip2/zstd 读；ZIP AES/ZipCrypto 交叉读；7z 由 7-Zip 与 sevenz-rust2 互读 | 发版门禁，两变体 |
| 安全语料 | 05 §4.4 全量 + 双 provider 各跑一遍；C 后端 ASan/UBSan | PR + nightly |
| 单元/属性 | 端口编解码 roundtrip proptest（有界输入）；AES/KDF 已知向量（NIST/WinZip AES 测试向量） | CI |
| 性能 | §5.1 协议；`bench/codec-matrix` 输出 `provider × algorithm × level × path` 吞吐/压缩率；HP 选择“是否仍最优”检查 | nightly + 发版前 |
| 特性组合 | S-COD-2 覆盖 `zip` 9.10.1 `default-features=false` + `zstd-rs` 特性、`sevenz-rust2` `zstd = dep:zstd` 与 `zstd + rust-backend` 三组合的编译/互操作/能力断言（与 K-0.1-15 SPIKE-COD-0 联动，DB-R2-14） | v0.1 结论 + CI（PR/HP 两变体） |
| 依赖断言 | 见 §7.3；两变体 `cargo tree` + `cargo deny` | CI 每次 PR |
| 体积 | 记录两变体三平台安装包与可执行体大小；HP 增量 >5MB 或 PR 出现 C 编译痕迹 → 阻断发版并解释 | 发版前 |
| 能力一致性 | 对 `caps()` 为 false 的方法，CLI 返回 `E_UNSUPPORTED_FEATURE`、GUI 置灰带解释、解压遇到该方法的条目报 `UnsupportedFeature`（不崩溃、不静默跳过） | 集成测试 |

验收标准（本轮新增，编号供 01/05 引用）：

- **AC-DM-01**：`cargo build --locked` 两变体构建成功；`cargo tree` 断言 HP 含且仅含 §4 所列 C 编解码 crate，PR 零 C 编解码 crate；`cargo test` 两变体全绿。
- **AC-DM-02**：同一组 ZIP/AES/7z/gz/bz2/xz 样本，两变体的列表、解压内容、错误码、拒绝原因逐字节/逐字段一致（除能力缺失导致的 `UnsupportedFeature`）。
- **AC-DM-03**：`tuckvyn --version --json` 输出 `mode`、`capabilities`、`backend_ids`；"关于"页一致。
- **AC-DM-04**：PR 构建在 Zstd 读上可用（ruzstd），写操作被能力门禁拦截并给出明确文案；HP 构建 Zstd 写可用。
- **AC-DM-05**：§5.2 的 G1–G12 每项在发版报告中有参考机实测值与相对 C 的百分比；未达项在 PR 构建能力表与发布说明如实标注。
- **AC-DM-06**：`tuckvyn-format-*`/`tuckvyn-app`/`tuckvyn-security` 无直接压缩库依赖（CI grep 与 `cargo tree` 证明）；模式差异代码仅位于 `tuckvyn-codec-{rust,hp}`、`tuckvyn-codec-suite` 的 feature 装配与 feature 表，源行占比 <1%（tokei 报告）。格式层只依赖 `tuckvyn-codec` API，app 是唯一依赖 suite 的产品 crate。
- **AC-DM-07**：HP 构建 ASan/UBSan 任务绿；两变体 fuzz 30 分钟无 panic；安全语料全过。
- **AC-DM-08**：纯 Rust 默认切换检查单（§5.3 六条）在每次 minor 发布时填写；未全部满足不得改默认。

## 9. 关键假设与待验证项

| 编号 | 假设 | 证据 / 状态 | 验证 |
|---|---|---|---|
| C-1 | Zstd 纯 Rust 在 2027 年前无法在编码上达 C 的 90%（G4）——**rev2 改为待验证**：`libzstd-rs-sys` 预发布（2026-06-01 公告）官方 dashboard 压缩 cycles 0.98–1.01×（≈C），但编码侧清理未完成、预发布；2027 Q1 路线图无一手核实 | Trifecta dashboard（2026-12-19 快照，A 级未独立复核）+ 博客 2026-06-01 | S-COD-2 直接测 `zstd 0.14.6 + rust-backend`（编+解，参照 zstd 1.6.0）；发布版+许可+审计+fuzz 前不 GA；若达标可提前给 PR 开 Zstd 写 |
| C-2 | Deflate 纯 Rust 可在默认级别达 libdeflate 的 90%（G2）——**存疑**：按 sirocco 自述反推 zlib-rs 解码约 libdeflate 的 51–80%，G1≥95% 很可能不达标、G2 也悬 | `zlib-rs` 自述不含 libdeflate 对比；`sirocco 0.4.3` 自述解压比 libdeflate 1.26 快 25–95%、比 zlib-rs 0.6 快 55–155%，压缩 L1 477 MB/s≈2.6×zlib、L9 134 MB/s≈6.4×zlib（A 级自述，2026-10 新建未审计）；`libdeflate_nrp 0.4.0` 与 libdeflate 逐字节一致但 MSRV 1.100 与 1.93 冲突（观察） | S-COD-1（v0.2，K-0.2-07）复测对象：zlib-rs 0.6.10、sirocco 0.4.3、libdeflate_nrp 0.4.0（观察）；自研 150–250h 前先评估 sirocco/libdeflate_nrp 两条更便宜路径 |
| C-3 | LZMA/XZ、BZip2、AES 纯 Rust 已达标（G5–G7、G11）——**目标/待 S-COD 认证**（当前仅 A 级自述，见 §4 认证状态） | 官方自述（A 级），未在本项目参考机复测 | S-COD-3（含 G7）/5（v0.2，K-0.2-07） |
| C-4 | Brotli、LZ4 纯 Rust 与 C 差距 ≤10%（G8–G10）——LZ4 有 lz4_flex 自述 bench 持平或更快；Brotli README 无 C 对比数据，仍未知 | `lz4_flex` 1.0.1 README bench（A 级自述）；Brotli 无直接数据 | S-COD-4/5（v0.2，K-0.2-07）自测 |
| C-5 | `zip` 9.10.1 的 raw 读写入口足以支撑端口；否则最小 fork 成本可接受 | 未核实（API 细节待 S-COD-0） | SPIKE-COD-0（v0.1，K-0.1-15） |
| C-6 | HP 增量体积 ≤3.5MB、PR 构建无隐藏 C 编译 | [推断] | S-COD-6（v0.2，K-0.2-07） |
| C-7 | 用户接受"默认 HP、PR 可选"到 v1.x；合规用户对 PR 构建有真实需求 | [推断]；待用户访谈/下载数据 | 产品指标（PR 构建下载占比、反馈）；不是 v1.0 阻塞项 |
| C-8 | 上游愿意接受性能补丁（尤其 ruzstd 的 AI 贡献需人类提交/沟通） | 已读 ruzstd 政策（A 级） | 贡献流程在 R2 前演练一次 |
| C-9 | 纯 Rust 默认是**条件目标**而非时间承诺（D-R2-10 终局口径）：到 v2.0 时 G1–G4 可能仍未达标（G1 很可能；G3/G4 预发布/资助/发布时间未核实） | 06 §5.3 终局口径；G1–G4 证据见 §5.2/§9 | 每次 R3/R4 判定与 08 CP-4 复审；未触发不排期、不消耗 K-1.3-01/K-2.0-01 的切换工时、不宣传「纯 Rust 默认」 |

## 10. 与旧口径的差异清单（供 00–05/README/REVISION 对齐）

> rev2 补注：本节 diff 相对第一轮 02；G1–G4/C-2 的证据与"2027 Q1"措辞已在 §4/§5 更新（analyst-b-r2 dcf2ffb：DB-R2-12/13）。纯 Rust 收敛的判定**不放宽门槛**，只更新候选与时间窗口：`zstd+rust-backend` 预发布、`sirocco`、`libdeflate_nrp` 都需 S-COD-* 复测 + 审计/fuzz，未过门槛前 PR 构建保持现有能力表（Zstd 只读）。

1. 旧"标准版唯一 C 后端 zstd-sys"→ 新：HP 默认含 libdeflate/zstd/(可选 brotli C)/(可选 lz4 C)，具体以 §4 为准；PR 零 C。
2. 旧"pure-rust 档仅关闭 zstd"→ 新：PR 是完整一等变体，有独立能力表与收敛路线；`flate2` 后端从 miniz_oxide 改为 zlib-rs；PR 中的 zstd 读由 ruzstd 提供。
3. 旧"默认只用纯 Rust + 1 个 C 后端"→ 新：默认按算法最优，纯 Rust 是另一构建变体；长期目标仍是纯 Rust 默认（门槛见 §5）。
4. 旧"多线程解压列 P1/P2 评估"→ 新：HP 模式 v0.4 引入条目级并行与非固实块并行（02 §3、07）；PR 同获条目级并行；主性能门槛仍以单线程认证算法，另设并行加速比门槛（07）。
5. 旧"版本里程碑 M0–M3 / 2–3 名工程师人日"→ 新：v0.1–v1.0 版本序列与 AI 活跃工时/日历三档（08）；旧人日表仅作 v0.1 范围参考。
6. rev3（reviewer-r2 D-R2-03/10/11/12/13/18）：G 表判定阶段与 08 版本一一对应（G2→R1/v0.4、G3/G4→R3/v1.2；R4 只做默认切换、不判 G；唯一映射表见 §5.3）；G4 的 R3/R4 分工与终局口径（v2.0 未达标保持 HP 默认）写入 §5.3；HP/PR 共享纯 Rust 实现抽为 `tuckvyn-codec-common`（§2.1/§3.1）；§4 选择表标为「目标选择/待 S-COD 认证」并允许 HP Deflate 选 sirocco（DB-R2-12）；§7.1 增 sirocco/libdeflate_nrp/libzstd-rs-sys/zstd-rs 许可与钉版/SBOM 注记（DB-R2-18）；§2.3/§8 增特性组合子项（DB-R2-14）。
7. v2.1（2027-01-02）：编解码核心按可复用分层调整（新增 `tuckvyn-codec-suite` 作为模式装配/默认 provider；格式层只依赖 `tuckvyn-codec` API 并由参数注入 provider；`tuckvyn-app` 为产品装配根；`tuckvyn_codec()` 取消，改 suite `provider()`/`caps()`）；feature 归属为 common 按算法可选（补入 brotli/lz4_flex，默认空）、provider 默认 `full`、suite 拥有 `mode-hp`/`mode-rust` 并保持互斥、产品包转发并取消 `gui`/`cli` feature；禁止 `--all-features`；双 provider 对比仅由 conformance 直接依赖；PR 白名单补 brotli/lz4_flex；详见 09（AC-REUSE-01..07）。
