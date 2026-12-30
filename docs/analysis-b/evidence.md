# 证据链接清单（分析员 B · v2）

- 访问日期：**v1 2026-12-29**（Asia/Hong_Kong，UTC+8）；**v2 复核 2026-12-30**。除特别注明外，条目在标注日期的当日抓取/核对；v2 的修订条目在「备注」列注明访问日期。价格、评分、星标、版本号为此两日快照。
- 强度：**强 [A]** = 官方一手页面/源码/发布记录/API 原始数据本轮直接抓取；**中 [B]** = 官方自述但未经第三方复现，或单一来源/转述；**弱 [C]** = 单条轶事、间接转述、未直接抓取。
- 标注说明：`fetch` = 直接 HTTP 抓取并读取正文/元数据；`API` = GitHub/crates.io API；`搜索` = 仅作发现线索，不作事实依据；`转述` = 来自团队内部抽查，本轮未直接抓取。
- 事实与推断：本表只登记证据本身；推断/保守合规假设见 `competitor-analysis.md` §4.3、§7.2。

## A. 竞品官方/社区证据

| ID | 证据 | 链接 | 取数方式 | 强度 | 用于 | 备注 |
|---|---|---|---|---|---|---|
| E01 | Bandizip 官网（产品、平台、格式、功能口径） | https://www.bandizip.com/ | fetch | 强 | §2 §3 | v1 |
| E02 | Bandizip 购买页（「Buy a license to remove the ads in the trial edition」；Pro **¥199** 中文页 / **US$30** 英文页；企业版 **¥133/台**、2 台起；组合促销 ¥350.40/原价 ¥438） | https://www.bandizip.com/buy.aspx | fetch | 强 | §2 §3 §4 | v1 2026-12-29 快照 |
| E03 | Bandizip 版本历史（v8.03 2026-12-20；8.0 起取消 32 位；2025–2026 修复项） | https://www.bandizip.com/version-history/ ；https://www.bandizip.com/bandizip/history/ | fetch | 强 | §2 §5 | v1 |
| E04 | Bandizip 帮助目录（解压 40+ 格式、多核、分卷、智能解压、AES-256+加密文件名、批量测试、右键、图像预览、修复、密码恢复、反恶意软件扫描、编码检测、MOTW） | https://www.bandizip.com/help/ ；https://www.bandizip.com/bandizip/help/ | fetch | 强 | §2 §3 | v1 |
| E05 | Bandizip 帮助「包内直接编辑保存」「许可政策」「包内图像预览」（license-policy：Permanent License 无到期日、1 人 5 台 PC、个人/商业均可用） | https://www.bandizip.com/bandizip/help/how-to-edit-and-save-file-in-archive-directly/ ；https://www.bandizip.com/bandizip/help/license-policy/ ；https://www.bandizip.com/bandizip/help/image-preview-in-archive/ | fetch | 中–强（模板页） | §2 §3 §4 §7 | v2 2026-12-30 复核 license-policy 原文 |
| E06 | 7-Zip 官网与下载页（26.06，2026-11-06；Windows GUI；Linux/macOS 官方仅 console） | https://www.7-zip.org/ ；https://www.7-zip.org/download.html ；https://www.7-zip.org/history.txt | fetch | 中–强 | §2 §3 §5 | 平台口径经 A 复核（E53） |
| E07 | 7-Zip license.txt（LGPL；7z.dll 部分 unRAR restriction；BSD；unRAR restriction 原文） | https://www.7-zip.org/license.txt | fetch | 强 | §3 §4 §6 | v1 |
| E10 | NanaZip GitHub 仓库（~17,201★/461 fork，pushed 2026-12-19；GitHub 许可字段 NOASSERTION → 以 ReadMe 为准） | https://github.com/M2Team/NanaZip | API | 强（指标）/中（许可） | §2 §4 | v1 |
| E11 | NanaZip ReadMe/Releases（v7.0.1935.0 2026-12-18；7.0 起滚动发布并同步 7-Zip 26.06；Win10 2004+；MSIX/Win11 菜单/智能解压/MOTW/策略/只读 FS；许可：自有 MIT + 7-Zip License + 资源 CC BY-ND 4.0；Sponsor Edition） | https://github.com/M2Team/NanaZip/blob/main/ReadMe.md ；https://github.com/M2Team/NanaZip/releases | fetch | 强 | §2 §3 §4 §5 | v1 |
| E12 | ZipLark GitHub/README/Releases（MIT；Rust；Tauri 2 桌面+CLI `--json`+MCP；多格式读、ZIP(AES-256)/7z/tar 写、`--split .001`、原地 `add/mv/rm`；RAR 经官方 UnRAR C++；安全默认；~36★/1 fork，2026-06-15 创建，2026-12-26 推送；v0.7.0） | https://github.com/zhitongblog/ziplark ；https://github.com/zhitongblog/ziplark/releases | API/fetch | 强（功能自述） | §2 §3 §5 §6 | v1 + v2 指标复核 |
| E13 | Ziplyn GitHub/README/Releases（MIT；Rust 1.89+；CPUI 0.4；ziplark-core；22 读/13 创建；RAR 只读经 `unrar_sys`；预览/嵌套/grep/diff/哈希；密码本 DPAPI/Keychain/Secret Service+zeroize；Win 右键 Sparse MSIX/HKCU、macOS Quick Actions、DragOut；Zip Slip/符号链接/ADS/炸弹限制；自述性能未复现；v1.1.1 2026-12-26；128★/6 fork，2026-12-18 创建） | https://github.com/Astral-Yang/ziplyn ；https://github.com/Astral-Yang/ziplyn/releases | API/fetch | 强（功能自述）/弱（性能） | §2 §3 §5 §6 §7 | v1 |
| E14 | PeaZip 官网/GitHub（LGPLv3；11.5.0；200+ 格式；可创建 7Z/ARC/Brotli/BZ2/GZ/PEA/TAR/WIM/Zstd/ZIP；RAR 创建需已装 WinRAR；RAR/RAR5 解压内置+可选官方 unrar 插件；双因素；导出 CLI 脚本；便携；未签名但 SHA256；无广告/无数据收集；8,376★/438 fork，pushed 2026-12-23） | https://peazip.github.io/ ；https://peazip.github.io/changelog.html ；https://github.com/peazip/PeaZip | fetch/API | 强 | §2 §3 §4 §7 | v1 |
| E15 | Ziplyn issues（轶事：`bandizp仅存储压缩的12.5G文件无法解压` 2026-12-29；`希望分卷可以自定义大小`；`Keep session archive passwords out of swap`；Linux GNOME Wayland 剪贴板；scoop/brew 建议） | https://github.com/Astral-Yang/ziplyn/issues | API | 弱（轶事） | §5 §7 | v1 |
| E16 | NanaZip issues（轶事：`Context menu windows 11 duplicated` 51 评论；`Option to disable Dark Mode` 27；`Inefficient extraction with drag and drop` 19） | https://github.com/M2Team/NanaZip/issues | API | 弱（轶事） | §5 §7 | v1 |
| E18 | WinRAR EULA（win.rar GmbH 授权；40 天试用；单机/多机、家庭/商业差异；禁止克隆/修改/逆向；不得用 RAR/WinRAR/UnRAR 源码或二进制重建 RAR 压缩器） | https://www.rarlab.com/license.htm | fetch | 强 | §2 §4 | v1 |
| E19 | WinRAR/RAR 下载页（WinRAR 7.30 x64/ARM64；RAR for Linux/macOS/Android/FreeBSD 7.30） | https://www.rarlab.com/download.htm | fetch | 强 | §2 §5 | v1 |
| E20 | WinRAR 价格抓取失败记录（buy.html 404；order.htm 404；shop 为 JS 结账） | https://www.win-rar.com/buy.html ；https://shop.win-rar.com/16/purl-shop_aff ；https://www.rarlab.com/order.htm | fetch（失败） | 弱 | §4 §9 | 价格待验证 |
| E21 | **BreeZip Microsoft Store 页**（2026-12-30 美国 en-US 复核，JSON-LD）：评分 **4.7/5（51,649 条）**；页面元数据构建 **2026-12-04**；免费 + IAP **Premium：US$9.99/年订阅 或 US$19.99 买断**；权益：Repair Corrupted Archive、Preview Photos、Manage Archive Passwords、Compress Videos & Images、Office Editor、Free Up Space、**No Ads**、最多 10 台设备；描述：创建归档/密码保护归档/RAR 转 ZIP/解压 RAR/ZIP/7z/ISO/BZIP2/GZIP/TAR/XZ | https://apps.microsoft.com/detail/9pb13jl37zv4 | fetch（页面内嵌 JSON-LD/元数据） | 强（商店元数据快照） | §2 §3 §4 §5 | **v2 更正**：v1 记「4.4/824」为抓取误读，已作废；脚本 `curl -sL` 取页面后解析 JSON-LD 可复现（A 直接抓取时被 JS 渲染挡住，可改用原始 HTML 解析） |
| E22 | BreeZip 官网（JS 壳，正文未抓取；仅确认站点存在） | https://www.breezip.com/ | fetch（失败/无正文） | 弱 | §5 | v1 |
| E23 | WinZip 定价页（Standard/Pro/Ultimate 三档、按年计费、免费试用、企业版询价；金额脚本注入，静态 HTML 无金额） | https://www.winzip.com/en/pricing/ ；https://store.winzip.com/852/purl-ESDWZSTDSUT1YRSUB（Cloudflare 拦截） | fetch | 中（结构强、金额缺） | §2 §4 §9 | 价格待验证 |
| E24 | Keka 官网（v1.6.8；macOS/iOS；创建/解压格式；7z AES-256、ZIP 仅 Zip 2.0 legacy；分卷；Dock 拖拽；App Store 版与官网版相同、购买支持开发；捐助） | https://www.keka.io/en/ ；https://www.keka.io/ | fetch | 强 | §2 §3 §4 | v1 |
| E25 | Keka GitHub（7,848★，pushed 2026-11-09；**仓库根目录无 LICENSE 文件**） | https://github.com/aonez/Keka ；https://api.github.com/repos/aonez/Keka/contents/ | fetch/API | 强（无 LICENSE）/许可结论待作者确认 | §4 | v1；结论：不得称开源 |
| E26 | BetterZip 官网（BetterZip 6；Buy $35；Finder Quick Look/预览窗格/空格预览免许可；Mac 元数据清理；© 2006–2026） | https://betterzip.com/ | fetch | 中–强 | §2 §3 §4 | v1；v2 补充以 E53 的 macitbetter.com 为准 |
| E40 | ZipLark 官网标 0.6.0 与 GitHub v0.7.0 不一致（官网页版本 0.6.0；GitHub v0.7.0） | https://ziplark.com ；https://github.com/zhitongblog/ziplark/releases | 评审员/A 转述 + API | 中（GitHub 强；官网为转述） | §2 §5 §9 | v2：B 2026-12-30 直抓 ziplark.com 返回 404，未能独立复验官网内容 |
| E41 | GitHub 仓库指标（2026-12-29 API 快照）：PeaZip 8,376★/438 fork/created 2010-11-13/pushed 2026-12-23；NanaZip 17,201★/461 fork；ziplyn 128★/6 fork/created 2026-12-18/pushed 2026-12-27；ziplark 36★/1 fork/created 2026-06-15/pushed 2026-12-26；Keka 7,848★/pushed 2026-11-09；CPUI 3,055★/183 fork/284 commit | https://api.github.com/repos/{peazip/PeaZip,M2Team/NanaZip,Astral-Yang/ziplyn,zhitongblog/ziplark,aonez/Keka,DEEIX-AI/cpui} | API | 强（只读快照） | §2 §5 §6 | v1 |
| E42 | `unarak` 未找到一手来源（搜索仅得 `unar`/The Unarchiver 线索） | https://github.com/ashang/unar 、https://koiscribe.com/alternatives/the-unarchiver （搜索线索，弱） | 搜索 | 弱 | §2 §9 | v1 |
| E53 | **2026-12-30 复核批次（B 直接抓取）**：① Bandizip 版本对比页（标准版去广告 ❌/Pro ✅/企业 ✅；解压线程 标准 16/Pro 64/企业 32；Commercial purpose 三版均 ✅；密码管理器/包内图像预览/修复/密码恢复 Pro/企业；企业版 ¥133/台 ≥2 台、离线注册）；② BetterZip 官网 macitbetter.com（BetterZip 6；$35；30 天全功能试用、无订阅；创建 ZIP/DMG/TAR/TGZ/TBZ/TXZ/TZ/Zstandard/Brotli/7z/XAR/ISO、RAR 经外部 CLI；原地 add/delete/rename/edit，外部编辑回写；AES-256 + 密码管理器 + 密码生成器；CLI/预设/AppleScript/Shortcuts/Automator；Finder 右键预设/工具栏/分享扩展；包内图像查看器免解压）；③ crates.io API：`liblzma` 0.4.9 为「Rust bindings to liblzma … forked from xz2」，features 全为 `liblzma-sys/*` → C 绑定；`rar` 0.6.2 MIT「Rust native RAR extractor based upon nom」；`rars` 0.13.6 features `default=["write","parallel","recovery","encryption","cjk-names"]`；④ 7-Zip 下载页：Linux/macOS 官方仅 console（A 复核 2026-12-30，B 未独立抓取） | https://www.bandisoft.com/bandizip/help/edition-comparison/ ；https://macitbetter.com/ ；https://crates.io/api/v1/crates/liblzma ；https://crates.io/api/v1/crates/rar ；https://crates.io/api/v1/crates/rars ；https://www.7-zip.org/download.html | fetch/API | 强（①–③ B 直接抓取）/中（④ A 复核转述） | §1 §2 §3 §4 §6 §7 | v2 新增 |
| E54 | Bandizip 版本对比页单列（用于速查）：线程 16/64/32、去广告 标准 ❌、商用 ✅ | https://www.bandisoft.com/bandizip/help/edition-comparison/ | fetch | 强 | §2 §4 §7 | 与 E53① 同一页面，单列便于引用 |
| E55 | BetterZip 官网（macitbetter.com）功能/价格页 | https://macitbetter.com/ | fetch | 强 | §2 §3 §4 | 与 E53② 同一页面，单列便于引用 |
| E56 | RustSec 公告原文复核（2026-12-30）：RUSTSEC-2026-0548（CVE-2026-115905；Patched **>=9.0.5**；修复为 opt-in：`ZipStreamReader::enforce_header_consistency(true)`、`ZipReadOptions::enforce_header_consistency(true)`、`ZipArchive::validate_header_consistency()`，默认关闭，仅升级不改变 ZipStreamReader 行为）；RUSTSEC-2026-0545（CVE-2026-115906；CVSS 6.5；AES 条目读取 `by_name_decrypt`、`aes-crypto`；Patched >=9.0.0） | https://rustsec.org/advisories/RUSTSEC-2026-0548.html ；https://rustsec.org/advisories/RUSTSEC-2026-0545.html | fetch | 强 | §4 §6 §7 §8 | v2 新增（引用 A 的发现并独立复核） |

