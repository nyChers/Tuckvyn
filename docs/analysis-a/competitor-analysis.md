# 竞品分析 v3（交叉评审后修订）：Rust 跨平台桌面压缩工具（替代 Bandizip 方向）

> 作者：竞品分析员 A（独立完成 v1，未参看 B 的草稿；v2 为回应评审员 R1 的修订；v3 为回应复审 N1 与交叉评审的修订）  
> 日期：2026-12-29（v1/v2）；2026-12-30（v3）  
> 分支：`docs/analysis-a`（worktree `D:\Code\ZIP\.worktrees\analysis-a`）  
> 状态：v3；v2 已由评审员复审通过（r1-re-review-a.md @8e0110f，P1×6 与 P2×10 全部关闭）；v3 关闭复审 N1 并吸收交叉评审发现；逐条回应见同目录 `REVISION.md`、`review-notes.md`  
> 关联任务：tree `tree-7bd5188818922242` / task-1（v1）、task-9（修订）、task-5（交叉评审）；评审依据 `review/v1-review.md`（f3a7fc2）、`review/r1-re-review-a.md`（8e0110f）

---

## 1. 执行摘要与「替代 Bandizip」可行性判断

### 1.1 一句话结论

**可行，但有条件。** Rust 生态已能覆盖 ZIP / TAR / GZIP / BZIP2 / XZ / Zstandard / LZ4 / 7z 等主流格式的核心读写能力（多数有纯 Rust 实现）；本轮检索到用 Rust + CPUI 构建的可运行多格式管理器 Ziplyn（复用 `ziplark-core`，样本性质见 §1.3 的限定）。但「替代 Bandizip」不应再用「覆盖 80% 日常场景」这类无来源的比例表述，而应定义为：**达到 §1.5 所列可验收操作清单（压缩、解压、预览、右键、批处理、基础加密等，逐项标注对等/降级/不做），并叠加跨平台一致性、安全默认、无广告与包内检索/校验差异化**；不是逐项对等 Bandizip Pro。Bandizip Pro 的修复、密码恢复、杀毒扫描、图像预览等增值功能、长尾格式（ALZ/EGG 等）兼容，以及 CPUI 的生产成熟度，是需要分期投入/验证的硬约束。

### 1.2 关键判断与依据

| # | 判断 | 依据 | 证据强度 |
|---|---|---|---|
| J1 | Bandizip 免费/标准版可免费用于个人与商业用途；**标准版含广告**（版本比较页「去除广告」Standard ❌ / Pro ✅ / Enterprise ✅），去广告与高级功能属 Pro/Enterprise 付费点。Pro 单用户买断价：中文购买页 ¥199，英文购买页 US$30；企业版约 ¥133/台（中文版本比较页）、US$20（英文购买页），按页面与语言分列 | 中文购买页原文「购买许可证以移除试用版中的广告，并解锁仅在 Bandizip Pro 中提供的高级功能」；英文购买页为 "trial edition" 广告措辞；英文 license-policy 载明 Standard Edition 可用于个人与商业；官方更新记录 v7.22（2021-11-18）有「Fix a bug that advertisements are not displayed correctly on the Standard Edition」；版本比较页（2026-12-30 复抓，E51）：列三版本，去除广告 Standard ❌ / Pro ✅ / Enterprise ✅，解压线程 16/64/32，Pro 含密码管理器/修复/图像预览/密码恢复/反恶意软件扫描，Enterprise 含可升级许可证与离线注册、不含密码恢复 | A（官方；广告措辞按页面分开，详见 §5）；英文价格与措辞为评审组核验（B 级） |
| J2 | 7-Zip / NanaZip / PeaZip 免费无广告，强在格式覆盖与 Windows 壳集成；但「界面老旧、无包内原生预览/修复」是评审组观察或本轮未取得官方说明的推断，且「用户会因此迁移」是**待验证假设 H1** | 7-Zip 官网功能列表未提预览/修复/包内编辑（未见官方说明≠不支持）；NanaZip 为 7-Zip 衍生（本轮未取得预览/修复/编辑的官方说明）；Bandizip 免费/试用渠道含广告（购买页、更新日志）；用户不满证据仅 1 帖 + 27 评分（C，§7.2） | A（事实）+ 推断/待验证（需求假设 H1） |
| J3 | 新一代 Rust 竞品已展示「预览 + 检索 + 校验 + 右键 + 加密密码本」产品形态（是否已规模化验证为另一问题） | Ziplyn（Astral-Yang/ziplyn，MIT，Rust + CPUI + ziplark-core，v1.1.1，2026-12-26）README 自述快速预览、嵌套下钻、grep、diff、SHA-256/SHA-1/CRC32 清单；ZipLark（MIT，Tauri 2 + Rust，GitHub 标签 v0.7.0；官网标 0.6.0，口径不一致）CLI + MCP + in-place 修改 | B（README 自述，性能与稳定性未复现；版本口径不一致已注明） |
| J4 | 用 UnRAR 派生代码（如 `unrar` crate）解 RAR 须承担 UnRAR 许可义务；**「RAR 只能读不能写」不是技术事实**——存在独立纯 Rust RAR 写入实现 `rars`（0.13.6，Apache-2.0，默认特性含 `write`，自述可读写修复）与仅提取的 `rar`（0.6.2，MIT）。本项目**仍不开放 RAR 创建**，理由是算法专有与独立实现的法务风险未评估、rars 为 0.13.x 且 2026-05 才首发、写入维护面大，而非「法律禁止」 | `unrar` crate（muja/unrar.rs）自述「High-level wrapper around the unrar C library provided by rarlab … can only extract and list archives, it cannot create them」；7-Zip License 的 unRAR restriction 原文；crates.io `rars`/`rar` 元数据（2026-12-30，E55） | A（事实）；rars 写入成熟度与法务结论为推断/待验证 |
| J5 | 主流压缩底座可主要走纯 Rust 或宽松许可；**默认构建的 C 绑定可收敛为 zstd（zstd-sys）与可选 RAR（UnRAR C++）**：bzip2 自 0.6 起默认纯 Rust（libbz2-rs-sys），XZ/LZMA 走 lzma-rust2，DEFLATE 走 miniz_oxide/zlib-rs，7z 走 sevenz-rust2 | crates.io 元数据（2026-12-30，E53/E54/E58）；§8.1 | A（版本与依赖边界以 2026-12-30 抓取为准） |
| J6 | 必须在 2026 年就把「解压路径安全」当作一等功能，且不能把 `zip` crate 的 `extract` 当作安全落盘接口 | `zip` 的 RustSec 公告共 9 条（RUSTSEC-2025-0168、2026-0367/0368/0369/0429/0545/0546/0547/0548，其中 0369 为 CVSS 9.1 CRITICAL；多条直接针对 `ZipArchive::extract`/`ZipStreamReader::extract`）。修复口径：2026 年除 0548（>=9.0.5）外为 >=9.0.0；2025-0168 为 >=2.3.0；**安全下限 >=9.0.5，本项目锁 9.10.1**（2026-12-22 发布）；0548 的修复为 opt-in 头一致性校验，仅升级不生效；Bandizip 2025–2026 连续修复 CVE-2025-8088、CVE-2025-33027、KVE-2026-2462 等 | A（RustSec 包页与公告，E35/E56） |
| J7 | CPUI 可用但年轻，不能把项目押在单一 0.x UI 上 | CPUI 仓库 2026-11-28 创建、v0.4.3（2026-12-21）、284 commits、33 open issues；v0.4.3 修订 Windows 文本渲染与 X11 XIM 中文输入崩溃；本轮检索到的生产使用者是 Ziplyn（2026-12-18 创建，README 自述基于 CPUI 0.4，B 级） | A（元数据）+ B（Ziplyn 自述）+ 推断 |
| J8 | **HatchZip（第二轮新增竞品）证明了「盘满时就地/低磁盘解压」是真实且可工程化的细分需求，但它不是通用压缩管理器**：默认边解压边从尾部截断归档（输出+最大 unit+余量≈仅输出大小）；0.2.0/0.2.1 起才有 `pack`（ZIP/7z/zst）、`convert`、`edit`（仅 ZIP 且需整包副本空间）；MIT OR Apache-2.0 + UnRAR 例外；GUI 用 Slint ~1.19.1；约 10 周 17 个 release、203k 行 Rust、38 贡献者但主维护者 698/998 提交；2 个月 9 条已发布安全公告（4 High），集中在 sidecar/journal 信任、链接逃逸与截断覆盖。**对本项目**：v1（P0）不吸纳 in-place；v1.x 后段或 v2.0 作为默认关闭的 opt-in「低磁盘解压模式」评估，先拒绝加密/链接/覆盖/跨盘/分卷/压缩 tar/solid，须满足独立引擎、两步提交+读回+原子 journal、profile 绑定、restore、按 FS 保守空间记账等门槛（详见 `hatchzip-analysis.md` §8） | GitHub API（2026-12-31：4,297 stars/165 forks/创建 2026-10-21）；README/Cargo.toml/源码整包（203,460 行 Rust；Slint）；docs/how-it-works.md；docs/security-triage.md 9 条公告；docs/benchmarks.md（作者自述）；Releases 17 个；Issues #619/#650 | A（一手仓库/文档）／B（benchmark 自报） | 第二轮 HatchZip 深度分析（`hatchzip-analysis.md`，E64–E82） |

### 1.3 可行性拆解（事实 / 推断）

**事实**
- 基础压缩：`zip` 9.x（MIT，crates.io 9.10.1 于 2026-12-22 发布）、`flate2`（MIT/Apache-2.0，默认纯 Rust `miniz_oxide`）、`lz4_flex` 1.0.1（MIT，纯 Rust）、`lzma-rust2` 0.27.0（Apache-2.0，纯 Rust 移植）、`sevenz-rust2` 0.30.0（Apache-2.0，纯 Rust 7z 压缩/解压）均可用于主要路径（§8）。`zip` 9.10.1 默认特性中**仅 `zstd` 指向 C**（zstd-sys）：`bzip2` 经 `bzip2/default`→`libbz2-rs-sys`（纯 Rust）、`deflate`/`deflate64`/`lzma`/`xz`/`ppmd`/`aes-crypto` 均为纯 Rust；`bzip2-rs` 特性名易误读，实为 C。`sevenz-rust2` 默认特性含 bzip2（后端待验证），可选 `zstd` 为 C。纯 Rust 默认构建需显式配置（§8.2）。
- Ziplyn 仓库 2026-12-18 创建，到 2026-12-26 已发布至 v1.1.1（8 天）；它复用 ZipLark 的 `ziplark-core`（ZipLark 仓库 2026-06-15 已创建），README 自述基于 CPUI 0.4（B 级）。这组日期**只说明「存在可运行产物 + 生态可组合」，不构成「从零自研引擎约 10 天可完成」的工期证据**（建库≠开工、复用≠自研、小版本≠完整替代）。
- Bandizip 免费/标准版支持 40+ 种格式解压与 ZIP/7Z/TAR 等创建，且官方 license-policy 明确 Standard Edition 可用于个人与商业（E04 原文）；同时标准版含广告（版本比较页 2026-12-30 复抓，E51：去除广告 Standard ❌ / Pro ✅ / Enterprise ✅；中文购买页「移除试用版中的广告」；英文购买页 "trial edition"；v7.22 日志提及 Standard Edition 广告显示）。版本比较页还显示：解压线程 Standard 16 / Pro 64 / Enterprise 32；Pro 含密码管理器、修复、图像预览、密码恢复、反恶意软件扫描；Enterprise 含可升级许可证、离线注册，不含密码恢复（E51）。这抬高了「免费替代」的最低门槛：**免费≠无广告、免费≠64 线程、免费≠修复/预览**。

**推断**
- 若要替代 Bandizip 的日常使用，**必须**具备：ZIP/7z/TAR/GZIP 的创建与解压、RAR/RAR5 只读、ZIP/7z 加密、UTF-8/中文文件名、Win11 新右键菜单、拖放、大小/进度/错误恢复、包内预览。缺少「包内预览/右键」任一项都会让迁移用户明显回退。
- **不必在 v1 对标**：RAR 创建（法律限制）、Bandizip Pro 的密码恢复、杀毒扫描、完整压缩包修复（可先做「完整性测试 + 尽力恢复」）。
- 建议先做 **引擎层（`tuckvyn-core`）+ CLI**，再嵌 CPUI；UI 不应直接依赖具体压缩 crate，保留换壳（Tauri/egui/原生）余地。

### 1.4 建议的 MVP 边界（供架构师参考，非架构设计）

1. 引擎：ZIP（含 AES-256 / ZipCrypto 读、ZIP64、分卷）、7z（读+写，AES-256）、TAR 及其 gz/bz2/xz/zst 变体、单流 gz/bz2/xz/zst/lz4；RAR/RAR5 只读（可选特性，隔离 C++ 边界）。
2. 体验：浏览/预览（文本/图片/hex）、拖放、批量解压、进度与取消、错误报告、密码本（先不写 OS 钥匙串也行）。
3. 壳集成：Windows 11 右键（Sparse MSIX 或安装器注册）、Windows 10 经典菜单、macOS Quick Action/Quick Look（后置）、Linux 文件管理器脚本。
4. 明确不做：RAR 创建、密码恢复、杀毒扫描、云同步、移动端。

### 1.5 MVP 操作验收清单（替代「80% 场景」的可验收判据）

> 说明：v1 的「80% 日常场景」无来源、场景集合未定义、不可验收，已删除。下表把「替代 Bandizip」落到逐项操作与判据，供架构师/评审员作为范围与验收讨论的输入；「对等/降级/不做」为建议口径（推断），最终由设计阶段确认。

| # | 操作场景 | 对照 Bandizip | 本项目 MVP 目标 | 可验收判据（可测试） |
|---|---|---|---|---|
| 1 | 新建 ZIP/7z（含中文文件名、空目录、大文件） | 对等（免费/Standard） | 对等 | 产物可由 7-Zip 与 Bandizip 打开；中文名与时间戳 round-trip 一致；ZIP64 大文件样本通过 |
| 2 | 解压/创建 TAR 及 tar.gz/bz2/xz/zst/lz4、单流 gz/bz2/xz/zst/lz4 | 对等/部分（LZ4 仅解压，Bandizip 是否创建 LZ4 待验证） | 对等（BZIP2 默认纯 Rust；Zstd 若切 rust-backend 的成熟度另行 PoC） | 各格式解压结果校验和一致；可取消、错误信息明确 |
| 3 | 读 RAR/RAR5（含分卷、加密头） | 对等（免费） | 对等：**RAR 只读是替代 Bandizip 的门槛，必须提供**；以可选 `archive-rar` feature 隔离 C++ 边界并保持可关闭；默认构建是否含 RAR C++ 由产品/法务评审，不应因默认关闭而缺失 RAR 读取 | 加密 RAR、分卷样本可列出与解压；构建不含 RAR feature 时给出明确提示而非崩溃 |
| 4 | 解压 40+ 长尾格式（ALZ/EGG/WIM/CAB 等） | 对等（免费） | 降级/分期：首期仅纯 Rust 可达路径（ZIP/7z/TAR/ISO/CAB 等），ALZ/EGG 明确列为不做或后置 | 对不支持格式返回明确错误；不虚构支持 |
| 5 | 加密：ZIP AES-256 读写、7z AES-256、ZipCrypto 读 | 对等（免费） | 对等（7z AES-256 写入以 sevenz-rust2 PoC 实测为准） | 加密包在 7-Zip/Bandizip 打开成功；错误密码报错不崩溃 |
| 6 | 右键菜单、拖放、文件关联/默认程序 | 对等 | 对等（Win10/11 安装器与 Sparse MSIX；macOS/Linux 脚本后置） | 实机安装后菜单项出现并可触发压缩/解压；拖入/拖出可用（CPUI 拖放能力需 PoC） |
| 7 | 包内预览（文本/图片/hex） | 图片预览属 Pro；文本预览免费版是否可用待验证 | 对等或超出（免费提供） | 大文件预览不阻塞 UI；不可信图片走受限解码（像素/内存上限） |
| 8 | 批处理：多选解压/压缩/测试、进度与取消 | 对等（待验证） | 对等 | 千级文件批量任务可取消、进度准确、失败项可重试 |
| 9 | 密码本、压缩包修复、密码恢复、杀毒扫描 | Pro 付费能力 | 不做/后置（仅保留可选密码本） | 不纳入 MVP 验收；在范围说明与 UI 中明示边界 |
| 10 | CLI/脚本自动化（批处理、JSON 输出、退出码） | Bandizip 是否提供 CLI 待验证 | 差异化（加分项） | 退出码与 `--json` schema 有自动化测试；写操作需显式授权 |

---

## 2. 调研方法、证据分级与边界

- **一手优先**：优先抓取厂商官网、购买/许可页、官方更新记录、GitHub 仓库 README/License/Cargo.toml、GitHub API 元数据、RustSec 公告。搜索引擎结果只用于发现链接。
- **访问日期**：除特别标注外均为 **2026-12-29**（本机 Asia/Hong_Kong）；v3 新增/复抓条目标注 **2026-12-30**。
- **证据强度标注**：
  - **A** = 官方文档/官方仓库源码或清单（可直接引用原文）；
  - **B** = 官方仓库 API 元数据、官方 README 的自述性能、评审组交叉注记等（可信但未独立复现）；
  - **C** = 社区论坛/评分等轶事证据（仅代表个体，不可外推为普遍事实）；
  - **待验证** = 本轮未取得一手证据，不得在对外材料中当事实使用。
