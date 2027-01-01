# HatchZip 深度竞品分析（第二轮，2026-12-31）

> 作者：竞品分析员 A（task-13，tree-e3ddd575585dcb72 / hatchzip）。范围：HatchZip（github.com/xevrion/hatchzip、hatchzip.dev）的定位、功能、工作流、定价、许可、更新节奏、安全记录与核心技术机制；与 Tuckvyn v1 设计（`docs/design` 第一轮定稿 @ `b3d740b`）对比；给出「低磁盘/原地解压模式」是否吸纳、何时吸纳以及安全与验收门槛。
>
> 证据等级：**A** = 本人抓取的一手来源（GitHub API、README、源码仓库内文档/Cargo.toml、Releases、Issues、hatchzip.dev 页面）；**B** = 项目自述但未独立复现（benchmark 数字、README 自述徽章）；**C** = 社区轶事/未验证。除非注明，事实均为 2026-12-31（Asia/Hong_Kong）抓取。所有链接见 §11 证据清单（编号 E64–E82，接续 `competitor-analysis.md` 的 E01–E63）。
>
> 材料获取方式：① GitHub REST API（repo、releases、issues、contributors）；② `codeload.github.com/xevrion/hatchzip/zip/refs/heads/main` 整包源码（解压至临时目录，未在本仓库留下副本）——读取 README.md、docs/how-it-works.md、docs/security-triage.md、docs/benchmarks.md、docs/assurance-case.md、docs/zip-edit.md、ROADMAP.md、Cargo.toml 与各 crate 的 Cargo.toml；③ hatchzip.dev 官网（含 `/zh` 页面，2026-12-31 抓取）。**未逐行审计** 203k 行源码，也未在本机运行 v0.2.1 二进制；机制结论以项目自带技术文档 + 源码结构/文件名/测试名交叉印证，属「项目一手自述」，已在 §12 标明验证缺口。

---

## 0. 摘要（TL;DR）

| # | 结论 | 证据强度 |
|---|---|---|
| T1 | HatchZip 是**免费、开源（MIT OR Apache-2.0，另含 UnRAR 许可约束的 RAR 解码部分）**的「就地解压器」：默认**边解压边截断归档**，磁盘只需容纳输出 + 最大不可分割单元 + 余量（README 例：180GB 归档→200GB 输出需约 200GB 而非 380GB）。三平台桌面 + CLI，Windows 10/11、macOS（签名+公证）、Linux（AppImage 等）；GUI 用 **Slint ~1.19.1**，不是 CPUI/egui/Tauri。 | A（仓库/README/Cargo.toml） |
| T2 | 早期「仅解压、无压缩」的画像**已过时**：0.2.0（2026-12-15）加入 `hatchzip pack`（ZIP/7z/zst，可选 AES-256 与 `--remove-sources`）；0.2.1（2026-12-30）加入 `convert`（就地转 ZIP）、`edit`（ZIP 条目增删改名）、`cleanup`、`watch`、`list --nested`、ar/.deb/ISO/UDF 就地解压、macOS Quick Look、Android 测试版。定位从「只解压」转向「解压为主 + 有限写入/管理」，但**包内编辑仅限 ZIP 且仍需整包副本空间**，不是原地修改。 | A（Releases/README/zip-edit.md） |
| T3 | 机制核心是**从文件尾部逆向处理的 unit + 先保存 tail（ZIP central directory / 7z header）+ JSON journal + 原子截断**（`ftruncate`/`SetEndOfFile`），大文件（≥512MiB）另用 **hole punch + 每 256MiB flush/读回/journal 恢复点** 的流式路径；压缩 tar/RAR 走流式或仅 `--keep-archive`；solid 7z 块默认整个 unit，仅在 ≥512MiB 且含 LZMA2 restart points 时流式。 | A（docs/how-it-works.md） |
| T4 | 崩溃一致性不变量（how-it-works 原文）：**「journal 在文件 durable 之前绝不 claim；归档绝不在 journal claim 之前截过某个 unit」**；流程 flush→读回（按路径重开、CRC-32 比对）→journal 原子写→截断；每批每步可用 `HATCHZIP_CRASH_AT` 杀进程测试，仓库另有真实断电/拔 USB 的 `scripts/pull-the-plug`；`restore` 把剩余字节重封为普通归档。 | A（how-it-works §Crash safety/Reading files back/Restore；assurance-case.md） |
| T5 | 安全历史**尖锐**：约 2 个月 9 条已发布安全公告（4 High + 5 Medium，全部已修），高度集中在 **resume sidecar/journal 信任、`.hatchzip-part`/链接逃逸、大小写折叠名覆盖、截断时覆盖输出目录**——正是 in-place 语义的高风险面。修复后加了「profile 记录 archive+output 绑定」；作者响应快（7 天首响，issue #650 次日给修复进 0.2.0）。 | A（docs/security-triage.md；GHSA 链接见 §6） |
| T6 | 节奏与规模：仓库 **2026-10-21 创建**，约 10 周内 **17 个 release**（0.1.0 2026-10-22 → 0.2.1 2026-12-30），Rust workspace 7 crates、241 个 `.rs`、约 **203,460 行 Rust**；38 位贡献者但 xevrion 一人 698 次提交（bus factor 高）；GitHub API 快照 2026-12-31：**4,297 stars / 165 forks / 22 open issues**；API license 字段只识别为 `Apache-2.0`（仓库内实有 LICENSE-MIT、LICENSE-APACHE、LICENSE-UNRAR 三个文件，Cargo.toml 为 `MIT OR Apache-2.0`）。 | A（API/Releases/Cargo/文件列表）；「约 2 个月」为时间差推断 |
| T7 | **对 Tuckvyn 的建议（推断，§8）**：**不在 v1（P0）吸纳**「原地/低磁盘解压」；在 **v1.x 后段或 v2.0** 以**独立、默认关闭、显式确认**的「低磁盘解压模式（opt-in）」评估纳入，且先只做空间最可控的子集（ZIP stored/deflate、未压缩 tar；7z 非 solid 或独立 block 后置），先拒绝加密/链接/硬链接/覆盖/跨盘/分卷/命名折叠冲突；必须满足 §8.3 的 G1–G12 安全门槛与 §8.4 的 A1–A12 验收门槛；达不到就永久不做。v1 先做**低风险的空间预检与提示**（「标准解压需 X、可用 Y、差多少」+ 建议保留归档/换目标盘/清理），这是 HatchZip 已验证的痛点，但不消耗归档。 | 推断（基于 T1–T6） |

---

## 1. 产品概览

### 1.1 定位与叙事

- README 标语：「Extract huge archives in place. The archive shrinks as your files hatch, so you only need free space for the output, not for the output *and* the archive.」目标场景：**盘快满时解压大下载**（大游戏、磁盘镜像/转储）。官网/README 对比口径：180GB 归档解出 200GB，WinRAR/7-Zip/`unzip` 在删除前一刻需要 380GB，HatchZip「a little over 200GB」。
- 「就地」的含义**不是原地修改压缩包**，而是**读取→写出→提交→把已提交 unit 的归档字节从尾部截掉（或对已提交字节 punch hole）**；归档在完成时被消耗/删除（可 `--keep-archive` 变成普通解压；设置项「Remove the archive during extraction」默认 On）。
- 不是通用压缩管理器：不解压预览以外的编辑（0.2.1 的 `edit` 仅 ZIP，且为「复制未变条目 + 数据 → 写新临时包 → 校验 → 原子替换」）；不创建分卷；不写 RAR；7z 写入能力有限（pack 每文件独立 LZMA2 block；不能编辑 7z）。

### 1.2 元数据（2026-12-31，GitHub API E64）

| 项 | 值 |
|---|---|
| 仓库 / 官网 | https://github.com/xevrion/hatchzip ／ https://hatchzip.dev |
| 创建 / 最近推送 | 2026-10-21 17:29 UTC ／ 2026-12-30 20:22 UTC |
| Stars / Forks / Watchers / Open issues | 4,297 ／ 165 ／ 12 ／ 22 |
| 仓库大小 | 41,524 KB（含测试素材/文档） |
| 许可（API） | `Apache-2.0`（API 单一 SPDX）——**实际为三许可文件**：`LICENSE-APACHE`（9,723 B）、`LICENSE-MIT`（1,070 B）、`LICENSE-UNRAR`（1,976 B）；`Cargo.toml` workspace：`license = "MIT OR Apache-2.0"`；README 徽章 `MIT OR Apache-2.0` |
| 当前版本 | **0.2.1**（workspace `Cargo.toml`；最近 release v0.2.1 2026-12-30） |
| 语言/工具链 | Rust，`edition = "2024"`，`rust-version = "1.95"`（workspace `Cargo.toml`） |
| workspace 成员 | `crates/core`、`crates/cli`、`crates/shell`、`crates/gui`、`crates/android`、`crates/quicklook`、`crates/explorer`；`vendor/` 内 **lzma-rust2、ruzstd、unrar-ng-sys、tar**，fuzz 独立 workspace（E73） |
| 贡献者 | 38 人（API E76）；xevrion 698 次提交，其后 samyyy2311 64、011010 52、AbhikRao 33、garvrao80 33、dependabot[bot] 26 |
| Topics | 7z, 7zip, archive, archive-extractor, cli, crash-safe, disk-space, extract, extractor, gui, in-place, linux, macos, rar, rust, tar, unrar, unzip, windows, zip |

### 1.3 代码规模（E74，源码整包统计）

| crate | .rs 文件数 | 行数 | 说明 |
|---|---|---|---|
| `core` | 79 | 95,981 | 格式/引擎/存储/journal/安全；`archive/storage.rs` 2,951 行（125 KB）是唯一会缩减归档字节的模块；`engine.rs` 11,242 行 |
| `cli` | 77 | 64,779 | 命令行与集成测试（`tests/formats.rs`、`restore.rs`、`keep.rs` 等） |
| `gui` | 60 | 32,449 | Slint 桌面应用 |
| `android` | 5 | 4,762 | Android 壳/存储探针（测试版） |
| `shell` | 7 | 3,196 | 右键菜单/壳集成 |
| `quicklook` | 7 | 1,770 | macOS Quick Look、Windows Explorer 预览扩展 |
| `explorer` | 6 | 523 | Explorer 相关 |
| **合计** | **241** | **203,460** | 约 204 个 `#[test]` 文件级出现（粗略计数，不等于测试用例数或覆盖率） |

docs 体量：`how-it-works.md` 约 945 行/266 KB（机制白皮书）、`formats.md` 约 73 KB、`benchmarks.md` 约 23 KB、`assurance-case.md` 约 10 KB、`security-triage.md`、`embedding.md`、`android.md`、`nas.md`、`watch.md`、`zip-edit.md`、`dmg.md`、`design/`（solid-rar、single-file-zstd、stream-batch-flush、desktop-native）。

### 1.4 平台、分发与界面

| 项 | 事实 | 证据 |
|---|---|---|
| 桌面平台 | Windows 10/11（x64）；macOS（Apple Silicon 与 Intel，两个 dmg）；Linux（AppImage、安装说明） | README（E65）；settings 提及 AppImage（E65） |
| 签名状态 | macOS 签名+公证；**Windows 尚未代码签名**（README 明示会触发 SmartScreen，需 More info → Run anyway；ROADMAP 列 SignPath 签名 #678 进行中）；Android 无 INTERNET 权限 | README / ROADMAP / assurance-case（E65/E72/E71） |
| GUI 框架 | **Slint `~1.19.1`**（`default-features=false`，`backend-winit`、`unstable-winit-030` 用于窗口拖放）；无 Qt backend；FemtoVG（OpenGL）优先 + software renderer；`slint-build` 编译；Linux 下 X11 通过 x11rb、Wayland 通过 winit 数据设备 | `crates/gui/Cargo.toml`（E74） |
| 壳集成 | Windows Explorer 右键（Win11 顶层菜单需 signed Explorer 扩展/MSIX；缺失时 Show more options）；macOS Quick Actions（默认未勾选，需在系统设置中开启）+ Quick Look；Linux 文件管理器右键；Explorer 预览扩展（`crates/explorer`/`quicklook`） | README（E65） |
| 语言 | 英语、阿拉伯语（RTL）、西班牙语、印地语、印尼语、韩语、俄语、**简体中文**、瑞典语、土耳其语；跟随系统语言 | README（E65） |
| 外观/设置 | System/Light/Dark、减少动效、完成后打开目标目录、记住最近 3 次解压、完成时关闭进度窗、自动检查更新（安装包/MSI/portable zip/dmg/AppImage 才支持，默认询问、未同意则关）、提取区设置（是否移除归档默认 On、**解压前校验归档默认 Off**、保留空间默认 **2GB**、默认目标、已存在文件策略 ask/replace/skip/keep-both）、右键集成开关、可选「尝试已保存密码」（系统钥匙串/凭据管理器/Secret Service） | README（E65） |

