# 竞品分析（分析员 B · 独立 v1）

- 文档分支：`docs/analysis-b`（worktree：`D:\Code\ZIP\.worktrees\analysis-b`）
- 议题：用 Rust 构建跨平台桌面压缩工具，替代 Bandizip——竞品、定价、许可、生态与机会判断
- 访问/取证日期：**2026-12-29**（除注明外，所有链接均于该日访问）
- 独立性声明：本文在未阅读分析员 A 草稿、架构师设计的前提下完成；证据均来自官方页面、官方仓库/发布页、crates.io API、RustSec 公告库等一手或准一手来源。全部链接、访问日期与证据强度见 [evidence.md](./evidence.md)。
- 标注约定：**事实**=有一手证据；**推断**=基于事实的判断；**轶事**=单条用户 issue/评论/评分，不代表普遍情况；**待验证**=本轮未取得可靠一手证据。

---

## 1. 执行摘要与可行性判断

**一句话结论：用 Rust 做跨平台桌面压缩工具在技术上可行，但“替代 Bandizip”不能靠做“又一个 7-Zip 皮肤”，而要靠三件事：现代跨平台 UI/工作流、安全可审计的解压写入层、诚实可持续的商业模式。**

关键发现（均为事实，链接见 evidence）：

1. **Bandizip 自己就是最强对标，也是移动靶。** 免费标准版含广告，Pro ¥199（单用户 5 台 PC），企业版 ¥133/台（2 台起）；Pro 的核心卖点正是去广告、压缩包内预览/修复、密码恢复等。一个月内发布 8.0 → 8.01 → 8.02 → 8.03（2026-12-10 ~ 12-20），且近几个版本连续修复安全漏洞。产品上它已支持压缩包内直接编辑 ZIP/ZIPX、Windows 11 新右键菜单、AES-256+文件名加密、40+ 解压格式（[E01–E05]）。
2. **“免费 + 广告”是 Bandizip 最大的可攻击面。** 官方购买页文案明示“购买许可证以移除试用版中的广告”；这给新进入者留下“核心功能永久免费、绝无广告、可选买断/赞助”的定位空间。用户对广告的厌恶程度是推断，需问卷或商店评论抽样验证。
3. **跨平台一致体验仍是空白。** 7-Zip、NanaZip、WinRAR、BreeZip、WinZip 基本以 Windows 为主；Keka、BetterZip 仅 macOS；PeaZip 真正跨平台但技术栈为 FreePascal/Lazarus；ZipLark/Ziplyn 是仅数月大的 Rust 新秀（GitHub 分别 ~36★ 和 ~128★，诞生于 2026 年年中/年末）。尚无“成熟 + 原生感 + 三平台一致”的 Rust 产品（推断，基于矩阵）。
4. **Rust 生态足以支撑 MVP，但“纯 Rust”只对 ZIP/TAR/7z 主路径近似成立。** `zip`/`flate2`/`sevenz-rust2` 等可用；RAR 解压只能走 UnRAR C/C++ 绑定（`unrar` crate 明确是 C 库包装），RAR 创建受 UnRAR restriction 与 RAR 许可明确禁止；`xz2` 停更于 2022，`liblzma` 为接续分支；`zstd`/`lz4` 本质是 C 库绑定。2026 年 10 月 `zip` crate 一次性披露多枚 RustSec 漏洞（符号链接/权限/路径穿越/DoS/ZipCrypto 之外的 AES 认证问题），**说明“解压安全”必须由应用自身的写入层兜底，不能只信库的 `extract()`**。
5. **许可与商标是硬约束，不是文档尾注。** 7-Zip 主体 LGPL 且部分代码带 unRAR restriction；NanaZip 为 MIT+7-Zip 许可+CC BY-ND 资源混合；WinRAR 为专有 EULA（40 天试用、单机许可、禁止克隆/逆向/用 UnRAR 重建 RAR 压缩）；Keka 仓库根目录未见 LICENSE 文件（本轮检查，许可状态待核实）。若我们 LGPL 链接、使用 UnRAR、或重命名/兼容 RAR，需要法务级审查。
6. **赛道拥挤但仍有清晰机会点**：广告-free 的诚实免费、跨平台一致 + 原生壳集成、压缩包内“读-改-写”与快速预览、大归档/巨量条目性能与可取消、安全透明（签名发布、SBOM、更新通道）。详见第 7 节。

**对“替代 Bandizip”的可行性判断：**

| 维度 | 判断 | 依据 |
|---|---|---|
| 功能追平（ZIP/7z/TAR/RAR 读） | 2–4 人月可到“日常可用” | Rust 生态与现有新秀已验证基本能力；但 RAR 创建、修复、密码恢复、智能解压、40+ 格式的长尾需另行投入 |
| Windows 壳集成与打包 | 难点被低估 | Win11 新右键菜单、MSIX/签名、单实例、更新通道都需要专门工程（Bandizip 8.0x 专门修右键菜单问题；NanaZip 同类 issue 有 51 条评论） |
| 跨平台原生体验 | 有机会但 UI 框架有风险 | Ziplyn 已用 CPUI 0.4 验证 Windows/macOS/Linux 基本可用；CPUI 仍为 0.4.x（2026-11 才 0.1.0），API 变动风险高 |
| 安全/合规 | 高门槛，也是差异化点 | `zip` crate RustSec 公告、7-Zip/Bandizip 高频 CVE 修复、各类许可限制 |
| 商业可持续 | 待验证 | Bandizip 广告+Pro+企业版三线；2026 年用户对订阅制/广告容忍度需要实证 |

> 结论：**“可用替代品”可行；“一年内全面替代 Bandizip 且纯 Rust”不可行**。建议以“三平台一致的免费无广告内核 + 可选买断 Pro（修复/批量/密码恢复等）+ 安全透明”切入。

---

