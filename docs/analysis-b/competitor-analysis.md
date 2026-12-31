# 竞品分析 v2（独立 + 交叉评审后修订）：Rust 跨平台桌面压缩工具（替代 Bandizip 方向）

> 作者：竞品分析员 B（`docs/analysis-b` 分支，worktree `D:\Code\ZIP\.worktrees\analysis-b`）
> 日期：v1 2026-12-29；v2 2026-12-30（Asia/Hong_Kong）　**初稿独立完成，未查看分析员 A 草稿**；v2 按评审员复审意见（`review/r1-re-review-b.md`）、Lead 交叉意见与评审员 crates.io 更正（m00371）修订，不参考 A 的正文结论作为事实依据（仅核对其公开数字并在 `review-notes.md` 提出质疑）。
> 任务：tree `tree-7bd5188818922242` / task-2（v1）；后续 task-7（交叉评审）。相关文件：[evidence.md](./evidence.md)（证据清单与访问日期）、[REVISION.md](./REVISION.md)（修订记录与逐项回应）、[review-notes.md](./review-notes.md)（对 A v2/v3 与设计 v1 的评审意见）。
> 证据标记：**[A]** 官方一手页面/源码/发布记录/API 本轮直接抓取（访问日期见证据表）；**[B]** 单一官方自述/二级来源，未复现；**[C]** 区分社区轶事/推断/未验证。**事实与推断分栏；无法验证写「待验证」。**

---

## 1. 执行摘要与「替代 Bandizip」的可行性判断

### 1.1 一句话结论

**可行，但应是「在核心场景上替代 + 体验差异」，而非逐个功能复刻 Bandizip Pro。** 竞品证据显示：Bandizip 的护城河是 Windows 上的格式广度（解压 40+ 格式、ZIPX、ALZ/EGG 等）与 Pro 增值能力（修复、密码恢复、杀毒、图像预览），以及成熟的壳集成；其明确短板只有 Windows-only、闭源、广告/付费墙（购买页事实 + 版本历史多次安全修复）。本文档与 A 的独立分析共同指向：**Rust 生态已足够支撑 ZIP/TAR/GZIP/BZIP2/XZ/Zstandard/LZ4/7z 核心读写（多数为纯 Rust 实现）；C 绑定可收敛到 zstd（默认）与 opt-in 的 UnRAR/7-Zip C++**；CPUI 的可行佐证是 Ziplyn/ZipLark 等年轻项目（但**样本不能当作成熟度证明**）。真正的障碍是：CPUI 的生产成熟度（100k 行列表、拖放/拖出、IME、三平台打包）、解析器安全、RAR 法律边界与用户迁移意愿（H1）——全部需要 Spike 或用户研究关闭，本轮无法证实。

### 1.2 关键判断（J1–J6）

| ID | 判断 | 证据 | 强度 | 说明 |
|---|---|---|---|---|
| J1 | Bandizip 是「体验标杆 + 闭源商业免费增值」；中文购买页 Pro **¥199**（一次性买断，许可政策为永久许可、单用户最多 5 台 PC），英文购买页 **US$30**，企业版 **¥133/台**（2 台起）；购买页明确「Buy a license to remove the ads in the trial edition」 | E02、E03、E05 官网页面（2026-12-29） | A（页面事实）；中（「用户因广告/付费墙流失」的推断） | 价格与文案为地区/日期快照；A 网页与中文购买页口径差异需并列 |
| J2 | 7-Zip/NanaZip 是「免费无广告 + 强格式/壳集成」，但继承的 UnRAR restriction 与（NanaZip）图标资源的 CC BY-ND 使**不能直接作为代码/品牌底座** | E06/E07（LGPL+unRAR restriction+BSD）；E10/E11（NanaZip 许可为自有 MIT + 7-Zip License + 资源 CC BY-ND 4.0） | A | 使用其代码/图标前需法律评估；作为兼容性对照最稳妥 |
| J3 | ZipLark（zhitongblog/ziplark）是「安全默认 + 包内编辑 + CLI/MCP」的先行者；Ziplyn（Astral-Yang/ziplyn）是「Rust+CPUI+复用 ziplark-core」的可运行样本。两者都年轻、缓存/稳定性证据不足，不能证明 CPUI 生产就绪或工期 | E12/E13/E40/E41：ZipLark 36★/1 fork（2026-12-29 API），2026-06-15 创建，MIT，Tauri 2，CLI+MCP；Ziplyn 128★/6 fork，2026-12-18 创建，v1.1.1（2026-12-26），MIT，CPUI 0.4 | 强（仓库元数据/自述）；弱（成熟度与性能未复现） | 「8 天/10 天」只说明存在可运行产物与生态可组合，**不是工期证据**；ZipLark 官网 0.6.0 与 GitHub v0.7.0 不一致，见 E37 |
| J4 | RAR 写入不进产品范围：理由不是「法律明确禁止独立实现」（WinRAR EULA 只约束其使用者；UnRAR restriction 约束 UnRAR 派生代码），而是成熟度 + 专有算法/商标/法务待评估。`rars` 0.13.6 自述纯 Rust、可读/提取/写/修复（Apache-2.0，2026-05 创建），但**默认特性含 `write`**，默认依赖即编译写入器代码，须 `default-features = false`；未达 S-10 门槛 | E29、E12/E13（ZipLark/Ziplyn 均以 UnRAR 系只读）、E07；`rars` crates.io features 字段（E38，2026-12-30 复核：`default = ["write","parallel","recovery","encryption","cjk-names"]`） | A（UnRAR 文字/features）；中（rars 自述）；推断（产品范围） | 读取候选：`rars`（纯 Rust、Apache-2.0，须关闭 write）或 opt-in `unrar`；均须过兼容/许可/来源/法务四门槛（S-10）；RAR 写入不开放 |
| J5 | Rust 压缩生态可覆盖主流格式的纯 Rust 优先路线：**默认构建中唯一 C 依赖是 zstd（zstd-sys）**；bzip2 默认已是纯 Rust（`libbz2-rs-sys`）；XZ/LZMA 用 `lzma-rust2`；DEFLATE 用 miniz_oxide/zlib-rs；7z 用 `sevenz-rust2` 0.30（默认特性依赖 bzip2/ppmd-rust/lzma-rust2 等；其中 bzip2 默认后端按 crate 映射为纯 Rust——`sevenz-rust2` 实际依赖树待 `cargo tree` 验证；zstd 可选为 C） | E33/E34/E35/E39/E43/E44/E52（crates.io API 2026-12-30）＋评审员更正 m00371 | A（版本/依赖特性）/中（sevenz-rust2 默认 bzip2 依赖树待验证；上游实现稳定性未实测） | `liblzma`/`xz2` 均非本项目主路径：二者均为 C 绑定（liblzma 0.4.9 crates.io 描述「Rust bindings to liblzma … forked from xz2」，features 为 `liblzma-sys/*` → C 库；E35/E53③）；主路径用 `lzma-rust2` |
| J6 | 必须把「解压路径安全」当作一等功能：`zip` crate 2025–2026 有 9 条 RustSec 公告（多条直接针对 `extract()`；0545 影响 AES 条目读取 `by_name_decrypt`，修复 ≥9.0.0；0548 修复 ≥9.0.5 且为**默认关闭的 opt-in** `enforce_header_consistency(true)`；0547 仅 `legacy-zip`）；Bandizip 2025–2026 有多次 CVE/KVE 安全修复 | E30/E32（RustSec，B 2026-12-30 复核 0548/0545 原文）；E03（Bandizip 版本历史 [A]，具体 CVE 编号 A 文档已列，B 未逐条复核） | A（公告存在与数量）/中（Bandizip CVE 编号） | 锁定 `zip >= 9.0.5`（推荐 9.10.1）；不调用 `extract()`；若用 `ZipStreamReader`/`ZipArchive` 必须显式 `enforce_header_consistency(true)`/`validate_header_consistency()`；安全写回器 + 限额 + 拒绝链接（P0 见 §7.2） |

### 1.3 可行性分解（证据→风险→含义）

| 维度 | 现状（证据） | 可行性 | 主要缺口/待验证 |
|---|---|---|---|
| 核心格式（ZIP/7z/TAR/GZ/单流） | ZIP：`zip` 9.10.1 MIT（E31）；7z：`sevenz-rust2` 0.30.0 Apache-2.0（E37）；Rust 流式（E33/E35/E39） | 高（有能力），中（质量未实测） | 互读测试（7-Zip 26.06/Bandizip 8.03/WinRAR 7.30）、AES-256/固实块/加密头、性能基准 |
| 跨平台 UI | CPUI 0.4.3 Apache-2.0、纯 CPU 渲染、Win/macOS/Linux 已验证（团队转述 E36）；Ziplyn 用 CPUI 实现多格式管理器（E13） | 中 | 100k 行列表、拖入/拖出（DragOut prepare 同步）、文件对话框、IME、打包/签名/公证（S-1..S-7、S-13） |
| 免费/无广告/安全默认定位 | Bandizip 购买页去广告文案 E02；7-Zip/PeaZip/NanaZip 免费无广告 E06/E11/E14；ZipLark/Ziplyn 自述安全默认 E12/E13 | 中（差异化存在），弱（迁移意愿 H1） | 用户是否因广告/付费墙迁移未验证（仅轶事） |
| 分发/许可 | 纯 Rust + 宽松许可为主；C 绑定仅 zstd 默认（BSD 系）；RAR 走 `rars` 可避 UnRAR restriction，但成熟度/法务未过 | 中–高 | `rars` S-10；bzip2-1.0.6/BSD 声明随包；图标/名称/商标检索 |
| 商业模式 | 2026-12 快照：Bandizip Pro ¥199/永久 5 台；BreeZip Premium $9.99/年 或 $19.99 买断；WinRAR 40 天试用；WinZip 三档年度订阅（金额未取得）；Keka macOS 付费；7-Zip/PeaZip/NanaZip 免费 | 本阶段不定价 | 定价研究留到 H1 之后 |

