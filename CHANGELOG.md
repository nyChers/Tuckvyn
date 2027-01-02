# Changelog

所有重要变更记录于此；格式参考 Keep a Changelog，版本遵循语义化版本。

## [0.2.0-alpha.1] - 2027-01-02

v0.2 alpha：新增归档浏览与插件体系，修复 7z AES-256 与 TAR GBK 外部互操作，完成双变体全量验收（Windows 11 x64 实测）。

### Added

- **归档浏览**（task-29/31）：CLI `browse` / `cat` 与桌面端归档浏览页；只读 VFS 归一化显示敌意条目名，`cat` 请求侧同样归一化且绝对路径请求以 `E_IO` 失败，写盘仅在 `-o`/cwd basename 内落地；`extract` 严格拒绝遍历条目（`E_SECURITY_PATH_TRAVERSAL`、零落盘）。
- **插件体系**（task-30/31）：内置 `builtin.zip/tar/gz/7z` 与外部插件（`plugin.toml` 清单 + JSON-Lines 协议 v1，30 s 超时 / 4 MiB 行上限）；CLI `plugins list|enable|disable|test`（`--json`、`E_PLUGIN_*` 错误码、`plugins.json` 持久化）；桌面端插件页；示例插件 `plugins/sample-tar-lister`。
- **验收与工具**（task-33/32）：`browse_cli.rs`（5 项）与 `plugins_cli.rs`（5 项）CLI 验收测试；`scripts/interop-acceptance.ps1` 追加 32 项 CLI 冒烟与 `-SkipTests`；`scripts/bench.ps1` 对瞬时 `E_IO_PERMISSION` 重试并记录次数；新增 [v0.2 验收报告](docs/v0.2-test-report.md)、[v0.2 发布说明](docs/v0.2-release-notes.md)、[v0.2 互操作报告](docs/v0.2-interop-report.md) 及 ADR（归档浏览、插件体系、7z AES-256、TAR 名称编码）。
- workspace 版本升至 `0.2.0-alpha.1`（`Cargo.lock` 20 个包版本条目同步）。

### Fixed

- **7z AES-256 外部互操作**（task-34）：口令在 KDF 边界统一编码为 UTF-16LE（`password.rs`，读写共用入口），修复与 7-Zip 26.07 / Bandizip 7.36 的双向口令失败；7z AES + Store 错口令错误码由 `E_CORRUPT_ARCHIVE` 更正为 `E_WRONG_PASSWORD`（复测期发现并追加修复）。
- **TAR/TAR.GZ GBK 文件名**（task-35）：legacy 名称按宿主 ANSI 代码页（CP936→GBK 等）解码，写端非 ASCII 名写 UTF-8 PAX；Bandizip 写成 `?` 的非法 Windows 名条目 `extract` 安全拒绝该单条（known-name-skip），其余逐字节还原。
- **验收套件**：`sevenz_encryption_interop.rs` 的 `create --json` 断言改为 `format=="7z"` 且 `entries==7`；外部 manifest 两行 Bandizip TAR/TGZ notes 补齐。
- **lint/格式**（Lead 授权的机械修复，无行为/API/错误码/IO 语义变更）：14 条 clippy 修复（`tuckvyn-plugin`、`tuckvyn-format-tar`、`tuckvyn-app`、`tuckvyn-desktop`、验收测试）与 31 个文件 CRLF→LF 行尾归一。

### Verified

- 双变体 `cargo test --workspace --locked -- --test-threads=1`（rust 附加 `--no-default-features --features mode-rust`）：各 66 targets，**339 passed / 0 failed / 1 ignored**；`cargo build --workspace --locked` 双变体、`fmt --check` 与两变体 `clippy --workspace --all-targets --locked -- -D warnings` 均 0 退出码（基于 dev `00ea3f7` 之上的 `dev-impl-e` `0506869`/`2557728`）。
- `scripts/interop-acceptance.ps1 -Mode all`：hp 与 rust 各 **57 passed / 0 failed / 1 ignored**（8 个跳过原因如实记录），CLI 冒烟 32/32，overall PASS。
- 外部互操作矩阵（7-Zip 26.07 + Bandizip 7.36，固定样本 44 归档 + manifest）：hp 与 rust 均 **PASS=185 FAIL=0 SKIP=0**（含 task-34 追加的 4 条 Store 错口令负向行）；Rust 回归 `external_interop`、`sevenz_encryption_interop` 的 default 与 ignored 套件双变体均 PASS；`docs/v0.2-interop-report.md` 以 hp 主运行于 2027-01-02T17:19:13 刷新。
- bench 终版（64 MiB × 12 行 × 5 次中位数，静默窗口，0 次重试）：相对 v0.1 基线无功能回归，详见 `docs/v0.2-test-report.md` §2.4。