## 2. 竞品总览（11 个核心竞品 + 1 个名称待核实项）

> “unarak”按本轮检索未找到可信一手页面/仓库，可能与 `unar`（The Unarchiver 命令行）或拼写误差有关，**不纳入核心矩阵**，见 §8 待验证项。

| # | 产品 | 开源/闭源 | 平台 | 最近动态（2026-12-29 观测） | 核心格式能力 | 许可 | 定价/广告模式 |
|---|---|---|---|---|---|---|---|
| 1 | **Bandizip** | 闭源 | Windows 10/11 x64/ARM64（另 macOS 版） | v8.03（2026-12-20）；12 月密集发布 8.0/8.01/8.02/8.03 | 压缩 ZIP/7Z/ZIPX/EXE/TAR/TGZ/LZH/ISO/GZ/XZ；解压 40+（含 RAR/RAR5、ALZ、EGG、CAB、ZSTD、LZ4） | 专有（EULA 待取证） | 标准版免费含广告；Pro ¥199；企业版 ¥133/台（≥2 台）；买页明示去广告 |
| 2 | **7-Zip** | 开源 | Windows 为主（官方下载页另有 Linux/macOS 包，细节待复核） | 26.06（2026-11-06） | 7z/XZ/BZIP2/GZIP/TAR/ZIP 等；解压 RAR（受 UnRAR restriction 约束，不可借此做 RAR 压缩器） | LGPL（7z.dll 部分 unRAR restriction + BSD 等） | 免费、可商用 |
| 3 | **ZipLark** | 开源 | Windows/macOS/Linux（Rust） | GitHub v0.7.0（2026-12-04）；官网显示 0.6.0，**版本不一致需注明** | 解压 ZIP/RAR/RAR5/7z/tar/ISO 及 tar.*；创建 ZIP(AES-256)/7z/tar；ZIP/7z/tar 支持压缩包内 `add/mv/rm`；分卷 `--split .001` | MIT（RAR 用官方 UnRAR C++） | 免费；桌面 + CLI + MCP 三形态 |
| 4 | **Ziplyn** | 开源 | Windows/macOS/Linux（Rust + CPUI 0.4 + ziplark-core） | v1.1.1（2026-12-26）；仓库 2026-12-18 创建，~128★/6 fork | 自述 22 读 / 13 创建；RAR 只读（`unrar_sys`）；嵌套浏览、包内 grep、跨格式 diff、哈希校验 | MIT（NOTICE/THIRD_PARTY_LICENSES） | 免费；微信/支付宝捐助 |
| 5 | **NanaZip** | 开源 | Windows 10 2004+/11 x64/ARM64（另有 Classic 版） | v7.0.1935.0（2026-12-18）；7.0 起滚动发布，同步 7-Zip 26.06 主线 | 继承 7-Zip + 7-Zip ZS + NSIS 变体；新增多种只读文件系统/格式（exFAT/ZFS/WOF/GGUF 等） | 自有代码 MIT；7-Zip 衍生部分 7-Zip License（含 unRAR restriction）；资源 CC BY-ND 4.0 | 免费开源；README 提及 Sponsor Edition（付费赞助版，价格待验证） |
| 6 | **WinRAR** | 闭源 | Windows（另有 RAR for macOS/Linux/Android/FreeBSD，官方下载页 7.30） | WinRAR 7.30 / RAR 7.30（下载页） | RAR、ZIP 等（官网首页口径“opens RAR and ZIP files”） | 专有 EULA（经 rarlab.com 取得） | 40 天试用；单机许可/批量许可；价格页 404/动态，数值待验证 |
| 7 | **PeaZip** | 开源 | Windows/Linux/macOS/BSD（FreePascal/Lazarus） | v11.5.0；仓库推送 2026-12-23；~8,376★ | 200+ 解压格式；创建 7Z/ARC/Brotli/BZ2/GZ/PEA/TAR/WIM/Zstandard/ZIP；RAR 创建需系统已装 WinRAR；RAR/RAR5 解压内置 | LGPLv3（文档 GNU FDL） | 免费、无广告、无数据收集；可捐赠 |
| 8 | **BreeZip** | 闭源 | Windows 10/11（Microsoft Store，应用名 “ZIP RAR & 7Z”） | 商店元数据构建 2026-12-04；评分 4.4/824 人 | 解压 RAR/ZIP/7z/ISO/Bzip2/Gzip/TAR/XZ 等；图形化创建；RAR 转 ZIP；RAR Opener | 专有 | 免费 + 内购：Premium 订阅 $9.99/年 或买断 $19.99；Premium 含修复、包内照片预览、去广告、最多 10 台设备等 |
| 9 | **WinZip** | 闭源 | Windows（其他平台本轮未取证） | 定价页在售；版本号本轮未取证 | 压缩/解压/保护/分享（官方定价页口径）；Pro/Ultimate 的备份与安全套件 | 专有 | 订阅制：Standard/Pro/Ultimate 三档，按年计费；企业版询价；免费试用；**具体价格由页面动态加载，数值待验证** |
| 10 | **Keka** | 开源（仓库根目录未见 LICENSE 文件） | macOS（另有 iOS） | v1.6.8；仓库推送 2026-11-09；~7,848★ | 创建 7Z/ZIP/TAR/GZIP/BZIP2/XZ/LZIP/DMG/ISO/BROTLI/ZSTD/LRZIP/AAR/WIM（官网另列 “RAR (how to?)”，是否需外部工具待核）；解压 30+ 含 RAR/ZIPX/CAB/MSI/APK/APPX 等 | 许可待验证 | 官网免费下载；App Store 购买视为支持开发，与官网版功能相同；可捐赠 |
| 11 | **BetterZip** | 闭源 | macOS | BetterZip 6（官网 © 2006–2026） | 官网口径：Open, browse, and build archives；支持 Mac 元数据清理、Finder/Quick Look 预览（免许可证可用）；完整格式清单本轮未取 | 专有 | Buy – **$35**（一次买断/升级条款未取证） |
| — | **unarak** | — | — | 未找到 | — | — | **待验证**：疑为 `unar`/The Unarchiver 或拼写误差 |