### 1.4 结论（边界）

- **可以替代的是**：Windows 上 Bandizip 免费版用户日常的「ZIP/7z/TAR 读写、拖放、右键（P1）、密码（AES-256）、中文文件名、批处理」；并以 **三平台一致 + 安全默认 + 免费无广告** 形成跨平台差异化。
- **不追的是**：Bandizip Pro 的修复/密码恢复/杀毒/图像预览、40+ 长尾格式、ZIPX 写、RAR 写、移动端、企业 DLP。
- **决定成败的不是格式数量**，而是（1）CPUI 三平台体验能否达到日常可用；（2）安全写回器与格式库质量；（3）用户是否真的愿意迁移（H1）。

---

## 2. 竞品逐项分析（事实为主）

> 统一维度：开源/闭源 · 平台 · 维护活跃度 · 核心格式 · 压缩/解压 · 预览 · 右键/壳集成 · 批处理 · 包内编辑 · 密码/加密 · 修复 · 广告/付费模式。引用 E 编号见 `evidence.md`。

### 2.1 Bandizip（Bandisoft，闭源）

- **平台/维护**：Windows 10/11 x64（8.0 起取消 32 位 Windows 支持）；最新版本历史 v8.03（2026-12-20）；2025–2026 多次修复解压/安全漏洞（E03）。**[A]**
- **格式**：创建 ZIP/7Z/ZIPX/TAR/GZ/XZ/BZ2 等；解压 40+ 格式（含 RAR、ISO、ALZ、EGG 等）（E01/E04）**[A]**。
- **压缩/解压**：多核、分卷、智能解压、解压前测试、编码自动检测、MOTW（E04）**[A]**。
- **预览**：包内图像预览（帮助页 E05；购买页将图像/文档预览类功能列为 Pro 增值，具体归属以购买页为准）**[A/B]**。
- **壳集成**：Windows 资源管理器右键菜单、Windows 11 新右键菜单（E05）**[A]**。
- **版本对比（2026-12-30 复核，E53）**：标准版「去除广告 ❌ / 专业版 ✅ / 企业版 ✅」；多核解压最大线程 **标准 16 / 专业 64 / 企业 32**；标准版即可用于商业用途（Commercial purpose ✅）；密码管理器、压缩包图像预览、修复、密码恢复仅 Pro/企业；企业版 ¥133/台、≥2 台、可离线注册。→ 这是免费版的两条硬限制：**广告 + 16 线程**（E53）。
- **批处理**：批量测试、多文件压缩/解压（E04）**[A]**。
- **包内编辑**：帮助页有「在压缩包内直接编辑保存」条目（E05，通用模板页，具体可用性/版本门槛需以实际产品核实）**[B]**。Ziplyn issues 有 Bandizip 相关轶事（E15，[C]），不能外推。
- **加密**：ZIP AES-256 + 文件名加密（E04/E05）**[A]**。
- **修复**：Pro 修复压缩包、密码恢复、杀毒扫描（购买页/帮助页 E02/E04）**[A]**。
- **广告/付费**：免费版含广告（版本对比页「去除广告：标准 ❌ / 专业 ✅ / 企业 ✅」，E53）；购买页「Buy a license to remove the ads in the trial edition」；Pro ¥199（中文页）/US$30（英文页），企业版 ¥133/台（≥2 台）；永久许可、1 人 5 台 PC（E02/E05/E53）**[A]**。

### 2.2 7-Zip（Igor Pavlov，开源）

- **许可**：GNU LGPL；部分代码 LGPL + unRAR restriction（7z.dll 的 RAR 解压）；另有 BSD 3-clause（LZFSE）；license.txt 为唯一权威文本（E07）**[A]**。
- **平台/维护**：Windows GUI 官方；**Linux/macOS 官方仅 console 版本**（x64/x86/arm64/arm 等），无官方桌面 GUI（p7zip 为独立第三方项目）；26.06（2026-11-06）（E06/E53，2026-12-30 复核下载页）**[A]**。
- **格式/能力**：7z/ZIP/TAR/GZ/BZ2/XZ 等创建；解压 RAR、CAB、ISO、WIM、DMG、HFS、NSIS 等大量格式；固实压缩、AES-256 加密（含文件名加密）、分卷、自解压（E06 首页/下载页；具体清单以官方帮助为准）**[A/B]**。
- **预览/壳集成/批处理**：Windows 资源管理器右键、CLI 批处理；包内预览无原生文档预览（本轮未取得官方说明，标待验证）**[C]**。
- **包内编辑**：7z 管理器支持添加/删除/重命名条目（官方 GUI 能力；本次未逐项抓取，[B]）。
- **广告/付费**：免费、开源、无广告（E06）**[A]**。

### 2.3 NanaZip（M2Team，开源；7-Zip 衍生）

- **许可**：项目自有代码 MIT；继承 7-Zip 的 LGPL/unRAR restriction 部分；图标等资源 CC BY-ND 4.0（不可改）——混合许可（E11）**[A]**。
- **平台/维护**：Windows 10 2004+ / Server 2022+；v7.0.1935.0（2026-12-18），7.0 起滚动发布并同步 7-Zip 26.06；~17,201★（2026-12-29 API）（E10/E11/E41）**[A]**。
- **特色**：Windows 11 现代右键菜单（MSIX/Sparse MSIX，7-Zip 衍生中领先）、智能解压、MOTW、策略、只读文件系统支持（E11）**[A]**；文件管理器集成仍在 WIP。
- **格式/能力**：继承 7-Zip 的格式读写能力（E11）**[A]**。
- **预览**：本轮未取得 NanaZip 原生包内预览的官方说明（≠不支持）**[C]**。
- **包内编辑**：继承 7-Zip 管理器（添加/删除/重命名）；本次未逐项核验 **[C]**。
- **加密/修复**：继承 7-Zip AES-256；无修复/密码恢复官方能力说明 **[C]**。
- **付费**：免费无广告；有 Sponsor Edition（赞助版，E11）**[A]**。
- **用户评价（轶事，[C]）**：issues 中「Windows 11 右键菜单重复」（51 评论）、「希望关闭深色模式」（27）、「拖放解压低效」（19）——只作痛点的轶事线索，不是普遍事实（E16）。

### 2.4 ZipLark（zhitongblog/ziplark，开源）

- **许可/架构**：MIT；Rust；Tauri 2 桌面 + CLI（`--json`）+ MCP server（读工具 + 写工具需 `--allow-write`）（E12）**[A]**（README 自述）。
- **平台/维护**：Windows/macOS/Linux；仓库 2026-06-15 创建、2026-12-26 推送；36★/1 fork（2026-12-29）；scoop/brew 分发；GitHub 最新 v0.7.0，官网标 0.6.0（口径不一致，E37/E40）**[A]**。
- **格式**：读 ZIP/RAR/RAR5/7z/tar/ISO/压缩 TAR 变体/ar/deb/ipk/rpm/cpio/xar/xip/cab 等；写 ZIP（AES-256）/7z/tar；`--split .001` 分卷；原地 `add/mv/rm`（E12）**[A/B]**。注意：官网 0.6.0 功能列表仍称 7z 仅解压、ZIP 仅解压、无 add/mv/rm（E37，[B]），说明文档同步滞后。
- **RAR**：README 声明 RAR 解压走官方 UnRAR 库（E12），**受 UnRAR 许可约束（推断，随附许可文本待核）**。
- **预览**：README 未见包内预览说明（待验证）**[C]**。
- **安全**：自述安全默认：不落盘 `extract`、链接拒写、配额/限额、解压报告（E12）**[A/B]**。
- **批处理/壳集成**：CLI 脚本化强（`--json`）、MCP；桌面壳集成能力本轮未取得文档（待验证）**[C]**。
- **密码**：ZIP AES-256 写；7z 加密依据 `sevenz-rust2` 能力（待验证）；密码本未见 **[C]**。
- **修复/广告/付费**：未见修复能力；MIT 免费，接受捐赠（E12）**[A]**。

### 2.5 Ziplyn（Astral-Yang/ziplyn，开源）