---

## 2. 功能矩阵

### 2.1 格式与读写能力（截至 0.2.1）

| 能力 | 支持情况 | 就地（消耗归档） | 保留归档（普通解压） | 证据 |
|---|---|---|---|---|
| ZIP（单文件、含 SFX 前缀、ZIP64） | 读/解压；0.2.0 `pack` 写；0.2.1 `edit` 增删改名 | ✓（unit=一个条目，local header+data） | ✓ `--keep-archive` | README/how-it-works（E65/E67） |
| 分卷 ZIP：`.zip.001…` 与原生 `zip -s` 的 `.z01…zip` | 读/解压；`--parts` 可跨目录/盘 | ✓（原生 split ZIP 为 journal v9 的 `split-zip`；stub journal v1000 防旧版误解） | ✓（`keep` 时不截任何 part） | how-it-works（E67） |
| 7z（含多卷 `.7z.001…`、solid 块） | 读/解压；0.2.0 `pack` 写（ZIP/7z/zst，AES-256 可选）；不能 `edit` | △：非 solid 按文件；solid 块整个 unit；≥512MiB 且 LZMA2 含 restart points 才流式释放；否则装不下就**开始前拒绝** | ✓ | how-it-works/README（E67/E65） |
| tar；tar.gz、tar.bz2、tar.xz、tar.zst | 读/解压；pack 可写 tar 流?（pack 支持格式见 README Usage：ZIP/7z/zst——tar 创建需待验证） | tar ✓（unit=条目）；压缩 tar：整包一个 unit，从前往后解；大流式在压缩边界可用 hole punch（xz block / zstd frame / gzip 进行中） | ✓ | how-it-works（E67） |
| 单流 `.xz`、`.zst`、`.gz`、`.bz2`（磁盘镜像/转储） | 读/解压 | △（tar.* 同机制：从前往后，需 decoder state 恢复点；单帧 zstd 无 state 或无 checksum、单块 xz 无 state 时**拒绝就地**，`--keep-archive` 可解） | ✓ | how-it-works（E67） |
| RAR / RAR5、RAR 卷集 | 读/解压（UnRAR 系 C++，`vendor/unrar-ng-sys`；另有 `crates/core` features 说明） | △：非 solid 单文件 unit；**solid RAR 仅 `--keep-archive`**（"solid（除非 keep）"拒绝）；多卷 RAR solid RAR 就地路线在 ROADMAP 进行中 | ✓ | how-it-works/README/ROADMAP（E67/E65/E72） |
| ar、.deb | 读/解压 | ✓（0.2.1 起） | ✓ | Releases 0.2.1（E72） |
| `.rpm` | 读/解压 | ✗ 仅 `--keep-archive` | ✓ | README（E65） |
| ISO 9660、UDF 磁盘镜像 | 读/解压 | ✓（0.2.1 起） | ✓ | Releases 0.2.1（E72） |
| × 创建 RAR、× 创建分卷、× 编辑 7z/RAR、× 分卷写入 | 不支持 | — | — | README/zip-edit.md（E65/E78） |
| 加密 | 读加密 ZIP/7z/RAR 需密码（选项/文件/stdin/提示，或系统钥匙串已存密码）；**就地解压拒绝加密条目/块**（只能保留归档解压；RAR5 header 校验有例外，见 how-it-works 拒绝清单）；`pack --encrypt` 支持 ZIP（WinZip AES-256）与 7z（AES-256 每块+索引） | 加密包不可就地 | ✓ | how-it-works §Rejected before starting、§Encryption（E67/E79） |
| 编码/名称 | ZIP 非 UTF-8 名自动检测（`--names`：cp932、gbk、big5、euc-kr、cp866、cp1251、cp857、utf-8）；resume 记住检测结果；冲突名称拒绝；`--rename-trailing` 处理尾随空格/点 | — | — | how-it-works（E67） |

### 2.2 工作流与体验

| 特性 | HatchZip 行为 | 证据 |
|---|---|---|
| 智能目标 | 「Extract here」：归档顶层只有一个文件夹或一个文件时放归档旁；顶层多个则建同名文件夹 | README（E65） |
| 空间预检 | 桌面端、`check`、`extract` 都先显示输出大小、可用空间、预计释放、峰值额外空间与保留空间，并给结论；不够就解释原因并给 `--keep-archive` 的成本；`check` 只读不改 | README（E65） |
| 保留空间/等待空间 | `--keep-free` 默认 2GB；`--wait-for-space[=<time>]` 磁盘满时等待并恢复（默认 1 小时；不启动的「计划不够」不等待） | README（E65） |
| 校验与损坏处理 | `--verify-first` 先读完整归档校验（默认 Off）；`--sha256` 与同目录校验文件（sha256/sha512 SUMS 等）先校验再动；每批读回 CRC-32；`--skip-damaged` 把可解部分存为 `NAME.damaged` 并移出归档（绝不默认开启）；`--salvage` 恢复截断/索引损坏 ZIP 的完整条目（只读） | README/how-it-works（E65/E67） |
| 选择性解压 | 内容列表 Ctrl/Shift/Space 多选 → Extract selected…（**总是保留归档**）；`--only`/`--exclude` 通配；名称过滤框（Ctrl+F，过滤期间主按钮变为 Extract selected…） | README（E65） |
| 拖出/复制 | 选行 Ctrl+C（Cmd+C）→ 文件管理器粘贴（先准备临时文件，归档不变，换选择/关闭时清理）；拖拽：Windows/Linux 拖放时解到临时文件夹由文件管理器复制、HatchZip 关闭时删（**最多 1GB**），macOS Finder 直接写入落点；Linux 0.2.1 起 X11+Wayland | README（E65） |
| 预览 | 双击文档/图片/音频/视频 → 解出**只读临时副本**用系统默认应用打开；只解该文件、不写回归档；复用同一副本；保留最新 3 份，合计 >2GiB 或 >1 天启动时清理；**非包内渲染** | README（E65） |
| 多归档 | 多选归档 → 一个进度窗逐个解压，每个开始前才查空间，失败/不装下就跳过并最后列出未完成者 | README（E65） |
| 进度/系统集成 | Windows 任务栏进度/失败红色；macOS Dock 百分比/弹跳；Linux urgency hint；后台完成提醒一次 | README（E65） |
| 包内打开/嵌套 | `list --nested`；解压后 `--nested` 再解一层内嵌归档（见 README「Archives inside an archive」）；`open from archive` 仅只读副本 | README（E65）/Releases（E72） |
| 清理/看护 | `cleanup`（校验已解压后删归档）、`watch`（监视下载完成后自动解压，journal 记录 watch_id 防止误续其它任务） | Releases/ROADMAP（E72） |
| 自动化 | CLI 全部选项（`--progress-json` 供 launcher 嵌入；`--yes`；`-q`）；`embedding.md` 描述嵌入；无 MCP（README 未见） | README（E65） |
| 遥测/网络 | README「Why trust it」/assurance-case：无网络功能、cargo deny 禁 HTTP/TLS/socket crate、Windows/macOS 发布二进制用 `no-network.py` 检查无网络库导入、Android 无 INTERNET 权限；更新检查仅在安装渠道且默认询问、用户同意才开；**Not planned**：网络功能/遥测/账号/广告（issue #659） | README/assurance-case/ROADMAP（E65/E71/E72） |

### 2.3 定价与商业模式

- **免费**，无广告、无账号、无付费墙；官网 README 提供 sponsor 链接（hatchzip.dev/sponsor.html、中文 zh-sponsor.html）。无订阅、无 Pro 分层证据。**证据 A（README/官网）**。
- 可持续性：作者个人+38 贡献者、高发布频率；无商业实体信息。对 Tuckvyn：HatchZip 把「免费、开源、无广告」的信任基线又抬高了一档；Tuckvyn 若走免费/可选支持模式，与 Bandizip Pro 相比成立，但与 HatchZip 相比需要其它差异化（中文体验、安全默认、通用读写、双模式编解码）。

---

## 3. 技术机制（如何「从尾到头」）

以下事实若不另注，均出自 `docs/how-it-works.md`（E67）与 `docs/assurance-case.md`（E71），属项目一手机制文档；A 未逐行对照实现，标为「项目自述」。

### 3.1 为什么从尾部，unit 是什么

- 理由：从文件尾部缩短在 Linux/macOS/Windows 都是 `ftruncate`/`SetEndOfFile`；从头部或中间删字节需要 hole punching（Linux `fallocate`、Windows `FSCTL_SET_ZERO_DATA`、macOS `F_PUNCHHOLE`），FAT32/exFAT 不支持且跨系统行为不一致。
- 单位定义：

| 格式 | unit | 布局与顺序 |
|---|---|---|
| ZIP | 一个条目（local header + data） | 条目按序，中央目录/索引在尾；SFX stub 可在头 |
| 7z | 一个 solid block，或非 solid 的一个文件 | 32 字节签名头 → packed blocks → 头部（索引）在尾 |
| tar | 一个条目（含长名/pax 记录） | 头与数据按序 → 零块；无索引 |
| tar.gz/bz2/xz/zst | 整包；从前往后解（另节） | 单个压缩流 |
| RAR | 自首 header 起的一个文件；solid 归档整个一个 unit，仅 `--keep-archive` 时解（solid 就地路线进行中） | 头与数据按序；无索引 |

- 逆序提取，**每批之后把归档截到该批最低 unit 起点**。

### 3.2 tail、虚拟视图与 journal（三件套）

| sidecar | 角色 | 写入/校验语义 |
|---|---|---|
| `<archive>.hatchzip-tail` | 保存归档最后一个 unit 之后的全部字节（ZIP 的 central directory/EOCD/ZIP64、7z 的 header；tar 的尾部零块）。截断先删的就是尾索引，所以必须在**任何截断之前**复制出来 | 以 `<archive>.hatchzip-tail.tmp` 写入、flush、rename、刷目录；journal 记 `tail_start`/`tail_crc`；resume 先校验 tail CRC 再改任何东西 |
| `<archive>.hatchzip` | JSON journal（E67 原文列了 30+ 字段）：`format`（zip/split-zip/7z/tar/tar.gz/tar.bz2/tar.xz/tar.zst/rar）、`parts`（每个卷原始长度）、`tail_start`/`tail_crc`、`output`、`total_size`、`watch_id`、`committed_len`（每次提交后的归档长度；起点 ≥ 它的 unit 都完成，无单独 done 计数）、`links`、`resume`（大文件流式：unit、已 flush 字节数、解码重启位（**以 bit 计**）、累计 CRC；压缩 tar 另含 decoder 与 tar parser 状态）、`done`、`keep`、`case_folders`/`case_beyond_ascii`、`folders`/`folders_left`、`only`、`skip_damaged`/`damaged`、`replace`、`leave_archive`/`emptied`、`renamed`、`made`、`names` 等；journal 版本从 3 演进到 **20**（split ZIP stub 为 1000，旧版一律拒读为「更新」），字段越多版本越高，**旧版本拒绝新版本**（否则会删掉归档字节已丢弃的半成品文件） | 始终原子替换：`.tmp` → flush → rename 覆盖 → flush 目录；rename 前失败则删 tmp、旧 journal 继续生效 |
| `<archive>.hatchzip-folders` | 归档里带权限或 mtime 的目录条目记录（数量+CRC-32 记在 journal `folders`）；resume 在改动前校验该文件 CRC；`restore`/查看不读，全解完无该文件会给警告 | 随 journal 校验 |
| 其余（严格说不是三件套，但同属进度/工作文件） | `<name>.hatchzip-part`（每个输出文件写入时的临时名，带权限/mtime/flush，完成后 rename）；`.hatchzip-replaced/`（`--replace` 时旧文件先移入，结束清空）；`.hatchzip-packing`/`.hatchzip-pack`（pack 临时包+日志，`File::try_lock`）；`.hatchzip-converting`/`.hatchzip-convert`（convert 工作目录+日志）；`.hatchzip-state-0/1`（压缩 tar 流式恢复所需的解码器状态快照——依据 E67 §The snapshot file 与拒绝清单） | 各自原子写/lock |

