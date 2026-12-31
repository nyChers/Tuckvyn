# 修订记录（竞品分析员 A）

> 更名注（2026-12-31）：本文件为历史修订记录。原文产品工作代号 Kestrel 已于 2026-12-31 正式定名为 **Tuckvyn**，产品名与标识已统一替换，修订内容与日期不变。
分支：`docs/analysis-a`　范围：`docs/analysis-a/`　作者：竞品分析员 A

## v1 — 2026-12-29（独立交付）

- **交付物**：`docs/analysis-a/competitor-analysis.md`（同目录）。
- **范围**：执行摘要与「替代 Bandizip」可行性判断；12 个竞品（Bandizip、7-Zip、NanaZip、ZipLark、Ziplyn、WinRAR、PeaZip、BreeZip、WinZip、Keka、BetterZip、The Unarchiver/unar）+ CPUI 框架专项；功能矩阵；定价与商业模式；许可与合规风险；更新记录与用户评价（轶事标注）；Rust 压缩生态；机会点 5 条；风险清单与 12 项待验证；45 条证据链接表。
- **证据基线**：一手来源优先（官网、购买页、更新记录、GitHub README/License/Cargo.toml、GitHub API、RustSec）；访问日期 2026-12-29（Asia/Hong_Kong）。
- **独立性**：未读取 B 的草稿与架构师设计文档；Lead 转述的评审员抽查注记（m00162、m00191）以 B 级来源标注。
- **「unarak」消歧**：未检索到同名知名压缩工具，按 The Unarchiver 的命令行工具 `unar/lsar` 处理，并列入待验证。

## v2 — 2026-12-29（回应评审员 R1，task-9 先行轮）

- **触发**：评审员 v1-review（review/notes 分支 commit f3a7fc2，`review/v1-review.md`）：P0=0、P1=6、P2=10；Lead m00283 要求立即修订并逐条回应。
- **范围**：仅修改 `docs/analysis-a/competitor-analysis.md` 与本文件；未改源码、未动 B/架构师文档、未合入 dev/main。
- **证据补充（本人 2026-12-29 复抓，A 级）**：
  - `zip` Cargo.toml（9.10.1，MIT，MSRV 1.89，默认特性含 bzip2/zstd C 后端；E34）与 crates.io 9.10.1 元数据（2026-12-22 发布；E46）。
  - RustSec `zip` 包公告索引（9 条：2025-0168、2026-0367/0368/0369/0429/0545/0546/0547/0548；E35）。
  - `lzma-rust2` 0.27.0（2026-12-20，Apache-2.0，MSRV 1.85；E43）。
  - `sevenz-rust2` 0.30.0（2026-12-22，Apache-2.0，MSRV 1.93；repository 字段与 homepage 不一致；E39/E48）。
- **评审员回填（标注为 B 级或评审组核验）**：Bandizip 英文购买页 Pro US$30 / Enterprise US$20 与 "trial edition" 措辞；Ziplyn v1.1.1 日期 2026-12-26；unrar crate 0.5.8（2025-02-19）；Keka 未识别到许可文件；ZipLark 官网 0.6.0 与 GitHub v0.7.0 不一致。

### 评审意见逐条回应（v1-review R1）

