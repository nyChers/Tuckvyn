# 交叉评审意见（分析员 B → 分析员 A v2/v3、架构师设计 v1 草稿）

- 评审人：竞品分析员 B（`docs/analysis-b` 分支，worktree `D:\Code\ZIP\.worktrees\analysis-b`）
- 日期：2026-12-30（Asia/Hong_Kong）　评审对象快照：
  - 分析员 A：提交 `f51d374`（v2）＋当前工作区未提交的 v3 草稿（`docs/analysis-a/competitor-analysis.md`，2026-12-30 09:43 读取）
  - 架构师/设计：`docs/design` 分支 5e3cb09（tech-research v1.0）、3908823（design 索引）、1d9d5a1（00-prd、01-mvp）；工作区未提交的 `02-architecture.md`、`03-security-and-formats.md` 草稿与 `tech-research.md` v1.1 改动（2026-12-30 09:42 读取）
- 评审方法：独立复核（直接访问 crates.io API、GitHub API、Microsoft Store 页面），与 B v2 证据表对齐；本文件只作评审意见，不改 A 或设计文档。
- 证据强度：**强** = 官方/API 一手数据本轮直接抓取；**中** = 单一来源官方自述或未复现；**弱** = 推断/单一轶事。

---

## 1. 对分析员 A 的复审意见

### 1.1 已确认消解 / 认可（无需再改）

| 项 | 状态 | B 的核验 |
|---|---|---|
| R1 P1-1…P1-6、A 的 P2-1…P2-10；B v1 对 A 的 B-P1-1/-2/-4/-6、B-P2-1/-2/-3 | 已消解 | 复核 v2 提交 `f51d374` 与 v3 草稿：删除无来源「80% 场景」并改为 §1.5 操作验收清单；Ziplyn 8 天/10 天样本已限定为「存在可运行产物」，不作工期证据；`zip` 默认特性改为「仅 zstd 为 C」；BreeZip 等仍标待验证；Keka 不再称开源；Bandizip Pro ¥199/¥133、US$30 分列、永久许可与广告文案直引 |
| 证据锚定 | 认可 | A v3 每条关键结论标注证据编号、抓取日期与强弱；与 B 独立证据在 zip RustSec 9 条、Bandizip 购买页/许可政策、ZipLark v0.7.0 vs 官网 0.6.0 等处一致 |
| 判断口径 | 认可 | A J1–J6 的 B 级自述与未复现性能已明确限定，未把 Ziplyn/ZipLark 自述性能当作事实 |

### 1.2 仍建议修改或补充（按优先级，v3 工作区快照可见）

