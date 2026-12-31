# 第二轮研究：特色功能需求证据与纯 Rust 编解码生态

> 分析员 B（analyst-b-r2）｜2026-12-31｜分支 `docs/analysis-b`｜任务 task-14（feature-research）
> 配套：第一轮 `competitor-analysis.md` / `evidence.md` / `review-notes.md` 保持有效；本文为第二轮增量，不重复第一轮竞品逐项描述。
> 证据等级：**[A]** 官方文档/帮助/发布记录/仓库元数据/官方 benchmark；**[B]** 社区数量型证据（issue、star、仓库计数；有数量但非代表性样本）；**[C]** 推断或待验证，不作为事实引用。
> 抓取时点：2026-12-31（Asia/Hong_Kong）。原始抓取物在 worktree 的 `research_raw/`（未入版本库）。本文不分析 HatchZip（由分析员 A 负责）。

---

## 1. 执行摘要（结论先行）

1. **"高呼声"与"高使用率"必须分开看。** 有可量化公开证据的高热度项集中在 **深色模式、Windows 11 右键菜单、ZIP 文件名编码/代码页、CLI/静默批处理、便携版**；而 **图片预览、高 DPI、校验和粘贴比对、包内编辑** 在 7-Zip 仓库的公开讨论量很小（0–4 条评论、0 甚至 4 👍），它们主要是 **竞品差异点（Bandizip Pro / BetterZip 付费功能）**，不能自称"用户呼声高"。
2. **"拖出即解压"确有临时文件事实。** 7-Zip 官方 FAQ 明说拖到资源管理器会解到临时目录；WinRAR 的 `Rar$LS*` 临时文件在操作结束后立即删除；Bandizip 的 Fast Drag-and-Drop 以"不经临时目录"为卖点，但明确不与 MSE 同用。这是可验证的技术差异化切口（见 §2.4）。
3. **智能解压已是"标配化"能力**：Bandizip 的 Extract Here (Smart) 与 NanaZip 的 Smart Extraction 均已官方提供 [A]；7-Zip 原生是否已提供未证实（issue #271 已关闭，但 26.07 官方 history 无对应条目）。该功能是 **必须追平项**，不是机会点。
4. **包内编辑与媒体预览是"付费墙"功能**：Bandizip 仅 Pro/Enterprise 提供包内图像预览、编辑仅限 ZIP/ZIPX（写回经 `%temp%\BNZ.xxx` 临时文件）；BetterZip（US$35 买断）提供原地增删改重命名、外部编辑器回写、免解压图像查看。开源免费侧（7-Zip/NanaZip/PeaZip）未见对等的"原地安全写回" [A]。
5. **MCP 处于萌芽期，无主流压缩工具原生支持证据**：GitHub 检索 "7z mcp" 仅 19 个仓库、"winrar mcp" 0、"bandizip mcp" 0 [B]；现有先行者 ZipLark（37★）以"桌面 + CLI + MCP"为卖点但极年轻。**方向有价值、需求未验证**（[C]）。
6. **纯 Rust 编解码生态已覆盖全部主流算法，但"可用"≠"默认可用"**：成熟且性能有公开数据的只有 zlib-rs（≈ 或快于 zlib-ng）、lz4_flex（与 C lz4 1.10 持平或更快）；brotli/lzma-rust2/bzip2 纯 Rust 有实现但 **缺少可引用的对比 benchmark**（待验证）；zstd 纯 Rust 出现两条路线——`zstd` crate 的 `rust-backend`（Trifecta `libzstd-rs-sys` 0.0.1-pre.2，预发布，解码已清完、编码未清完）与独立 `zstd-rs` 0.1.0（大帧压缩慢 1.5–2.3×、解码慢约 1.6×）[A]。**默认方案仍是 zstd C 后端**；纯 Rust 档可作为 opt-in 并逐项过门槛。
7. **DEFLATE 出现新的纯 Rust 竞争者**：`libdeflate_nrp` 0.4.0（纯安全 `#![no_std]` Rust，与 libdeflate 1.26 逐字节一致，MIT，2026-11-17 新发布、5.7k 下载）与 `sirocco` 0.4.3（自述解码比 libdeflate 快 25–95%、比 zlib-rs 快 55–155%，2026-10 新发布、1.85M 下载）。两者都 **太新、未经第三方复现**，只宜作为 Spike 备选，不动摇 zlib-rs 主路径。

---

## 2. 特色功能需求调研（逐项）

### 2.0 总览

| 功能 | 需求/热度信号（数量） | 证据等级 | 竞品现状（要点） | 对 Kestrel 的建议 |
|---|---|---|---|---|
| 深色模式 | 7-Zip 仓库 "dark mode" 命中 8 条；#54 13 评论 17👍、#205 18 评论 10👍、#2 11👍、#73 8👍、#134 5👍 [B] | B | WinRAR 7.30 有 Dark/跟随系统；NanaZip 有；PeaZip 有；Bandizip 有主题色；7-Zip 官方 history 未见 [A/C] | **P0 追平**（低成本、高可见度） |
| Shell 右键菜单（含 Win11） | "context menu" 命中 25 条；#4 Win11 右键 21 评论 19👍 [B] | B | WinRAR/NanaZip/Bandizip 已适配 Win11 菜单 [A]；NanaZip 用 Fluent/Mica | **P0 追平**（Windows 主场景） |
| 包内直接编辑（增删改/重命名） | 7-Zip "modify archive" 14 条但质量低（#202 0 评论）；无强需求信号 [B] | B/C | Bandizip：ZIP/ZIPX 内增删改/重命名/新建文件夹，原文件保留 `.old`；编辑文件走临时文件回写，多编辑器窗口有丢改动风险 [A]。BetterZip：原地 add/delete/rename/edit + 外部编辑回写（$35）[A] | **P1 差异化**：写回器安全（原子写、保留原包、冲突提示）+ 限 ZIP；不做"所有格式可编辑"的承诺 |
| 拖出/拖拽解压临时文件 | "drag temp" 3 条；#34 临时目录可改（3 评论）、#139 设置不生效（0 评论）[B] | B | 7-Zip FAQ：拖到资源管理器会解到临时目录 [A]；WinRAR `Rar$LS*` 操作后立即删除 [A]；Bandizip Fast DnD 无临时目录（不与 MSE 同用）[A] | **P1 特色点**："拖出直写目标（不落临时文件）"仅 Windows 文件管理器拖放协议下可行与否待验证；至少提供临时目录位置/清理策略 |
| 智能解压 | "smart extraction" 2 条；#203 4 评论 2👍；#271 已关闭 [B] | B | Bandizip Extract Here (Smart) 官方 [A]；NanaZip Smart Extraction 官方 [A]；7-Zip 原生未证实 [C] | **P0 追平**（简单规则，用户感知强） |
| 编码检测/代码页 | "encoding" 6 条；#36 26 评论（讨论最热）、#87/#138 少评论；"codepage" 2 条 [B] | B | Bandizip 自动代码页检测（自述启发式，不保证 100%）[A]；7-Zip 有 OEM/ANSI 讨论（#36）[B]；BetterZip 处理 ZIP 编码（第一轮 E53） | **P0 追平**（中文 Windows 刚需，ZIP 名乱码是迁移痛点） |
| 测试/修复/恢复记录 | "checksum"/"smart" 等宽泛查询噪声大；"repair" 仅 1 条（非相关）[B/C] | C | WinRAR：恢复记录+恢复卷(.rev)+Repair 命令 [A]；Bandizip：Pro 修复 ZIP（仅头损坏、输出 `.repair.zip`）[A]；7-Zip：FAQ 给出手工恢复流程（第三方）[A]；NanaZip 未见修复说明 [C] | **P1 分层**：测试（校验）为 P0；恢复记录/修复为 P2 可选项并明示能力边界 |
| 分卷/SFX | "split" 5 条（#78 .001、#307 .001 不支持更新）、"SFX" 8 条（#63 0 评论）[B] | B | Bandizip：分卷 + SFX 命令行开关 `-sfx`（命令行页）[A]；7-Zip：分卷 `.001`、SFX（仅 7z）[A]；WinRAR：分卷+恢复卷+SFX [A] | **P1 分卷**（ZIP/7z 拆分）；SFX **P2 观察**，需求信号弱（#63 0 评论 0👍） |
| 高 DPI | "high dpi" 2 条；#31 4K 菜单图标 1 评论 0👍；"dpi" 1 条 [B] | B/C | 无竞品设高 DPI 为卖点；属现代 UI 基线要求 [C] | **P0 基线**（不是差异化卖点） |
| 便携版 | "portable" 12 条；#173 "Portable version for Windows?" 4👍 0 评论、#91 1 评论 [B] | B | PeaZip 官方"natively portable" [A]；7-Zip 官方提供便携包（.7z 格式）但无安装向导 [A]；WinRAR 可装 U 盘（第一轮） | **P1 低成本差异化**（单文件/绿色版、配置随行） |
| CLI/自动化 | "command line" 32 条；#10 CLI 回显密码 1 评论 6👍、#61 SEARCH 6 评论 3👍、#187 Quiet 0 评论 [B] | B | PeaZip 可把 GUI 任务导出为 CLI 脚本 [A]；Bandizip `bz.exe` 命令集（a/x/t/d/c/cd/rn/l + 批处理 bc/bx/bt + -l/-r/-p/-o/-y/-sfx/-zopfli 等）[A]；BetterZip CLI + AppleScript/Shortcuts [A]；7-Zip/ WinRAR CLI 完备 [A] | **P0 能力基线，P1 差异化**：稳定脚本接口、`--json`、退出码、非交互密码输入（避免回显） |
| MCP（AI 代理接入） | "7z mcp" 19 仓库；"zip mcp server" 171；"archive mcp server" 1168（多为无关）；"winrar mcp" 0、"bandizip mcp" 0 [B] | B/C | 无主流压缩工具原生 MCP 证据；先行者 ZipLark（37★，桌面+CLI+MCP，写需 `--allow-write`）、ZipLens（7★，macOS）、mcp-7zip-server（2★）[B] | **P2 差异化**：先做只读/受控写 MCP，需求待验证（无量化证据） |
| 校验和 | "checksum" 10 条；#282 粘贴期望值比对 0 评论 0👍、#231 release checksum 1 评论 [B] | B/C | 7-Zip：CRC32/SHA-1/SHA-256/SHA-384/SHA-512/SHA3-256/MD5/XXH64/BLAKE2sp、支持 `.sha256` 文件（24.09/24.03/21.04 history）[A]；PeaZip：广泛哈希校验（第一轮）[A]；BetterZip：SHA-256 生成与校验 [A] | **P1**：算法覆盖 + 期望值粘贴比对（后者是 7-Zip 社区缺口，虽热度低） |