| 编号 | 级别 | 意见摘要 | 处理 | 文档位置（v2） | 状态 |
|---|---|---|---|---|---|
| P1-1 | P1 | §7.3「核心不满集中在广告/付费墙」由 1 帖 + 27 评分外推，与 §7.2 自相矛盾，且被 J2/O1 当真实空位支柱 | **采纳**。删除外推结论，改为待验证假设 H1，并给验证方法（12–15 人深访、每源 ≥50 条分层语料双人编码、落地页/价格敏感度测试）；J2 降级为「A 事实 + 推断/待验证」，O1 标注「卖点有效性待验证，若不成立降级为信任基线」；§4 矩阵结论与 §5 推断同步弱化 | §1.2 J2、§4.2 矩阵结论、§5 推断、§7.3、§10 O1/O2 | 已修正 |
| P1-2 | P1 | §1.3「Ziplyn 10 天左右做出」因果不成立；"基于 CPUI 0.4" 仅为 README 自述（B）；J7 标 A 级不当；「唯一可核实」过强 | **采纳**。§1.3 改为事实性日期 + 三点限定（建库≠开工、复用 ziplark-core（ZipLark 2026-06-15 建库）、小版本≠从零自研），明确「只说明存在可运行产物 + 生态可组合，不构成工期证据」；J7 证据改为「A 元数据 + B Ziplyn 自述 + 推断」；§9.1 改「本轮检索到的生产样本」并补 CPUI crates.io 版本/下载（评审员回填，B） | §1.1、§1.2 J7、§1.3、§9.1 | 已修正 |
| P1-3 | P1 | `zip` 安全公告只引 0369，漏报其余 8 条；缺「禁用默认 extract + 应用层限额」缓解 | **采纳**。J6、§8.1 zip 行、§8.2-4、§11.1 技术安全行、§11.2 第 9 项、E35 全部更新：列全 9 条（含 0367/0368/0429/0545/0546/0547/0548/2025-0168 及 0369），写明多条针对 `ZipArchive::extract`/`ZipStreamReader::extract`，修复 ≥9.0.0；缓解补：**禁止默认调用 extract 落盘**、应用层安全写回器（不信任声明大小、流式计量与上限、临时文件+原子改名/回滚、路径规范化与包含校验、保留名/ADS 过滤、清 SUID/SGID/sticky）、锁 `zip >= 9.0.0`（建议 9.10.1）、CI cargo-audit/cargo-deny/OSV + fuzz/恶意样本回归。§11.2 第 9 项「最新版」「其余公告」两小项关闭 | §1.2 J6、§8.1、§8.2-4/6、§11.1、§11.2-9、§12 E35 | 已修正并关闭 |
| P1-4 | P1 | §8.2(4) 与 §11.1「不跟随符号链接」口径过宽，会误杀合法相对链接 | **采纳**。统一为：解压永不跟随链接写到目标目录外；仅允许相对且解析后位于目标目录内的链接，绝对/越界/链式逃逸拒绝并在结果报告列出；清除 SUID/SGID/sticky；注明具体策略由设计冻结 | §8.2-4、§11.1 技术安全行、§1.5 #3 | 已修正 |
| P1-5 | P1 | §1.1、§1.3「80% 日常场景」无来源、不可验收 | **采纳**。删除百分比表述；新增 **§1.5 MVP 操作验收清单**（10 项操作，逐项标注对等/降级/不做 + 可测试判据），§1.1/§1.3/§11.3 引用该清单作替代判据 | §1.1、§1.3、§1.5、§11.3 | 已修正 |
| P1-6 | P1 | §6.2-1 的 UnRAR 义务只覆盖 `unrar` crate，未覆盖经 7-Zip/NanaZip/ZipLark/Ziplyn 等的间接/派生路径 | **采纳**。§6.2 重写：引 UnRAR restriction 原文（"…Distribution of modified unRAR sources…"），分 (a) 直接 `unrar` crate/unrar-sys、(b) 间接/派生路径（7-Zip/NanaZip/ZipLark/Ziplyn 的源码或产物再分发同样触发，派生工程 MIT/LGPL 声明不豁免）、(c) 本项目义务与不做 RAR 创建不落入禁止面、外部 `unrar` 可执行文件路径另议（待法务）、(d) "modified unRAR sources" 对未修改源码分发的口径未取得官方解释，按最稳妥口径并待法务确认；§11.1 许可行同步补 SBOM 直接+间接检查 | §6.2、§11.1 许可行、§11.2-5 | 已修正 |
| P2-1 | P2 | J2「7-Zip/NanaZip 无预览」与「界面老旧」缺官方依据 | **采纳**。改为「本轮未取得包内原生预览/修复/编辑的官方说明（不见官方说明≠不支持）」；"界面老旧"改为评审组观察/推断，并纳入待验证假设；§4.2 7-Zip/NanaZip 行同步由 ✗/未见 改为「本轮未取得官方说明」 | §1.2 J2、§4.2、§10 O2 | 已修正 |
| P2-2 | P2 | sevenz-rust2 的 crates.io repository 与 homepage 指向不同仓库 | **采纳**。§8.1 行与 §11.1 维护行、E39/E48 标注：crates.io repository=hasenbanck/sevenz-rust、homepage=hasenbanck/sevenz-rust2，引用/审计以发布元数据与仓库实际 LICENSE 复核 | §8.1、§8.2-2、§11.1 维护行、§12 E39/E48 | 已修正 |
| P2-3 | P2 | 回填并关闭可核实的待验证项（zip 9.10.1、公告清单、lzma-rust2 许可等） | **采纳**。本人复抓并升级为 A：zip 9.10.1（2026-12-22，E46）、9 条公告（E35）、lzma-rust2 0.27.0 Apache-2.0（E43）、sevenz-rust2 0.30.0（E48）；unrar 0.5.8、Ziplyn v1.1.1 日期等为评审组核验（B）并标注。§11.2 第 9 项用 ✅ 标出已关闭项，§8.2-6 同步 | §8.1、§8.2-6、§11.2、§12 E43/E46/E48 | 已关闭（可复抓项） |
| P2-4 | P2 | 「C 绑定集中在三处」与 zip 默认特性含 bzip2/zstd（C 后端）矛盾 | **采纳**。§8.1 zip 行与 §8.2-1/3 重写：zip 默认特性 `aes-crypto, bzip2, deflate64, deflate, lzma, ppmd, time, zstd, xz`，其中 bzip2/zstd 默认指向 C 后端；纯 Rust 默认需 `default-features = false` + 显式纯 Rust 特性；按特性逐项列 C/C++ 引入情况（RAR/C++、BZIP2 C、Zstd C 或 rust-backend、XZ/LZMA 纯 Rust、DEFLATE zlib-rs 纯 Rust、AES/PPMd/zopfli/deflate64 纯 Rust），并标出待验证项（bzip2 默认后端、zstd rust-backend 成熟度、sevenz-rust2 默认 bzip2 后端）；新增风险行「默认特性把 C/C++ 依赖带入纯 Rust 构建」 | §8.1、§8.2-1/3/6、§11.1 技术行 | 已修正 |
| P2-5 | P2 | Keka 措辞「GitHub 仓库许可未声明」不准确 | **采纳**。统一改为「GitHub 未识别到许可文件（API license=null）；具体许可条款本轮未取得 → 不得称开源、不可复用其代码/图标，以仓库 LICENSE 实测为准」 | §3.2、§4.1、§6.1-9、§11.2-3 | 已修正 |
| P2-6 | P2 | 价格/广告措辞须区分中英文页面口径 | **采纳**。§5 Bandizip 行拆为中文购买页（¥199/¥350.40/¥438）与英文页（评审组核验 US$30 / Enterprise US$20）；广告措辞分列「购买页（中：试用版 / 英：trial edition）」「更新日志 v7.22 Standard Edition」与英文 license-policy 原文；J1、§4.2、§6.1-1、E02–E04 同步标注页面与等级；不再写「免费版一律含广告」，只写官方购买页把移除广告列为付费点 + v7.22 记录 | §1.2 J1、§4.2、§5、§6.1-1、§12 E02–E04 | 已修正 |
| P2-7 | P2 | Bandizip license-policy 可引原文，升级证据 | **采纳**。§1.2 J1、§1.3、§5、§6.1-1、E04 直接引用英文原文「…may be used anywhere including home and business, for both commercial and noncommercial purposes. This eligibility goes equally for Standard Edition.」；§11.2-5 关闭「Standard 可商用」小项 | §1.2 J1、§1.3、§5、§6.1-1、§11.2-5、§12 E04 | 已修正并关闭 |
| P2-8 | P2 | 元数据快照需统一口径并标注抓取时间 | **采纳**。§12 表头统一说明「访问日期 2026-12-29；A=本人抓取、B=评审员核验回填」；§8.1 每行注明来源（crates.io API / master Cargo.toml）与版本日期；§2 抓取失败与独立性说明更新 | §2、§8.1、§12 表头 | 已修正 |
| P2-9 | P2 | 缺「不达标项/迁移阻塞清单」 | **采纳**。新增 **§11.3 迁移阻塞清单**（默认程序与文件关联、右键菜单习惯、密码本迁移、历史归档格式兼容、修复/密码恢复/杀毒缺失、品牌信任与分发渠道、假设 H1 未验证），每项给说明、证据强度、缓解/验收建议 | §11.3 | 已新增 |
| P2-10 | P2 | 「唯一可核实的生产样本」与「11 天新项目」并列需一致化 | **采纳**。与 P1-2 一并处理：§1.2 J7、§1.3、§9.1、§9.2 统一为「本轮检索到的生产使用者；Ziplyn 基于 ziplark-core + CPUI 0.4 为其 README 自述（B 级）；仓库 2026-11-28 创建至今约 1 个月」，删除「唯一可核实」「10 天左右做出」等表述 | §1.1、§1.2 J7、§1.3、§9.1 | 已修正 |