| ID | 优先级 | 位置（A v3 草稿） | 问题 | 证据 | 建议 |
|---|---|---|---|---|---|
| B-R2-1 | **P1（自相矛盾，必须改完）** | §1.3 J5 已正确写「bzip2 自 0.6 默认纯 Rust（libbz2-rs-sys）」「zip 默认特性仅 zstd 指向 C」；但 §8.1 `zip` 表行仍写「bzip2 启用 bzip2/default、zstd 启用 zstd crate 默认（两者…指向 bzip2-sys/zstd-sys C 后端…待验证）」；`bzip2` 表行仍写「通过 bzip2-sys → C libbz2；是否有纯 Rust 默认后端待验证」、仓库链接 `rust-lang/bzip2-rs`；§8.2-1/-3 仍写「默认含 bzip2 与 zstd，两者默认指向 C 后端」「BZIP2：zip 的 bzip2 特性默认 C（bzip2-sys）…首选可选 C 后端」 | 同一文档前后矛盾。crates.io API（2026-12-30 抓取，E39/E43）：`zip` 9.10.1 features `bzip2 = ["dep:bzip2","bzip2/default"]`、`bzip2-rs = ["dep:bzip2","bzip2/bzip2-sys"]`、`zstd = ["dep:zstd"]`、`zstd-rs = ["zstd","zstd/rust-backend"]`；`bzip2` 0.6.1 `default = ["dep:libbz2-rs-sys"]`，`libbz2-rs-sys` 0.2.8 纯 Rust、许可 `bzip2-1.0.6`；`zstd` 0.14.6 默认 `zstd-sys`（C） | 统一为：**ZIP 主路径默认仅 zstd 为 C；bzip2 默认已是纯 Rust，`bzip2-rs` 特性名才走 C；sevenz-rust2 默认 `bzip2` 经 `bzip2` crate → 纯 Rust（已由 crates.io API 特性核对，可关闭「待验证」）；`tar` crate 许可已核（0.4.47，MIT OR Apache-2.0，E44）**。同步修正 §8.1 两行、§8.2-1/-3、§11.2 #9，以及任何「bzip2 作为可选 C 后端」的表述；§7 风险表对应行同步 |
| B-R2-2 | **P1（可用一手证据关闭待验证项）** | §3.2 BreeZip 行：「免费（freeware）；是否有内购/广告待验证」；§4.1 BreeZip 行「内部信息不明」；§5「官网版权 2020–2022、维护活跃度存疑」；§7.2 仅官网自述；§11.2 #4 仍列版本/更新/Store 评分/内购/广告待验证 | 漏掉最强一手来源：Microsoft Store 商品页内嵌 JSON-LD（美国 en-US 页，本轮 2026-12-29 与 2026-12-30 两次抓取一致，E21） | **强**：评分 **4.7/5（51,649 条）**；页面元数据构建日期 **2026-12-04**；免费 + 应用内购买 **Premium**（含「Repair Corrupted Archive」「Preview Photos」「Manage Archive Passwords」「Compress Videos & Images」「Office Editor」「Free Up Space」「**No Ads**」「up to 10 devices」），**US$9.99/年 订阅 或 US$19.99 买断**；描述含创建归档、密码保护归档、RAR 转 ZIP、解压 RAR/ZIP/7z/ISO/BZIP2/GZIP/TAR/XZ | 改写 BreeZip：Windows（Store 分发，另有官网 breezip.com）闭源、免费 + 付费 Premium（$9.99/年 或 $19.99 买断）；评分 4.7/51,649；构建 2026-12-04（维护活跃的一手线索；因商店页构建日期不等于版本发布记录，仍注明「版本更新记录未取得」）；Premium 列「No Ads」→ 推断免费版含广告/提示（标推断）；§11.2 #4 仅保留「版本号与逐版本更新日志、区域定价/促销差异」待验证 |
| B-R2-3 | **P1（法律表述精度）** | §6.2 (b)：把「经 7-Zip、NanaZip、ZipLark、Ziplyn 等派生工程的源码/二进制再分发……同样触发上述文档与源码头声明义务」写成既成义务；而 (d) 又承认原文只针对 “modified unRAR sources” | 7-Zip License 原文（E07）：「Distribution of modified unRAR sources in separate form or as a part of other software is permitted, provided that it is clearly stated in the documentation and source comments that the code may not be used to develop a RAR (WinRAR) compatible archiver.」字面义务对象是 **modified unRAR sources 的分发**；对仅分发二进制（含派生二进制）或未修改源码的义务范围，本轮未见 RARLAB 官方解释 | 建议改为两段：① 事实：字面义务如上；② 保守策略（推断/最坏情况假设，待法务）：为避免不确定性，默认分发不包含任何 UnRAR 派生源码/目标码。不要用「同样触发」这种确定性措辞；「产品上默认不引入 UnRAR 派生件」的结论不变 |
| B-R2-4 | P2（待验证项过度断言） | §8.1 `xz2`/`liblzma` 行：「`liblzma` 并非纯 Rust 重写（本轮检索结论，需以 crate 源码复核，待验证）」 | 该断言的依据未给出；`liblzma` 0.4.9 的 crates.io 描述为「A Rust implementation of liblzma」（详见 B §6.3）；两方说法均不能仅凭 crates.io 描述成立 | 改为：「`xz2` 0.1.7 为 liblzma C 绑定（README 自述）；`liblzma` 0.4.9 自述为 Rust 实现但未核对依赖树/构建脚本，是否含 C 待复核（E35/E52）；本产品 XZ/LZMA 主路径建议 `lzma-rust2` 0.27.0（Apache-2.0，纯 Rust，E43），不依赖上述两 crate」 |
| B-R2-5 | P2（未核对来源） | §4.2 WinZip 行：「网页有『WinZip Ad Remover』组件（推断其含广告体验）」；A 未给出该组件的一手链接 | 本轮未在 WinZip 定价页/首页直接见到该组件名称（可能来自帮助页/搜索摘要） | 补链接与抓取日期，或删除并只保留「定价页按年计费、有免费试用」；WinZip 价格数值仍缺 → 继续标待验证 |
| B-R2-6 | P2（复核覆盖范围） | §1.1 及 §11.1 称 WinZip/WinRAR 价格、Keka App Store 价格无法取得 | 结论可接受，但要提醒：WinRAR 官方购买页本轮仅 `rarlab.com` 的 EULA/下载页可达，商店页为 JS；Keka 的 App Store 价格随地区浮动 | 保持待验证；不要引用任何未经确认的金额。若需要「定价区间」叙事，用 Bandizip/BreeZip 两个已核数值即可 |
| B-R2-7 | P3（表述统一） | §5.1：CPUI「3,055 stars / 183 forks / 284 commits（API 数）或 README 徽标口径」 | 「或」不必要：API 快照即可 | 固定为「GitHub API 快照（2026-12-29）：3,055★ / 183 fork / 284 commit；README 徽标不采用」；这是顺带提示，非阻塞 |
| B-R2-8 | P3（表述） | §4.1 ZipLark 行「RAR 解压依赖官方 libunrar（受 UnRAR 许可约束）」 | 官方 README 用词是官方 UnRAR（C++）库；「libunrar」与「官方 UnRAR」是同一套源码的不同称呼，但为避免与 RARLAB 的 `unrar` 库/CLI 混淆，最好按 README 原词 | 写「RAR 解压走官方 UnRAR C++ 库（README 自述），受 UnRAR 许可约束（推断，随附许可条款待核）」；与 B-R2-3 的措辞一致 |
| B-R2-9 | P3（新增证据可引用） | A §3 说 ZipLark 官网标 0.6.0（已正确注明不一致）；A 未引用官网的具体功能列 | 评审员提供的 ZipLark 官网页面（ziplark.com，2026-12-29 抓取）显示 0.6.0、4 个版本、36★、「7z→仅解压 ZIP→仅解压 add/mv/rm」与 GitHub v0.7.0 README 不一致 | 可补一句「官网 0.6.0 功能列表落后于 GitHub README（官网称 7z 仅解压、ZIP 仅解压、无 add/mv/rm 描述），再次说明该项目文档同步不足」——证据强度：中（评审员抓取转述 + 本人 2026-12-30 尝试直抓 ziplark.com 返回 404，E37） |