- **许可/架构**：MIT；Rust 1.89+；CPUI 0.4 桌面；复用 `ziplark-core`（E13）**[A/B]**（自述）。
- **平台/维护**：Windows/macOS/Linux；仓库 2026-12-18 创建，v1.1.1（2026-12-26）；128★/6 fork（2026-12-29 API）（E13/E41）**[A]**。注意：crates.io 同名 `ziplyn` 是另一个项目（Roblox 模型/工具），不可混淆（E40）**[A]**。
- **格式**：自述 22 种读、13 种创建；RAR 只读经 `unrar_sys`（**UnRAR 许可**）；AES-256（E13）**[B]**。
- **预览/检视**：快速预览、嵌套压缩包下钻、grep、diff、SHA-256/SHA-1/CRC32 清单（E13）**[B]**（README 自述，性能未复现）。
- **壳集成**：Windows 右键（Sparse MSIX + HKCU verbs）、macOS Quick Actions、Linux 脚本；拖出 DragOut；密码本（DPAPI/Keychain/Secret Service + zeroize）；安全默认（Zip Slip/符号链接/ADS/炸弹限制）（E13）**[B]**。
- **批处理**：未取得明确说明（待验证）**[C]**。
- **包内编辑**：README 未见 add/mv/rm（ZipLark 上游有；Ziplyn 是否透出待验证）**[C]**。
- **修复/付费**：未见修复；MIT 免费，接受捐助（E13）**[A]**。
- **用户评价（轶事，[C]）**：issues 有「Bandizip 仅存储压缩的 12.5G 文件无法解压」「分卷自定义大小」「会话密码不应进 swap」「Linux（GNOME Wayland）剪贴板诉求」等（E15）——只作痛点线索，不外推。

### 2.6 PeaZip（Giorgio Tani，开源）

- **许可**：LGPLv3（E14）**[A]**。
- **平台/维护**：Windows/Linux/macOS；11.5.0（2026-12 快照）；~8,376★；仓库 2010-11 创建、2026-12-23 推送（E14/E41）**[A]**。
- **格式**：读 200+；创建 7Z/ARC/Brotli/BZ2/GZ/PEA/TAR/WIM/Zstd/ZIP；RAR 创建需已装 WinRAR；RAR/RAR5 解压内置（7-Zip/p7zip 实现）+ 可选官方 unrar 插件（E14）**[A]**。
- **功能**：双因素；导出 CLI 脚本；便携版；未签名但提供 SHA256；无广告/无数据收集；密码/加密（ZIP/7z）；分卷；文件管理器集成（E14）**[A]**。
- **预览/包内编辑**：内置归档浏览器/字符串/哈希/图片预览类功能（E14 官网自述，具体项未逐项核）**[B]**；ZIP 的 add/mv/rm 类操作有（PeaZip 具备归档编辑能力，本次未逐项核实）**[C]**。
- **修复**：PeaZip 有「Repair archive」工具（ZIP）；本次未在一手页面逐字核，标待验证 **[C]**。
- **付费**：免费无广告，接受捐赠（E14）**[A]**。

### 2.7 WinRAR（win.rar GmbH / RARLAB，闭源）

- **许可**：商业 EULA；40 天试用；单机/多机、家庭/商业许可差异；禁止逆向/克隆/修改；**不得用 RAR/WinRAR/UnRAR 源码或二进制重建 RAR 压缩器**（E18）**[A]**。
- **平台/维护**：WinRAR 7.30 x64/ARM64；RAR for Linux/macOS/FreeBSD/Android 7.30（E19，2026-12-29 下载页快照）**[A]**。
- **格式/能力**：RAR/RAR5 与 ZIP 读写，7z 等多格式解压；分卷、固实、恢复记录/恢复卷、AES-256、自解压；修复（官方能力，本次未逐项抓取，[B]）。
- **壳集成/预览**：Windows 资源管理器集成；包内预览/查看器（官方功能，[B]）。
- **付费**：商业许可（个人/企业）；价格本轮未取得（E20：buy.html 404、shop 为 JS）→ 待验证 **[C]**。

### 2.8 WinZip（Corel，闭源）

- **许可/平台**：商业闭源；Windows / macOS；定价页（E23，2026-12-29）列 Standard/Pro/Ultimate 三档、按年计费、提供免费试用、企业版询价；**金额由脚本动态注入，未取得** → 待验证 **[A/C]**。
- **格式/能力**：ZIP/ZIPX、加密、云存储集成、文件预览、工具集（官网自述；本次仅确认定价页结构，功能细节未逐项抓取）**[B]**。
- **壳集成/批处理**：Windows 资源管理器集成；批处理/命令行（WinZip 官方产品能力，[B]）。
- **广告/付费**：付费订阅制；是否有免费版/广告体验待验证；A 称官网有「WinZip Ad Remover」组件（B 本轮未复核）**[C]**。
- **修复/密码恢复**：WinZip 官方有密码恢复/文件修复类工具（未逐项核，[C]）。

### 2.9 BreeZip（闭源）

- **许可/平台**：闭源；Windows 10/11（Microsoft Store 分发 + 官网 breezip.com）（E21/E22）**[A]**。
- **商业**：免费 + 应用内购买 **Premium**：**US$9.99/年订阅 或 US$19.99 买断**（美国 Store 页，2026-12-30 快照）；Premium 权益列：「Repair Corrupted Archive」「Preview Photos」「Manage Archive Passwords」「Compress Videos & Images」「Office Editor」「Free Up Space」「**No Ads**」「最多 10 台设备」（E21）**[A]**。
- **功能**：解压 RAR/ZIP/7z/ISO/BZIP2/GZIP/TAR/XZ；RAR 转 ZIP；创建归档；密码保护归档（Store 描述，E21）**[A]**。
- **评分/更新**：Microsoft Store **4.7/5（51,649 条）**；页面元数据构建日期 **2026-12-04**（E21，2026-12-30 复抓）**[A]**。逐版本更新日志未取得。
- **预览/加密/修复/壳集成/批处理**：Premium 含照片预览、密码管理、修复、视频/图片压缩、Office 编辑；壳集成/批处理未见官方说明（待验证）**[C]**。
- **推断**：Premium 权益列「No Ads」→ 免费版含广告/推广位（**推断**，非直述）**[C]**。

### 2.10 Keka（aonez，闭源；不由开源许可背书）

- **许可**：GitHub 仓库根目录**无 LICENSE 文件**（E25），官网/App Store 未见开源声明 → **不得称开源**；不可复用代码/图标（[A/C]）。
- **平台/维护**：macOS（v1.6.8，官网 2026-12-29 快照）＋ iOS 版本；GitHub ~7,848★、2026-11-09 推送（E24/E25/E41）**[A]**。
- **格式**：创建/解压 7z/ZIP/TAR/GZ/BZ2/XZ/LZ4/RAR 等；7z 支持 AES-256；ZIP 仅传统 Zip 2.0 加密；分卷；Dock 拖拽（E24）**[A]**。
- **壳集成/预览**：Dock 拖放；Quick Look/预览能力（官网自述，[B]）。
- **付费**：官网版免费下载、Mac App Store 版付费、接受捐助；App Store 价格随地区浮动，本轮未取得稳定数值 → 待验证 **[C]**。
- **包内编辑/修复/批处理**：未取得官方说明（待验证）**[C]**。

### 2.11 BetterZip（闭源，macOS；2026-12-30 按官网复核，E26/E53）

- **许可/价格**：闭源；BetterZip 6（6.0）；官网直购 **US$35**；**30 天全功能试用，无订阅**（官网原文「Buy – $35 30-day full-featured trial · no subscription」）；独立开发自 2006（E53）**[A]**（B 2026-12-30 直抓 macitbetter.com 复核）。
- **平台/维护**：macOS；官网 © 2006–2026（E26/E53）**[A]**。
- **格式（创建/更新）**：ZIP、DMG、TAR、TGZ、TBZ、TXZ、TZ、Zstandard、Brotli、7-Zip、XAR、ISO；RAR 创建经外部命令行工具（官网原文，E53）**[A]**。解压格式另见官网「extract from 30+ formats」类说明（本轮未逐项抄录，标 [B]）。
- **包内编辑**：**原地修改：add、delete、rename、edit**；「Edit a file inside an archive … will be saved back」（E53）**[A]**。
- **加密**：AES-256；内置密码管理器（加密保管库）+ 密码生成器（E53）**[A]**。
- **批处理/自动化**：CLI 工具 + 预设（preset）+ AppleScript/Shortcuts/Automator/工作流；预设可从菜单、工具栏、Finder、命令行触发（E53）**[A]**。
- **预览**：不解压即可查看包内图像/文件（图像查看器，官网原文「image viewer that runs without extracting anything」）；Finder Quick Look/预览窗格/空格预览免许可（E26/E53）**[A]**。
- **壳集成**：Finder 右键子菜单（预设直达）、Finder 工具栏按钮、分享扩展（E53）**[A]**。
- **修复/广告**：未见修复能力说明；无广告/试用模式如上 **[C]**。

### 2.12 8. 其他参考：The Unarchiver / unar（未列为独立竞品，仅作对照）

