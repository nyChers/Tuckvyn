# 证据链接清单（分析员 B · 独立 v1）

- 访问日期：**2026-12-29**（Asia/Hong_Kong，UTC+8），除特别注明外所有条目均于当日抓取/核对。
- 强度：**强** = 官方一手页面/源码/发布记录/API 原始数据；**中** = 官方自述但未经第三方复现，或单一来源；**弱** = 单条轶事、间接转述、未直接抓取。
- 标注说明：`fetch` = 本轮直接 HTTP 抓取并读取正文/元数据；`API` = GitHub/crates.io API；`搜索` = 仅作为发现线索，未作为事实依据；`转述` = 来自团队内部抽查消息、本轮未直接抓取，使用时已在文档标注。

## A. 竞品官方/仓库证据

| ID | 证据 | 链接 | 取数方式 | 强度 | 用于 |
|---|---|---|---|---|---|
| E01 | Bandizip 官网（产品、平台、格式、功能口径） | https://www.bandizip.com/ | fetch | 强 | §2 §3 |
| E02 | Bandizip 购买页（广告/去广告文案、Pro ¥199、企业版 ¥133/台、5 台 PC、2 台起） | https://www.bandizip.com/buy.aspx | fetch | 强 | §2 §3 §4 |
| E03 | Bandizip 版本历史（v8.03/8.02/8.01/8.0/7.47/7.46/7.45 日期与修复项） | https://www.bandizip.com/version-history/ ；https://www.bandizip.com/bandizip/history/ | fetch | 强 | §2 §5 |
| E04 | Bandizip 帮助目录（解压 40+ 格式、多核、分卷、智能解压、AES-256、加密文件名、批量测试、右键菜单、图像预览、修复、密码恢复、反恶意软件扫描、编码自动检测、MOTW 等条目） | https://www.bandizip.com/help/ ；https://www.bandizip.com/bandizip/help/ | fetch | 强 | §2 §3 |
| E05 | Bandizip 帮助“压缩包内直接编辑保存”“许可政策”“包内图像预览”页（页面通用文案含：Open and edit documents inside ZIP and ZIPX archives；Win11 新右键菜单；40+ 格式；AES-256 + 文件名加密；解压前测试等） | https://www.bandizip.com/bandizip/help/how-to-edit-and-save-file-in-archive-directly/ ；https://www.bandizip.com/bandizip/help/license-policy/ ；https://www.bandizip.com/bandizip/help/image-preview-in-archive/ | fetch | 中–强（通用营销模板，个别功能是否属 Pro 需以购买页为准） | §3 §7 |
| E06 | 7-Zip 官网与下载页（26.06，2026-11-06；Windows 包；Linux/macOS 包本轮未逐项核对） | https://www.7-zip.org/ ；https://7-zip.org/download.html ；https://7-zip.org/history.txt | fetch（首页/下载页） | 中–强 | §2 §3 §5 |
| E07 | 7-Zip license.txt（LGPL；7z.dll 部分 unRAR restriction、BSD 3/2-clause；unRAR restriction 原文） | https://www.7-zip.org/license.txt | fetch | 强 | §3 §4 §6 |
| E10 | NanaZip GitHub 仓库（C++，AGPL? 否：GitHub 许可字段 NOASSERTION，实为混合许可；~17,201★/461 fork，pushed 2026-12-19） | https://github.com/M2Team/NanaZip | API | 强（指标）/中（许可需读 ReadMe） | §2 §4 |
| E11 | NanaZip ReadMe.md 与 Releases（v7.0.1935.0，2026-12-18；“7.0 起滚动发布、同步 7-Zip 26.06”；Win10 2004+/Server 2022+；只读 FS/格式清单；MSIX、右键、智能解压、MOTW、策略；许可：自有 MIT + 7-Zip License + 资源 CC BY-ND 4.0；Sponsor Edition） | https://github.com/M2Team/NanaZip/blob/main/ReadMe.md ；https://github.com/M2Team/NanaZip/releases | fetch（raw） | 强 | §2 §3 §4 §5 |
| E12 | ZipLark GitHub/README/Releases（MIT；Rust；桌面+CLI+MCP；格式表；RAR 经官方 UnRAR C++；ZIP AES-256；ZIP/7z/tar 创建、分卷 `--split .001`、原地 `add/mv/rm`；scoop/brew；~36★） | https://github.com/zhitongblog/ziplark ；https://github.com/zhitongblog/ziplark/releases ；raw README | fetch/API | 强 | §2 §3 §5 §6 |
| E13 | Ziplyn GitHub/README/Releases（MIT；Rust 1.89+；CPUI 0.4；ziplark-core；22 读/13 创建；RAR 只读经 `unrar_sys`；预览/嵌套/grep/diff/哈希；密码本 DPAPI/Keychain/Secret Service + zeroize；右键菜单分组/DragOut；Zip Slip/符号链接/ADS/炸弹限制；自述性能数字；捐助；v1.1.1 2026-12-26；~128★/6 fork，2026-12-18 创建） | https://github.com/Astral-Yang/ziplyn ；https://github.com/Astral-Yang/ziplyn/releases ；https://raw.githubusercontent.com/Astral-Yang/ziplyn/main/README.md | fetch/API | 强（功能自述）/弱（性能未复现） | §2 §3 §5 §6 §7 |
| E14 | PeaZip 官网与 GitHub（LGPLv3；11.5.0；200+ 格式；可创建 7Z/ARC/Brotli/BZ2/GZ/PEA/TAR/WIM/Zstd/ZIP；RAR 创建需已装 WinRAR；RAR/RAR5 解压内置+可选官方 unrar 插件；双因素；导出 CLI 脚本；便携；未签名但 SHA256；无广告/无数据收集；~8,376★，pushed 2026-12-23） | https://peazip.github.io/ ；https://peazip.github.io/changelog.html ；https://github.com/peazip/PeaZip | fetch/API | 强 | §2 §3 §4 §7 |
| E15 | Ziplyn issues（轶事：`bandizp仅存储压缩的12.5G文件无法解压` 2026-12-29；`希望分卷可以自定义大小`；`Keep session archive passwords out of swap`；Linux GNOME Wayland 剪贴板诉求；scoop/brew 建议） | https://github.com/Astral-Yang/ziplyn/issues | API | 弱（轶事） | §5 §7 |
| E16 | NanaZip issues（轶事：`Context menu windows 11 duplicated` 51 评论；`Option to disable Dark Mode` 27；`Inefficient extraction with drag and drop` 19） | https://github.com/M2Team/NanaZip/issues | API | 弱（轶事） | §5 §7 |
| E18 | WinRAR EULA（win.rar GmbH 为授权方；40 天试用；单机/多机许可；家庭/商业使用差异；禁止克隆/修改/逆向；不得用 RAR/WinRAR/UnRAR 源码或二进制重建 RAR 压缩器） | https://www.rarlab.com/license.htm | fetch | 强 | §2 §4 |
| E19 | WinRAR/RAR 下载页（WinRAR 7.30 x64/ARM64；RAR for Linux/macOS/Android/FreeBSD 7.30） | https://www.rarlab.com/download.htm | fetch | 强 | §2 §5 |
| E20 | `win-rar.com/buy.html` 返回 404；官方购买入口 shop（JS 结账，未取到价格数值）；`order.htm` 404 | https://www.win-rar.com/buy.html ；https://shop.win-rar.com/16/purl-shop_aff ；https://www.rarlab.com/order.htm | fetch（失败/无价格） | 弱（记录抓取失败与价格待验证） | §4 §8 |
| E21 | BreeZip Microsoft Store 页面 “ZIP RAR & 7Z”（发布者 BreeZip；Windows 10/11；免费 + IAP；Premium：修复损坏包、免解压预览照片、密码管理、压缩视频/图片、内置 Office 编辑器、清理空间、No Ads、最多 10 台设备；订阅 $9.99/年 或买断 $19.99；评分 4.4/824；元数据构建 2026-12-04） | https://apps.microsoft.com/detail/9pb13jl37zv4 | fetch（读取页面内嵌 JSON-LD/元数据） | 强（商店元数据） | §2 §3 §4 §5 |
| E22 | BreeZip 官网（JS 壳，正文未抓取；仅用于确认站点存在） | https://www.breezip.com/ | fetch（失败/无正文） | 弱 | §8 |
| E23 | WinZip 定价页（Standard/Pro/Ultimate 三档、按年计费、免费试用、企业版询价；价格为脚本动态注入，静态 HTML 无金额） | https://www.winzip.com/en/pricing/ ；https://store.winzip.com/852/purl-ESDWZSTDSUT1YRSUB（Cloudflare 拦截） | fetch | 中（结构强、金额缺） | §2 §4 §8 |
| E24 | Keka 官网（v1.6.8；macOS/iOS；创建/解压格式清单；7z AES-256、ZIP 仅 Zip 2.0 legacy；分卷；Dock 拖拽；App Store 版与官网版相同、购买支持开发；捐助） | https://www.keka.io/en/ ；https://www.keka.io/ | fetch | 强 | §2 §3 §4 |
| E25 | Keka GitHub（~7,848★，pushed 2026-11-09；仓库根目录无 LICENSE 文件 → 许可待验证） | https://github.com/aonez/Keka ；https://api.github.com/repos/aonez/Keka/contents/ | fetch/API | 强（无 LICENSE 的事实）/许可结论待验证 | §4 |
| E26 | BetterZip 官网（BetterZip 6；Buy – $35；Finder Quick Look/预览窗格/空格预览、免许可证；Mac 元数据清理；© 2006–2026） | https://betterzip.com/ | fetch | 中–强（价格与预览）/其余待验证 | §2 §3 §4 |
| E40 | ZipLark 官网显示 0.6.0 与 GitHub v0.7.0 不一致（评审员抽查转述；本轮仅直接确认 GitHub v0.7.0） | 官网版本号来源：评审员抽查（lead 消息 m00176/m00188）；GitHub：https://github.com/zhitongblog/ziplark/releases | 转述 + API | 中（GitHub 强；官网为转述） | §2 §5 §8 |
| E41 | GitHub 仓库指标（星/fork/推送时间/创建时间，2026-12-29）：PeaZip 8,376★/438 fork/pushed 2026-12-23/created 2010-11-13；NanaZip 17,201★/461；ziplyn 128★/6/created 2026-12-18/pushed 2026-12-27；ziplark 36★/1/created 2026-06-15/pushed 2026-12-26；Keka 7,848★/pushed 2026-11-09 | https://api.github.com/repos/{peazip/PeaZip,M2Team/NanaZip,Astral-Yang/ziplyn,zhitongblog/ziplark,aonez/Keka} | API | 强（只读快照） | §2 §5 |