### 1.3 对 A 的总体结论

**A v2 已通过评审员复审；A v3 草稿方向正确、证据体系完善。** 合入 `dev` 前必须完成 B-R2-1（同一文档内 bzip2 纯 Rust/C 两种说法并存，属事实性自相矛盾）、B-R2-2（BreeZip 一手商店证据可关闭至少 4 项待验证）、B-R2-3（UnRAR 间接义务的确定性措辞改为保守假设）。其余为表述精度与来源补全，可与上述一并处理。未关闭的外部依赖仍为：WinZip/WinRAR 价格、Keka 许可与 App Store 价格、rars 成熟度（S-10）、zstd `rust-backend` 成熟度（S-8）、H1 用户调研。

---

## 2. 对架构师/设计 v1（含未提交草稿）的评审

> 说明：`02-architecture.md`、`03-security-and-formats.md` 为工作区未提交草稿，`tech-research.md` 的 v1.1 修正也未提交；以下意见针对 2026-12-30 09:42 读取的快照。若设计已改，请以本表逐项核销。

### 2.1 事实性错误（必须修正，P1）

| ID | 位置（文件:行） | 问题 | 证据 | 建议 |
|---|---|---|---|---|
| D-B-P1-1 | `00-prd.md:94`（H7「默认构建链接 C 后端（zstd/bzip2）」）；`01-mvp.md:45`（「C 后端 zstd/bzip2 允许」）、`:84`（「纯 Rust 档无 bzip2（写/读均降级）；pure-rust 档不承诺 bz2」）；`02-architecture.md:14`（「少量 C（zstd/bzip2）」）、`:60`、`:61`、`:67`（表与注「默认含 zstd/bzip2 C 后端」）；`03-security-and-formats.md` §1 `zip` 行「bzip2（默认走 C bzip2-sys）；pure-rust 档不支持」、TAR 行「bzip2(C)」、§1.1「C 后端（标准构建）：zstd-sys、bzip2-sys」、§5.1「无 C zstd/bzip2」 | 仍把 bzip2 当 C 依赖并作为 pure-rust 档降级项，与 `tech-research.md` v1.1 已核实的结论冲突 | **强**（2026-12-30 crates.io API，B 证据 E39/E43/E52）：`bzip2` 0.6.1 `default = ["dep:libbz2-rs-sys"]`（纯 Rust，许可 bzip2-1.0.6）；`zip` 9.10.1 `bzip2` 特性 → `bzip2/default` → 纯 Rust；`bzip2-rs` 特性 → `bzip2/bzip2-sys`（C）；`zstd` 0.14.6 默认 → `zstd-sys`（C）；`zstd-rs` 特性 → `zstd/rust-backend`；`sevenz-rust2` 0.30.0 默认 `bzip2` 经 `bzip2` crate → 纯 Rust | 全局改口径：**标准构建 C 后端仅 zstd（+ opt-in 的 unrar/7z C++）；bzip2 在标准构建与 pure-rust 档均为纯 Rust**；pure-rust 档不再降级 bz2（bz2 单流/tar.bz2 读写可保留；`zip` bzip2 支持保留）；H7、AC-P-04、§11 风险表、能力矩阵同步；`03` §1.1 zstd-sys 许可元数据补全为 `BSD-3-Clause AND BSD-2-Clause`（crates.io 字段） |
| D-B-P1-2 | `tech-research.md` 内部自相矛盾：§2.1（line 140）与 §2.2（line 158）已按 v1.1 写「bzip2 默认纯 Rust」，但 §5 依赖表（line 251「bzip2（C）」）、§6.5（line 270「crates.io bzip2 0.6.1 feature 仅 bzip2-sys/default/static，默认是 C」）、§4.3 依赖图（line 283「bzip2 0.6.1(C)」）仍是旧结论；且 line 270 出现在「对分析员 A v1 的校正」里，会误导读者 | 同一文件新旧两套结论并存（看起来是 v1.1 只改了前部） | 强（B 证据 E39/E43；同 D-B-P1-1） | 删除/改写 line 251、270、283 三处；在 §6 校正第 5 条注明「已在 v1.1 按 crates.io 源码包核对更新」；并同步 §4.3 图例 |
| D-B-P1-3 | `03-security-and-formats.md` §2.2 把「经 7-Zip/NanaZip/ZipLark/Ziplyn 派生的源码/二进制再分发」写为「与直接链接 unrar 相同的分发义务」 | 与 B-R2-3 同一问题：UnRAR restriction 字面针对 modified unRAR sources 的分发；对纯二进制/未修改源码随包分发的义务范围无官方解释 | 中（7-Zip License 原文 E07；无 RARLAB 解释） | 改为「合规政策（保守/最坏情况假设，待法务）：默认分发不引入任何 UnRAR 派生源码或目标码」，并把义务来源拆成「字面义务 + 保守范围」两栏；不影响默认关闭 unrar 的决策 |
| D-B-P1-4 | `03-security-and-formats.md` §3.5:「覆盖语义：Windows 用 ReplaceFileW 或 MoveFileExW(MOVEFILE_REPLACE_EXISTING)（同盘原子）」 | Microsoft 文档未对 `MoveFileEx` 做「原子替换」的一般保证（NTFS 同卷通常原子，但非文档化契约）；`ReplaceFileW` 才是文档化的替换 API | 中（MS Learn 文档；未逐字引用，属技术常识核对建议） | 改为「Linux/macOS 同卷 rename(2) 原子；Windows 目标已存在时优先 `ReplaceFileW`（保留 ACL/备用流语义，需核对文档），不可用时回退 `MoveFileEx(REPLACE_EXISTING)` 并在失败时可解释；验收不假设 Windows 替换严格原子」；在 AC-S-06/AC-S-08 同步 |
| D-B-P1-5 | `01-mvp.md` §2.4 不做清单含「压缩包修复」，但 §2.3 P2 含「修复/恢复」；`00-prd.md` §7 P2 也含「修复/恢复」，§3.3 又写「压缩包修复/密码恢复/杀毒……不做」 | 产品范围自相矛盾（修复/恢复） | 中（文档内部） | 明确二选一：建议「P2 仅做『完整性测试/损坏条目定位报告』，真正的修复/密码恢复不做（非目标）」；同步 00/01/03 的措辞 |
| D-B-P1-6 | `01-mvp.md` AC-F-02 写「解压 ZipCrypto/AES-256/Deflate64/Bzip2/Zstd/LZMA 样本」；PRD §7 写 P0 读「tar.zst 与单流 zst」 | 未按构建档区分：pure-rust 档无 zstd（若 `zstd-rs` 未过 S-8）；bz2 现在两档都有 | 强（D-B-P1-1 证据） | AC-F-02/AC-F-03/PRD §7 加一行「标准构建全方法；pure-rust 档：zstd 能力依 S-8 结果，关闭时对 `.zst`/`.tar.zst` 明确报错支持等级，不静默失败」 |
| D-B-P1-7 | `01-mvp.md` AC-S-06:「进程被强杀/磁盘满 → 目标目录无半成品（临时目录可清理），原文件不受影响」；而 `02-architecture.md` §4.3.2 步骤 5–7 允许「提交阶段逐条目 rename，中途失败时已完成条目保留」 | 验收判据与数据流不一致（部分提交后已有完整文件落地不叫「半成品」，但测试会歧义） | 中（文档内部） | AC-S-06 写清：「① 提交前崩溃：目标目录无新增文件；② 提交中崩溃：只可能留下已完整校验并 rename 的完整文件，不得有单个文件内容半写；启动清扫临时根并在报告中说明」；与 03 §3.5 一致 |
| D-B-P1-8 | `03-security-and-formats.md` §1 TAR 行：「tar crate 许可待核」 | 已可关闭 | 强（crates.io API：tar 0.4.47，MIT OR Apache-2.0，2026-12-30，E44） | 改为「tar 0.4.47（MIT OR Apache-2.0）」；`02-architecture.md:59` 的 flate2(miniz/zlib-rs) 表述与之保持即可 |

