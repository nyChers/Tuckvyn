# 竞品分析 v1：Rust 跨平台桌面压缩工具（替代 Bandizip 方向）

> 作者：竞品分析员 A（独立完成，未参看 B 的草稿）  
> 日期：2026-12-29  
> 分支：`docs/analysis-a`（worktree `D:\Code\ZIP\.worktrees\analysis-a`）  
> 状态：v1 独立交付，待交叉评审  
> 关联任务：tree `tree-7bd5188818922242` / task-1

---

## 1. 执行摘要与「替代 Bandizip」可行性判断

### 1.1 一句话结论

**可行，但有条件。** Rust 生态已能覆盖 ZIP / TAR / GZIP / BZIP2 / XZ / Zstandard / LZ4 / 7z 等主流格式的核心读写能力（多数有纯 Rust 实现），Rust + 纯 CPU 渲染的 CPUI 也已有 Ziplyn 这样可运行的多格式压缩管理器样本；但「替代 Bandizip」应定义为**覆盖其 80% 日常场景（压缩、解压、预览、右键、批处理、基础加密）并叠加跨平台一致性、安全默认、无广告与包内检索/校验差异化**，而不是逐项对等 Bandizip Pro。Bandizip Pro 的修复、密码恢复、杀毒扫描、图像预览等增值功能，以及 CPUI 的生产成熟度，是三个需要分期投入/验证的硬约束。

### 1.2 关键判断与依据

| # | 判断 | 依据 | 证据强度 |
|---|---|---|---|
| J1 | Bandizip 的免费/标准体验含广告，Pro 以 ¥199 单用户买断解锁去广告与高级功能 | 官方购买页原文「购买许可证以移除试用版中的广告，并解锁仅在 Bandizip Pro 中提供的高级功能」；官方更新记录 v7.22（2021-11-18）有「Fix a bug that advertisements are not displayed correctly on the Standard Edition」；版本比较页列三版本 | A（官方），广告条款措辞见 §5 |
| J2 | 免费替代品的「基础功能完整、无广告」是真实空位：7-Zip / NanaZip 强在格式与 Windows 壳集成但界面老旧、无预览；Bandizip 强在体验但广告/付费墙 | 7-Zip 官网功能列表（无预览/修复/包内编辑）；NanaZip 为 7-Zip 衍生；Bandizip 更新日志与购买页 | A（事实）+ 推断 |
| J3 | 新一代 Rust 竞品已验证「预览 + 检索 + 校验 + 右键 + 加密密码本」产品形态 | Ziplyn（MIT，Rust + CPUI + ziplark-core，v1.1.1，2026-12-26）自述快速预览、嵌套下钻、grep、diff、SHA-256/SHA-1/CRC32 清单；ZipLark（MIT，Tauri 2 + Rust，v0.7.0）CLI + MCP + in-place 修改 | B（README 自述，性能未复现） |
| J4 | 短期内 RAR 只能读不能写，且须承担 UnRAR 许可义务 | `unrar` crate（muja/unrar.rs）自述「High-level wrapper around the unrar C library provided by rarlab … can only extract and list archives, it cannot create them」；7-Zip License 的 unRAR restriction 原文 | A |
| J5 | 主流压缩底座可主要走纯 Rust 或宽松许可；C 绑定集中在 RAR（UnRAR C++）、zstd、bzip2、xz（xz2/liblzma）以及可选的 zlib-ng | 各 crate 的 Cargo.toml / README（§8） | A（版本与依赖边界以 2026-12-29 抓取为准） |
| J6 | 必须在 2026 年就把「解压路径安全」当作一等功能 | `zip` crate 的 RustSec 公告 RUSTSEC-2026-0369（CVSS 9.1，symlink 权限穿越，修复于 >= 9.0.0）；Bandizip 2025–2026 连续修复 CVE-2025-8088、CVE-2025-33027、KVE-2026-2462 等 | A |
| J7 | CPUI 可用但年轻，不能把项目押在单一 0.x UI 上 | CPUI 仓库 2026-11-28 创建、v0.4.3（2026-12-21）、204+ commits、33 open issues；v0.4.3 修订 Windows 文本渲染与 X11 XIM 中文输入崩溃；唯一可核实的生产使用者是 Ziplyn（2026-12-18 创建） | A（元数据）+ 推断 |

### 1.3 可行性拆解（事实 / 推断）

**事实**
- 基础压缩：`zip` 9.x（MIT，master 9.10.1）、`flate2`（MIT/Apache-2.0，默认纯 Rust `miniz_oxide`）、`lz4_flex` 1.0.1（MIT，纯 Rust）、`lzma-rust2` 0.27（纯 Rust 移植）、`sevenz-rust2` 0.30.0（Apache-2.0，纯 Rust 7z 压缩/解压）均可用于主要路径（§8）。
- 参考竞品 Ziplyn 用 `ziplark-core` + CPUI 0.4 在 10 天左右做出桌面多格式管理器并持续发版（仓库 2026-12-18 创建 → v1.1.1 2026-12-26），说明技术栈可行。
- Bandizip 免费版已支持至 40+ 种格式解压与 ZIP/7Z/TAR 等创建，且可商用（E01）；这抬高了「免费替代」的最低门槛。

**推断**
- 若要替代 Bandizip 的日常使用，**必须**具备：ZIP/7z/TAR/GZIP 的创建与解压、RAR/RAR5 只读、ZIP/7z 加密、UTF-8/中文文件名、Win11 新右键菜单、拖放、大小/进度/错误恢复、包内预览。缺少「包内预览/右键」任一项都会让迁移用户明显回退。
- **不必在 v1 对标**：RAR 创建（法律限制）、Bandizip Pro 的密码恢复、杀毒扫描、完整压缩包修复（可先做「完整性测试 + 尽力恢复」）。
- 建议先做 **引擎层（archive-core）+ CLI**，再嵌 CPUI；UI 不应直接依赖具体压缩 crate，保留换壳（Tauri/egui/原生）余地。

### 1.4 建议的 MVP 边界（供架构师参考，非架构设计）

1. 引擎：ZIP（含 AES-256 / ZipCrypto 读、ZIP64、分卷）、7z（读+写，AES-256）、TAR 及其 gz/bz2/xz/zst 变体、单流 gz/bz2/xz/zst/lz4；RAR/RAR5 只读（可选特性，隔离 C++ 边界）。
2. 体验：浏览/预览（文本/图片/hex）、拖放、批量解压、进度与取消、错误报告、密码本（先不写 OS 钥匙串也行）。
3. 壳集成：Windows 11 右键（Sparse MSIX 或安装器注册）、Windows 10 经典菜单、macOS Quick Action/Quick Look（后置）、Linux 文件管理器脚本。
4. 明确不做：RAR 创建、密码恢复、杀毒扫描、云同步、移动端。

---

## 2. 调研方法、证据分级与边界

- **一手优先**：优先抓取厂商官网、购买/许可页、官方更新记录、GitHub 仓库 README/License/Cargo.toml、GitHub API 元数据、RustSec 公告。搜索引擎结果只用于发现链接。
- **访问日期**：除特别标注外均为 **2026-12-29**（本机 Asia/Hong_Kong）。
- **证据强度标注**：
  - **A** = 官方文档/官方仓库源码或清单（可直接引用原文）；
  - **B** = 官方仓库 API 元数据、官方 README 的自述性能、评审组交叉注记等（可信但未独立复现）；
  - **C** = 社区论坛/评分等轶事证据（仅代表个体，不可外推为普遍事实）；
  - **待验证** = 本轮未取得一手证据，不得在对外材料中当事实使用。
- **已记录的抓取失败**（不影响结论，但影响覆盖面）：docs.rs、lib.rs 被超时/Cloudflare 拦截；`raw.githubusercontent.com` 的 zstd-rs、bzip2-rs Cargo.toml 多次超时/404；Keka Mac App Store 价格页无法抓取；Bandizip 帮助页/版本比较页与 `meta.appinn.net` 帖子仅通过搜索摘要与首轮抓取记录引用；Parallel 抓取需用户逐 URL 批准，作为子代理未启用。
- **独立性**：本 v1 未读取 B 的草稿、架构师设计文档。文中 Lead/评审员注记（m00162、m00191）以「评审组交叉注记（B 级）」标注来源。

---

## 3. 竞品全景

> 「unarak」在可检索范围内没有对应的知名压缩工具；检索结果指向 The Unarchiver 的命令行工具 **unar/lsar** 及其 macOS GUI。本文按 **The Unarchiver / unar** 处理，并在 §11 列为待验证（若用户所指另有其物，请纠正）。

### 3.1 必含竞品