- **unarak**：在 web_search（exa/bing 多查询）与本轮官网猜测中**未找到名为 `unarak` 的压缩工具一手页面**；检索只出现 `unar`/The Unarchiver 相关结果（E42，[C]）→ 本清单**不纳入该竞品**，列为术语待确认（可能是 `unar`、`unrar` 或第三方拼写）。
- `unar`（The Unarchiver 的命令行实现）常被 Linux 用户用作「万能解压」；本轮未取得其官方页面，不引用细节（待验证）。

### 2.13 竞品概览表（13 项已核实竞品，不含 unarak）

| # | 工具 | 开源/闭源 | 平台 | 维护快照（2026-12） | 免费/付费/广告 | 最强项 |
|---|---|---|---|---|---|---|
| 1 | Bandizip | 闭源 | Windows | v8.03（2026-12-20） | 免费+广告；Pro ¥199/US$30 永久 5 台 | 格式广度、Win11 壳集成、中文体验 |
| 2 | 7-Zip | 开源（LGPL+unRAR restriction） | Windows（CLI/GUI） | 26.06（2026-11-06） | 免费无广告 | 压缩率/格式、CLI |
| 3 | NanaZip | 开源（MIT+LGPL/资源 CC BY-ND） | Windows 10 2004+ | v7.0.1935.0（2026-12-18） | 免费无广告（Sponsor 可选） | Win11 现代右键菜单 |
| 4 | ZipLark | 开源 MIT | Windows/macOS/Linux | v0.7.0（2026-12-26 推送）；36★ | 免费（捐赠） | 安全默认、包内 add/mv/rm、CLI/MCP |
| 5 | Ziplyn | 开源 MIT | Windows/macOS/Linux | v1.1.1（2026-12-26）；128★ | 免费（捐赠） | CPUI 原生、预览/grep/diff/哈希、壳集成 |
| 6 | PeaZip | 开源 LGPLv3 | Windows/Linux/macOS | 11.5.0（2026-12） | 免费无广告 | 200+ 格式、跨平台 |
| 7 | WinRAR | 闭源 | Windows/Linux/macOS/Android/FreeBSD | 7.30 | 40 天试用后付费 | RAR、恢复记录、修复 |
| 8 | WinZip | 闭源 | Windows/macOS | 未取得版本 | 按年订阅三档（金额待验证） | ZIPX、企业集成 |
| 9 | BreeZip | 闭源 | Windows（Store） | 构建 2026-12-04；评分 4.7/51,649 | 免费 + Premium $9.99/年 或 $19.99 买断 | 轻量解压、免费入口 |
| 10 | Keka | 闭源（不可称开源） | macOS/iOS | v1.6.8（2026-12-29 官网） | 官网免费/App Store 付费、捐助 | macOS 体验 |
| 11 | BetterZip | 闭源 | macOS | BetterZip 6 | US$35；预览免许可 | Finder 预览、Mac 元数据 |
| 12 | The Unarchiver / unar | 未核 | macOS/Linux | 未核 | 未核 | 「万能解压」遗留工具 |
| 13 | ezyZip/在线压缩类 | 未核 | Web | — | 未核 | 不作竞品（在线工具≠桌面替代） |

> 注：第 12、13 行为对照提及，未纳入功能矩阵；`unarak` 未找到一手来源，不作为竞品。第 13 行不需要出现在矩阵中。

---

## 3. 功能矩阵（2026-12-29/30 快照）

> 符号：✔ 官方/README 明确；△ 部分/条件性；✘ 官方明确不支持或未提供；? 本轮未取得官方证据（待验证）；— 不适用。**「包内编辑」指对压缩包内容直接添加/删除/重命名/修改后写回；「批处理」指多任务/脚本化批量操作；「修复」指损坏归档修复能力；「预览」指不解压即可在包内查看文件内容（非仅列清单）。** 单元格内不展开所有细节，细节见 §2 逐项与 evidence.md。

| 工具 | 压缩 | 解压 | 预览 | 右键/壳集成 | 批处理 | 包内编辑 | 密码/加密 | 修复 | 广告/付费 |
|---|---|---|---|---|---|---|---|---|---|
| Bandizip | ✔ 创建 ZIP/7Z/ZIPX/TAR/GZ/XZ/BZ2 等（E01/E04） | ✔ 40+ 格式（E04） | ✔ 图像预览（Pro，E05） | ✔ Win 右键/Win11 菜单（E05） | ✔ 批量测试/多文件（E04） | ✔ 帮助页「包内编辑保存」（E05，模板页待核） | ✔ AES-256+文件名加密（E04） | ✔ Pro 修复/密码恢复/杀毒（E02） | 免费+广告；Pro ¥199 / US$30（E02） |
| 7-Zip | ✔ 7z/ZIP/TAR/GZ/BZ2/XZ 等（E06） | ✔ 含 RAR/ISO/CAB 等（E06） | ? 无原生文档预览说明 | ✔ Win 右键（E06） | ✔ CLI/GUI 批处理（E06） | ✔ 7z 管理器增删改（官方功能，[B]） | ✔ AES-256（含文件名） | ✘（仅测试 CRC；无修复） | 免费无广告（E06） |
| NanaZip | ✔ 继承 7-Zip（E11） | ✔ 继承 7-Zip（E11） | ? | ✔ Win11 Sparse MSIX 菜单（E11） | ✔ CLI（继承 7-Zip） | ✔ 继承 7-Zip 管理器（待核） | ✔ 继承 AES-256（E11） | ✘（继承，无修复） | 免费无广告；Sponsor Edition（E11） |
| ZipLark | ✔ ZIP（AES-256）/7z/tar（E12） | ✔ 多格式含 RAR/ISO/CAB 等（E12） | ? 未见说明（E12） | ? 桌面壳集成未取得文档（E12） | ✔ CLI `--json`、MCP、分卷（E12） | ✔ add/mv/rm 原地写回（E12） | ✔ ZIP AES-256；7z 依据 sevenz-rust2（待验） | ✘ 未见 | 免费 MIT，捐赠（E12） |
| Ziplyn | ✔ 13 种创建（自述，E13） | ✔ 22 种读取（自述，E13） | ✔ 预览/嵌套下钻/grep/diff/哈希（E13） | ✔ Win 右键（Sparse MSIX/HKCU）、macOS Quick Actions、Linux 脚本（E13） | ? 未取得明确说明 | ? 未见 add/mv/rm 说明 | ✔ AES-256；密码本 DPAPI/Keychain/Secret Service（E13） | ✘ 未见 | 免费 MIT，捐赠（E13） |
| PeaZip | ✔ 7Z/ARC/Brotli/BZ2/GZ/PEA/TAR/WIM/Zstd/ZIP（E14） | ✔ 200+；RAR/RAR5 内置+unrar 插件（E14） | △ 内置归档浏览器/哈希/字符串类工具（E14，[B]） | ✔ 文件管理器集成（E14） | ✔ 导出 CLI 脚本/批处理（E14） | ✔ 归档编辑类（待逐项核，[C]） | ✔ 加密 ZIP/7z（E14） | △ 修复 ZIP 工具（待核，[C]） | 免费无广告，捐赠（E14） |
| WinRAR | ✔ RAR/RAR5/ZIP（E18/E19） | ✔ 含 7z 等多格式（[B]） | ✔ 内置查看器（[B]） | ✔ 资源管理器集成（[B]） | ✔ CLI/批处理（[B]） | ✔ RAR/ZIP 内增删改（[B]） | ✔ AES-256（[B]） | ✔ 修复/恢复卷/恢复记录（[B]） | 40 天试用后付费；价格未取得（E18/E20） |
| WinZip | ✔ ZIP/ZIPX 等（[B]） | ✔ 多格式（[B]） | ✔ 文件预览（[B]） | ✔ 资源管理器集成（[B]） | ✔ 批处理/CLI（[B]） | ✔ 包内编辑（[B]） | ✔ AES（[B]） | △ 修复/密码恢复工具（[C]） | 按年订阅三档，金额待验证（E23） |
| BreeZip | ✔ 创建归档（Store 描述，E21） | ✔ RAR/ZIP/7z/ISO/BZIP2/GZIP/TAR/XZ（E21） | ✔ 照片预览（Premium，E21） | ? 未见官方说明 | ? 未见官方说明 | ? 未见官方说明 | ✔ 密码保护归档（E21） | ✔ 损坏包修复（Premium，E21） | 免费 + Premium $9.99/年 或 $19.99 买断；Premium 列 No Ads（E21） |
| Keka | ✔ 7z/ZIP/TAR/GZ/BZ2/XZ/LZ4/RAR 等（E24） | ✔ 同类（E24） | ? 未逐项核（Quick Look 自述，[B]） | ✔ Dock 拖拽（E24） | ? | ? | ✔ 7z AES-256；ZIP 仅 Zip 2.0（E24） | ? | 官网免费/App Store 付费，捐助；价格待验证（E24） |
| BetterZip | ✔ ZIP/DMG/TAR/TGZ/TBZ/TXZ/TZ/Zstd/Brotli/7z/XAR/ISO；RAR 经外部 CLI（E53） | ✔ 30+ 格式（官网自述，[B]） | ✔ 包内查看器免解压；Quick Look 免许可（E26/E53） | ✔ Finder 右键预设/工具栏/分享扩展（E53） | ✔ CLI + 预设 + AppleScript/Shortcuts/Automator（E53） | ✔ 原地 add/delete/rename/edit，外部编辑回写（E53） | ✔ AES-256 + 密码管理器 + 密码生成器（E53） | ? 未见修复说明 | US$35，30 天全功能试用，无订阅（E53） |