---

## 3. 功能矩阵

图例：✅ 官方能力（有证据）；◐ 部分支持/有条件；❓ 本轮未取证（不得推断为无）；— 不适用。

| 能力 | Bandizip | 7-Zip | ZipLark | Ziplyn | NanaZip | WinRAR | PeaZip | BreeZip | WinZip | Keka | BetterZip |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 跨平台（≥2 桌面 OS） | ◐ Win + macOS 版 | ◐ Windows 主，Linux/macOS 包待核 | ✅ | ✅ | ❌ Windows | ◐ Win + macOS/Linux/Android/BSD 构建 | ✅ | ❌ Windows | ◐ Windows 主，其它待核 | ◐ macOS/iOS | ❌ macOS |
| 压缩创建 | ✅ | ✅ | ✅ ZIP/7z/tar | ✅ 13 种（自述） | ✅ | ✅ RAR/ZIP | ✅ 10 类 | ✅ GUI 创建 | ✅ | ✅ 多种 | ✅ |
| 解压 | ✅ 40+ | ✅ 多格式 | ✅ | ✅ 22 种（自述） | ✅ + 多种只读 FS/格式 | ✅ | ✅ 200+ | ✅ | ✅ | ✅ 30+ | ✅ |
| 预览（不解压） | ✅ 包内图像预览（Pro）、ZIP/ZIPX 文档内直接编辑 | ❓（核心为文件管理器式列表） | ❓（本轮未取） | ✅ 文本/PNG/JPEG/WebP/十六进制；嵌套下钻 | ❓ | ❓ | ✅（文档/图像预览说明见官网功能） | ✅ 包内照片预览属 Premium | ❓ | ❓（官网强调拖拽） | ✅ Finder Quick Look / 预览窗格（免许可证） |
| 包内编辑（增删改） | ✅ 直接编辑 ZIP/ZIPX 内文档并写回 | ❓ | ✅ ZIP/7z/tar `add/mv/rm` | ❓（issue 提及希望改分卷大小等） | ❓ | ❓ | ◐ 转换/搜索/书签，非通用就地编辑 | ❓ | ❓ | ❓ | ◐ browse/build（“build”不等同就地改） |
| 右键/壳集成 | ✅ 经典 + Win11 新菜单、自定义菜单 | ✅ 资源管理器右键 | ◐ 桌面端壳集成本轮未取证 | ✅ 资源管理器右键分组、可选右键预览 | ✅ Store 安装 + Win11 菜单（历史重复 issue） | ✅ Windows 壳（未逐项取证） | ✅ 右键（官网口径） | ❓ | ❓ | ✅ Dock 拖拽/服务（官网强调） | ✅ Quick Look/预览（免许可） |
| 批处理/CLI | ◐ 批量测试、部分批量解压能力 | ◐ 命令行 `7z` | ✅ 独立 CLI + MCP | ✅ CLI 存在（CPUI 说明提及） | ◐ 继承 7-Zip CLI | ◐ 命令行 `rar/winrar` | ✅ GUI 任务可导出 CLI 脚本 | ❓ | ❓ | ❓ | ❌（未取证有 CLI） |
| 密码/加密 | ✅ AES-256；可加密文件名 | ✅ AES-256（7z）；ZIP 传统加密 | ✅ ZIP AES-256 | ✅ 密码本（DPAPI/Keychain/Secret Service、内存 zeroize、不落明文） | ✅ 继承 7-Zip | ✅ 加密归档（未逐项取证） | ✅ AES/Twofish/Serpent；密码+keyfile 双因素 | ✅ 可设密码 | ✅ 加密（未逐项取证） | ◐ 7z AES-256；ZIP 仅 Zip 2.0 传统加密 | ❓ |
| 修复损坏包 | ✅ Pro | ❓ | ❓ | ❓ | ❓ | ◐ 控制台 `rar r` 修复（本轮未验证） | ❓ | ✅ Premium 修复 | ❓ | ❓ | ❓ |
| 密码恢复 | ✅ Pro | ❌（未取证） | ❓ | ❓ | ❓ | ❓ | ❓ | ❓ | ❓ | ❓ | ❓ |
| 广告/商业化 | 标准版广告；Pro 付费去广告 | 无 | 无（开源捐赠型） | 无（捐助） | 无（Sponsor Edition 可选） | 试用后付费 | 无广告 | 免费含内购与广告？(Premium 含“No Ads”，推断免费版有广告) | 订阅 | 免费+App Store 支持 | 付费 $35 + 免费 Quick Look 部件 |
| 维护活跃度（观测） | 高（月内 4 版） | 中高（26.06） | 高（0.7.0 + 官网/仓库不同步） | 极高（数日连发，诞生 11 天） | 高（滚动） | 中（7.30） | 高 | 商店 2026-12 更新 | 在售 | 中高（1.6.8） | 中（6，网站 2026 版权） |

**逐项说明（事实 + 来源）：**