## B. Rust 生态与安全公告证据

| ID | 证据 | 链接 | 取数方式 | 强度 | 用于 |
|---|---|---|---|---|---|
| E29 | `unrar` crate README（明确为 rarlab UnRAR C 库高层封装、非纯 Rust；作者贡献部分 MIT/Apache-2.0）与版本（0.5.8，2025-02-19） | https://github.com/muja/unrar.rs ；https://crates.io/crates/unrar | fetch/API | 强 | §4 §6 |
| E30 | RustSec advisory-db `crates/zip` 目录（本轮列出 9 个公告文件） | https://github.com/rustsec/advisory-db/tree/main/crates/zip | API | 强 | §4 §6 §8 |
| E31 | `zip` crate（9.10.1，2026-12-22；MIT；MSRV 1.89；仓库 zip-rs/zip2；README 格式/特性表：AES（AE-1/AE-2）、ZipCrypto、LZMA、deflate/flate2 等） | https://crates.io/crates/zip ；https://crates.io/api/v1/crates/zip/9.10.1 ；https://github.com/zip-rs/zip2 | API/fetch | 强 | §4 §6 |
| E32 | `zip` RustSec 公告原文（2025-0168 路径规范化/符号链接任意写；2026-0367 SUID/SGID 保留；2026-0368 符号链接目标越界；2026-0369 权限经链接逃逸；2026-0429 大声明大小符号链接致 abort；2026-0545 AES 截断/空条目未验 HMAC；2026-0546 绝对/链式符号链接写出根外；2026-0547 legacy-zip 预分配 DoS；2026-0548 local header 与 central directory 名称不一致）。修复版本：多数 `>= 9.0.0`/`>= 9.0.5`；2025-0168 `>= 2.3.0` | https://github.com/rustsec/advisory-db/tree/main/crates/zip ；https://raw.githubusercontent.com/rustsec/advisory-db/main/crates/zip/RUSTSEC-2026-0369.md （同目录其余 ID 同理）；https://rustsec.org/ | fetch | 强 | §4 §6 §7 §8 |
| E33 | `flate2`（1.2.0，2026-12-27；MIT OR Apache-2.0；README：默认 `miniz_oxide` 纯 Rust 安全实现、可选 zlib 等后端） | https://crates.io/crates/flate2 ；https://github.com/rust-lang/flate2-rs | API/fetch | 强 | §6 |
| E34 | `zstd`（0.14.6，2026-12-22；crates.io 版本许可字段 **BSD-3-Clause**；仓库 gyscos/zstd-rs；README 本轮 404 → C 绑定性质待复核） | https://crates.io/crates/zstd ；https://github.com/gyscos/zstd-rs | API | 中（许可为元数据）/待复核 | §4 §6 |
| E35 | `xz2`（0.1.7，2022-06-06；MIT/Apache-2.0；README：liblzma 绑定）；`liblzma`（0.4.9，2026-10-19；MIT OR Apache-2.0；xz2 接续分支，README 称 “implementation in Rust”，是否含 C 待复核） | https://crates.io/crates/xz2 ；https://crates.io/crates/liblzma ；https://github.com/portable-network-archive/liblzma-rs | API/fetch | 强（版本/许可）/中（实现性质） | §6 |
| E36 | CPUI（DEEIX-AI/cpui；Apache-2.0 + NOTICE（渲染器源自 Winc）；v0.4.3 2026-12-21、v0.1.0 2026-11-28；README：CPU 即时模式渲染、无需 GPU、~28MB 静置、Windows 10/macOS 13/Linux glibc 2.28 已验证、iOS 16/Android 8 试验、AccessKit、Fluent i18n/IME） | https://github.com/DEEIX-AI/cpui ；https://raw.githubusercontent.com/DEEIX-AI/cpui/dev/README.md | fetch（经团队转述确认许可，本轮未重复抓全文） | 中–强 | §2 §6 §8 |
| E37 | `sevenz-rust`（0.6.1，2024-07-17；Apache-2.0）；`sevenz-rust2`（0.30.0，2026-12-22；Apache-2.0 元数据；README 自述 pure Rust，LZMA/LZMA2 解压+压缩、加密 7z） | https://crates.io/crates/sevenz-rust ；https://crates.io/crates/sevenz-rust2 ；https://github.com/hasenbanck/sevenz-rust | API/fetch | 强（版本/许可/自述纯 Rust） | §6 |
| E38 | `rar` crate（0.6.2，2026-12-28；本轮未取到许可/实现性质） | https://crates.io/crates/rar ；https://github.com/Roba1993/RAR | API | 弱（仅版本） | §6 §8 |
| E39 | `lz4`（1.28.1，2025-01-07；MIT；README：C lz4 绑定）；`bzip2`（0.6.1，2025-10-16；MIT OR Apache-2.0；README 404，后端待复核） | https://crates.io/crates/lz4 ；https://github.com/10xGenomics/lz4-rs ；https://crates.io/crates/bzip2 ；https://github.com/trifectatechfoundation/bzip2-rs | API/fetch | 强（lz4 绑定）/待复核（bzip2） | §6 |