**矩阵说明**：带 `[B]` 的格子为竞品官方自述但 B 本轮未逐项抓取原文；`?` 之处即待验证项（§9）。**不把「未见」写成「没有」**：7-Zip/NanaZip 的包内预览、ZipLark 的桌面壳集成等均为本轮未取证，不等于产品不存在。

---

## 4. 定价、许可与合规风险

### 4.1 Bandizip（事实为主）

| 项 | 内容 | 证据 | 强度 |
|---|---|---|---|
| 许可模式 | 商业闭源；免费版含广告；购买页「Buy a license to remove the ads in the trial edition」；Pro 单用户 1 人 5 台 PC；企业版 2 台起 | E02、E05 | A |
| 中文价 | Pro **¥199**（一次性买断，永久许可）；企业版 **¥133/台**（≥2 台）；标准版免费但含广告、解压线程上限 16（Pro 64 / 企业 32）；标准版可商用 | E02、E53 | A（2026-12-29/30 快照） |
| 英文价 | Pro **US$30** | E02 | A（同上） |
| 组合包 | Bandizip + Honeycam 等组合促销（如 ¥350.40，原价 ¥438，20% off） | E02 | A（营销组合，非产品必需；20% 折扣算术 438×0.8=350.4 一致） |
| 许可政策 | 「Permanent License」— no expiration date，可永久使用；1 人 5 台 PC；个人/商业均适用 | E05（license-policy 页面） | A（原文已核 2026-12-30） |
| 合规关注 | 闭源 EULA 的商业使用条款、捆绑促销、许可证激活/隐私条款；商标/图标不可复用 | E02/E05 | 推断（法务复核） |

### 4.2 其他竞品定价（快照）

| 产品 | 价格/模式 | 证据 | 强度/备注 |
|---|---|---|---|
| 7-Zip | 免费（LGPL + unRAR restriction + BSD） | E06/E07 | A；再分发/修改须保留许可与声明（LGPL 动态/静态链接义务、源代码提供） |
| NanaZip | 免费；Sponsor Edition 可选 | E11 | A；自有 MIT + 7-Zip License（LGPL + unRAR restriction）+ 资源 CC BY-ND 4.0 |
| ZipLark | 免费（MIT）；接受捐赠（Scoop/Homebrew 分发） | E12 | A；RAR 经官方 UnRAR → 随附 UnRAR restriction 声明义务（保守路径） |
| Ziplyn | 免费（MIT）；接受捐赠；crates.io 同名 `ziplyn` 为不同项目 | E13/E40 | A |
| PeaZip | 免费无广告（LGPLv3）；捐赠 | E14 | A |
| WinRAR | 40 天试用后购买；单机/多机/家庭/商业许可；价格未取得（E20） | E18/E20 | A（EULA）/待验证（价格） |
| WinZip | Standard/Pro/Ultimate 按年订阅；免费试用；企业询价；金额未取得（动态脚本/Cloudflare） | E23 | A（结构）/待验证（金额） |
| BreeZip | 免费 + Premium：**US$9.99/年订阅 或 US$19.99 买断**（美国 Store 页）；Premium 列「No Ads」 | E21 | A（2026-12-30 快照，区域/促销相关） |
| Keka | 官网版免费下载、Mac App Store 版付费、捐助；App Store 价格地区化，未取得稳定口径 | E24 | A/待验证 |
| BetterZip | US$35（官网 Buy 页） | E26 | A（2026-12-29 快照） |
| 7-Zip 生态 | p7zip 等第三方移植遵循 LGPL | E06 | 中 |

### 4.3 许可风险（事实/推断分列）

| 许可/组件 | 事实 | 对我们的含义（推断） |
|---|---|---|
| UnRAR restriction（7-Zip license.txt；RARLAB UnRAR） | 原文（E07）：「Distribution of modified unRAR sources in separate form or as a part of other software is permitted, provided that it is clearly stated in the documentation and source comments that the code may not be used to develop a RAR (WinRAR) compatible archiver.」另禁止用 UnRAR 源码重建 RAR 压缩算法 | **字面**：分发「modified unRAR sources」须在文档与源码头声明「不得用于开发 RAR 兼容压缩器」。**保守范围（推断，待法务）**：只要产品包含 UnRAR 派生源码或目标码（含经 7-Zip/NanaZip/ZipLark/Ziplyn 间接取得），一律按最坏情况做随附许可+声明，或干脆默认不引入。**不据此断言**「仅二进制再分发必然触发同一义务」 |
| 7-Zip License | 7z.dll 等 LGPL + unRAR restriction + BSD 3-clause 部分（E07） | 若未来 opt-in 打包 7-Zip C++ 后端：LGPL 要求可替换/附源码/声明；unRAR restriction 随之传导（保守范围）；默认不引入 |
| NanaZip 许可 | 自有 MIT + 7-Zip License + 图标资源 CC BY-ND 4.0（E11） | 不可直接用其图标/品牌；参考其 Sparse MSIX 思路但独立实现 |
| bzip2 默认后端 | `bzip2` 0.6.1 crate MIT OR Apache-2.0；默认 `libbz2-rs-sys` 0.2.8 纯 Rust，**bzip2-1.0.6 许可**（E39/E43） | 静态分发布里须附 bzip2 许可文本（cargo-about 生成清单）；无 C 工具链 |
| zstd（C 后端） | `zstd` 0.14.6 crate 元数据 BSD-3-Clause；`zstd-sys` 2.0.16+zstd.1.5.7 元数据 BSD-3-Clause AND BSD-2-Clause；底层 zstd C 库为 BSD-3 或 BSD-3 OR GPLv2（以仓库 LICENSE 为准） | 保留 BSD 声明与版本记录；纯 Rust 档可评估 `zstd-rs`/`rust-backend`（待验） |
| zip crate | MIT；9 条 RustSec 公告（2025-0168、2026-0367/0368/0369/0429/0545/0546/0547/0548），多条针对 `extract()`/符号链接/权限/名称不一致。**0545**（AES 条目读取 `by_name_decrypt`、`aes-crypto`）修复 ≥9.0.0；**0548**（ZipStreamReader 用本地头名而非中央目录名）修复 **≥9.0.5** 且为**默认关闭的 opt-in**：`ZipStreamReader::enforce_header_consistency(true)`、`ZipReadOptions::enforce_header_consistency(true)`、`ZipArchive::validate_header_consistency()`（E32，2026-12-30 复核原文）；0547 仅 `legacy-zip`；别名 CVE-2026-115905 / CVE-2026-115906 | 锁定 `zip >= 9.0.5`（推荐 9.10.1）；不调用 `extract()`；用 ZipStreamReader/ZipArchive 时**显式开启 header consistency**（仅升级不改变行为）；AES 读取路径同样依赖修复版；`legacy-zip` 关闭 |
| rars | Apache-2.0（crate 元数据）；自述纯 Rust 独立实现（E38/§6.4） | 默认 RAR 读取候选，但须过 S-10（兼容 + 许可/来源核对 + 算法来源声明 + 法务签署）；RAR 写入不开放 |
| 其他宽松许可 | zip MIT；flate2 MIT/Apache；tar MIT/Apache；lz4_flex MIT；lzma-rust2 Apache-2.0；sevenz-rust2 Apache-2.0；CPUI Apache-2.0（+NOTICE，渲染器源自 Winc，E36） | 随包保留版权/许可/NOTICE；CI `cargo-deny`/`cargo-about`/SBOM；Apache-2.0 保留 NOTICE |
| Keka/BetterZip/WinRAR/WinZip/Bandizip/BreeZip | 闭源商业许可；Keka 仓库无 LICENSE（E25） | 不复用任何代码/图标/文案；不称 Keka 开源 |

---

## 5. 更新记录与用户评价

### 5.1 更新与维护（截至 2026-12-29/30 快照）