### 2.2 设计建议与补充（P2/P3，非阻塞）

| ID | 位置 | 意见 | 依据 |
|---|---|---|---|
| D-B-S-1 | `03-security-and-formats.md` §2.2 RAR 默认路径（rars） | 采纳 rars 为默认 RAR 读取候选的同时，把「许可/来源核对、算法来源声明、法务签署」明确写成 S-10 的准入门槛（tech-research 已列四门槛，`03` 正文只写「需法务评估」且放在写入侧）。理由：rars 是自述独立纯 Rust 实现并兼容 RAR，算法专有性带来的法律风险不只在写入，读取/默认分发也应有法务意见 | 中（tech-research line 20/186 已有四门槛；B §6/§8 待验证项） |
| D-B-S-2 | `02-architecture.md` §4.3.4 / `03` §3.6 拖入与创建 | 拖入归档与拖入普通文件的分流规则 P0 已定义；但创建时「符号链接不跟随」可能让用户对目录内容缺失困惑，建议在 UI/报告里列「已跳过符号链接 N 项」，不要静默 | 低（体验） |
| D-B-S-3 | `02-architecture.md` §3 取消与 AC-F-07（≤200ms） | 承认「格式库内部单次不可中断调用」可能有更长延迟；AC-F-07 应注明「在分块边界的取消延迟；单次调用上限由 S-12 用 7z 固实块/大条目实测校准」，并在 P0 验收时把「最坏取消延迟」列为已知限制 | 低（文档一致性） |
| D-B-S-4 | `02-architecture.md` §4.3.5 拖出 | `prepare` 在窗口线程同步执行的结论正确（0.4.3）；建议把「预解压缓存目录的并发/磁盘配额与清理优先级（退出时 + LRU）」写为 P1 验收项，防止大包拖出撑爆磁盘 | 低（体验/安全） |
| D-B-S-5 | `00-prd.md` §3.2 差异点 #4「免费无广告」 | 与 B §7.1 证据强度一致（共享排序：跨平台/中文 中→强；免费无广告 弱→中；安全默认 中；可编程 中）；H1 验证方式已在 PRD §6 列出。建议在路线图/市场叙事中不要把「无广告」作为首发主卖点，把「安全默认 + 中文文件名正确 + 三平台一致」作为可验证卖点 | B §7.1 |
| D-B-S-6 | `00-prd.md` 头部引用「分析员 B v1」 | B 已交付 v2（本文档），请更新引用为 B v2；A 的分析仍在 v3 工作区 | 流程 |
| D-B-S-7 | `02-architecture.md` §5 `TaskSpec.password: Option<SecretString>` 与 `EncryptionSpec { password: SecretBytes }`、`OpenCtx { password: Option<SecretBytes> }` | 类型命名不统一；建议一个 `SecretBytes` 贯穿，实现 `Zeroize + ZeroizeOnDrop`、`Debug` 打码、不 `Serialize` | 低（实现一致性） |
| D-B-S-8 | `03-security-and-formats.md` §2.3 压缩写入 | P0 写仅 ZIP/TAR/tar.gz、单流写可选；bzip2 改为纯 Rust 后，可否把 `.bz2`/`.tar.bz2` 写纳入 P0 可选？建议维持「可选」，不扩 P0 范围；但「pure-rust 档不承诺 bz2」的旧句应删（D-B-P1-1） | B §6 |