- **Bandizip**：官方帮助/首页口径：支持解压 40+ 格式（ZIP/7Z/RAR…ALZ/EGG）、多核压缩、>4GB ZIP、分卷、智能解压（自动判断是否建文件夹）、自动检测语言环境显示乱码文件名、AES-256 且可加密文件名、解压前测试/批量测试、ZIP/ZIPX 内文档编辑保存回写、Win11 新右键菜单与自定义菜单；Pro 含去广告、密码管理器、图像预览、修复、密码恢复等（buy 页与 help 目录）。更新记录与安全修复见 §5。
- **7-Zip**：license.txt 说明 LGPL + unRAR restriction + BSD 3/2-clause 的混合；unRAR restriction 原文禁止用其源码重建 RAR 压缩算法/开发 RAR 兼容压缩器（[E07]）。
- **ZipLark**：README 表格显示 ZIP/7z/tar 支持完整创建、分卷、原地 add/mv/rm；RAR/RAR5 只读；ZIP 创建支持 AES-256；RAR 使用官方 UnRAR C++ 库；另支持 deb/ar、rpm/cpio、pkg/xar、cab、ISO 等解压（[E12]）。
- **Ziplyn**：README 自述 22 读/13 创建，RAR 仅解压（`unrar_sys`）；预览 UTF-8 文本/PNG/JPEG/WebP/十六进制；包内 grep、跨格式 diff、SHA-256/SHA-1/CRC32、嵌套浏览；密码本仅内存并 zeroize，可选 DPAPI/Keychain/Secret Service；单实例、多窗口同步、通知、右键菜单分组、后台 DragOut；ziplark-core 统一 Zip Slip/符号链接/硬链接/Reparse Point/Windows 保留名与 NTFS ADS/tar 设备节点/Zip Bomb 限制（[E13]）。性能数字（10 万条目建树 ~467ms、滚动 P50 0.223ms、1GiB 取消响应 ~11ms 等）为**自述、未复现**（[E13]）。
- **NanaZip**：README 明确为现代 Windows 体验的 7-Zip 衍生；滚动发布、与 7-Zip 26.06 主线同步；README 列出新增只读支持（ZealFS、littlefs、exFAT、ZFS、WOF、NE/LE、PRI、SafeTensors、GGUF、SxS、注册表 hive、.NET 单文件等）；要求 Win10 2004+/Server 2022+；MSIX、右键、执行别名、DPI、SFX 多语言、智能解压、解压后打开文件夹、策略、MOTW 传播、额外哈希/编解码器（[E10][E11]）。
- **WinRAR**：EULA 40 天试用、单机/多机许可、禁止克隆/逆向/用 UnRAR 重建 RAR 压缩；下载页显示 7.30（[E18][E19]）。
- **PeaZip**：官网：LGPLv3、200+ 格式、可创建 10 类、RAR 创建依赖已装 WinRAR、RAR/RAR5 解压内置且可选官方 unrar 插件、双因素、加密密码管理器、安全删除、哈希、GUI 任务导出 CLI、便携版、包未签名但发布 SHA256、无广告无数据收集（[E14]）。
- **BreeZip**：Microsoft Store 公开元数据：描述、Premium 功能、订阅 $9.99/年、买断 $19.99、评分 4.4/824、发布者 BreeZip（[E21]）。**BreeZip 官网为 JS 壳，本轮 curl 未取到正文**；Premium 含 “No Ads”，可合理推断免费版含广告，但属推断。
- **WinZip**：定价页确认三档订阅、按年计费、可购买、免费试用、企业询价；价格数值由脚本动态注入（`dynPrice_*` 占位），静态页无数字，且商店链接被 Cloudflare 拦截 → **数值待验证**（[E23]）。
- **Keka**：官网 1.6.8；可创建/解压格式清单；7z 用 AES-256，ZIP 仅 Zip 2.0 legacy；分卷；Dock 拖拽；App Store 版与官网版相同（[E24]）。许可：GitHub 仓库根目录内容无 LICENSE 文件 → 待验证（[E25]）。
- **BetterZip**：官网：BetterZip 6、$35、Finder Quick Look 预览免许可、Mac 元数据清理；格式/壳集成细节未逐项取证（[E26]）。
- **ZipLark/Ziplyn 版本差异**：ZipLark GitHub latest v0.7.0（2026-12-04），官网显示 0.6.0（评审员抽查），文档与发布存在不同步；Ziplyn GitHub latest v1.1.1（2026-12-26）。

---

## 4. 定价、许可与合规风险

### 4.1 定价事实（2026-12-29）

| 产品 | 价格事实 | 备注 |
|---|---|---|
| Bandizip | 标准版免费（含广告）；Pro **¥199**；企业版 **¥133/台**（2 台起，企业版为单 PC 授权，按台购买）；Pro+Beam 组合等见买页；Pro 单用户许可可注册 5 台 PC | 永久许可；Pro 去广告；买页文案“购买许可证以移除试用版中的广告” |
| WinRAR | 40 天试用后需许可；**具体售价本轮未取得**（buy 页 404、shop 为 JS） | 待验证；EULA 区分单机/多机 |
| WinZip | 三档年订阅（Standard/Pro/Ultimate）；**金额待验证** | 动态价格 + 反爬 |
| BreeZip | Premium：$9.99/年 订阅 或 $19.99 买断 | 商店元数据 |
| BetterZip | $35（Buy 按钮） | 买断/升级政策未取证 |
| Keka | 官网免费、App Store 版为支持开发（同功能）；捐助 $10 起 | App Store 页面本地化显示约 ¥24（区域/时点相关，待复核） |
| PeaZip/NanaZip/ZipLark/Ziplyn | 免费（开源），无广告（NanaZip 有可选 Sponsor Edition） | 捐赠/赞助维持 |
| 7-Zip | 免费，可商用 | 无广告 |

### 4.2 许可事实与义务要点

1. **7-Zip（[E07]）**：版权 1999–2025 Igor Pavlov。`7z.dll` 大部分 LGPL；部分 LGPL + **unRAR license restriction**；部分 BSD 3-clause/2-clause；其余文件 LGPL。unRAR restriction 原文要点：不得利用 UnRAR 源码重建 RAR 压缩算法或开发 RAR 兼容压缩器。
   - **义务（事实层面）**：LGPL 要求修改部分源码可得、允许替换库、保留声明；unRAR restriction 叠加在 LGPL 之上。
   - **推断**：若我们动态链接 LGPL 组件，须履行 LGPL 通知/重链接义务；若采用 7-Zip 代码或链接 7z.dll，法律审查不可省。
