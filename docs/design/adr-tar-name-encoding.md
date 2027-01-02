# ADR：TAR 条目名编码（Bandizip GBK 名称与 PAX 写出）

- 状态：已接受（实现于 `crates/format/tuckvyn-format-tar/src/name.rs` 与 `src/writer.rs`）
- 关联：task-35；上游 task-33（验收套件）与 task-34（外部互操作）；相邻 `adr-archive-browsing.md`
- 范围：只涉及 TAR 家族的名称解码与写出；不改变安全管道、其它格式实现、CLI/GUI

## 1. 背景与目标

TAR 格式没有名称编码字段：ustar 的 `name`/`prefix` 是原始字节，只有 PAX 扩展头（`path`/`linkpath`）被规定为 UTF-8。因此非 UTF-8 系统上的打包器会把名称按本机代码页写入。Bandizip 7.x 在中文 Windows 上对非 ASCII 名称写 **GBK（CP936）字节且不写 PAX**；Tuckvyn 之前的实现把任何非 UTF-8 名称一律按 CP437 解码，得到乱码（`unicode-─π║├-…`），并且 CP437 解码结果里的 `?` 等字符会让 Windows 名称安全校验在抽取时拒绝该条目。

同一批外部样本中，7-Zip 写的是 UTF-8（带 PAX 或本来就是 UTF-8），ZIP 有 UTF-8 标志位/Unicode Path 扩展字段，所以只有 TAR 家族出现该问题。

目标：在 Windows 上按宿主 ANSI 代码页（CP_ACP）还原旧名称，与资源管理器、7-Zip 的显示一致；合法 UTF-8 永远优先；写端不再依赖猜测（非 ASCII 名称一律写 PAX）；**不弱化**既有的 Windows 非法名/路径穿越校验。

非目标：引入跨平台编码库、按内容启发式猜编码、修改 acceptance fixture/manifest。

## 2. 决策摘要

1. 解码优先级（`decode_path`）：调用方 `DecodeHint` → 合法 UTF-8 → Windows CP_ACP（`GetACP` + `MultiByteToWideChar`）→ CP437 回退 + 一次性 stderr warning。
2. 来源可追溯：`ArchPath::encoding` 记录实际编码，`ArchPath::source` 记录 `Manual` / `ValidUtf8` / `Auto { confidence }` / `FallbackCp437`。
3. ACP→`NameEncoding` 映射：936→`Gbk`、950→`Big5`、932→`ShiftJis`、949→`EucKr`、437→`Cp437`、874/850/852/866/1250–1258→`Other(标签)`，未知代码页→`Other("Windows ANSI")`。
4. 写端：非 ASCII 的名称和链接目标一律追加 UTF-8 PAX `path`/`linkpath` 记录；纯 ASCII 保持 ustar 直写、不写 PAX。
5. 依赖：只使用依赖图里已有的 `windows-sys`（`Win32_Globalization`），不新增 `encoding_rs`/`chardetng`。

## 3. 解码策略细节

- Windows 上先以 `MB_ERR_INVALID_CHARS` 严格解码；失败再用宽容模式（无效字节→U+FFFD），保证「大部分可解」的名称仍可读；两者分别记为 `Auto { confidence: 60 }` 与 `Auto { confidence: 35 }`。
- 空名称直接返回空串（防御畸形头）。
- 显式 hint：`Cp437` 直接按 CP437；`Utf8` 严格 UTF-8；`Gbk`/`Big5`/`ShiftJis`/`EucKr`/`Other(标签)` 用对应代码页解码，成功记为 `Manual`。非 Windows 主机没有这些代码页，无法应用 hint，于是回落到默认策略（见 §5）。
- 安全边界不变：解码发生在「字节→Unicode」之后，随后仍把完整名称交给 `tuckvyn-security` 做路径穿越、Windows 非法名、ADS、保留设备名校验。GBK 双字节字符的第二字节可能是 `0x5C`（反斜杠），但路径切分只在解码后的 Unicode 上进行，因此不会把半个字符当成路径分隔符；`/` 也不会作为 GBK 尾字节出现。
- 已知有损样本：Bandizip 无法用 GBK 表示 `ά`，打包时替换成了字面 `?`（0x3F）。任何忠实按 GBK 解码的读取器都会得到 `?`，而 `?` 是 Windows 非法文件名字符，因此 `extract_entry` **必须**拒绝该条目（安全管道行为正确）。同一名称在 Bandizip ZIP 与 7-Zip TAR 中是完整 UTF-8，可正常抽取。