| 竞品 | 开源/闭源与许可 | 平台 | 维护活跃度（截至 2026-12-29） | 核心格式与定位 |
|---|---|---|---|---|
| **Bandizip** | 闭源商业；Bandisoft | Windows 10/11 x64/ARM64（另有 Bandizip for Mac 独立产品，不在本次评估范围） | 高：最新 v8.03（2026-12-20）；v8.0 于 2026-12-10 发布，10 天内 4 个版本 | 写 ZIP/7Z/ZIPX/TAR/TGZ/LZH/ISO/GZ/XZ/EXE(SFX)；读 40+（含 RAR/RAR5、ALZ、EGG、WIM、ZSTD、LZ4）；体验标杆 |
| **7-Zip** | 开源：主体 GNU LGPL，含 unRAR restriction 代码与 BSD 3-clause 代码 | Windows XP–11/Server（x86/x64/ARM64）；官方无 macOS/Linux GUI | 高：26.06（2026-11-06）；Igor Pavlov 维护 | 写 7z/XZ/BZIP2/GZIP/TAR/ZIP/WIM；读 APFS/AR/ARJ/CAB/CHM/CPIO/CramFS/DMG/EXT/FAT/GPT/HFS/IHEX/ISO/LZH/LZMA/MBR/MSI/NSIS/NTFS/QCOW2/RAR/RPM/SquashFS/UDF/UEFI/VDI/VHD/VHDX/VMDK/XAR/Z 等；87 种语言；无广告 |
| **NanaZip** | 开源：自有代码 MIT；7-Zip 衍生部分沿用 7-Zip License（LGPL + unRAR restriction + BSD 3-clause）；图标 CC BY-ND 4.0 | 仅 Windows 10/11（MSIX 包 + 便携 zip） | 高：滚动发布；最新 7.0.1935.0 /「NanaZip 7.0, version 2612.1」2026-12-18；同步 7-Zip 26.06 主线与 7-Zip ZS | 继承 7-Zip 全部格式 + ZS 扩展（Zstd/LZ4/Lizard/Brotli 等，细项待核）；新增大量只读格式（exFAT/ZFS/WOF/GGUF/SafeTensors/注册表 hive/.NET 单文件等，见发布说明）；现代 Win11 右键 |
| **ZipLark** | 开源 MIT（© 2026 doaipm）；RAR 解压依赖官方 libunrar（受 UnRAR 许可约束） | Windows / macOS / Linux（Tauri 2 桌面 + CLI + MCP） | 中：仓库 2026-06-15 创建，2026-12-26 有推送；36 stars、1 fork、0 open issues；GitHub 版本 v0.7.0，官网标 0.6.0（版本不一致，需注明） | 读 ZIP/RAR/RAR5/7z/tar/ISO/压缩 tar 变体/ar/deb/ipk/rpm/cpio/xar/xip/cab 等；写 ZIP(AES-256)/7z/tar；包内原地增删改；CLI `--json`；MCP server（读工具 + 需 `--allow-write` 的写工具） |
| **Ziplyn** | 开源 MIT（保留上游 doaipm 版权；CPUI 为 Apache-2.0，须携带其 NOTICE；RAR 解压受 UnRAR 许可约束） | Windows（Store + NSIS/MSI/便携）、macOS（dmg）、Linux（deb/AppImage） | 新而快：仓库 2026-12-18 创建，最新 v1.1.1（2026-12-26）；127–128 stars、6 forks、5 open issues；Rust + CPUI + `ziplark-core`（基于 ZipLark）；注意 crates.io 上 `ziplyn` 是另一个无关 CLI 项目 | 自述 22 读/13 写：ZIP（AES-256 写；可读 ZipCrypto）、7z（AES-256）、RAR/RAR5 只读（分卷/SFX/加密头）、TAR 及 tar.gz/bz2/xz/zst/lz4、单流 gz/bz2/xz/zst/lz4；ISO/deb/ar/ipk/rpm/cpio/xar/xip/cab(Store+MSZIP) 只读。预览、嵌套下钻、grep、diff、哈希清单 |

### 3.2 自行检索补充的竞品

| 竞品 | 开源/闭源与许可 | 平台 | 维护活跃度（截至 2026-12-29） | 核心格式与定位 |
|---|---|---|---|---|
| **WinRAR** | 闭源商业（RARLAB / win.rar GmbH）；RAR 压缩算法专有 | Windows（官网 7.30 面向 Win 10/11；RARLAB 另有 macOS/Linux/移动版本，本次未评估） | 活跃：官网展示 WinRAR 7.30；自称 500M+ 用户、40+ 语言（厂商口径） | RAR/RAR5 创建与解压（专有）；同时支持 ZIP 创建及多种格式解压；恢复记录/加密头/分卷；老牌付费工具。价格与试用条款本轮未取得（待验证） |
| **PeaZip** | 开源：LGPLv3（文档 GNU FDL），Lazarus/FreePascal 构建 | Windows / Linux（x86_64、x86；ARM 实验性）/ macOS（Apple Silicon & Intel）/ BSD | 活跃：11.5.0；GitHub `peazip/PeaZip` | 读 200+ 格式；写 7Z/ARC/Brotli/BZ2/GZ/PEA/TAR/WIM/Zstandard/ZIP；RAR 解压开箱即用（7-Zip/p7zip 开源实现），创建 RAR 仅在装有 WinRAR 时可用；AES/Twofish/Serpent + 可选「密码+密钥文件」双因素；无广告、官网声明不收集用户数据；可把 GUI 任务导出为 CLI 脚本 |
| **BreeZip** | 闭源免费（freeware）；公司/团队信息官网未详述 | 仅 Windows，仅通过 Microsoft Store 分发 | 弱/不明：官网页面版权标注 2020–2022；未取得版本与更新记录（待验证） | 定位「WinRAR 的免费替代」的解压器：解压 RAR/ZIP/7Z/ISO/BZIP2/GZIP/TAR/XZ 等；官网称「Completely free, free to open, browse and extract archive files」；创建/预览/加密/右键/广告与内购均未提及（待验证） |
| **WinZip** | 闭源商业（Corel Corporation） | Windows / Mac / Web / 企业部署 | 商业推进：订阅制三档套件（Standard/Pro/Ultimate）+ Enterprise 报价 | 老牌 ZIP 工具；企业版强调 AES-256-GCM、FIPS 140-3、IT 恢复密钥、集中策略、量价；套件捆绑备份/安全擦除/PDF/图片管理/安全分享等；21 天试用，到期阻止访问；30 天退款；网页有「WinZip Ad Remover」组件（推断其含广告体验）；具体价格未渲染（待验证） |
| **Keka** | 官网免费下载 + Mac App Store 付费购买/捐赠；GitHub 仓库许可未声明（GitHub API license=null）→ 是否开源及源码范围待核实，**不得称开源** | macOS（官网 v1.6.8，要求 OS X 10.10+）；另有 iOS 版本（仓库描述） | 中：官网 v1.6.8；GitHub 7,848 stars、312 forks、276 open issues，2026-11-09 有推送 | 写 7Z/ZIP/TAR/GZIP/BZIP2/XZ/LZIP/DMG/ISO/BROTLI/ZSTD/LRZIP/AAR/WIM；读 7Z/ZIP/ZIPX/RAR/TAR…/EXE/CAB/WIM/MSI/IPA/XIP/APK/APPX/XPI/WPRESS 等；拖到 Dock 图标即压缩；7z 用 AES-256，ZIP 用传统 Zip 2.0 加密（官网原文）；支持分卷；设默认解压器需 KekaExternalHelper |
| **BetterZip 6** | 闭源商业（MacItBetter，Robert Rezabek）；「Independent since 2006」 | macOS | 中：官网 v6 在售，购价页更新于近期（无版本日期） | 写 ZIP/DMG/TAR/TGZ/TBZ/TXZ/TZ/Zstandard/Brotli/7-Zip/XAR/ISO（RAR 通过外部 CLI 创建）；读 30+ 格式；合并 .001/.002 分卷；ePub 与 winmail.dat；Quick Look/全屏图片与漫画预览；**包内原地编辑**；Finder 右键与工具栏、Spotlight 导入器、Collect 模式；预设+过滤+AppleScript/Shortcuts/CLI/Automator；AES-256 + 密码库 |
| **The Unarchiver / unar** | GUI：MacPaw 分发（闭源）；命令行 `unar`/`lsar` 开源（XADMaster 系，具体许可本轮未核验，待验证） | GUI 仅 macOS；`unar`/`lsar` 可运行于 macOS/Windows/Linux | 中：MacPaw 页面显示 The Unarchiver 4.3.9（2025-03-18）；unar 是跨平台批量解压的常用参考实现 | 仅解压/列目录，不创建归档；格式覆盖广（RAR/7z/tar/zip 等；完整清单待验证）；作为「老牌兼容性只读后端」参照 |

### 3.3 与架构直接相关的框架：CPUI（非竞品，单独评估见 §9）

- **CPUI**：Apache-2.0，Rust 原生 CPU 渲染 UI 框架，v0.4.3（2026-12-21），仓库 2026-11-28 创建，3.1k stars、284 commits、33 open issues；README 声明 Windows 10 / macOS 13 / Linux glibc 2.28 已「Verified」，iOS/Android 为 Experimental；Ziplyn 是其可核实的生产样本。详见 §9。

---

## 4. 功能矩阵

> 读法：✓=官方/README 明确支持；△=部分支持或需附加条件；✗=官方未提供或明确不支持；「待验证」=本轮无一手证据。表内「未提及」不等于「不支持」。

### 4.1 格式、平台与维护