2. **NanaZip（[E10][E11]）**：自有代码 MIT；7-Zip 衍生部分按 7-Zip License（LGPL + unRAR restriction）；资源 CC BY-ND 4.0（不可改作/须署名）。**推断**：可借鉴其代码结构与安全修复，但需按文件区分许可。
3. **PeaZip（[E14]）**：应用 LGPLv3，文档 GNU FDL。**推断**：若参考其实现，注意 LGPLv3 反 Tivo 条款与专利条款；直接复制代码会带来传染性。
4. **WinRAR（[E18]）**：专有；作者 Alexander L. Roshal，授权方/签发方 win.rar GmbH；试用 40 天；单机许可（家庭用户可在自己名下所有电脑使用；商业用户每台电脑/移动设备需一份许可）；多机许可按客户端数购买；禁止出租/出借、禁止克隆/修改/逆向；不得用 RAR/WinRAR/UnRAR 二进制或源码重建 RAR 兼容压缩器；不得以未经授权方式分发试用版。
   - **推断**：我们不能内置 RAR 压缩（法律上不可行）；RAR 解压若用 UnRAR，需保留声明、不得改写为压缩器；若用自研 RAR 解压器，仍有专利/许可风险。
5. **UnRAR crate（[E29]）**：作者贡献部分 MIT/Apache-2.0，README 明确 “High-level wrapper around the unrar C library provided by rarlab”，非纯 Rust；crate 元数据许可不能覆盖 UnRAR 源码的 restriction。
6. **`zip` crate（[E31]）**：crates.io 版本元数据 MIT（9.10.1，2026-12-22，MSRV 1.89）。
7. **`zstd` crate**：crates.io 0.14.6 版本元数据为 **BSD-3-Clause**（2026-12-22）——与坊间记忆的 MIT/Apache 双许可不同，需在引入前复核仓库 LICENSE/变更（本轮 README 抓取 404）。
8. **Keka**：仓库根目录没有 LICENSE 文件（[E25]）→ 不能假设其开源许可；任何复用必须取得书面许可或避开。
9. **ZipLark / Ziplyn**：MIT；ZipLark 的 RAR 使用官方 UnRAR C++ 库，Ziplyn 通过 `unrar_sys` → 同样受 UnRAR restriction 约束；Ziplyn 另附 NOTICE/THIRD_PARTY_LICENSES（做法值得效仿）。
10. **CPUI（候选 UI 框架，[E36]）**：Apache-2.0 + NOTICE（渲染器源自 Winc）；若采用需保留 NOTICE 与署名。

### 4.3 合规风险清单（推断）

- **RAR 方向**：新建 RAR 压缩器不可行；任何“RAR 兼容”宣传需法务确认；RAR 商标使用需避免暗示官方背书的混淆。
- **LGPL 链接方式**：静态链接 7-Zip 衍生库会让替换要求更难满足；优先动态链接或仅参考实现。
- **名称/版本误导**：ZipLark 官网 0.6.0 与 GitHub 0.7.0 不一致说明发布流程可能失控；我们应统一版本源（单一 tag 生成）。
- **zip crate 漏洞**：2026 年披露的 9 条 RustSec（详见 §6）意味着**不能直接调用 `ZipArchive::extract()`/`ZipStreamReader::extract()` 处理不可信归档**，或必须升级到修复版本并叠加自研路径/权限/链接策略。

---

## 5. 更新记录与用户评价

### 5.1 更新节奏（事实，截至 2026-12-29）

- **Bandizip**：[E03] v8.03（2026/12/20）自定义资源管理器右键菜单、修复旧菜单重复；v8.02（12/17）修 Win11 新右键菜单消失、自动密码解压 7z 覆盖损坏；v8.01（12/16）注释记忆、图片查看器 SVG、MOTW 扩展名、默认关联；v8.0（12/10）深色模式、新图标、高 DPI、停止 32 位与便携版、AVIF、CRC=0 检查、命令行漏洞修复、解压 DMG/PKG；v7.47（10/13）修卸载任意代码执行与 MOTW/符号链接漏洞；v7.46（8/21）多格式安全修复；v7.45（7/20）ZIP/TGZ/TBZ/硬链接漏洞修复。→ **安全修复密集 + UI 迭代快**。
- **7-Zip**：26.06（2026-11-06）。
- **NanaZip**：7.0.1935.0（2026-12-18）；滚动发布、同步主线 26.06。
- **ZipLark**：v0.7.0（2026-12-04）；仓库 2026-12-26 仍有推送。
- **Ziplyn**：v1.1.1（2026-12-26），含可选资源管理器右键“归档预览”；v1.1.1 之前数日连发，新增分卷/预览等。
- **PeaZip**：11.5.0（官网），仓库 2026-12-23 推送。
- **WinRAR**：7.30（下载页）。
- **Keka**：1.6.8（官网）。
- **BreeZip**：商店元数据 build 2026-12-04。
- **BetterZip**：6（站点版权 2026）。
- **WinZip**：本次未取证版本号（待验证）。

### 5.2 用户评价（**轶事证据**，不可外推为普遍事实）

> 本轮未做应用商店评论的系统抽样；以下仅为公开 issue/商店聚合，作为“可能痛点”的线索，不作为结论性证据。

- **Ziplyn issue（[E15]）**：`bandizp仅存储压缩的12.5G文件无法解压`（2026-12-29，0 评论）——单用户互操作报告；`希望分卷可以自定义大小`（功能请求）；`Keep session archive passwords out of swap`（安全建议，反映高级用户对内存/交换区密钥风险的关注）；`希望在Linux GNOME Wayland实现打开压缩文件后可以拷贝其中的文件到剪贴板然后在文件管理器黏贴`（跨平台壳集成期望）。  
  → **推断**：即使新秀，用户也在关注“Bandizip 兼容性边界”“分卷自定义”“密钥内存清理”“Linux 桌面集成”，这些可作为差异化与测试用例来源。