### 评审意见中「不采纳」项

无。R1 的 6 项 P1 与 10 项 P2 全部采纳；其中对「免费版含广告」的表述按评审员建议收窄为页面口径分列（中文购买页「试用版」、英文 "trial edition"、v7.22「Standard Edition」三者并列陈述，不作普遍化推断）。

### 仍未关闭的待验证项（与正文 §11.2 一致）

- WinRAR 价格/试用/EULA 与部分功能官方原文；WinZip 订阅具体数字与套件清单；Keka MAS 售价与许可实测；BreeZip 版本/更新/商店信息；Bandizip CLI/包内编辑/文本预览免费边界、Mac 版、EULA 全文；NanaZip CLI/修复/ZS 精确格式清单/文件管理器；ZipLark 版本差异说明、预览、发布节奏；Ziplyn 安装包实测与性能复现；`zstd` rust-backend 成熟度与许可、`bzip2` 默认后端、`tar` crate 许可、`sevenz-rust2` 7z 互通与性能、`unrar-sys` 许可文本；CPUI i18n/无障碍/拖放/高 DPI/公证/路线；用户评价的更多带链接样本与 H1 验证数据；unar 许可与格式清单、「unarak」消歧。

## v3 — 2026-12-30（回应复审 N1）

- **触发**：评审员复审 A v2（`review/r1-re-review-a.md` @ 8e0110f）：P1-1..P1-6、P2-1..P2-10 全部关闭，通过；遗留 N1（RustSec 修复口径）；评审员信息项称 zip `bzip2` 后端全为 C（有误，见下）。
- **修订**：`competitor-analysis.md` — RustSec 修复口径改为「2026 年除 0548（>=9.0.5）外为 >=9.0.0；2025-0168 为 >=2.3.0；安全下限 >=9.0.5，锁 9.10.1」；0548 为 **opt-in** 头一致性校验（`enforce_header_consistency(true)`）；0545 影响 AES-1/2 **读取**（HMAC 仅在声明压缩大小到达后校验）；bzip2 0.6.1 默认 **`libbz2-rs-sys` 纯 Rust**（`bzip2-sys` 可选 C），zip `bzip2` 特性=纯 Rust、`bzip2-rs` 特性=C、`zstd`=C、`zstd-rs`=纯 Rust 后端待验证；zstd 0.14.6 许可 **BSD-3-Clause**；`liblzma` 0.4.9 为 C 绑定（描述与 features）；新增 `rars` 0.13.6（Apache-2.0，**默认含 `write`**，仅读须 `default-features=false`）与 `rar` 0.6.2（MIT，仅提取）；lzma-rust2 0.26（zip `^0.26`）与 0.27 并存注记；J4 改为「RAR 非技术只能读，仍是产品决策」；J5 默认 C 边界仅 zstd；按 Bandizip 版本比较页补：标准版免费可商用、含广告（去广告为 Pro/企业权益）、线程 16/64/32、Pro 有密码管理器/密码恢复、企业版离线注册、中文页 Pro ¥199/企业 ¥133 每台（B 已回填英文页 $30/$20）；7-Zip 仅 Windows GUI（Linux/macOS 仅 console）；BetterZip 官网补全 CLI、包内原地编辑、AES-256+密码库、30 天试用、$35 买断；`review-notes.md` §6.2 记 bzip2 后端映射与对复审信息项的更正；新增 E49–E59，更新 E35/E40/E41/E42/E53。
- **本轮未改**：B 的分析与架构师设计文档（只在 `review-notes.md` 提意见）。