| 竞品 | 创建/写入 | 读取/解压 | 平台 | 更新活跃 | 许可性质 |
|---|---|---|---|---|---|
| Bandizip | ZIP、7Z、ZIPX、TAR、TGZ、LZH、ISO、GZ、XZ、EXE(SFX) | 40+ 格式（含 RAR/RAR5、ALZ、EGG、WIM、ZSTD、LZ4） | Win 10/11 x64/ARM64 | 极高 | 闭源商业 |
| 7-Zip | 7z、XZ、BZIP2、GZIP、TAR、ZIP、WIM | 30+ 格式（含 RAR、DMG、NTFS、APFS 等） | Windows | 极高 | LGPL + unRAR restriction + BSD |
| NanaZip | 继承 7-Zip + ZS 扩展（Zstd/LZ4 等） | 继承 7-Zip + 新增只读格式 | Windows 10/11 | 极高 | MIT（自有）+ 7-Zip License |
| WinRAR | RAR/RAR5、ZIP | RAR、ZIP、7z、TAR、GZ、CAB 等（待完整核验） | Windows（7.30） | 高 | 闭源商业 |
| PeaZip | 7Z、ARC、Brotli、BZ2、GZ、PEA、TAR、WIM、Zstd、ZIP | 200+ | Win/Linux/macOS/BSD | 高 | LGPLv3 |
| BreeZip | 未提及（待验证） | RAR、ZIP、7Z、ISO、BZIP2、GZIP、TAR、XZ | Windows（Store） | 低/不明 | 闭源免费 |
| WinZip | ✓（ZIP 及套件内格式；细节待核） | ✓ | Win/Mac/Web | 高（商业） | 闭源商业 |
| ZipLark | ZIP(AES-256)、7z、tar | ZIP、RAR、RAR5、7z、tar、ISO、tar.*、ar/deb/ipk/rpm/cpio/xar/xip/cab 等 | Win/macOS/Linux | 中 | MIT（RAR 依赖 UnRAR） |
| Ziplyn | 自述 13 种：ZIP、7z、TAR、tar.gz/bz2/xz/zst/lz4、单流 gz/bz2/xz/zst/lz4 | 自述 22 种：上述 + RAR/RAR5、ISO、deb/ar/ipk/a、rpm/cpio、pkg/mpkg/xar/xip、cab(Store+MSZIP) | Win/macOS/Linux | 高（新项目） | MIT + Apache-2.0 依赖 + UnRAR |
| Keka | 7Z、ZIP、TAR、GZIP、BZIP2、XZ、LZIP、DMG、ISO、BROTLI、ZSTD、LRZIP、AAR、WIM | 7Z、ZIP、ZIPX、RAR、TAR…、EXE、CAB、WIM、MSI、IPA、XIP、APK、APPX、XPI、WPRESS 等 | macOS | 中 | 免费/付费；源码与许可待核 |
| BetterZip | ZIP、DMG、TAR、TGZ、TBZ、TXZ、TZ、Zstd、Brotli、7-Zip、XAR、ISO；RAR 需外部 CLI | 30+ | macOS | 中 | 闭源商业 |
| unar | ✗（只解压/列目录） | 广（RAR/7z/tar/zip 等） | Win/Linux/macOS CLI；GUI 仅 macOS | 中 | 待验证 |

### 4.2 体验、安全与商业化

| 竞品 | 预览 | 右键/壳集成 | 批处理/CLI | 包内编辑 | 加密 | 修复/恢复 | 广告/付费 |
|---|---|---|---|---|---|---|---|
| Bandizip | 图像预览（Pro；免费版是否含文本预览未验证） | Windows 11 右键、文件关联 | 待验证 | 待验证 | AES-256；密码管理器（Pro） | 修复压缩包（Pro）、密码恢复（Pro；企业版不含）、恶意软件扫描（Pro） | 免费/标准含广告；Pro ¥199；企业版 ¥133/台起 |
| 7-Zip | 未见官方说明 | Windows 壳集成、资源管理器菜单 | ✓ GUI + CLI | ✗ | AES-256（含加密头） | 未见官方「修复」功能；完整性测试有（待核） | 免费、无广告 |
| NanaZip | 未见官方说明 | Windows 11 现代菜单（MSIX）、文件管理器（WIP，待核） | 待验证（CLI 派生自 7-Zip） | ✗ | 继承 7-Zip AES-256 | 待验证 | 免费、无广告 |
| WinRAR | 内置查看器（待核） | Windows 壳集成 | ✓ `rar`/`winrar` CLI | ✗（待核） | AES-256、加密文件名、恢复记录 | ✓ 恢复记录/重建（官方功能，细节待核） | 付费买断；试用条款/价格待验证 |
| PeaZip | 待验证 | 部分（待验证） | ✓ 可导出 CLI 脚本 | 待验证 | AES/Twofish/Serpent + 密钥文件双因素；密码管理 | 未见官方说明 | 免费、无广告 |
| BreeZip | 未提及 | 未提及 | 未提及 | 未提及 | 未提及 | 未提及 | 免费；是否有内购/广告待验证 |
| WinZip | 待验证 | 待验证 | 企业部署/批量（待核） | 待验证 | AES-256-GCM、FIPS 140-3（企业）；IT 恢复密钥 | 待验证 | 订阅制；21 天试用；含 Ad Remover 组件（推断含广告） |
| ZipLark | 未提及 | 未提及（Tauri 桌面） | ✓ CLI（`--json`）+ MCP（写工具需 `--allow-write`） | ✓ in-place add/mv/rm（自述） | ZIP AES-256；RAR 加密头可读 | 完整性测试（test）；修复/恢复未见 | 免费开源、无广告；MCP 官方注册表收录 |
| Ziplyn | ✓ 文本/图片/hex、嵌套下钻、grep、diff、哈希清单 | ✓ Win 右键（Sparse MSIX 提供 Win11 顶层菜单；HKCU verbs）、macOS Quick Actions、Linux KDE/Nautilus 脚本 | ✓ CLI `ziplark` + MCP `ziplark-mcp` | 待验证 | ZIP/7z AES-256；读 ZipCrypto；密码本（zeroize，可选 DPAPI/Keychain/Secret Service） | 哈希/完整性检查；修复未见 | MIT、无遥测、无广告；捐赠可选 |
| Keka | 未提及 | Dock 拖放、默认解压器助手 | 待验证 | 未提及 | 7z AES-256；ZIP 传统 Zip 2.0（官网原文） | 未提及 | 官网免费下载；MAS 付费/捐赠；MAS 价格待验证 |
| BetterZip | ✓ Quick Look、图片/漫画全屏、Quick Look 扩展对所有人免费 | ✓ Finder 右键/工具栏、Share、Spotlight、Collect | ✓ 预设、AppleScript、Shortcuts、CLI、Automator、Hazel 等 | ✓ 原地增删改并保存 | AES-256、内置密码库与生成器 | 未提及（有校验和） | 买断 $35（个人，最多 5 台 Mac）；商业按台；30 天试用；无订阅（官网口径） |
| unar | ✗ | ✗ | ✓ CLI | ✗ | 可解压加密包（待核） | ✗ | 免费（GUI MacPaw）；许可待核 |

**矩阵结论（推断）**：Bandizip 在「预览/修复/密码管理」上的收费墙、7-Zip/NanaZip 在「预览/现代体验」上的空白、ZipLark/Ziplyn 在「CLI/MCP/检索/安全默认」上的新意，共同指向一个**以免费完整基础体验 + 跨平台一致 + 安全与检视能力为卖点**的定位。没有任何一个竞品同时做到：三平台 + 完整中文/CJK 体验 + 包内预览/检索 + 现代壳集成 + 无广告免费；这是本项目的窗口。

---

## 5. 定价与商业模式

| 竞品 | 价格/模式 | 关键条款（事实） | 来源 |
|---|---|---|---|
| Bandizip | Pro 单用户 **¥199 RMB**；Bandizip + Honeycam 组合 **¥350.40**（原价 ¥438，20% off） | 单 Pro 许可证最多同时运行在 **5 台 PC**（第 6 台注册会注销最早一台）；企业版按台授权、2 台起（版本比较页显示约 ¥133/台）；购买页说明用于「移除试用版中的广告并解锁 Pro 高级功能」；永久许可（license policy）；三大版本 Standard（免费）/ Pro / Enterprise | E02、E03、E04 |
| 7-Zip | 免费 | LGPL/BSD，可商用，无需注册付费 | E06、E07 |
| NanaZip | 免费开源 | MIT + 上游 7-Zip License 义务 | E10 |
| PeaZip | 免费开源 | LGPLv3；无广告；官网声明不收集用户数据 | E13、E14 |
| BreeZip | 免费 | 官网未提内购；Store 内购/广告待验证 | E22 |
| WinZip | 订阅：Standard / Pro / Ultimate 三档套件 + Enterprise 报价 | 21 天试用后阻止访问；30 天退款；典型 1 年订阅；Enterprise 量价；**具体数字页面未渲染，待验证** | E24 |
| WinRAR | 付费（买断/升级） | 官网首页未列价格；试用期与价格**待验证** | E11 |
| ZipLark / Ziplyn | 免费开源（MIT） | 无广告、无付费墙；可捐赠（Ziplyn 微信/支付宝） | E15、E19 |
| Keka | 官网免费下载；Mac App Store 付费或捐赠（PayPal $10/€10、加密货币） | MAS 版本与官网版本相同（官网口径）；MAS 售价本轮未取得（待验证） | E26 |
| BetterZip | 个人许可 **$35**，家庭最多 5 台 Mac；商业用途每台 Mac 一个许可；大版本升级 $15（v5 起）/ $20（v4 起）/ $25（更早）；30 天全功能试用、无订阅、30 天退款；也在 Setapp 提供 | 官网 | E28 |
| The Unarchiver | 免费（Mac App Store，MacPaw 分发） | 命令行 unar/lsar 单独提供 | E29、E30 |