### Known limitations

- 加密密文本身损坏在 7z 语义下仍可能报 `E_WRONG_PASSWORD`；7z 不支持加密头写入（`-mhe=on` 仅 7-Zip 创建 → Tuckvyn 读取）；未覆盖空口令、超长口令、非法 UTF-8 口令、部分条目加密、非默认 KDF 迭代数、多卷/自解压。
- Bandizip 以 `?` 表示无法编码字符的 TAR 条目在 `extract` 中被安全拒绝该单条（外部有损）；非 Windows 的 TAR legacy 名称走 CP437 兜底未实测。
- 插件 CLI 端到端用例未覆盖 `E_PLUGIN_PROTOCOL` / `E_PLUGIN_TIMEOUT` / `E_PLUGIN_FAILED`（协议级由产品 41 项测试覆盖）。
- 沿用 v0.1：RAR 未注册；BZ2/XZ/ZST/TAR.* 只读；纯 Rust Zstd 编码不可用；无分卷、7z 原地编辑、密码本、背压队列、并行提取、安装器/文件关联/右键菜单/签名。
- 仅 Windows 11 x64 实测；macOS/Linux、GitHub Actions runner 未实跑；`git push` 凭据过期，本版提交保留在本地。

## [0.1.0-alpha.1] - 2027-01-02

首个内部 alpha 版本：首个可运行、可验证的 Tuckvyn 纵向切片（Windows 为主要验证平台，macOS / Linux 未实机验证）。

### Added

- 统一编解码 API（`tuckvyn-codec-api` / `common`）与共享纯 Rust 算法，提供两套 provider：HP（多线程库加速）与纯 Rust（`mode-rust` 特性），同一编解码一致性套件在两种模式下各 17 条通过。
- 格式层（`tuckvyn-format-zip`、`format-tar`、`format-stream`、`format-sevenz`）：ZIP 读写（store / deflate / zstd、ZIP64、AES-256、ZipCrypto 只读）、TAR / TAR.GZ / GZ 读写与 TAR.BZ2 / TAR.XZ / TAR.ZST / BZ2 / XZ / ZST 只读、7z 读写（LZMA2、AES-256）。
- 安全写入管线（`tuckvyn-security`）：路径校验、链接策略、配额、临时目录与原子提交；启动清扫。
- 应用门面（`tuckvyn-app`）与 CLI（`tuckvyn-cli`，8 个子命令）；CPUI 单窗口桌面壳（`tuckvyn-desktop`，未签名）。
- 验收套件（`tuckvyn-acceptance`）：互操作、冲突、损坏/截断、加密、恶意 ZIP、双变体一致性等 43 条在 HP 与纯 Rust 两种变体下均通过；工作区测试双变体各 209 条通过。
- 研究、架构设计、评审记录与验收报告（`docs/`）；CI 工作流模板（`ci/github-actions-ci.yml`，未在 runner 实跑）。

### Verified

- 双变体 `cargo test --workspace`：各 209 passed / 0 failed / 0 ignored；`cargo fmt --all -- --check` 与两变体 `cargo clippy --workspace --all-targets -- -D warnings` 均为 0 退出码（合并 dev 后复验）。
- HP 性能基线（64 MiB，3 次，见 `docs/v0.1-test-report.md` §5）：ZIP 可压缩写/解约 140.7 / 159.8 MiB/s；7z 写/解约 19.2 / 404.4 MiB/s。数值随机器与样本波动，仅作回归基线。

### Known limitations

- RAR 未注册（有密码时清晰报未实现）；BZ2 / XZ / ZST 系列为只读；纯 Rust 变体的 Zstd 编码不可用（显式跳过）。
- 分卷读写、7z 包内编辑、密码本、可背压任务队列与并行解压调度尚未实现；无安装包、文件关联与 Shell 右键；未签名。
- 外部 7z 工具互操作未验证（本机无 7z 可执行文件）；macOS / Linux 未实机验证；未在 GitHub Actions runner 上实跑 CI。