- **反伪造（关键安全设计）**：journal/tail 是归档旁的普通文件，**谁给归档就能给 sidecar**。因此每次解压还会把 archive 与 output 记录到**用户 profile**（`%LOCALAPPDATA%\HatchZip`、`~/Library/Application Support/HatchZip`、`$XDG_STATE_HOME/hatchzip`）；resume/restore 只有在 profile 记录与本次 archive+output 匹配时才信任 journal（见 §6 公告历史：#0.1.6 之前仅记录用户选的目录，被植入 journal 冒充旧版绕过）。归档内条目名以 `.hatchzip`、`.hatchzip-tail`、`.hatchzip-folders`、`.hatchzip-pack`、`.hatchzip-convert`、`.hatchzip-state-0/1` 等结尾的一律拒绝；`.hatchzip-part` 名处存在任何文件/链接（除非 `--replace`）拒绝；`.hatchzip-replaced` 根条目拒绝。
- **虚拟视图**：journal 记录后，归档经 `storage::Reader` 解析——低于 tail 偏移读实际存活的卷，高于则读已保存的 tail（让格式库看到「原样」附件），已截掉区间读作 0（ZIP 库反向扫描时 0 不匹配签名；tar 读到 0 即结尾，剩余 unit 恰好是待做）。`Storage`（`crates/core/src/archive/storage.rs`，2,951 行）把分卷拼成一个逻辑文件：截断到某长度=删除完全在其后的卷+缩短所在卷；unit 可跨卷。

### 3.3 提交协议与崩溃一致性

- 每个输出文件先写 `<name>.hatchzip-part`；批提交前**逐文件按路径重新打开（不跟链接）读到底，CRC-32 必须等于写入时算出的 CRC**（与格式 CRC、`--verify-first` 互补）；对流式文件在每个 resume point 与 commit 时回读 part 文件（见 §3.5）。
- 提交顺序（每批）：校验/回读 → journal 写（原子）claim → 截断归档 → （重复）。崩溃安全规则（原文）：*"a journal never claims a file before the file is durable, and the archive is never cut past a unit before the journal claims it"*。中断位置→恢复行为表（E67 §Crash safety）：
  - 选择/提取/刷盘/读回阶段中断：未提交文件被删除重做，归档未动；
  - 提交（原子 rename）阶段：上限/下界二态，重做幂等；
  - 截断阶段中断：journal 已列该批、archive 仍比 `committed_len` 长 → resume 继续截断；
  - 末尾建链接/设目录权限/清空归档/删归档与 sidecar 均可重放；
  - `HATCHZIP_CRASH_AT` 可在每批每步 kill 进程，要求 resume 后输出逐字节一致（三平台测试）；`scripts/pull-the-plug` 做真实断电/拔 USB 测试。
- `restore`（把半解压归档变回普通归档）：剩余归档=原文件前 `committed_len` 字节；只需**新索引空间**；ZIP 补 central directory+EOCD/ZIP64（保留 SFX stub 与 offset 约定）、7z 用 sevenz-rust2 writer 重写 header、tar 补 hardlink 条目+两零块、RAR 写 end header、原生 split ZIP 重写尾索引/必要时新 .zip；10 步流程含失败撤销（journal `restoring` 保存被覆盖字节）并**重新打开恢复结果核对剩余条目清单**；不依赖 `.hatchzip-folders`；若已流式释放或压缩 tar 过 resume point 则拒绝（数据已不在）。
- **限制（项目自述）**：已知同用户进程竞争不在威胁模型；未 `--verify-first` 的损坏下载在遇到损坏条目时才发现（之前条目已提取且归档字节已删）；`--skip-damaged` 永久丢失；Windows 未签名；网络盘/SMB/NFS 等未列入测试矩阵（Tuckvyn 设计 05 §4.2 的 P2-6 类比）。

### 3.4 磁盘空间语义（是否真的只需解压后大小）

**是「输出 + 最大 unit + 余量」，不是「仅输出大小」。** E67 §The space check：开始前重放整个提取逐 unit 累计（增加：文件+首次需要的目录；释放：该 unit 在归档中的 span；加运行自身文件与输出目录初始占用）→ 最高水位即所需空闲，再加 `--keep-free`（默认 2GB）才启动；按文件系统分配单元计数（`statvfs f_frsize` / Windows 簇，限制 4KiB–1MiB / 4KiB–32MiB；ZFS/NFS 按 4KiB；每文件/链接另计 1KiB 元数据，每目录 1 unit）；运行自身文件（tail、folders 列表、journal ×2 临时副本）全程计入；APFS 大文件 >128MiB 额外 20MiB 记账并 `give_back_ahead`（写完扩展再截回归还预读块）；流式 unit 按最多一个 **256MiB** 输出步长+1MiB 读缓冲+两端 64KiB（NTFS 1MiB、ZFS 16MiB、btrfs 128MiB）+ 膨胀上界；运行中按实时空间自适应 batch，仅当留有 1/16 盘（1–64MiB）余量才把第二个 unit 并入批；多卷/分卷只计目标盘释放量；APFS clone/snapshot、btrfs/XFS 共享 extent 计入需求（APFS `ATTR_CMNEXT_PRIVATESIZE`、btrfs/XFS FIEMAP）；APFS snapshot 独有数据不计但命名提示，短空间时最多等 60s；其他盘/跨盘不做 in-place（释放帮不上目标盘）。

- 实测（`docs/benchmarks.md`，作者机器 MacBook Pro M6/32GB/macOS 27 APFS 磁盘映像、冷缓存、3 次中位；测试集 14,154 文件/2.31GB）：最紧模式下含归档峰值 **2.37–2.44GB** 完成 2.31GB 解压，`unzip`/`bsdtar`/`7zz`/流管道需 3.76–3.97GB；宽裕磁盘下峰值额外约 1.9GB（ZIP）或 2.36GB（7z，含归档 3.76GB）。**空间记账多次出错**（v0.1.13/0.1.15 期间 APFS 目录记录、预读块未计账，曾多次短 3.2KB–38MB，见 #603/#610/#715 修复记录与 benchmarks 叙述）——精确计算极难，Tuckvyn 若做必须按文件系统实测并留安全余量。
- 性能代价（作者自报，B 级未复测）：宽裕磁盘下 HatchZip 通常比最快系统工具慢——ZIP 13.3s vs bsdtar 7.3s；7z 16.8s vs 7zz 14.0s；tar.gz 14.5s vs 9.6s；tar.xz 33.0s vs 11.9s；pzstd 33.0s vs 11.1s；单 .xz 10.2s vs `xz -d` 1.3s；很紧磁盘显著更慢（7z 36.9s vs 17s、tar.xz 约 65s vs 33s；ZIP 84.2s）。

### 3.5 大文件流式与 hole punch（≥512MiB）

- 单文件 unit 只有在提交后才释放归档字节；30GB 文件需 30GB 空闲才能开始——若文件系统支持 punch hole，且 unit 是 ≥512MiB 的 ZIP stored/deflate 单文件或 tar 普通文件，且输出整体装不下当前空闲，则改为**流式**（单独、独占空间）：写 `<name>.hatchzip-part`，每 **256MiB** 输出在解码可重启点：flush part 与上层目录 → 回读自上个点以来写入 → journal resume point（输出长度、解码重启 bit、累计 CRC）→ 把归档从该文件数据起点到该 bit 的字节 punch 掉（长度不变、读作 0；local/tar header 永不 punch，保证可解析）。
- stored 任意字节可重启；deflate 在 block 边界重启（zlib 的 `zran.c` 技术，用 **zlib-rs 的 C API** `inflatePrime`/`inflateSetDictionary`/`Z_BLOCK`；边界可能落在字节内，记 bit；解码还需前 32KiB 输出窗口——不存 journal，而是 part 文件最后 32KiB 在 journal 前已 flush）。
- 检测 hole punch 是否真释放（在归档旁写 1MiB scratch punch 后看分配下降），FAT32/exFAT/HFS+ 无 punch → 所有 unit 整体提取（7z solid 块也是）。
- 中断矩阵（E67 表）：首个点前→part 删除重来；flush 后 journal 前→part 截回上一点重解（所需字节仍在归档）；journal 后 punch 前后→从点续解且永不读该点前归档；rename 后 commit 前→改名回 part 从最后一点继续。

### 3.6 压缩 tar、7z solid、RAR 的边界

- 压缩 tar（.tar.gz/.bz2/.xz/.zst）是一个从前往后的单流，不是尾向前 unit；journal 需保存 decoder 与 tar parser 状态以便 resume。状态太大放不进 journal（xz -6/zstd -19 字典约 8MiB，xz -9 64MiB，zstd --long=27 128MiB），存 sidecar 快照（`hatchzip-state-*`，E67 §The snapshot file）；xz block / zstd frame 边界处可 hole punch；gzip 无随机重启时使用 snapshot（推断自 E67 结构）。
- 7z solid block：从块首才能解；默认整个 block 一个 unit，装不下就**开始前拒绝**；≥512MiB 输出且 LZMA2 含 restart points 才流式（`hatchzip check` 会报告是否有；搜索至多 1 秒，不完则报「at least」）。
- RAR：非 solid 按文件 unit；solid 仅 keep；RAR 链 links/加密/字典>4GB/缺卷/多卷等先拒绝；RAR 就地受 UnRAR 按名打开卷等限制（E67 拒绝清单）。
- `pack`（0.2.0）：写 `<archive>.hatchzip-pack-part` + `File::try_lock` 至归档定名；ZIP 自研 writer（为偏移/崩溃回退/从 journal 写 central directory），ZIP64，deflate 默认 level 6，文件若 deflate 变大则 store；7z 每文件独立 LZMA2 block、`--encrypt` 每块与索引 AES-256；先写临时名、flush、读回、校验后才改名。`--remove-sources`：每文件「压缩字节写归档→flush→读回→解码逐字节比对→journal flush→才删源」；FAT/exFAT 拒绝；`--keep-source` 时 ZIP 跳过改动/读不了的文件并列名退出码 1，7z 则停止并删部分归档。
- `convert`（0.2.1）：工作目录 `<zip>.hatchzip-converting`，日志 `<zip>.hatchzip-convert`（阶段 extracting/packing、id、ZIP 是否加密等），同样 journal 驱动、可恢复。
- `edit`（0.2.1，docs/zip-edit.md）：单 ZIP 增删改名；**需能容纳整个替换副本的空间**（原件与待加文件在替换完成前都不动），dry-run 也查空间；复制保留条目压缩数据/descriptor/时间戳/extra/comment；改名同时改 local+central 名称并更新 offset；加密归属条目，新加用 WinZip AES-256；写临时 ZIP→flush→检查→逐条 CRC/AES 认证→rename 覆盖→flush 目录；中断可留 `.hatchzip-edit` 与 `.owner`，`cleanup` 凭身份/预留大小/尾部随机 token 清理；拒绝 split/spanned/SFX/链接/歧义名/不能解码条目；不支持 7z/RAR 编辑。**所以 HatchZip 的「低磁盘」只覆盖解压路径，写入/编辑仍是保守的整包副本+原子替换。**

---

## 4. 许可、合规与供应链

### 4.1 许可

- 项目代码：`LICENSE-MIT` + `LICENSE-APACHE` 双许可，`Cargo.toml` `MIT OR Apache-2.0`，README 徽章一致；GitHub API 只识别 `Apache-2.0`（仓库含多许可文件时 API 的 SPDX 取单一值，属展示口径差异，不是矛盾）（E64/E73）。
- **`LICENSE-UNRAR`（1,976 B）**：RAR 解码依赖 `vendor/unrar-ng-sys`（C++）受 UnRAR 许可约束；README/assurance-case 承认引擎非纯 Rust：「Rust 引擎但 UnRAR、zstd 为 C/C++」（zstd 走 C 库；另 vendored lzma-rust2、ruzstd、tar 为 Rust）。Tuckvyn 若将来考虑把 HatchZip 的 RAR 支持当参考，**不能**视整个仓库为纯宽松许可；其余 MIT/Apache-2.0 部分可借鉴但需署名/许可文本。A 未逐字复核 LICENSE-UNRAR 的每一条义务（法务解释为推断，不构成法律意见）。
- 合规资产：Release 附 CycloneDX SBOM + Sigstore build provenance attestation（`gh attestation verify`）；crates.io only + 冷却期 + Dependabot；GitHub Actions 钉 SHA；OpenSSF Scorecard；`cargo deny` 禁 HTTP/TLS/socket crate；发布二进制用 `no-network.py` 验证无网络库 import；Android 无 INTERNET 权限（E71）。
- **对本项目的启示（推断）**：①「Rust 写的工具」不等于「纯 Rust 或零 C++」——HatchZip 的 203k 行 Rust 仍带 UnRAR C++，与 A 首轮 J5/§6.2 的「默认 C 边界」判断一致；② HatchZip 的双许可+SBOM+attestation 可作为 Tuckvyn 发布合规的参考基线；③不复制其代码也能学习其「许可文件清单+README 说明」的透明做法。