### 2.1 图片/媒体预览

- **事实**：Bandizip 的 Image Preview 仅 Pro/Enterprise，可在不解压的情况下预览归档内 JPG/BMP/GIF/PNG/PSD/TIFF/WEBP；官方限制：仅图片类（不支持 DOC/PDF），且不支持固实 7z/RAR [A]（https://www.bandisoft.com/bandizip/help/imagepreview/）。
- **事实**：BetterZip 6 提供包内查看器（图像/漫画）免解压查看与 Quick Look 扩展 [A]（https://betterzip.com/）。
- **需求侧**：7-Zip 仓库仅 3 条相关（#195 "Rightclick preview future" 4 评论 0👍）[B]；需求弱，无法量化"高呼声"。
- **判断 [C]**：预览是"付费差异点"而非"高呼声痛点"。若做，应先做 **图片缩略图/预览（不解压整包）**，并明确仅图片、不支持固实包；媒体（视频/音频）预览成本高、无竞品证据，不建议 v1 承诺。

### 2.2 Shell 右键菜单（含 Windows 11）

- **需求**：#4 "Windows 11 Context menu change" 2024-01-03 起 open，21 评论 19👍；仓库 "context menu" 相关 25 条 [B]（https://github.com/ip7z/7zip/issues/4）。
- **竞品**：WinRAR 7.30 增加 Windows 11 右键菜单支持 [A]（https://www.winrar.com/whatsnew.htm）；NanaZip 以 Win11 右键菜单 + Fluent/Mica + 深色 + 无障碍为卖点 [A]（https://github.com/M2Team/NanaZip）；Bandizip 右键菜单（含 Win11）[A]。
- **判断**：Windows 11 的 IExplorerCommand 菜单是"现代可接受性"门槛；Windows 10 经典菜单仍需保留。**P0 追平**；实现复杂度在于打包/注册与多用户安装（非算法）。

### 2.3 包内直接编辑（增删改/重命名）

- **事实（Bandizip）**：修改归档页支持添加/删除/重命名/新建文件夹，**仅 ZIP**、不支持分卷 ZIP；修改时原文件保留为 `.old`（回收站）；编辑文件走"解到 `%temp%\BNZ.xxx` → 外部编辑器 → 保存时写回"，且多个编辑器窗口可能丢改动 [A]（https://www.bandisoft.com/bandizip/help/modifyarchive/ 、https://www.bandisoft.com/bandizip/help/editfile/）。
- **事实（BetterZip）**：原地 add/delete/rename/edit；外部编辑回写；AES-256 + 密码管理器/生成器；US$35 买断、30 天全功能试用 [A]（https://betterzip.com/）。
- **需求侧**：7-Zip 仓库 "modify archive" 14 条但质量为低；#202（Word 文件更新未被检测到）0 评论 [B]。无"高呼声"量化证据。
- **判断 [C]**：安全写回（临时文件 + 原子替换 + 失败回滚 + 保留原包）是可与 Bandizip 拉开差距的点，且与第一轮"安全默认"定位一致；但 **只承诺 ZIP（可加 7z 待验证）**，不宣称"任意格式可编辑"。**P1 差异化**，非 P0。

### 2.4 拖出/拖拽解压是否产生临时文件

- **事实（7-Zip FAQ）**：从 7-Zip 文件管理器把文件拖到资源管理器会先解到临时目录再移动，原因是 Explorer 需要磁盘上的真实文件；官方建议绕过方式：用右键解压命令，或拖到另一个 7-Zip 窗口/支持虚拟文件的位置 [A]（https://www.7-zip.org/faq.html）。
- **事实（WinRAR）**：通过右键菜单解压/测试多个归档时生成的 `Rar$LS*` 临时文件在操作结束后**立即删除** [A]（https://www.winrar.com/whatsnew.htm）。
- **事实（Bandizip）**：Fast Drag-and-Drop 宣称直接解到目标、不生成临时目录；限制：不与 Microsoft Defender SmartScreen/Windows Sandbox 同用 [A]（https://www.bandisoft.com/bandizip/help/fastdraganddrop/）。
- **需求侧**：#34 "Change temp floder"（3 评论）、#139 工作目录设置对拖拽解压不生效（0 评论）；合计 3 条 [B]。
- **判断 [C]**：临时文件是真实技术事实，但"用户不满"的量级未量化。可作为 **P1 特色体验**：①显示/可配置临时目录与自动清理；②在拖放目标为本地磁盘时评估"直写目标"（若 Windows 拖放数据对象要求文件路径，可先写入目标目录再返回，避免 `%TEMP%`）；③大文件拖出需磁盘空间估算与进度。是否可完全避免临时文件须 Spike 验证。

### 2.5 智能解压

- **事实（Bandizip Extract Here (Smart) 规则）**：单文件 → 解到当前目录；全部内容在单一文件夹 → 解到当前目录（或该文件夹）；其余 → 解到以归档名命名的文件夹；重名用 `(2)`、`(3)` 后缀 [A]（https://www.bandisoft.com/bandizip/help/extracthere/）。
- **事实（NanaZip）**：Smart Extraction 官方可选（并可配置为打开时触发）[A]（https://github.com/M2Team/NanaZip）。
- **需求侧**：#203 "Add Bandizip-like Smart Extraction" open 4 评论 2👍；#271 "New Smart Extract context menu command and -sps switch" 已关闭（2026-11-03，2 评论）；7-Zip 26.07 history 未见 smart extract 条目 [B/C]。
- **判断**：**P0 追平**。规则实现简单、用户感知直接，应默认提供并可切换到"经典解压"。

### 2.6 编码检测

- **需求**：#36 "Select OEM/ANSI code page according to system locale setting" open 2024-06-07，26 评论、1👍——7-Zip 仓库中讨论最热的特色项之一；#87 "UTF-8 encoding password for zip"（2 评论）、#138 目录名编码 GUI 选项 [B]（https://github.com/ip7z/7zip/issues/36）。
- **竞品**：Bandizip 自动代码页检测（官方自述为启发式、不保证 100%；并提供手动选择）[A]（https://www.bandisoft.com/bandizip/help/codepage/）；BetterZip 处理 ZIP 编码（第一轮 E53）。
- **判断**：中文 Windows 生成的 ZIP（GBK/CP936）文件名乱码是最常见的"迁移即放弃"触点之一。**P0 追平**：自动检测（UTF-8 标志优先 → CP437/CP936/Shift_JIS 等启发式）＋手动覆盖＋会话内记忆；需自建语料测试集（待验证：检测准确率）。