## B. Rust 生态与安全公告证据

| ID | 证据 | 链接 | 取数方式 | 强度 | 用于 | 备注 |
|---|---|---|---|---|---|---|
| E29 | `unrar` crate（0.5.8，2025-02-19；README：rarlab UnRAR C 库高层封装、非纯 Rust；作者贡献部分 MIT/Apache-2.0） | https://github.com/muja/unrar.rs ；https://crates.io/crates/unrar | fetch/API | 强 | §4 §6 | v1 |
| E30 | RustSec advisory-db `crates/zip` 目录（9 个公告文件：2025-0168、2026-0367/0368/0369/0429/0545/0546/0547/0548） | https://github.com/rustsec/advisory-db/tree/main/crates/zip | API | 强 | §4 §6 §8 | v1 |
| E31 | `zip` crate（9.10.1，2026-12-22；MIT；MSRV 1.89；zip-rs/zip2） | https://crates.io/crates/zip ；https://crates.io/api/v1/crates/zip/9.10.1 ；https://github.com/zip-rs/zip2 | API | 强 | §4 §6 | v1 |
| E32 | `zip` RustSec 公告原文（9 条；多条针对 `extract()`/链接/权限/名称一致性；0545 AES 截断与空条目未验 HMAC；0548 本地头与中央目录名不一致，opt-in 修复；0547 仅 legacy-zip） | https://github.com/rustsec/advisory-db/tree/main/crates/zip ；https://rustsec.org/advisories/RUSTSEC-2026-0548.html ；https://rustsec.org/advisories/RUSTSEC-2026-0545.html | fetch | 强 | §4 §6 §7 §8 | v2：0548/0545 原文独立复核见 E56 |
| E33 | `flate2`（1.2.0，2026-12-27；MIT OR Apache-2.0；默认 `miniz_oxide` 纯 Rust、可选 zlib 等） | https://crates.io/crates/flate2 ；https://github.com/rust-lang/flate2-rs | API/fetch | 强 | §6 | v1 |
| E34 | `zstd`（0.14.6，2026-12-22；crates.io 许可字段 BSD-3-Clause；默认 C zstd-safe/zstd-sys；`rust-backend` 特性存在、成熟度待验）；`zstd-sys` 2.0.16+zstd.1.5.7 许可字段 BSD-3-Clause AND BSD-2-Clause | https://crates.io/crates/zstd ；https://crates.io/api/v1/crates/zstd-sys | API | 强（元数据） | §4 §6 §8 | v2：后端已由 A/评审员特性表复核，B 以元数据与特性名确认 |
| E35 | `xz2`（0.1.7，2022-06-06；MIT/Apache-2.0；liblzma C 绑定）；`liblzma` 0.4.9（2026-10-19；C 绑定，`liblzma-sys/*`） | https://crates.io/crates/xz2 ；https://crates.io/api/v1/crates/liblzma | API | 强 | §4 §6 | v2 更正：v1 曾误读为「Rust 实现待复核」，已确认 C 绑定（E53） |
| E36 | CPUI（DEEIX-AI/cpui；Apache-2.0 + NOTICE；0.4.3 2026-12-21；0.1.0 2026-11-28；README：纯 CPU 即时模式、无需 GPU/WebView、~28MB 静置、Win10/macOS13/Linux glibc2.28 验证、AccessKit、Fluent i18n/IME） | https://github.com/DEEIX-AI/cpui | 转述/README | 中–强 | §2 §6 §8 | v1 |
| E37 | `sevenz-rust` 0.6.1（2024-07-17，Apache-2.0）；`sevenz-rust2` 0.30.0（2026-12-22，Apache-2.0，MSRV 1.93，自述纯 Rust；默认特性 `aes256, bzip2, compress, ppmd, util`；`compress`→lzma-rust2；`bzip2`→bzip2 crate（默认后端按映射为纯 Rust，**sevenz-rust2 侧依赖树待 `cargo tree` 验证**）；`zstd` 可选 C；`lz4`→lz4_flex；`deflate`→flate2；`brotli`） | https://crates.io/crates/sevenz-rust2 ；https://crates.io/api/v1/crates/sevenz-rust2 ；https://github.com/hasenbanck/sevenz-rust | API/fetch | 强（元数据/特性）/中（功能自述） | §6 §8 | v2 用 crates.io features 字段复核默认 bzip2→bzip2 crate |
| E38 | `rars` 0.13.6（2026-12-22，Apache-2.0，MSRV 1.89；仓库 bitplane/rars，2026-05 创建；自述纯 Rust，支持 reading/extracting/writing/repairing；RAR14–RAR70 写入器；作者自述需更多规模化测试；**默认特性 `write, parallel, recovery, encryption, cjk-names`**；crate 累计下载约 311k、0.13.6 版本 9,423（评审员 2026-12-30 复核）） | https://crates.io/crates/rars ；https://crates.io/api/v1/crates/rars ；https://github.com/bitplane/rars | API/README | 强（元数据/特性）/中（功能自述） | §6 §8 §9 | v1 + v2 特性复核（E53③） |
| E39 | `bzip2` 0.6.1（2025-10-16；MIT OR Apache-2.0；**默认 `dep:libbz2-rs-sys` 纯 Rust**；`bzip2-sys` 可选 C）；`libbz2-rs-sys` 0.2.8（crates.io 许可字段 **bzip2-1.0.6**；纯 Rust 实现）；`lz4` 1.28.1（MIT，C 绑定）；`lz4_flex` 1.0.1（MIT，纯 Rust、无 unsafe） | https://crates.io/api/v1/crates/bzip2 ；https://crates.io/api/v1/crates/libbz2-rs-sys ；https://crates.io/api/v1/crates/lz4_flex ；https://github.com/trifectatechfoundation/bzip2-rs | API | 强 | §4 §6 | v2 更正：v1 写「bzip2 后端待复核」已关闭；`libbz2-rs-sys` 许可字段为 bzip2-1.0.6，随包声明 |
| E43 | `lzma-rust2` 0.27.0（2026-12-20；Apache-2.0；MSRV 1.85；自述纯 Rust，LZMA/LZMA2/LZIP/XZ 压缩+解压；与 sevenz-rust2 同作者） | https://crates.io/crates/lzma-rust2 ；https://crates.io/api/v1/crates/lzma-rust2 | API | 强（元数据）/中（自述） | §6 | v2 新增 |
| E44 | `tar` 0.4.47（本轮快照最新；MIT OR Apache-2.0） | https://crates.io/crates/tar ；https://crates.io/api/v1/crates/tar | API | 强 | §6 §2 评审 | v2 新增 |
| E45 | `zip` 9.10.1 特性全集（crates.io API）：`default = [aes-crypto, bzip2, deflate64, deflate, lzma, ppmd, time, zstd, xz]`；`bzip2 = [dep:bzip2, bzip2/default]`；`bzip2-rs = [dep:bzip2, bzip2/bzip2-sys]`；`zstd = [dep:zstd]`；`zstd-rs = [zstd, zstd/rust-backend]`；`deflate = [deflate-zopfli, flate2/zlib-rs]`；`lzma`/`xz` → lzma-rust2；`ppmd` → ppmd-rust；AES → RustCrypto | https://crates.io/api/v1/crates/zip/9.10.1 ；https://github.com/zip-rs/zip2/blob/master/Cargo.toml | API | 强 | §6 §4 | v2 新增（评审员 m00371 + A 复核 + B 独立读 crates.io/评审员转述） |
| E46 | `ziplyn` 为 crates.io 上另一项目（非 Astral-Yang/ziplyn 桌面工具） | https://crates.io/crates/ziplyn | API | 强 | §2 | v2 新增（命名消歧） |
| E47 | Bandizip 版本对比页（同 E54；线程数/广告/商用） | https://www.bandisoft.com/bandizip/help/edition-comparison/ | fetch | 强 | §2 §4 §7 | v2 |
| E48 | ZipLark 官网功能列（0.6.0；7z 仅解压、ZIP 仅解压；36★；4 个版本）与 GitHub v0.7.0 README 不一致 | 官网来源：评审员抓取转述（2026-12-29）；https://github.com/zhitongblog/ziplark | 转述 | 中 | §2 §5 | v2 新增 |
| E49 | `rars` 依赖特性字段（同 E38）：`default=["write","parallel","recovery","encryption","cjk-names"]` → 默认编译写入器 | https://crates.io/api/v1/crates/rars | API | 强 | §6 §8 | v2 新增 |
| E50 | `rar` 0.6.2（2026-12-28；MIT；「Rust native RAR extractor based upon nom」；仅解压、约 3.9k 行；**0.6.2 版本下载 19、crate 累计 11,974**（评审员 2026-12-30 复核）） | https://crates.io/api/v1/crates/rar | API | 强（元数据） | §6 §9 | v2 新增 |
| E51 | `sevenz-rust2` 的 `bzip2` 默认特性经 `bzip2` crate（纯 Rust 默认） | https://crates.io/api/v1/crates/sevenz-rust2/0.30.0 | API | 强（特性） | §6 | v2 新增（与 E37 同一 API） |
| E52 | `zstd` 默认 C（zstd-sys）；`zstd-rs` 0.1.0（2026-09-28；MIT/Apache-2.0；早期实现）作为独立观察 | https://crates.io/api/v1/crates/zstd ；https://crates.io/api/v1/crates/zstd-rs | API | 强（元数据） | §6 | v2 新增 |