### 4.2 安全记录（2026-12-31 抓取，docs/security-triage.md E68）

约 2 个月 9 条已发布公告，全部已修；高危集中在**进度文件/sidecar 信任、链接与截断**：

| 公告 | 发布 | 严重度 | 修复版本 | 摘要 |
|---|---|---|---|---|
| GHSA-6rh6-c2xg-gj28 | 2026-10-25 | High | 0.1.3 | 链接条目下再放链接条目可写出目标目录 |
| GHSA-446w-m5mg-2f58 | 2026-10-25 | High | 0.1.5 | **不可信 resume sidecar 可任意截断/删除文件与建链接** |
| GHSA-cq63-4gv9-w2gc | 2026-10-27 | High | 0.1.6 | `.hatchzip-part` 名处放链接可使解压写出输出目录 |
| GHSA-m6m5-qcjx-55gv | 2026-10-27 | Medium | 0.1.6 | 随归档提供的进度文件可让 resume 替换默认输出目录文件 |
| GHSA-hr29-vhvr-xfx9 | 2026-11-05 | High | 0.1.9 | RAR5 解析器拒绝服务 |
| GHSA-wvr2-58h7-r4f2 | 2026-11-05 | Medium | 0.1.9 | 归档条目可覆盖 resume state 并绕过已存在文件冲突检查 |
| GHSA-rhvf-79m9-6j2g | 2026-11-05 | Medium | 0.1.9 | 默认解压目录路径穿越（构造归档名） |
| GHSA-rrfc-2x66-j7xh | 2026-11-10 | Medium | 0.1.10 | 文件系统折叠名与 `to_lowercase` 不同导致互相覆盖且归档已消耗 |
| GHSA-4cc7-h3c8-3xm8 | 2026-11-28 | Medium | 0.1.11 | 植入进度文件可让「Extract to folder」截断归档并覆盖输出目录文件 |

- 流程：private vulnerability reporting → 草稿公告→回归测试（crafted archive/fuzz 输入）→三平台 CI→随下一版修复→发布。首响 **7 天内**（security-triage.md）。
- 检测：cargo-fuzz + libFuzzer + ASan（RAR 目标编译 UnRAR C++ 并带 ASan）、nightly 与 main push 触发；CodeQL（Rust+workflows）、`cargo deny`、Dependabot、Scorecard。归档旁文件不被信任的原则写进 assurance-case C4；无网络（C5）；发布可溯源（C6）。
- **解读（推断）**：9 条公告里 6 条与 in-place 的 sidecar/journal/链接/截断/命名折叠有关，说明「让归档旁的进度文件可被信任 + 边解压边截断」是这类产品的结构性风险点，且即使在有 fuzz/CodeQL 的前提下仍在 2 个月内集中出现；修复迅速（数日内）是加分项，但**后来者若做同类功能，必须把这些历史漏洞的成因当设计输入**，不能重犯。Tuckvyn v1 的 no-follow 句柄+暂存根+profile-less 设计已避免 sidecar 信任与截断，但**也意味着若加入 in-place，需要新增一整套不同的安全模型**（§8）。

---

## 5. 更新记录、路线图与用户反馈

### 5.1 发布节奏（E72；GitHub Releases API，2026-12-31）

| 版本 | 日期 | 关键变化（摘要） |
|---|---|---|
| v0.1.0 / 0.1.1 | 2026-10-22 | 首次发布（早期高频修复期开始） |
| v0.1.2 | 2026-10-23 | — |
| v0.1.3 | 2026-10-24 | 修复链接逃逸（GHSA-6rh6…） |
| v0.1.4 / 0.1.5 | 2026-10-25 | 修复不可信 resume sidecar 截断/删除/建链接（GHSA-446w…） |
| v0.1.6 / 0.1.7 | 2026-10-27 | 修复 `.hatchzip-part` 链接写出、进度文件替换输出目录文件 |
| v0.1.8 | 2026-10-28 | — |
| v0.1.9 | 2026-11-05 | 修复 RAR5 DoS、路径穿越、resume state 覆盖冲突检查 |
| v0.1.10 | 2026-11-10 | 修复折叠名覆盖 |
| v0.1.11 | 2026-11-28 | 修复植入进度文件截断归档+覆盖输出（GHSA-4cc7…） |
| v0.1.12 / 0.1.13 / 0.1.14 | 2026-11-29 / 12-03 / 12-05 | 空间记账修复（#603/#610/#715 等 APFS 目录/预读记账）；tar.xz/tar.zst 流式恢复等（据 benchmarks/where 叙述） |
| **v0.2.0** | **2026-12-15** | **`pack` 压缩（ZIP/7z/zst，`--encrypt`、`--remove-sources`）**；issue #650 内存修复（7z 大 block 改单线程解码保持内存有界，#653）；定位转折 |
| **v0.2.1** | **2026-12-30** | `pack --format 7z/zst`、`convert`（转 ZIP）、`edit`（ZIP 增删改名）、`cleanup`、`watch`、`list --nested`、ar/.deb/ISO/UDF 就地解压、macOS Quick Look、Android 测试版；共 7 个 release 之外每版 22–48 个 assets |

- 约 10 周 17 个 release（~1.7 版/周），早期 3 天 5 版；主维护者 698/998 提交；issue 响应示例：#619（2026-12-13 请求支持压缩）→ 作者确认已有 pack、并按需求在 12-27 前实现 7z/密码/zst 进 0.2.1；#650（2026-12-14 报告 188GB 7z 在「Waiting for disk」吃满 16GB RAM+swap 被 OOM 杀）→ 作者承认不应发生、当日给修复方案（#653）、0.2.0 发布、报告者 12-15 确认运行正常（E75）。
- 路线图（ROADMAP.md，2026-12-30 更新）：进行中=桌面重设计（#800）、**solid RAR 就地**（#solid-rar）、pack 大文件就地、Windows SignPath 签名（#678）、Android 公开测试（#117）；Next=Android pack；Later=`.dmg`、决定 `--verify-first` 是否默认；**Not planned**=网络功能/遥测/账号/广告（issue #659）。

### 5.2 用户评价与社区

- A 级未见独立第三方评测/评分聚合；现有证据：issue 报告者的感谢（#650，C 级轶事）、README 的 Trendshift 徽章（自述，#10 Repository of the Day / #2 Rust Repository of the Day，B 级）。README 自述 Go/Star 数量从早期 4.3k 量级保持（2026-12-31 API 4,297 stars，A 级）。
- 社区贡献活跃：38 贡献者、PR 由多人提交、Dependabot 26 提交；**bus factor 集中在 xevrion**（推断：单一主维护者，但 release 频率与 issue 响应显示项目仍在强投入期）。
- 可用 feedback 信号（推断）：#619 证明用户确有「既要压缩」的需求且作者愿意快速扩展、#650 证明大包/低内存场景实际使用与边界 bug；但无定量使用率，不能把 star 当作采用率。

---

## 6. HatchZip 与 Tuckvyn v1 对比

Tuckvyn v1 基线：`docs/design` 第一轮定稿（commit `b3d740b`，PRD：Rust + CPUI 无 WebView 的跨平台桌面归档管理器，免费无广告、中文优先；P0 ZIP/TAR/GZ/7z 读写+TAR/tar.xz/bz2/zst 与单流读；P1 RAR 只读、预览、拖出、右键/Quick Actions、MOTW、ZIP 分卷读；P2 包内 add/mv/rm（ZIP/TAR 子集）、CLI/MCP、分卷写等；安全模型：私有暂存根 `.tuckvyn-partial-<task_id>` + 逐条原子 rename + 句柄相对 no-follow；不做就地修改）。

| 维度 | HatchZip 0.2.1（2026-12-30） | Tuckvyn v1 定稿 | 差距与启示 |
|---|---|---|---|
| 定位 | 大归档「就地解压」专用工具（+有限 pack/convert/edit） | 替代 Bandizip 的通用归档管理器（读写/浏览/预览/壳集成） | 不是直接替代关系，但 HatchZip 证明了「盘满解压」这个垂直场景的真实需求与可行工程路径 |
| 默认解压行为 | **默认消耗归档**（Remove archive during extraction 默认 On），`--keep-archive`/设置可改为普通解压 | 普通解压：源归档不动，输出落到暂存根后逐条提交 | Tuckvyn 的「保留归档」是更安全的默认；HatchZip 的选择带来磁盘优势也带来「归档被消耗、截断类 bug 高危」的代价（9 公告中 6 条相关） |
| 磁盘语义 | 输出+最大 unit+余量（默认留 2GB、tight 模式接近 2.31GB 输出峰值 2.37GB）；预检+自动 batch+流式+holes | 需同时容纳归档+全部输出（峰值约二者之和） | 这是 HatchZip 唯一且真实的差异化；Tuckvyn v1 在「盘快满」场景会失败或需用户手动换盘 |
| 崩溃/中断恢复 | journal+tail+folders+profile 绑定；跨进程 resume/restore；每步 crash 注入；`HATCHZIP_CRASH_AT`/pull-the-plug | 提交前失败删暂存根、目标旧文件不变；提交阶段失败保留已提交并报告；无跨进程 resume/restore（仅启动清扫 `.tuckvyn-partial-*`） | Tuckvyn v1 的中断语义较弱但更简单；HatchZip 的恢复能力以「新不变量+sidecar 信任」为代价。若 Tuckvyn 永不做 in-place，可考虑在 v1.x 加「启动时列出未完成暂存根并可清理/重试」而非截断 resume |
| 安全模型 | 从不信任归档旁文件；profile 绑定；no-follow；仍 2 个月出 9 条安全公告（含 4 High） | 句柄相对 no-follow、暂存区 owner 标记、不跟随链接、不写目标根外；无 sidecar、无截断 | Tuckvyn 的模型更小、更易证明；任何 in-place 特性都需要新增独立的威胁模型与测试面（§8） |
| 格式/编码/加密 | 读格式广（ZIP/7z/tar.*/xz/zst/gz/bz2/RAR/split ZIP/RAR 卷/ar/deb/rpm(keep)/ISO/UDF）；就地不含加密/链接/solid RAR；pack ZIP/7z/zst 含 AES-256 | P0 ZIP/TAR/GZ/7z 读写+单流读；P1 RAR 只读、ZIP 分卷读；P2 ZIP/TAR 编辑；加密支持见 03（AES 等） | HatchZip 读格式更广、有 pack；Tuckvyn 计划包内编辑（P2）超过 HatchZip 的 edit（仅 ZIP 且需整包副本）；Tuckvyn 的加密/分卷/etc. 目标更通用 |
| 预览/拖出/壳 | 预览=只读临时副本交给系统默认应用；拖出 Windows/Linux 经临时文件夹（上限 1GB），macOS Finder 直写；右键三平台；Quick Look | 预览在 Tuckvyn 计划内（P1）可内部渲染；拖出计划在 P1（P2-?）；右键三平台 | HatchZip 的「临时副本预览」成本低、体验一般；Tuckvyn 若做 native 预览/无临时拖出，可形成体验差异（但也更复杂，B 的第二轮在评估） |
| CLI/自动化 | 非常全（check/extract/restore/pack/convert/edit/cleanup/watch/list/salvage、--progress-json、--sha256、--parts、--wait-for-space） | CLI/MCP 在 P2 | HatchZip 的 CLI 深度是竞品基准；Tuckvyn 若 P2 才做 CLI 会落后，但这不在本轮范围（交架构师） |
| GUI 技术 | Slint 1.19（稳定、Winit 后端、FemtoVG/软件渲染） | CPUI（0.x，新） | 新证据：一个 203k 行 Rust 原生工具选择 Slint 而非 CPUI/egui/Tauri，说明 Slint 是 CPUI 退路评估的现实候选之一（选型权在架构师；建议在 `04-tech-selection` 退路触发时把 Slint 加入对比，见 §9） |
| 许可/合规 | MIT OR Apache-2.0 + UnRAR（C++ 绑定）；SBOM+attestation；Windows 未签名 | 纯 Rust 优先+默认 C 边界 zstd；RAR 只读（rars/opt-in unrar 的保守政策）；计划签名/公证 | 一致：Rust 原生工具仍绕不开 UnRAR；Tuckvyn 的保守 RAR 政策与 HatchZip 的现实做法可并列说明「RAR 支持的成本」 |
| 更新节奏/团队 | 10 周 17 版、38 贡献者、核心 1 人、社区响应快 | 未实现 | 竞争节奏参考：Tuckvyn 若按 v1→v2 渐进交付，应预期 HatchZip 在同期继续快速扩张（pack/convert/edit/Android 已落地），差异化不能只靠「功能列表对齐」 |
| 成熟度证据 | 作者自测 benchmarks、fuzz+CI、真断电脚本；无第三方审查/复测；版本仍 0.2.x、2 个月史 | 设计文档，无实现 | HatchZip 的安全与数据保证是「项目自述+CI」级，不是审计级；Tuckvyn 若打出「安全默认」差异，需要可执行测试证据（对抗样本/崩溃注入），而不能仅靠设计文本 |

