# ADR：插件体系（Plugin System，v0.2）

- 状态：已采纳（实现于 `crates/tuckvyn-plugin`，CLI/App 已接入）
- 日期：2026-01-02
- 范围：`crates/tuckvyn-plugin/`、`crates/tuckvyn-app/src/plugins.rs`、`crates/tuckvyn-cli/src/plugins.rs`、`plugins/sample-tar-lister/`
- 不在范围：把外部插件接入创建/解压流水线（本轮只完成清单、发现、启停、协议与内置路由探测，见「后果与限制」）

## 1. 背景

Tuckvyn 需要在不改动核心格式/编解码实现（ZIP/TAR/GZ/7z 等，hp 与 mode-rust 双变体）的前提下扩展新格式与动作。要求：

1. 现有 ZIP/TAR/GZ/7z 能力以「内置插件」形式出现在统一插件列表中，并可被探测与路由，但**不改变双变体现有行为**。
2. 支持用户目录安装的外部插件，可显式启用/禁用并持久化。
3. 外部插件与宿主进程隔离（独立进程，不共享内存），协议简单、可测试、可超时、可限流。
4. 清单与路径必须做安全校验，拒绝 `..`、绝对路径与符号链接逃逸。

## 2. 决策摘要

| 议题 | 决策 |
|---|---|
| 扩展形态 | 内置插件（编译进宿主）+ 外部进程插件（独立可执行文件）两类；本轮不做进程内动态库/WASM |
| 清单 | 每个插件目录一个 `plugin.toml`，`abi = "1"` 精确匹配 |
| 发现目录 | 用户目录优先、内置目录随后；Windows `%APPDATA%/tuckvyn/plugins/<id>/`，Linux/macOS 用 XDG（`$XDG_CONFIG_HOME/tuckvyn/plugins/<id>/`，缺省 `~/.config/tuckvyn/plugins/<id>/`）；内置目录为可执行文件旁 `plugins/`，可用环境变量覆盖（测试用） |
| 启停持久化 | `<config root>/plugins.json`，`{"version":1,"enabled":{"<id>":true}}`；外部插件默认禁用，需显式启用 |
| 内置插件 | 永远启用、不可启停（返回 `E_PLUGIN_BUILTIN`）；映射 `builtin.zip`/`builtin.tar`/`builtin.gz`/`builtin.7z` 到现有 `tuckvyn-format` 适配器，复用 `FormatRegistry::probe` 与 `route_format` |
| 外部协议 | v1：JSON Lines over stdio，每次请求启动一个新进程，一次请求/一次响应，超时 30 s，响应行上限 4 MB |
| ABI 不匹配 | 不抛加载错误：发现阶段照常列出，`abi_ok=false` 且 `enabled=false`；尝试启用/测试返回 `E_PLUGIN_ABI` |
| 版本策略 | ABI 字符串精确匹配（当前仅 `"1"`）；协议 `v` 字段精确匹配；插件自身版本遵循 semver，仅展示不做兼容协商 |
| WASM | 本轮不采用，见第 9 节 |

## 3. 内置插件 vs 外部插件

### 3.1 内置插件（`crates/tuckvyn-plugin/src/builtin.rs`）

内置注册表把现有适配器包装成 4 个静态条目，**只读地**调用 `tuckvyn-format` 已有的探测与路由：

| 内置 id | 名称 | 覆盖格式（`FormatId`） |
|---|---|---|
| `builtin.zip` | ZIP | `Zip` |
| `builtin.tar` | TAR | `Tar`、`TarGz`、`TarBz2`、`TarXz`、`TarZst` |
| `builtin.gz` | GZ | `Gz`、`Bz2`、`Xz`、`Zstd`（单流压缩） |
| `builtin.7z` | 7z | `SevenZ` |