| 产品 | 最近版本/发布 | 维护信号 | 证据 |
|---|---|---|---|
| Bandizip | v8.03（2026-12-20）；v8.0 停 32 位 | 活跃；2025–2026 多次安全修复 | E03 [A] |
| 7-Zip | 26.06（2026-11-06） | 稳定维护（Igor Pavlov 单人主导） | E06 [A] |
| NanaZip | v7.0.1935.0（2026-12-18）；7.0 起滚动同步 7-Zip 26.06 | 活跃；17,201★ | E11/E41 [A] |
| ZipLark | GitHub v0.7.0；官网 0.6.0；2026-12-26 推送 | 活跃但年轻（2026-06-15 创建）；文档同步不足 | E12/E37 [A] |
| Ziplyn | v1.1.1（2026-12-26）；2026-12-18 创建 | 极年轻；功能面广（v1 即搜索/差异/密码本） | E13/E41 [A] |
| PeaZip | 11.5.0；2026-12-23 推送；2010 创建 | 长期活跃 | E14/E41 [A] |
| WinRAR | 7.30（Win/Linux/macOS/Android/FreeBSD） | 稳定维护；商业 | E19 [A] |
| WinZip | 未取得版本 | 商业产品，更新记录未核 | E23 [C] |
| BreeZip | 商店构建 2026-12-04；评分 4.7/51,649；版本日志未取得 | 商店页显示近期构建（活跃线索）；官网版权 2020–2022 不代表停更 | E21 [A] |
| Keka | v1.6.8（2026-12-29 官网）；2026-11-09 推送；7,848★ | 活跃 | E24/E25/E41 [A] |
| BetterZip | BetterZip 6；© 2006–2026 | 商业产品 | E26 [A] |

### 5.2 用户评价（**轶事证据，非普遍事实**）

- **Ziplyn issues**（E15，[C]）：`bandizp仅存储压缩的12.5G文件无法解压`（2026-12-29，指向 Bandizip「仅存储」模式兼容性个案）；`希望分卷可以自定义大小`；`Keep session archive passwords out of swap`（安全诉求）；Linux GNOME Wayland 剪贴板诉求；scoop/brew 建议。→ 只能说明个别用户遇到过兼容/安全/平台问题，不能推出「Bandizip 普遍无法解压」或「用户普遍要求某功能」。
- **NanaZip issues**（E16，[C]）：Windows 11 右键菜单重复（51 评论）、关闭深色模式（27）、拖放解压低效（19）。→ 说明市场对现代的壳集成体验高度敏感，但属于单个项目社区反馈。
- **Bandizip**：官方可核的态度证据是购买页的「去广告」文案与版本历史中的安全修复（E02/E03）；**未做**系统的应用商店/社区评价抽样，因此不引用任何综合评分。Trustpilot/AlternativeTo 等聚合站评分随日期、样本变化，本轮未作为事实依据；如需引用应注明「2026-12-29 快照，样本 n」。
- **BreeZip**：Microsoft Store 4.7/51,649（E21）是商店聚合评分（[A] 页面事实），同样只能作参考，不等于功能质量结论。

---

## 6. Rust 压缩生态观察（与架构相关的边界）

### 6.1 事实表（截至 2026-12-30；依赖特性以 crates.io API/源码包核对为准）

| crate | 版本/日期 | 许可 | 实现边界（默认路径） | 备注 |
|---|---|---|---|---|
| `zip` | 9.10.1（2026-12-22）MSRV 1.89 | MIT | 主逻辑纯 Rust。默认特性 `aes-crypto, bzip2, deflate64, deflate, lzma, ppmd, time, zstd, xz`；**其中仅 `zstd` 走 C（zstd-sys）**。`bzip2` → `bzip2/default` → `libbz2-rs-sys`（纯 Rust）；`bzip2-rs` → `bzip2/bzip2-sys`（C，命名迷惑）；`zstd-rs` → `zstd/rust-backend`（待验）；`deflate` = zopfli + flate2/zlib-rs（纯 Rust）；`lzma`/`xz` → lzma-rust2（纯 Rust）；`ppmd` → ppmd-rust；AES → RustCrypto（E31/E43/E52，评审员 m00371） | 不调用 `extract()` 落盘；9 条 RustSec 公告；`legacy-zip` 关闭 |
| `flate2` | 1.2.0（2026-12-27）MSRV 1.67 | MIT OR Apache-2.0 | 默认 `miniz_oxide` 纯 Rust 安全实现；可选 zlib/zlib-ng C；`zlib-rs` 纯 Rust（含 unsafe） | DEFLATE 主库（E33） |
| `zstd` | 0.14.6（2026-12-22）MSRV 1.64 | 元数据 BSD-3-Clause | **默认 C（zstd-safe/zstd-sys）**；`rust-backend` 特性存在，成熟度与许可待验证；同生态另有独立 `zstd-rs` 0.1.0（2026-09-28，MIT/Apache）早期实现 | C 绑定（E34）；默认构建唯一 C 依赖 |
| `xz2` | 0.1.7（2022-06-06） | MIT/Apache-2.0 | liblzma C 绑定（README 自述） | 不选为主路径（E35） |
| `liblzma` | 0.4.9（2026-10-19） | MIT OR Apache-2.0 | **C 绑定**：crates.io 描述「Rust bindings to liblzma … forked from xz2」；features `liblzma-sys/*`（bindgen/static/parallel/lto）→ 依赖 liblzma-sys C 库（E53，2026-12-30 复核） | 不选为主路径；XZ 用 lzma-rust2（E43） |
| `lzma-rust2` | 0.27.0（2026-12-20）MSRV 1.85 | Apache-2.0 | 纯 Rust（LZMA/LZMA2/LZIP/XZ 的压缩/解压；自述） | zip 的 lzma/xz、sevenz-rust2 compress 均用它（E43） |
| `lz4_flex` | 1.0.1 MSRV 1.81 | MIT | 纯 Rust、无 unsafe（crate 自述） | 选它；不是 C 的 `lz4`（1.28.1） |
| `bzip2` | 0.6.1（2025-10-16） | MIT OR Apache-2.0 | **默认 `libbz2-rs-sys` 0.2.8（纯 Rust，bzip2-1.0.6 许可）**；`bzip2-sys` 可选（C） | 仓库 trifectatechfoundation/bzip2-rs；bzip2-1.0.6 声明随包（E39/E43） |
| `tar` | 0.4.47 | MIT OR Apache-2.0 | 纯 Rust | TAR 容器标准库（E44） |
| `sevenz-rust2` | 0.30.0（2026-12-22）MSRV 1.93 | Apache-2.0 | 自述纯 Rust；默认特性 `aes256, bzip2, compress, ppmd, util`（compress→lzma-rust2；bzip2→bzip2 crate 默认后端按映射为纯 Rust——**sevenz-rust2 侧依赖树/默认特性映射待 `cargo tree` 验证（待验证）**；ppmd→ppmd-rust）；`zstd` 可选（C zstd）、`lz4`→lz4_flex、`deflate`→flate2、`brotli` | 7z 主候选；MSRV 全项目 ≥1.93；互读/性能待 S-9；默认 bzip2 后端映射待验证（E37） |
| `unrar` | 0.5.8（2025-02-19） | 封装 MIT/Apache；内嵌 UnRAR C++ 用其许可 | **C++ 绑定**，静态编译 C++ 源码；只解压/无创建 | 绝不进默认分发；opt-in + UnRAR 声明（E29） |
| `rars` | 0.13.6（2026-12-22）MSRV 1.89 | Apache-2.0（元数据，LICENSE 原文待法务） | 自述纯 Rust；自述含 RAR 读写/修复（RAR14–RAR70 写入器能力表）；**默认特性 `write, parallel, recovery, encryption, cjk-names`——默认即编译写入器**（E53，2026-12-30 复核）；crate 累计下载约 311k，0.13.6 版本下载 9,423（评审员 2026-12-30 crates.io 复核）；作者自述「could use more testing at volume」 | 默认 RAR 读取候选；RAR 写入不开放；须 `default-features = false` 且不启用 `write`（CI 特性审计）；S-10 四门槛（E38） |
| `rar` | 0.6.2（2026-12-28） | MIT（crates.io 字段） | 自述「Rust native RAR extractor based upon nom」，仅解压、约 3.9k 行、**0.6.2 版本下载 19、crate 累计 11,974**（评审员 2026-12-30 crates.io 复核） | 不作生产候选，仅列观察（E50/E53） |
| `cpui` | 0.4.3（2026-12-21） | Apache-2.0 + NOTICE | 纯 CPU 即时模式渲染、无 GPU/WebView；Win10/macOS13/Linux glibc2.28 已验证；AccessKit、Fluent i18n/IME | UI 选型佐证；生产成熟度靠 S-1..S-7（E36） |

### 6.2 边界判断（推断）