---

## 7. 对 Tuckvyn 的机会点与差异化补充

在 `competitor-analysis.md` §10 的 O1–O5 之外，本轮补充（均标注推断）：

| # | 机会点 | 证据（强度） | 差异化建议 | 风险/备注 |
|---|---|---|---|---|
| O6 | **解压前「空间预算」提示**：给出「标准解压需要 X、可用 Y、差多少、建议动作」 | HatchZip 把 `check`/预检当成核心卖点并做成默认流程（A，E65/E67）；用户场景真实（README 的 180→200GB 例） | v1 不做 in-place，但把「装得下吗」做成透明预检：需要 归档+输出+余量；不足时给出 3 条可执行建议（换目标盘 / 先清理 / 删除源归档前先解压 —— 或 v1.x 低磁盘模式）；不足时**绝不开始** | 空间估算要按文件系统块/元数据做保守上界（可借鉴 HatchZip 教训：精确记账难，宁可过报）；Tuckvyn v1 无消耗归档语义，实现简单 |
| O7 | **安全默认是可与 HatchZip 正面区分的卖点**：保留归档、不截断、不信任归档旁文件、不依赖 sidecar | HatchZip 9 条公告（4 High）多在 in-place/sidecar/截断（A）；Tuckvyn v1 无这些攻击面（设计文档） | 文案与测试证据并重：公开安全模型（不截断/不跟随链接/暂存+原子替换）、AC-S 对抗样本清单、崩溃注入测试；把「我们不消耗你的归档」作为信任基线 | 需避免被理解为「不接受低磁盘需求」→ O6 预检 + §8 的 v1.x 模式回应 |
| O8 | **不追 HatchZip 的「快速功能扩张」**：HatchZip 10 周加 pack/convert/edit/Android/QuickLook，但同时引入新攻击面与维护面（edit/convert 的 journal 又多了 .hatchzip-convert/.hatchzip-edit 等 sidecar 种类） | Releases/ROADMAP/zip-edit.md（A） | Tuckvyn 按 P0 收敛、功能带测试门禁；包内编辑放 P2 并限 ZIP/TAR 子集；每加一个写路径都按 03 §3.5 的提交/失败语义办 | 若用户预期已被 HatchZip 拉高（压缩/编辑/转换），Tuckvyn 需在 roadmap 里明确时间点（架构师 v2 路线图应参考） |
| O9 | **开源生态/发布合规的信任加分**：可验证构建、SBOM、签名、无遥测 | HatchZip README/assurance-case（A）；但其 Windows 未签名（A） | Tuckvyn 在 Windows 签名/公证、SBOM/attestation、无遥测声明、可复现构建上做到「不劣于 HatchZip 且补上其 Windows 签名缺口」 | 成本在证书/流程；纯 Rust 模式与签名/构建矩阵要一起设计 |

---

## 8. 是否以及何时吸纳「低磁盘/原地解压模式」

### 8.1 结论（推断）

1. **v1（P0）不吸纳**。P0 的目标是能替代 Bandizip 的安全、可交付的通用管理器；in-place 需要独立引擎、独立威胁模型、独立恢复语义与文件系统空间记账，且与 03 §3.5 的「私有暂存根+逐条原子 rename」不变量冲突。把它塞进 P0 会稀释验收、放大攻击面（HatchZip 的安全历史是现成反例）。
2. **在 v1.x 后段（P1 功能稳定后）或 v2.0，以「低磁盘解压模式（Low-space model）」作为默认关闭的 opt-in 功能评估纳入**；默认仍是保留归档的普通解压。命名与 UI 上与「普通解压」明确区分（「解压（保留归档）」vs「低磁盘解压（会逐步消耗归档）」），并在选择时**二次确认**、显示预计消耗与失败风险。（设计 03 §3.11/07 §3.6 的落点更具体：v1.1 仅实验性 PoC（`lowspace-poc` feature，默认构建不含、入口隐藏、设置显式打开+二次确认），正式 GA 最早 v2.0；A 已在 §8.6 确认接受该口径，与本节「v1.x 后段或 v2.0 评估」不矛盾。）
3. **先做空间预检（O6）**作为 v1/v1.x 的低风险价值交付：不消耗归档，仅提示 + 建议；把「是否值得做真正的 in-place」交给用户反馈与 v1.x 验收数据决定。若 v1.x 验收数据表明需求弱或工程成本高于预估（门槛不达标），**永久不做 in-place**，差异化靠 O6/O7/O9 + B 的功能调研。

### 8.2 理由

- 机会：README 的 180→200GB、13.15–2.4GB 紧盘实测（A，作者自报 B）与 #619/#650 的真实使用表明需求存在；HatchZip 尚无成熟通用管理器竞争，Tuckvyn 若能安全地提供此模式，可形成独特卖点（推断）。
- 代价与风险：① 性能（宽裕盘慢 1.5–3 倍、紧盘更慢，作者数字）；② 空间记账极难（APFS/克隆/快照/元数据/预读，HatchZip 多次短 3KB–38MB）；③ 安全面（9 公告 6 条相关，sidecar 信任、链接逃逸、折叠名、截断覆盖）；④ 复杂度（journal 版本 3→20、流式 resume point bit 级、decoder state 快照、hole punch→每文件系统）；⑤ 与 Tuckvyn v1 设计的不变量冲突，需要**第二条引擎路径**而非改现有路径；⑥ 许可/借鉴：MIT/Apache 可学但 UnRAR 例外与署名/合规义务；实现必须独立（不复制代码/测试素材/文档文本）。
- 什么时候值得：若 v1.x 用户反馈中「盘满无法解压」成为高频阻塞、且 O6 预检显示大量用户差 20–50% 空间（本地统计/issue 反馈，不联网上报）——再开；反之不做。**以「先预检、后实验、再默认」的渐进路径控制风险**（推断）。

### 8.3 安全门槛（G1–G12，全部满足才可进入实验分支）

| # | 门槛 | 要求 |
|---|---|---|
| G1 | 独立引擎/特性开关 | 新代码路径（如 `low-space` 模块），与普通解压的暂存根路径互斥；编译期 feature 或运行时显式选项，默认关；普通解压代码不变 |
| G2 | 格式白名单（先窄后宽） | 首版仅：ZIP（stored/deflate，单文件）与未压缩 tar。**不做**：压缩 tar/单流、7z solid 或任何 LZMA2 重启点流式、RAR（含 solid）、多卷/分卷、SFX 前缀、加密条目。7z 非 solid/每文件独立 block 在第二阶段评估；每扩展一种必须单独立项并通过 A 门禁 |
| G3 | 先拒绝 | 加密；符号链接/硬链接/其他特殊文件；输出路径已存在文件（引入 `--replace` 冲突处理前一律拒绝）；跨盘/跨文件系统；路径逃逸/保留名/ADS/Windows 保留名；名称大小写或 Unicode 折叠冲突（按文件系统实测规则）；归档内条目名以 `.tuckvyn*` 或临时名后缀结尾；unit 大小 > 可用空间 50%（保守）；名称重名 |
| G4 | sidecar 永不信任 | journal 只作为「本应用产生的恢复状态」，**不**作为授权来源：① 记录到用户私有目录（profile），含 archive 身份（路径解析+首尾 hash 样本）与 output 绝对路径；② 启动/续跑时 archive 身份不匹配即拒，且输出目录必须与记录一致；③ 归档内条目名与 sidecar/临时文件同名一律拒绝；④ sidecar 原子写（tmp→fsync→rename→fsync 目录）、校验 CRC/长度、权限 0600；⑤ 不跟随 sidecar 或其临时名的链接；⑥ 绝不因为 journal 声称就删除/覆盖任何目标文件——删除只针对本应用创建的 `.tuckvyn` 自有文件 |
| G5 | 两步提交 + 可重入 | 对每个 unit：写 `<name>.tuckvyn-part` → **flush/fsync 文件** → **回读逐字节/CRC-32 校验**（与格式 CRC 一致） → **原子 rename 到最终名** → **fsync 上层目录**（使 rename 持久） → **原子写 journal**（tmp→fsync→rename→fsync 目录）记录 committed 长度与 committed_units → **fsync journal** → **才截断归档**（`SetEndOfFile`/`ftruncate` 到批起点，且不得越过最后一个已 journal 持久 claim 的 unit） → **fsync 归档**。任何一步崩溃/断电后 resume 从最后已提交点继续；不变量：**「文件持久化并校验前不 claim；归档不在 claim 前截过该 unit」**；journal 带版本号，旧版本拒读新版本。**rename 后、journal 持久化前崩溃**：最终名存在但未 claim → `recover` 按 `run_id`/计划清单（目标最终名、大小、unit CRC）+ 读回校验识别为本 run 已校验输出，**补记 committed 后继续**（绝不覆盖或静默丢弃已校验输出）；身份/CRC 不符则不动该文件、转 restore 或放弃并保留剩余归档（或按设计同版规则隔离），不静默删除 |
| G6 | 可逃生：恢复为普通归档 | 必须提供 `restore` 等价命令：把剩余字节重封为普通 ZIP/tar（补尾索引/结束块），并在新归档重新打开核对剩余条目清单；覆盖式恢复需保存被覆盖字节；恢复失败不得损坏剩余数据；不做流式释放（暂无 hole punch）→ 任意中断点都可 restore（因归档只被截尾，剩余前缀完整） |
| G7 | 空间记账保守且可拒绝 | 开始前按文件系统分配单元（至少 4KiB–1MiB）计：输出+元数据（每文件/目录加常数）+应用自身 sidecar+保留余量（默认 ≥2GB 或可用空间 10% 取大）；估算不确定（clone/快照/压缩 FS 共享 extent 不可测）→ 直接拒绝并回落普通解压；运行中每批前复核可用空间，不足则停在安全点（不截断未提交字节）；拒绝时不改任何东西 |
| G8 | 默认保留归档 + 明确告知 | 低磁盘模式只有用户主动选择才启用；UI 文案明确「会逐步删除/截断归档，完成后归档不在；中断可恢复，但请先备份重要归档」；提供「保留归档」按钮直达普通解压；一旦选择低磁盘模式，首屏显示预检结果与所需/可用/预计峰值 |
| G9 | 不做超出白名单的格式/特性 | 禁止把「流式 hole punch / decoder state 快照 / solid block 流式 / 压缩 tar / RAR / 多卷 / 加密 / 覆盖」打包进首版；每项都必须重新论证（对抗样本+FS 实测+崩溃注入）后才考虑 |
| G10 | 许可与独立实现 | 不复制 HatchZip 源码/文档文本/测试素材；只借鉴公开的机制思想（从尾截断、tail 保存、journal 不变量、读回校验），Tuckvyn 自己的命名与格式；若未来参考 RAR 路径，遵守 UnRAR 许可（A 的保守政策） |
| G11 | 威胁模型与测试资产同步更新 | 03/05 文档新增 in-place 威胁模型条目（sidecar 伪造、part 链接、单位名冲突、截断/覆盖、崩溃窗口、并发同用户进程不在模型内须声明）；AC-S 对抗样本清单新增对应样本（预置/伪造 journal、`.tuckvyn-part` 处链接、归档内 `.tuckvyn-` 名、大小写折叠、截断中 kill、空间刚好/差 1KB） |
| G12 | 平台与文件系统白名单 | 首版只在已实测文件系统启用（如 NTFS/APFS/ext4 的普通目录、非网络盘/非 SMB/NFS/非 FAT32/exFAT）；Windows 句柄相对 API（`NtSetInformationFile`/`SetEndOfFile`/`NtCreateFile`）；macOS/Linux 用 `O_NOFOLLOW`/`openat`；VFS/容器（如 Android scoped storage）不进首版；全平台崩溃注入测试（kill -9/进程崩溃）通过才发布 |