## C. 未找到/失败/更正记录（透明性）

| 项 | 尝试 | 结果 |
|---|---|---|
| `unarak` | web_search（exa/bing 多查询）、官网猜测 | 未找到名为 unarak 的压缩工具一手页面；仅出现 `unar`/The Unarchiver 相关结果 → 标为待确认（E42） |
| WinRAR 价格 | buy.html 404、order.htm 404、shop JS 无正文 | 未取得价格数值（E20）→ §9 待验证 |
| WinZip 价格 | 定价页动态注入；store.winzip.com 被 Cloudflare 拦截 | 未取得金额（E23）→ §9 待验证 |
| BreeZip 官网正文 | curl 两次均为 JS 壳/空正文 | 以 Microsoft Store 元数据为准（E21/E22） |
| BreeZip 评分/内购 | v1 记「4.4/824」，2026-12-29/30 复核为 **4.7/51,649**、Premium $9.99/年 或 $19.99 买断、构建 2026-12-04 | **更正**：v1 值作废；E21 已更新。复现方式：`curl -sL` 取原始 HTML 后解析内嵌 JSON-LD（不经 JS 渲染）；分析员 A 用 JS 渲染抓取仅得标题，无法复验 |
| Keka App Store 价格 | 抓取 apps.apple.com/us/app/keka/id470158793 区域化显示约 ¥24 | 地区/时点价，未取得稳定官方定价口径 → 待验证 |
| Keka 许可 | 仓库根目录无 LICENSE；官网/App Store 未见开源声明 | 结论：**不得称开源**；是否另有许可待作者确认 |
| `liblzma` 实现性质 | v1 曾据 README 误读为「Rust 实现待复核」；2026-12-30 crates.io 复核 | **更正**：C 绑定（liblzma-sys；forked from xz2）→ E35/E53 |
| `bzip2` 后端 | v1 抓取 README 超时；2026-12-30 评审员与 B 复核 crates.io features | **更正**：默认 `libbz2-rs-sys` 纯 Rust（bzip2-1.0.6）→ E39 |
| `zstd` 后端 | v1 README 404；v2 由评审员/A/B 特性表复核 | 默认 C（zstd-sys）；`rust-backend` 待 S-8 → E34/E45 |
| `ziplark.com` 直抓 | B 2026-12-30 curl 返回 404 | 官网内容转述评审员抓取（E40/E48） |
| `zstd`/`bzip2` README raw | 返回 404/超时 | 以 crates.io API 元数据与 features 字段为依据 |
| A 的 Microsoft Store 抓取 | 仅得页面标题（JS 渲染） | 以 E21 原始 HTML JSON-LD 为准；B 已两次读取一致 |

> 备注：所有 URL 重定向/地区化内容（Apple、Microsoft Store、WinZip、WinRAR 商店）价格、评分、语言版本可能随时间、地区、促销变化；本文数值为 2026-12-29/30 观测快照。证据表由分析员 B 维护，最后更新 2026-12-30。