### 2.7 测试/修复/恢复记录

- **事实**：
  - WinRAR 7.30：恢复记录（可调）、恢复卷（`.rev`）、Repair 命令 [A]（https://www.winrar.com/whatsnew.htm）。
  - Bandizip：修复仅 Pro/Enterprise、仅 ZIP、仅头部损坏可修，输出 `.repair.zip`，**不能修复数据区损坏** [A]（https://www.bandisoft.com/bandizip/help/repair/）。
  - 7-Zip FAQ：损坏 7z 的恢复为手工流程（提到第三方 `7zrecover` 思路），非一键 [A]（https://www.7-zip.org/faq.html）。
  - NanaZip/PeaZip 未见修复说明 [C]。
- **需求侧**：7-Zip 仓库无实质集中需求（"repair" 命中 1 条且不相关）[B]；属低频高价值场景。
- **判断**：**"测试（校验）"P0**；"修复 ZIP 头"可作为 P2 明确边界的可选功能（必须照抄 Bandizip 的免责声明语义）；"恢复记录/恢复卷"只与 RAR/7-Zip 创建相关，成本高，**不列入 v1** [C]。

### 2.8 分卷/SFX

- **事实**：7-Zip 支持分卷 `.001` 与 SFX（仅 7z）；FAQ/社区 #78 分卷仅一卷也带 `.001` 扩展、#307 对 `.001` 分卷执行 u/a/d/rn 报 `E_NOTIMPL` [A/B]；Bandizip 命令行 `-sfx`、`-v`（分卷）[A]（https://www.bandisoft.com/bandizip/help/cli/）；WinRAR 分卷 + 恢复卷 + SFX [A]。
- **需求侧**：SFX 讨论少（#63 SFX Options dialog 0 评论 0👍）；分卷多为实现缺陷报错而非新增需求 [B]。
- **判断**：**分卷读写 P1**（大文件分发刚需、与第一轮"分卷"矩阵一致）；**SFX P2 观察**；不做恢复卷。

### 2.9 深色/高 DPI/便携

- **深色**：WinRAR 7.30 增加 "Color mode: Dark / follow Windows" [A]；NanaZip/PeaZip 主题/深色 [A]；Bandizip 主题色可改 [A]。7-Zip 仓库 "dark mode" 8 条、头部 issue 17👍/10👍/11👍 合计 54+ 赞 [B]（https://github.com/ip7z/7zip/issues/54 等）。→ **P0 追平**，且是 Windows 社区最响的声音之一。
- **高 DPI**：仅 #31（4K 菜单图标，1 评论 0👍）[B]；属基线质量，**P0 基线**，不作为卖点。
- **便携**：#173 "Portable version for Windows?" 4👍、#91 1 评论（7-Zip 官方发布的是 `.7z` 便携包而非 exe）[B]；PeaZip 官方 natively portable [A]；WinRAR 可装 U 盘（第一轮）[A]。→ **P1 低成本差异化**：绿色版/单文件、配置随行、不写系统目录（哈希值与注册表可验证）。

### 2.10 CLI/自动化

- **事实**：PeaZip 可将 GUI 任务导出为 CLI 脚本（第一轮 E14）[A]；Bandizip CLI 命令集（`a/x/t/d/c/cd/rn/l`、批处理 `bc/bx/bt`、开关 `-l/-r/-aoa/-aos/-aou/-sfx/-zopfli/-p/-o/-storeroot/-y/-ex/-root`）[A]（https://www.bandisoft.com/bandizip/help/cli/）；BetterZip 提供 CLI/AppleScript/Shortcuts [A]；7-Zip/WinRAR 命令行完备 [A]。
- **需求侧**：7-Zip 仓库 "command line" 32 条；#10 CLI 回显密码提示（1 评论 6👍）、#61 SEARCH（6 评论 3👍）、#187 Quiet 选项 [B]。
- **判断**：**CLI 是能力基线而非差异点**；可行差异化在 **脚本友好**：稳定退出码、`--json`、`--quiet`、密码从环境变量/文件读取而非命令行明文（安全与自动化双重收益）、可复现的批处理脚本（对齐 PeaZip 的"GUI 任务导出 CLI"思路）。**P0 基线 + P1 差异化**。

### 2.11 MCP（AI 代理接入）

- **事实（社区，2026-12-31 GitHub 仓库搜索）**：`"7z mcp" in:name,description` 19 个仓库，代表：ZipLark（37★，桌面+CLI+MCP，写操作需 `--allow-write`）、ZipLens（7★，macOS 本地 MCP）、mcp-7zip-server（2★，双引擎 7-Zip）；`"zip mcp server"` 171 个（多为文档/健康数据等无关）；`"winrar mcp"` 0、`"bandizip mcp"` 0；`"archive mcp server"` 1168 个但头部均为下载器/文件检索等无关项目 [B]。
- **判断 [C]**：无主流商业压缩工具原生 MCP 的证据，需求无法用一手数据量化；先行者证明"可行"，不证明"有人用"。若做：**只读工具优先**（列包、搜索、读单文件、校验），写操作显式开关 + 与 CLI 相同权限模型；协议层复用 CLI 核心。**P2 差异化**，并标记为待用户研究验证。

### 2.12 校验和

- **事实**：7-Zip 24.09 增加 SHA-512/SHA-384/SHA3-256/MD5，24.03 上下文菜单显示 XXH64/BLAKE2sp，21.04 支持 `.sha256` 文件 [A]（https://www.7-zip.org/history.txt）；PeaZip 广泛哈希校验（第一轮 E14）[A]；BetterZip 可生成并校验 SHA-256 [A]。
- **需求侧**：#282 "paste expected checksum into CRC SHA" 0 评论 0👍（2026-11-18）、#231 release checksum 1 评论 [B]。算法覆盖已普遍，"期望值比对"反而没人提——需求信号弱。
- **判断**：**P1**：算法覆盖（CRC32/CRC64/SHA-1/256/512/BLAKE2/XXH64 视成本）＋"粘贴期望值比对"作为小成本差异点；不宣称高需求。

---

## 3. 采用度/评价代理指标（仅作背景，不作因果）

**GitHub 仓库元数据（GitHub API，2026-12-31 快照）[A/B]**

| 仓库 | 语言/许可（API） | Stars | Forks | 最近 push | 备注 |
|---|---|---:|---:|---|---|
| M2Team/NanaZip | 7-Zip 衍生，API 未识别 SPDX（NOASSERTION） | 17,237 | 462 | 2026-12-19 | 现代 Windows 体验参照物 |
| peazip/PeaZip | LGPL-3.0 | 8,392 | 439 | 2026-12-23 | 跨平台、便携、CLI 导出 |
| mcmilk/7-Zip-zstd | 7-Zip 衍生（NOASSERTION） | 7,708 | 436 | 2026-12-30 | 额外算法需求旁证 |
| ip7z/7zip | 官方仓库（API 无 SPDX） | 4,963 | 568 | 2026-12-30 | issue 需求证据来源 |
| zhitongblog/ziplark | MIT（第一轮 E12） | 37 | 1 | — | 桌面+CLI+MCP 先行者 |
| Astral-Yang/ziplyn | MIT（第一轮 E13） | 128 | 6 | — | Rust+CPUI 样本（年轻）[第一轮] |

> 解读限制：stars 是"关注度"不是"使用率"；NanaZip 17k★ 说明"7-Zip 现代 UI/新格式"有显著关注，但不能推出其用户规模或付费意愿。应用商店综合评分本轮未取得可比数据（Apple iTunes Search API 对 Keka/BetterZip/The Unarchiver 返回 `averageUserRating=0, userRatingCount=0`，未区分区域；Keka 美国区价格 US$6.49、版本 1.6.8/2026-09-24 见 `it_[keka].json`）→ 评分类结论标"待验证"。

**MCP 生态计数（GitHub 仓库搜索，2026-12-31）[B]**：`7z mcp` 19；`zip mcp server` 171；`archive mcp server` 1168（噪声为主）；`winrar mcp` 0；`bandizip mcp` 0。原始：`research_raw/gh_mcp_search.json`。

**7-Zip issue 捕获方式**：GitHub Search API `repo:ip7z/7zip <keyword> in:title,body`，`sort=reactions`，记录 title/state/created_at/comments/reactions；原始 `research_raw/gh_issues.json`。仅代表该仓库公开讨论，不覆盖普通用户；"缺量化即标推断/待验证"。

---

## 4. 纯 Rust 编解码生态现状（2026-12-31 快照）