## v3.1 — 2026-12-30（回应评审员 v3 复审 + 主设计交叉评审）

- **触发**：评审员复审 A v3（`review/r1-re-review-a.md` §6 @ 9ac6462）：核心事实通过、N1 关闭；合入前须改 A-R3-P1-1；另 A-R3-P2-1/P2-2/P3-1。
- **修订**：
  - **A-R3-P1-1（P1）**：`competitor-analysis.md` §6.2(b)(c) 从「凡再分发 UnRAR 派生源码/目标码即触发文档与源码头声明义务」改为「字面义务仅针对 **modified unRAR sources**（原文）；未修改源码/目标码分发口径未获 RARLAB 官方解释；本项目采用**保守合规政策**：默认分发不引入任何 UnRAR 派生源码/目标码，opt-in 时随附 UnRAR 许可文本并在文档/源码注释声明，待法务确认」——与架构师 `docs/design/03-security-and-formats.md` §2.2 同一口径。
  - **A-R3-P2-1**：BreeZip 改用 B 的 Store 快照（B v2 证据 E21，**B 级，A 未独立复现**）：4.7/5、51,649 条、构建日期 2026-12-04、Premium $9.99/年 或 $19.99 买断、"No Ads" 列 Premium 权益；删除「版权 2020–2022 → 维护存疑」推断，改为「以 Store 为准（维护中）」；免费版广告标为推断（待验证）；更新 §2、§5、§11、E24 并新增 §14。
  - **A-R3-P2-2**：`review-notes.md` §7 追加对主设计 v1（`docs/design` @ 74172a0）的交叉评审：0 P0、4 P1、8 P2，覆盖格式策略、许可边界、性能目标与基准方法、安全解压、GUI 选型与退路触发、验收可测性、MVP 范围；每条含文件+章节+关闭条件+证据。
  - **A-R3-P3-1**：`review-notes.md` §6.2 措辞更正为「第一句（bzip2/default=C）有误；第二句（bzip2-rs=C）正确；第三句（bzip2 0.6.1 仅 bzip2-sys 后端）有误」。
  - 新增 E60–E63（Bandizip 官方帮助：多核压缩、并行解压、编码自动检测、帮助目录；A 级，2026-12-30 抓取）；§13 增 v3.1 行；`review-notes.md` §2.3 指向 §7、§6.4 状态更新。