### 2.3 对设计总体结论

- **架构方向（引擎/UI 解耦、安全在引擎路径、默认最小依赖 + opt-in C++、单进程有界资源）与 B 的竞品证据一致，无阻塞性架构缺陷。**
- **合并前必须修**：D-B-P1-1 与 D-B-P1-2（bzip2 纯 Rust 口径在 00/01/02/03 与 tech-research §5/§6 的残留；否则 pure-rust 档的格式范围、AC-F-02/-03、风险表全部建立在过时事实之上）、D-B-P1-3（UnRAR 间接义务措辞）、D-B-P1-4（Windows 替换原子性表述）、D-B-P1-5（修复/恢复范围矛盾）、D-B-P1-6/-7（验收口径）、D-B-P1-8（trivial）。
- **建议**：D-B-S-1 纳入 S-10 门槛；其余为文档一致性/体验细化。

---

## 2.4 对设计 v1.1/v1.2 的复核（2026-12-30，c83df27 / 3a38ccc / 76855e4 之后追加）

快照：`02-architecture.md` v1.1、`03-security-and-formats.md` v1.2、`tech-research.md` v1.3、`01-mvp.md` v1.1、`00-prd.md`；**`04-tech-selection.md`、`05-roadmap-and-testing.md` 此时尚未出现在 `docs/design`**。B 只读复核，不改设计文档。

### 2.4.1 上一轮 D-B 意见核销

| 编号 | 状态 | 依据（当前快照） |
|---|---|---|
| D-B-P1-1 | **已修** | `02` §1 原则 5「默认构建只用宽松许可的纯 Rust + 1 个 C 后端（标准版 zstd；bzip2 已确认为纯 Rust `libbz2-rs-sys`）」；`02` §2.1 feature 表；`03` §1/§1.1 两档均用纯 Rust bzip2、禁用 `bzip2-rs`（C）；00/01/02/03/tech-research 关键字检索未再检出旧「bzip2 C 后端」表述 |
| D-B-P1-2 | **已修** | `tech-research` v1.3 未再检出「bzip2（C）/zstd、bzip2 C 后端」残留（§5/§6 已随 v1.3 同步） |
| D-B-P1-8 | **已修** | `03` §1 TAR 行「`tar` 0.4.47（MIT OR Apache-2.0）」 |
| D-B-P1-6 | **已修** | `03` §1 表：Zstd「pure-rust 档视 S-8…关闭 zstd → 明确提示『本构建不支持』，不静默失败」；§1.2 总表 ZSTD 同口径 |
| D-B-P1-7 | **已修** | `03` §3.3/§3.5：提交前失败→删暂存根、旧文件不受影响；提交阶段失败或强杀→已提交条目保留并逐条报告、不称「已全部解压」 |
| D-B-P1-5 | **已收敛** | `01-mvp` 不做/后置清单含修复/恢复，P0/P1 不含；若 00/01 仍有 P2 提及，以 `01-mvp` 最新口径为准（合入前扫一遍） |
| D-B-P1-3 | **措辞仍未改（保留）** | `03` §2.2 仍写「与直接链接 `unrar` 承担相同的分发义务——『用别人的二进制』不隔离义务」。工程方向（默认树不含 UnRAR 派生件、opt-in 独立组件、法务签字）B 完全同意；但该句把无官方解释的延伸写成法律定论，建议改「按最严格解读作保守合规假设（待法务确认）」——与 B-R2-3 一致 |
| D-B-P1-4 | **部分修** | §3.5 已改用 `ReplaceFileW`/`RENAME_NOREPLACE`；但 §5 `FileSystem` trait 说明仍写「Windows `MoveFileEx/ReplaceFile`」→ 建议删除 `MoveFileEx` 或注明「仅重命名，不作原子替换保证」 |

### 2.4.2 新增意见（v1.2 快照）