- 能力位由各格式工厂的 `can_read`/`can_write` 聚合得到：`read`/`list`/`extract` 来自 `can_read`，`write` 来自 `can_write`（7z 为 `true`，因为适配器实现了写）。
- 路由：`builtin_probe(archive, &FormatRegistry::new())` 读取文件头（至多 1024 字节）调用 `FormatRegistry::probe`，再经 `route_format` 映射到内置 id。`UnsupportedFormat`（如 RAR）返回 `None`，不会误路由。
- 内置条目 `enabled` 恒为 `true`、`abi_ok` 恒为 `true`、`source = "builtin"`；`set_enabled` 对内置条目无论 true/false 都返回 `E_PLUGIN_BUILTIN`，不写配置。
- 内置条目只是**视图与探测**：不替换、不包裹、不修改现有创建/解压路径，因此 hp 与 mode-rust 双变体行为不变。

### 3.2 外部插件

- 形态：一个目录 `<search root>/<id>/`，含 `plugin.toml` 与清单 `entry` 指向的可执行文件（相对插件目录）。
- 发现：`PluginRegistry::load(PluginPaths)` 先扫描用户目录、再扫描内置（bundled）目录。目录不存在则跳过；`plugin.toml` 缺失/非法、目录名与 `id` 不一致、重复 id（先发现者生效，后面的记为错误）、`entry` 越界或缺失都记入 `Discovery.errors`，不阻止其它插件加载。
- 默认禁用：外部插件即使 `abi_ok=true` 也只有在 `plugins.json` 中显式 `true` 时才 `enabled=true`；`PluginRegistry::set_enabled` 在启用前检查 ABI，不匹配返回 `E_PLUGIN_ABI`。
- 不共享内存：每次 `probe`/`list`/`read`/`extract` 都 `spawn` 一个新的子进程，通过 stdin/stdout 管道交换一行 JSON，结束后进程退出；不加载插件代码进宿主地址空间，不经 shell。

## 4. 清单模型（`plugin.toml`）

```toml
id = "sample-tar-lister"          # 必填，唯一，小写字母/数字/._-，1..=64，须等于目录名
name = "Sample TAR Lister"        # 必填，非空，<=128 字符，无控制字符
version = "0.1.0"                 # 必填，semver
abi = "1"                         # 必填，宿主仅支持 "1"
kind = "archive"                  # 必填，archive | codec | action
capabilities = { read = true, list = true, extract = true }  # 必填，内联表
entry = "sample-tar-lister"       # 必填，插件目录内相对路径（Windows 自动补 .exe）
description = "..."               # 可选
homepage = "https://..."          # 可选，仅 http/https
license = "MIT"                   # 可选
```

校验规则（`Manifest::validate`，错误码 `E_PLUGIN_MANIFEST`）：

- `id`：非空、≤64 字节、首字符为小写字母或数字、仅 `[a-z0-9._-]`、不能以 `.` 结尾、不得使用保留前缀 `builtin`/`builtin.*`（`validate_id`）。
- `name`：trim 后非空、≤128 字符、无控制字符。
- `version`：`semver::Version::parse` 通过。
- `abi`：非空（是否等于宿主 ABI 由发现阶段决定 `abi_ok`，不在清单解析时报错）。
- `capabilities`：至少声明一项；`list`/`extract` 依赖 `read`；`kind = "codec"` 不允许声明 `list`/`extract`。
- `entry`：见第 6 节路径规则。
- `homepage`：若存在必须以 `http://` 或 `https://` 开头；可选字段不得为空白或含控制字符。

`Capabilities` 四个布尔位 `read`/`list`/`extract`/`write` 均 `#[serde(default)]`；在 `PluginInfo.capabilities` 中以固定顺序逗号拼接（如 `read,list,extract`，全空为 `none`）。

## 5. 发现、配置与 ABI 版本策略

### 5.1 路径解析（`config.rs`）