- **已记录的抓取失败**（不影响结论，但影响覆盖面）：docs.rs、lib.rs 被超时/Cloudflare 拦截；`raw.githubusercontent.com` 的 rars/bzip2-rs/zstd-rs Cargo.toml 多次超时/404（v3 改用 crates.io API 元数据，E53）；Keka Mac App Store 价格页无法抓取（JS 渲染）；`meta.appinn.net` 帖子仅通过搜索摘要引用；apps.microsoft.com 的 BreeZip 页 A 复抓仅得标题（JS 渲染）；评分/构建日期/内购改用 B 取得的 Store 快照（B 的证据 E21，B 级，A 未独立复现）；Bandizip 帮助目录只确认页面存在，未逐页抓取内容（E50）；RustSec 公告细节（0548 修复为 opt-in、0545 AES 读取）由评审员/Lead 抓取后回填（E56/E57）；Parallel 抓取需逐 URL 批准，作为子代理未启用；CPUI 的 DragOut/docs.rs 由架构师技术调研引证，A 未独立复抓（E59，B 级）。
- **独立性**：v1 未读取 B 的草稿、架构师设计文档，v1 独立性不变（B 的 v1 与架构师 tech-research 在 task-5 交叉评审阶段才阅读，仅用于交叉质疑，不回流改写 v1 的独立结论）。v2 修订只依据评审员对本文档的评审意见（`review/v1-review.md`，f3a7fc2）与 Lead 转述的交叉注记（E21/E22/E49）；评审员回填的核验事实（Bandizip 英文页价格与措辞、Ziplyn v1.1.1 日期、zip/lzma-rust2 版本、Keka 许可未识别）在正文以「评审组核验」或 B 级标注。v3 依据评审员复审（r1-re-review-a.md @8e0110f，N1）、交叉评审发现，以及 2026-12-30 对 BetterZip 官网、7-Zip 下载页、Bandizip 版本比较页与帮助目录、crates.io API、RustSec 索引的直接复抓。

---

## 3. 竞品全景

> 「unarak」在可检索范围内没有对应的知名压缩工具；检索结果指向 The Unarchiver 的命令行工具 **unar/lsar** 及其 macOS GUI。本文按 **The Unarchiver / unar** 处理，并在 §11 列为待验证（若用户所指另有其物，请纠正）。

### 3.1 必含竞品

| 竞品 | 开源/闭源与许可 | 平台 | 维护活跃度（截至 2026-12-29） | 核心格式与定位 |
|---|---|---|---|---|
| **Bandizip** | 闭源商业；Bandisoft | Windows 10/11 x64/ARM64（另有 Bandizip for Mac 独立产品，不在本次评估范围） | 高：最新 v8.03（2026-12-20）；v8.0 于 2026-12-10 发布，10 天内 4 个版本 | 写 ZIP/7Z/ZIPX/TAR/TGZ/LZH/ISO/GZ/XZ/EXE(SFX)；读 40+（含 RAR/RAR5、ALZ、EGG、WIM、ZSTD、LZ4）；体验标杆 |
| **7-Zip** | 开源：主体 GNU LGPL，含 unRAR restriction 代码与 BSD 3-clause 代码 | Windows XP–11/Server（x86/x64/ARM64）GUI；Linux（x86-64/x86/arm64/arm）与 macOS（arm64/x86-64）仅官方 console 版本，无官方 GUI（下载页 2026-12-30 复核，E52） | 高：26.06（2026-11-06）；Igor Pavlov 维护 | 写 7z/XZ/BZIP2/GZIP/TAR/ZIP/WIM；读 APFS/AR/ARJ/CAB/CHM/CPIO/CramFS/DMG/EXT/FAT/GPT/HFS/IHEX/ISO/LZH/LZMA/MBR/MSI/NSIS/NTFS/QCOW2/RAR/RPM/SquashFS/UDF/UEFI/VDI/VHD/VHDX/VMDK/XAR/Z 等；87 种语言；无广告 |
| **NanaZip** | 开源：自有代码 MIT；7-Zip 衍生部分沿用 7-Zip License（LGPL + unRAR restriction + BSD 3-clause）；图标 CC BY-ND 4.0 | 仅 Windows 10/11（MSIX 包 + 便携 zip） | 高：滚动发布；最新 7.0.1935.0 /「NanaZip 7.0, version 2612.1」2026-12-18；同步 7-Zip 26.06 主线与 7-Zip ZS | 继承 7-Zip 全部格式 + ZS 扩展（Zstd/LZ4/Lizard/Brotli 等，细项待核）；新增大量只读格式（exFAT/ZFS/WOF/GGUF/SafeTensors/注册表 hive/.NET 单文件等，见发布说明）；现代 Win11 右键 |
| **ZipLark** | 开源 MIT（© 2026 doaipm）；RAR 解压依赖官方 libunrar（受 UnRAR 许可约束） | Windows / macOS / Linux（Tauri 2 桌面 + CLI + MCP） | 中：仓库 2026-06-15 创建，2026-12-26 有推送；36 stars、1 fork、0 open issues；GitHub 版本 v0.7.0，官网标 0.6.0（版本不一致，需注明） | 读 ZIP/RAR/RAR5/7z/tar/ISO/压缩 tar 变体/ar/deb/ipk/rpm/cpio/xar/xip/cab 等；写 ZIP(AES-256)/7z/tar；包内原地增删改；CLI `--json`；MCP server（读工具 + 需 `--allow-write` 的写工具） |
| **Ziplyn** | 开源 MIT（保留上游 doaipm 版权；CPUI 为 Apache-2.0，须携带其 NOTICE；RAR 解压受 UnRAR 许可约束） | Windows（Store + NSIS/MSI/便携）、macOS（dmg）、Linux（deb/AppImage） | 新而快：仓库 2026-12-18 创建，最新 v1.1.1（2026-12-26）；127–128 stars、6 forks、5 open issues；Rust + CPUI + `ziplark-core`（基于 ZipLark）；注意 crates.io 上 `ziplyn` 是另一个无关 CLI 项目 | 自述 22 读/13 写：ZIP（AES-256 写；可读 ZipCrypto）、7z（AES-256）、RAR/RAR5 只读（分卷/SFX/加密头）、TAR 及 tar.gz/bz2/xz/zst/lz4、单流 gz/bz2/xz/zst/lz4；ISO/deb/ar/ipk/rpm/cpio/xar/xip/cab(Store+MSZIP) 只读。预览、嵌套下钻、grep、diff、哈希清单 |

### 3.2 自行检索补充的竞品

| 竞品 | 开源/闭源与许可 | 平台 | 维护活跃度（截至 2026-12-29） | 核心格式与定位 |
|---|---|---|---|---|
| **WinRAR** | 闭源商业（RARLAB / win.rar GmbH）；RAR 压缩算法专有 | Windows（官网 7.30 面向 Win 10/11；RARLAB 另有 macOS/Linux/移动版本，本次未评估） | 活跃：官网展示 WinRAR 7.30；自称 500M+ 用户、40+ 语言（厂商口径） | RAR/RAR5 创建与解压（专有）；同时支持 ZIP 创建及多种格式解压；恢复记录/加密头/分卷；老牌付费工具。价格与试用条款本轮未取得（待验证） |
| **PeaZip** | 开源：LGPLv3（文档 GNU FDL），Lazarus/FreePascal 构建 | Windows / Linux（x86_64、x86；ARM 实验性）/ macOS（Apple Silicon & Intel）/ BSD | 活跃：11.5.0；GitHub `peazip/PeaZip` | 读 200+ 格式；写 7Z/ARC/Brotli/BZ2/GZ/PEA/TAR/WIM/Zstandard/ZIP；RAR 解压开箱即用（7-Zip/p7zip 开源实现），创建 RAR 仅在装有 WinRAR 时可用；AES/Twofish/Serpent + 可选「密码+密钥文件」双因素；无广告、官网声明不收集用户数据；可把 GUI 任务导出为 CLI 脚本 |
| **BreeZip** | 闭源免费（freeware）；公司/团队信息官网未详述 | 仅 Windows，仅通过 Microsoft Store 分发 | 中：官网版权 2020–2022（不可单独作停更推断）；B 的 Store 快照（E21，B 级，A 未独立复现）显示构建日期 2026-12-04、评分 4.7/5（51,649 条） | 定位「WinRAR 的免费替代」的解压器：解压 RAR/ZIP/7Z/ISO/BZIP2/GZIP/TAR/XZ 等；官网称「Completely free, free to open, browse and extract archive files」；创建/预览/加密/右键官网未提及（待验证）；B 的 E21（B 级，A 未独立复现）显示 Premium 内购（$9.99/年 或 $19.99 买断），"No Ads" 列在 Premium 权益中 |
| **WinZip** | 闭源商业（Corel Corporation） | Windows / Mac / Web / 企业部署 | 商业推进：订阅制三档套件（Standard/Pro/Ultimate）+ Enterprise 报价 | 老牌 ZIP 工具；企业版强调 AES-256-GCM、FIPS 140-3、IT 恢复密钥、集中策略、量价；套件捆绑备份/安全擦除/PDF/图片管理/安全分享等；21 天试用，到期阻止访问；30 天退款；网页有「WinZip Ad Remover」组件（推断其含广告体验）；具体价格未渲染（待验证） |
| **Keka** | 官网免费下载 + Mac App Store 付费购买/捐赠；GitHub 未识别到许可文件（API license=null）；具体许可条款本轮未取得 → 不得称开源，不可复用其代码/图标，须以仓库 LICENSE 实测为准 | macOS（官网 v1.6.8，要求 OS X 10.10+）；另有 iOS 版本（仓库描述） | 中：官网 v1.6.8；GitHub 7,848 stars、312 forks、276 open issues，2026-11-09 有推送 | 写 7Z/ZIP/TAR/GZIP/BZIP2/XZ/LZIP/DMG/ISO/BROTLI/ZSTD/LRZIP/AAR/WIM；读 7Z/ZIP/ZIPX/RAR/TAR…/EXE/CAB/WIM/MSI/IPA/XIP/APK/APPX/XPI/WPRESS 等；拖到 Dock 图标即压缩；7z 用 AES-256，ZIP 用传统 Zip 2.0 加密（官网原文）；支持分卷；设默认解压器需 KekaExternalHelper |
| **BetterZip 6** | 闭源商业（MacItBetter，Robert Rezabek）；「Independent since 2006」 | macOS | 中：官网 v6 在售，购价页更新于近期（无版本日期） | 写 ZIP/DMG/TAR/TGZ/TBZ/TXZ/TZ/Zstandard/Brotli/7-Zip/XAR/ISO（RAR 通过外部 CLI 创建）；读 30+ 格式；合并 .001/.002 分卷；ePub 与 winmail.dat；Quick Look/全屏图片与漫画预览；**包内原地编辑**；Finder 右键与工具栏、Spotlight 导入器、Collect 模式；预设+过滤+AppleScript/Shortcuts/CLI/Automator；AES-256 + 密码库 |
| **The Unarchiver / unar** | GUI：MacPaw 分发（闭源）；命令行 `unar`/`lsar` 开源（XADMaster 系，具体许可本轮未核验，待验证） | GUI 仅 macOS；`unar`/`lsar` 可运行于 macOS/Windows/Linux | 中：MacPaw 页面显示 The Unarchiver 4.3.9（2025-03-18）；unar 是跨平台批量解压的常用参考实现 | 仅解压/列目录，不创建归档；格式覆盖广（RAR/7z/tar/zip 等；完整清单待验证）；作为「老牌兼容性只读后端」参照 |
| **HatchZip**（第二轮新增） | 开源：**MIT OR Apache-2.0**（`Cargo.toml`/`LICENSE-MIT`/`LICENSE-APACHE`）+ **`LICENSE-UNRAR`** 约束 RAR 解码（`vendor/unrar-ng-sys`）；GitHub API license 字段仅识别 `Apache-2.0` | Windows 10/11（x64）、macOS（Apple Silicon/Intel，签名+公证）、Linux（AppImage 等）；Android 测试版（0.2.1）；Windows 未签名 | 极高：仓库 2026-10-21 创建，10 周 17 个 release（v0.1.0 10-22 → v0.2.1 12-30）；4,297 stars/165 forks/22 open issues（2026-12-31）；38 贡献者、核心 1 人 | **就地（in-place）解压器**：边解压边截断归档，输出+最大 unit+余量；读 ZIP/7z/tar.*/单流 xz/zst/gz/bz2/RAR/RAR 卷/split ZIP/ar/.deb/rpm(keep)/ISO/UDF；0.2.0 起 `pack` ZIP/7z/zst（AES-256 可选）；0.2.1 `convert`/`edit`（仅 ZIP）/`cleanup`/`watch`/Quick Look；加密包不可就地；solid RAR 仅 keep；无分卷写入、无 RAR/7z 编辑、无 MCP |

### 3.3 与架构直接相关的框架：CPUI（非竞品，单独评估见 §9）

- **CPUI**：Apache-2.0，Rust 原生 CPU 渲染 UI 框架，v0.4.3（2026-12-21），仓库 2026-11-28 创建，3.1k stars、284 commits、33 open issues；README 声明 Windows 10 / macOS 13 / Linux glibc 2.28 已「Verified」，iOS/Android 为 Experimental；Ziplyn 是其可核实的生产样本。详见 §9。

---

## 4. 功能矩阵

> 读法：✓=官方/README 明确支持；△=部分支持或需附加条件；✗=官方未提供或明确不支持；「待验证」=本轮无一手证据。表内「未提及」不等于「不支持」。

### 4.1 格式、平台与维护

| 竞品 | 创建/写入 | 读取/解压 | 平台 | 更新活跃 | 许可性质 |
|---|---|---|---|---|---|
| Bandizip | ZIP、7Z、ZIPX、TAR、TGZ、LZH、ISO、GZ、XZ、EXE(SFX) | 40+ 格式（含 RAR/RAR5、ALZ、EGG、WIM、ZSTD、LZ4） | Win 10/11 x64/ARM64 | 极高 | 闭源商业 |
| 7-Zip | 7z、XZ、BZIP2、GZIP、TAR、ZIP、WIM | 30+ 格式（含 RAR、DMG、NTFS、APFS 等） | Windows GUI；Linux/macOS 仅 console（E52） | 极高 | LGPL + unRAR restriction + BSD |
| NanaZip | 继承 7-Zip + ZS 扩展（Zstd/LZ4 等） | 继承 7-Zip + 新增只读格式 | Windows 10/11 | 极高 | MIT（自有）+ 7-Zip License |
| WinRAR | RAR/RAR5、ZIP | RAR、ZIP、7z、TAR、GZ、CAB 等（待完整核验） | Windows（7.30） | 高 | 闭源商业 |
| PeaZip | 7Z、ARC、Brotli、BZ2、GZ、PEA、TAR、WIM、Zstd、ZIP | 200+ | Win/Linux/macOS/BSD | 高 | LGPLv3 |
| BreeZip | 未提及（待验证） | RAR、ZIP、7Z、ISO、BZIP2、GZIP、TAR、XZ | Windows（Store） | 低/不明 | 闭源免费 |
| WinZip | ✓（ZIP 及套件内格式；细节待核） | ✓ | Win/Mac/Web | 高（商业） | 闭源商业 |
| ZipLark | ZIP(AES-256)、7z、tar | ZIP、RAR、RAR5、7z、tar、ISO、tar.*、ar/deb/ipk/rpm/cpio/xar/xip/cab 等 | Win/macOS/Linux | 中 | MIT（RAR 依赖 UnRAR） |
| Ziplyn | 自述 13 种：ZIP、7z、TAR、tar.gz/bz2/xz/zst/lz4、单流 gz/bz2/xz/zst/lz4 | 自述 22 种：上述 + RAR/RAR5、ISO、deb/ar/ipk/a、rpm/cpio、pkg/mpkg/xar/xip、cab(Store+MSZIP) | Win/macOS/Linux | 高（新项目） | MIT + Apache-2.0 依赖 + UnRAR |
| Keka | 7Z、ZIP、TAR、GZIP、BZIP2、XZ、LZIP、DMG、ISO、BROTLI、ZSTD、LRZIP、AAR、WIM | 7Z、ZIP、ZIPX、RAR、TAR…、EXE、CAB、WIM、MSI、IPA、XIP、APK、APPX、XPI、WPRESS 等 | macOS | 中 | 免费/付费；许可条款未取得（不得称开源） |
| BetterZip | ZIP、DMG、TAR、TGZ、TBZ、TXZ、TZ、Zstd、Brotli、7-Zip、XAR、ISO；RAR 需外部 CLI | 30+ | macOS | 中 | 闭源商业 |
| unar | ✗（只解压/列目录） | 广（RAR/7z/tar/zip 等） | Win/Linux/macOS CLI；GUI 仅 macOS | 中 | 待验证 |
| HatchZip | 0.2.0+：`pack` ZIP/7z/zst（AES-256 可选）；0.2.1 `convert`（转 ZIP）、`edit`（仅 ZIP 增删改名） | ZIP（含 SFX/ZIP64）、split ZIP（.zip.001 与原生 .z01…zip）、7z（含多卷）、tar、tar.gz/bz2/xz/zst、单流 xz/zst/gz/bz2、RAR/RAR5 与卷集、ar、.deb、rpm（仅保留）、ISO 9660/UDF | Win 10/11 x64、macOS (ARM/Intel)、Linux；Android 测试版；CLI | 极高（10 周 17 版） | MIT OR Apache-2.0 + UnRAR 例外（RAR 解码 C++） |