1. **纯 Rust 可行面**：ZIP（除 zstd 默认外全纯 Rust）、TAR、GZ、BZ2、XZ（lzma-rust2）、7z（sevenz-rust2 默认特性）、LZ4（lz4_flex）都有可用的纯 Rust 路径；**标准构建只需接受 zstd（C）**，或接受 `zstd-rs` 的 `rust-backend` 若 S-8 证明可用。`zip` 锁 **≥9.0.5**（推荐 9.10.1），且必须显式开启 header consistency（见 §4.3/§7.2）。
2. **7z 已非「只能 C」**：`sevenz-rust2` 自述纯 Rust 且可写；但成熟度、AES-256/加密头/固实/分卷/恢复记录的覆盖与互读需 S-9 实测；MSRV 1.93 抬高全项目工具链。
3. **许可面**：主路径（zip/flate2/tar/lz4_flex/lzma-rust2/bzip2/sevenz-rust2/Zip 的 bzip2 默认后端）均 MIT/Apache/BSD 系；唯一需特别处理的是 zstd（BSD 声明）与 bzip2 的 bzip2-1.0.6 许可文本；UnRAR 与 7-Zip C++ 通过 opt-in 隔离；`rars` 若要作为默认 RAR 读取，必须 `default-features = false` 去掉 `write`；图标/名称不复用他人。
4. **安全面**：`zip` 的 9 条 RustSec 公告集中在 `extract()`/链接/权限/名称一致性——应用层必须自己实现安全写回器（不调用 `extract()`）；这与 ZipLark/Ziplyn 的公开做法一致（E12/E13），是差异化基线而非独有卖点。
5. **项目健康**：`sevenz-rust2`、`lzma-rust2` 同作者、`rars` 为新项目、`zstd-rs` 0.1.0 早期——关键路径存在单点维护风险，需锁版本 + 定期审计 + 备份方案（如 7-Zip C++ opt-in 后端）。

---

## 7. 机会点、差异化建议与安全策略

### 7.1 机会点（5 条，按可信度排序）

| # | 机会 | 证据 | 强度/前提 | 风险/不足 |
|---|---|---|---|---|
| O1 | **中文文件名正确 + 跨平台一致**：Windows 用 Bandizip、macOS 只有 Keka/BetterZip（mac 局限）、Linux 常回退 CLI；7-Zip 无官方桌面 GUI（macOS/Linux） | E01/E04（Bandizip 仅 Win）；E06（7-Zip）；E24/E26（Keka/BetterZip 仅 mac）；ZipLark/Ziplyn 自述三平台（E12/E13） | 强（Windows-only 与格式编码痛点真实）；中（跨平台迁移意愿） | 三平台体验/打包/IME 成本高；CPUI 未实测 |
| O2 | **安全默认 + 可验证解压**：Bandizip 多次安全修复；zip 9 条 RustSec 公告多针对 `extract()`，0545 影响 AES 读取，0548 的修复还是默认关闭的 opt-in；主流竞品未把「拒绝链接 + 配额 + 无落盘测试 + 解压报告 + SBOM」作为默认体验 | E03、E30/E32（0548/0545 原文已核）、E12/E13（先行者也强调安全） | 中（痛点存在；ZipLark/Ziplyn 已先行 → 非独有卖点，需更深：P0 拒绝一切链接、显式开启 header consistency、报告、SBOM/签名） | 安全功能≠用户可感知；不能夸大为「别人都不安全」 |
| O3 | **免费、无广告、无捆绑**：Bandizip **标准版去除广告 ❌ / 专业版 ✅**（版本对比页，官方事实），免费版解压线程上限 16（Pro 64）；BreeZip Premium 将「No Ads」作为付费权益；WinRAR 40 天试用；7-Zip/PeaZip/NanaZip 免费无广告 | E53（Bandizip 版本对比）、E02/E21/E18/E06/E14/E11 | 强（Bandizip 免费版含广告与 16 线程上限为官方事实）；弱（「用户因此愿意迁移」=H1，未验证） | 若无广告竞品（7-Zip/PeaZip/NanaZip）已免费，单纯无广告不足以撬动；作为信任基线；「广告厌恶」只作待验证假设 |
| O4 | **现代体验：拖入/拖出、预览/检视、Win11 现代右键、macOS Quick Actions、三平台一致** | Ziplyn 自述预览/嵌套/grep/diff/壳集成（E13）；NanaZip 用 Win11 菜单（E11）；Bandizip Pro 图像预览（E05）；NanaZip issues 显示菜单/拖放痛点（E16，[C]） | 中（方向）；弱（偏好普遍性） | Ziplyn 已覆盖大部分；我们需分期收窄（预览/壳集成 P1），避免 v1 即摊大 |
| O5 | **可编程接口（CLI `--json`、稳定退出码、只读 MCP）** | ZipLark CLI+MCP（E12）；Ziplyn 嵌套/grep/哈希（E13）；Bandizip/7-Zip 无 MCP | 中（开发者需求存在）；弱（大众需求） | ZipLark 已领先；适合 P2 并作为测试/自动化基础，不宜作为首发卖点 |

**「0 上下文」基线（非差异化，但应保持）**：无广告、无遥测/账号/捆绑、离线可用、便携版可选（PeaZip 已有便携版，E14）；如果做开源，可审计性会成为额外信任背书（本阶段未决定开源，属待验证）。**价值/不足**：上述机会共同支撑「替代日常 80% 不成立、替代『可验收操作清单』成立」的定位；不足是竞品（7-Zip/PeaZip/NanaZip）在「免费无广告」上没有差距，且 Bandizip 免费版本身已覆盖多数基础需求。

### 7.2 安全策略与用户残余风险（回应 Lead 交叉意见）

1. **符号链接/硬链接策略（P0）**：拒绝**所有**链接条目（符号链接、硬链接、Windows junction/reparse point、macOS alias）的创建；解压后**不跟随**目标根或任何已解压目录内的链接打开后续条目（解析真实路径并确认仍在目标根内；拒绝绝对、越界、悬空、链式链接）；即使链接条目被跳过，也要按「后续普通条目经该链接写入」的最坏情况做真实路径校验/拒绝**。P1 若要支持「安全相对链接」，须在 `symlink_metadata` 逐级检查且拒绝链式；该「组合逃逸」是本轮 zip RustSec 公告（0368/0369/0546）的主题，不能只挡链接条目本身。
1b. **ZIP 解析器基线（P0）**：`zip >= 9.0.5`（推荐 9.10.1）；不调用 `extract()`；使用 `ZipStreamReader` 时 `enforce_header_consistency(true)`、`ZipArchive` 时 `enforce_header_consistency(true)` 或 `validate_header_consistency()`（0548 修复为 opt-in，默认关闭）；AES 条目读取（`by_name_decrypt`）依赖 0545 修复（≥9.0.0）并在认证码/声明长度不一致时报错回滚；`legacy-zip` 保持关闭（0547）。回归样本含：截断 AES 条目、空 AES 条目、本地头/中央目录名不一致条目（E32）。
2. **其他必守项**：路径规范化（`..`、绝对路径、盘符、UNC）、Windows 保留名/ADS/尾随点空格、超长路径、权限去特殊位（SUID/SGID）、不跟随/不复制 xattr、配额（条目数/单条/总量/压缩比）、不按声明大小预分配、CRC/认证码校验失败回滚且不留截断文件、临时文件同盘 + 原子提交（见 `review-notes.md` D-B-P1-4/-7）、取消与清理、密码不落日志/不进 dump。
3. **不提供「忽略安全」P0 开关**：被拒条目进报告，任务以「完成但有警告」结束；全部被拒或致命安全事件才失败。用户要能看见哪些条目被拒及原因（可复制报告）。
4. **残余风险与用户沟通**（不能声称「绝对安全」）：① 解析器 0-day——Rust 内存安全降低但不能消除逻辑漏洞（zip 公告即例）；② 恶意内容本身（解出的可执行文件/脚本/宏）不因解压器而变安全——UI 对可执行/宏文件明确提示；③ 口令强度与口令泄露（压缩包加密不能修复弱口令）；④ 7z 固实块/大条目内部单次调用可能延长取消延迟；⑤ 未知格式/损坏包可能触发库 panic，worker 用 `catch_unwind` 隔离并报错。发布说明/文档应写清这些边界，不宣传「100% 拦截所有攻击」。

---

## 8. 风险清单与待验证项