> 版本/许可/下载量来自 crates.io API 与解包后的 `Cargo.toml`（`research_raw/crates_raw.json`、`research_raw/x-*`）；benchmark 只引用**实现方自述或官方 dashboard**，并注明测试条件与是否独立复现。下载量为累计值、`recent` 为 crates.io 近 90 天下载。

### 4.1 总表

| crate | 最新版（更新日） | 许可 | 累计下载 | 纯 Rust 程度 | 维护信号 | 相对 C 参考实现 benchmark | 判断 |
|---|---|---|---|---:|---|---|---|
| `flate2` | 1.2.0（2026-12-27） | MIT OR Apache-2.0 | 1.05B | 默认 `miniz_oxide` 纯 Rust；可选 `zlib-rs`（纯 Rust）、`zlib`/`zlib-ng`（C） | rust-lang 官方仓库，活跃 | 随后端；默认 miniz_oxide 中等速度 | DEFLATE 入口库，**选 zlib-rs 后端** |
| `zlib-rs` / `libz-rs-sys` | 0.6.10（2026-12-15） | Zlib | 393M / 64M | 纯 Rust（含少量 SIMD unsafe）[C] | Trifecta 基金会，活跃 | 官方 benchmark dashboard（zlib-rs 0.6.8，Ryzen 9 9900X，2025-01 数据，266 次运行）：vs zlib-ng-gcc **压缩 cycles 比 0.88–1.05、解压 0.92–1.00**（≤1 为 zlib-rs 更快）[A]；flate2 README 称"整体最快，zlib-ng 个别场景略快"[A] | **DEFLATE 默认后端（强烈推荐）** |
| `zopfli` | 0.8.4（2026-10-11） | Apache-2.0 | 212M | 纯 Rust 移植 | 活跃 | 慢但压缩率最高（ZIP 的 deflate 默认含它） | 最高压缩率模式 |
| `miniz_oxide` | 0.9.1（2026-03-13） | MIT OR Zlib OR Apache-2.0 | 1.38B | 纯 Rust | 稳定维护 | 中等 | flate2 默认（兼容性优先） |
| `libdeflater` | 1.27.1（2026-12-12） | Apache-2.0 | 6.2M | **C 绑定**（libdeflate） | 活跃 | libdeflate 1.27.1，DEFLATE 速度标杆 | 仅作 C 备选，不用于纯 Rust 档 |
| `libdeflate_nrp` | 0.4.0（2026-11-30） | MIT | 5,735（2026-11-17 新建） | **纯安全 `#![no_std]` Rust，零依赖，`forbid(unsafe_code)`**；与 libdeflate 1.26 逐字节一致（level 0、2–9），level 10–12 近最优 | 极新（约 6 周） | 自述无对比 C 数值；文档示例（Xeon 2.1GHz，合成数据）：text-like L2 压缩 71 MB/s、解压 301 MB/s；L6 35/406 MB/s | **Spike 备选**；太新、MSRV 1.100，需复测 |
| `sirocco` | 0.4.3（2026-12-27） | MIT OR Apache-2.0 | 1.85M（2026-10-17 新建） | 纯 Rust，`no_std`；编码器全安全，解码器仅 CPU 特性分发处 unsafe | 极新（约 2.5 个月） | 自述（Apple M4，Silesia，对比 zlib 1.3.2/zlib-rs 0.6/libdeflate 1.26）：压缩同 level 约 zlib 大小，速度 **2.3–6.4× zlib**（L1 477 MB/s）；解压比 libdeflate **快 25–95%**、比 zlib-rs **快 55–155%** | **Spike 备选**；性能声明若复现则极具吸引力，但须第三方复测 |
| `zflate` | 1.2.0（2026-12-23） | MIT | 2,442（2026-11-07 新建） | 纯 Rust（源自 libdeflate 的 MIT 衍生），聚焦 BGZF | 极新 | 自述在 BAM 上比 libdeflate 1.27.1 快 1.13–1.18×（解压）/2.2–2.8×（压缩 L1），Intel AVX2 | 仅 BGZF 场景观察 |
| `streaming-libdeflate-rs` | 0.3.3（2026-12-08） | MIT OR Apache-2.0 | 12,172（2022-11-09 创建） | 纯 Rust 重写（libdeflate），**仅解压流式** | 低活跃 | 无公开 benchmark | 观察 |
| `zstd` | 0.14.6（2026-12-22） | BSD-3-Clause | 582M | **默认 C**（zstd-sys 2.2.1+zstd.1.6.0）；`rust-backend` 特性 → `zstd-safe/rust-backend` → `zstd-sys/rust-backend` → **`dep:libzstd-rs-sys`**（本次核实） | gyscos，活跃 | 生产级 C 性能 | **Zstd 默认（C 后端）** |
| `libzstd-rs-sys` | 0.0.1-prerelease.2（2026-06-01） | BSD-3-Clause（**crates.io + Cargo.toml 双证已核，2026-12-31**） | 55,640 | **纯 Rust**（c2rust 翻译自参考实现后清理）；可编译为 C 兼容静态库 | Trifecta 基金会；**预发布**；解码与字典构建已清理，**编码清理未完成、寻求资助** [A] | 官方 dashboard（本文件对 `zstd-metrics-linux-x86.json`，3 对象、每测 3 次，Ryzen 9 9900X，对比 zstd 1.5.7 GCC）：**压缩 cycles 比 0.98–1.01；解压 1.03–1.09**（文件 re2-exhaustive.txt / silesia-small.tar / zip64support.tar，级别 1/3/19）[A]；官方博客（2026-06-01）：默认解码比 C 慢"几个百分点"，启用 `unsafe-performance-experimental` 可追平 C；编码仅建立回归基准 | **纯 Rust 解码候选**；编码不足以作为默认；`zstd` 的 `rust-backend` 目前指向它（预发布风险） |
| `zstd-rs` | 0.1.0（2026-09-28） | MIT OR Apache-2.0 | 72,187（2026-09-28 创建） | **纯 Rust**，`#![no_std]+alloc`、`#![forbid(unsafe_code)]`；压缩+解压、字典、-7..22 级别、无 magic 帧、并行 job API | 独立（Avarok-Cybersecurity），极新 | 自述（Apple M 系列，对比 C zstd 1.5.7，同级）：小帧接近（chat 压缩 4.3 vs 4.2 µs；解压 2.21 vs 2.22 µs）；**大帧压缩慢 1.5–2.3×、解压慢约 1.6×**（file-chunk 73.5 vs 45.7 µs / 4.71 vs 2.80 µs）；level 19 压缩率差距 1–3%；比 ruzstd 压缩快 2.8–7×、解压快 1.6–3× | **纯 Rust 全功能候选**，性能不达 C；可作 `pure-rust` 档的 zstd 编码兜底 |
| `ruzstd` | 0.9.1（2026-10-11） | MIT | 99.6M | 纯 Rust；解压完整，压缩"可用但未达原版速度/压缩率/可配置性" | 活跃维护 | 自述解码比 C 慢：enwik9 约 **3.5×**、较不可压缩的 iso 约 **1.4×**（旧版本自测）；zstd-rs README 指出 ruzstd 0.8 无法解字典帧（0.9.1 未复测）[C] | 仅解压场景轻量备选，性能不达标 |
| `lzma-rust2` | 0.27.0（2026-12-20） | Apache-2.0 | 47.2M | 纯 Rust（fork 自 lzma-rust）；默认 `optimization` 特性使用 unsafe 优化，关闭后 100% 标准 Rust；`no_std` 可关 std | hasenbanck，活跃 | 自带 `benches/comparison.rs`（criterion，对比 `liblzma`），**无公开结果数值** → 待自测 | **LZMA/LZMA2/XZ 最优候选**；性能待 S-gate |
| `xz2` | 0.1.7（2022-06-06） | MIT/Apache-2.0 | 82.3M | **C 绑定**（liblzma） | 2022 年后无更新 | — | 不选（陈旧） |
| `liblzma` / `liblzma-sys` | 0.4.9（2026-10-19）/ 0.4.11（2026-12-12） | MIT OR Apache-2.0 | 34.1M / 34.0M | **C 绑定**（便携网络存档组织，forked from xz2） | 活跃 | — | 仅作 C 备选 |
| `bzip2` | 0.6.1（2025-10-16） | MIT OR Apache-2.0 | 222.6M | 默认 `libbz2-rs-sys`（纯 Rust）；可选 `bzip2-sys`（C） | trifectatechfoundation，活跃 | 默认后端性能自述未量化 | **BZip2 默认** |
| `libbz2-rs-sys` | 0.2.8（2026-12-15） | **bzip2-1.0.6** | 71.0M | 纯 Rust（c2rust 翻译自 libbzip2 后清理），C API 兼容 | 基金会活跃 | README 无 benchmark → 待验证 | BZip2 纯 Rust 后端；随包附 bzip2 许可文本 |
| `bzip2-rs` | 0.1.2（2021-02-16） | MIT/Apache-2.0 | 1.3M | 实际走 C（bzip2-sys） | 陈旧 | — | 不选（命名误导） |
| `brotli` / `brotli-decompressor` | 9.1.6（2026-12-16）/ 6.4.2（2026-12-04） | BSD-3-Clause AND MIT | 403.7M / 419.1M | 纯 Rust（Dropbox rust-brotli，同时导出 C API/CLI） | 活跃 | README 无与 C brotli 的对比数据（9.1.6 优化 Q5–8 搜索与位写入）→ 待验证 | **Brotli 默认候选** |
| `lz4_flex` | 1.0.1（2026-12-27） | MIT | 210.4M | 纯 Rust（block 与 frame） | 活跃 | 自述 vs `lzzzz`（C lz4 1.10.0）：66KB JSON（Zen5）压缩 2979 vs 2722 MiB/s、解压 11422 vs 11175；10MB dickens 547 vs 541 / 5173 vs 5024；ARM Graviton4 1822 vs 1740 / 7563 vs 6222 [A] | **LZ4 最优（持平或更快）** |
| `lz4` | 1.28.1（2025-01-07） | MIT | 97.1M | C 绑定（lz4-sys 1.11.1+lz4-1.10.0） | 维护缓慢 | — | 不选 |
| `sevenz-rust2` | 0.30.0（2026-12-22） | Apache-2.0 | 3.77M | 自述纯 Rust；默认特性 `aes256,bzip2,compress,ppmd,util`（bzip2→bzip2 crate 默认纯 Rust；待 `cargo tree` 验证）；`zstd` 可选 → **C zstd crate**（非 rust-backend）；`brotli/deflate/lz4` 可选；BCJ2 仅解压 | hasenbanck，活跃；MSRV 1.93 | 无公开 benchmark → 待验证 | **7z 最优候选**；纯 Rust 档须关 `zstd` 特性（或评估 rust-backend） |
| `zip` | 9.10.1（2026-12-22） | MIT | 425.3M | 纯 Rust 主逻辑；默认特性（本次核实）：`aes-crypto,bzip2,deflate64,deflate,lzma,ppmd,time,zstd`；`deflate` = zopfli + **flate2/zlib-rs**（纯 Rust）；`lzma/xz`→lzma-rust2；`zstd`=C zstd，`zstd-rs` 特性→`zstd/rust-backend`→libzstd-rs-sys（预发布）；AES 用 RustCrypto | active；RustSec 9 条（第一轮 E30/E32） | — | **ZIP 容器最优**；锁 ≥9.0.5 且显式开 header consistency；见第一轮安全策略 |