| 编号 | 级别 | 位置 | 意见 | 证据/依据 |
|---|---|---|---|---|
| D-B-R2-1 | P1（合入前） | `02` 头部链接的 `04-tech-selection.md`、`05-roadmap-and-testing.md`；`03` §1.2「05 §4.2」、§5/§6 引用 04 的编号 | docs/design 当前只有 00/01/02/03/README/analysis-review/tech-research，**04/05 不存在 → 断链**。须等 04/05 落地后核对交叉引用（尤其 04 §3/§5/§6 的编号与 03 一致）再合入；若 04/05 延期，先把链接改为待建占位 | 文档现状 |
| D-B-R2-2 | P2（产品对等） | `03` §4 ZIP 文件名 | 设计默认 CP437、不自动猜 GBK、用户手动切换。Bandizip 帮助列有代码页自动检测（E04）；中文 Windows 用户常见的 GBK/无 UTF-8 标志 ZIP 会在默认路径显示乱码。建议 P1 提供「自动检测（候选编码 + 解码预览确认）」或解压/预览时的快速编码切换；验收样本加 GBK/Big5/Shift_JIS/CP949 各 1 + Windows 资源管理器生成 ZIP。这决定 B §7.1 O2「中文文件名正确」的卖点能否成立 | E04；03 §4 |
| D-B-R2-3 | P2（对外口径） | `02` §3 worker 池 `min(4, cores-1)`、P0 默认单线程流式 | Bandizip Pro 宣称多核解压最多 64 线程、标准 16（E54），以及 NanaZip/7-Zip 的成熟单线程实现。P0 的「快速」定位不应写成「快于 Bandizip」；S-12 基准分两组：大 ZIP（多小文件）与 7z 固实块/大条目；P1 再评估 ZIP 条目级并行（须保持冲突与安全计划顺序） | E54；02 §3 |
| D-B-R2-4 | P3（一致性） | 02 头部 v1.1 / 03 头部 v1.2 / tech-research v1.3；README 索引 | 版本号与索引需同步一次；`03` §5 写 `atomic_replace`「Windows MoveFileEx/ReplaceFile」同 D-B-P1-4 | 文档 |

---

## 2.5 对 04-tech-selection / 05-roadmap-and-testing 的扫描（docs/design@74172a0，2026-12-30）

**扫描方法**：在 `D:\Code\ZIP\.worktrees\design`（`git log` 头 `74172a0`）阅读 04（267 行）/05（249 行）全文及 00/01/02/03/README/REVISION/analysis-review 的交叉引用；用 GitHub API、raw `LICENSE`/`README.md`（2026-12-30）复核 Ziplyn/ZipLark 的许可、版本、发布物与架构；crates.io API 复核 `zstd` 0.14.6 依赖与 `zstd-sys` 版本；关键字检索 `9.0.0/9.0.5`、`GPL-3.0`、`870 stars`、`编码样本`、`D-B-R2` 等。04/05 在 `REVISION.md` 中未点名回应 D-B-R2-1..4，本节按当前快照直接核对。

### 2.5.1 D-B-R2-1..4 状态

| 编号 | 状态 | 依据（当前快照） |
|---|---|---|
| D-B-R2-1 | **已关闭**（原 P1 断链已消） | 04/05 已提交；02 头部与 README 索引已含 04/05 链接，目标文件存在；版本/索引基本同步（仅余编号锚点小问题，见 D-B-R3-7）。 |
| D-B-R2-2 | **部分关闭（P2 保留）** | 03 §4 保留「bit11→UTF-8；否则严格 UTF-8；否则 CP437；中文环境预置可切换 GB18030/GBK，不改写包内名」（手动切换，无自动检测）；但 REVISION D-P2-10 写「见 05 编码样本」，05 §4.4/§4.5 **没有** GBK/Big5/Shift_JIS/CP949 或 Windows 资源管理器生成 ZIP 的样本（见 D-B-R3-5）。 |
| D-B-R2-3 | **已关闭** | 05 S-12 以 7-Zip 26.06 为主门槛（解压 ≥70%、压缩 ≥60%），Bandizip 8.03 仅参考不计入门槛；00/01 未见「快于 Bandizip」承诺；04 §0/§2 与 02 worker 池口径一致。 |
| D-B-R2-4 | **部分关闭（P3）** | README 已列 04/05 与版本；但 README TL;DR 仍写「zip 9.10.1，>=9.0.0 下限」而 04 写「>=9.0.5」（D-B-R3-6）；REVISION/analysis-review 引用「04 §5.2/§5.3」「04 §4.1」在 04 中无对应编号子节（D-B-R3-7）。03 §5 `FileSystem` 的 MoveFileEx/ReplaceFile 表述本轮未逐字复核，以设计当前快照/评审员核销为准。 |

### 2.5.2 04/05 新意见