| 类别 | 风险 | 证据/依据 | 可能性 | 应对 |
|---|---|---|---|---|
| 技术 | CPUI 生产成熟度未知（100k 列表、拖入/拖出、对话框、IME、三平台打包/签名/公证） | E13/E36 自述与样本；无实测 | 高 | S-1..S-7、S-13 Spike 先行；失败则退路（降级 UI/分阶段） |
| 技术 | 纯 Rust 解析器（sevenz-rust2、rars、zip）在异常包/大包上的正确性与性能未实测 | E31/E37/E38；rars 自述「could use more testing at volume」 | 中–高 | 兼容矩阵 + 恶意样本回归 + 基准；S-9/S-10 |
| 技术 | 标准构建仍含 C 依赖（zstd），交叉编译/Windows 构建链成本；`rust-backend` 不成熟 | E34；评审员 m00371 | 中 | 锁版本 + CI 缓存；S-8 对比后决策；zstd 许可声明随包 |
| 技术 | 取消/背压/大文件原子写回的复杂性；Windows 替换语义 | D-B-P1-4 评审；02/03 草稿 | 中 | S-12 校准；AC-S-06 口径澄清；多文件系统冒烟 |
| 许可 | UnRAR restriction 的间接/二进制衍生范围无官方解释（保守范围可能过严或过松） | E07；review-notes B-R2-3 | 中 | 默认不引入任何 UnRAR 派生件；法务复核；RAR 读取默认 rars；随包声明 |
| 许可 | 7-Zip C++/NanaZip 派生传播 LGPL/unRAR；图标 CC BY-ND | E07/E11 | 低（默认不引入） | opt-in 隔离；不复用图标/品牌；LGPL 合规审查 |
| 许可 | bzip2-1.0.6 许可文本/BSD 声明/许可证合规遗漏 | E39/E43/E34 | 中 | cargo-about 清单 + NOTICE；发布前法务复核；SBOM |
| 许可 | rars 的「自述纯 Rust/独立实现」与 RAR 算法专有性 | E38；tech-research 四门槛 | 中 | S-10 法务签署与算法来源声明；RAR 写入不开放 |
| 许可 | 商标/名称/图标（Tuckvyn、Bandizip 等） | E01/E11/E25 | 低 | 发布前商标检索；文案不借用他方名称做背书 |
| 产品 | 替代广度不足（ALZ/EGG/ZIPX 等长尾格式、修复/密码恢复）导致部分用户无法迁移 | E01/E04/E02 | 中–高 | 明确「不追」清单；产品页如实写支持矩阵；P1 加 RAR 读 |
| 产品 | H1 未验证：免费/无广告/付费墙敏感是否驱动迁移 | 仅轶事（E15/E16） | 高（不确定性） | 立项前 12–15 人深访 + 分层抽样评价；无广告只作信任基线 |
| 产品 | ZipLark/Ziplyn 已在「安全默认 + 预览/检视 + CLI/MCP」领先，差异化窗口收窄 | E12/E13 | 中 | 差异化押在「中文/三平台一致/壳集成/质量与安全报告」，不承诺全部 P2 功能 |
| 安全 | 组合逃逸（链接条目+后续普通条目）、zip bomb、名称不一致、AES 截断/空条目 | E30/E32（0545/0548 原文）；§7.2 | 中–高 | `zip >= 9.0.5`；显式开启 header consistency；安全写回器（拒绝链接 + 真实路径校验 + 配额 + CRC/HMAC）；恶意样本回归 |
| 安全 | 库 panic/崩溃导致数据损坏或进程中止 | E32（0429 abort） | 中 | `catch_unwind` 边界；锁版本；fuzz/回归 |
| 维护 | 关键 crate 单点维护（sevenz-rust2/lzma-rust2/rars/zstd-rs），MSRV 1.93 抬升 | E37/E38/E43 | 中 | 锁版本 + 定期审计 + 备份方案（opt-in 7-Zip C++ 后端）+ 贡献上游预案 |
| 维护 | zip 公告频发，需持续跟踪 | E30/E32 | 中 | 依赖机器人 + RustSec CI + 季度审计 |

### 8.1 待验证项（v2 关闭/更新的标注）

| # | 项 | 状态（v2） | 说明 |
|---|---|---|---|
| 1 | WinZip 价格数值 | 待验证 | 定价页结构可得，金额为脚本注入/Cloudflare 拦截（E23） |
| 2 | WinRAR 现行价格 | 待验证 | shop 为 JS；EULA（40 天试用）已核（E18/E20） |
| 3 | Keka 许可与 App Store 价格 | 待验证 | 仓库无 LICENSE；官网/App Store 未见开源声明；价格地区化（E24/E25） |
| 4 | BreeZip 逐版本更新日志 | 部分关闭 | 商店构建 2026-12-04、评分 4.7/51,649、Premium 价格已由 E21 核对；逐版本日志仍未取得 |
| 5 | `rars` 成熟度/法务 | 待验证（S-10） | 自述纯 Rust；四门槛见 tech-research/design |
| 6 | `zstd` `rust-backend` 成熟度 | 待验证（S-8） | 默认 C 已确认 |
| 7 | `liblzma` 是否纯 Rust | **已关闭**：C 绑定（liblzma-sys；forked from xz2） | 2026-12-30 crates.io 复核（E53）；主路径用 lzma-rust2 |
| 8 | ZipLark 官网 0.6.0 vs GitHub v0.7.0 | 已确认不一致，维护者原因待验证 | E37/E40 |
| 9 | H1 用户迁移意愿 | 待验证（用户研究） | 仅轶事（E15/E16） |
| 10 | `unarak` 指代 | 待确认 | 未找到一手来源；以 `unar`/The Unarchiver 为近似（E42） |
| 10b | `rar` 0.6.2 许可/成熟度 | 已核 | MIT、基于 nom 的仅解压实现、约 3.9k 行、0.6.2 版本下载 19、crate 累计 11,974（E50；评审员复核）→ 不作生产候选 |
| 11 | 7-Zip/NanaZip 包内预览 | 待验证 | 本轮未取得官方说明（≠不支持） |
| 12 | WinZip 是否有免费版/广告 | 待验证 | A 称有 Ad Remover 组件，B 未复核 |

---

## 9. 证据链接表摘要

> 完整清单（含取数方式、强度、用途）见 [evidence.md](./evidence.md)；以下为关键锚点。访问日期：**2026-12-29** 与 **2026-12-30**（Asia/Hong_Kong），价格/评分/星标为快照。

| E 编号 | 证据 | 链接 | 强度 |
|---|---|---|---|
| E01–E05 | Bandizip 官网、购买页、版本历史、帮助、许可政策与包内编辑/预览页 | https://www.bandizip.com/ ・ /buy.aspx ・ /version-history/ ・ /help/ ・ /bandizip/help/license-policy/ | A（官网） |
| E06–E07 | 7-Zip 官网/下载/历史、license.txt（LGPL、unRAR restriction 原文、BSD） | https://www.7-zip.org/ ・ https://www.7-zip.org/license.txt | A |
| E10–E11 | NanaZip 仓库与 ReadMe/Releases（许可混合：MIT + 7-Zip License + CC BY-ND） | https://github.com/M2Team/NanaZip ・ /blob/main/ReadMe.md ・ /releases | A |
| E12 | ZipLark GitHub/README/Releases（MIT、Tauri 2、CLI/MCP、RAR 经官方 UnRAR） | https://github.com/zhitongblog/ziplark | A |
| E13 | Ziplyn GitHub/README/Releases（MIT、CPUI、ziplark-core、预览/grep/diff/哈希、密码本） | https://github.com/Astral-Yang/ziplyn | A（自述） |
| E14 | PeaZip 官网/changelog/GitHub（LGPLv3、200+ 格式） | https://peazip.github.io/ ・ https://github.com/peazip/PeaZip | A |
| E18–E20 | WinRAR EULA/下载页/价格抓取失败记录 | https://www.rarlab.com/license.htm ・ /download.htm | A（EULA/下载）/弱（价格） |
| E21 | BreeZip Microsoft Store（评分 4.7/51,649；Premium $9.99/年 或 $19.99；构建 2026-12-04；No Ads） | https://apps.microsoft.com/detail/9pb13jl37zv4 | A（商店元数据） |
| E23 | WinZip 定价页（三档年度订阅；金额未取得） | https://www.winzip.com/en/pricing/ | 中 |
| E24–E25 | Keka 官网（v1.6.8、格式、ZIP 仅 Zip 2.0）、GitHub（7,848★、无 LICENSE） | https://www.keka.io/en/ ・ https://github.com/aonez/Keka | A |
| E26 | BetterZip 官网（BetterZip 6、US$35、Finder/Quick Look 预览免许可） | https://betterzip.com/ | A/中 |
| E29–E34 | `unrar`、RustSec zip 公告、`zip` 9.10.1、`flate2` 1.2.0、`zstd` 0.14.6 | https://crates.io/crates/unrar ・ https://github.com/rustsec/advisory-db/tree/main/crates/zip ・ https://crates.io/crates/zip ・ https://crates.io/crates/flate2 ・ https://crates.io/crates/zstd | A |
| E35/E39/E43/E44/E52 | `xz2`/`liblzma`；`lz4`/`bzip2`；`lzma-rust2`；`tar`；`bzip2` 0.6.1 特性与 libbz2-rs-sys（纯 Rust） | https://crates.io/crates/bzip2 ・ https://crates.io/crates/liblzma ・ https://crates.io/crates/lzma-rust2 ・ https://crates.io/crates/tar | A（2026-12-30 API） |
| E36 | CPUI（Apache-2.0、0.4.3、3,055★，团队转述核对） | https://github.com/DEEIX-AI/cpui | 中–强 |
| E37 | ZipLark 官网 0.6.0 与 GitHub v0.7.0 不一致（官网功能列表滞后） | https://ziplark.com （评审员抓取转述；B 2026-12-30 直抓 404） | 中 |
| E38 | `rars` 0.13.6（Apache-2.0、2026-05 创建、自述纯 Rust/可写/RAR7） | https://crates.io/crates/rars ・ https://github.com/bitplane/rars | A（元数据）/B（自述） |
| E15/E16/E41/E42/E40 | Ziplyn/NanaZip issues（轶事）；GitHub 指标；`unarak` 未找到；crates.io 同名 ziplyn；ZipLark 版本 | 见 evidence.md | 弱/中 |

---

*修订记录见 [REVISION.md](./REVISION.md)；对 A/设计的评审意见见 [review-notes.md](./review-notes.md)。证据清单最后更新：2026-12-30。*