### 4.2 分算法要点

**DEFLATE / gzip**
- `flate2` 1.2.0 的后端选择：`miniz_oxide`（默认，纯 Rust，安全）、`zlib-rs`（纯 Rust，最快）、`zlib-ng`/`zlib`（C）。`zip` 9.10.1 的 `deflate` 默认已改为 `flate2/zlib-rs` + `zopfli`，说明 zlib-rs 已进入主流 Rust 压缩栈的默认路径（[A]，`zip Cargo.toml`）。
- 官方数据：`research_raw/zlib-metrics-linux-x86.json`（266 个对象，zlib-rs 0.6.8/rustc 1.100 vs zlib-ng 1.3.x GCC，Ryzen 9 9900X Linux）：压缩 cycles 比 0.88–1.05、解压 0.92–1.00（比值 <1 即 zlib-rs 更快）；即 **与 zlib-ng 同级或更快**，超过 zlib C。自述局限：`flate2` README 承认 zlib-ng 个别场景略快。
- 新挑战者：`libdeflate_nrp` 0.4.0 唯一主张"与 libdeflate 逐字节一致 + 纯安全 no_std Rust"；`sirocco` 0.4.3 主张"比 libdeflate 解压快 25–95%"；二者都在 2026-10/11 才出现，下载基数小、无第三方复现，**只能作为 Spike S-8 的备选，不能作为主路径**。
- 对 7-Zip 兼容性：zip 内的 Deflate64 由 `zip` crate 的 `deflate64` 实现（纯 Rust，默认开启）；7z 的 LZMA/LZMA2 不在 DEFLATE 范畴。

**Zstandard**
- 两条纯 Rust 路线：
  1. **Trifecta `libzstd-rs-sys` 0.0.1-pre.2**（经 `zstd` crate `rust-backend` 特性接入）：解码+字典构建已清理、默认比 C 慢几个百分点、`unsafe-performance-experimental` 可追平；编码清理未完成（官方博客明说"正在寻求编码部分资金"）。官方 dashboard（本文件复核：3 文件 × 级别 1/3/19，n=3）：压缩 0.98–1.01×、解压 1.03–1.09× C 的 cycles。**预发布、0.0.1、2026-06 发布、55k 下载** → 只适合作为"只读/解码"或纯 Rust 档的候选，写路径不宜依赖。
  2. **`zstd-rs` 0.1.0**（Avarok，独立）：功能完整（压缩+解压、字典、级别 -7..22、并行 job API、no_std、forbid unsafe），自述小帧与 C 持平、大帧压缩慢 1.5–2.3×、解压慢约 1.6×；2026-09 发布、72k 下载、单一作者/组织风险高。
- 结论：**默认用 `zstd` 0.14.6（C，BSD-3）**；若产品要求"纯 Rust 档"，优先 `zstd` + `rust-backend`（并锁定 pre-release 版本、做兼容/回归测试）或 `zstd-rs` 0.1.0（性能接受度需产品判断），两者都要过 S-gate；`ruzstd` 0.9.1 只考虑纯解压轻量场景（慢 1.4–3.5×）。

**LZMA / XZ**
- `lzma-rust2` 0.27.0：纯 Rust、Apache-2.0、活跃（fork 自停更的 lzma-rust），默认 `optimization` 特性使用 unsafe 优化、可关闭；支持 no_std。自带 criterion 对比 liblzma 的 bench（`benches/comparison.rs`）但 **无公开数值** → 建议架构 Spike 直接跑该 bench 获取 P50 与吞吐。
- `xz2`（2022 后无更新）与 `liblzma`（C 绑定）不选作主路径。

**BZip2**
- `bzip2` 0.6.1 默认 `libbz2-rs-sys` 0.2.8（纯 Rust，c2rust 翻译自 libbzip2，C API 兼容，可编成共享库）。许可为 **bzip2-1.0.6**（非 MIT/Apache），发布物须随附许可文本。性能自述无数字 → 待验证；`bzip2-rs` 为 C 路径，勿选。

**Brotli**
- `brotli` 9.1.6（编码）+ `brotli-decompressor` 6.4.2（解码），Dropbox 的 rust-brotli，纯 Rust、BSD-3 AND MIT；README 未给与 C brotli 的对比 → 待验证（若 7z 需 Brotli 读写，可评估 `sevenz-rust2` 的 brotli 特性）。

**LZ4**
- `lz4_flex` 1.0.1：纯 Rust、MIT，benchmark（Zen5/Graviton4）与 C lz4 1.10.0 持平或更快 → **可选为主路径**；`lz4` 1.28.1 是 C 绑定，不选。

**7z**
- `sevenz-rust2` 0.30.0：自述纯 Rust 的 7z 压缩/解压（fork 自停更的 sevenz-rust），支持 COPY/LZMA/LZMA2/BROTLI/BZIP2/DEFLATE/PPMD/LZ4/ZSTD 与 BCJ/Delta 过滤器（BCJ2 仅解压）；`zstd` 特性拉 C zstd、其余可选特性映射待 `cargo tree` 核实（第一轮待验证项延续）；无公开性能数据、MSRV 1.93。作为唯一纯 Rust 7z 候选，**须 S-gate：互操作、加密、固实块、性能**。

**ZIP 容器**
- `zip` 9.10.1：默认特性已含 AES（RustCrypto）、bzip2、deflate64、deflate（zlib-rs+zopfli）、lzma、ppmd、zstd（C）；本次核实 `zstd-rs` 特性 = `zstd` + `zstd/rust-backend`（即 libzstd-rs-sys 预发布）。
- 编码：`zip` 容器层另有 `legacy-zip`（默认关）等；文件名编码检测（CP437/CP936/UTF-8 标志）不是 `zip` 自动完成的 → Kestrel 需自带检测与手动覆盖层（§2.6）。
- 安全：第一轮已列 9 条 RustSec（≥9.0.5、显式 header consistency、不调用 `extract()`），本文不重复；本轮无新公告核查。