### 4.2 体验、安全与商业化

| 竞品 | 预览 | 右键/壳集成 | 批处理/CLI | 包内编辑 | 加密 | 修复/恢复 | 广告/付费 |
|---|---|---|---|---|---|---|---|
| Bandizip | 图像预览（Pro；E51 版本比较页图像预览 Standard ❌ / Pro ✅；文本预览是否免费待验证） | Windows 11 右键、文件关联 | ✓ 官方帮助有「命令行参数」文档（E50；批量重载细节待核） | ✓ 官方帮助有「在压缩包内直接编辑并保存」与「不解压修改压缩包」教程（E50；是否 Standard 免费可用待验证） | AES-256；密码管理器（Pro） | 修复压缩包（Pro）、密码恢复（Pro；企业版不含）、反恶意软件扫描（Pro，E51） | 标准版含广告（E51：去除广告 Standard ❌ / Pro ✅ / Enterprise ✅）；Pro ¥199（中文页）/ US$30（英文页）；解压线程 Standard 16 / Pro 64 / Enterprise 32（E51）；企业版约 ¥133/台（中文页）/ US$20（英文页），2 台起 |
| 7-Zip | 本轮未取得包内原生预览的官方说明 | Windows 壳集成、资源管理器菜单 | ✓ GUI + CLI | 本轮未取得官方说明 | AES-256（含加密头） | 本轮未取得官方「修复」功能说明；完整性测试待核 | 免费、无广告 |
| NanaZip | 本轮未取得包内原生预览的官方说明 | Windows 11 现代菜单（MSIX）、文件管理器（WIP，待核） | 待验证（CLI 派生自 7-Zip） | 本轮未取得官方说明 | 继承 7-Zip AES-256 | 待验证 | 免费、无广告 |
| WinRAR | 内置查看器（待核） | Windows 壳集成 | ✓ `rar`/`winrar` CLI | ✗（待核） | AES-256、加密文件名、恢复记录 | ✓ 恢复记录/重建（官方功能，细节待核） | 付费买断；试用条款/价格待验证 |
| PeaZip | 待验证 | 部分（待验证） | ✓ 可导出 CLI 脚本 | 待验证 | AES/Twofish/Serpent + 密钥文件双因素；密码管理 | 未见官方说明 | 免费、无广告 |
| BreeZip | 未提及 | 未提及 | 未提及 | 未提及 | 未提及 | 未提及 | 免费；B 的 E21（B 级，A 未独立复现）：Premium $9.99/年 或 $19.99 买断，"No Ads" 列 Premium 权益 → 免费版广告推断（待验证） |
| WinZip | 待验证 | 待验证 | 企业部署/批量（待核） | 待验证 | AES-256-GCM、FIPS 140-3（企业）；IT 恢复密钥 | 待验证 | 订阅制；21 天试用；含 Ad Remover 组件（推断含广告） |
| ZipLark | 未提及 | 未提及（Tauri 桌面） | ✓ CLI（`--json`）+ MCP（写工具需 `--allow-write`） | ✓ in-place add/mv/rm（自述） | ZIP AES-256；RAR 加密头可读 | 完整性测试（test）；修复/恢复未见 | 免费开源、无广告；MCP 官方注册表收录 |
| Ziplyn | ✓ 文本/图片/hex、嵌套下钻、grep、diff、哈希清单 | ✓ Win 右键（Sparse MSIX 提供 Win11 顶层菜单；HKCU verbs）、macOS Quick Actions、Linux KDE/Nautilus 脚本 | ✓ CLI `ziplark` + MCP `ziplark-mcp` | 待验证 | ZIP/7z AES-256；读 ZipCrypto；密码本（zeroize，可选 DPAPI/Keychain/Secret Service） | 哈希/完整性检查；修复未见 | MIT、无遥测、无广告；捐赠可选 |
| Keka | 未提及 | Dock 拖放、默认解压器助手 | 待验证 | 未提及 | 7z AES-256；ZIP 传统 Zip 2.0（官网原文） | 未提及 | 官网免费下载；MAS 付费/捐赠；MAS 价格待验证 |
| BetterZip | ✓ Quick Look、图片/漫画全屏、Quick Look 扩展对所有人免费 | ✓ Finder 右键/工具栏、Share、Spotlight、Collect | ✓ 预设、AppleScript、Shortcuts、CLI、Automator、Hazel 等 | ✓ 原地增删改并保存 | AES-256、内置密码库与生成器 | 未提及（有校验和） | 买断 $35（个人，最多 5 台 Mac）；商业按台；30 天试用；无订阅（官网口径） |
| unar | ✗ | ✗ | ✓ CLI | ✗ | 可解压加密包（待核） | ✗ | 免费（GUI MacPaw）；许可待核 |
| HatchZip | 双击→解出只读临时副本交系统默认应用（非包内渲染） | ✓ Win 资源管理器右键（Win11 顶层菜单需签名扩展/MSIX）、macOS Quick Actions + Quick Look、Linux 文件管理器右键 | ✓ 很全的 CLI（check/extract/restore/pack/convert/edit/cleanup/watch/list/salvage、--progress-json、--parts、--wait-for-space）；无 MCP | △ 仅 ZIP `edit`（增删改名；需整包副本空间，非原地）；不支持 7z/RAR 编辑 | 读加密包需密码（系统钥匙串可选）；**加密包不可就地**；pack 支持 ZIP WinZip AES-256、7z AES-256（每块+索引）；无密码恢复 | ✓ 崩溃恢复（journal+恢复点+restore 重封）；`--salvage` 抢救截断 ZIP；`--skip-damaged` 存 `.damaged`；无“修复”类修复压缩包 | 免费、无广告、无账号；可选 sponsor；无遥测/网络功能（Not planned） |

**矩阵结论（推断）**：Bandizip 把去广告、密码管理、修复、密码恢复、图像预览列为付费点；7-Zip/NanaZip 本轮未取得包内原生预览/修复的官方说明（不等于不支持）；ZipLark/Ziplyn 在 CLI/MCP/检索/安全默认上有新意，且已覆盖三平台与包内预览。**需求侧「用户会为免费无广告且体验完整而迁移」仍是待验证假设 H1**（§7.3）。本轮未核实到同时满足「三平台 + 经实测的 CJK 体验 + 包内预览/检索 + 现代壳集成 + 无广告免费」的竞品；ZipLark/Ziplyn 已接近该形态，本项目的窗口在于补齐兼容性、安全、本地化与稳定性细节（推断）。

---

## 5. 定价与商业模式

| 竞品 | 价格/模式 | 关键条款（事实） | 来源 |
|---|---|---|---|
| Bandizip | 中文购买页：Pro 单用户 **¥199 RMB**；Bandizip + Honeycam 组合 **¥350.40**（原价 ¥438，20% off）。英文购买页（评审组核验）：Pro **US$30**、Enterprise **US$20** | 单 Pro 许可证最多同时运行在 **5 台 PC**（第 6 台注册会注销最早一台）；企业版按台授权、2 台起（中文版本比较页显示约 ¥133/台；英文页 Enterprise US$20）；三大版本 Standard（免费）/ Pro / Enterprise，永久许可。**版本比较页（2026-12-30 复抓，E51）**：去除广告 Standard ❌ / Pro ✅ / Enterprise ✅；解压线程 16/64/32；密码管理器、修复、图像预览、密码恢复、反恶意软件扫描列为 Pro 专属（Pro 可购买前试用专业版功能）；Enterprise 为「可升级许可证、离线注册（无密码恢复）」，Pro 注册需联网；三版本均标「无捆绑与恶意系统修改」。中文购买页原文「移除试用版中的广告并解锁 Pro 高级功能」，英文购买页为 "trial edition"；英文 license-policy 原文：「…may be used anywhere including home and business, for both commercial and noncommercial purposes. This eligibility goes equally for Standard Edition.」。**口径注记**：去广告在购买页写作「试用版/trial edition」，而更新记录 v7.22 写作 Standard Edition 广告显示问题；E51 版本比较页以「去除广告 Standard ❌」直接确认标准版含广告，故 v3 采用「标准版含广告」，不再仅依赖购买页措辞推断 | E02、E03、E04、E05、E51（中文页为 A 级；英文价格与措辞为评审组核验，B 级） |
| 7-Zip | 免费 | LGPL/BSD，可商用，无需注册付费 | E06、E07 |
| NanaZip | 免费开源 | MIT + 上游 7-Zip License 义务 | E10 |
| PeaZip | 免费开源 | LGPLv3；无广告；官网声明不收集用户数据 | E13、E14 |
| BreeZip | 免费 | B 的 E21（B 级，A 未独立复现）：Premium $9.99/年 或 $19.99 买断；"No Ads" 列 Premium 权益 → 免费版广告推断（待验证） | E21（B·B 级）、E22 |
| WinZip | 订阅：Standard / Pro / Ultimate 三档套件 + Enterprise 报价 | 21 天试用后阻止访问；30 天退款；典型 1 年订阅；Enterprise 量价；**具体数字页面未渲染，待验证** | E24 |
| WinRAR | 付费（买断/升级） | 官网首页未列价格；试用期与价格**待验证** | E11 |
| ZipLark / Ziplyn | 免费开源（MIT） | 无广告、无付费墙；可捐赠（Ziplyn 微信/支付宝） | E15、E19 |
| Keka | 官网免费下载；Mac App Store 付费或捐赠（PayPal $10/€10、加密货币） | MAS 版本与官网版本相同（官网口径）；MAS 售价本轮未取得（待验证） | E26 |
| BetterZip | 个人许可 **$35**，家庭最多 5 台 Mac；商业用途每台 Mac 一个许可；大版本升级 $15（v5 起）/ $20（v4 起）/ $25（更早）；30 天全功能试用、无订阅、30 天退款；也在 Setapp 提供 | 官网 | E28 |
| The Unarchiver | 免费（Mac App Store，MacPaw 分发） | 命令行 unar/lsar 单独提供 | E29、E30 |

**对定价的推断**
- 面向中国个人用户的直接锚点是 **¥199 买断、5 台设备**（Bandizip Pro，中文购买页；英文页 US$30），这决定了本项目若走付费，单用户定价宜低于或持平 ¥199 才具价格优势；若走免费+捐赠/增值，则必须以「无广告 + 完整基础功能」形成口碑差异（需求侧有效性见假设 H1）。
- 企业/团队授权（按台/按用户）是 WinZip、Bandizip Enterprise、BetterZip 共同验证的付费点，但需要签名、更新通道、集中策略、离线激活等能力，属于后期选项。
- 本阶段（研究与架构）不建议敲定定价；先验证「免费无广告」能否支撑维护（见 §11 风险 P-2）。

---

## 6. 许可与合规风险（事实为主）

### 6.1 竞品许可原文要点

1. **Bandizip**：闭源商业 EULA（本轮未抓 EULA 全文，待验证）；官方 license-policy 原文：「…may be used anywhere including home and business, for both commercial and noncommercial purposes. This eligibility goes equally for Standard Edition.」→ Standard Edition 可用于个人与商业（E04，A 级）；Pro 单用户最多同时在 5 台 PC、第 6 台注销最早一台；企业版按 PC 授权、2 台起；版本比较页列 Standard/Pro/Enterprise 三版功能差异（E03）。广告：购买页（中文「试用版」/英文 "trial edition"）把「移除广告」列为付费点；更新日志 v7.22 提及 Standard Edition 广告显示问题（E05）。商业部署的完整边界仍建议法务复核 EULA 全文。
2. **7-Zip**（E07 / E10 中抄录的 7-Zip License 原文）：`7z.dll` 主体 GNU LGPL；部分代码为「GNU LGPL with unRAR license restriction」；另有 BSD 3-clause（LZFSE 解压代码来自 Apple）；其余文件 GNU LGPL。**unRAR restriction 原文**：「The unRAR sources cannot be used to re-create the RAR compression algorithm, which is proprietary. Distribution of modified unRAR sources in separate form or as a part of other software is permitted, provided that it is clearly stated in the documentation and source comments that the code may not be used to develop a RAR (WinRAR) compatible archiver.」
3. **NanaZip**（E10）：自有代码 MIT；`NanaZip.Core\SevenZip` 等 7-Zip 衍生目录沿用 7-Zip License；项目图标 CC BY-ND 4.0（不得修改后再分发）；第三方库（BLAKE3、Brotli、GmSSL、Kanzi、littlefs、Lizard、LZ4、LZMA SDK、RHash、xxHash、zfsondisk、Zstandard、ZSTDMT 等）各自原许可。
4. **PeaZip**：LGPLv3（文档 GNU FDL）；官网自述不使用 WinRAR 代码创建 RAR（RAR 创建依赖已安装的 WinRAR）；安装包未签名但提供 SHA256。
5. **Ziplyn**：MIT（保留上游 doaipm 版权）；CPUI Apache-2.0 及其 NOTICE（渲染器源自 Winc）须随分发保留；RAR 解压使用官方 UnRAR C++（`unrar_sys`），受 UnRAR 许可约束；明确**不做 RAR 创建**。
6. **ZipLark**：MIT；README 声明 RAR 解压走官方 libunrar C API（非 MIT 代码），RAR 往返测试通过但受 UnRAR 许可约束，不得用于重建 RAR 压缩算法。
7. **unrar crate**（E38）：Rust 封装部分 MIT/Apache-2.0 双许可；内嵌 C/C++ 的 UnRAR 源码使用其自身许可（UnRAR restriction），静态链接并从源码构建 C++。
8. **WinRAR**：RAR 压缩算法专有；WinRAR 为付费商业软件（具体 EULA 条款本轮未抓取，待验证）。
9. **Keka**：GitHub 未识别到许可文件（API license=null），具体许可条款本轮未取得 → 不得称开源、不可假定可复用其代码或图标；免费下载≠开源。需以仓库 LICENSE/NOTICE 实测为准（待验证）。
10. **CPUI**：Apache-2.0；NOTICE 要求保留归属（渲染器源自 Winc）；Apache-2.0 含专利授权条款。

### 6.2 对本项目的合规结论（推断，非法律意见）

- **RAR 只读**可以走 `unrar` crate（MIT/Apache-2.0 封装）或官方 UnRAR C++，但**义务的来源是 UnRAR 源码/目标码本身，而非只看是否依赖 `unrar` crate**。7-Zip License 所载 UnRAR restriction 原文：「The unRAR sources cannot be used to re-create the RAR compression algorithm, which is proprietary. Distribution of modified unRAR sources in separate form or as a part of other software is permitted, provided that it is clearly stated in the documentation and source comments that the code may not be used to develop a RAR (WinRAR) compatible archiver.」据此：
  - (a) **直接路径**：`unrar` crate 内嵌 RARLAB UnRAR C/C++ 源码并经 `unrar-sys` 静态编译；封装层的 MIT/Apache-2.0 不能覆盖底层 C++ 的 UnRAR 许可（E38）。
  - (b) **间接/派生路径**：若随分发包含源自 RARLAB UnRAR 的**修改版源码**——无论直取，还是经 7-Zip、NanaZip、ZipLark、Ziplyn 等派生工程的源码/二进制再分发（例如复制其 RAR 解压模块、引用其 unrar 包、打包其构建产物）——则触发 (d) 所述字面义务；派生工程自身的 MIT/LGPL 声明不豁免 UnRAR 许可（推断）。对**未修改**的 UnRAR 源码/目标码随包分发是否触发该声明义务，原文只针对 "modified unRAR sources"，本轮未取得 RARLAB 官方解释（见 (d)）。**本项目采用的保守合规政策（待法务确认，与设计 `docs/design/03-security-and-formats.md` §2.2 同一口径）**：默认分发不引入任何 UnRAR 派生源码/目标码；如启用 opt-in 路径，随附 UnRAR 许可文本并在文档与源码注释声明相关代码不得用于开发 RAR 兼容压缩器。该政策是风险规避选择，**不将「再分发即触发声明义务」写成已证成的法律结论**。
  - (c) 本项目须：在产品文档与源码注释两处写明「相关代码不得用于开发 RAR 兼容压缩器」；随分发附带 UnRAR 许可文本；不实现 RAR 创建（本项目不做 RAR 创建，不落入 restriction 的禁止面）。若 RAR 后端仅调用用户系统已安装的 `unrar` 可执行文件而不随包分发其源码/二进制，义务模型不同，需法务确认（推断，待验证）。
  - (d) restriction 原文针对 "modified unRAR sources" 的分发；对**未修改**源码随包分发是否同样触发该声明义务，本轮未取得 RARLAB 的官方解释，按最稳妥口径处理（附带许可文本并声明），请法务确认（待验证）。