**对定价的推断**
- 面向中国个人用户的直接锚点是 **¥199 买断、5 台设备**（Bandizip Pro），这决定了本项目若走付费，单用户定价上限约在 ¥100–200 区间才具竞争力；若走免费+捐赠/增值，则必须以「无广告 + 完整基础功能」形成口碑差异。
- 企业/团队授权（按台/按用户）是 WinZip、Bandizip Enterprise、BetterZip 共同验证的付费点，但需要签名、更新通道、集中策略、离线激活等能力，属于后期选项。
- 本阶段（研究与架构）不建议敲定定价；先验证「免费无广告」能否支撑维护（见 §11 风险 P-2）。

---

## 6. 许可与合规风险（事实为主）

### 6.1 竞品许可原文要点

1. **Bandizip**：闭源商业 EULA（本轮未抓 EULA 全文，待验证）；官网许可政策说明 Pro 单用户最多同时登录 5 台 PC、第 6 台注销最早一台；企业版按 PC；版本比较页列出 Standard/Pro/Enterprise 三版授权范围（含「Standard 可商用」口径，见 E01/E03）。商用部署需注意企业版授权。
2. **7-Zip**（E07 / E10 中抄录的 7-Zip License 原文）：`7z.dll` 主体 GNU LGPL；部分代码为「GNU LGPL with unRAR license restriction」；另有 BSD 3-clause（LZFSE 解压代码来自 Apple）；其余文件 GNU LGPL。**unRAR restriction 原文**：「The unRAR sources cannot be used to re-create the RAR compression algorithm, which is proprietary. Distribution of modified unRAR sources in separate form or as a part of other software is permitted, provided that it is clearly stated in the documentation and source comments that the code may not be used to develop a RAR (WinRAR) compatible archiver.」
3. **NanaZip**（E10）：自有代码 MIT；`NanaZip.Core\SevenZip` 等 7-Zip 衍生目录沿用 7-Zip License；项目图标 CC BY-ND 4.0（不得修改后再分发）；第三方库（BLAKE3、Brotli、GmSSL、Kanzi、littlefs、Lizard、LZ4、LZMA SDK、RHash、xxHash、zfsondisk、Zstandard、ZSTDMT 等）各自原许可。
4. **PeaZip**：LGPLv3（文档 GNU FDL）；官网自述不使用 WinRAR 代码创建 RAR（RAR 创建依赖已安装的 WinRAR）；安装包未签名但提供 SHA256。
5. **Ziplyn**：MIT（保留上游 doaipm 版权）；CPUI Apache-2.0 及其 NOTICE（渲染器源自 Winc）须随分发保留；RAR 解压使用官方 UnRAR C++（`unrar_sys`），受 UnRAR 许可约束；明确**不做 RAR 创建**。
6. **ZipLark**：MIT；README 声明 RAR 解压走官方 libunrar C API（非 MIT 代码），RAR 往返测试通过但受 UnRAR 许可约束，不得用于重建 RAR 压缩算法。
7. **unrar crate**（E38）：Rust 封装部分 MIT/Apache-2.0 双许可；内嵌 C/C++ 的 UnRAR 源码使用其自身许可（UnRAR restriction），静态链接并从源码构建 C++。
8. **WinRAR**：RAR 压缩算法专有；WinRAR 为付费商业软件（具体 EULA 条款本轮未抓取，待验证）。
9. **Keka**：仓库未声明许可（GitHub license=null）→ 不可假定可复用其代码或图标；免费下载≠开源。
10. **CPUI**：Apache-2.0；NOTICE 要求保留归属（渲染器源自 Winc）；Apache-2.0 含专利授权条款。

### 6.2 对本项目的合规结论（推断，非法律意见）

- **RAR 只读**可以走 `unrar` / 官方 UnRAR C++，但必须：(a) 在产品文档与源码注释中写明「相关代码不得用于开发 RAR 兼容压缩器」；(b) 随分发附带 UnRAR 许可文本；(c) 不尝试自行实现 RAR 压缩。建议请法务复核「文档与源码注释」的落地位置（README、关于页、第三方许可页、crate 源码头）。
- **RAR 解压必须可关闭/可替换**：把 `unrar` 放进独立的可选 crate/feature（例如 `archive-rar`），默认构建与 RAR 无关（若法务或分发场景需要），并避免 C++ 异常跨 FFI 边界。
- **7-Zip LGPL**：若直接链接 7-Zip 的 `7z.dll`/`.so`（LGPL），动态链接 + 提供可替换库即可；若静态链接 LGPL 代码或整段拷贝 7-Zip 源码进本项目，则触发 LGPL 的「允许用户以修改版替换库/重新链接」义务，商业分发会更复杂。**优先纯 Rust（sevenz-rust2、zip+lzma-rust2、lzma-rust2）**，7-Zip 组件作为「可选外部后端/动态加载」的备选。
- **NanaZip 代码参考**：可读其 MIT 部分，但 `NanaZip.Core\SevenZip` 等目录为 7-Zip 衍生代码，复制即带入 LGPL + unRAR restriction；图标 CC BY-ND 不可改。若只借鉴交互/打包经验，不复制代码，则风险低。
- **MIT/Apache/BSD 归属**：随分发保留版权与许可文本；Apache-2.0 需保留 NOTICE（CPUI、Winc 渲染器、其他 Apache 依赖）；不要使用 Bandizip / WinRAR / WinZip / NanaZip / ZipLark / Ziplyn 的名称、图标做暗示性背书（商标风险）。
- **ZLIB/zstd/bzip2/xz 的 C 库**：许可证各异（zstd 为 BSD-3/GPLv2 双许可，bzip2 类 BSD，XZ 工具/lib 为公有领域或 LGPL 混合——**具体以各仓库 LICENSE 为准，本轮未逐项核验，待验证**）；静态链接时一并做第三方许可清单（SBOM）。
- **专利**：RAR 压缩、部分 ZIP 方法（如 Deflate64、PPMd 等实现来源）及 7z 算法实现需确认无额外专利主张；纯 Rust 实现（lzma-rust2 移植自 Tukaani XZ for Java、sevenz-rust2 等）的来源与许可应逐 crate 审计（`cargo-deny` / `cargo-about`）。

---

## 7. 更新记录与用户评价

### 7.1 更新节奏（事实）

- **Bandizip**：v8.0（2026-12-10）引入深色模式、新图标、HiDPI，**取消 32 位操作系统支持并移除便携版**，图片查看器支持 AVIF，修复 WIM/CFB/符号链接安全问题，支持 DMG/PKG 解压；随后 v8.01（12-16）、v8.02（12-17）、v8.03（12-20）快速修补 → 项目维护极为积极。2025–2026 年安全修复密集：v7.40 修复 CVE-2025-8088（RAR 备用数据流相关），v7.38 修复 CVE-2025-33027，v7.46 修复多项 KVE，v7.47 修复 KVE-2026-2462（卸载程序任意代码执行）（E05）。
- **7-Zip**：26.06（2026-11-06）；长期节奏稳定（E06）。
- **NanaZip**：自 7.0 起滚动发布；7.0.1935.0（2026-12-18）同步 7-Zip 26.06 主线与 7-Zip ZS（Zstd/xxHash 1.6.0、LZ4 1.11.1、Lizard 2.2）；新增大量只读格式与 AI/LLM 披露政策（E09）。
- **ZipLark**：2026-06-15 建库，2026-12-26 仍有推送；GitHub 最新 v0.7.0，官网标 0.6.0（不一致，E17/E18）；36 stars、0 open issues。
- **Ziplyn**：2026-12-18 建库 → v1.1.1（2026-12-26）；127–128 stars、5 open issues（E19/E20；评审组注记 m00162）。
- **PeaZip** 11.5.0、**Keka** 1.6.8（2026-11-09 推送）、**BetterZip** 6、**WinRAR** 7.30、**WinZip** 订阅套件（E11/E13/E24/E26/E28）。
- **BreeZip**：官网版权年份停在 2022，未取得版本号/更新记录 → 维护活跃度存疑（待验证）（E22）。

### 7.2 用户评价（轶事证据，C 级，不可外推）

- 2025-02-14 小众软件论坛帖「最新版Bandizip已经出现弹窗广告」（https://meta.appinn.net/t/topic/66538 ；本轮抓取超时，仅据搜索摘要记录标题与日期）。**仅代表发帖者体验**；官方更新日志 v7.22 亦提及 Standard Edition 广告显示问题，可作为交叉印证，但仍不能推断所有用户都遇到弹窗。
- AlternativeTo 页面显示 Bandizip 评分 3.6、27 个评分、32 条评论（检索摘要，E43）：样本极小且自选择，不能当作普遍满意度。
- 7-Zip / NanaZip 的社区评价本轮未系统采集；GitHub 指标的客观事实：NanaZip 17.2k stars、428 open issues（2026-12-19 抓取），ZipLark 36 stars、0 open issues，Ziplyn 127 stars、5 open issues。**open issues 数量不代表质量**，只能说明关注度与待办规模。
- 未采集到 WinZip / WinRAR / BetterZip / Keka 的可靠评分或投诉样本；**待验证**，评审阶段如有余力可补应用商店/Trustpilot/Reddit 的带链接样本并标注日期与样本量。

