# Changelog

所有重要变更记录于此；格式参考 Keep a Changelog，版本遵循语义化版本。

## [Unreleased]

### Added

- **Tuckvyn 品牌图标（应用图标）**：蓝底白标「T = 交错拉链 + 拉头拉孔」；母版 `assets/branding/tuckvyn-icon.svg`，导出 9 档 PNG（16–1024）、7 帧 `tuckvyn.ico` 与 11 块 `tuckvyn.icns`（含 macOS 约 80.5 % 瓦片的留白版本），可由 `scripts/build-icons.py`（Pillow，可选 Edge/Chrome/Chromium 无头渲染 SVG）重建；规格见 [docs/design/brand-icon.md](docs/design/brand-icon.md)。
- **桌面端图标集成**：窗口图标由内嵌 256 PNG 传入 `Options::icon`；侧栏品牌区改为 28 px 应用图标；Windows exe 图标与版本资源由 `build.rs` + `winresource 0.1.34` 嵌入（仅 `cfg(windows)` build-dependency，`Cargo.lock` 新增该包）；新增单测 `embedded_brand_icon_decodes_at_256`。

### Changed

- **桌面界面重塑（UI 基线）**：应用外壳改为「左侧栏 + 页头 + 内容区」——固定 232 px 侧栏（品牌区、带图标的工作区导航、底部外观下拉与版本号）；页头只保留标题/副标题，仅压缩管理页在右侧放打开/解压/新建/测试/关于；内容区统一 20 px 内边距与 10 px 间距。主题令牌在 CPUI 默认主题上叠加 Slate 中性底色、强调色 `0x2563eb` 与 8 px 控件圆角。
- 压缩管理、归档浏览、插件三页去除重复标题、按钮与说明行：空态居中并带图标；错误行、预览与“最近结果”改用 surface 卡片；归档摘要改为带图标卡片；提取主按钮随选中状态切换；插件表格与条目表占满可用高度；对话框底部按钮改为右对齐（取消在左、主操作在右）。
- 无头渲染冒烟扩展到 7 张截图（压缩管理空态/已打开/浅色主题、归档浏览、文本预览、插件、新建对话框），并写出到 `target/desktop-smoke/`；新增 `view::tests::brand_tokens_are_applied_to_both_themes` 校验品牌令牌。新增 [UI 风格指南](docs/design/ui-guidelines.md) 并在桌面端 README 记录界面结构。

## [0.3.0-beta.1] - 2027-01-02

v0.3 beta：体验基线——智能解压、名称编码检测与手动覆盖、逐条测试报告、用户级 Shell 集成、主题/高 DPI/拖出缓存与 LZ4 只读；验收同时发现并修复了 TAR 自动编码检测的一处回归（D-v03-1）。

### Added

- **智能解压（F-06，task-37）**：`extract --smart`；所有条目共享同一顶层目录时直接解到目标目录，否则解到 `<目标目录>/<归档名>/`；应用层 `tuckvyn_app::smart::{plan_smart_extract, SmartExtractPlan, SmartExtractReason, sanitize_folder_name, archive_folder_name}` 与 `ArchiveService::extract_smart`；`--smart --json` 增 `smart` / `destination` / `reason` / `top_level_dir`；与普通解压共用安全管道。
- **名称编码检测与手动覆盖（F-07，task-36）**：`NameEncoding` 增 `Gb18030`；ZIP/TAR legacy 名按「结构线索 → UTF-8 有效性 → 自动检测（GBK/GB18030/Big5/Shift_JIS/EUC-KR，阈值 75）→ CP437 回退」；`list|browse|extract|test --encoding auto|<label>`（别名如 `cp936`、`932`）；JSON 增 `encoding` / `encoding_source` / `encoding_confidence`；`info --json` 带 `encoding`；桌面端编码下拉。
- **测试报告（F-08，task-37）**：`TestReport` 增 `entries: Vec<TestEntryResult>` 与 `passed` / `failed` / `skipped` / `unsupported`；`test --report-json FILE`（与 `--json` 同一稳定文档）与 `--report-txt FILE`；新增 `TestSink::is_cancelled` / `test_archive_with_cancel`。
- **Shell 集成基础（F-03，task-38）**：新 crate `tuckvyn-shell` 与 CLI `shell install|uninstall|status|run`；Windows 用户级 `HKCU\Software\Classes` 写入 `*\shell\Tuckvyn` 四个 verbs（`extract-here`、`extract-smart`、`open`、`compress-zip`）与 `OpenWithProgids`（不劫持默认关联）、多选聚合（`%TEMP%\tuckvyn-shell-agg`，settle 400 ms、最长等 3000 ms）；Linux 输出 XDG `.desktop`/`mimeapps`/图标，macOS 输出 `Info.plist` 模板；`--root` 仅用于测试隔离。
- **桌面端（F-13/F-05，task-39）**：主题 `system | light | dark` 持久化并跟随 CPUI；`TextScale::System` 与 zh-CN 字体回退链；拖出解压缓存 `<temp>/Tuckvyn/dragout/s<会话>/t<任务>/...`，配额 LRU 默认 1 GiB（可调 256 MiB–8 GiB）；桌面测试 81 条。
- **LZ4 只读（task-40）**：`tuckvyn-codec-common::lz4_codec` 基于 `lz4_flex`（仅解码）；`tuckvyn-format-stream` 新增 `Lz4Format`（frame 头校验：魔数/FLG/BD/首帧头校验和/字典标志，块后 XXH32）；`FormatId::Lz4` 注册；`list/browse/info/test/extract/cat` 可用；`create` 返回 `E_UNSUPPORTED_FEATURE`；旧 legacy 帧与字典帧明确拒绝。
- **验收与文档**：`smart_extract.rs`、`test_report.rs` 等验收测试与 ZIP/TAR 编码语料自测（ZIP 自动 127/132=96.21%，TAR 116/119=97.48%，手动 100%）；新增 [v0.3 验收测试报告](docs/v0.3-test-report.md)、[v0.3 互操作报告](docs/v0.3-interop-report.md)、[v0.3 发布说明](docs/v0.3-release-notes.md)；`.gitattributes` 增 `* text=auto eol=lf`（保留 LZ4 夹具 `-text`）；`dist/tuckvyn-0.3.0-beta.1` 手工可运行包（hp/rust CLI + 桌面 exe + 样本 + README.txt）。
- workspace 版本升至 `0.3.0-beta.1`（`Cargo.lock` 21 个包同步），验收套件版本断言同步。

