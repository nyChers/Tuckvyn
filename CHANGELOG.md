# Changelog

所有重要变更记录于此；格式参考 Keep a Changelog，版本遵循语义化版本。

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