- **NanaZip issue（[E16]）**：`Context menu windows 11 duplicated`（51 评论，2023-08-24 起）；`Option to disable Dark Mode`（27 评论）；`Inefficient extraction with drag and drop`（19 评论）。  
  → **推断**：Windows 11 壳集成与默认外观/交互细节是长期痛点；文件系统右键集成是“看起来简单、做起来难”的领域。
- **BreeZip（[E21]）**：Microsoft Store 评分 **4.4 / 824 人**（聚合评分，存在自选择偏差）。
- **Bandizip/ZipLark**：本轮未系统采集公开评价（待验证）。
- **重要提示**：以上均为**轶事**或单一平台聚合分；不能用“用户都讨厌广告”之类表述替代实证。建议后续用问卷/商店评论抽样（至少 N=200）验证。

---

## 6. Rust 压缩生态观察（与架构相关）

> 以下版本、许可、发布日期来自 crates.io API（`/api/v1/crates/<name>` 与 `/versions`），于 2026-12-29 抓取；许可字段以 crates.io 元数据为准，最终以各仓库 LICENSE 为准。**“是否纯 Rust”区分依据为 README 自述或仓库定位；标注“待复核”的项不得在设计中默认纯 Rust。**

| crate | 最新版本（发布日期） | crates.io 许可 | 性质 / C 绑定边界 | 备注 |
|---|---|---|---|---|
| `zip` | **9.10.1**（2026-12-22），MSRV 1.89 | MIT | 纯 Rust ZIP 读写；README 列 deflate/flate2、LZMA、AES（AE-1/AE-2）、ZipCrypto、zstd/bzip2/xz 等特性开关 | 2025–2026 多枚 RustSec；升级至 ≥9.0.5（最新 9.10.1）并避免直接用 `extract()`（[E31][E32]） |
| `flate2` | 1.2.0（2026-12-27） | MIT OR Apache-2.0 | 默认 `miniz_oxide`（miniz.c 的纯 Rust 移植、安全 Rust）；可选 zlib 等后端 | 纯 Rust 默认路径成立（[E33]） |
| `zstd` | 0.14.6（2026-12-22） | **BSD-3-Clause**（crates.io 元数据） | 对 libzstd（C）的 Rust 封装（据项目定位；README 本轮 404，**待复核**） | 许可与常见记忆不同，务必复核（[E34]） |
| `xz2` | 0.1.7（2022-06-06） | MIT/Apache-2.0 | 绑定 C liblzma | 2022 年后停更，**不建议新项目直接依赖**（[E35]） |
| `liblzma` | 0.4.9（2026-10-19） | MIT OR Apache-2.0 | xz2 的接续分支（Portable-Network-Archive）；README 称 “Bindings to the liblzma implementation in Rust”，是否仍链接 C 待复核 build 脚本 | 建议作为 xz2 的评估替代（[E35]） |
| `lz4` | 1.28.1（2025-01-07） | MIT | 绑定 C liblz4 | 纯 Rust 可选 `lz4_flex`（本轮未评） |
| `bzip2` | 0.6.1（2025-10-16） | MIT OR Apache-2.0 | Trifecta Tech Foundation 维护；README 本轮 404，默认后端纯 Rust/C 绑定**待复核** | 历史上默认 `bzip2-sys`（C） |
| `sevenz-rust` | 0.6.1（2024-07-17） | Apache-2.0 | 7z 读写（纯 Rust 实现路线） | 2024 后未更新（[E37]） |
| `sevenz-rust2` | 0.30.0（2026-12-22） | Apache-2.0（crates.io 元数据；README 未逐字核对） | README 自述“pure Rust”；LZMA/LZMA2 解压+压缩，支持加密 7z | 活跃分支（[E37]） |
| `unrar` | 0.5.8（2025-02-19） | MIT OR Apache-2.0（crate 代码） | **对 rarlab UnRAR C 库的封装，非纯 Rust** | 受 UnRAR restriction；不可用于 RAR 创建（[E29]） |
| `rar` | 0.6.2（2026-12-28） | 本轮未取到 | 待评估（新发布） | 不应假设许可/纯 Rust（[E38]） |
| **CPUI**（UI 框架） | v0.4.3（2026-12-21） | Apache-2.0 + NOTICE（渲染器源自 Winc） | Rust 即时模式 CPU 渲染 UI；Windows 10/macOS 13/Linux glibc 2.28 已验证，iOS/Android 试验；AccessKit 无障碍、Fluent i18n、IME CJK | 极年轻（0.1.0 于 2026-11-28），API 变动风险高（[E36]） |

**观察（推断）：**

1. **“纯 Rust”可作默认路线，但需标注例外**：ZIP/TAR/GZIP/BZIP2/XZ(LZMA)/ZSTD 解压的纯 Rust 路径基本可用（flate2 默认、sevenz-rust2、liblzma 待复核）；RAR 解压需要 UnRAR 绑定；RAR 创建法律+技术双重不可行；LZ4/Zstd 很可能长期是 C 绑定。
2. **安全必须架构化**：`zip` crate 在 2026-10 披露的问题覆盖 SUID/SGID 保留、符号链接目标越界、绝对/链式链接、权限经链接逃逸、声明大小导致 OOM/abort、AES 截断认证缺失、legacy-zip 预分配、local vs central header 名称不一致。**即使升级到 ≥9.0.5，也建议应用层自建“解压计划器/写入器”**：先在临时目录/规范化根下校验、默认拒绝绝对路径/`..`/符号链接/硬链接/设备节点/ADS/保留名、解压后校验链接目标仍在根内、限制声明大小与压缩比、单独处理 AES 认证错误。
3. **许可证边界要成为依赖准入规则**：引入依赖时记录其传递性 C 绑定与上游许可（尤其 UnRAR、liblzma、zstd、bzip2、lz4、7-Zip 衍生代码）；`unrar` 这种“crate 许可 MIT/Apache 但上游有 restriction”的陷阱要以 SBOM 显式标注。
4. **UI 框架尚未定型**：CPUI 用 CPU 渲染做到约 28MB 静置/低资源，验证了“Rust 原生感”的可能，但 v0.4.x 的成熟度、可访问性、平台壳集成深度仍需 POC；备选（Tauri/Slint/egui/iced 等）本轮未评估，不在此下结论。