- **RAR 创建**：本项目产品决策为不提供 RAR 创建。事实层面，crates.io 显示存在独立纯 Rust 实现 `rars` 0.13.6（Apache-2.0，bitplane/rars，约 17.8 万行 Rust，2026-05-13 首发，0.13.x，默认特性含 `write`，描述「reading, extracting, writing, and repairing RAR archives」，E55）与仅提取的 `rar` 0.6.2（MIT，19 次下载）——故「RAR 只能读不能写」不是技术事实，而是本项目基于**算法专有与独立实现法务风险未评估、rars 成熟度不足、写入维护面大**的决策。若未来评估 RAR 创建：须先由法务评估独立实现 RAR 写入的专利/专有格式风险并在 UI/许可中隔离；rars 若仅作为读取后端须 `default-features = false` 关闭 `write`/`recovery` 等并复核其无 C 依赖与代码独立性；不直接复制 RARLAB 代码，也不使用 UnRAR 派生代码做写入（UnRAR 本就不支持创建）。
- **RAR 解压必须可关闭/可替换**：把 `unrar` 放进独立的可选 crate/feature（例如 `archive-rar`），默认构建与 RAR 无关（若法务或分发场景需要），并避免 C++ 异常跨 FFI 边界；同时在 CI 生成覆盖全部传递依赖（含 unrar-sys、7-Zip 派生件）的 SBOM，按 (a)(b) 检查是否意外引入 RARLAB 代码（如依赖链、UI 资源、参考竞品代码粘贴）。
- **7-Zip LGPL**：若直接链接 7-Zip 的 `7z.dll`/`.so`（LGPL），动态链接 + 提供可替换库即可；若静态链接 LGPL 代码或整段拷贝 7-Zip 源码进本项目，则触发 LGPL 的「允许用户以修改版替换库/重新链接」义务，商业分发会更复杂。**优先纯 Rust（sevenz-rust2、zip+lzma-rust2、lzma-rust2）**，7-Zip 组件作为「可选外部后端/动态加载」的备选。
- **NanaZip 代码参考**：可读其 MIT 部分，但 `NanaZip.Core\SevenZip` 等目录为 7-Zip 衍生代码，复制即带入 LGPL + unRAR restriction；图标 CC BY-ND 不可改。若只借鉴交互/打包经验，不复制代码，则风险低。
- **MIT/Apache/BSD 归属**：随分发保留版权与许可文本；Apache-2.0 需保留 NOTICE（CPUI、Winc 渲染器、其他 Apache 依赖）；不要使用 Bandizip / WinRAR / WinZip / NanaZip / ZipLark / Ziplyn 的名称、图标做暗示性背书（商标风险）。
- **C 库与底层实现的许可（2026-12-30 复抓，E53/E54/E58）**：`zstd` crate 0.14.6 的 crates.io 许可字段为 **BSD-3-Clause**（其封装的 C zstd 库为 BSD-3-Clause OR GPLv2 双许可，以 zstd 仓库 LICENSE 为准）；`liblzma` 0.4.9 crate 为 MIT OR Apache-2.0，底层 liblzma C 库为 **0BSD**（XZ Utils 自 5.2 起；以 xz 仓库 LICENSE 为准，待法务复核）；`xz2` 为 liblzma C 绑定；`bzip2` 0.6.1 crate 为 MIT OR Apache-2.0，默认后端 `libbz2-rs-sys` 0.2.8 的 crates.io 许可字段为 **bzip2-1.0.6**（纯 Rust 实现，须携带 bzip2 许可文本）；`sevenz-rust2` 0.30.0 默认特性 `bzip2` 的后端待验证（若经 bzip2 crate 则纯 Rust）。静态链接时一并做第三方许可清单（SBOM）。以上为元数据，不构成法律意见，发布前由法务复核原文。
- **专利**：RAR 压缩、部分 ZIP 方法（如 Deflate64、PPMd 等实现来源）及 7z 算法实现需确认无额外专利主张；纯 Rust 实现（lzma-rust2 移植自 Tukaani XZ for Java、sevenz-rust2 等）的来源与许可应逐 crate 审计（`cargo-deny` / `cargo-about`）。

---

## 7. 更新记录与用户评价

### 7.1 更新节奏（事实）

- **Bandizip**：v8.0（2026-12-10）引入深色模式、新图标、HiDPI，**取消 32 位操作系统支持并移除便携版**，图片查看器支持 AVIF，修复 WIM/CFB/符号链接安全问题，支持 DMG/PKG 解压；随后 v8.01（12-16）、v8.02（12-17）、v8.03（12-20）快速修补 → 项目维护极为积极。2025–2026 年安全修复密集：v7.40 修复 CVE-2025-8088（RAR 备用数据流相关），v7.38 修复 CVE-2025-33027，v7.46 修复多项 KVE，v7.47 修复 KVE-2026-2462（卸载程序任意代码执行）（E05）。
- **7-Zip**：26.06（2026-11-06）；长期节奏稳定（E06）。
- **NanaZip**：自 7.0 起滚动发布；7.0.1935.0（2026-12-18）同步 7-Zip 26.06 主线与 7-Zip ZS（Zstd/xxHash 1.6.0、LZ4 1.11.1、Lizard 2.2）；新增大量只读格式与 AI/LLM 披露政策（E09）。
- **ZipLark**：2026-06-15 建库，2026-12-26 仍有推送；GitHub 最新 v0.7.0，官网标 0.6.0（不一致，E17/E18）；36 stars、0 open issues。
- **Ziplyn**：2026-12-18 建库 → v1.1.1（2026-12-26）；127–128 stars、5 open issues（E19/E20；评审组注记 m00162）。
- **HatchZip（第二轮新增）**：2026-10-21 建库，**10 周 17 个 release**（v0.1.0/0.1.1 2026-10-22 → v0.2.0 2026-12-15 → v0.2.1 2026-12-30）；4,297 stars、165 forks、22 open issues、38 contributors（2026-12-31 API，E64/E72/E76）；README 自述 1.0 前每周发版；ROADMAP 进行中为桌面重设计、solid RAR 就地解压、大文件 pack 就地、SignPath 签名、Android 公开测试（E73）；Not planned：网络/遥测/账号/广告。维护极活跃但核心 1 人（698/998 提交，E76）；2 个月公开 9 条安全公告（4 High，E68/E81）。
- **PeaZip** 11.5.0、**Keka** 1.6.8（2026-11-09 推送）、**BetterZip** 6、**WinRAR** 7.30、**WinZip** 订阅套件（E11/E13/E24/E26/E28）。
- **BreeZip**：官网版权年份停在 2022 不能单独推断停更；B 的 Store 快照（E21，B 级，A 未独立复现）显示构建日期 2026-12-04、评分 4.7/5（51,649 条）→ 维护中（以 Store 为准）；免费版是否含广告为推断（待验证）。

### 7.2 用户评价（轶事证据，C 级，不可外推）

- 2025-02-14 小众软件论坛帖「最新版Bandizip已经出现弹窗广告」（https://meta.appinn.net/t/topic/66538 ；本轮抓取超时，仅据搜索摘要记录标题与日期）。**仅代表发帖者体验**；官方更新日志 v7.22 亦提及 Standard Edition 广告显示问题，可作为交叉印证，但仍不能推断所有用户都遇到弹窗。
- AlternativeTo 页面显示 Bandizip 评分 3.6、27 个评分、32 条评论（检索摘要，E43）：样本极小且自选择，不能当作普遍满意度。
- 7-Zip / NanaZip 的社区评价本轮未系统采集；GitHub 指标的客观事实：NanaZip 17.2k stars、428 open issues（2026-12-19 抓取），ZipLark 36 stars、0 open issues，Ziplyn 127 stars、5 open issues。**open issues 数量不代表质量**，只能说明关注度与待办规模。
- 未采集到 WinZip / WinRAR / BetterZip / Keka 的可靠评分或投诉样本；**待验证**，评审阶段如有余力可补应用商店/Trustpilot/Reddit 的带链接样本并标注日期与样本量。

### 7.3 对评价的解读（推断）

- **不能得出**「用户对 Bandizip 的核心不满集中在广告/付费墙」的结论：证据仅 1 条 2025-02-14 论坛帖（C）与 AlternativeTo 的 27 个评分/32 条评论（C，搜索摘要），样本自选择、无法外推，与 §7.2 的局限一致。可提出的**待验证假设 H1**：Bandizip 用户对广告/付费墙敏感，并愿意迁移到「免费、无广告、基础功能完整、体验不降级」的替代品。验证方法（立项前完成）：① 迁移用户深访 12–15 人（招募条件、访谈提纲预先固定，记录触达方式与拒绝情况）；② Microsoft Store、G2/Trustpilot、Reddit 等语料按来源分层抽样（每源 ≥50 条带日期与链接，双人编码并报告编码者间一致性）；③ 落地页/waitlist 转化与价格敏感度测试。若 H1 不成立，O1 从「核心卖点」降级为「信任基线/防御性要求」，J2 的需求侧结论不成立。
- NanaZip 428 个 open issues 提示 7-Zip 衍生项目的维护负荷；本项目应把 issue triage 与回归测试预算纳入规划。
- ZipLark/Ziplyn 的 star 数低（36/127），说明「已有 Rust 竞品」尚未形成规模；窗口仍在，但也说明新工具获客难，需要明确发布渠道（Microsoft Store、Homebrew、winget、Flathub 等）。

---

## 8. Rust 压缩生态观察（2026-12-29 初抓；v3 复抓 2026-12-30，E53–E58）

### 8.1 关键 crate 一览

| crate / 仓库 | 版本与许可（证据） | 绑定边界 | 能力与备注 | 链接 |
|---|---|---|---|---|
| `zip`（zip-rs/zip2） | crates.io API 与 master Cargo.toml：**9.10.1**（2026-12-22 发布）、**MIT**、rust-version **1.89**、edition 2024 | 纯 Rust 主逻辑；**默认特性中仅 `zstd` 指向 C**：`default = aes-crypto, bzip2, deflate64, deflate, lzma, ppmd, time, zstd, xz`。逐项：`bzip2` → `bzip2/default` → `libbz2-rs-sys`（**纯 Rust**，2026-12-30 核实，E53/E54）；`bzip2-rs` 特性名易误读，实际启用 `bzip2/bzip2-sys`（**C**）；`zstd` → `dep:zstd`（**C**，zstd-sys）；`zstd-rs` → `zstd/rust-backend`（纯 Rust 后端存在，成熟度待验证）；`deflate` = `deflate-zopfli` + `flate2/zlib-rs`（纯 Rust，含 unsafe）；`deflate64` → `deflate64`、`lzma`/`xz` → `lzma-rust2`（**^0.26.0**，纯 Rust；注意与 0.27.0 并存的 0.x 版本口径）、`aes-crypto` → RustCrypto `aes`/`hmac`/`pbkdf2`/`sha1`、`ppmd` → `ppmd-rust` | 读/写 ZIP；纯 Rust 默认构建：`default-features = false` + 显式 `aes-crypto, bzip2, deflate64, deflate, lzma, ppmd, time, xz`，不启用 `bzip2-rs`；**锁定 >= 9.0.5（建议 9.10.1）**并显式启用头一致性校验（§8.2-4）；特性全集见 E34/E46/E53 | https://github.com/zip-rs/zip2 、https://crates.io/crates/zip 、E46/E53 |
| `flate2`（rust-lang/flate2-rs） | main Cargo.toml: **1.2.0**，**MIT OR Apache-2.0**，MSRV 1.67 | 默认 `rust_backend` = `miniz_oxide`（纯 Rust、安全、无需 C 编译器）；可选 `zlib-rs`（纯 Rust、更快、含 unsafe）、`sirocco`、`zlib`/`zlib-ng`（C，libz-sys / zlib-ng） | DEFLATE/gzip/zlib 流式读写；推荐先 `rust_backend`，基准测试后再评估 `zlib-rs` | https://github.com/rust-lang/flate2-rs 、https://crates.io/crates/flate2 |
| `zstd`（gyscos/zstd-rs） | crates.io API（E53）：**0.14.6**（2026-12-22 发布）、**BSD-3-Clause**、rust-version **1.64**、仓库 gyscos/zstd-rs；描述「Binding for the zstd compression library.」；zip master 依赖 `^0.14.4` | **默认仍是 C zstd 绑定**（zstd-safe/zstd-sys，随源码编译 C）；`rust-backend` 特性存在（features 含 `rust-backend = ["zstd-safe/rust-backend"]`），但成熟度/生产可用性**待验证** | Zstandard 压缩/解压；许可证已核实为 BSD-3-Clause（v2「MIT/Apache 待验证」已关闭）；C 库 zstd 本身为 BSD-3-Clause OR GPLv2 双许可 | https://github.com/gyscos/zstd-rs 、https://crates.io/crates/zstd 、E53 |
| `xz2` / `liblzma` | `xz2` 0.1.7（2022-06-06，待复核）；`liblzma` crates.io API（E58）：**0.4.9**（2026-10-19 发布）、**MIT OR Apache-2.0**、rust-version **1.85**、仓库 portable-network-archive/liblzma-rs、描述「Rust bindings to liblzma providing Read/Write streams as well as low-level in-memory encoding/decoding. forked from xz2.」 | **C 绑定**（features 含 `liblzma-sys`/`bindgen`/`static`/`parallel`；封装 liblzma C 库）；`liblzma` 不是纯 Rust 重写（crates.io 描述与特性已确认，v2「需复核」关闭） | xz/lzma 流式读写；底层 liblzma C 库为 0BSD（XZ Utils 自 5.2；待法务复核）；交叉编译需处理 liblzma；本项目改用 lzma-rust2 | https://crates.io/crates/xz2 、https://github.com/alexcrichton/xz2-rs 、https://crates.io/crates/liblzma 、E58 |
| `lzma-rust2`（hasenbanck/lzma-rust2） | crates.io API：**0.27.0**（2026-12-20 发布）、**Apache-2.0**、rust-version **1.85**、edition 2024；描述「LZMA / LZMA2 / LZIP / XZ compression ported from 'tukaani xz for java'」，仓库 hasenbanck/lzma-rust2 | **纯 Rust**（zip 的 `lzma`/`xz` 特性依赖它，zip 9.10.1 依赖 **^0.26.0**，见 E53） | 替代 xz2 的纯 Rust 路径；与 sevenz-rust2 同一作者（单点维护风险）；许可证已核实（E43）；**版本并存风险**：若 sevenz-rust2 0.30 依赖 0.27 而 zip 依赖 ^0.26，Cargo 会同时编译两个 0.x 版本（代码膨胀/漏洞修复需双份），需 PoC 对齐或仅经 zip 间接使用（§8.2-6） | https://crates.io/crates/lzma-rust2 、https://github.com/hasenbanck/lzma-rust2 |
| `lz4_flex`（PSeitz/lz4_flex） | master Cargo.toml: **1.0.1**，**MIT**，rust-version 1.81，描述「Fastest LZ4 implementation in Rust, no unsafe.」 | **纯 Rust**，无 unsafe（crate 自述）；frame/block | LZ4 frame/block 压缩解压；zip 的 zstd 之外的 LZ4 需单独处理 LZ4 容器/旧格式 | https://github.com/PSeitz/lz4_flex 、https://crates.io/crates/lz4_flex |
| `bzip2`（trifectatechfoundation/bzip2-rs） | crates.io API（E53）：**0.6.1**（2025-10-16 发布）、**MIT OR Apache-2.0**、rust-version **1.82**、仓库 trifectatechfoundation/bzip2-rs；zip master 依赖 `0.6`（default-features=false），zip 的 `bzip2` 特性启用 `bzip2/default`，`bzip2-rs` 特性启用 `bzip2/bzip2-sys` | **默认纯 Rust**：`default = ["dep:libbz2-rs-sys"]`（`libbz2-rs-sys` 0.2.8，纯 Rust 移植，crates.io 许可字段 **bzip2-1.0.6**，E54）；`bzip2-sys` 特性为可选 C 后端（`bzip2-sys = ["dep:bzip2-sys"]`，`static = ["bzip2-sys?/static"]`）。经 zip 的 `bzip2` 特性即走纯 Rust；`bzip2-rs` 特性为 C | bzip2 流式；默认无需 C 工具链；分发需携带 bzip2-1.0.6 许可文本（义务细节待法务）；**v2「默认 C」结论错误，已按 crates.io 元数据更正** | https://crates.io/crates/bzip2 、https://github.com/trifectatechfoundation/bzip2-rs 、E53/E54 |
| `sevenz-rust2`（hasenbanck/sevenz-rust2） | crates.io API：**0.30.0**（2026-12-22 发布）、**Apache-2.0**、纯 Rust、edition 2024、**rust-version 1.93**；crates.io 的 repository 字段为 `hasenbanck/sevenz-rust`、homepage 为 `hasenbanck/sevenz-rust2`（链接口径不一致，引用/审计时以发布元数据与仓库实际 LICENSE 复核） | 纯 Rust；默认特性 `aes256, bzip2, compress, ppmd, util`；可选 `deflate`(flate2)、`lz4`(lz4_flex)、`zstd`(zstd crate，C 后端)、`brotli`、`nt-time` | 7z 解压/压缩；crates.io 累计下载约 368 万、0.30.0 版本下载 46,434（2026-12-29，E39/E48）；维护者集中（hasenbanck），与 lzma-rust2 同作者；**MSRV 1.93 高于 zip 的 1.89 与 CPUI 的 1.89+，需统一工具链**；默认 `bzip2` 特性的后端是否为 C 待验证 | https://crates.io/crates/sevenz-rust2 、https://github.com/hasenbanck/sevenz-rust2 |
| `unrar`（muja/unrar.rs） | 最新 **0.5.8**（2025-02-19，评审组核验）；封装部分 **MIT / Apache-2.0** 双许可；内嵌 C++ UnRAR 用其自身许可（`unrar-sys` 许可文本本轮未取得，待验证） | **C++ 绑定**（静态链接、从源码构建 C++）；不支持创建、不支持随机访问、不支持从文件描述符/字节流处理；仅解压/列表/测试/内存读取 | 官方 RARLAB UnRAR 代码的 Rust 高层封装，支持分卷、加密包；**RAR 只读**；直接与间接/派生路径的许可义务见 §6.2 | https://github.com/muja/unrar.rs 、https://crates.io/crates/unrar |
| `rars`（bitplane/rars） | crates.io API（E55）：**0.13.6**（2026-12-22 发布）、**Apache-2.0**、rust-version **1.89**、描述「High-level Rust API for reading, extracting, writing, and repairing RAR archives.」；crate 创建于 2026-05-13，已发 42 个版本，累计下载 **311,417**；约 17.8 万行 Rust（236 文件，repo 元数据） | **纯 Rust**（未引入 C 依赖的迹象；默认特性 `write, parallel, recovery, encryption, cjk-names`，其中 `write` 会引入 `getrandom`/`libc`）；`default-features = false` 可关闭写入/修复等 | 独立实现的 RAR 读写/修复；**版本仍 0.x 且问世仅约半年**，生产可靠性/兼容性/RAR7 支持与写入质量待验证；若仅用作读取必须关闭 `write`；若用于写入须先由法务评估独立实现的 RAR 算法专利/专有格式风险（不视为法务许可） | https://crates.io/crates/rars 、https://github.com/bitplane/rars 、E55 |
| `rar`（Roba1993/RAR） | crates.io API（E55）：**0.6.2**（2026-12-28 发布）、**MIT**、rust-version **1.89**、描述「Rust native RAR extractor based upon nom」；约 3,882 行 Rust；累计下载 **19** | **纯 Rust**，仅提取（无写入） | 极早期（发布 2 天、19 次下载），不建议作为 RAR 读取主路径，仅作为长期「去 C++」备选观察 | https://crates.io/crates/rar 、https://github.com/Roba1993/RAR 、E55 |
| `tar`（Rust 生态） | 本轮未抓取（待验证） | 纯 Rust | TAR 容器读写事实标准 | https://crates.io/crates/tar |
| `ppmd-rust`、`zopfli`、`deflate64`、`lzma-rust2` | 未逐一抓取 | 均为 **纯 Rust**（zip manifest 声明） | ZIP 非常规方法兼容性 | https://crates.io/crates/ppmd-rust 、https://crates.io/crates/zopfli 、https://crates.io/crates/deflate64 |