## C. 未找到/失败记录（透明性）

| 项 | 尝试 | 结果 |
|---|---|---|
| `unarak` | web_search（exa/bing 多查询）、官方站点猜测 | 未找到名为 unarak 的压缩工具一手页面；仅出现 `unar`/The Unarchiver 相关结果 → 标为待验证（E42: https://github.com/ashang/unar 、https://koiscribe.com/alternatives/the-unarchiver [搜索线索，弱]） |
| WinRAR 价格 | https://www.win-rar.com/buy.html（404）、https://www.rarlab.com/order.htm（404）、shop.win-rar.com（JS 无正文） | 未取得价格数值（E20） |
| WinZip 价格 | 定价页动态注入；store.winzip.com 被 Cloudflare 拦截 | 未取得金额（E23） |
| BreeZip 官网正文 | curl 两次均为 JS 壳/空正文 | 以 Microsoft Store 元数据为准（E21/E22） |
| Keka App Store 价格 | 抓取 apps.apple.com/us/app/keka/id470158793 页面区域化显示约 ¥24（多个 offer 字段） | 未取得稳定官方定价口径，文中注明待复核 |
| zstd/bzip2 README | raw README 返回 404 | 性质/许可以 crates.io 元数据与仓库后续复核 |

> 备注：所有 URL 重定向/地区化内容（Apple、Microsoft Store、WinZip、WinRAR 商店）价格与语言版本可能随时间、地区、促销变化；本文数值均为 2026-12-29 观测快照。