### 8.4 验收门槛（A1–A12）

| # | 验收项 | 通过判据 |
|---|---|---|
| A1 | 崩溃一致性 | 在「选择/plan → 写 part → fsync file → 回读 → rename → fsync 上层目录 → 原子写 journal → fsync journal → 截断（批起点）→ fsync 归档 → 删归档」每个步骤注入 kill -9（每批多次），并覆盖关键窗口：**rename 后、fsync 目录前/后**；**journal 写一半**（tmp 写入中、rename 后 fsync 前）；**fsync journal 后、truncate 前/后**。resume 后最终输出与源归档逐字节一致；无丢文件、无覆盖既有文件；**rename 后 journal 前崩溃**按 §8.4.1 期望行为恢复（补记 committed 或安全保留）；失败态不报“完成” |
| A1b | rename 后 journal 前崩溃（D-R2-01 窗口） | 最终名已存在且校验正确但 journal 无 claim 时：`recover` 按 `run_id`/计划清单+CRC 读回校验后**补记 committed** 并继续；**绝不覆盖或静默丢弃已校验输出**；不匹配者不改动并转 `recover` 三选一（继续 / restore 为普通归档 / 放弃并保留剩余归档），不静默删任何数据。启动前已存在的用户文件仍按 G3 拒绝 |
| A2 | 断电/强杀（用户态可模拟） | 至少对提交阶段做 fsync 前/后断电模拟（或 pull-the-plug 类脚本），重启后能识别半写状态并恢复或安全退出；journal 旧版本不被误解 |
| A3 | 输出正确性 | 输出文件逐字节等于归档条目原始内容（SHA-256 全等）；CRC 校验失败/截断输入（被破坏归档）时停在错误点并可 restore，不截断未校验 unit |
| A4 | 空间不越界 | 在受限卷（如小 VHD/配额）刚好够/少 1MiB/少 10% 三种情况：够则完成；不够则在开始前或安全点停止，**绝不**写到磁盘满导致其他程序/系统失败（遵循 G7 余量）；**峰值预测必须 ≥ 实测（不出现负余量/不低估），过报率阈值由 S-14 标定（设计初值 10%，以 S-14 实测为准）**；journal 记录的预计/实际峰值可审计 |
| A5 | 失败/取消/中断语义 | 取消可在 ≤1s 内停下；取消/中断/失败后目录内无未提交半成品（.tuckvyn-part 清理或可识别），已提交文件完整；再次运行可 resum 或用户可 restore；残留 sidecar 可清理且不误删用户文件 |
| A6 | restore 完整性 | 任意中断点 restore 得到可被 7-Zip/unzip/tar 正常打开并完整解压剩余条目的普通归档（重新提取逐字节比对原文件）；restore 自身中断可重跑；恢复后不残留 sidecar |
| A7 | 对抗样本 | 预置伪造 journal（含指向/路径/大小/`committed_len` 异常）、归档内同名 sidecar 条目、`.tuckvyn-part` 处链接、符号链接/硬链接条目、路径穿越、保留名/ADS、大小写/Unicode 折叠冲突、压缩炸弹、超大声明 size：全部拒绝且**目标目录与归档均不被修改**（哈希前后一致） |
| A8 | 不信任外部 sidecar | 删除/篡改 profile 或 journal/output 绑定不一致 → 拒绝 resume/restore 且不动文件；sidecar 权限/所有权/链接检查生效 |
| A9 | 文件系统矩阵 | NTFS、APFS、ext4、btrfs（如可达）实测通过；FAT32/exFAT/SMB/NFS/网络盘在 UI 中禁用 low-space 模式（回落普通解压；FAT32/exFAT 拒绝理由为分配单元/元数据/崩溃一致性未验证且不在 S-14 矩阵，无 hole-punch 仅为附加理由）；**XFS/ZFS 须先纳入 S-14 实测矩阵并通过后才开放**（当前白名单不覆盖，设计 03 §3.11 的 XFS/ZFS 为待验证）；跨卷/多卷拒绝；不同 cluster 大小/分配单元下记账不低估（≥1MiB 边界测试） |
| A10 | 并发与单实例 | 同目标根/同归档并发任务：第二个拒绝或排队；与普通解压并发操作同一归档/输出目录时的保护；不依赖路径字符串预检（句柄相对 no-follow 测试，与 Tuckvyn v1 同一 AC-S 集） |
| A11 | 性能与可用性 | 在典型 2–10GB 归档上与普通解压对比：低磁盘模式慢不超过约定倍数（如 ≤3×，紧盘更慢需在 UI 提示）；预检 `check` 对 ≤某个规模归档 <1s（不含读取目标数据）；不影响普通解压性能（feature 关闭时零开销） |
| A12 | 可回退与默认安全 | feature 默认关闭；关闭后普通解压路径与 v1 完全一致（回归测试）；UI 明确告知且二次确认；更新日志/文档披露该模式的风险与恢复方式；发布说明含安全模型变化（评审员与安全测试签字） |

#### 8.4.1 崩溃恢复用例：rename 后、journal 前（与设计 D-R2-01 联动）

> 评审 A-R2-01 要求：设计侧 D-R2-01 正在补「④rename 后、⑥journal 前崩溃」的恢复规则。A 的期望行为如下（与设计同版定稿规则冲突时以设计定稿为准，并回填本节）。前提：启动前输出路径已存在文件一律拒绝（G3），因此该窗口出现的最终名只可能由本 run 创建。

| 崩溃点 | 磁盘状态 | `recover` 期望行为 |
|---|---|---|
| ④rename 完成、⑤fsync 目录前 | 最终名可能可见（掉电后可能未持久）；journal 无该 unit claim；归档未截断 | 读回 journal 最后 committed 状态 + archive 身份/run_id/计划清单；最终名存在且读回大小+CRC 均与计划相符 → **补记 committed（原子写 journal + fsync）后继续**；不覆盖、不静默丢弃。最终名不存在或校验不符 → 不动该文件，转 `recover` 三选一（继续重做该 unit / restore / 放弃并保留剩余归档） |
| ④rename 完成、⑤fsync 目录后 | 最终名持久；journal 无 claim；归档未截断 | 同上；因最终名已持久，**补记 committed 后不得重复写/覆盖该最终名** |
| ⑥journal 写一半（tmp 写入中 / rename 后 fsync 前） | 旧 journal 仍有效或新 journal 完整；最终名持久 | 以可验证的完整 journal 为准：若新 journal 未持久 → 按上一行补记；若完整 → 视为已 committed 并继续。绝不因 tmp 文件存在而删除/截断任何已校验输出 |
| ⑦fsync journal 后、⑧truncate 前 | journal 声称 committed；归档未截断 | 以 journal 的 `committed_len` 为准把归档截断到**批起点**（不得越过已 claim 的 unit），fsync 归档后继续；不重复输出 |
| ⑧truncate 中/后、⑨fsync 归档前 | 归档可能已截断到批起点；未 claim 的 unit 必须仍在归档内 | 未 claim 的 unit 不得被截断（G5 不变量）；已 claim 的输出保留；剩余归档可继续或 restore |

**规则**：`recover` 只有三选一——**继续 / restore 为普通归档 / 放弃并保留剩余归档**，任何选项都**不静默删除数据**；对已校验但未 claim 的最终名，必须先按 `run_id`/计划清单+CRC 识别并补记 committed，**绝不覆盖或静默丢弃已校验输出**。与计划/CRC/身份不符的残留一律不改动（隔离或保留），既有用户文件不在本协议处理范围（G3 启动即拒绝）。

### 8.5 与 HatchZip 的借鉴与不复制边界

- 可借鉴的**思想**（公开文档所述，非代码）：从尾部截断、tail 先存、journal 不变量、flush→读回→journal→截断、restore 重封、空间按 FS 分配单元记账、profile 绑定防伪造、归档内 sidecar 名拒绝、旧版拒读新 journal。这些是「机制知识」，Tuckvyn 应独立实现与命名（`.tuckvyn-partial-*`、自有 journal schema/版本），并在设计文档中说明哪些来自对该产品的公开分析。
- 不应做：不复制 HatchZip 代码/测试/文档文本；不引入其 UnRAR 路径作为 Tuckvyn RAR 默认方案（保持 A 的保守政策）；不把 HatchZip 的「默认消耗归档」当默认行为。

---

## 9. 对架构师的补充意见（交交叉评审用，非本文件结论）

说明：本节仅供后续评审（task-16）与架构师 v2 设计参考，A 不修改设计文档。

1. **`docs/design/04-tech-selection.md` 退路候选**：HatchZip（203k 行 Rust、10 语言、三平台壳+CLI、签名公证 macOS、SBOM/attestation）用 **Slint ~1.19.1 + winit + FemtoVG/软件渲染** 而非 CPUI/egui/Tauri；建议在 CPUI 退路触发条件里把 Slint 列为候选之一（不否决 CPUI，只补数据点；证据 E74）。
2. **低磁盘模式排期**：建议架构师 v2 路线图把「空间预检（O6）」放 v1.x 早期（低成本、高价值），「低磁盘解压模式」放 v1.x 后段或 v2.0 作为 opt-in 实验（设计落点：v1.1 实验性 PoC，默认构建不含；v2.0 最早 GA，见 §8.6）；并把 §8.3/§8.4 的 G/A 门槛写进 05 测试计划（若采纳）。A 的结论是「不急，但可分期吸纳」。
3. **`03-security-and-formats.md` §3.5 已有暂存根+rename 不变量**：若加 in-place，必须新增独立不变量与威胁模型（§8.3 G11），不得复用「提交前失败全删、提交阶段逐条报告」来掩盖「归档已被截断」的恢复语义；普通解压路径不改。
4. **HatchZip 的 9 条公告**可作为 03 §威胁模型/AC-S 的现成攻击清单来源（sidecar 伪造、part 链接、折叠名、截断覆盖等），建议纳入对抗样本集（即使 v1 不做 in-place，前三条对「暂存根/临时名/输出到已有目录」的 Tuckvyn 同样有参考价值——如 `.tuckvyn-partial-*` 名处预置链接、输出目录内已有同名目录/文件的处理；Tuckvyn 03 §3.5 已覆盖大部分，A 在 §7 对主设计的交叉评审中已有相关 P1/P2）。
5. **Windows 签名缺口**：HatchZip 用户被要求点「More info → Run anyway」，会削弱信任；Tuckvyn 的 Windows 签名/公证/Store 路线是相对优势（O9）。

### 8.6 对设计 03 §3.11 / 07 §3.6（@55b0ffc）的确认回执（评审 R2 请求）

> 依据：设计分支 `docs/design@55b0ffc` 的 `03-security-and-formats.md` §3.11 与 `07-feature-plan.md` §3.6（2026-12-31 只读核对）。A 不改设计文档；不一致项供评审与设计修订（D-R2-01/D-R2-08）追踪。表内 ✅/⚠️/❌ 分别表示一致 / 基本一致但有设计侧待补细节 / 不一致。