- **对 v3 待验证项的关闭**：bzip2 默认纯 Rust、zstd 许可 BSD-3-Clause、liblzma 为 C 绑定、rars/rar 许可与默认特性、tar crate 许可已核实；新关闭 BreeZip 评分/构建日期/Premium 定价与广告线索（B 级）。

## v3.2 — 2026-12-31（第二轮研究：HatchZip 深度分析，团队 task-13 / Timeline tree-e3ddd575585dcb72）

- **触发**：Lead 第二轮任务（团队 task-13「HatchZip（github.com/xevrion/hatchzip、hatchzip.dev）深度分析」）。分支 `docs/analysis-a` 从 dev 拉出，工作树 `D:\Code\ZIP\.worktrees\analysis-a`，先 `git merge main --no-edit` 并入第一轮定稿（已是最新，基线 `b3d740b`）。
- **新增文件**：`hatchzip-analysis.md`（约 13 节：摘要 T1–T7、产品概览/元数据/规模、功能矩阵、技术机制、许可与安全、更新节奏/路线图、与 Tuckvyn v1 对比、机会点 O6–O9、§8 低磁盘/原地解压模式建议 G1–G12 与验收门槛 A1–A12、§9 对架构师意见、风险 R1–R10、证据 E64–E82、未验证 U1–U10、修订记录）。
- **修订 `competitor-analysis.md`（v3.2）**：§1.2 新增 J8；§3.2/§4.1/§4.2 新增 HatchZip 行；§7.1 新增更新节奏；§10 新增 O6「解压前空间预算提示」并调整优先序；§11.1 新增三条风险（竞品/定位、安全/设计、合规）；§12 新增 E64–E71（摘要）；§13 增 v3.2 行；新增 §15 索引节（细节见 `hatchzip-analysis.md`）。未改源码、未改 B 或架构师文档。
- **核心结论**：① 核实许可为 **MIT OR Apache-2.0 + `LICENSE-UNRAR` 1,976B**（GitHub API 仅识别 Apache-2.0），`vendor/unrar-ng-sys`（C++）+ zstd C 库 → 不是纯 Rust；② 平台 Win 10/11 x64（未签名）、macOS（签名+公证）、Linux；Android 0.2.1 测试版；GUI 框架 **Slint ~1.19.1**；③ 仅解压器的说法只在 0.1.x 成立：0.2.0 起有 `pack`（ZIP/7z/zst、AES-256 可选），0.2.1 起有 `convert`/`edit`（仅 ZIP，需整包副本空间）；无分卷写入、无 RAR/7z 编辑、无 MCP；④ in-place 机制：tail-first per 格式 unit、边解压边 `ftruncate`/`SetEndOfFile`、saved tail `.hatchzip-tail`、journal `<archive>.hatchzip`（版本 3–20）、`.hatchzip-folders`/`.hatchzip-part`/`.hatchzip-replaced`、profile 绑定、崩溃恢复+`restore` 重封+`--salvage`；加密包不可就地、solid RAR 仅 keep；⑤ 磁盘空间语义：峰值≈输出+最大 unit+余量（作者自测含归档 2.37–2.44GB 解出 2.31GB；ZIP 13.3s vs bsdtar 7.3s 更慢，紧盘场景仍需保守记账，多次记账短 3.2KB–38MB）；⑥ 2 个月 9 条已发布安全公告（4 High），集中于 sidecar/journal 信任、链接逃逸、折叠名、截断覆盖，均在 v0.1.3–v0.1.11 修复，首响 7 天，有 fuzz/CodeQL/cargo-deny/Dependabot/Scorecard；⑦ 建议：**v1（P0）不吸纳 in-place**；v1 先做 O6 空间预算预检；v1.x 后段或 v2.0 按 §8 门槛作为默认关闭的 opt-in「低磁盘解压模式」评估，不达标永久不做。
- **未验证项**：benchmark 数字未复现（B 级）；Windows 未签名 SmartScreen、macOS 公证、Linux 包与 Android 测试版未安装实测；9 条 GHSA 详情页正文未逐条全文抓取（依据仓库 `security-triage.md` 汇总表）；`docs/benchmarks.md` 与 `docs/assurance-case.md` 自述性质；hashing 算法（GitHub API 未返回）未核；完整 `docs/formats.md` 逐格式细节未逐段引用；R1–R10 细节见 `hatchzip-analysis.md` §11。
- **任务**：team task-13，完成后按流程 complete 并向 Lead 报告 commit、关键发现与未验证项；分支不自行合入 dev/main（由评审员合入）。