| 项 | 默认值 | 覆盖环境变量 |
|---|---|---|
| 配置根 | Windows `%APPDATA%\tuckvyn`（缺省 `%USERPROFILE%\AppData\Roaming\tuckvyn`）；Linux/macOS 及其它 Unix `$XDG_CONFIG_HOME/tuckvyn`，缺省 `$HOME/.config/tuckvyn` | `TUCKVYN_PLUGIN_CONFIG_DIR`（直接作为配置根） |
| 配置文件 | `<配置根>/plugins.json` | 随配置根 |
| 用户插件目录 | `<配置根>/plugins/` | `TUCKVYN_PLUGINS_DIR` |
| 内置插件目录 | 可执行文件所在目录的 `plugins/`（去重追加） | `TUCKVYN_BUILTIN_PLUGINS_DIRS`（路径分隔符分隔，先于 exe 旁目录） |

环境变量命名：面向用户的前缀是 `TUCKVYN_*`。v0.2 之前的拼写误为 `TUCKUYN_*`（`TUCKUYN_PLUGIN_CONFIG_DIR`、`TUCKUYN_PLUGINS_DIR`、`TUCKUYN_BUILTIN_PLUGINS_DIRS`），现作为 **deprecated alias** 继续接受，保证既有脚本与测试隔离不失效：每个位置先读新名 `TUCKVYN_*`，新名未设或为空时回退旧名 `TUCKUYN_*`；两者都未设才用默认值。代码中的新名常量是 `ENV_CONFIG_DIR` / `ENV_PLUGINS_DIR` / `ENV_BUILTIN_PLUGIN_DIRS`，旧名常量为 `DEPRECATED_ENV_CONFIG_DIR` / `DEPRECATED_ENV_PLUGINS_DIR` / `DEPRECATED_ENV_BUILTIN_PLUGIN_DIRS`（均从 `tuckvyn_plugin` 根导出）。协议下发给子进程的环境变量同样统一为 `TUCKVYN_PLUGIN_PROTOCOL` / `TUCKVYN_PLUGIN_ID`（新名常量 `ENV_PROTOCOL` / `ENV_PLUGIN_ID`），宿主同时注入旧的 `TUCKUYN_PLUGIN_PROTOCOL` / `TUCKUYN_PLUGIN_ID` 作为 deprecated alias（`DEPRECATED_ENV_PROTOCOL` / `DEPRECATED_ENV_PLUGIN_ID`），两套变量值相同；插件作者应先读 `TUCKVYN_*` 新名，未设或为空时回退 `TUCKUYN_*`，只认旧名的老插件无需改动。测试专用的 `TUCKUYN_SAMPLE_PLUGIN_BIN` 不属于用户配置覆盖，保持原名。

`PluginPaths::for_root(root)` 便于测试：配置 `<root>/plugins.json`，用户插件 `<root>/plugins/`，无内置目录。

### 5.2 启停持久化（`plugins.json`）

```json
{ "version": 1, "enabled": { "sample-tar-lister": true } }
```

- 仅保存 `true` 的条目（禁用即从 map 移除），`BTreeMap` 保证键有序，写临时文件 `plugins.json.tmp-<pid>` 后 rename，避免半写。
- 文件缺失视为空配置；JSON 非法或 `version != 1` 返回 `E_PLUGIN_CONFIG`。
- 内置插件不写入配置；`set_enabled` 对内置返回 `E_PLUGIN_BUILTIN`，对未知 id 返回 `E_PLUGIN_NOT_FOUND`。

### 5.3 版本策略

- **ABI**：清单 `abi` 必须精确等于 `ABI_VERSION = "1"`。不匹配时发现阶段仍成功，`PluginInfo.abi_ok = false`、`enabled = false`（即使配置里写了 `true`）；`test`/`set_enabled(true)` 返回 `E_PLUGIN_ABI{id, found, required}`。这样 GUI 能展示「已安装但不兼容」，而不是整个列表加载失败。
- **协议**：每个响应必须带 `"v": 1`，否则 `E_PLUGIN_PROTOCOL`；请求同样带 `"v": 1`。
- **插件自身版本**：仅要求 semver 并用于展示，不参与兼容判断。破坏性协议变更通过 `abi` 升为 `"2"`、`v` 升为 `2` 表达，旧宿主拒绝而不是猜测。