### 7.3 对评价的解读（推断）

- 用户对 Bandizip 的核心不满集中在「广告/付费墙与免费版功能被切分」，而非格式能力；这支持「免费、无广告、基础功能完整」的定位。
- NanaZip 428 个 open issues 提示 7-Zip 衍生项目的维护负荷；本项目应把 issue triage 与回归测试预算纳入规划。
- ZipLark/Ziplyn 的 star 数低（36/127），说明「已有 Rust 竞品」尚未形成规模；窗口仍在，但也说明新工具获客难，需要明确发布渠道（Microsoft Store、Homebrew、winget、Flathub 等）。

---

## 8. Rust 压缩生态观察（截至 2026-12-29）

### 8.1 关键 crate 一览

| crate / 仓库 | 版本与许可（证据） | 绑定边界 | 能力与备注 | 链接 |
|---|---|---|---|---|
| `zip`（zip-rs/zip2） | master Cargo.toml: **9.10.1**，**MIT**，rust-version 1.89，edition 2024 | 纯 Rust 主逻辑；后端经 feature 选择：默认 `flate2/zlib-rs`（纯 Rust，含 unsafe）、`aes`/`hmac`/`pbkdf2`/`sha1`/`zeroize`（RustCrypto）、`bzip2`、`zstd`、`lzma-rust2`、`ppmd-rust`、`zopfli`、`deflate64` | 读/写 ZIP；特性含 `aes-crypto`、`bzip2`、`deflate64`、`deflate`、`lzma`、`ppmd`、`zstd`、`xz`、`zstd-rs`（`zstd/rust-backend`）；**必须 >= 9.0.0**（RUSTSEC-2026-0369） | https://github.com/zip-rs/zip2 、https://crates.io/crates/zip |
| `flate2`（rust-lang/flate2-rs） | main Cargo.toml: **1.2.0**，**MIT OR Apache-2.0**，MSRV 1.67 | 默认 `rust_backend` = `miniz_oxide`（纯 Rust、安全、无需 C 编译器）；可选 `zlib-rs`（纯 Rust、更快、含 unsafe）、`sirocco`、`zlib`/`zlib-ng`（C，libz-sys / zlib-ng） | DEFLATE/gzip/zlib 流式读写；推荐先 `rust_backend`，基准测试后再评估 `zlib-rs` | https://github.com/rust-lang/flate2-rs 、https://crates.io/crates/flate2 |
| `zstd`（gyscos/zstd-rs） | zip master 依赖 `^0.14.4`；crate 的 `rust-backend` 特性被 zip 的 `zstd-rs` 特性引用 | **默认仍是对 C zstd 的封装**（zstd-safe/zstd-sys，随源码编译 C）；Rust 后端存在但成熟度/默认值**待验证** | Zstandard 压缩/解压；许可证与后端细节本轮未取得 Cargo.toml（抓取超时），按 crates.io 常见声明为 MIT/Apache-2.0（**待验证**） | https://github.com/gyscos/zstd-rs 、https://crates.io/crates/zstd |
| `xz2` / `liblzma` | crates.io 描述：`xz2` 为 liblzma 绑定；`liblzma` 是从 xz2 分叉的 liblzma 绑定 | **C 绑定**（liblzma C 库）；`liblzma` 并非纯 Rust 重写（本轮检索结论，需以 crate 源码复核，待验证） | xz/lzma 流式读写；交叉编译需处理 liblzma | https://crates.io/crates/xz2 、https://github.com/alexcrichton/xz2-rs 、https://crates.io/crates/liblzma |
| `lzma-rust2`（hasenbanck/lzma-rust2） | crates.io 检索：**0.27.0**；描述「LZMA / LZMA2 / LZIP / XZ compression ported from 'tukaani xz for java'」；GitHub 描述「LZMA / LZMA2 in native Rust」 | **纯 Rust**（zip 的 `lzma`/`xz` 特性即依赖它） | 替代 xz2 的纯 Rust 路径；与 sevenz-rust2 同一作者（单点维护风险）；许可证本轮未抓取（待验证） | https://crates.io/crates/lzma-rust2 、https://github.com/hasenbanck/lzma-rust2 |
| `lz4_flex`（PSeitz/lz4_flex） | master Cargo.toml: **1.0.1**，**MIT**，rust-version 1.81，描述「Fastest LZ4 implementation in Rust, no unsafe.」 | **纯 Rust**，无 unsafe（crate 自述）；frame/block | LZ4 frame/block 压缩解压；zip 的 zstd 之外的 LZ4 需单独处理 LZ4 容器/旧格式 | https://github.com/PSeitz/lz4_flex 、https://crates.io/crates/lz4_flex |
| `bzip2`（rust-lang/bzip2-rs） | zip master 依赖 `0.6`（default-features=false，可选特性 `bzip2-rs` 启用 `bzip2/bzip2-sys`） | 通过 **bzip2-sys → C libbz2**；是否已有纯 Rust 默认后端**待验证** | bzip2 流式；C 工具链依赖需在 CI 处理 | https://github.com/rust-lang/bzip2-rs 、https://crates.io/crates/bzip2 |
| `sevenz-rust2`（hasenbanck/sevenz-rust2） | crates.io: **0.30.0**（2026-12-22），**Apache-2.0**，纯 Rust，edition 2024，**rust-version 1.93** | 纯 Rust；特性 `aes256`、`bzip2`、`compress`、`ppmd`、`util`（默认），可选 `deflate`(flate2)、`lz4`(lz4_flex)、`zstd`、`brotli`、`nt-time` | 7z 解压/压缩；下载量约 368 万（近 90 天 228 万）；维护者集中（hasenbanck），与 lzma-rust2 同作者；**MSRV 1.93 高于 zip 的 1.89 与 CPUI 的 1.89+，需统一工具链** | https://crates.io/crates/sevenz-rust2 、https://github.com/hasenbanck/sevenz-rust2 |
| `unrar`（muja/unrar.rs） | 封装部分 **MIT / Apache-2.0** 双许可；内嵌 C++ UnRAR 用其自身许可 | **C++ 绑定**（静态链接、从源码构建 C++）；不支持创建、不支持随机访问、不支持从文件描述符/字节流处理；仅解压/列表/测试/内存读取 | 官方 RARLAB UnRAR 代码的 Rust 高层封装，支持分卷、加密包；**RAR 只读** | https://github.com/muja/unrar.rs 、https://crates.io/crates/unrar |
| `tar`（Rust 生态） | 本轮未抓取（待验证） | 纯 Rust | TAR 容器读写事实标准 | https://crates.io/crates/tar |
| `ppmd-rust`、`zopfli`、`deflate64`、`lzma-rust2` | 未逐一抓取 | 均为 **纯 Rust**（zip manifest 声明） | ZIP 非常规方法兼容性 | https://crates.io/crates/ppmd-rust 、https://crates.io/crates/zopfli 、https://crates.io/crates/deflate64 |

### 8.2 观察与建议（推断）

1. **ZIP 主路径已经纯 Rust 化**：`zip` + `flate2(rust_backend/zlib-rs)` + RustCrypto AES + `lzma-rust2` + `ppmd-rust` + `zopfli` + `deflate64` 可覆盖 ZipCrypto、AES-256、ZIP64、Deflate/Deflate64/LZMA/PPMd/XZ/Zstd/BZIP2 等主流方法；`zip` 的默认特性已包含 `aes-crypto, bzip2, deflate64, deflate, lzma, ppmd, time, zstd, xz`（E34）。
2. **7z 目前依赖 `sevenz-rust2` 或 7-Zip 组件**：`sevenz-rust2` 0.30 支持压缩且纯 Rust、Apache-2.0，是本项目 7z 写读的首选候选；但它要求 Rust 1.93，且与 `lzma-rust2` 同一维护者，属于**单点维护风险**。Mozilla 之外的 7z 特性（加密头、分卷、固实块、NTFS 安全描述符、恢复记录）完整度需以测试套件验证（待验证）。
3. **C 绑定边界应集中在三处**：RAR 解压（`unrar`，许可 + C++ 工具链 + 内存安全）、Zstd（默认 C，可选 Rust 后端待验证）、BZIP2（C libbz2）。xz 建议用 `lzma-rust2` 而非 `xz2`。若「优先纯 Rust」，默认构建应启用 `zip` 的 `lzma/xz/ppmd` 与 `lzma-rust2`，把 `unrar`/`zstd(C)`/`bzip2(C)` 做成可关闭 feature，并记录每个 feature 的许可与工具链要求。
4. **安全**：`zip` 的 RUSTSEC-2026-0369（CVSS 9.1，符号链接权限穿越，<9.0.0 受影响）提醒我们：即使 crate 自身做了检查，应用层仍应自己实现「解压路径规范化校验 + 不跟随目标目录外符号链接 + Windows 保留名/ADS 过滤 + 解压限额」（Ziplyn README 也把这类护栏列为卖点，E19）。把 `cargo-deny`/`cargo-audit`/OSV 检测接入 CI，并在发布说明中披露安全修复（推断/建议）。
5. **版本与 MSRV 组合**（2026-12-29 抓取）：zip 9.10.1 MSRV 1.89；flate2 1.67；lz4_flex 1.81；sevenz-rust2 0.30.0 MSRV **1.93**；CPUI README 要求 1.89+；Ziplyn README 写 1.89+——若同时采用 sevenz-rust2 0.30，统一以 1.93+ 为 MSRV（或降级 sevenz-rust2，待评估）。
6. **生态待验证项**：`zip` crates.io 最新发布版是否已是 9.10.1（master manifest 为准）；RUSTSEC-2026-0369 之外是否还有 2026 年 `zip` 公告（评审组注记「0369 等」）；`zstd` rust-backend 是否可用于生产；`bzip2` 纯 Rust 后端；`lzma-rust2` 许可证；`tar` crate 许可；`sevenz-rust2` 7z 特性矩阵与性能。