## 4. 备选方案与取舍

- **encoding_rs**：解码干净且跨平台一致，但当前依赖图中没有它（Cargo.lock 里只是 registry 缓存），引入会增加依赖预算；且 Windows 上的「正确」语义就是 ACP（资源管理器/7-Zip 的显示），而 `windows-sys` 已在依赖图中。
- **chardetng 等内容启发式**：无 PAX 时缺乏可验证信号，误判会把正常 UTF-8 名称改坏；不做猜测。
- **一律假定 UTF-8**：Bandizip 样本直接反例（解码失败）。
- **一律假定 CP437**：本次要修的旧行为（乱码 + 名字含 `?`）。
- **ZIP 式 Unicode Path 扩展**：TAR 没有该机制，PAX 是唯一的 UTF-8 通道。

## 5. 兼容性与限制

- Windows/GBK 主机：`bandizip-tar.tar` 现在列出 `unicode-你好-世界-日本語-Ελληνικ?.txt`（此前是 CP437 乱码）；7-Zip TAR 对照仍是完整 UTF-8 名称。
- acceptance 的 `plain-bandizip-tar`/`plain-bandizip-tar-gz` 条目：`list_names` 若按内容比对需要接受上述 `?` 差异；manifest notes 里「Tuckvyn 解码 CP437」的描述已过时。这两个文件由 task-33（accept-e）持有，本 ADR 不修改。
- 非 Windows 主机：没有宿主 ANSI 代码页，旧名称仍回落 CP437（一次性 warning，记录为 `FallbackCp437`）；带 PAX 或本身是 UTF-8 的名称不受影响。
- 提示入口：格式层已支持 `DecodeHint::name_encoding`；CLI/GUI 尚未暴露「按指定编码重新解码」。

## 6. 测试与验证

新增 `crates/format/tuckvyn-format-tar/tests/name_encoding.rs`（8 个测试）：

1. `gbk_name_decodes_with_the_host_policy`：Windows 上与 `GetACP`/`MultiByteToWideChar` 的结果逐字比对，ACP 为 936 时断言 `Gbk` + `Auto`；非 Windows 断言 CP437 `FallbackCp437`。
2. `explicit_gbk_hint_redecodes_legacy_names`：hint 生效时 `Manual`，非 Windows 回落。
3. `utf8_name_wins_over_legacy_decoding`：无 PAX 的合法 UTF-8 名称原样保留。
4. `pax_path_overrides_legacy_header_bytes`：PAX `path` 覆盖损坏的 legacy 头字节。
5. `tar_gz_gbk_name_uses_the_same_policy`：tar.gz 走同一策略。
6. `decoded_legacy_name_passes_the_windows_safety_pipeline`：解码结果通过 `SafeRelPath::sanitize`；含字面 `?` 的名称被拒绝（记录 Bandizip 有损样本）。
7. `non_ascii_names_are_written_with_pax_path_records`：2 个非 ASCII 名各产生一个 PAX 头，读回名称一致。
8. `ascii_names_do_not_emit_pax_records`：纯 ASCII 不产生 PAX。

结果（本机 Windows，ACP=936）：`cargo test -p tuckvyn-format-tar` → unit 8 + name_encoding 8 + roundtrip 9 全绿；mode-rust 变体 `-p tuckvyn-app -p tuckvyn-cli -p tuckvyn-format-tar --no-default-features --features mode-rust` → app 19+6、cli 23+2、tar 8+8+9 全绿；`cargo check --workspace --all-targets` 两种变体均通过。手工证据：`tuckvyn list` 对 Bandizip TAR 输出上述中文名。

## 7. 未决事项

- 是否把 `NameEncoding` 提示暴露为 CLI 参数（如 `--name-encoding gbk`）与 GUI 设置项。
- acceptance manifest 中 Bandizip TAR 两行需要按本 ADR 重新标定（task-33 负责）。
- 跨平台一致解码（非 Windows 上显示 GBK 名称）需要额外依赖，待依赖预算评估后再定。