## 6. 路径安全边界

1. **清单 `entry`**（`validate_entry_path`）：拒绝空串、>512 字节、NUL、反斜杠、`:`、以 `/` 开头的绝对路径、空路径段（含末尾 `/`、`a//b`）、`.` 与 `..` 段；只接受普通路径段。
2. **入口解析**（`resolve_entry`）：`canonicalize` 插件目录后拼接 `entry`（Windows 在无扩展名且原文件不存在时回退尝试 `.exe`），再 `canonicalize` 候选路径；候选必须 `starts_with` 规范化后的插件目录，否则 `E_PLUGIN_PATH`（符号链接逃逸在此被拒绝）；必须存在且是普通文件，Unix 还需可执行位，否则 `E_PLUGIN_ENTRY`。
3. **归档条目名**（`validate_archive_entry`，协议层用于 `read` 的 `entry` 字段；`list` 响应中 `entries[].path` 只校验非空，越界条目由消费方/插件负责拒绝）：拒绝空串、>4096 字节、控制字符、以 `/` 或 `\` 开头的绝对路径、包含 `:`（盘符/ADS）、以 `/` 或 `\` 切分后的空段（`a//b`、`a/`）、`.` 段与 `..` 段。
4. **`read` 的 `dest`**：宿主用 `std::path::absolute` 解析并创建父目录；若 `dest` 已是目录返回 `E_PLUGIN_IO`，若存在旧文件先删除（防止残留数据冒充成功）；`archive`/`dest` 必须是合法 UTF-8，否则 `E_PLUGIN_PATH`。响应成功后校验 `dest` 存在、是普通文件、字节数等于响应 `size`（若给出），否则 `E_PLUGIN_PROTOCOL`。`dest` 由宿主选择，插件只被要求写该文件。
5. **`extract` 的 `dest`**：宿主创建目录并在响应后校验其为目录；条目路径消毒由插件负责（示例插件拒绝 `..`、绝对路径、反斜杠、盘符，返回 `E_SAMPLE_UNSAFE_PATH`）。
6. **进程边界**：插件继承用户权限运行，非沙箱；不传 shell，`current_dir` 固定为插件目录，环境仅追加 `TUCKVYN_PLUGIN_PROTOCOL=1`、`TUCKVYN_PLUGIN_ID=<id>`，并同时注入 deprecated 别名 `TUCKUYN_PLUGIN_PROTOCOL=1`、`TUCKUYN_PLUGIN_ID=<id>`（与对应新名同值；插件作者先读新名、未设或为空时回退旧名）（不清空继承环境）；stdin 写完即关闭；stdout 仅读取一行且有上限；stderr 最多采集 8 KiB 用于错误信息；Windows 加 `CREATE_NO_WINDOW`。超时（默认 30 s，可经 `PluginRuntime` 调整）时 kill 子进程并返回 `E_PLUGIN_TIMEOUT`。

**安全边界声明**：本体系防护的是「路径逃逸、协议滥用、挂死/崩溃拖垮宿主」。外部插件是普通本机可执行文件，拥有当前用户全部权限；安装插件即信任其代码。本轮未做签名校验/权限沙箱，UI 必须提示用户只安装可信来源的插件。

## 7. 外部进程协议 v1（JSON Lines over stdio）

- 传输：宿主写一行 UTF-8 JSON + `\n` 到子进程 stdin 并关闭；从 stdout 读一行 JSON（上限 `max_response_bytes`，默认 4 MiB = 4 194 304 字节，超出即 `E_PLUGIN_PROTOCOL`，不等进程退出）。
- 每次请求一个全新进程；无长连接、无共享内存、无回调。
- 请求字段：

```json
{ "v": 1, "op": "list", "archive": "D:\\abs\\a.tar", "entry": "", "dest": "" }
```

`op ∈ {probe, list, read, extract}`；`archive` 为绝对路径（`probe` 握手时可为空串）；`entry` 仅 `read` 使用；`dest` 仅 `read`/`extract` 使用。