---

## 7. 机会点与差异化建议（3–5 条，含证据强度）

| # | 机会点 | 建议动作 | 证据与强度 |
|---|---|---|---|
| 1 | **“诚实免费 + 无广告”定位**，直接对冲 Bandizip 免费版广告与 Pro 去广告逻辑 | 核心压缩/解压/预览永久免费且**绝无广告/捆绑**；Pro 一次买断（如修复、密码恢复、批量自动化）或赞助制；定价透明、无订阅陷阱 | **强**：Bandizip 买页明示“购买许可证以移除试用版中的广告”，标准版含广告、Pro ¥199；BreeZip Premium 以“No Ads”作卖点。用户对广告的实际厌恶度=**待验证（推断）** |
| 2 | **三平台一致 + 每平台原生壳集成**（Windows 11 新右键菜单/自定义菜单、macOS Finder Quick Look/服务、Linux Wayland 文件管理器集成、拖拽/剪贴板） | 抽象“壳适配层”（Win COM/MSIX、macOS Extensions/Quick Look、Linux xdg/portal），把右键、拖放、预览做成一等公民；以 Bandizip/NanaZip 的上下文菜单回归为测试清单 | **中**：Bandizip 8.0–8.03 专门修右键菜单；NanaZip issue 51 评论；Ziplyn issue 提出 Linux Wayland 剪贴板诉求。竞品覆盖缺口=**中**（基于矩阵） |
| 3 | **压缩包内“读-改-写”+ 快速预览** | 首版即支持 ZIP/ZIPX/7z/TAR 内文本与常见图片预览；ZIP/7z/TAR 的 `add/mv/rm` 原子写回（写临时文件+校验+替换）；预览与编辑同一套“流式按需解压”内核，而不是先全量解压 | **中**：Bandizip 官方支持 ZIP/ZIPX 内编辑并回写；ZipLark 支持 add/mv/rm；Ziplyn 提供包内 grep/diff/预览。多数老牌工具仍以“解压后再看”为主（矩阵推断，需逐个复核） |
| 4 | **安全透明作为品牌**：签名发布 + SBOM + 依赖许可信号灯 + 独立安全审计 + 漏洞响应 SLA + 自动更新（签名校验、MOTW 传播、撤销/回滚） | 建立安全设计文档（解压计划器、路径/链接/ADS/炸弹防护、密钥内存 zeroize、临时文件权限）；发布页提供 SHA-256 与签名；对 RAR 用 UnRAR 的边界做显式声明 | **强**：Bandizip 7.45–7.47、8.0 安全修复密集；7-Zip 26.06 亦为安全版本；`zip` crate 2026 年 9 枚 RustSec 说明同级风险真实存在。Bandizip 官方也在做 MOTW 传播/反恶意软件扫描（说明用户在意） |
| 5 | **大归档/巨量条目的性能与可控性**（取消响应、后台操作、进度可预测、内存上限） | 用流式 + 背压 + 可取消任务；虚拟列表只渲染可见行；对 10 万条目建树/过滤/滚动建立基准（可对标 Ziplyn 自述指标，但必须自己复现） | **弱–中**：Ziplyn README 的 10 万条目 ~467ms、滚动 P50 0.223ms、1GiB 取消 ~11ms 均为**自述未复现**；Bandizip 宣称多核、极速。差异化需以自测数据证明 |

**不建议的首版投入：** 修复损坏压缩包、密码暴力恢复（Bandizip Pro 护城河、工程量大、易涉灰）、内置 Office 编辑器（BreeZip Premium 的做法，范围失控）、全格式 RAR 创建（法律不可行）。

---

## 8. 风险清单与待验证项

### 8.1 风险清单