### 8.2 观察与建议（推断）

1. **ZIP 主路径可以纯 Rust 实现，但 `zip` 的默认特性不是纯 Rust 默认**：`default` 含 `zstd` 默认指向 C 后端（§8.1）；`bzip2` 默认已是纯 Rust（libbz2-rs-sys）。纯 Rust 默认构建需 `default-features = false` 并显式启用 `aes-crypto, bzip2, deflate, deflate64, lzma, ppmd, time, xz` 等纯 Rust 特性（**不要**启用 `bzip2-rs`），再按需加 `zstd-rs`（rust-backend，待验证）。`aes-crypto` 提供 AES 加解密、`deflate` 提供 zopfli+zlib-rs、`lzma`/`xz` 走 lzma-rust2（zip 约束 **^0.26.0**）、`ppmd` 走 ppmd-rust（E34、E46、E53）。
2. **7z 目前依赖 `sevenz-rust2` 或 7-Zip 组件**：`sevenz-rust2` 0.30 支持压缩且纯 Rust、Apache-2.0，是本项目 7z 写读的首选候选；但它要求 Rust 1.93，且与 `lzma-rust2` 同一维护者，属于**单点维护风险**。Mozilla 之外的 7z 特性（加密头、分卷、固实块、NTFS 安全描述符、恢复记录）完整度需以测试套件验证（待验证）。
3. **C/C++ 绑定边界按特性逐项列出**（取代 v1「集中在三处」的错误概括）：
   - RAR 解压：`unrar` / UnRAR C++（许可 + C++ 工具链 + 内存安全）→ 独立 feature，默认关闭。
   - BZIP2：`zip` 的 `bzip2` 特性经 `bzip2/default` → `libbz2-rs-sys`，**默认纯 Rust**；`bzip2-rs` 特性才启用 `bzip2-sys`（C）；`sevenz-rust2` 默认特性 `bzip2` 的后端待验证（若经 bzip2 0.6 则纯 Rust）。注意 `bzip2` crate 的默认 Cargo.toml 在 0.6.1 已改默认后端为纯 Rust，评审阶段「bzip2 0.6.1 仅 bzip2-sys 后端」的转述与 crates.io 元数据相反，已在本轮核实更正（E53）。
   - Zstandard：`zip` 的 `zstd` 默认 C（zstd-sys）；可改用 `zstd-rs` 特性切 `rust-backend`（成熟度待验证）；`sevenz-rust2` 的 `zstd` 为可选 C 依赖；`lz4_flex`、`ppmd-rust`、`zopfli`、`deflate64`（zip manifest 声明）为纯 Rust。
   - XZ/LZMA：用 `lzma-rust2`（纯 Rust）而非 `xz2`/`liblzma`（liblzma C 绑定，需复核）。
   - DEFLATE：`flate2` 默认 `miniz_oxide` 纯 Rust；`zip` 的 `deflate` 特性用 `flate2/zlib-rs`（纯 Rust，含 unsafe）；`flate2/zlib`、`zlib-ng` 为 C。
   - AES/哈希/PPMd 等：RustCrypto `aes`/`hmac`/`pbkdf2`/`sha1`、`ppmd-rust`、`zopfli`、`deflate64` 纯 Rust。
   - 结论：若坚持「优先纯 Rust」，默认构建用 `zip` 的 `default-features = false` + 显式纯 Rust 特性（含 `bzip2`），默认构建的 C/C++ 边界收敛为 **zstd-sys（若启用 zstd 默认特性）与可选 `unrar-sys`（RAR 读取 feature）**；`bzip2-sys` 不需启用；Zstd 在 PoC 中验证 `rust-backend` 后再定；最终特性矩阵由架构师在设计阶段冻结，并在 CI 用 `cargo tree`/SBOM 断言默认构建仅含预期的 C/C++ 依赖（平台系统库除外）。
4. **安全（已核实为 2026 年反复出现问题）**：RustSec 的 `zip` 包页共列出 9 条公告（E35/E56）：2025-0168（HIGH，路径规范化错误导致任意文件写，受影响 <2.3.0，修复 >=2.3.0）、2026-0367（HIGH，extract 保留 SUID/SGID）、0368（extract 创建目标目录外的符号链接）、0369（CRITICAL，extract 经符号链接施加 Unix 权限而越界，CVSS 9.1）、0429（HIGH，extract 对声明大小的符号链接条目预分配导致进程 abort）、0545（MEDIUM，AES 条目读取未校验认证码/截断与空条目接受，属 `aes-crypto` 读取路径）、0546（HIGH，extract 经绝对/链式符号链接写到目标外）、0547（HIGH，legacy Shrink/Reduce/Implode 解码器按声明未压缩大小预分配；`legacy-zip` 非默认特性；修复 >=9.0.0）、0548（`ZipStreamReader` 按本地头名称解出与中央目录不一致的条目；**修复 >=9.0.5 且为 opt-in**）。**修复口径**：2026 年除 0548（>=9.0.5）外为 >=9.0.0；2025-0168 为 >=2.3.0；**安全下限 >= 9.0.5，本项目锁 9.10.1**（2026-12-22，N1 更正）。结论：**禁止在默认路径调用 `zip` 的 `extract()`/`ZipArchive::extract` 落盘**；应用层自建安全写回器：不信任头部声明的大小、流式计量并设每条目与总限额、超限截断并报告、写临时文件后原子重命名/失败回滚、路径规范化与目标目录包含校验、符号链接策略按 §11.1 执行、过滤 Windows 保留名/ADS、清除 SUID/SGID/sticky；**显式启用 0548 的头一致性校验**（`ZipStreamReader::enforce_header_consistency(true)`、`ZipReadOptions::enforce_header_consistency(true)`、`ZipArchive::validate_header_consistency()`；仅升级默认关闭不生效）；AES 条目解密后先验 HMAC 并拒绝截断/空条目（0545）；接入 `cargo-audit`/`cargo-deny`/OSV 与恶意样本回归（Ziplyn README 也把此类护栏列为卖点，E19，B 级）。
5. **版本与 MSRV 组合**（2026-12-29 抓取；2026-12-30 复核）：zip 9.10.1 MSRV 1.89；flate2 1.67；lz4_flex 1.81；zstd 0.14.6 MSRV 1.64；bzip2 0.6.1 MSRV 1.82；liblzma 0.4.9 MSRV 1.85；lzma-rust2 0.27.0 MSRV 1.85；sevenz-rust2 0.30.0 MSRV **1.93**；rars/rar MSRV 1.89；CPUI README 要求 1.89+；Ziplyn README 写 1.89+——若同时采用 sevenz-rust2 0.30，统一以 1.93+ 为 MSRV（或降级 sevenz-rust2，待评估）。
6. **版本并存风险**：zip 9.10.1 依赖 lzma-rust2 `^0.26.0`，而最新 lzma-rust2 为 0.27.0（2026-12-20）；0.x 的 caret 不跨 minor。若 sevenz-rust2 0.30 依赖 0.27，则构建树会同时含 lzma-rust2 0.26 与 0.27（重复代码、漏洞需双份修复）；PoC 需检查 `cargo tree -d`，择一对齐（升级/降级/统一）或接受并存并记录。
7. **已关闭/仍待验证**：已核实 zip 9.10.1（2026-12-22，E46/E53）、zip 默认仅 zstd 为 C、bzip2 默认纯 Rust（E53）、zstd 0.14.6 BSD-3-Clause 与 rust-backend 存在（E53）、liblzma 0.4.9 为 C 绑定（E58）、libbz2-rs-sys 0.2.8 许可字段 bzip2-1.0.6（E54）、rars 0.13.6 与 rar 0.6.2 元数据（E55）、zip 公告 9 条与修复口径（E35/E56）、lzma-rust2 0.27.0 Apache-2.0（E43）、sevenz-rust2 0.30.0 Apache-2.0/MSRV 1.93（E48）、unrar 0.5.8（评审组核验）。仍待验证：`zstd` rust-backend 的生产可用性与性能；`sevenz-rust2` 默认 `bzip2` 后端、7z 特性矩阵与实测性能（加密头、固实块、分卷、恢复记录）；`sevenz-rust2` 仓库字段 `hasenbanck/sevenz-rust` 与公开 URL `github.com/hasenbanck/sevenz-rust2` 的关系（v3 未再复抓）；`unrar-sys` 许可文本与内置 UnRAR 版本；`rars` README 自述的 RAR7 支持/修复能力与法务结论；`rar` 0.6.2 的提取边界；`tar` crate 许可与维护；`lzma-rust2` 0.26/0.27 并存处理结果；`xz2` 0.1.7 日期复核。

---

## 9. CPUI 专项评估（架构相关，非竞品）

> 依据：CPUI 仓库元数据、README（dev 分支）、v0.4.3 发布说明、Ziplyn README 的实际使用方式；访问 2026-12-29。

### 9.1 事实清单

- 项目：`DEEIX-AI/cpui`，Apache-2.0；README 自述「Native desktop apps in Rust, rendered on the CPU」；默认分支 `dev`；创建于 **2026-11-28**，2026-12-29 仍有推送；**3,055 stars / 183 forks / 284 commits**（API 数）或 README 徽标口径；33 open issues、13 open PRs；最新发布 **v0.4.3（2026-12-21）**。
- v0.4.3 变更：修复 Windows 文本渲染（sRGB 字形混合、hinting、GDI softbuffer 呈现、移除 D3D11）、修复 X11 XIM 下 CJK 输入法 panic（#578、#579）（E33）。
- README 声明平台：macOS 13 **Verified**、Windows 10 **Verified**、Linux glibc 2.28 **Verified**、iOS 16 Experimental（模拟器验证）、Android 8 (API 26) Experimental（模拟器验证）。Windows/macOS/Linux 均要求 Rust 1.89+。
- README 声明原生能力：通过 OS 接口实现窗口、IME、剪贴板、文件对话框、无障碍（AccessKit 感谢名单）。控件表含 Text/Icon/Image/Avatar/Badge/Alert/Kbd/Skeleton/Spinner/Progress/Empty；Button/Toggle/Toggle Group/Checkbox/Radio/Switch/Slider/Range Slider/Color Picker/Number Input/Text Input/Textarea/Select/Combobox/Date Picker/Calendar/Tabs/Sidebar Item/Collapsible/Accordion；Field/Form；**List、Table、Tree**；Popover/Dialog/Sheet/Drawer/Alert Dialog/Dropdown Menu/Context Menu/Menu Bar/Toast/Tooltip；Row/Column/Flow/Grid/Stack/Available Width/Container/Card/**Resizable**/**Scroll**/Overlay/Separator/Spacer；Canvas/Custom。
- 设计/性能：立即模式；链式样式；light/dark 主题；CPU 渲染、无 GPU 依赖；空闲不重绘 + 局部重绘；自述 800×600 全帧约 0.1 ms、10 万行滚动约 0.2 ms/帧、空闲 28 MB、hello 示例 3 MB 可执行。**均为项目自述，未独立复现（B）**。
- 使用样本：Ziplyn（2026-12-18 建库，v1.1.1 2026-12-26）README 自述基于 `ziplark-core` + CPUI 0.4 构建桌面端，实现了快速预览、拖放导出（DragOut）、密码本、右键菜单集成等（E19，B 级自述）。这是本轮检索到的 CPUI 生产样本；未检索到其他规模化的生产使用者（不代表不存在）。CPUI 的 crates.io 发布：0.1.0 首发 2026-11-28、0.4.3 于 2026-12-21，约 12 个版本、约 3.0 万次下载（评审员回填，B 级）。
- 归属：README 致谢含 GPUI、shadcn/ui、SwiftUI、Tailwind CSS、HarfRust、Skrifa、zeno、winit、softbuffer、AccessKit；渲染器从 Winc 拆出；随分发需保留 Apache-2.0 与 NOTICE（评审组注记 m00191）。

### 9.2 对 CPUI 的判断（推断）

- **可用性**：控件覆盖足以做压缩管理器主界面（Table/Tree/List/Scroll/Resizable/Dialog/Context Menu/Toast 均有）；CPUI 0.4.3 控件表未列文件拖放/拖出，但架构师技术调研引 CPUI 文档称：拖入（dropped files，0.1.0 起）、拖出 `DragOut`/`files_later`（0.4.1 起）、`FileDialog` 已提供（A 未独立复抓，B 级，E59）；Ziplyn README 的拖放导出基于 DragOut（E19，B 级）；拖出到文件管理器（OS 级拖放目标）与右键菜单集成仍需在 PoC 中逐项核实（待验证）；i18n 只有指南、默认语言包覆盖未证实（技术调研称内置 en/zh_cn/zh_tw/ja/ko，A 未复抓）；无障碍基于 AccessKit 但实际支持范围需实测。
- **成熟度**：0.x 阶段、约 1 个月大、单一组织主导；v0.4.3 集中修 Windows 文本渲染与 X11 中文输入崩溃，说明 **CJK/IME 与 Windows 呈现是近期主要短板**。对中文用户而言这是核心路径，必须在立项前做 PoC（中文输入、中文文件名显示、缩放、多显示器、大列表滚动、拖放、右键）。
- **建议**：采用「引擎（`tuckvyn-core`）— 应用层（命令/状态）— 壳（CPUI）」分层；壳只依赖应用层接口；锁定 CPUI 0.4.x 版本并在 CI 定期评估升级；保留 Tauri/egui/原生壳的替代路径。若 CPUI 后续版本破坏性变更频繁，替换成本主要在 UI 层而非引擎层。
- **许可证**：Apache-2.0（含专利授权）对商业闭源友好；须保留 NOTICE、LICENSE 及 Winc 归属声明；不要移除 UI 中的第三方许可页。

---

## 10. 机会点与差异化建议（3–5 条）