- 响应字段：

```json
{ "v": 1, "ok": true, "format": "tar", "entries": [ { "path": "a.txt", "is_dir": false, "size": 5, "modified": 1700000000 } ], "size": 5, "files": 2, "bytes": 14 }
```

`ok:false` 必须带非空 `code`/`message`，映射为 `PluginError::Failed{id, code, message}`；缺少任一字段视为协议错误。结构化响应优先于退出码：合法的 `ok:false` 即使进程随后非零退出也报 `E_PLUGIN_FAILED`，`ok:true` 但进程非零退出才报 `E_PLUGIN_CRASHED`。

| op | 请求 | 成功响应要求 | 宿主校验 |
|---|---|---|---|
| `probe` | `archive` 可选 | `ok:true`；`format` 可选（`null`/缺省表示不识别） | 无额外要求 |
| `list` | `archive` 必填且为文件 | `entries` 数组必填；每项 `path` 非空；`is_dir` 默认 `false` | 缺 `entries` 或空 `path` → `E_PLUGIN_PROTOCOL` |
| `read` | `archive` 必填，`entry` 必填且安全，`dest` 由宿主给出 | `ok:true` 且已把条目字节写入 `dest`；`size` 可选 | `dest` 缺失/非文件/大小不符 → `E_PLUGIN_PROTOCOL`；返回实际写入字节数 |
| `extract` | `archive` 必填，`dest` 目录 | `ok:true`；`files`/`bytes` 可选 | `dest` 不存在/非目录 → 协议错误 |

错误映射：

| 情形 | 映射 |
|---|---|
| 非零退出且响应行为空 | `E_PLUGIN_CRASHED`（含退出码/信号与截断 stderr） |
| 零退出但无响应行 | `E_PLUGIN_PROTOCOL`（`plugin produced no response line`） |
| 响应不是合法 JSON / 非对象 | `E_PLUGIN_PROTOCOL` |
| `v != 1` | `E_PLUGIN_PROTOCOL`（`unsupported response protocol version ...`） |
| 响应行超过上限 | `E_PLUGIN_PROTOCOL`（`response line exceeds the N byte limit`） |
| 超过超时 | 杀进程 → `E_PLUGIN_TIMEOUT`（`timed out after 30s`） |
| `ok:false` 且 `code`/`message` 非空 | `E_PLUGIN_FAILED`（`plugin '<id>' failed [<code>]: <message>`） |
| `ok:true` 但进程非零退出 | `E_PLUGIN_CRASHED` |
| 响应行末尾的 `\r` | 读取时剥离（兼容 CRLF） |
| 插件未启用 | `E_PLUGIN_DISABLED`（不会启动进程） |
| ABI 不匹配 | `E_PLUGIN_ABI`（不会启动进程） |

## 8. 稳定错误码表（`PluginError::code()`）

| 变体 | 错误码 | 含义 |
|---|---|---|
| `Io{context, source}` | `E_PLUGIN_IO` | 文件/进程 I/O 失败（含 spawn 失败、写 stdin 失败） |
| `Manifest{path, message}` | `E_PLUGIN_MANIFEST` | `plugin.toml` 缺失、TOML 非法或语义校验失败 |
| `NotFound(String)` | `E_PLUGIN_NOT_FOUND` | 无此内置或外部插件 id |
| `Disabled(String)` | `E_PLUGIN_DISABLED` | 插件存在但未启用（含测试/调用外部插件） |
| `AbiMismatch{id, found, required}` | `E_PLUGIN_ABI` | 清单 `abi` 与宿主 `"1"` 不匹配 |
| `UnsafePath(String)` | `E_PLUGIN_PATH` | 清单 `entry`、归档条目名或 `dest` 越界/绝对/符号链接逃逸 |
| `BuiltinImmutable(String)` | `E_PLUGIN_BUILTIN` | 试图启用/禁用内置插件 |
| `EntryMissing(PathBuf)` | `E_PLUGIN_ENTRY` | 入口文件缺失、非文件或（Unix）不可执行 |
| `Failed{id, code, message}` | `E_PLUGIN_FAILED` | 插件结构化返回 `ok:false`；`code` 由插件自定义 |
| `Protocol{id, message}` | `E_PLUGIN_PROTOCOL` | 违反 JSON Lines 协议/版本不符/响应超限/字段缺失 |
| `Timeout{id, timeout}` | `E_PLUGIN_TIMEOUT` | 超过运行时超时（默认 30 s） |
| `Crashed{id, status, stderr}` | `E_PLUGIN_CRASHED` | 子进程异常退出/信号终止/`ok:true` 后非零退出 |
| `Config{path, message}` | `E_PLUGIN_CONFIG` | `plugins.json` 非法 JSON 或不支持的 `version` |