---

## 5. "每种算法最优方案"候选表（2026-12-31）

| 算法/格式 | 首选（推荐） | 纯 Rust 档（opt-in） | 备选/观察 | 不选 | 门槛/待验证 |
|---|---|---|---|---|---|
| DEFLATE（ZIP 内、raw） | `flate2` 1.2.0 + `zlib-rs` 0.6.10 后端 | 同左（zlib-rs 为纯 Rust） | `libdeflate_nrp` 0.4.0、`sirocco` 0.4.3（Spike 复测）；`libdeflater`（C） | `miniz_oxide` 仅作兼容兜底 | zlib-rs 与 C 的互操作回归；sirocco/nrp 第三方复测 |
| Gzip | `flate2` + `zlib-rs` | 同左 | `zopfli` 0.8.4（最高压缩率，慢） | — | 同上 |
| Zstandard | **`zstd` 0.14.6（默认 C，BSD-3）** | `zstd` + `rust-backend`（libzstd-rs-sys 0.0.1-pre.2，解码）/ `zstd-rs` 0.1.0（全功能，慢 1.5–2.3×）/ `ruzstd` 0.9.1（仅解压，慢 1.4–3.5×） | — | — | 纯 Rust 档过 S-8；libzstd-rs 预发布版本锁定与回归；zstd-rs 性能验收线 |
| LZMA/LZMA2/XZ | `lzma-rust2` 0.27.0（Apache-2.0） | 同左（关闭 `optimization` 即 100% 标准 Rust） | `liblzma` 0.4.9（C） | `xz2`（停更） | 跑 `benches/comparison.rs` 对比 liblzma；7z/XZ 互操作 |
| BZip2 | `bzip2` 0.6.1 + `libbz2-rs-sys` 0.2.8 | 同左（默认即纯 Rust） | `bzip2` + `bzip2-sys`（C，不启用） | `bzip2-rs`（走 C） | 许可文本随包；性能待验证 |
| Brotli | `brotli` 9.1.6 + `brotli-decompressor` 6.4.2 | 同左 | `sevenz-rust2` brotli 特性 | — | 与 C brotli 的性能/互操作自测 |
| LZ4 | `lz4_flex` 1.0.1 | 同左 | — | `lz4` 1.28.1（C 绑定） | 帧格式互操作回归 |
| 7z | `sevenz-rust2` 0.30.0（Apache-2.0） | 同左，但须关闭 `zstd` 特性或评估 `zstd` rust-backend | — | — | `cargo tree` 核实默认特性；互操作/加密/固实/性能 S-gate |
| ZIP 容器 | `zip` 9.10.1（MIT；默认特性） | 同左；zstd 条目需 C 或 `zstd-rs` 特性（预发布） | — | — | 锁 ≥9.0.5；不调用 `extract()`；显式 header consistency；zstd 特性的取舍 |
| TAR | `tar` 0.4.47（第一轮） | 同左 | — | — | — |
| RAR（参考，第一轮结论不变） | opt-in 隔离；默认不启用 | `rars`（须 `default-features=false`，S-10 四门槛） | `unrar`（UnRAR restriction） | — | 法务/成熟度；不开放写入 |

**总体架构建议 [C]**：默认构建保持"**纯 Rust 优先、仅 Zstd 走 C**"；提供 `pure-rust` 特性档：Zstd 用 `zstd` 的 `rust-backend`（解码）+ `zstd-rs` 0.1.0（编码）或接受 `zstd-rs` 单库，并明确其性能代价；DEFLATE 如需极致速度，可在 `pure-rust` 档用 `sirocco`/`libdeflate_nrp` 做可选后端（需 S-gate）。此建议需架构师在 06/07/08 中确认是否与 G4 门槛一致。

---

## 6. 风险清单（需求与生态侧）

| 编号 | 风险 | 证据 | 影响 | 缓解 |
|---|---|---|---|---|
| R2-B1 | 把"竞品有"误当"用户要"：预览/编辑/校验和粘贴/高 DPI 的公开需求信号很弱（0–4 评论） | §2.1/2.3/2.9/2.12 [B] | 排期被低价值功能占用，或对外宣称"高呼声"失实 | 对外材料按 §2.0 的等级表述；P2 项先做用户访谈/小流量 |
| R2-B2 | 纯 Rust zstd 路线不成熟：`rust-backend` 指向 0.0.1-pre.2；`zstd-rs` 0.1.0 大帧慢 1.5–2.3×；`ruzstd` 慢 1.4–3.5× | §4.1/4.2 [A] | 性能回退、预发布 API 破坏、缺少编码能力 | 默认 C zstd；纯 Rust 档为 opt-in + 版本锁定 + 性能基线；S-8 验收 |
| R2-B3 | 新 DEFLATE 纯 Rust 实现（sirocco 0.4.3、libdeflate_nrp 0.4.0、zflate 1.2.0）均 < 3 个月、样本小、声明未经第三方复现 | §4.2 [A] | 采用后出现正确性/性能问题 | 只做 Spike 备选；先跑差分/模糊测试与第三方基准再考虑 |
| R2-B4 | `libbz2-rs-sys` 的 bzip2-1.0.6 许可与 `brotli` 的 BSD-3 AND MIT 混排、`zlib-rs` 的 Zlib 许可需在发布物中随附声明 | §4.1 [A] | 合规瑕疵 | cargo-about/cargo-deny 生成清单；保留原始版权声明 |
| R2-B5 | "拖出不落临时文件"依赖 Windows 拖放协议，若不可行会造成对外承诺落空 | §2.4 [C] | 特性无法交付 | 先 Spike；退化为"可配置临时目录 + 自动清理 + 进度提示"表述 |
| R2-B6 | 智能解压/深色/Win11 菜单已是标配，若不做会被视为"缺基本功" | §2.0/2.2/2.5/2.9 [A/B] | 迁移阻力 | 列为 P0 基线，不计入差异化承诺 |
| R2-B7 | MCP 需求无量化证据，先行者 ZipLark 等极年轻 | §2.11 [B/C] | 投入后无使用 | 只读受限 MCP、P2、可裁剪；不写入核心卖点 |
| R2-B8 | `zip`/`sevenz-rust2` 安全与互操作风险延续第一轮（9 条 RustSec、默认特性含 C zstd、MSRV 1.93） | 第一轮 E30/E32/E37；本轮 Cargo.toml 复核 | 解析器漏洞/供应链 | 锁定版本；`zstd` 特性取舍显式化；`cargo deny`/SBOM；S-gate |
| R2-B9 | GitHub issue 数量不代表普通用户；App Store 评分本轮未取得 | §3 | 结论外推过度 | 标注证据等级并列入待验证项 |

---

## 7. 待验证项（本轮新增）

1. 7-Zip #271「Smart Extract -sps」关闭原因与是否已在 26.0x 实现（官方 history 未见）→ 查 26.00–26.07 release notes/二进制帮助。
2. 7-Zip 26.07 是否已有深色模式/预览（官方 history 未见；社区 #54 等仍 open）→ 实机验证。
3. 拖放直写目标（不经 `%TEMP%`）在 Windows 11 Explorer 下的可行性 → Spike。
4. 各竞品应用商店评分（Keka/BetterZip/The Unarchiver/BreeZip）→ 本轮 iTunes API 返回 0，需按区域抓 App Store 页面 JSON-LD 或改用第三方聚合（注明样本与日期）。
5. `lzma-rust2` 0.27.0 vs liblzma 的实测吞吐/压缩率（跑其 criterion bench）。
6. `libbz2-rs-sys` 0.2.8 vs libbzip2 C；`brotli` 9.1.6 vs C brotli 的实测差距。
7. `sevenz-rust2` 0.30.0 的 `cargo tree` 默认特性映射与 7-Zip/Bandizip 互操作、7z AES/加密头/固实/分卷/恢复记录覆盖度。
8. `zstd-rs` 0.1.0 的 72k 下载/0.1.0 新发布，Avarok 维护持续性；`libzstd-rs-sys` 预发布后续版本与编码清理时间表（Trifecta 博客称寻求资助）。
9. `sirocco` 0.4.3 / `libdeflate_nrp` 0.4.0 的第三方复现基准（当前只有实现方自述）。
10. 设计 06/07/08 定稿：待通读后在 `REVISION.md` 记录对 Deflate/Zstd 门槛与 G4 的回应（见 §8）。

---

## 8. 证据与抓取物清单（本轮新增编号 B2-）