---

## 9. CPUI 专项评估（架构相关，非竞品）

> 依据：CPUI 仓库元数据、README（dev 分支）、v0.4.3 发布说明、Ziplyn README 的实际使用方式；访问 2026-12-29。

### 9.1 事实清单

- 项目：`DEEIX-AI/cpui`，Apache-2.0；README 自述「Native desktop apps in Rust, rendered on the CPU」；默认分支 `dev`；创建于 **2026-11-28**，2026-12-29 仍有推送；**3,055 stars / 183 forks / 284 commits**（API 数）或 README 徽标口径；33 open issues、13 open PRs；最新发布 **v0.4.3（2026-12-21）**。
- v0.4.3 变更：修复 Windows 文本渲染（sRGB 字形混合、hinting、GDI softbuffer 呈现、移除 D3D11）、修复 X11 XIM 下 CJK 输入法 panic（#578、#579）（E33）。
- README 声明平台：macOS 13 **Verified**、Windows 10 **Verified**、Linux glibc 2.28 **Verified**、iOS 16 Experimental（模拟器验证）、Android 8 (API 26) Experimental（模拟器验证）。Windows/macOS/Linux 均要求 Rust 1.89+。
- README 声明原生能力：通过 OS 接口实现窗口、IME、剪贴板、文件对话框、无障碍（AccessKit 感谢名单）。控件表含 Text/Icon/Image/Avatar/Badge/Alert/Kbd/Skeleton/Spinner/Progress/Empty；Button/Toggle/Toggle Group/Checkbox/Radio/Switch/Slider/Range Slider/Color Picker/Number Input/Text Input/Textarea/Select/Combobox/Date Picker/Calendar/Tabs/Sidebar Item/Collapsible/Accordion；Field/Form；**List、Table、Tree**；Popover/Dialog/Sheet/Drawer/Alert Dialog/Dropdown Menu/Context Menu/Menu Bar/Toast/Tooltip；Row/Column/Flow/Grid/Stack/Available Width/Container/Card/**Resizable**/**Scroll**/Overlay/Separator/Spacer；Canvas/Custom。
- 设计/性能：立即模式；链式样式；light/dark 主题；CPU 渲染、无 GPU 依赖；空闲不重绘 + 局部重绘；自述 800×600 全帧约 0.1 ms、10 万行滚动约 0.2 ms/帧、空闲 28 MB、hello 示例 3 MB 可执行。**均为项目自述，未独立复现（B）**。
- 使用样本：Ziplyn（2026-12-18 建库）自述基于 `ziplark-core` + CPUI 0.4 构建桌面端，实现了快速预览、拖放导出（DragOut）、密码本、右键菜单集成等（E19）。这是目前唯一可核实的 CPUI 生产样本。
- 归属：README 致谢含 GPUI、shadcn/ui、SwiftUI、Tailwind CSS、HarfRust、Skrifa、zeno、winit、softbuffer、AccessKit；渲染器从 Winc 拆出；随分发需保留 Apache-2.0 与 NOTICE（评审组注记 m00191）。

### 9.2 对 CPUI 的判断（推断）

- **可用性**：控件覆盖足以做压缩管理器主界面（Table/Tree/List/Scroll/Resizable/Dialog/Context Menu/Toast 均有）；但**控件列表中没有独立 Drag & Drop 控件**，Ziplyn 的拖放是自实现（`DragOut`），本项目需要自研拖入/拖出与文件管理器集成；i18n 只有指南、默认语言包覆盖未证实；无障碍基于 AccessKit 但实际支持范围需实测。
- **成熟度**：0.x 阶段、约 1 个月大、单一组织主导；v0.4.3 集中修 Windows 文本渲染与 X11 中文输入崩溃，说明 **CJK/IME 与 Windows 呈现是近期主要短板**。对中文用户而言这是核心路径，必须在立项前做 PoC（中文输入、中文文件名显示、缩放、多显示器、大列表滚动、拖放、右键）。
- **建议**：采用「引擎（archive-core）— 应用层（命令/状态）— 壳（CPUI）」分层；壳只依赖应用层接口；锁定 CPUI 0.4.x 版本并在 CI 定期评估升级；保留 Tauri/egui/原生壳的替代路径。若 CPUI 后续版本破坏性变更频繁，替换成本主要在 UI 层而非引擎层。
- **许可证**：Apache-2.0（含专利授权）对商业闭源友好；须保留 NOTICE、LICENSE 及 Winc 归属声明；不要移除 UI 中的第三方许可页。

---

## 10. 机会点与差异化建议（3–5 条）

| # | 机会点 | 证据与强度 | 差异化建议 | 风险/备注 |
|---|---|---|---|---|
| O1 | **免费基础体验完整、无广告、不做功能阉割** | Bandizip 购买页「移除试用版中的广告，并解锁 Pro 高级功能」；更新日志 v7.22 提及 Standard Edition 广告；论坛帖（C）；7-Zip/NanaZip/PeaZip 均免费无广告（A） | 免费版即含预览、校验、批处理、右键、AES；不投放广告、不弹窗、不锁基础功能；Pro/捐赠仅作为可选支持（如团队策略、云备份、高级修复） | 免费模式的持续维护成本（P-2）；避免「用免费换数据/广告」的信任透支 |
| O2 | **把「检视」做成免费默认能力：预览 + 包内搜索 + 校验/差异 + 安全解压** | Bandizip 图像预览/修复属 Pro（A）；7-Zip/NanaZip 无预览（A/未提及）；Ziplyn 自述预览/grep/diff/哈希且作为卖点（B）；ZipLark CLI+MCP（B） | v1 即提供文本/图片/hex 预览、包内全文检索（ZIP/7z/TAR 元数据索引 + 解压流式搜索）、SHA-256/CRC 清单、跨压缩包差异、ZIP Slip/符号链接/ADS/炸弹限额护栏；把「安全解压报告」做成可视化 | 大包索引与内存/CPU 预算需实测；搜索需处理编码（GBK/UTF-8 混用）与压缩炸弹；不能只依赖 `zip` crate 的默认行为（RUSTSEC-2026-0369） |
| O3 | **跨平台一致性：Win11 现代右键 + macOS Quick Actions/Quick Look + Linux 文件管理器脚本 + 便携分发** | NanaZip 仅 Windows（A）；7-Zip 官方无 macOS/Linux GUI（A）；Bandizip 无 Linux 版、macOS 为独立产品（A）；Bandizip v8.0 移除便携版（A，E05）；Ziplyn 同时打包 Store/NSIS/MSI/dmg/deb/AppImage 并做三平台右键（B） | 安装包矩阵（Windows：Store + 安装器 + 便携 zip；macOS：dmg + notarization；Linux：AppImage/deb + KDE/Nautilus 脚本）；Win11 右键用 Sparse MSIX 或安装器注册，兼容 Win10 经典菜单；保持便携模式 | 分发与签名成本（EV 证书、macOS 公证、Store 审核）；Linux 桌面环境碎片化；「便携」与自动更新/安全补丁矛盾 |
| O4 | **安全与隐私默认：离线、无遥测、可审计、更新仅查 GitHub Releases** | Ziplyn README 自述无遥测、仅 GET GitHub Releases（B）；PeaZip 声明不收集用户数据（A）；Bandizip 2025–2026 多次安全修复（A）；RUSTSEC-2026-0369（A） | 默认不上传任何文件名/内容；更新检查可关闭并提供校验签名；开源可审计（或源码可得）；发布 SBOM 与第三方许可；CI 跑 cargo-audit/OSV；安全修复快速通道与公告 | 开源与商业收费的张力；供应链攻击面（crates、更新通道）；「无遥测」需要代码级证明才能被信任 |
| O5 | **自动化与脚本：CLI + 批处理 + MCP 面向开发者/团队** | PeaZip 可导出 GUI 任务为 CLI 脚本（A）；BetterZip 预设 + AppleScript/Shortcuts/CLI（A）；ZipLark/Ziplyn 的 CLI + MCP（B） | 提供稳定 CLI（`--json`、退出码、可脚本批处理）+ 可选 MCP server（读工具默认、写工具显式开启），把「批量压缩/解压/校验/格式转换」做成可编程流水线 | 早期会分散 UI 打磨资源；MCP 安全边界（写工具需 `--allow-write` 式授权）；CLI 兼容性承诺 |

**优先序建议（推断）**：O1 + O2 为「为什么用户要迁移」的核心；O3 为「为什么是我们而不是 7-Zip/NanaZip」的跨平台答案；O4 为长期信任与 B 端卖点；O5 后置到引擎/CLI 稳定之后。

---

## 11. 风险清单与待验证项

### 11.1 风险清单

