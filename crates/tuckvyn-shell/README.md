# tuckvyn-shell（F-03 Shell 集成基础，v0.3）

用户级 Shell 集成：右键动词、`OpenWithProgids` 文件关联与桌面入口。**只做入口**——每个动作都启动同一个 `tuckvyn` 可执行文件，并把路径作为独立 argv 项传入（`tuckvyn shell run <verb> <path>...`），不拼 shell 字符串、不写脚本、不常驻后台。

## CLI

```
tuckvyn shell install   [--platform auto|windows|macos|linux] [--root <prefix>] [--exe <path>] [--json]
tuckvyn shell uninstall [--platform ...] [--root <prefix>] [--json]
tuckvyn shell status    [--platform ...] [--root <prefix>] [--json]
tuckvyn shell run <verb> <path>...        # 由右键/桌面入口调用
```

- `install` 缺省使用当前 `tuckvyn` 可执行文件的绝对路径（`--exe` 仅用于测试/打包）。
- `uninstall` 只删除 Tuckvyn 自己写入的条目；若同一位置存在非 Tuckvyn 的值会保留并在 `remaining` 中报告（`clean: false`，退出码 1）。
- `status` 恒返回 0（`--json` 字段：`platform/root/installed/partial/exe/entries/issues`；文本模式首行 `shell integration (<platform>), root <root>: installed|partially installed|not installed`）。
- `run` 动词：`extract-here`、`extract-smart`、`open`、`compress-zip`；未知动词退出码 1，缺路径为用法错误（退出码 2）。

## Windows（`HKCU\Software\Classes`，不需要管理员）

生产默认根为 `HKCU\Software\Classes`（`WINDOWS_DEFAULT_ROOT`），从不写 `HKLM`/`HKCR`，也不改默认关联。`--root <prefix>` 只用于测试：必须是 `Software` 的子键（拒绝 `..`、`HKLM`、绝对路径等）；测试结束后非默认根会被一并剪除，默认根永不删除。

写入内容（全部为 `REG_SZ`，命令行形如 `"<exe>" shell run extract-here "%1"`）：

| 位置 | 内容 |
|---|---|
| `*\shell\Tuckvyn\shell\{extract-here,extract-smart,compress-zip}` | 文件右键：解压到此处、智能解压、压缩为 ZIP（多选聚合） |
| `*\shell\Tuckvyn\shell\open`（`Tuckvyn.zip` 关联）与 `Tuckvyn.zip\shell\open\command` | 用 Tuckvyn 打开压缩包（`browse`） |
| `Directory\shell\Tuckvyn\shell\compress-zip` | 目录右键：压缩为 ZIP |
| `Directory\Background\shell\Tuckvyn\shell\compress-zip`（`%V`） | 文件夹空白处右键：压缩当前文件夹 |
| `SystemFileAssociations\.{zip,7z,rar,tar,gz,xz,bz2,zst}\OpenWithProgids` | `Tuckvyn.zip` = `""`，仅加入"打开方式"列表，不劫持默认程序 |
| `Tuckvyn.zip` ProgID | `FriendlyTypeName` + `shell\open\command`（`browse "%1"`） |

所有动作都显式带 `--` 分隔符；`&`、空格、引号、`$()`、中文等由 argv 逐项传递（`verbs.rs` 的 argv 构造器与测试）。`validate_exe` 拒绝相对路径与含 `"`/`%`/控制字符的可执行文件路径；UNC 路径可用。

### 多选聚合（`compress-zip`）

Explorer 对经典动词每个选中项启动一次进程。第一次调用成为 leader：在 `<temp>/tuckvyn-shell-agg/s-<hash>` 建会话，等待同目录的兄弟进程（静默窗口 400 ms，上限 3 s），随后认领会话（rename）并把全部路径交给一次 `create --format zip --output <folder>.zip -- <paths...>`；兄弟进程只写请求文件后立即退出。异常退出策略：