| 类别 | 风险 | 影响 | 缓解建议 | 证据 |
|---|---|---|---|---|
| 许可/合规 | 内置/派生 RAR 解压与 UnRAR restriction；LGPL 链接义务；RAR 商标 | 高 | 法务审查；RAR 仅外部引擎/仅解压；保留声明；不改写 UnRAR 为压缩器；避免暗示官方 RAR 兼容 | [E07][E18][E29] |
| 许可/合规 | 依赖 crate 元数据许可与上游不一致（`unrar`；`zstd` 元数据变化；Keka 无 LICENSE） | 中–高 | 依赖准入清单 + SBOM + CI 扫描；逐一读 LICENSE；不使用 Keka 代码 | [E25][E29][E34] |
| 安全 | 归档路径穿越/符号链接/硬链接/ADS/设备节点/炸弹/整数与预分配/AES 截断等 | 高 | 不用库的 `extract()` 直写；自研解压计划器；版本下限 + `cargo audit`；模糊测试；临时目录策略；大小/比例上限；权限掩码 | [E32] |
| 安全/供应链 | 自动更新被劫持、发布物未签名、依赖投毒 | 高 | 代码签名（Windows EV/MSIX、Apple notarization）、更新签名校验、可复现构建、最小权限依赖、锁版本 | 推断；PeaZip 亦声明包未签名仅 SHA256（[E14]） |
| 技术 | 格式长尾（40+/200+ 格式）与特性矩阵（分卷、加密文件名、修复、MOTW、编码自动识别） | 中–高 | 明确“核心格式”范围；长尾外部引擎可选；`libarchive`/7-Zip/UnRAR 桥接需许可评估 | [E01][E14] |
| 技术 | UI 框架 CPUI 0.4 仍幼态；Win11 右键菜单/Store 打包与签名复杂度 | 中–高 | POC 先行；壳适配层可替换；UI 与解压内核解耦；建立 Windows 壳回归测试 | [E16][E36] |
| 技术 | `xz2` 停更、`sevenz-rust` 停更、`zip` crate 频繁安全修复与 API 变化 | 中 | 选活跃维护分支（`liblzma`、`sevenz-rust2`、`zip` ≥9.0.5）；锁定版本+审计 | [E31][E35][E37] |
| 产品/商业 | 免费竞品多（7-Zip/PeaZip/NanaZip/ZipLark/Ziplyn），付费意愿未知；Bandizip 免费版已够用 | 高 | 先验证定位：无广告+跨平台+现代 UX+安全；用访谈/问卷/落地页验证付费意愿 | [E01][E14] |
| 产品 | 新秀自身失误：ZipLark 官网/GitHub 版本不一致、Ziplyn 性能数字未经复现 | 中 | 发布单一真相源（tag→站点/商店）；自建可复现基准与公开结果 | [E12][E13] |
| 维护 | 单维护者/小团队组件（ZipLark、Ziplyn、sevenz 分支）bus factor 低 | 中 | 依赖抽象与可替换；关键内核自持；跟踪上游 issue | [E13][E37] |
| 法务/隐私 | 云预览、遥测、崩溃上报触及数据合规（GDPR/CCPA/中国个保法） | 中 | 默认本地、零遥测或显式 opt-in、隐私政策、可离线 | 推断（PeaZip 以“无数据收集”为卖点，[E14]） |

### 8.2 待验证项（下一轮需闭环）

1. **`unarak`**：确认用户所指；是否为 `unar`/The Unarchiver（macOS）或其他拼写；若是 The Unarchiver，补官方证据（免费但专有、RAR 支持、App Store 状态）。
2. **WinRAR 官方售价与许可能力**（单机/多机/中国区价格、RAR 创建是否存在于 macOS/Linux 版）；`win-rar.com/buy.html` 404，需官方 shop 结账页或地区经销价。
3. **WinZip 实际价格数值、版本号与平台矩阵**（定价页动态加载、商店链接反爬）；Standard/Pro/Ultimate 功能分界（是否含备份、加密、修复）。
4. **Bandizip EULA**：再分发、商业使用限制、标准版广告行为的具体条款；macOS 版功能/定价。
5. **7-Zip Linux/macOS 官方构建**的具体形态与版本（官方下载页逐项核对）。
6. **Keka 许可证**：仓库根无 LICENSE；需查官网/关于页/发行二进制声明；能否用于参考/链接。
7. **`zstd`/`bzip2` crate 的精确后端与许可**（README 404，查仓库 LICENSE、`Cargo.toml`、`zstd-sys`/`bzip2-sys`）；`liblzma` 是否仍包含 C 构建；`rar` crate 许可与实现。
8. **BetterZip 完整格式与 RAR 创建/解压方式**（对 RAR 是否仅解压）、升级政策。
9. **ZipLark 0.6.0 官网 vs 0.7.0 GitHub** 的差异与站点发布流程。
10. **用户评价抽样**：Microsoft Store/App Store/社区（Reddit/HN/V2EX 等）对 Bandizip 广告、NanaZip 菜单、Keka 功能计费、WinZip 订阅的**结构化**抽样（N≥200 或可复现关键词检索），而非轶事。
11. **性能复核**：Ziplyn 自述基准在自建机器/数据集上的复现；与 Bandizip/7-Zip/NanaZip 同条件对比。
12. **Bandizip 8.0 起取消 32 位/便携版**对本项目目标用户（便携/老系统）是否是机会（需访谈）。
13. **CPUI** 的稳定性与许可文件复核（NOTICE 原文、0.5/1.0 路线图）；以及替代 UI 框架对比（本轮未做）。
14. **`unarak` 相关**与 **RAR 专利/许可**的地区差异（法务）。

---

## 9. 修订记录与交叉评审

| 版本 | 日期 | 修改人 | 说明 |
|---|---|---|---|
| v1.0 | 2026-12-29 | 竞品分析员 B | 首版独立交付：11 竞品矩阵、定价/许可、更新与轶事、Rust 生态、机会点、风险与待验证、证据表 |

### 9.1 交叉评审意见与回应（task-7，待补）

- 状态：**待 task-7 交叉评审**。届时在此记录：对分析员 A 的质疑/补充、对架构师设计的意见、评审员/其他成员对我方文档的意见与修订动作。
- 预告我的质询重点（基于本独立稿）：
  1. 任何“纯 Rust”表述需与 §6 对齐：RAR 解压只能是 UnRAR 绑定；`zstd`/`lz4` 默认是 C 绑定；`zip` 库需要 ≥9.0.5 且不得直接 `extract()`。
  2. “替代 Bandizip”路线图必须包含 Windows 11 壳集成/签名/更新通道的工程量，否则低估。
  3. 若设计引用 Bandizip/NanaZip/7-Zip 代码，需给出逐文件许可判断与 NOTICE。
  4. 差异化宣称（性能、无广告需求）需标证据强度，避免把自述/轶事当事实。

---

## 10. 证据说明

- 全部证据链接、访问日期与强度见 [evidence.md](./evidence.md)。
- 局限：本轮以桌面研究为主，未运行任何竞品或做性能复测；未抓取 WinZip 动态价格、WinRAR 售价、Keka 许可、BetterZip 完整格式；未做应用商店评价的系统抽样；`unarak` 未定位到可信来源。以上均在各节明确标注为“待验证”，未以推断填补事实空缺。