| # | 机会点 | 证据与强度 | 差异化建议 | 风险/备注 |
|---|---|---|---|---|
| O1 | **免费基础体验完整、无广告、不做功能阉割**（需求侧为待验证假设 H1；供给侧为竞品已验证的免费模式） | Bandizip 版本比较页（2026-12-30 复抓，E51）：「去除广告」Standard ❌ / Pro ✅ / Enterprise ✅，且解压线程 16/64/32、密码管理器/修复/图像预览/密码恢复/反恶意软件扫描为 Pro——**官方已直接确认标准版无法去除广告且功能分层**；中文购买页（「试用版」）与 v7.22 更新日志提及 Standard Edition 广告显示；7-Zip/NanaZip/PeaZip 免费无广告（A）；用户不满证据仅 1 帖 + 27 评分（C，样本量小、自选择）→ 供给侧事实强（A），**作为卖点的需求侧有效性待验证（假设 H1）** | 若 H1 成立：免费版即含预览、校验、批处理、右键、AES；不投放广告、不弹窗、不锁基础功能（免费版即 64 线程解压或不做线程分层）；Pro/捐赠仅作为可选支持（如团队策略、云备份、高级修复） | 免费模式持续维护成本（P-2）；H1 不成立时 O1 降级为信任基线，不作为首要卖点；避免「用免费换数据/广告」的信任透支 |
| O2 | **把「检视」做成免费默认能力：预览 + 包内搜索 + 校验/差异 + 安全解压** | Bandizip 图像预览/修复属 Pro（A；免费版是否含文本预览待验证）；7-Zip/NanaZip 本轮未取得包内原生预览的官方说明（≠不支持）；Ziplyn 自述预览/grep/diff/哈希且作为卖点（B）；ZipLark CLI+MCP（B） | v1 即提供文本/图片/hex 预览、包内全文检索（ZIP/7z/TAR 元数据索引 + 解压流式搜索）、SHA-256/CRC 清单、跨压缩包差异、ZIP Slip/符号链接/ADS/炸弹限额护栏；把「安全解压报告」做成可视化 | 大包索引与内存/CPU 预算需实测；搜索需处理编码（GBK/UTF-8 混用）与压缩炸弹；不能依赖 `zip` 的 extract 默认行为（E35：0369 等 9 条公告）；O2 能力侧的竞品差距弱于 v1 表述（ZipLark/Ziplyn 已接近），差异化须靠本地化、稳定性与安全默认落地 |
| O3 | **跨平台一致性：Win11 现代右键 + macOS Quick Actions/Quick Look + Linux 文件管理器脚本 + 便携分发** | NanaZip 仅 Windows（A）；7-Zip 官方仅 Windows GUI，Linux/macOS 只有 console 版本（A，E52）；Bandizip 无 Linux 版、macOS 为独立产品（A）；Bandizip v8.0 移除便携版（A，E05）；Ziplyn 同时打包 Store/NSIS/MSI/dmg/deb/AppImage 并做三平台右键（B） | 安装包矩阵（Windows：Store + 安装器 + 便携 zip；macOS：dmg + notarization；Linux：AppImage/deb + KDE/Nautilus 脚本）；Win11 右键用 Sparse MSIX 或安装器注册，兼容 Win10 经典菜单；保持便携模式 | 分发与签名成本（EV 证书、macOS 公证、Store 审核）；Linux 桌面环境碎片化；「便携」与自动更新/安全补丁矛盾 |
| O4 | **安全与隐私默认：离线、无遥测、可审计、更新仅查 GitHub Releases** | Ziplyn README 自述无遥测、仅 GET GitHub Releases（B）；PeaZip 声明不收集用户数据（A）；Bandizip 2025–2026 多次安全修复（A）；RUSTSEC-2026-0369（A） | 默认不上传任何文件名/内容；更新检查可关闭并提供校验签名；开源可审计（或源码可得）；发布 SBOM 与第三方许可；CI 跑 cargo-audit/OSV；安全修复快速通道与公告 | 开源与商业收费的张力；供应链攻击面（crates、更新通道）；「无遥测」需要代码级证明才能被信任 |
| O5 | **自动化与脚本：CLI + 批处理 + MCP 面向开发者/团队** | PeaZip 可导出 GUI 任务为 CLI 脚本（A）；BetterZip 预设 + AppleScript/Shortcuts/CLI（A）；ZipLark/Ziplyn 的 CLI + MCP（B） | 提供稳定 CLI（`--json`、退出码、可脚本批处理）+ 可选 MCP server（读工具默认、写工具显式开启），把「批量压缩/解压/校验/格式转换」做成可编程流水线 | 早期会分散 UI 打磨资源；MCP 安全边界（写工具需 `--allow-write` 式授权）；CLI 兼容性承诺 |
| O6 | **解压前「空间预算」提示（第二轮新增）**：标准解压需要 X、可用 Y、差多少、建议动作 | HatchZip 把 `check`/空间预检做成核心卖点与默认流程（A，E65/E67）；真实场景：180GB 归档解出 200GB，常见工具在删除前一刻需 380GB（README，A）；HatchZip 实测紧盘含归档峰值 2.37–2.44GB 解出 2.31GB（作者自报，B） | v1 不做 in-place，但把「装得下吗」做成透明预检：需要=归档+输出+余量；不足时绝不开始，并给可执行建议（换目标盘 / 先清理 / v1.x 低磁盘模式候补）；估算按文件系统分配单元+元数据保守过报 | 空间估算要按块/元数据做保守上界（HatchZip 教训：精确记账极难，多次短 3.2KB–38MB）；Tuckvyn v1 无消耗归档语义，实现简单、风险低 |

**优先序建议（推断）**：O1 + O2 为「为什么用户要迁移」的核心；O3 为「为什么是我们而不是 7-Zip/NanaZip」的跨平台答案；O4 为长期信任与 B 端卖点；**O6 低成本高价值，建议 v1 或 v1.x 早期落地**；O5 后置到引擎/CLI 稳定之后。第二轮补充的 O7（安全默认可对标 HatchZip 9 条公告）、O8（不照抄 HatchZip 快速扩张）、O9（发布合规信任）见 `hatchzip-analysis.md` §7。

---

## 11. 风险清单与待验证项

### 11.1 风险清单

| 类别 | 风险 | 依据/触发 | 等级（推断） | 缓解建议 |
|---|---|---|---|---|
| 技术 | 7z 写入/固实/分卷/加密头/恢复记录等特性完整度不足，与 Bandizip/7-Zip 互通出错 | `sevenz-rust2` 特性表有限；MSRV 1.93；单维护者 | 高 | 建格式互通测试矩阵（对 7-Zip/Bandizip/WinRAR 产物做 round-trip）；必要时保留 7-Zip 组件为可选后端（LGPL 合规） |
| 技术 | 解压路径穿越/符号链接逃逸/Windows ADS/保留名/压缩炸弹 | RustSec `zip` 包页 9 条公告（2025-0168、2026-0367/0368/0369/0429/0545/0546/0547/0548；0369 CVSS 9.1）；Bandizip 多次 CVE/KVE | 高 | **禁止默认调用 `zip` 的 `extract()`/`ZipArchive::extract`**；应用层安全写回器：不信任声明大小、流式配额、临时文件+原子改名/回滚；符号链接策略：解压永不跟随链接写到目标目录外，仅允许相对且解析目标位于目标目录内的链接，绝对/越界/链式逃逸拒绝并在结果报告列出，清除 SUID/SGID/sticky；过滤保留名/ADS；锁 `zip >= 9.0.5`（本项目 9.10.1）；**显式启用 0548 头一致性校验（opt-in，仅升级不生效）**；AES 读取先验 HMAC、拒绝截断/空条目（0545）；CI `cargo-audit`/`cargo-deny`/OSV + fuzz + 恶意样本回归（具体策略由设计冻结） |
| 技术 | RAR 仅只读、C++ 封装的内存安全与跨平台交叉编译 | `unrar` README（静态链接、源码构建 C++、无随机访问/流式） | 中 | 独立可选 crate/feature；CI 三平台构建矩阵；对 RAR 解析做 fuzz；产品文案明确只读；若考虑用 rars 替代须 `default-features = false` 关闭 `write` 并法务复核（§6.2） |
| 技术 | CPUI 年轻、Windows 文本渲染与 CJK IME 近期才修复、缺拖放控件 | CPUI v0.4.3 发布说明；README 控件表；1 个月项目史 | 高 | PoC 验证中文输入/渲染/大列表/拖放；锁定版本；壳可替换；预留自研控件成本 |
| 技术 | MSRV 冲突（zip 1.89 / flate2 1.67 / lz4_flex 1.81 / sevenz-rust2 1.93） | 各 Cargo.toml | 低 | 统一工具链（≥1.93 或弃用 sevenz-rust2 0.30）与 CI 矩阵 |
| 技术 | 默认特性把 C/C++ 依赖带入「纯 Rust」构建（zip 的 zstd；sevenz-rust2 的 bzip2、zstd 等）；特性名易误读（`bzip2` 纯 Rust / `bzip2-rs` C；`zstd` C / `zstd-rs` 纯 Rust 后端） | E34、E46、E48、E53 | 中 | 冻结依赖 + `default-features = false` + 显式特性；CI 用 `cargo tree -e features`/SBOM 断言默认构建仅含 zstd-sys（若启用 zstd）与可选 unrar-sys 等预期 C/C++ 依赖；禁止启用 `bzip2-rs`；特性矩阵由设计阶段 PoC 确认 |
| 许可 | UnRAR restriction 的文档/源码声明义务与随包分发（直接与间接/派生路径） | 7-Zip License 原文；unrar.rs README；ZipLark/Ziplyn 均声明只读（§6.2） | 高 | 法务复核；产品「关于/第三方许可」与源码注释双处声明；不实现 RAR 创建；SBOM 覆盖直接与间接引入（7-Zip/NanaZip/ZipLark/Ziplyn 派生代码/产物）；未修改源码分发的义务口径待法务确认 |
| 许可 | LGPL（7-Zip）静态链接或源码拷贝触发重链接义务 | 7-Zip License；NanaZip License | 中 | 优先纯 Rust；如用 7-Zip 组件则动态加载并保留可替换性；复制 NanaZip 时只取 MIT 部分（不碰 SevenZip 目录） |
| 许可 | Apache-2.0 NOTICE / MIT / BSD / CC BY-ND 归属遗漏；图标/名称商标风险 | CPUI NOTICE（Winc）；NanaZip 图标 CC BY-ND；各厂商商标 | 中 | `cargo-deny` + `cargo-about` 生成第三方许可清单；避免使用竞品名称/图标做暗示性背书 |
| 许可 | zstd（C 库）/ liblzma / libbz2 的许可与静态链接义务 | E53/E54/E58：zstd crate BSD-3-Clause（C 库 BSD-3-Clause OR GPLv2）；liblzma crate MIT OR Apache-2.0（C 库 0BSD 待法务复核）；libbz2-rs-sys 许可字段 bzip2-1.0.6（纯 Rust，分发文本义务待法务） | 中 | zstd 分发携带其 BSD 文本；libbz2-rs-sys 分发携带 bzip2-1.0.6 文本；若用 liblzma/xz2 复核底层 0BSD；锁定版本并生成 SBOM；发布前法务复核（不构成法律意见） |
| 许可 | 独立 RAR 实现（rars/rar）的写入许可与专利/专有格式风险 | E55：rars 0.13.6 自述可写 RAR 修复、Apache-2.0；rar 0.6.2 仅提取 | 中 | 产品不开放 RAR 写入；rars 若仅作读取须关闭 `write`；发布前法务评估独立实现 RAR 写入的专利/格式风险；不复制 RARLAB 代码 |
| 产品 | 免费模式难以支撑长期维护；定价高于 Bandizip ¥199 缺乏竞争力 | Bandizip 价格（A）；WinZip/BetterZip 订阅/买断 | 中 | 早期不做重商业承诺；设计可选付费点（团队版、云端、修复/恢复、优先支持）；评估捐赠/赞助 |
| 产品 | 用户从 Bandizip 迁移的切换成本：默认程序设置、右键习惯、密码记忆、Store 信任 | Bandizip 用户基数与 Windows 默认程序机制（推断） | 中 | 导入向导（检测已装 Bandizip/7-Zip 设置）、一键设为默认、首次运行引导、透明卸载 |
| 产品 | 渠道与签名：Microsoft Store、EV 证书、macOS 公证 | Ziplyn README 的打包矩阵 | 中 | 尽早准备代码签名/公证/Store 上架流程（周期长） |
| 安全 | 供应链（crates、构建脚本、更新通道）与更新被劫持 | `zip` 公告；C 库依赖增多 | 中 | 最小依赖集、锁文件、依赖审计、可复现构建、更新签名与 HTTPS 固定 |
| 安全 | 包内预览/搜索触发自动解压不可信内容（图片解码器、文本编码检测、炸弹） | 推断 | 中 | 预览走受限解码（尺寸/像素/内存上限）、隔离进程可选；搜索限额 |
| 维护 | 单维护者 crate（sevenz-rust2、lzma-rust2）与上游 UnRAR 更新脱节 | crates.io/GitHub 作者同一人（hasenbanck）；sevenz-rust2 的 crates.io repository 字段为 hasenbanck/sevenz-rust、homepage 为 sevenz-rust2，链接口径不一致；unrar.rs 需同步 RARLAB 源码 | 中 | 评估 fork 预案；核对上游仓库实际归属与 LICENSE；跟踪上游 CVE；订阅 crate releases；tests fixtures 自持 |
| 维护 | 格式漂移（RAR 新版本、ZIPX 新方法、ZIP AES 变体、Win11 右键协议变更） | 推断；Bandizip v8 更新显示兼容性修复频繁 | 中 | 格式测试集 + 年度兼容性回归；关注 7-Zip/NanaZip/RARLAB 发布 |
| 竞品/定位 | HatchZip 已证明「盘满就地解压」细分需求并保持 10 周 17 版高速扩张（pack/convert/edit/Quick Look/Android 已落地），若 Tuckvyn 只对齐通用功能可能被其垂直口碑与开源信任分流 | GitHub API/Releases（2026-12-31，E64/E72）；README（E65） | 中 | 用 O6 空间预检 + O7 安全默认回应；在 v1.x 后段按 `hatchzip-analysis.md` §8 门槛评估 opt-in 低磁盘模式；路线图与架构师 v2 对齐 |
| 安全/设计 | 若未来引入 in-place/低磁盘模式，威胁模型与恢复语义不同于 v1 暂存根模型；HatchZip 同类实现 2 个月出 9 条公告（4 High），集中在 sidecar 伪造/链接逃逸/折叠名/截断覆盖 | `docs/security-triage.md`（E68）；`assurance-case.md`（E70） | 高（仅当引入时） | v1/P0 不做；必须独立引擎+独立不变量（§8.3 G1–G12）、两步提交（写 part→flush→读回 CRC→rename→原子 journal→再截断）、profile 绑定、restore、保守空间记账、格式/FS 白名单；达不到 A1–A12 门槛就永久不做 |
| 合规 | 误把 HatchZip 视为「纯宽松/纯 Rust」：GitHub API 仅显示 Apache-2.0，但仓库含 `LICENSE-UNRAR` 与 `vendor/unrar-ng-sys`（C++），引擎含 zstd C 库 | 源码整包 Cargo.toml/文件清单（E73/E74）；assurance-case（E70） | 中 | 文档写「MIT OR Apache-2.0 + UnRAR 例外」；不复制其代码/测试/文本；若参考 RAR 路径按 A 的保守 UnRAR 政策；不称其纯 Rust |

### 11.2 待验证项（本轮未取得一手证据）

1. WinRAR：具体价格、试用条款、EULA 要点；内置查看器、恢复记录、加密头等功能的官方原文（§4.2 中相关单元格仍标待核）。
2. WinZip：具体订阅价格（网页价格未渲染）、各套件功能清单原文、是否确有广告/内购；CLI/批处理与修复能力。
3. Keka：Mac App Store 售价；GitHub 未识别到 LICENSE（API license=null）→ 许可条款与源码范围仍待实测，**不得称开源**；CLI/预览/右键。
4. BreeZip：是否支持创建归档；免费版广告（B 的 E21（B 级）已覆盖评分/构建日期/Premium 定价；A 未独立复现 Store 页）。
5. Bandizip：CLI、包内编辑、文本预览是否免费版可用（帮助目录确认存在「命令行参数」「压缩包内直接编辑并保存」「不解压修改压缩包」页面，E50；是否 Standard 免费可用待验证）；Bandizip for Mac 的功能与定价；EULA 全文。✅ 已核实：Standard 可商用（license-policy 原文，E04）；Pro/Enterprise 价格的中英文页面口径（¥199/¥133 中文页；US$30/US$20 英文页，评审组核验）；**标准版含广告（E51 版本比较页：去除广告 Standard ❌ / Pro ✅ / Enterprise ✅），Pro 功能分层（密码管理器/修复/图像预览/密码恢复/反恶意软件扫描）、线程 16/64/32、Enterprise 可升级许可证/离线注册/不含密码恢复（E51, 2026-12-30）**；去广告措辞（购买页「试用版/trial edition」与 v7.22「Standard Edition」分列）。
6. NanaZip：CLI 能力、修复/恢复、ZS 扩展精确格式清单、文件管理器状态；包内原生预览/编辑是否存在。
7. ZipLark：官网标 0.6.0 与 GitHub 最新标签 v0.7.0 的版本差异（已确认不一致，待维护者说明）；是否有预览；发布节奏；CLI 写工具 `--allow-write` 的边界。
8. Ziplyn：v1.1.1 发布说明与各平台安装包实测；自述性能（9.2 MiB 二进制、16 MiB RSS、100k 行索引 467 ms 等）未复现。✅ crates.io 同名 `ziplyn` 为不同项目（E21）。
9. Rust 生态：✅ zip 最新 9.10.1（2026-12-22，E46）；✅ zip 9.10.1 默认特性仅 zstd 为 C、bzip2 默认纯 Rust（libbz2-rs-sys，bzip2-1.0.6 许可字段，E53/E54）；✅ zip 公告 9 条与修复口径（E35/E56；0548 >=9.0.5 且 opt-in、0545 AES 读取、2025-0168 >=2.3.0、其余 2026 >=9.0.0）；✅ zstd 0.14.6 BSD-3-Clause、默认 C、`rust-backend` 存在（E53）；✅ liblzma 0.4.9 为 C 绑定（E58）；✅ lzma-rust2 0.27.0 Apache-2.0（E43）；✅ sevenz-rust2 0.30.0（E48）；✅ rars 0.13.6 / rar 0.6.2 元数据（E55）；✅ unrar crate 0.5.8（评审组核验）。仍待验证：`zstd` rust-backend 生产可用性与性能；`sevenz-rust2` 默认 bzip2 后端、7z 互通测试与性能；`tar` crate 许可与维护；`unrar-sys` 许可文本与内置 UnRAR 版本；`rars` 的 RAR7/修复自述与法务结论；`rar` 0.6.2 提取边界；`lzma-rust2` 0.26/0.27 并存处理。
10. CPUI：i18n 语言包覆盖；无障碍实际支持；拖放/多选文件对话框；Windows 高 DPI/多显示器；macOS 公证与 Linux 发行要求；0.4 → 1.0 路线与 API 稳定性承诺；Winc NOTICE 精确文本。
11. 用户评价：WinRAR/WinZip/BetterZip/Keka 带链接、日期、样本量的评分或投诉；7-Zip/NanaZip 社区反馈的可靠来源；H1 的验证数据。当前仅 Bandizip 有 2 条 C 级轶事。
12. `unar`/The Unarchiver 的源码许可与支持格式清单；用户所指「unarak」是否为 `unar`。