- 会话目录由 `SessionGuard::drop` 在正常返回、错误与 panic 时删除；
- leader 被强杀时残留的会话目录由后续任意调用按 `stale_after`（默认 10 分钟）清扫；过期会话会被回收而不继承旧请求；
- 请求文件先写隐藏临时名再 rename，leader 不会读到半截路径；
- 认领失败（目录句柄被占用）时读取现有请求并交由过期清扫，不删除可能仍被并发使用的目录。

单文件 `compress-zip` 输出 `<stem>.zip`；多选同一目录输出 `<folder>.zip`（重名自动追加 ` (2)`…）。

## Linux（XDG 用户目录，无 root）

`XDG_DATA_HOME`（缺省 `~/.local/share`）与 `XDG_CONFIG_HOME`（缺省 `~/.config`）下：

- `applications/tuckvyn.desktop`：`Actions=extract-here;extract-smart;open;`，`MimeType=` 声明 zip/7z/rar/tar/gz/xz/bz2/zst；`Exec=` 按 Desktop Entry 规范引用（含空格/保留字符时加引号并转义），字段码 `%F`/`%f`/`%u` 原样传给 argv；
- `icons/hicolor/scalable/apps/tuckvyn.svg`：占位图标；
- `applications/mimeapps.list`：`[Added Associations]` 中为每种 MIME 追加 `tuckvyn.desktop;`（不写 `[Default Applications]`，不抢默认程序；已有其他条目保留，去重）。

## macOS（Info.plist / NSServices 模板）

在 `~/Library/Application Support/Tuckvyn/` 下生成 `Info.plist` 模板：`CFBundleDocumentTypes`（zip/7z/rar/tar/gz/xz/bz2/zst）与 `NSServices`（"用 Tuckvyn 打开/解压"，`NSSendFileTypes = public.data`、`NSRequiredContext = NSFileProvider...` 限文件 URL）。模板仅数据，纯 Rust 构建同样可用。

## 测试

```
cargo test -p tuckvyn-shell -p tuckvyn-cli --locked
cargo test -p tuckvyn-shell -p tuckvyn-cli --locked --no-default-features --features mode-rust --target-dir target/rust-variant
```

- `tuckvyn-shell` 单元测试覆盖：注册表计划/写入/状态/卸载（内存注册表 `MemoryRegistry`）、`WindowsRegistry` 与 `MemoryRegistry` 对同一计划的差分、Linux/macOS 模板与转义、argv 构造（空格/`&`/引号/`$()`/中文/UNC）、多选聚合的并发/过期/清理。
- `crates/tuckvyn-cli/tests/shell_cli.rs` 用真实 `tuckvyn.exe` 做端到端：`--root` 指向一次性 `HKCU\Software\TuckvynShellProbe_<pid>_<nanos>` 测试键（Drop 时 `reg delete` 兜底），断言 install→status→install（幂等）→uninstall→status 往返清理干净、默认 exe、非法根/相对 exe 拒绝，以及 `shell run` 四种动词（含并发 3 进程聚合、路径含空格/`&`/`'`/`$()`/中文）。

## 未验证项/限制（v0.3 基础范围）

- 本机为 Windows 11：Windows 注册表往返已实机验证；macOS/Linux 仅模板与文件层单测（Linux 侧以临时目录模拟 XDG 根），未在真实 macOS/Linux 桌面实跑。
- Win11 顶层（"显示更多选项"之外的现代菜单）需 v1.0 的 Sparse MSIX + `IExplorerCommand`，本 crate 不做；v0.3 仅经典 verbs。
- 未提供卸载脚本/安装器集成（由后续打包任务调用 `tuckvyn shell install|uninstall`）。
- `extract-smart` 探测当前 CLI 是否接受 `extract --smart` 来选择 argv。dev 已合并 task-37（智能解压），因此本构建走真实路径 `extract --smart -- <archive>`：子进程 cwd 为压缩包所在目录（`--into` 缺省 `.`），单一顶层目录的归档直接落在压缩包旁保留 `X/`，其余落在 `<archive stem>/`（`shell_run_extract_smart_keeps_a_shared_top_level_directory` 与 `shell_run_extract_smart_extracts_into_a_folder_next_to_the_archive` 两条端到端断言）。旧 CLI 无 `--smart` 时的回退分支（`--into <archive folder>/<stem>`）保留但仅作兼容。