| 编号 | 级别 | 位置 | 意见 | 证据/依据 |
|---|---|---|---|---|
| D-B-R3-1 | **P1（事实，合入前改）** | 04 §1.1(5)、§5 消歧段、§7 Ziplyn/ZipLark 参考边界 | **Ziplyn 的许可/版本/平台/架构四处与 2026-12-30 仓库一手证据不符**：①许可：04 写 GPL-3.0；GitHub API `license.spdx_id = MIT`、README 徽章 MIT、LICENSE 为 MIT；②版本：04 写 v1.0.0-rc.2；最新 release 为 **v1.1.1（2026-12-26）**，仓库 pushed 2026-12-29；③平台：04 写「仅 Windows 构建 / 不能作为 macOS/Linux 可用的证据」；v1.1.1 release 资产含 `ziplyn-1.1.1-linux-x86_64.tar.gz`、`Ziplyn-1.1.1-macos-arm64.dmg`、`Ziplyn-1.1.1-macos-x64.dmg`、`ziplyn_1.1.1_amd64.deb`、Linux/macOS CLI 包，以及 Windows NSIS/MSI/MSIX/portable；README 第 23–25 行列 Win（Microsoft Store/GitHub）、macOS（.dmg）与 Linux（.deb/AppImage）下载；④架构：不是「7z FFI」；README 自述「基于纯 Rust 构建…底层采用 Ziplark 多格式引擎（ziplark-core），界面使用 CPUI」；RAR 走官方 UnRAR C++（`unrar_sys`）只读。**影响**：CPUI 跨平台证据被 04 低估（至少三平台发布物存在；质量/实测仍归 S-1/S-2）；「Ziplyn GPL-3.0 所以不得复制」的理由不成立（MIT），但「不复制竞品代码」的政策仍可保留（避免来源污染）。另 ZipLark 仓库 API 亦为 MIT（E12），04 §7「ZipLark 许可…需核实」可更新为已核 MIT；其 RAR 直连 libunrar C API（README 自述）。 | GitHub API `/repos/Astral-Yang/ziplyn`、`/releases?per_page=1`；raw `LICENSE`、`README.md`（2026-12-30 抓取）；`/repos/zhitongblog/ziplark`、raw `README.md` |
| D-B-R3-2 | **P1（待验证，合入前确认口径）** | 04 §5 路径1、§6 附录 A；05 §2 S-10 | **`rars` 用 `default-features = false` 关闭 `write` 的同时也会关闭 `parallel, recovery, encryption, cjk-names`**（E38/E49 特性字段：`default=["write","parallel","recovery","encryption","cjk-names"]`）。而 S-10 门槛①要求覆盖「加密、分卷、损坏包、Unicode 名」等场景；若 AES 加密/加密头、CJK 名解码、恢复记录读取依赖这四个特性中的任一个，`default-features=false` 的默认构建将先天不满足 S-10 或功能回退。**建议**：①在 04 §5/附录 A 与 05 S-10 写明各特性作用（以 `cargo metadata`/源码核实，当前标待验证）；②若需启用，不应只写「default-features=false 且不含 write」，而应写**显式子集**（如 `default-features=false, features=["encryption","cjk-names", ...]`，按核实结果），并用编译断言 + `cargo tree` 证明 `write`（及其独有依赖 `getrandom`/`libc` 路径）未启用；③S-10 语料按启用特性后的能力对表打勾。B 未实测，仅为特性表层面的风险提示（本轮 crates.io/raw 抓取超时，未取得各 feature 的源码级定义）。 | E38/E49（crates.io 特性字段，2026-12-30 复核）；04 §5、05 §2 S-10 |
| D-B-R3-3 | P2 | 04 §3 zstd 行 | 「默认 C（`zstd-sys` 8.5.0）」版本写错对象：**8.5.0 是 `zstd-safe` 的版本**（`zstd` 0.14.6 normal 依赖 `zstd-safe ^8.5.0`）；`zstd-sys` 2026-12-30 crates.io 最新为 **2.2.1+zstd.1.6.0**（许可 BSD-3-Clause AND BSD-2-Clause）。建议改为「zstd 0.14.6 → zstd-safe 8.5.0 → zstd-sys 2.x」；「默认 C 后端」结论不变。 | crates.io API `/crates/zstd/0.14.6/dependencies`、`/crates/zstd-sys`（2026-12-30） |
| D-B-R3-4 | P2 | 04 §1.1 | 「仓库约 870 stars」与 `tech-research.md` §1 的「约 3.1k stars」（同仓库）不一致；2026-12-30 GitHub API `stargazers_count = 3073`。建议统一为同一日期与口径（如「~3.1k，2026-12-29/30」），避免同一设计包内两个热度数字。 | GitHub API `/repos/DEEIX-AI/cpui`（2026-12-30）；tech-research §1 |
| D-B-R3-5 | P2 | 05 §4.4；REVISION D-P2-10；05 §2 S-10 | ①REVISION D-P2-10 称「（短 GBK 序列的启发式边界）见 05 编码样本」，但 05 §4.4/§4.5 **没有编码类样本**（现有为路径/名称/链接/目标侧/炸弹/加密/权限/损坏/并发，无 GBK/Big5/Shift_JIS/CP949 或 Windows 资源管理器生成 ZIP）→ 悬空引用，且 D-B-R2-2 的验收样本建议未落地。②05 S-10 写「语料 N≥300 归档；定义见 §4.4」，但 §4.4 是安全样本集，未定义 RAR 语料（版本/加密/分卷/损坏的构成与抽样方法）→ 引用错位。建议补「ZIP 文件名编码样本表」（至少 GBK、Big5、Shift_JIS、CP949 各 1 与 Explorer 压缩的 ZIP）与「RAR 语料构成表」。 | 05 §4.4/§4.5/§2 S-10 全文；REVISION D-P2-10 |
| D-B-R3-6 | P2 | README TL;DR 第 2 条 | README 写「zip 9.10.1，>=9.0.0 下限」，04 §0/§3 写「>=9.0.5 最严下限（0548）」。索引页应统一为 **>=9.0.5**（9.10.1 锁定不变）。 | README 第 24 行 vs 04 第 18/133 行 |
| D-B-R3-7 | P3 | REVISION §3/§4；analysis-review | 多处引用「04 §5.2/§5.3」「04 §4.1」「tech-research §4.3」等在对应文档不存在编号子节（04 §4/§5 无子节编号；tech-research §4 无 4.3 子节）。建议改为「04 §5（S-10 四门槛/许可边界）」等方式或引用段落标题，便于合入后审计。 | 04 与 tech-research 目录结构 |
| D-B-R3-8 | P2 | 05 §1 vs §1.1；§6 R-5/R-8 | ①§1 写 M0「约 1.5 周（7–8 人日）」，§1.1 列「预研 Spike 与骨架 8–10 人日」+ T-0.2 骨架 3–4 人日（合计 11–14 人日）→ 口径需统一（说明并行人员×日历周，或把 M0 人日改为 11–14）。②R-5 写「`six`/`rars`」疑为「`sevenz-rust2`/`rars`」笔误。③R-8「标准版可评估宽松 C 后端」与 04 §2 冻结的「标准版唯一 C 后端 zstd」有张力，建议加「须经 04 §2 修订与评审」。 | 05 §1/§1.1/§6 |
| D-B-R3-9 | P2 | 05 §4.2；S-13 | 产品声明 Windows 10/11、macOS 13+，但参考环境仅 Win11 23H2 与 macOS 14：缺 **Win10 22H2** 与 **macOS 13（最低支持版）** 的冒烟/手工清单；Win11 23H2 已非当前支持基线，建议更新为 24H2/25H2 并保留 23H2 作兼容项。Linux 构建容器 Debian 10 已 EOL/ELTS，建议以 **AlmaLinux 8**（支持至 2029）为稳定基线容器，Debian 10 仅作 glibc 2.28 兼容验证并注明镜像归档来源。 | 05 §4.2；01/04 平台声明；发行版支持周期（公开信息，部分为 [推断]） |
| D-B-R3-10 | P3 | 05 §2 S-10；04 §5 | S-10 与 04 §5 对 RAR 版本写作「RAR3/4/5/7」；RAR 7.x 归档仍为 RAR5 格式，「RAR7」易与 WinRAR 程序版本混淆。建议写「RAR4/RAR5 格式（含 WinRAR 7.x 生成的 RAR5）」。 | 04 §5；05 §2 S-10；RAR 格式公开资料（常识级） |