| G 项 | 结论 | 核对说明 |
|---|---|---|
| 版本/终局闸门 | ✅ 一致 | A：v1（P0）不做；v1.x 后段或 v2.0 作为默认关闭的 opt-in 评估；不达标永久不做（T7、§8.1、§9.2）。设计 03 §3.11/07 §3.6：v1.0 不做；v1.1 仅实验性 PoC（`lowspace-poc` feature 默认构建不含、入口隐藏、设置显式打开+二次确认）；正式 GA 最早 v2.0，须 G1–G12+A1–A12+S-14 签字，未过门不发布/永久不做。A 接受该更具体落点（§8.1 已加注） |
| G1 独立引擎/feature | ✅ 一致 | 设计 `tuckvyn-inplace` 独立模块/不变量/UI，仅 `ExtractMode::LowDiskInPlace` 枚举调度，feature 关闭不可达 |
| G2 格式白名单 | ✅ 一致 | 设计首版仅 ZIP stored/deflate 单文件未加密 + 未压缩 TAR；7z/压缩 tar/RAR/分卷/加密/SFX 首版拒绝，扩展单独立项 |
| G3 先拒绝 | ⚠️ 基本一致（D-R2-01 联动） | 拒绝清单一致且更严（增云同步/只读卷；unit>50% 可用空间拒绝等）。设计「输出已存在一律拒绝」与「rename 后 journal 前最终名已存在」窗口：**待 D-R2-01 定稿**；若采纳「按 run_id/计划清单+CRC 补记 committed、绝不覆盖或静默丢弃已校验输出」，则与 A §8.4.1 一致；若选择丢弃重做，则与 A 不一致，需对齐 |
| G4 sidecar 永不信任 | ✅ 一致（设计更严） | 设计：journal/tail 写用户私有 profile 目录（0600）；绑定 OS 令牌（DPAPI/Credential Manager/Keychain/Secret Service）+ archive 身份 + output 路径 + journal CRC/版本全匹配；归档旁 sidecar 一律不信任；不跟随链接；绝不因 journal 声称删/覆盖目标文件 |
| G5 两步提交 | ✅ 一致（A 本次已修订） | 设计九步：写 part→fsync file→回读→rename→fsync 上层目录→原子写 journal→fsync journal→截断到批起点→fsync 归档。A 原 G5 把 fsync 目录写在 rename 前（错误），已按同一顺序修正；粒度统一为「unit 级提交+claim，批次安全点截断到批起点（不越过最后已 claim unit）」 |
| G6 restore | ✅ 一致 | 设计：tail+journal 重封、新归档可重新打开核对剩余条目、覆盖式恢复先存被覆盖字节、restore 可重跑、无 hole punch 时任意中断点可 restore |
| G7 空间记账保守 | ✅ 一致（A4 本次已修订） | 设计：4KiB–1MiB 分配单元+元数据常数+运行自身文件+保留余量（≥2GiB 或可用空间 10% 取大）保守过报；不确定→拒绝回落普通解压；峰值预测 ≥ 实测、不出现负余量；过报率 ≤ 约定阈值（初值 10%，以 S-14 为准） |
| G8 默认保留+告知 | ⚠️ 基本一致（UI 细节待补） | 设计：v1.0 默认路径永远标准解压；v1.1 实验默认构建不含、入口隐藏、显式打开+二次确认+`check` 预演，文案「低磁盘解压（实验，会逐步消耗归档）」。A 的「保留归档按钮直达普通解压」与「首屏显示预检所需/可用/预计峰值」在 03 §3.11/07 §3.6 未见明文（A 只核对这两节），建议 S-14/UI 验收补齐 |
| G9 不做白名单外 | ✅ 一致 | 设计：每扩展一种格式/特性单独立项重过 G/A 门槛；RAR/压缩 tar/分卷/加密/SFX/7z solid 首版一律不做 |
| G10 许可与独立实现 | ✅ 一致 | 设计：只借鉴公开机制思想；不复制 HatchZip 代码/测试/文档文本；自有 `.tuckvyn-inplace-*` 与 journal schema；不引入其 UnRAR 路径 |
| G11 威胁模型与测试资产 | ✅ 一致 | 设计 03 §3.11 含对抗样本（伪造 journal、part 链接、归档内 sidecar 名、折叠名、穿越、炸弹等）与 kill-point 矩阵；与 A §8.3/§8.4 一致 |
| G12 平台/FS 白名单 | ❌ 不一致（待设计 D-R2-08） | 设计 03 §3.11/07 §3.6 白名单写 NTFS/APFS/ext4/btrfs/**XFS/ZFS** 且能力检测通过才开放；A9/S-14 实测矩阵仅 NTFS/APFS/ext4/btrfs（如可达），XFS/ZFS 未测。建议 XFS/ZFS 改为「待 S-14 实测后开放」或删除；FAT32/exFAT 拒绝理由设计只写「无 hole-punch 语义」，但同设计允许无 hole-punch 时整 unit 路径 → 理由不充分，应改为分配单元/元数据/崩溃一致性未验证（A9 已补此口径） |

| A 项 | 结论 | 核对说明 |
|---|---|---|
| A1 崩溃一致性 | ✅ 一致（待设计 D-R2-01 恢复规则） | 设计 kill-point 顺序与 A 修订后 A1 一致（含 rename→目录 fsync→journal→fsync→truncate→删归档）；A 增 A1b/§8.4.1 覆盖「rename 后 journal 前」「journal 写一半」 |
| A2 断电/强杀 | ✅ 一致 | 设计含真实断电/拔盘模拟；A2 同 |
| A3 输出正确性 | ✅ 一致 | 设计 SHA-256/逐字节、损坏输入停错误点并 restore；A3 同 |
| A4 空间不越界 | ✅ 一致（A 本次已修订） | A 改「过报率阈值由 S-14 标定（设计初值 10%）、不出现负余量」，与设计同文 |
| A5 失败/取消/中断 | ⚠️ 部分一致 | 取消/失败停在安全点、不静默删数据一致；A5 的「取消 ≤1s」与「`.part` 清理或可识别、残留状态可清理且不误删用户文件」在 03 §3.11/07 §3.6 未见明文（A 只核对这两节），建议 S-14 补 |
| A6 restore 完整性 | ✅ 一致 | 设计 7-Zip/unzip/tar 可打开、剩余条目完整解压、restore 可重跑；A6 同 |
| A7 对抗样本 | ✅ 一致 | 设计 03 §3.11 与 A7 清单逐项对应（均要求拒绝且目标目录与归档前后哈希一致） |
| A8 不信任外部 sidecar | ✅ 一致 | 设计删除/篡改 profile/journal/绑定不一致→拒绝 resume/restore 且不动文件；A8 同 |
| A9 文件系统矩阵 | ⚠️ 部分一致（D-R2-08） | 设计 A9 句与 A9 相同（NTFS/APFS/ext4/btrfs 如可达）；但同文 G12 白名单宽到 XFS/ZFS；FAT32/exFAT 理由同上需改。见 G12 |
| A10 并发与单实例 | ⚠️ 部分一致 | 「同目标/同归档并发拒绝或排队」一致；A10 另要求「与普通解压并发操作同一归档/输出目录的保护」与「句柄相对 no-follow 测试」在设计 03/07 中未见单列，建议 S-14 补 |
| A11 性能与可用性 | ⚠️ 基本一致 | ≤3×、紧盘更慢提示、feature 关闭零开销一致；A11 的 `check` <1s 未见设计明文，建议补 |
| A12 可回退与默认安全 | ✅ 一致 | 默认关、关闭后普通解压零差异回归、发布说明披露安全模型变化并需评审员与安全测试签字一致；A 的「更新日志/文档披露风险与恢复方式」并入发布说明 |

**其他核对**

- **recover 三选一**：设计 03 §3.11/07 §3.6 第 8 条「继续 / restore 为普通归档 / 放弃并保留剩余归档，不静默删任何数据」——A §8.4.1 已补入同口径；A 原 A5/A6 只写 resume 或 restore，现以三选一为准。
- **终局闸门**：一致。A T7/§8.1「达不到就永久不做」= 设计 03「未达标则永久不做」、07 §3.6「v1.1 未过门不发布（仅实验开关或砍掉）、v2.0 GA 全部通过」。
- **需设计侧修订/补齐清单**：D-R2-01（rename 后 journal 前恢复规则；A1b/§8.4.1 为输入）、D-R2-08（XFS/ZFS 白名单、FAT32/exFAT 拒绝理由）、D-R2-01 相关 S-14 kill-point 矩阵、G8/A5/A10/A11 的 UI/验收细节（建议项）。除上述外，03 §3.11/07 §3.6 与 A §8 一致。
- 设计 §3.11 自述「v1.1 仅实验 PoC、GA 最早 v2.0」在 A 对 architect-r2 的消息中已作为条件接受；A 本次在 §8.1 加注归档，避免「A 要求 v1.x 后段」与设计 v1.1 PoC 的表面差异。

---

## 10. 风险清单（HatchZip 相关，供 Tuckvyn 参考）

| # | 风险/不确定性 | 依据 | 对 Tuckvyn 的含义（推断） |
|---|---|---|---|
| R1 | **in-place 的安全与数据风险高于普通解压一个量级** | 9 公告（4 High）集中 sidecar/链接/折叠名/截断（E68） | v1 不做；v1.x 若做按 §8.3 独立威胁模型与门槛；否则不承诺 |
| R2 | 空间记账在真实文件系统上难做准 | benchmarks 记载 v0.1.13/0.1.15 多次短 3.2KB–38MB；APFS 克隆/快照/预读记账（E69/E67） | 预检须保守过报；空间不足宁可拒绝；按 FS 实测；不在未知 FS 启用 |
| R3 | 性能代价 | 作者 benchmark：宽裕盘慢 1.5–3×、紧盘更慢（E69，B 级自报） | 若做需在 UI 标注并设性能门槛（A11） |
| R4 | 单一主维护者/bus factor；项目仅 2 个月 | 698/998 提交来自 xevrion；仓库创建 2026-10-21（E64/E76） | 不把 HatchZip 当稳定依赖或唯一参照；跟踪其路线图与安全公告，但不集成其代码 |
| R5 | 定位漂移/功能膨胀带来的新攻击面 | 0.2.0/0.2.1 大幅加写/编辑/转换/Android（E72） | Tuckvyn roadmap 不要照抄式追赶；每个写路径独立安全评审 |
| R6 | 用户评价与独立验证不足 | 无第三方测评；benchmark 为作者自测（B） | 不引用其性能/安全数字作对外承诺依据；若要写进 Tuckvyn 文档，标来源为「HatchZip 作者自述，未复现」 |
| R7 | Windows 未签名 | README（E65）；ROADMAP #678 进行中 | Tuckvyn 的签名/托管是相对优势；但签名成本与周期需排期 |
| R8 | 许可认知误读风险 | GitHub API 仅显示 Apache-2.0；仓库含 LICENSE-UNRAR 与 C++ `unrar-ng-sys`（E64/E73/E74） | Tuckvyn 文档引用 HatchZip 许可时须写「MIT OR Apache-2.0，另含 UnRAR 许可约束的 RAR 解码部分」；不得称「纯宽松/纯 Rust」 |
| R9 | 移动/平台扩张（Android 测试版、Quick Look、Explorer 预览） | 0.2.1（E72） | 桌面三平台之外，Tuckvyn 若长期只做桌面会落后；路线图可由架构师评估 |
| R10 | 0.2.x 版本/兼容承诺不足；journal 版本 20 体现内部格式仍在剧变 | E67（journal 版本演进） | 若 Tuckvyn 做低磁盘模式，自己的 journal schema 必须版本化并拒读将来/未知版本；不要把外部工具产物当稳定依赖 |

---

## 11. 证据清单（E64–E82；2026-12-31 抓取，除注明外为 A 级）

| ID | 证据 | 链接 | 强度 | 用于 |
|---|---|---|---|---|
| E64 | GitHub API：repo xevrion/hatchzip；创建 2026-10-21；push 2026-12-30；stars 4,297；forks 165；watchers 12；open issues 22；size 41,524KB；license API `Apache-2.0`；topics 20 个 | https://api.github.com/repos/xevrion/hatchzip ／ https://github.com/xevrion/hatchzip | A | §1.2、§4、§5 |
| E65 | README.md（整包源码 main，含标语、180→200GB 例、格式清单、平台/下载/签名、右键/拖出/预览/剪贴板、设置表、语言、check/extract 选项、安全声明、install 说明） | https://github.com/xevrion/hatchzip/blob/main/README.md ／ https://raw.githubusercontent.com/xevrion/hatchzip/main/README.md ／ https://hatchzip.dev | A（官网/README）／ B（自测数字） | §1、§2、§5、§7 |
| E66 | hatchzip.dev 官网（含中文页 `/zh`、sponsor 页）：定位、免费、下载、功能描述 | https://hatchzip.dev ／ https://hatchzip.dev/zh ／ https://hatchzip.dev/sponsor.html | A | §1、§2.3 |
| E67 | docs/how-it-works.md（机制白皮书，约 945 行）：空间问题、为何从尾、unit 表、分卷/原生 split ZIP、saved tail、journal 字段与版本、profile 绑定、batch、大文件 hole punch、7z solid、压缩 tar、RAR、crash safety、read-back、damaged、keep、only、replace、restore、space check、拒绝清单、pack、convert、listing、keyring、OS | https://github.com/xevrion/hatchzip/blob/main/docs/how-it-works.md | A（项目一手自述，未逐行对源码审计） | §3、§4、§6、§8 |
| E68 | docs/security-triage.md：公告 9 条（GHSA 链接、日期、严重度、修复版本）、响应 SLA 7 天、fuzz/CodeQL/cargo-deny/Dependabot/Scorecard 流程 | https://github.com/xevrion/hatchzip/blob/main/docs/security-triage.md ／ https://github.com/xevrion/hatchzip/security/advisories | A | §4.2、§6、§10 |
| E69 | docs/benchmarks.md：M6/32GB/macOS 27 APFS 冷缓存 3 次中位；tree.zip 1,574MB、tree.7z、tar.zst/tar.xz/tar.gz/pzstd、disk.img.xz；宽裕/紧盘/keep 的耗时与峰值；短空间 bug 记录 | https://github.com/xevrion/hatchzip/blob/main/docs/benchmarks.md | A（文档）／B（作者自测，未复现） | §3.4、§6、§8 |
| E70 | docs/assurance-case.md：C1–C6 保证（不写出输出目录、不丢未持久化数据、不可信输入不损坏内存/机器、归档旁文件不能操纵运行、无网络、发布可溯源）与已知限制 | https://github.com/xevrion/hatchzip/blob/main/docs/assurance-case.md | A（自述） | §4、§5、§6 |
| E71 | docs/zip-edit.md：`hatchzip edit` 机制/空间/原子替换/cleanup/限制（split/SFX/链接/歧义名拒绝；需整包副本空间；不支持 7z/RAR 编辑） | https://github.com/xevrion/hatchzip/blob/main/docs/zip-edit.md | A（自述） | §2、§3.6、§6 |
| E72 | GitHub Releases API：17 个 release，v0.1.0/0.1.1 2026-10-22 → v0.2.1 2026-12-30；每版 22–48 assets；0.2.1 资产含 Windows/macOS/Linux/Android？清单见 API | https://api.github.com/repos/xevrion/hatchzip/releases ／ https://github.com/xevrion/hatchzip/releases | A | §1、§3、§5 |
| E73 | 源码整包（main，2026-12-31 取）：`Cargo.toml`（workspace version 0.2.1、edition 2024、rust-version 1.95、license `MIT OR Apache-2.0`、7 members、exclude vendor lzma-rust2/ruzstd/unrar-ng-sys/tar）；根 `LICENSE-APACHE` 9,723B、`LICENSE-MIT` 1,070B、`LICENSE-UNRAR` 1,976B；`crates/*` 文件/行数（241 个 .rs / 203,460 行）；ROADMAP.md 进行中/Next/Later/Not planned 列表 | https://codeload.github.com/xevrion/hatchzip/zip/refs/heads/main ／ https://github.com/xevrion/hatchzip/tree/main ／ https://github.com/xevrion/hatchzip/blob/main/ROADMAP.md | A | §1.2、§1.3、§1.4、§4.1、§5.1 |
| E74 | `crates/gui/Cargo.toml`：Slint `~1.19.1`（default-features false，backend-winit、unstable-winit-030）、slint-build、i-slint-backend-testing、FemtoVG（OpenGL）+ 软件渲染、无 Qt backend、x11rb/winit Wayland 注记 | https://github.com/xevrion/hatchzip/blob/main/crates/gui/Cargo.toml | A | §1.4、§6、§9 |
| E75 | GitHub Issues：#619（2026-12-13 请求支持压缩；作者答 pack 已存在、7z/密码/zst 进 0.2.1）、#650（2026-12-14 188GB 7z / 16GB RAM 被 OOM 杀；修复 #653 进 0.2.0；报告者 2026-12-15 确认运行正常） | https://github.com/xevrion/hatchzip/issues/619 ／ https://github.com/xevrion/hatchzip/issues/650 | A（issue 文本；#650 修复效果为报告者自述） | §5.1、§5.2 |
| E76 | GitHub contributors API（2026-12-31）：38 人；xevrion 698、samyyy2311 64、011010 52、AbhikRao 33、garvrao80 33、dependabot 26 等 | https://api.github.com/repos/xevrion/hatchzip/contributors | A | §1.2、§5.2、§10 |
| E77 | `docs/formats.md`（约 73KB，格式细节：ZIP entry names、7z solid blocks、RAR 等）存在；本轮只按 how-it-works/README 引用格式行为 | https://github.com/xevrion/hatchzip/blob/main/docs/formats.md | A（存在/主题）；细节未逐段引用 | §2、§3 |
| E78 | Releases 0.2.0 / 0.2.1 发布说明（pack、convert、edit、cleanup、watch、list --nested、ar/.deb/ISO/UDF、Quick Look、Android 测试版） | https://github.com/xevrion/hatchzip/releases/tag/v0.2.0 ／ https://github.com/xevrion/hatchzip/releases/tag/v0.2.1 | A | §1、§2、§5.1 |
| E79 | `docs/how-it-works.md` §Encryption 与 §Rejected before starting（加密条目/块就地拒绝；RAR5 header 校验例外；拒绝清单） | 同 E67 | A | §2.1、§3.6 |
| E80 | 本仓库 Tuckvyn 设计第一轮定稿：`docs/design/00-prd.md`、`01-mvp.md`、`02-architecture.md`、`03-security-and-formats.md`（§3.5 暂存根+原子 rename；§3.4 校验；§3.6 链接）、`04-tech-selection.md`、`05-roadmap-and-testing.md`（commit `b3d740b`） | 本地仓库 `docs/design/` | A（内部） | §6、§9 |
| E81 | HatchZip GitHub Security Advisories 列表页（9 条公告详情） | https://github.com/xevrion/hatchzip/security/advisories | A | §4.2 |
| E82 | `docs/security-triage.md` 中的公告编号与 `docs/assurance-case.md` 已知限制交叉引用（Windows 未签名、未 `--verify-first` 时损坏晚发现、`--skip-damaged` 永久丢失、不测覆盖率、同用户进程竞争不在模型） | 同 E68/E70 | A | §4.2、§6、§10 |

> 说明：hatchzip.dev 与中文页在 2026-12-31 由 A 抓取（通过网页抓取工具）；个别早期抓取（如 `cdn.jsdelivr.net` 的 LICENSE 副本）失败后改用仓库内置 LICENSE 文件与 GitHub API 核实，未使用 Parallel 兜底。E77 的 formats.md 仅确认存在，未逐段引用。

---

## 12. 未验证项与局限

| # | 未验证/局限 | 影响 | 后续 |
|---|---|---|---|
| U1 | **未从 LICENSE-UNRAR 文本逐字核对义务**（只确认文件存在、1,976B 与源码 vendor/unrar-ng-sys、assurance-case 的「UnRAR、zstd 为 C/C++」表述）；「RAR 部分受 UnRAR 约束」为高置信推断 | 许可结论对 Tuckvyn 合规建议是方向性，非法务意见 | 若 Tuckvyn 计划参考 RAR 路径，法务复核原文本；B 的纯 Rust 生态调研可能有 cross-check |
| U2 | **未运行 v0.2.1 二进制**（本环境未执行 Windows 安装器/CLI），benchmark/行为数字均为作者自报（B） | 性能/峰值/空间误差数字不可作 Tuckvyn 验收基线 | 如需复测，等架构师 PoC 或 A 下一轮（跨平台实机）；当前标注「作者自测，未复现」 |
| U3 | **未逐行审计 203k 行源码**；核心机制以 how-it-works/assurance-case 等作者文档 + 文件/模块/test 名存在性交叉印证 | 机制细节（如 Stream 状态快照具体格式）以文档为准；不排除文档与实现漂移 | 若 Tuckvyn 采纳 in-place 思路，必须先做独立 spike 验证（与本项目设计 PoC 流程合并）；A 不做实现 |
| U4 | **GitHub API license 显示 Apache-2.0 与仓库 LICENSE-MIT/APACHE/UNRAR 的口径差异**已查明（多许可文件+例外），但未查 GitHub 具体识别算法 | 低 | 文档一律以 LICENSE 文件 + Cargo.toml 为准，说明 API 字段口径 |
| U5 | **用户评价/采用率**：无第三方评测、无评分聚合、无安装量；stars/contributors 只是社区指标 | 不能引用为「用户满意度高/市场验证」 | 如需要，第二轮 B 或评审员补第三方评论/趋势；当前标 C/未验证 |
| U6 | **「约 2 个月 9 条公告」是否已穷尽**：取自 security-triage.md 的「已发布」表 + advisories 页；未排除未公开/未发布公告 | 风险数量口径为「已发布」；不代表全部发现 | 文中已写「已发布公告」；若评审要，可抓 advisories API 复核（9 条与文件一致） |
| U7 | **Tuckvyn 设计以 v1 定稿 `b3d740b` 为准**；架构师 v2（06/07/08 等，双模式/功能/路线图/AI 估算）在并行编写，本文件未参考 | §6/§9 的对比可能随 v2 更新 | 交叉评审（task-16）时若 v2 已出，A 按 v2 调整意见并修订本文件（v1.1） |
| U8 | **HatchZip 的 Windows 未签名实际 SmartScreen 体验、Android 测试版、Quick Look/Explorer 预览扩展、macOS Quick Actions 实际行为**未实测；官网的「$」价格/赞助细节未逐页核对（只有免费/sponsor 链接） | 仅影响体验细节与商业模式描述精度 | 低优先；不影响结论 |
| U9 | **hatchzip.dev/zh 中文页**是否与英文页同步（抓取较早，未逐字比对）；语言列表以 README 的 10 种为准 | 低 | 若需要，下一轮抓取复核 |
| U10 | **benchmark 数据点的版本对应**：benchmarks.md 记录含不同构建/修复（b72140fd/0.1.14 等，作者自注「#738 后未重测」「#662 未重测」）；本文件引用区间值而非点值 | 数字为近似区间，不保证 0.2.1 复现 | 引用时标 B 级/未复现 |

---

## 13. 修订记录

| 版本 | 日期 | 修改内容 | 作者 |
|---|---|---|---|
| v1（本轮独立交付，2026-12-31） | 2026-12-31 | 首次交付：HatchZip 概览/元数据/规模、功能矩阵（格式、工作流、定价）、技术机制（tail/journal/folders、从尾截断、hole punch、崩溃安全、空间语义、pack/convert/edit）、许可与安全记录（9 公告）、更新节奏与路线图、与 Tuckvyn v1 对比、机会点 O6–O9、低磁盘模式建议（不进入 v1、v1.x/v2.0 opt-in、G1–G12/A1–A12 门槛）、风险清单、证据 E64–E82、未验证项 U1–U10 | 竞品分析员 A（task-13） |
| v1.1（R2 评审修订） | 2026-12-31 | 回应评审员 A-R2-01（P1）：G5/A1 改为设计九步顺序（写 part→fsync file→回读→rename→fsync 上层目录→原子写 journal→fsync journal→截断到批起点→fsync 归档）并补 kill 点；新增 A1b 与 §8.4.1「rename 后、journal 前」崩溃恢复用例（按 run_id/计划清单+CRC 补记 committed，绝不覆盖或静默丢弃已校验输出；recover 三选一）。回应 A-R2-02（P2）：A4 改为过报率阈值由 S-14 标定（设计初值 10%）、不出现负余量。另按设计 03 §3.11/07 §3.6（@55b0ffc）核对：A9 补 XFS/ZFS 与 FAT32/exFAT 口径，§8.1/§9 加版本落点注，新增 §8.6 逐条确认回执（G1–G12/A1–A12；不一致项 D-R2-01 窗口规则待设计定稿、D-R2-08 XFS/ZFS 与 FAT32/exFAT 理由待设计修订） | 竞品分析员 A（R2） |

- 第二轮评审（task-16）之后如有修订，追加在此表并在 `REVISION.md` 记录。

---

*（本文只读竞品公开资料与本地 Tuckvyn 设计文档，未修改产品实现代码或他人文档。）*