| 编号 | 内容 | 链接 | 等级 |
|---|---|---|---|
| B2-01 | 7-Zip FAQ（拖出临时文件、恢复手工流程） | https://www.7-zip.org/faq.html | A |
| B2-02 | 7-Zip history（26.07；哈希/临时文件清理等） | https://www.7-zip.org/history.txt | A |
| B2-03 | 7-Zip 官网/下载页 | https://www.7-zip.org/ | A |
| B2-04 | Bandizip 主页/下载（8.03、功能列表） | https://www.bandisoft.com/bandizip/ | A |
| B2-05 | Bandizip 图像预览（Pro 专享、格式与限制） | https://www.bandisoft.com/bandizip/help/imagepreview/ | A |
| B2-06 | Bandizip Fast Drag-and-Drop（无临时目录、限制） | https://www.bandisoft.com/bandizip/help/fastdraganddrop/ | A |
| B2-07 | Bandizip 修改归档（ZIP 增删改重命名、.old） | https://www.bandisoft.com/bandizip/help/modifyarchive/ | A |
| B2-08 | Bandizip 编辑归档内文件（`%temp%\BNZ.xxx` 回写） | https://www.bandisoft.com/bandizip/help/editfile/ | A |
| B2-09 | Bandizip Extract Here (Smart) 规则 | https://www.bandisoft.com/bandizip/help/extracthere/ | A |
| B2-10 | Bandizip 代码页自动检测 | https://www.bandisoft.com/bandizip/help/codepage/ | A |
| B2-11 | Bandizip 修复归档（Pro、仅 ZIP 头、.repair.zip） | https://www.bandisoft.com/bandizip/help/repair/ | A |
| B2-12 | Bandizip CLI 命令/开关 | https://www.bandisoft.com/bandizip/help/cli/ | A |
| B2-13 | Bandizip 版本对比/定价（Free/Pro $30/Enterprise） | https://www.bandisoft.com/bandizip/help/edition/ | A |
| B2-14 | Bandizip 并行解压（2–6×，ZIP 仅）+ 高速归档 | https://www.bandisoft.com/bandizip/help/parallel/ ・ https://www.bandisoft.com/bandizip/help/fastarch/ | A |
| B2-15 | Bandizip 主题色 | https://www.bandisoft.com/bandizip/help/themetext/ | A |
| B2-16 | WinRAR What's new（7.30；深色、Win11 菜单、恢复记录/卷、Rar$LS*） | https://www.winrar.com/whatsnew.htm | A |
| B2-17 | WinRAR 功能/官网（含官方用户量自述） | https://www.winrar.com/ | A |
| B2-18 | NanaZip 仓库（Win11 菜单、Fluent/Mica/深色、Smart Extraction、额外编解码器） | https://github.com/M2Team/NanaZip | A |
| B2-19 | PeaZip 主页（LGPLv3、便携、CLI 导出、200+ 格式） | https://peazip.github.io/ | A |
| B2-20 | Keka 官网与更新记录（v1.6.8；7ZZ 26.03/XZ 5.8.4/UNRAR 7.23 等） | https://www.keka.io/ ・ https://www.keka.io/en/changelog/ | A |
| B2-21 | BetterZip 官网（$35、原地编辑、外部编辑回写、包内查看器、Quick Look、哈希） | https://betterzip.com/ | A |
| B2-22 | 7-Zip GitHub issues 集（#54/#205/#2/#73/#134 深色；#4 右键；#195 预览；#36 编码；#203/#271 智能解压；#34/#139 临时目录；#173 便携；#31 高 DPI；#282 校验和粘贴；#202 包内更新；#63 SFX；#78/#307 分卷；#10/#61/#187 CLI） | https://github.com/ip7z/7zip/issues/54 等 | B |
| B2-23 | GitHub 仓库元数据（NanaZip 17,237★/PeaZip 8,392★/ip7z 4,963★/7-Zip-zstd 7,708★；原始 `research_raw/gh_repos_r2.json`） | https://api.github.com/repos/M2Team/NanaZip 等 | A/B |
| B2-24 | MCP 仓库搜索计数（`7z mcp` 19；`zip mcp server` 171；`winrar mcp` 0；`bandizip mcp` 0；原始 `research_raw/gh_mcp_search.json`） | https://api.github.com/search/repositories?q=7z+mcp+in:name,description | B |
| B2-25 | crates.io API 快照（flate2/zlib-rs/libdeflater/zstd/zstd-rs/zstd-safe/zstd-sys/lzma-rust2/xz2/liblzma/bzip2/libbz2-rs-sys/brotli/brotli-decompressor/lz4/lz4_flex/ruzstd/sevenz-rust2/zip/zopfli/miniz_oxide 等；原始 `research_raw/crates_raw.json`） | https://crates.io/api/v1/crates/<name> | A |
| B2-26 | 各 crate README/Cargo.toml 解包（`research_raw/x-*`）：zip 9.10.1 默认特性、zstd rust-backend→libzstd-rs-sys、sevenz-rust2 编解码器表、lz4_flex/lzma-rust2/libbz2-rs-sys/brotli 说明 | https://crates.io/crates/<name> 对应仓库 | A |
| B2-27 | Trifecta 博客：Announcing Zstandard in Rust（libzstd-rs-sys 状态、慢几个百分点、unsafe-performance-experimental 追平、编码待清理） | https://trifectatech.org/blog/announcing-zstandard-in-rust/ | A |
| B2-28 | libzstd-rs-sys 官方 benchmark dashboard（对比 zstd 1.5.7；原始 `research_raw/zstd-metrics-linux-x86.json`） | https://trifectatechfoundation.github.io/libzstd-rs-sys-bench/ | A |
| B2-29 | zlib-rs 官方 benchmark dashboard（原始 `research_raw/zlib-metrics-linux-x86.json`） | https://trifectatechfoundation.github.io/zlib-rs-bench/ (见 `research_raw/zlib-rs-bench.html`) | A |
| B2-30 | zstd-rs 0.1.0 README（Apple M 系列 vs C zstd 1.5.7 benchmark；`zstd-rs/zstd-rs-0.1.0/README.md`） | https://github.com/Avarok-Cybersecurity/zstd-rs | A |
| B2-31 | ruzstd 0.9.1 Readme（解码慢 1.4–3.5×自述；压缩未达原版） | https://github.com/KillingSpark/zstd-rs | A |
| B2-32 | libdeflate_nrp 0.4.0 README/performance.md（纯安全 no_std、逐字节一致 libdeflate 1.26、吞吐示例） | https://github.com/nrp-foundry/libdeflate_nrp | A |
| B2-33 | sirocco 0.4.3 README（纯 Rust、no_std、解码快 25–95% vs libdeflate、压缩 2.3–6.4× zlib、benchmark 表） | https://github.com/srijs/sirocco | A |
| B2-34 | zflate 1.2.0 README（BGZF、vs libdeflate 1.27.1 自述） | https://github.com/DylanCosto/zflate | A |
| B2-35 | streaming-libdeflate-rs 0.3.3 README（纯 Rust 重写，仅流式解压） | https://github.com/Guilucand/streaming-libdeflate-rs | A |
| B2-36 | zstd-rs README zstd-rs vs ruzstd 对比、zstd-rs 0.1.0 特性 | 同 B2-30 | A |
| B2-37 | iTunes Search API 结果（Keka US$6.49/1.6.8/2026-09-24；评分字段为 0；`research_raw/it_[keka].json` 等） | https://itunes.apple.com/search?term=keka&entity=macSoftware&country=us | B/C |
| B2-38 | zlib-rs is faster than C（flate2 README 引用） | https://trifectatech.org/blog/zlib-rs-is-faster-than-c/ | A |

---

## 9. 对架构师设计文档的回应

> 对象：`docs/design` branch `docs/design` 2026-12-31 快照的 06-dual-mode.md v2.0 / 07-feature-plan.md v2.0 / 08-ai-delivery-plan.md v2.0。逐条编号（DB-R2-01..18）见 `review-notes-r2.md`。撰写时点为 06/07/08 初稿阶段；若随后有修订，以 `REVISION.md` v3 的回应为准。

### 9.1 版本口径询问（architect-r2，13:28）：**不冲突**
- 07 的"v1.0 不做 in-place；v1/v1.x 先做 O6 空间预算预检；v1.1 仅实验性 PoC（独立 feature 默认关）；GA 门槛 v2.0"与 B 的需求证据**不冲突**：in-place/HatchZip 属 analyst-a 的证据域（B 未覆盖）；B 证据中没有支持更早 GA 的数据，也没有反对该闸门的数据。侧证：Bandizip 修复仅 Pro/企业、仅 ZIP 头损坏（不修数据区）；WinRAR 恢复记录/恢复卷为 RAR 专有；7-Zip 官方对损坏 7z 的恢复指向第三方工具 → 恢复/原地类能力成本高风险高，p1/p2 合理。
- 附条件：07 §0 第 2 条"在 B 的需求证据中均属高使用率/高呼声"不成立（见 9.2 第 1 条），须改；这是证据表述问题，不改变版本排期。