### 11.3 迁移阻塞清单（不达标项 → 验收输入）

> 从「替代 Bandizip」的用户迁移视角汇总当前证据下会阻碍切换的项（推断为主），供架构师转成验收项或范围外说明；`证据` 列给出依据强度。

| 阻塞项 | 说明 | 证据 | 缓解/验收建议 |
|---|---|---|---|
| 默认程序与文件关联 | Bandizip 已占用文件关联与 Win11 右键；用户切换需重新设默认程序，Windows 11 下第三方工具改关联受限 | 推断（Windows 机制）+ Bandizip 官方壳集成（E01，A） | 一键设为默认、首次运行引导；检测已装 Bandizip/7-Zip 并提示接管；卸载时恢复关联 |
| 右键菜单习惯 | Win11 顶层菜单需 Sparse MSIX/安装器注册；企业与受管设备可能禁止安装 MSIX | Ziplyn README 的 Sparse MSIX 方案（B）；推断 | 安装器同时支持经典菜单回退；无管理员权限的「仅为我安装」路径；实机验收 |
| 密码本迁移 | Bandizip Pro 密码管理器存储格式未知，无法确认可自动导入 | 待验证 | 首期不承诺迁移；若格式可得则提供导入向导，否则明示需重新录入 |
| 历史归档格式兼容 | Bandizip 可解压 ALZ/EGG/WIM/CAB 等 40+ 格式；本项目首期不覆盖 ALZ/EGG（无纯 Rust 解压路径，推断）；BZIP2 默认可走纯 Rust（libbz2-rs-sys），不再作为受限项 | Bandizip 官网格式列表（E01，A）；生态观察（§8，A/B）；bzip2 后端（E53/E54） | MVP 清单（§1.5）逐项标明对等/降级/不做；对不支持格式给出明确错误与「用系统其他工具打开」指引；ALZ/EGG 后置或外部后端 |
| 修复、密码恢复、杀毒扫描缺失 | 属 Bandizip Pro 能力，替代品不做；用户在损坏包/遗忘密码时可能回退到 Bandizip | Bandizip 版本比较（E03，A） | 提供完整性测试与校验报告；在 UI 明示高级修复不在范围；文档给出 7-Zip 等外部工具指引；作为后期付费点评估 |
| 品牌信任与分发渠道 | 新工具未签名/未上架，用户与小团队不敢替换默认工具 | Bandizip 渠道（A）；Ziplyn 打包矩阵（B） | 尽早完成 Windows EV 签名、macOS 公证、Store/winget/Homebrew/Flathub 上架；开源或可审计构建 |
| 需求假设 H1 未验证 | 用户是否愿意为「免费无广告 + 完整基础」迁移尚未证实（§7.3） | C 级轶事，样本不足 | 立项前完成 §7.3 的验证方法并写入决策记录；若不成立，调整定位与定价策略 |

---

## 12. 证据链接表

> 访问日期：2026-12-29（Asia/Hong_Kong）初抓；标「2026-12-30」者为 v3 复抓（Asia/Hong_Kong）。强度：A=官方一手（本人抓取）；B=官方仓库元数据/README 自述/评审组核验回填；C=社区轶事；待验证=未取得。评审员回填的 Bandizip 英文页价格与措辞、Ziplyn v1.1.1 日期、unrar 0.5.8、Keka 许可未识别等为 B 级；其中 zip 9.10.1、lzma-rust2 0.27.0、sevenz-rust2 0.30.0、RustSec 包页已由本人复抓为 A。RustSec 0545/0548 的细节（AES 读取、opt-in 头校验、>=9.0.5）由评审员/Lead 抓取回填（E56/E57，A/B 级）；0548 的 >=9.0.5 与 E35 索引页口径不同，v3 以公告原文为准。

| ID | 证据 | 链接 | 强度 | 用于 |
|---|---|---|---|---|
| E01 | Bandizip 官网（产品、功能、版本 v8.03，2026-12-20） | https://www.bandisoft.com/bandizip/ | A | §1、§3、§4 |
| E02 | Bandizip 中文购买页（Pro ¥199、¥350.40 组合、原价 ¥438；移除「试用版」广告并解锁 Pro；5 台 PC）。英文购买页（评审组核验：Pro US$30、Enterprise US$20；"trial edition" 去广告措辞；英文页链接见评审员 v1-review 引用的 bandisoft.com 购买页） | https://www.bandisoft.com/bandizip/buy/ | A（中文页）；B（英文页为评审组核验） | §4、§5 |
| E03 | Bandizip 版本比较页（Standard/Pro/Enterprise；企业版 ¥133/台、2 台起，中文页；英文页 Enterprise US$20 为评审组核验；功能差异） | https://www.bandisoft.com/bandizip/help/edition-comparison/ | A（中文页）；B（英文页为评审组核验） | §5、§6 |
| E04 | Bandizip 许可政策（单用户 5 台、第 6 台注销最早；企业按台；英文原文载明 Standard Edition 可用于个人与商业） | https://www.bandisoft.com/bandizip/help/license-policy/ | A | §1、§5、§6 |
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
| E24 | BreeZip Microsoft Store 入口（A 复抓仅得标题，JS 渲染）；内容采用 B 取得的 Store 快照（B v2 证据 E21，B 级，A 未独立复现）：4.7/5、51,649 条、构建日期 2026-12-04、Premium $9.99/年 或 $19.99 买断、"No Ads" 列 Premium 权益 | https://www.microsoft.com/store/apps/9PB13JL37ZV4 ／ B 快照见 `docs/analysis-b/` 证据 E21 | B（B 级，未独立复现） | §2、§5、§11 |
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
| E35 | RustSec `zip` 包公告索引（2025-0168、2026-0367/0368/0369/0429/0545/0546/0547/0548；0369 CRITICAL CVSS 9.1；多条针对 `extract`；修复口径以 E56 公告原文为准） | https://rustsec.org/packages/zip.html （单条如 https://rustsec.org/advisories/RUSTSEC-2026-0369.html） | A | §1、§8、§11 |
| E36 | `flate2` main Cargo.toml（1.2.0、MIT OR Apache-2.0、MSRV 1.67、后端特性） | https://raw.githubusercontent.com/rust-lang/flate2-rs/main/Cargo.toml | A | §8 |
| E37 | `lz4_flex` master Cargo.toml（1.0.1、MIT、MSRV 1.81、无 unsafe 自述） | https://raw.githubusercontent.com/PSeitz/lz4_flex/master/Cargo.toml | A | §8 |
| E38 | `unrar` README（封装 RARLAB UnRAR C 库；仅解压/列表/测试；不支持创建/随机访问/流式；静态链接并构建 C++；封装 MIT/Apache-2.0，内嵌 C/C++ 用自身许可） | https://raw.githubusercontent.com/muja/unrar.rs/master/README.md | A | §1、§6、§8 |
| E39 | `sevenz-rust2` crates.io API（0.30.0，2026-12-22；Apache-2.0；纯 Rust；MSRV 1.93；默认/可选特性；homepage hasenbanck/sevenz-rust2，repository 字段 hasenbanck/sevenz-rust；0.30.0 版本下载 46,434） | https://crates.io/api/v1/crates/sevenz-rust2/0.30.0 ／ https://crates.io/crates/sevenz-rust2 | A | §8、§11 |
| E40 | `zstd` crate 0.14.6（2026-12-22；BSD-3-Clause；MSRV 1.64；默认 C 后端；`rust-backend` 存在；zip 依赖 `^0.14.4`） | https://crates.io/api/v1/crates/zstd/0.14.6 ／ https://github.com/gyscos/zstd-rs ／ https://crates.io/crates/zstd | A（2026-12-30 复抓，E53） | §8 |
| E41 | `bzip2` crate 0.6.1（2025-10-16；MIT OR Apache-2.0；MSRV 1.82；`default = ["dep:libbz2-rs-sys"]` 纯 Rust；`bzip2-sys` 可选 C） | https://crates.io/api/v1/crates/bzip2/0.6.1 ／ https://github.com/trifectatechfoundation/bzip2-rs ／ https://crates.io/crates/bzip2 | A（2026-12-30 复抓，E53） | §8 |
| E42 | `xz2` / `liblzma` crates（liblzma 0.4.9 为 liblzma C 绑定，见 E58；xz2 0.1.7 日期待复核） | https://crates.io/crates/xz2 ／ https://crates.io/crates/liblzma ／ https://github.com/alexcrichton/xz2-rs | A/B | §8 |
| E43 | `lzma-rust2` crates.io API（0.27.0，2026-12-20；Apache-2.0；MSRV 1.85；LZMA/LZMA2/LZIP/XZ 移植自 Tukaani XZ for Java；仓库 hasenbanck/lzma-rust2） | https://crates.io/api/v1/crates/lzma-rust2/0.27.0 ／ https://github.com/hasenbanck/lzma-rust2 | A | §8 |
| E44 | AlternativeTo Bandizip 页面（3.6/5，27 个评分、32 条评论；搜索摘要） | https://alternativeto.net/software/bandizip/about/ | C | §7 |
| E45 | 小众软件论坛帖「最新版Bandizip已经出现弹窗广告」（2025-02-14；抓取超时，仅搜索摘要） | https://meta.appinn.net/t/topic/66538 | C | §7 |
| E46 | `zip` crates.io 9.10.1 元数据（2026-12-22 发布；MIT；MSRV 1.89；edition 2024；默认特性与依赖） | https://crates.io/api/v1/crates/zip/9.10.1 ／ https://crates.io/crates/zip | A | §8 |
| E47 | 评审员 R1 对 analysis-a v1 的评审（P0=0、P1=6、P2=10；含 Bandizip 英文页价格与措辞、Ziplyn v1.1.1 日期、zip 9.10.1/lzma-rust2 0.27.0、Keka 许可未识别、unrar 0.5.8 等核验回填） | review/notes 分支 f3a7fc2：`review/v1-review.md` | A（内部评审一手） | 全文修订 |
| E48 | `sevenz-rust2` crates.io 版本元数据 API（0.30.0；Apache-2.0；rust-version 1.93；默认特性 aes256/bzip2/compress/ppmd/util；可选 deflate/lz4/zstd/brotli/nt-time） | https://crates.io/api/v1/crates/sevenz-rust2/0.30.0 | A | §8 |
| E49 | BetterZip 官网与购买页（2026-12-30 复抓，HTTP 200）：BetterZip 6、**US$35** 买断、30 天全功能试用、**无订阅**、30 天退款；版权 2006–2026 MacItBetter；创建 ZIP/DMG/TAR/TGZ/TBZ/TXZ/TZ/Zstandard/Brotli/7-Zip/XAR/ISO（RAR 经外部 CLI 工具）；**原地增删改并保存、外部编辑器编辑后存回**；30+ 格式读取、分卷合并、winmail.dat、ePub 修改、用户可扩展 JSON 格式定义；**Quick Look 包内预览/图标/列/扁平/大纲视图、全屏图片与漫画查看器免解压**；**AES-256 + 内置密码库（加密保存）+ 密码生成器**、SHA-256；Finder 子菜单、工具栏、Share 扩展、Spotlight 导入器、收集模式；预设 + 后处理 Shell/AppleScript/Automator/Shortcut；**CLI 工具、AppleScript、Shortcuts、Automator** 及 Hazel/Alfred/LaunchBar/DropZone/BetterTouchTool 集成；按名称/路径/大小/年龄过滤与 `.gitignore` | https://macitbetter.com/ ／ https://macitbetter.com/buy/ | A（2026-12-30 复抓） | §3、§4、§5、§10 |
| E50 | Bandizip 官方帮助目录（2026-12-30 复抓）：确认存在「命令行参数」「在压缩包内直接编辑并保存文件」「不解压直接修改压缩包」「压缩包测试/修复」「密码恢复」「密码管理器」「反恶意软件扫描」「图像预览」等帮助页（A 仅核对目录条目存在性，未逐页读取，故免费/Pro 归属待验证） | https://www.bandisoft.com/bandizip/help/ | A（目录存在性） | §3、§4、§11 |
| E51 | Bandizip 版本比较页（2026-12-30 复抓）：三版本 Standard / Pro / Enterprise，均永久许可、无捆绑与恶意系统修改；**去除广告 Standard ❌ / Pro ✅ / Enterprise ✅**；解压线程 Standard 16 / Pro 64 / Enterprise 32；密码管理器/修复/图像预览/密码恢复/反恶意软件扫描为 Pro（Pro 可购买前试用专业版功能）；Enterprise 为可升级许可证、离线注册、不含密码恢复；Pro 注册需联网；Pro ¥199 单用户、Enterprise ¥133/台（2 台起）；更新策略 Standard 最新版、Pro 最新版可选是否升级、Enterprise 稳定版 | https://www.bandisoft.com/bandizip/help/edition-comparison/ | A | §1、§3、§4、§5、§10、§11 |
| E52 | 7-Zip 官方下载页（2026-12-30 复抓）：26.06（2026-11-06）；Windows exe/msi（x86/x64/ARM64）；Linux console 版本 x86-64/x86/arm64/arm；macOS console 版本 arm64/x86-64；p7zip 为独立项目；官方未提供 Linux/macOS GUI | https://www.7-zip.org/download.html | A | §3、§4、§10 |
| E53 | crates.io API 元数据（2026-12-30 复抓）：① `zip` 9.10.1 features/dependencies：`default = [aes-crypto, bzip2, deflate64, deflate, lzma, ppmd, time, zstd, xz]`；`bzip2=["bzip2/default"]`、`bzip2-rs=["bzip2/bzip2-sys"]`、`zstd=["dep:zstd"]`、`zstd-rs=["zstd/rust-backend"]`、`lzma=["lzma-rust2"]`、`xz=["lzma-rust2/xz"]`、`aes-crypto`→RustCrypto、`deflate`→deflate-zopfli+flate2/zlib-rs；依赖 `lzma-rust2 ^0.26.0`、`zstd ^0.14.4`、`bzip2 0.6`；② `zstd` 0.14.6（2026-12-22；BSD-3-Clause；MSRV 1.64；repo gyscos/zstd-rs；`rust-backend=["zstd-safe/rust-backend"]`；default=["legacy","arrays","zdict_builder"]；描述「Binding for the zstd compression library.」）；③ `bzip2` 0.6.1（2025-10-16；MIT OR Apache-2.0；MSRV 1.82；repo trifectatechfoundation/bzip2-rs；`default=["dep:libbz2-rs-sys"]`；`bzip2-sys=["dep:bzip2-sys"]`；`static=["bzip2-sys?/static"]`） | https://crates.io/api/v1/crates/zip/9.10.1/features ／ https://crates.io/api/v1/crates/zip/9.10.1/dependencies ／ https://crates.io/api/v1/crates/zstd/0.14.6 ／ https://crates.io/api/v1/crates/bzip2/0.6.1 ／ https://crates.io/crates/zip ／ https://crates.io/crates/zstd ／ https://crates.io/crates/bzip2 | A | §8 |
| E54 | `libbz2-rs-sys`（crates.io 0.2.8，2026-12-15；许可字段 **bzip2-1.0.6**；纯 Rust，约 5.4k 行；仓库 trifectatechfoundation/libbzip2-rs；累计下载约 70.65M） | https://crates.io/crates/libbz2-rs-sys ／ https://github.com/trifectatechfoundation/libbzip2-rs | A（元数据；许可文本义务待法务） | §8、§11 |
| E55 | crates.io API：① `rars` 0.13.6（2026-12-22；Apache-2.0；MSRV 1.89；描述「High-level Rust API for reading, extracting, writing, and repairing RAR archives.」；crate 创建 2026-05-13；42 个版本；累计下载 311,417；约 17.8 万行 Rust/236 文件；默认特性 `write,parallel,recovery,encryption,cjk-names`；仓库 bitplane/rars）；② `rar` 0.6.2（2026-12-28；MIT；MSRV 1.89；描述「Rust native RAR extractor based upon nom」；约 3,882 行 Rust；累计下载 19；仓库 Roba1993/RAR） | https://crates.io/crates/rars ／ https://crates.io/crates/rar ／ https://github.com/bitplane/rars ／ https://github.com/Roba1993/RAR | A | §1、§6、§8、§11 |
| E56 | RustSec `zip` 公告（归档公告原文，由评审员/Lead 抓取回填）：2026-0548 修复 **>=9.0.5**、CVSS 7.5、修复为 **opt-in** 头一致性校验（`ZipStreamReader::enforce_header_consistency(true)`、`ZipReadOptions::enforce_header_consistency(true)`、`ZipArchive::validate_header_consistency()`），默认关闭；2026-0545 修复 >=9.0.0，属 `aes-crypto` 的 AES 条目读取（HMAC 仅在达到声明压缩大小后校验，截断/空条目被接受）；2026-0547 修复 >=9.0.0（仅 legacy-zip 特性，受影响 <5.1.0）；2026-0367/0368/0369/0429/0546 修复 >=9.0.0；2025-0168 修复 **>=2.3.0**（受影响 <2.3.0） | https://rustsec.org/packages/zip.html ／ https://rustsec.org/advisories/RUSTSEC-2026-0548.html ／ https://rustsec.org/advisories/RUSTSEC-2026-0545.html | A/B（0545/0548 细节为评审员/Lead 回填） | §1、§8、§11 |
| E57 | 评审员复审 A v2：`review/r1-re-review-a.md`（commit 8e0110f；P1-1..P1-6、P2-1..P2-10 全部关闭，通过；遗留 N1 为 RustSec 修复口径；信息项：架构师技术调研称 zip 9.10.1 的 bzip2 后端全为 C、bzip2 0.6.1 仅 bzip2-sys 后端——与 E53 元数据相反，已在 review-notes 修正） | review/notes 分支 8e0110f | A（内部评审一手） | 全文修订 |
| E58 | `liblzma` 0.4.9 crates.io（2026-10-19 发布；MIT OR Apache-2.0；MSRV 1.85；仓库 portable-network-archive/liblzma-rs；描述「Rust bindings to liblzma providing Read/Write streams as well as low-level in-memory encoding/decoding. forked from xz2.」；features 含 liblzma-sys/bindgen/static/parallel） | https://crates.io/api/v1/crates/liblzma/0.4.9 ／ https://crates.io/crates/liblzma | A | §8、§11 |
| E59 | CPUI 拖放能力（架构师技术调研引 CPUI 文档：DragOut/files_later 自 0.4.1、dropped files 自 0.1.0、FileDialog；A 未独立复抓） | https://docs.rs/cpui ／ https://raw.githubusercontent.com/DEEIX-AI/cpui/dev/CHANGELOG.md（A 抓取失败） | B | §9 |
| E64 | GitHub API `xevrion/hatchzip`（2026-12-31）：创建 2026-10-21、push 2026-12-30、stars 4,297、forks 165、open issues 22、size 41,524KB、license 字段 `Apache-2.0` | https://api.github.com/repos/xevrion/hatchzip ／ https://github.com/xevrion/hatchzip | A | §1.2、§3.2、§7.1 |
| E65 | HatchZip README（整包 main）：就地解压定位、180GB→200GB 例、格式/平台/签名、右键/拖出/预览、设置表、语言；hatchzip.dev 官网与 `/zh` 中文页（2026-12-31 抓取） | https://github.com/xevrion/hatchzip/blob/main/README.md ／ https://hatchzip.dev ／ https://hatchzip.dev/zh | A（官网/README）／B（自测数字） | §3.2、§4、§10 |
| E66 | HatchZip `docs/how-it-works.md`（机制白皮书）：tail-first 逆序解压与截断、unit 表与 saved tail、journal 字段/版本、`.hatchzip-folders`/`.hatchzip-part`/`.hatchzip-replaced`、profile 绑定、空间记账与 batch、hole punch、crash safety/read-back、restore、拒绝清单、pack/convert/edit | https://github.com/xevrion/hatchzip/blob/main/docs/how-it-works.md | A（项目自述） | §3.2、§4、§11.1 |
| E67 | HatchZip `docs/zip-edit.md`：`edit` 需整包副本空间、拒绝 split/SFX/链接/歧义名、不支持 7z/RAR；`docs/assurance-case.md` C1–C6 保证与已知限制；`docs/benchmarks.md`（M6/32GB/APFS 冷缓存自测，作者自报） | https://github.com/xevrion/hatchzip/blob/main/docs/zip-edit.md ／ https://github.com/xevrion/hatchzip/blob/main/docs/assurance-case.md ／ https://github.com/xevrion/hatchzip/blob/main/docs/benchmarks.md | A（自述）／B（bench 未复现） | §4.2、§10 |
| E68 | HatchZip `docs/security-triage.md` 与 GitHub Security Advisories：9 条公告（GHSA-6rh6-c2xg-gj28、GHSA-446w-m5mg-2f58、GHSA-cq63-4gv9-w2gc、GHSA-m6m5-qcjx-55gv、GHSA-hr29-vhvr-xfx9、GHSA-wvr2-58h7-r4f2、GHSA-rhvf-79m9-6j2g、GHSA-rrfc-2x66-j7xh、GHSA-4cc7-h3c8-3xm8），修复于 v0.1.3–v0.1.11（2026-10-25 → 11-28），4 High；fuzz/CodeQL/cargo-deny/Dependabot/Scorecard | https://github.com/xevrion/hatchzip/blob/main/docs/security-triage.md ／ https://github.com/xevrion/hatchzip/security/advisories | A | §4.2、§11.1 |
| E69 | HatchZip 源码整包（main，2026-12-31）：workspace 0.2.1、edition 2024、rust-version 1.95、`license = "MIT OR Apache-2.0"`、members 7 个；`LICENSE-MIT` 1,070B、`LICENSE-APACHE` 9,723B、`LICENSE-UNRAR` 1,976B；`vendor/unrar-ng-sys`、`vendor/lzma-rust2`、`vendor/ruzstd`、`vendor/tar`；241 个 .rs/203,460 行；`crates/gui/Cargo.toml` 用 Slint `~1.19.1`（FemtoVG/软件渲染） | https://codeload.github.com/xevrion/hatchzip/zip/refs/heads/main ／ https://github.com/xevrion/hatchzip/tree/main ／ https://github.com/xevrion/hatchzip/blob/main/crates/gui/Cargo.toml | A | §3.2、§4.2、§11.1 |
| E70 | HatchZip Releases（17 个，v0.1.0 2026-10-22 → v0.2.1 2026-12-30）：0.2.0 增 pack（ZIP/7z/zst、AES-256）与 #653 OOM 修复；0.2.1 增 pack 7z/zst、convert、edit、cleanup、watch、Quick Look、Android 测试版；Issues #619（请求压缩→pack）、#650（188GB 7z OOM） | https://github.com/xevrion/hatchzip/releases ／ https://github.com/xevrion/hatchzip/issues/619 ／ https://github.com/xevrion/hatchzip/issues/650 ／ https://github.com/xevrion/hatchzip/blob/main/ROADMAP.md | A（issue 修复为报告者自述） | §7.1、§10、§11.1 |
| E71 | GitHub contributors API（38 人；xevrion 698、samyyy2311 64、011010 52…）；GitHub Issues 列表（22 open，2026-12-31） | https://api.github.com/repos/xevrion/hatchzip/contributors | A | §7.1、§11.1 |