| 类别 | 风险 | 依据/触发 | 等级（推断） | 缓解建议 |
|---|---|---|---|---|
| 技术 | 7z 写入/固实/分卷/加密头/恢复记录等特性完整度不足，与 Bandizip/7-Zip 互通出错 | `sevenz-rust2` 特性表有限；MSRV 1.93；单维护者 | 高 | 建格式互通测试矩阵（对 7-Zip/Bandizip/WinRAR 产物做 round-trip）；必要时保留 7-Zip 组件为可选后端（LGPL 合规） |
| 技术 | 解压路径穿越/符号链接逃逸/Windows ADS/保留名/压缩炸弹 | RUSTSEC-2026-0369（CVSS 9.1）；Bandizip 多次 CVE/KVE | 高 | 应用层自研路径校验与限额；不跟随符号链接；对 `zip` >= 9.0.0 并持续审计；模糊测试 + 恶意样本回归 |
| 技术 | RAR 仅只读、C++ 封装的内存安全与跨平台交叉编译 | `unrar` README（静态链接、源码构建 C++、无随机访问/流式） | 中 | 独立可选 crate/feature；CI 三平台构建矩阵；对 RAR 解析做 fuzz；产品文案明确只读 |
| 技术 | CPUI 年轻、Windows 文本渲染与 CJK IME 近期才修复、缺拖放控件 | CPUI v0.4.3 发布说明；README 控件表；1 个月项目史 | 高 | PoC 验证中文输入/渲染/大列表/拖放；锁定版本；壳可替换；预留自研控件成本 |
| 技术 | MSRV 冲突（zip 1.89 / flate2 1.67 / lz4_flex 1.81 / sevenz-rust2 1.93） | 各 Cargo.toml | 低 | 统一工具链（≥1.93 或弃用 sevenz-rust2 0.30）与 CI 矩阵 |
| 许可 | UnRAR restriction 的文档/源码声明义务与随包分发 | 7-Zip License 原文；unrar.rs README；ZipLark/Ziplyn 均声明只读 | 高 | 法务复核；产品「关于/第三方许可」与 crate 源码头双处声明；不实现 RAR 创建 |
| 许可 | LGPL（7-Zip）静态链接或源码拷贝触发重链接义务 | 7-Zip License；NanaZip License | 中 | 优先纯 Rust；如用 7-Zip 组件则动态加载并保留可替换性；复制 NanaZip 时只取 MIT 部分（不碰 SevenZip 目录） |
| 许可 | Apache-2.0 NOTICE / MIT / BSD / CC BY-ND 归属遗漏；图标/名称商标风险 | CPUI NOTICE（Winc）；NanaZip 图标 CC BY-ND；各厂商商标 | 中 | `cargo-deny` + `cargo-about` 生成第三方许可清单；避免使用竞品名称/图标做暗示性背书 |
| 许可 | zstd（C 库）/ liblzma / libbz2 的许可与静态链接义务未逐项确认 | §8 待验证项 | 中 | 冻结依赖前逐 crate 抓 LICENSE；锁定版本并生成 SBOM |
| 产品 | 免费模式难以支撑长期维护；定价高于 Bandizip ¥199 缺乏竞争力 | Bandizip 价格（A）；WinZip/BetterZip 订阅/买断 | 中 | 早期不做重商业承诺；设计可选付费点（团队版、云端、修复/恢复、优先支持）；评估捐赠/赞助 |
| 产品 | 用户从 Bandizip 迁移的切换成本：默认程序设置、右键习惯、密码记忆、Store 信任 | Bandizip 用户基数与 Windows 默认程序机制（推断） | 中 | 导入向导（检测已装 Bandizip/7-Zip 设置）、一键设为默认、首次运行引导、透明卸载 |
| 产品 | 渠道与签名：Microsoft Store、EV 证书、macOS 公证 | Ziplyn README 的打包矩阵 | 中 | 尽早准备代码签名/公证/Store 上架流程（周期长） |
| 安全 | 供应链（crates、构建脚本、更新通道）与更新被劫持 | `zip` 公告；C 库依赖增多 | 中 | 最小依赖集、锁文件、依赖审计、可复现构建、更新签名与 HTTPS 固定 |
| 安全 | 包内预览/搜索触发自动解压不可信内容（图片解码器、文本编码检测、炸弹） | 推断 | 中 | 预览走受限解码（尺寸/像素/内存上限）、隔离进程可选；搜索限额 |
| 维护 | 单维护者 crate（sevenz-rust2、lzma-rust2）与上游 UnRAR 更新脱节 | crates.io/GitHub 作者同一人；unrar.rs 需同步 RARLAB 源码 | 中 | 评估 fork 预案；跟踪上游 CVE；订阅 crate releases；tests fixtures 自持 |
| 维护 | 格式漂移（RAR 新版本、ZIPX 新方法、ZIP AES 变体、Win11 右键协议变更） | 推断；Bandizip v8 更新显示兼容性修复频繁 | 中 | 格式测试集 + 年度兼容性回归；关注 7-Zip/NanaZip/RARLAB 发布 |

### 11.2 待验证项（本轮未取得一手证据）

1. WinRAR 的具体价格、试用条款、EULA 要点；WinRAR 内置查看器/修复记录/加密头等功能的官方原文。
2. WinZip 的具体订阅价格（网页价格未渲染）、各套件功能清单原文、是否确有广告/内购；CLI/批处理与修复能力。
3. Keka 的 Mac App Store 售价；GitHub 仓库许可与源码范围（是否开源）；Keka 是否有 CLI/预览/右键。
4. BreeZip 的版本号、更新记录、Microsoft Store 评分/内购/广告情况；是否支持创建归档。
5. Bandizip 的 CLI、包内编辑、文本预览是否免费版可用；Bandizip for Mac 的功能与定价；EULA 全文；「Standard 可商用」原文。
6. NanaZip 的 CLI 能力、是否支持修复/恢复、ZS 扩展的精确格式清单、文件管理器状态。
7. ZipLark：官网 0.6.0 与 GitHub v0.7.0 的差异；是否有预览；发布版本与更新频率；CLI 写工具默认禁用是否可绕过。
8. Ziplyn：v1.1.1 发布说明与各平台安装包实测；自述性能（9.2 MiB 二进制、16 MiB RSS、100k 行索引 467 ms 等）未复现；`ziplyn` 与 crates.io 同名项目的消歧（评审组注记 m00162）。
9. Rust 生态：`zip` crates.io 最新版是否 9.10.1；RUSTSEC-2026-0369 之外 2026 年 `zip` 公告（评审组注记「0369 等」）；`zstd` `rust-backend` 成熟度与许可；`bzip2` 是否默认纯 Rust；`lzma-rust2` 许可；`tar` crate 许可与维护；`sevenz-rust2` 的 7z 互通测试与性能；`unrar` crate 当前版本与内置 UnRAR 版本。
10. CPUI：i18n 语言包覆盖；无障碍实际支持；拖放；Windows 高 DPI/多显示器；macOS 公证与 Linux 发行要求；0.4 → 1.0 的路线与 API 稳定性承诺；Winc NOTICE 的精确文本。
11. 用户评价：WinRAR/WinZip/BetterZip/Keka 的带链接、带日期、带样本量的评分或投诉；7-Zip/NanaZip 社区反馈的可靠来源。当前仅 Bandizip 有两条轶事证据（C）。
12. `unar`/The Unarchiver 的源码许可与支持格式清单；用户所指「unarak」是否为 `unar`。

---

## 12. 证据链接表

> 访问日期均为 2026-12-29（Asia/Hong_Kong）。强度：A=官方一手；B=官方仓库元数据/README 自述/评审组交叉注记；C=社区轶事；待验证=未取得。