### 9.2 对 07-feature-plan.md 的实质意见
1. **§0/§1 证据表述（P0）**：深色（#54 13 评论 17👍、#205 18/10👍、#2 11👍、#73 8👍、#134 5👍；WinRAR 7.30/NanaZip/PeaZip 已有）、Win11 右键（#4 21 评论 19👍，open 自 2024-01）、智能解压（Bandizip/NanaZip 官方）、编码（#36 26 评论）、CLI（32 条命中）、高 DPI（#31）属**有公开热度/竞品标配**；预览（#195 4 评论 0👍；相关仅 3 条）、包内编辑（"modify archive" 14 条但唯一相关 #202 0 评论）、流式拖出属**竞品付费差异点、公开需求信号弱（推断/待验证）**。07 §0 须改为"标配项 + 差异化项"分开表述；F-09"创建分卷高频"、F-10"读取 SFX 日常"标 [推断]；F-12 MCP 证据"中"降为"低/未验证"。
2. **引用映射（P0）**：07 的 `[B §A-*]`/`analysis-b r2 §A` 不存在——预览 §2.1、右键 §2.2、编辑 §2.3、拖出 §2.4、智能解压 §2.5、编码 §2.6、测试/修复 §2.7、分卷/SFX §2.8、深色/高DPI/便携 §2.9、CLI §2.10、MCP §2.11、校验和 §2.12、总览 §2.0。F-15 密码本/F-17 批量/F-19 搜索差异/F-21 .br 不在本文；F-18 磁盘由 A r2 覆盖。
3. **F-04**：B 只核实 Bandizip（ZIP/ZIPX 增删改/重命名/新建文件夹，分卷 ZIP 不可编辑，原包留 `.old`，外部编辑经 `%temp%\BNZ.xxx` 回写，多窗口可丢改动）与 BetterZip（$35 买断）；7-Zip/WinRAR 请引首轮/官方帮助。7z 包内编辑无直接对标（Bandizip 仅 ZIP 系），应表述为"超出竞品范围的差异化"。
4. **F-02**：Bandizip 图像预览仅 Pro/企业、仅图片格式、不支持固实 7z/RAR；文本/hex 免费。作为 P0 是产品选择（低成本、差异化），B 不反对，但不要写成"高呼声"；固实包预览需先解整块，补预算/耗时说明。
5. **F-05/§3.5**：可补 Bandizip Fast Drag and Drop 官方证据（直接解到目标、不经临时文件夹；不与 MSE/Sandbox 同用）、7-Zip FAQ（拖到 Explorer 经临时目录是其实现选择）、WinRAR `Rar$LS*` 操作后立即删除（B2-11/12/15）。
6. **F-03**：Win11 顶层菜单只在 v1.0；#4 是 7-Zip 最高声量 Shell 议题 → v0.3 用户感知缺口要在风险/发布说明承认，或评估提前 Sparse MSIX（需签名证书）。
7. **F-08/F-09/F-10/F-12/F-15**：~~有限修复放 P1~~ → **更正（B-R2-03，对齐 07 rev2）**：B 的支持证据（修复是 Bandizip 付费点且仅 ZIP 头损坏/不修数据区；WinRAR 恢复记录/恢复卷为 RAR 专有；7-Zip 官方对损坏 7z 的恢复指向第三方工具）与更保守的「测试 P0/v0.3 + 有限修复 ZIP P2/v2.0」**完全相容**，B 不坚持 P1、同意 P2/v2.0；SFX 写不做、7z 分卷写仅评估、MCP 写需门槛——与 B 证据一致；无补充。

### 9.3 对 06-dual-mode.md 的实质意见（生态证据更新）
1. **G1/G2 + C-2（P0，影响路线图）**：新增两候选——`sirocco` 0.4.3（MIT/Apache，2026-10-17 建、1.85M 下载；自述 M4/Silesia 解压比 libdeflate 1.26 快 25–95%、比 zlib-rs 0.6 快 55–155%；L1 压缩 477 MB/s≈2.6×zlib、L9 134 MB/s≈6.4×zlib，同 level 压缩率≈zlib）；`libdeflate_nrp` 0.4.0（MIT，2026-11-17 建、5,735 下载；纯 safe no_std、forbid(unsafe_code)、零依赖；与 libdeflate 1.26 逐字节一致 levels 0,2–9；**MSRV 1.100 与项目 1.93 冲突**）。按 sirocco 自述反推 zlib-rs 解码≈libdeflate 的 51–80% → **G1≥95% 很可能不达标、G2 也悬**。S-COD-1 改用同机 libdeflate 1.27 作参照并复测两候选（都太新，需 fuzz+复现）；C-2 从"可达"改"存疑"；"若 G2 不达标→自研 150–250h"之前先评估这两条便宜路径；HP 若被纯 Rust 反超也应允许用更快者（参照仍用 libdeflate 1.27 防移动靶）。
2. **G3/G4 Zstd（P0）**：Trifecta 官方 dashboard（2026-12-19 快照，libzstd-rs-sys 0.0.1-prerelease.2 vs zstd 1.5.7 gcc，3 文件 re2/silesia/zip64，级别 1/3/19）：**压缩 cycles 比 0.98–1.01、解压 1.03–1.09**（编码内核吞吐≈C）；博客 2026-06-01：编码侧清理未完成、寻求资助、预发布。设计"编码器路线图 2027 Q1"B 未在一手材料核实；"libzstd-rs 2026-05 首发"应为 2026-06-01 公告/预发布。`zstd-rs` 0.1.0（Avarok，2026-09-28，MIT/Apache，forbid unsafe）大帧压缩慢 1.5–2.3×、解码慢约 1.6×（vs zstd 1.5.7）→ 估不达 G4，保留观察；ruzstd 0.9.1 只作兜底（29–71%）。**S-COD-2 直接测 `zstd 0.14.6`+`rust-backend`（=libzstd-rs-sys 0.0.1-prerelease.2；`zip` 9.10.1 的 `zstd-rs` 特性即此路径，`sevenz-rust2` 0.30.0 的 `zstd` 特性是 `dep:zstd`）的编码+解码，参照 zstd 1.6.0（dashboard 是 1.5.7）**；若 G4 达标（编码≥90%+压缩率≤C×1.01，级别 1/3/9）PR 可提前开 `zstd_encode`，R3/R4 与 08 的 v1.2 需随之更新；G3 判定优先用 zstd+rust-backend 而非 ruzstd；C-1 措辞改为"预发布、编码侧清理/API 成熟度未验证，吞吐已≈C"。
3. **§2.3/§4 PR 的 Zip/7z Zstd 接入**：优先让 fork/feature 走 `zstd` crate 的 `rust-backend`（API 与 C zstd 相同、改动最小）；`zip` 9.10.1 默认特性含 `zstd`(C)，PR 必须 `default-features=false` 重选（`deflate`=zopfli+flate2/zlib-rs、`lzma`→lzma-rust2、`bzip2` 默认纯 Rust、`ppmd` 纯 Rust、`deflate64`/`aes-crypto` 纯 Rust）。SPIKE-COD-0 增加验证项。
4. **G10 LZ4**：lz4_flex 1.0.1 对 C lz4 1.10.0（lzzzz 0.3.0；Zen5 66KB JSON 2979 vs 2722 MiB/s 压缩、11422 vs 11175 解压；10MB dickens 547 vs 541 / 5173 vs 5024）持平或更快 → HP 也可直接用 lz4_flex；C 参照应写"lz4 1.10.0（lz4-sys 1.11.1+lz4-1.10.0；crate 版本 1.28.1）"。
5. **G8/G9 Brotli、G5–G7 数值**：B 未独立复核（README 无 bench 数值）→ 标"A 级自述（非本团队复现）"；`lzma-rust2` 0.27.0 有 `benches/comparison.rs`（criterion 对比 liblzma），R0 可直接跑；G11 AES 1.5GB/s 待 S-COD-5。
6. **§7.1 许可**：若采纳 libzstd-rs-sys（BSD-3-Clause，**crates.io 0.0.1-prerelease.2 + Cargo.toml 双证已核，2026-12-31**）/sirocco（MIT OR Apache-2.0，双证已核）/libdeflate_nrp（MIT，双证已核），进 NOTICE/SBOM；预发布依赖 Cargo.lock 钉死并标注版本。