`PluginError::code()` 返回 `&'static str`；CLI 以 `error [<code>]: <message>` 输出到 stderr 并退出 1（`plugins test` 的结构化失败 `ok:false` 退出 3）。

## 9. 为什么本轮不采用 WASM

1. **需要的能力超出纯计算**：`read`/`extract` 必须读写宿主任意路径的文件（`dest`），WASI 预打开目录、路径映射与宿主交互会增加一层设计，而当前收益仅是「沙箱」；本轮安全边界已由路径校验 + 独立进程 + 超时 + 限额给出。
2. **依赖与双变体成本**：引入 `wasmtime`/`wasmi` 会增加编译时间、二进制体积与 unsafe 面，并需为 hp/mode-rust 双变体分别验证；而现有格式适配器（ZIP/TAR/GZ/7z）是原生 crate，无法直接编进 WASM 复用，等于要求插件作者重写格式逻辑。
3. **开发体验与示例**：`plugins/sample-tar-lister` 用普通 Rust 可执行文件即可实现，协议是可手工调试的文本行；WASM 组件模型（WIT/wit-bindgen）当前生态变动快，会把 v0.2 的范围拖入绑定层。
4. **可演进**：协议已用 `abi` 与 `v` 两个版本位隔离，未来可新增 `kind = "wasm"` 或 `abi = "2"` 的沙箱插件类型，与进程插件并存；届时再评估 `wasmtime` 或受限子进程（job object/seccomp）。

## 10. 契约（GUI 依赖，勿改名）

`crates/tuckvyn-app/src/plugins.rs`（`lib.rs` 根级重导出同名项）：

```rust
pub struct PluginInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub kind: String,          // "archive" | "codec" | "action"
    pub capabilities: String,  // 逗号分隔，如 "read,list,extract"；空为 "none"
    pub enabled: bool,         // 内置恒 true；外部 = abi_ok && 配置为 true
    pub source: String,        // "builtin" | "user:<目录>" | "bundled:<目录>"
    pub abi_ok: bool,          // 清单 abi == "1"
}
pub struct PluginTestReport { pub id: String, pub ok: bool, pub message: String }
pub enum PluginError { /* 见错误码表 */ }

pub fn plugins() -> Result<Vec<PluginInfo>, PluginError>;
pub fn set_plugin_enabled(id: &str, enabled: bool) -> Result<(), PluginError>;
pub fn test_plugin(id: &str, archive: Option<&Path>) -> Result<PluginTestReport, PluginError>;
```

`tuckvyn-plugin` 库层对应：`PluginRegistry::{load, load_default, list, is_enabled, set_enabled, external, probe_builtin, test, errors, paths, runtime, set_runtime}`；`ExternalPlugin::{probe, list, read, extract, call}`；`PluginRuntime{timeout, max_response_bytes}`。

`PluginInfo` 列表顺序：先 4 个内置条目（`builtin.zip`、`builtin.tar`、`builtin.gz`、`builtin.7z`），再按 id 排序的外部条目。

## 11. CLI

`tuckvyn plugins <subcommand>`：