## v3.3 — 2026-12-31（回应评审员 R2：A-R2-01 / A-R2-02 + 设计确认回执）

- **触发**：评审员 R2 首轮独立评审 @ `8762e40`（`review/r2-review.md`，review/notes 分支）：HatchZip 事实、许可、6/9 公告关联通过；要求修 **1 P1 + 1 P2** 并给出设计确认回执。仅改 `docs/analysis-a/`，未动源码/设计/B 文档。
- **A-R2-01（P1，安全协议）**：`hatchzip-analysis.md` G5 原把 fsync 上层目录写在 rename 前（顺序错误），A1 kill 点缺 fsync 目录；**修订**：G5/A1 改为与设计 `03-security-and-formats.md` §3.11 / `07-feature-plan.md` §3.6（@`55b0ffc`）同序九步「①写 part ②fsync file ③回读校验 ④rename ⑤fsync 上层目录 ⑥原子写 journal ⑦fsync journal ⑧truncate 到批起点 ⑨fsync 归档」；粒度统一为 unit 级 claim、批次安全点截断到批起点且不越过最后已 claim unit；A1 补 kill 点「rename 后、fsync 目录前/后」「journal 写一半」「fsync journal 后、truncate 前/后」；新增 **A1b** 与 **§8.4.1** 崩溃恢复用例（D-R2-01 窗口：按 `run_id`/计划清单+CRC 读回校验后补记 committed 并继续；**绝不覆盖或静默丢弃已校验输出**；不符者不动、转 recover 三选一：继续 / restore 为普通归档 / 放弃并保留剩余归档，不静默删数据）。
- **A-R2-02（P2，阈值口径）**：`hatchzip-analysis.md` A4 原「峰值误差 ≤5%」与设计「峰值预测 ≥ 实测（不低估），过报率 ≤ 约定阈值（初值 10%，以 S-14 为准）」不一致；**修订**：A4 改为「峰值预测 ≥ 实测（不出现负余量/不低估），过报率阈值由 S-14 标定（设计初值 10%，以 S-14 实测为准）」。
- **设计确认回执（新增 §8.6）**：逐条核对 G1–G12 + A1–A12 + 版本/终局闸门 + recover 三选一（对照 `@55b0ffc` 的 03 §3.11 / 07 §3.6）。结论：✅ 一致 = 版本闸门、G1、G2、G4（设计更严）、G5（已修订）、G6、G7（已修订）、G9、G10、G11、A1（待 D-R2-01 恢复规则）、A2、A3、A4、A6、A7、A8、A12；⚠️ 基本/部分一致（设计侧待补细节，建议 S-14/UI 补）= G3（D-R2-01 窗口恢复规则待定稿；若采纳补记 committed 则一致，若丢弃重做则不一致）、G8（「保留归档按钮直达普通解压」与首屏预检展示 03/07 未见明文）、A5（取消 ≤1s、part 清理或可识别、残留状态可清理不误删用户文件未明文）、A9（同 G12）、A10（与普通解压并发同归档/输出、句柄相对 no-follow 未单列）、A11（check <1s 未明文）；❌ 不一致 = **G12**（设计白名单含 XFS/ZFS 但 A9/S-14 实测矩阵仅 NTFS/APFS/ext4/btrfs 如可达，建议 XFS/ZFS 改「待 S-14 实测后开放」或删；FAT32/exFAT 拒绝理由仅「无 hole-punch 语义」不足，应改为分配单元/元数据/崩溃一致性未验证）。需设计侧修订/补齐：**D-R2-01**、**D-R2-08**（XFS/ZFS、FAT32/exFAT 理由）、S-14 kill-point 矩阵、G8/A5/A10/A11 细节（建议项）。
- **其他**：`hatchzip-analysis.md` §8.1/§9 加注设计落点（v1.1 仅实验性 PoC `lowspace-poc`、默认构建不含、入口隐藏，正式 GA 最早 v2.0；A 接受该口径，避免与「v1.x 后段或 v2.0」表面冲突）；A9 补 XFS/ZFS 与 FAT32/exFAT 口径；§13 增 v1.1 行。本文件新增 v3.3 条。
- **边界**：仅 `docs/analysis-a/hatchzip-analysis.md` 与 `docs/analysis-a/REVISION.md`；未改 `competitor-analysis.md`（本轮无新增竞品事实/编号）；分支不自行合入 dev/main（由评审员合入）。

## 交叉评审输出

- **对 B 的分析**：`review-notes.md` §1（B v1：3 项 P1 事实错误 + 10 项 P2 建议）；§6.2 记录 bzip2 后端证据更正（B 已在 v2 采用纯 Rust 口径）。
- **对架构师设计**：`review-notes.md` §2（对 tech-research v1 的 6 项 P1 + 6 项 P2）与 **§7（对主设计 v1 @ 74172a0：0 P0、4 P1、8 P2）**；REVISION/analysis-review 显示架构师已采纳 A v3 的 bzip2、rars、liblzma、Bandizip 证据四项（D-P1-1、D-P2-12 等）。
- **对评审意见的回应与修订**：v1 → `review/v1-review.md`（见 v2 逐条回应表）；v2 → `review/r1-re-review-a.md`（N1 于 v3 关闭）；v3 → 同文件 §6（A-R3-P1-1/P2-1/P3-1 于 v3.1 处理，P2-2 由 §7 完成）。
- **任务**：task-1（v1 独立交付，completed）；task-5（交叉评审，本文件 v3.1 提交后 complete）。分支不自行合入 dev/main。