---

## 13. 修订记录

| 版本 | 日期 | 修改内容 | 作者 |
|---|---|---|---|
| v1 | 2026-12-29 | 首次独立交付：执行摘要与可行性判断、12 个竞品 + CPUI 框架、功能矩阵、定价/许可/合规、更新与评价、Rust 生态、CPUI 专项、5 条机会点、风险与待验证项、45 条证据链接 | 竞品分析员 A |
| v2 | 2026-12-29 | 回应评审员 R1：删除「80% 场景」并新增 §1.5 可验收操作清单；广告/付费墙不满改为待验证假设 H1 并给验证方法（P1-1）；Ziplyn 日期样本限定为「存在可运行产物 + 生态可组合」而非工期证据（P1-2）；zip 安全公告补全为 9 条、禁止默认 extract、应用层限额、锁 >=9.0.0（P1-3）；符号链接策略改为精确规则（P1-4）；UnRAR 义务覆盖直接与间接/派生路径并引原文（P1-6）；J2「无预览」改为「本轮未取得官方说明」、Keka 许可措辞、zip 默认特性含 C 后端与特性逐项 C 绑定表、Bandizip 中英文页面口径分列、License-policy 原文直接引用、元数据快照统一、新增 §11.3 迁移阻塞清单、关闭已核实的 Rust 生态待验证项；证据表增补 E46–E48 并更新 E02–E04/E35/E39/E43 | 竞品分析员 A |
| v3 | 2026-12-30 | 回应复审 N1（RustSec 修复口径：0548 >=9.0.5 且 opt-in、0545 AES 读取、2025-0168 >=2.3.0、安全下限 >=9.0.5 锁 9.10.1）；更正 v2 的 bzip2 默认后端错误（默认纯 Rust libbz2-rs-sys；`bzip2-rs` 特性为 C），补 zip 特性→C/纯 Rust 逐项映射与 `zstd-rs`；zstd 许可核实为 BSD-3-Clause；liblzma 0.4.9 确认 C 绑定；新增 `rars`（Apache-2.0，可写但本项目不开放 RAR 写入）与 `rar`（MIT 仅提取）；J4 改为「RAR 非技术只能读，仍是产品决策」，J5 改为默认 C 边界仅 zstd + 可选 RAR；新增 lzma-rust2 0.26/0.27 并存注记；J1/§1.3/§3/§4/§5/§11 按 Bandizip 版本比较页补齐（标准版含广告、线程 16/64/32、Pro 功能分层）；§4/§10 按 7-Zip 下载页明确仅 Windows GUI；§4 按 BetterZip 官网补全 CLI/原地编辑/AES-256+密码库；§9 CPUI 拖放能力改按架构师调研（B 级）；§11 新增独立 RAR 许可风险与 S-10 相关缓解；证据表新增 E49–E59、更新 E35/E40/E41/E42/E53 并标注 2026-12-30 复抓 | 竞品分析员 A |
| v3.1 | 2026-12-30 | 回应评审员 v3 复审：§6.2(b)(c) 改为「字面义务 + 保守合规政策」口径（与设计 03 §2.2 一致）；BreeZip 改用 B 的 Store 快照（B 的 E21，B 级，A 未独立复现），删除版权年份推断（A-R3-P1-1/P2-1/P3-1）；新增 §14（E60–E63 Bandizip 官方帮助：多核压缩、并行解压、编码自动检测、帮助目录）；A-R3-P2-2 由 `review-notes.md` §7 完成 | 竞品分析员 A |
| v3.2（第二轮） | 2026-12-31 | 响应第二轮任务（团队 task-13，Timeline tree=e3ddd575585dcb72）：新增竞品 **HatchZip** 深度分析（独立文档 `hatchzip-analysis.md`），本表新增 §1.2 J8、§3.2/§4.1/§4.2 行、§7.1 更新节奏、§10 O6「解压前空间预算提示」、§11.1 三条风险（竞品/安全/合规）、§12 E64–E71；结论：v1（P0）不吸纳 in-place，v1.x 后段或 v2.0 以默认关闭 opt-in 低磁盘解压模式按门槛评估（详见 `hatchzip-analysis.md` §8） | 竞品分析员 A |

> 评审后的修订将记录于同目录 `REVISION.md`，并在此表追加行。

---

## 14. v3.1 补充证据与说明（2026-12-30，回应评审员 A-R3）

### 14.1 新增证据（A 级，2026-12-30 抓取）

| ID | 内容 | 链接 | 强度 | 用途 |
|---|---|---|---|---|
| E60 | Bandizip 官方帮助「如何使用多核压缩」（官方提供多核压缩） | <https://www.bandisoft.com/bandizip/help/multicorecompress/> | A（HTTP 200） | §2、§7、review-notes §7 |
| E61 | Bandizip 官方帮助「如何使用并行解压功能」（ZIP 并行解压，页面自述加速与适用限制） | <https://www.bandisoft.com/bandizip/help/parallel-extraction/> | A（HTTP 200） | §2、§7、review-notes §7 |
| E62 | Bandizip 官方帮助「如何解决无法自动检测代码页」：自动检测按 DOS 代码页估算，**不保证 100% 准确**，短文本或相近文本易出错；含 Windows 与 macOS 截图 | <https://www.bandisoft.com/bandizip/help/codepage-autodetect-problem/> | A（HTTP 200） | §2、§7、review-notes §7 |
| E63 | Bandizip 官方帮助目录（侧栏链接：快速拖放 fastdnd、智能解压 auto_dest、自动展开文件夹树、回收站删除、压缩被占用文件、安全备份、设置导出/导入、主题、多压缩包检测等；功能细节未逐页抓取） | <https://www.bandisoft.com/bandizip/help/> （经 E62 页面侧栏确认链接存在） | A（目录；细节 B 待抓） | §2、§7、review-notes §7 |

- **对竞品判断的影响**：Bandizip 的性能卖点（多核压缩、并行解压）与编码自动检测均有一手官方依据；这既支撑 A 对竞品"中文兼容/性能体验更强"的判断，也要求本项目的定位明确"性能对标 7-Zip 单线程、并行读写为 P1"以及"默认启发式编码检测 + 可切换"（详见 `review-notes.md` §7.1 A-D-P1-1、A-D-P1-3）。

### 14.2 对评审员 A-R3 意见的处理

| 编号 | 处理 | 落点 |
|---|---|---|
| A-R3-P1-1 | §6.2(b)(c) 改为「字面义务（原文仅针对 modified unRAR sources）+ 本项目保守合规政策（默认分发不引入任何 UnRAR 派生源码/目标码，opt-in 时随附许可文本并声明，待法务确认）」，删除"经派生工程再分发即触发声明义务"的断言；与设计 03 §2.2 同一口径 | §6.2 (b)(c) |
| A-R3-P2-1 | BreeZip 改用 B 取得的 Store 快照（B v2 证据 E21，B 级，A 未独立复现）：4.7/5、51,649 条、构建日期 2026-12-04、Premium $9.99/年 或 $19.99 买断、"No Ads" 列 Premium 权益；删除"官网版权 2020–2022 → 维护存疑"推断，并改述为"以 Store 为准（维护中）"；免费版广告标为推断（待验证） | §2、§5、§11、E24、本 §14.1 |
| A-R3-P2-2 | 对主设计 02–05 的交叉评审已追加：`review-notes.md` §7（0 P0、4 P1、8 P2，逐条含文件+章节+关闭条件） | `review-notes.md` §7 |
| A-R3-P3-1 | `review-notes.md` §6.2 措辞更正为「第一句有误、第二句正确；第三句"仅 bzip2-sys 后端"亦有误」 | `review-notes.md` §6.2 |

---

## 15. v3.2 第二轮补充：HatchZip（2026-12-31，团队 task-13）

- **新竞品**：HatchZip（`github.com/xevrion/hatchzip`，`hatchzip.dev`）——MIT OR Apache-2.0 + UnRAR 例外的开源「就地（in-place）解压器」：默认边解压边从归档尾部截断，磁盘峰值≈输出大小；0.2.0 起支持 `pack`（ZIP/7z/zst）、0.2.1 起支持 `convert`、`edit`（仅 ZIP，需整包副本空间）、`cleanup`、`watch`、Quick Look 与 Android 测试版；GUI 用 Slint ~1.19.1；10 周 17 个 release、4,297 stars、38 贡献者；2 个月 9 条安全公告（4 High）。
- **与 Tuckvyn v1 的关系（推断）**：v1 的暂存根 + 原子改名模型要求「归档 + 输出 + 余量」同时可用，空间语义与 HatchZip 不同；v1 明确不做消耗归档语义。**结论：v1（P0）不吸纳 in-place**；将「装得下吗」的空间预检做成低成本高价值 O6（需要=归档+输出+余量，不足不开始并给建议）；v1.x 后段或 v2.0 再作为默认关闭的 opt-in「低磁盘解压模式」评估，须满足 `hatchzip-analysis.md` §8 的 G1–G12 与 A1–A12 验收门槛（独立引擎、两步提交+读回+原子 journal、profile 绑定、restore、保守空间记账、格式/FS 白名单、先拒绝加密/链接/覆盖/跨盘/分卷/压缩 tar/solid）。
- **本节只写结论与索引**：功能矩阵、机制细节、安全公告逐条、对比表与建议全文见 `hatchzip-analysis.md`（E64–E82）。