| 命令 | 行为 |
|---|---|
| `plugins list [--json]` | 表格列 `ID NAME VERSION KIND ENABLED ABI SOURCE CAPABILITIES`（`ENABLED` 为 `yes`/`no`，`ABI` 为 `ok`/`mismatch`）；`--json` 输出 `{"plugins": [PluginInfo...]}` |
| `plugins enable <id> [--json]` | 启用外部插件并写 `plugins.json`；文本 `plugin '<id>' enabled`，`--json` 输出 `{"id":"<id>","enabled":true}`；内置返回 `E_PLUGIN_BUILTIN`，未知 `E_PLUGIN_NOT_FOUND`，ABI 不符 `E_PLUGIN_ABI` |
| `plugins disable <id> [--json]` | 禁用外部插件并从配置移除；文本 `plugin '<id>' disabled`，`--json` 输出 `{"id":"<id>","enabled":false}`；内置返回 `E_PLUGIN_BUILTIN` |
| `plugins test <id> [--archive <path>] [--json]` | 内置：无归档报告覆盖格式，有归档探测并校验路由；外部：必须已启用且 ABI 匹配，启动新进程做 `probe` 握手/探测。文本 `plugin '<id>': OK - <message>` / `FAILED - <message>`；`--json` 输出 `{"id","ok","message"}`。结构化失败 `ok:false` 退出 3（`EXIT_PARTIAL`），协议/超时/崩溃/未启用/ABI 不符等错误在 stderr 输出 `error [<code>]: <message>` 并退出 1 |

环境变量 `TUCKVYN_PLUGIN_CONFIG_DIR`、`TUCKVYN_PLUGINS_DIR`、`TUCKVYN_BUILTIN_PLUGINS_DIRS` 用于隔离配置与测试（见 5.1）；旧的 `TUCKUYN_*` 拼写仍作为 deprecated alias 兼容（新名优先、旧名回退）。插件协议变量 `TUCKVYN_PLUGIN_PROTOCOL` / `TUCKVYN_PLUGIN_ID` 由宿主注入，旧名 `TUCKUYN_PLUGIN_PROTOCOL` / `TUCKUYN_PLUGIN_ID` 以相同值同时注入作为 deprecated 别名。

## 12. 示例插件

`plugins/sample-tar-lister/`：独立 workspace 的 Rust 可执行文件（仅依赖 `serde_json`），清单 `id = "sample-tar-lister"`，`kind = "archive"`，`capabilities = { read = true, list = true, extract = true }`。

- `probe`：空 `archive`（握手）返回 `format: null`；识别 TAR（ustar 魔数或校验和）返回 `"tar"`。
- `list`：解析 TAR（支持 ustar `prefix`、GNU `L` 长名、PAX `x` 的 `path`），输出 `path/is_dir/size/modified`，跳过链接与目录内容。
- `read`：把指定条目字节写入 `dest`（自动建父目录），返回 `size`。
- `extract`：安全解出全部普通文件（拒绝 `..`、绝对路径、反斜杠、盘符），返回 `files`/`bytes`。
- 错误码：`E_SAMPLE_BAD_REQUEST`、`E_SAMPLE_BAD_OP`、`E_SAMPLE_IO`、`E_SAMPLE_BAD_TAR`、`E_SAMPLE_ENTRY_NOT_FOUND`、`E_SAMPLE_UNSAFE_PATH`。

构建：`cargo build --release --manifest-path plugins/sample-tar-lister/Cargo.toml`。端到端测试通过环境变量 `TUCKUYN_SAMPLE_PLUGIN_BIN` 传入可执行文件路径；未设置时测试打印 `SKIP ...` 并视为通过。

## 13. 测试矩阵