### Fixed

- **TAR 自动编码检测回归（D-v03-1，验收发现）**：Bandizip TAR 中 GBK 名（含假名/希腊字母）被 `tuckvyn-core` `NameDetector` 判为 Big5 且严格解码通过（乱码），导致外部矩阵 `ext-bandizip-tar-extract` / `ext-bandizip-tar-gz-extract` 失败；修复方案见 task-43 完成报告与 [v0.3 验收测试报告](docs/v0.3-test-report.md) §7。
- **7z AES-256 与 TAR GBK 外部互操作**沿用 v0.2 修复；`tuckvyn-codec-conformance` 的 `tuckvyn-codec` 误列普通依赖导致 manifest warning（D-v03-3），移到 dev-dependencies。

### Verified

- 双变体 `cargo test --workspace --locked`（rust 加 `--no-default-features --features mode-rust --target-dir target/rust-variant`）：验收基线（dev b33c647）各 **519 passed / 0 failed / 1 ignored**；修复 D-v03-1 后 Lead 在合并结果（dev 34b2129）上复跑，各 78 targets、**522 passed / 0 failed / 1 ignored**。
- `scripts/interop-acceptance.ps1 -Mode all`：hp 与 rust 各 **68 passed / 0 failed / 1 ignored / 9 skip-reasons**、CLI 冒烟 32/32、overall PASS（dev b33c647）。
- 新增功能端到端脚本（`target/v03/e2e/run-e2e.ps1`）：双变体各 **80/80 PASS**；LZ4 外部读取冒烟各 **51 PASS / 0 FAIL / 1 SKIP**。
- 外部互操作矩阵（185 行，7-Zip 26.07 + Bandizip 7.36 + lz4 1.10.0 + bsdtar）：验收时 **183 PASS / 2 FAIL**（D-v03-1）；修复后 Lead 复跑 hp 与 rust 各 **185 PASS / 0 FAIL / 0 SKIP**，两变体 CLI 自报 `0.3.0-beta.1`。
- `cargo clippy --workspace --all-targets --locked -- -D warnings`：双变体 exit 0；`cargo fmt --all -- --check` exit 0；D-v03-4（命令层 `--encoding` 非法值以 `E_USAGE`/exit 1 退出，clap 解析错误 exit 2）与 D-v03-5（`create -o` 不自动创建父目录，报 `E_IO`）登记为行为约定。

### Known limitations

- 仅 Windows 11 x64 实测；macOS/Linux 的 Shell 集成（XDG、Info.plist 模板）未实机运行；GitHub Actions runner 未实跑。
- 桌面端真实交互未自动化：拖拽落盘、125%/150%/200% 截图对比、系统主题切换事件仅由进程存活冒烟与无头渲染单测覆盖。
- LZ4 仅只读，旧 legacy 帧与字典帧拒绝，仅校验首帧头；RAR 未注册；BZ2/XZ/ZST 及 TAR.* 只读；纯 Rust Zstd 编码不可用；无分卷、7z 包内编辑、密码本、文本/十六进制预览、批量任务、安装包/签名/自动更新。
- 插件 CLI 端到端未覆盖 `E_PLUGIN_PROTOCOL` / `E_PLUGIN_TIMEOUT` / `E_PLUGIN_FAILED`。
- 发行包为手工构建的可运行目录，非安装器，未签名；本版提交仍在本地（SSH 推送待远端解析）。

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