| ID | 证据 | 链接 | 强度 | 用于 |
|---|---|---|---|---|
| E01 | Bandizip 官网（产品、功能、版本 v8.03，2026-12-20） | https://www.bandisoft.com/bandizip/ | A | §1、§3、§4 |
| E02 | Bandizip 购买页（¥199、¥350.40 组合、移除试用版广告、5 台 PC） | https://www.bandisoft.com/bandizip/buy/ | A | §5、§6 |
| E03 | Bandizip 版本比较页（Standard/Pro/Enterprise；企业版 ¥133/台、2 台起；功能差异） | https://www.bandisoft.com/bandizip/help/edition-comparison/ | A | §5、§6 |
| E04 | Bandizip 许可政策（单用户 5 台、第 6 台注销最早；企业按台） | https://www.bandisoft.com/bandizip/help/license-policy/ | A | §5、§6 |
| E05 | Bandizip 更新记录（v8.0–v8.03 日期与变更；v7.22 广告修复；v7.40 CVE-2025-8088；v7.47 KVE-2026-2462 等） | https://www.bandisoft.com/bandizip/history/ | A | §1、§4、§7 |
| E06 | 7-Zip 官网（26.06，2026-11-06；格式列表；窗口/壳集成；87 语言；XP–11） | https://www.7-zip.org/ | A | §3、§4、§7 |
| E07 | 7-Zip License 全文（LGPL + unRAR restriction + BSD 3-clause） | https://www.7-zip.org/license.txt （另见 E10 抄录） | A | §6 |
| E08 | NanaZip GitHub 仓库（README、发布入口） | https://github.com/M2Team/NanaZip | A | §3、§7 |
| E09 | NanaZip 7.0.1935.0 发布页（2026-12-18，滚动发布，同步 26.06/ZS，只读格式） | https://github.com/M2Team/NanaZip/releases/tag/7.0.1935.0 | A | §3、§7 |
| E10 | NanaZip License.md（自有 MIT；7-Zip 衍生部分 7-Zip License；图标 CC BY-ND 4.0；第三方库清单） | https://github.com/M2Team/NanaZip/blob/main/License.md | A | §6 |
| E11 | WinRAR 官网（WinRAR 7.30；Win 10/11；500M+ 用户；40+ 语言） | https://www.win-rar.com/ | A | §3、§7 |
| E12 | PeaZip 官网（11.5.0；LGPLv3；写格式；RAR 解压/创建限制；AES/Twofish/Serpent 双因素；无广告/不收集数据；导出 CLI） | https://peazip.github.io/ | A | §3、§4、§5 |
| E13 | PeaZip GitHub 仓库（LGPLv3，Lazarus/FreePascal） | https://github.com/peazip/PeaZip | A | §3、§6 |
| E14 | ZipLark GitHub 仓库（MIT；Tauri 2；Rust core；CLI/MCP；格式；RAR 经 libunrar；in-place add/mv/rm；安全护栏） | https://github.com/zhitongblog/ziplark | A | §3、§4、§6 |
| E15 | ZipLark README（原始） | https://raw.githubusercontent.com/zhitongblog/ziplark/main/README.md | A | §3、§4 |
| E16 | ZipLark 官网（版本 0.6.0，与 GitHub v0.7.0 不一致） | https://ziplark.com | B | §3、§7、§11 |
| E17 | ZipLark GitHub API 元数据（2026-06-15 创建；2026-12-26 推送；36 stars、1 fork、0 open issues、MIT） | https://api.github.com/repos/zhitongblog/ziplark | B | §3、§7 |
| E18 | Ziplyn GitHub 仓库（MIT；Rust + CPUI + ziplark-core；22 读/13 写；预览/grep/diff/哈希；密码本；安全护栏；打包矩阵；无遥测） | https://github.com/Astral-Yang/ziplyn | A | §1、§3、§4、§6 |
| E19 | Ziplyn README.en.md（原始；功能、性能自述与平台矩阵） | https://raw.githubusercontent.com/Astral-Yang/ziplyn/main/README.en.md | A（性能为 B 自述） | §3、§4、§8 |
| E20 | Ziplyn GitHub API 元数据（2026-12-18 创建；2026-12-27 推送；127 stars、6 forks、5 open issues、MIT） | https://api.github.com/repos/Astral-Yang/ziplyn | B | §3、§7 |
| E21 | 评审组交叉注记（m00162：Ziplyn v1.1.1 2026-12-26；crates.io 同名 `ziplyn` 为不同项目；Ziplark 官网/GitHub 版本不一致；Bandizip 价格；unrar/zip 许可与 RustSec） | 评审员 review/notes 分支（Lead 转述） | B | §3、§7、§8、§11 |
| E22 | 评审组交叉注记（m00191：Ziplyn README 22/13、RAR 只读、CPUI 0.4 + ziplark-core、DragOut/密码本/右键/安全护栏/平台矩阵；CPUI Apache-2.0 NOTICE 渲染器源自 Winc） | Lead 转述的一手 fetch 结果 | B | §3、§9 |
| E23 | BreeZip 官网（Windows 免费解压；Store 分发；解压格式；版权 2020–2022） | https://breezip.com/ | A（自述） | §3、§4、§5、§7 |
| E24 | BreeZip Microsoft Store 入口（页内链接，未验证商店页内容） | https://www.microsoft.com/store/apps/9PB13JL37ZV4 | 待验证 | §11 |
| E25 | WinZip 价格页（三档订阅套件、Enterprise 报价制、21 天试用、30 天退款、AES-256-GCM/FIPS 140-3/IT 恢复密钥、Ad Remover 组件） | https://www.winzip.com/en/pricing/ | A（价格数字未渲染） | §3、§4、§5 |
| E26 | Keka 中文官网（v1.6.8；免费下载/MAS 购买/捐赠；平台与格式；拖放；AES-256/Zip 2.0；分卷；KekaExternalHelper） | https://www.keka.io/zh-cn/ | A | §3、§4、§5 |
| E27 | Keka GitHub 仓库与 API 元数据（7,848 stars、312 forks、276 open issues、2026-11-09 推送、license=null） | https://github.com/aonez/Keka ／ https://api.github.com/repos/aonez/Keka | B | §3、§6 |
| E28 | BetterZip 购价页（$35 个人 5 台 Mac；商业按台；30 天试用无订阅；升级 $15/$20/$25；30 天退款；Setapp；功能与集成） | https://macitbetter.com/buy/ ／ https://macitbetter.com/ | A | §3、§4、§5 |
| E29 | The Unarchiver 命令行工具页（unar/lsar 可在 macOS/Windows/Linux；无其他平台 GUI） | https://theunarchiver.com/command-line | B（搜索摘要） | §3、§4 |
| E30 | MacPaw The Unarchiver 产品页（4.3.9，2025-03-18，搜索摘要） | https://macpaw.com/the-unarchiver | B/C | §3、§7 |
| E31 | CPUI GitHub 仓库与 API 元数据（Apache-2.0；2026-11-28 创建；2026-12-29 推送；3.1k stars、284 commits、33 open issues；v0.4.3） | https://github.com/DEEIX-AI/cpui | A/B | §3、§9 |
| E32 | CPUI README（平台矩阵、控件全表、原生能力、性能自述、致谢） | https://raw.githubusercontent.com/DEEIX-AI/cpui/dev/README.md | A（性能为 B） | §9 |
| E33 | CPUI v0.4.3 发布说明（Windows 文本渲染修复；X11 XIM CJK IME panic 修复 #578/#579） | https://github.com/DEEIX-AI/cpui/releases/tag/v0.4.3 | A | §9 |
| E34 | `zip` master Cargo.toml（9.10.1、MIT、MSRV 1.89、特性与依赖、默认特性） | https://raw.githubusercontent.com/zip-rs/zip2/master/Cargo.toml | A | §8 |
| E35 | RustSec RUSTSEC-2026-0369（CVSS 9.1；symlink 权限穿越；修复 >=9.0.0；GHSA-4684-h2q9-2vcp） | https://rustsec.org/advisories/RUSTSEC-2026-0369.html | A | §1、§8、§11 |
| E36 | `flate2` main Cargo.toml（1.2.0、MIT OR Apache-2.0、MSRV 1.67、后端特性） | https://raw.githubusercontent.com/rust-lang/flate2-rs/main/Cargo.toml | A | §8 |
| E37 | `lz4_flex` master Cargo.toml（1.0.1、MIT、MSRV 1.81、无 unsafe 自述） | https://raw.githubusercontent.com/PSeitz/lz4_flex/master/Cargo.toml | A | §8 |
| E38 | `unrar` README（封装 RARLAB UnRAR C 库；仅解压/列表/测试；不支持创建/随机访问/流式；静态链接并构建 C++；封装 MIT/Apache-2.0，内嵌 C/C++ 用自身许可） | https://raw.githubusercontent.com/muja/unrar.rs/master/README.md | A | §1、§6、§8 |
| E39 | `sevenz-rust2` crates.io（0.30.0，2026-12-22；Apache-2.0；纯 Rust；MSRV 1.93；特性；下载量） | https://crates.io/crates/sevenz-rust2 ／ https://github.com/hasenbanck/sevenz-rust2 | A | §8 |
| E40 | `zstd` crate / zstd-rs（C 绑定；zip manifest 引用 `zstd/rust-backend`；许可与后端细节待验证） | https://github.com/gyscos/zstd-rs ／ https://crates.io/crates/zstd | B/待验证 | §8 |
| E41 | `bzip2` crate / bzip2-rs（C libbz2 绑定；后端细节待验证） | https://github.com/rust-lang/bzip2-rs ／ https://crates.io/crates/bzip2 | B/待验证 | §8 |
| E42 | `xz2` / `liblzma` crates（liblzma 绑定；`liblzma` 自述为 xz2 分叉的绑定） | https://crates.io/crates/xz2 ／ https://crates.io/crates/liblzma ／ https://github.com/alexcrichton/xz2-rs | B | §8 |
| E43 | `lzma-rust2`（crates.io 0.27.0；LZMA/LZMA2/LZIP/XZ 移植自 Tukaani XZ for Java；GitHub 描述 native Rust） | https://crates.io/crates/lzma-rust2 ／ https://github.com/hasenbanck/lzma-rust2 | B | §8 |
| E44 | AlternativeTo Bandizip 页面（3.6/5，27 个评分、32 条评论；搜索摘要） | https://alternativeto.net/software/bandizip/about/ | C | §7 |
| E45 | 小众软件论坛帖「最新版Bandizip已经出现弹窗广告」（2025-02-14；抓取超时，仅搜索摘要） | https://meta.appinn.net/t/topic/66538 | C | §7 |

---

## 13. 修订记录

| 版本 | 日期 | 修改内容 | 作者 |
|---|---|---|---|
| v1 | 2026-12-29 | 首次独立交付：执行摘要与可行性判断、12 个竞品 + CPUI 框架、功能矩阵、定价/许可/合规、更新与评价、Rust 生态、CPUI 专项、5 条机会点、风险与待验证项、45 条证据链接 | 竞品分析员 A |

> 评审后的修订将记录于同目录 `REVISION.md`，并在此表追加行。