- `crates/tuckvyn-plugin/tests/manifest_tests.rs`：合法/可选字段/各 kind；非法 TOML、缺必填字段、非法 id/版本/kind/name、capabilities 组合、非法 abi/可选字段；清单 `entry` 越界（`..`、绝对、反斜杠、盘符、`.`、空段）；归档条目名校验；`resolve_entry` 限制；符号链接逃逸（Unix 真符号链接；Windows 尝试 `symlink_file`，无权限时跳过）。
- `discovery_tests.rs`：正常发现与排序/来源、缺失目录忽略、缺清单/坏清单/目录名不符/重复 id、入口缺失、ABI 不匹配仍列出、用户目录优先、配置往返与非法配置。
- `builtin_tests.rs`：4 个内置条目与格式映射、能力聚合、`route_format`（含 RAR 不路由）、内置不可启停、探测真实 ZIP/TAR.GZ 文件头、`probe_builtin` 不改变现有行为。
- `protocol_tests.rs`（使用 `tests/support/mock_plugin.rs` 编译出的 mock 可执行文件，按目录名切换行为）：正常 probe/list/read/extract、`ok:false` 映射、崩溃含 stderr、`ok:true` 后非零退出、坏 JSON、错误协议版本、空输出、`ok:false` 缺字段、超时（真实等待 30 s 会被 `PluginRuntime` 缩短为毫秒级测试）、超大响应行（4 MiB 上限可缩短）、`read` 未写 dest/大小不符、空条目列表、路径穿越条目、未启用不启动进程、ABI 直接调用被拒、每次调用独立进程（pid 记录）、环境变量注入（`TUCKVYN_*` 新名与 `TUCKUYN_*` 旧别名同值，并覆盖继承的陈旧值）。
- `sample_plugin_e2e.rs`：真实示例插件发现、默认禁用、启用持久化、握手、TAR 探测、列目录、`read` 到 `dest`、缺失条目错误、`extract` 计数；环境变量缺失时 SKIP 并打印原因。
- `config_env.rs`：插件位置环境变量契约——`TUCKVYN_*` 新名常量、旧 `TUCKUYN_*` 别名仍生效、两者同时设置时新名优先、新名为空时回退旧名、无覆盖时的默认根。
- `crates/tuckvyn-app/tests/plugins.rs`：契约 API `plugins()`/`set_plugin_enabled` 与内置条目、外部默认禁用与持久化、ABI 不匹配、坏配置错误码、内置探测与路由不改行为、错误码稳定性。
- `crates/tuckvyn-cli/tests/plugins_cli.rs`：真实 CLI 二进制 `plugins list/enable/disable/test`（文本与 `--json`）、错误退出码、示例插件 `test` 冒烟（缺失环境变量 SKIP）。

## 14. 后果与限制

- 外部插件当前**只接入**发现、启停、测试与协议执行 API；归档创建/解压流水线仍只走内置格式适配器。后续接入时应在 `FormatRegistry::probe` 返回 `UnsupportedFormat` 后再尝试已启用外部插件的 `probe`，并保持内置优先。
- 外部插件非沙箱，安全依赖用户信任与路径校验；无签名/权限清单。
- 自动发现只在每次加载注册表时扫描目录，无文件系统监听；安装新插件后需重新调用 `plugins()`。
- 本仓库在 Windows 上完成编译与测试；Linux/macOS 路径分支（XDG）按 `cfg(unix)` 实现但未在对应平台实跑。
- 示例插件使用独立 `Cargo.toml`（自带 `[workspace]`，`target/` 被忽略，`Cargo.lock` 随插件提交），不属于根 workspace，避免污染根 `Cargo.lock`。

## 15. 相关文件

- `crates/tuckvyn-plugin/src/{lib,error,manifest,config,discovery,builtin,protocol,registry}.rs`
- `crates/tuckvyn-plugin/tests/{common/mod.rs,support/mock_plugin.rs,manifest_tests.rs,discovery_tests.rs,builtin_tests.rs,protocol_tests.rs,sample_plugin_e2e.rs}`
- `crates/tuckvyn-app/src/plugins.rs`、`crates/tuckvyn-app/tests/plugins.rs`
- `crates/tuckvyn-cli/src/plugins.rs`、`crates/tuckvyn-cli/tests/plugins_cli.rs`
- `plugins/sample-tar-lister/{plugin.toml,Cargo.toml,src/main.rs,README.md}`