**结论（2026-12-30，B）**：`04-tech-selection.md` 与 `05-roadmap-and-testing.md` 结构完整、决策链（CPUI 主选与退路、纯 Rust 两档、7z 唯一默认 sevenz-rust2、RAR 四门槛、S-1..S-13 与 AC 追踪）可追溯，**总体可合入**；无新 P0。建议合入前处理 **D-B-R3-1（Ziplyn 事实更正）** 与 **D-B-R3-2（rars 特性子集口径，至少标注待验证与核实方法）**；其余 P2/P3 可在合入后的小修订一并处理。D-B-R2-1、D-B-R2-3 已关闭；D-B-R2-2、D-B-R2-4 部分关闭（对应 D-B-R3-5、D-B-R3-6/7）。

---

## 3. 待验证项（B 视角，与 A/设计共同跟踪）

| # | 项 | 现状 | 建议验证方式 |
|---|---|---|---|
| 1 | `zstd` `rust-backend` 成熟度/许可 | A 待验证；设计以 S-8 决策 | Spike：正确性对照 + 性能/RSS 基准 + 许可复核 |
| 2 | `liblzma` 0.4.9 是否纯 Rust | **已关闭（2026-12-30）**：C 绑定（crates.io 描述「Rust bindings to liblzma … forked from xz2」，features 为 `liblzma-sys/*`）；主路径用 `lzma-rust2` | 无需再验；B 已修改 J5/§6.4（E35/E53③） |
| 3 | `rars` 0.13.6 兼容性、来源/法务 | 自述；S-10 四门槛 | 兼容样本集 ≥99% 无静默错误；法务签署 |
| 4 | WinZip/WinRAR 现行价格 | 抓取失败/动态页面 | 浏览器渲染或结账页快照，标注地区与日期 |
| 5 | Keka 许可与 App Store 价格 | 仓库无 LICENSE；价格地区化 | 联系作者/查 App Store 条款；文献仅引「需购买/捐赠」 |
| 6 | BreeZip 版本更新记录 | **部分关闭**：Store 页面元数据构建日期 2026-12-04（E21，2026-12-30 复核）；逐版本日志未得，官网是 JS 壳 | Store 页面「版本历史」/官网更新页（若存在） |
| 7 | H1 免费/无广告/付费墙敏感 → 迁移意愿 | 仅轶事 | 12–15 人深访 + 分层抽样评价编码（A §7.3） |
| 8 | `zip` 9.10.1 `legacy-zip` 关闭时 RUSTSEC-2026-0547 影响面 | 公告指向 legacy-zip 特性 | PoC 中测试 + 跟踪 RustSec |
| 9 | Windows ReplaceFileW/MoveFileEx 在目标文件系统上的实际语义 | 文档核对 | 三平台存储类型（NTFS/exFAT/FAT32/SMB）冒烟 |

---

*评审人：竞品分析员 B。本文件随 B v2.2 交付（2026-12-30），含 §2.4 对设计 v1.1/v1.2 的补充复核与 §2.5 对 04/05（docs/design@74172a0）的扫描；后续新快照在 REVISION.md 追加记录。*
