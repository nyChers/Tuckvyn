# 交叉评审意见（分析员 A）

> 评审人：竞品分析员 A（analyst-a） · 日期：2026-12-30 · 分支：`docs/analysis-a` · 状态：**B v1 与技术预研已完成评审（§2–§5）；A v2 已获评审员复审通过（r1-re-review-a.md @8e0110f，P1 6/6、P2 10/10 关闭，仅 N1）；A v3 已提交（N1 修正 + bzip2 证据回填，见 §6）；主设计 v1 待提交后追加 §2.3**
>
> 评审对象（只读，不修改对方文档）：
> - 分析员 B v1：`docs/analysis-b/competitor-analysis.md`（分支 `docs/analysis-b` @ `8587ca1`）及同目录 `evidence.md`
> - 产品架构师技术选型预研：`docs/design/tech-research.md`（分支 `docs/design` @ `5e3cb09`）
>
> 说明：本轮以官方页面、crates.io API、RustSec 公告原文等一手材料复核（访问日期均为 2026-12-30，除非另注）。每条意见给出定位（文档行号/小节）、级别、事实/推断属性与证据链接，并给出可关闭标准。**凡标注"推断"者不作为缺陷，只作建议。**

## 0. 证据强度图例

| 等级 | 含义 | 本评审用法 |
|---|---|---|
| A | 本次直接抓取官方页面 / crates.io API / RustSec 原文 / 源码仓库 | 用于判定事实性错误 |
| B | 由官方 README、商店页等转引，或本轮未能复抓成功 | 仅用于提出"请复核/补证"，不单独判错 |
| C | 社区帖、存储聚合评分、单用户 issue | 只作线索，不能外推为普遍事实 |

## 1. 对 B v1 的评审意见

### 1.1 事实性错误（P1，须修订）

| ID | 位置 | 问题（事实） | 证据（A 级，2026-12-30 抓取） | 建议修改 / 关闭标准 |
|---|---|---|---|---|
| B-P1-1 | §2 表第 11 行（BetterZip）、§2 补注（约 L90）、矩阵行"包内编辑/批处理/预览/密码"（L69–74） | **BetterZip 行多项与官方不符**：①"批处理/CLI ❌（未取证有 CLI）"——官方明确提供 CLI 工具；②"包内编辑 ◐ browse/build（'build'不等同就地改）"——官方明确支持原地 add/delete/rename/edit 及在外部应用编辑包内文件后回写；③"加密 ❓"——官方支持 AES-256 加密 + 内置密码管理器 + 密码生成器；④ 格式清单标"本轮未取"——官方列出 ZIP、DMG、TAR/TGZ/TBZ/TXZ/TZ、Zstandard、Brotli、7-Zip、XAR、ISO（RAR 创建经外部 CLI），解压 30+ 格式 | [BetterZip 官网](https://macitbetter.com/)（功能/购买页，HTTP 200）："BetterZip 6"、"$35"、"30-day trial"、无订阅；"Add, delete, rename, or edit files in archives"、"edit a file inside an archive … will be saved back"；"AES-256 encryption"、"password manager"、"CLI tool" | 逐格改为 ✅ 并补链接；"批处理/CLI"改 ✅（CLI 工具 + 预设 + AppleScript/Shortcuts/Automator）；如需保留"未逐项核实"须改为 ✅（官网明示）。关闭标准：矩阵 BetterZip 列与官方页面一致 |
| B-P1-2 | §2 表第 10 行 Keka"开源（仓库根目录未见 LICENSE 文件）"；§1 观察 5 同 | **自相矛盾且可能误导**：在许可未核实的情况下把 Keka 标为"开源"。许可未证实 ≠ 开源；这会污染"开源竞品"统计与复用判断 | 同 B 自身 [E25]（仓库根目录无 LICENSE）；无官方许可证据 | 改为"闭源/许可待核实（仓库根未见 LICENSE）"或"待验证"；§1 观察 5 同步改"Keka 许可待核实"。关闭标准：全表不再把 Keka 列为开源 |
| B-P1-3 | §6 表 `liblzma` 行（L175）与 §6 观察 1（L186） | **liblzma 被误读为纯 Rust 候选**：B 引"README 称 'Bindings to the liblzma implementation in Rust'，是否仍链接 C 待复核"。crates.io 0.4.9 描述为 **"Rust bindings to liblzma … forked from xz2."**，feature 为 `liblzma-sys/*`、`bindgen`、`static`、`parallel`，即 C 绑定，不是纯 Rust 路径 | [crates.io liblzma](https://crates.io/api/v1/crates/liblzma)（0.4.9，2026-10-19，MIT OR Apache-2.0，repo portable-network-archive/liblzma-rs）；[liblzma-rs README](https://github.com/portable-network-archive/liblzma-rs) | 改为"C 绑定（liblzma-sys）；xz2 的接续分支"；"XZ/LZMA 纯 Rust 路径"改用 **`lzma-rust2` 0.27.0**（Apache-2.0，纯 Rust）并排除 liblzma。关闭标准：§6 不再把 liblzma 列为待复核纯 Rust |
| B-P1-4 | §6 表（L171–186）、§4.2 第 7 条、§1 观察 4 | **bzip2 后端结论相反 + 生态表缺关键纯 Rust 实现**：① `bzip2` 0.6.1 `default = ["dep:libbz2-rs-sys"]`，即**默认纯 Rust**（libbzip2-rs）；`bzip2-sys`（C libbz2）为可选 feature；B 写"历史上默认 bzip2-sys(C)"需标注为过时信息；② B 未列 `lzma-rust2`、`lz4_flex`（纯 Rust，lz4_flex 1.0.1 MIT）；③ "zstd/lz4 本质是 C 库绑定"过度概括：zstd 0.14.6 有 `rust-backend` feature（成熟度待验证），lz4_flex 纯 Rust；④ `zip` 默认 feature 含 `zstd`（经 zstd C 绑定）与 `bzip2`（经 bzip2/default → libbz2-rs-sys 纯 Rust），因此"纯 Rust ZIP 读写"需注明 `default-features=false` 并显式选 feature | [crates.io bzip2](https://crates.io/api/v1/crates/bzip2)（0.6.1，2025-10-16，MIT OR Apache-2.0，features `bzip2-sys`/`default`/`static`）；[libbz2-rs-sys](https://crates.io/api/v1/crates/libbz2-rs-sys)（0.2.8，crates.io 许可字段 **bzip2-1.0.6**，仓库 trifectatechfoundation/libbzip2-rs）；[crates.io zstd](https://crates.io/api/v1/crates/zstd)（0.14.6，BSD-3-Clause，`rust-backend` 存在）；[crates.io lzma-rust2](https://crates.io/api/v1/crates/lzma-rust2)；[crates.io lz4_flex](https://crates.io/api/v1/crates/lz4_flex) | 修正 bzip2 行；补 lzma-rust2（0.27.0，Apache-2.0，纯 Rust）、lz4_flex（1.0.1，MIT，纯 Rust）；zstd 行加 `rust-backend` 注记；"纯 Rust"结论改为"仅 zstd 默认路径与 RAR（如选 rars）为 C/专有算法边界"。关闭标准：§6 表含上述 crate 且后端描述与 crates.io 元数据一致 |
| B-P1-5 | §1 观察 4（L20）、§7 不建议投入（L203）、§4.2 第 4 条推断 | **"RAR 创建法律+技术双重不可行/法律明确禁止"表述过强**：UnRAR restriction 约束的是 UnRAR 派生代码；WinRAR EULA 约束的是 WinRAR/UnRAR 使用者，并不当然约束第三方独立实现。`rars` 0.13.6（Apache-2.0、独立纯 Rust 实现）crates.io 自述支持 read/extract/**write**/repair；因此技术可行性存在、法律定性属**待法务评估**。产品范围仍建议不开放 RAR 写入（成熟度 + 专有算法/商标风险），但理由不是"法律明确禁止" | [crates.io rars](https://crates.io/api/v1/crates/rars)（0.13.6，2026-12-22，Apache-2.0，描述"reading, extracting, writing, and repairing RAR archives"，**default features 含 `write`**）；[rars 仓库](https://github.com/bitplane/rars)；设计预研已作此校正（见 §2 D-P1-3） | 改为"RAR 写入不在产品范围：成熟度不足 + 专有算法/商标/法务待评估"；删除"技术不可行/法律明确禁止"等绝对表述。关闭标准：全篇不再出现"RAR 创建法律不可行"的结论句 |
| B-P1-6 | §6 表 `rar` 行（许可未取到）；§2 表未涉及；§6 表 `zip` 行（L171） | **可关闭的待验证项 + 安全要求不完整**：① `rar` 0.6.2 已发布（2026-12-28），crates.io 许可 **MIT**，描述"Rust native RAR extractor based upon nom"，仅解压、约 3.9k 行、19 次下载 → 不作生产候选，只列观察；② `zip` 的修复下限：RUSTSEC-2026-0548 要求 **>= 9.0.5**（不是 ≥9.0.0），且修复为 **opt-in**：`ZipStreamReader::enforce_header_consistency(true)` / `ZipReadOptions::enforce_header_consistency(true)`，默认关闭，仅升级不改变 ZipStreamReader 行为；其余 0368/0369/0545/0547 修复 >=9.0.0；③ **0545 影响 AES 条目读取路径（by_name_decrypt，aes-crypto），不止 extract()**；0547 仅在 legacy-zip feature 下；0548 别名 CVE-2026-115905；④ B 称"2026 年 9 条 RustSec"未列清单，无法核验 | [RUSTSEC-2026-0548](https://rustsec.org/advisories/RUSTSEC-2026-0548.html)（原文 raw 已抓）；[RUSTSEC-2026-0369](https://rustsec.org/advisories/RUSTSEC-2026-0369.html)；[RUSTSEC-2026-0545](https://rustsec.org/advisories/RUSTSEC-2026-0545.html)；[RUSTSEC-2026-0368](https://rustsec.org/advisories/RUSTSEC-2026-0368.html)；[RUSTSEC-2026-0547](https://rustsec.org/advisories/RUSTSEC-2026-0547.html)；[crates.io rar](https://crates.io/api/v1/crates/rar) | zip 行改为">=9.0.5（推荐 9.10.1）；不使用 extract()；ZipStreamReader 须显式开启 header consistency；AES 读取路径同样依赖修复版"；rar 行补 MIT/仅提取/不成熟；"9 条"改为列举或"多条"。关闭标准：上表五项信息进入 §6 与 §4.3 |

### 1.2 严谨性与补充（P2，建议修订）

| ID | 位置 | 问题 | 建议 / 关闭标准 |
|---|---|---|---|
| B-P2-1 | §1 表"功能追平 2–4 人月可到日常可用"（L28） | 无来源的工作量估算，属推断却以表格"值"呈现；"功能追平"与"日常可用"口径也不一致 | 标注"推断/待验证（假设 X 名工程师、仅引擎不含壳/安全/长尾格式）"或删除；关闭标准：显式标 [推断] |
| B-P2-2 | 矩阵图例（L61）与矩阵 ❌ | 图例未定义 ❌（B 用它表示"明确不支持"或"未取证"混杂：如"跨平台 NanaZip ❌ Windows"是明确不支持，而"密码恢复 7-Zip ❌（未取证）"又写未取证） | 图例加"❌ 明确不支持/不适用；未取证一律用 ❓"，逐格校正；关闭标准：无 ❌+未取证 混用 |
| B-P2-3 | §7 机会点 O1（L197） | 以"BreeZip Premium 以 'No Ads' 作卖点"作为"广告厌恶"证据，属产品功能清单而非需求侧证据；B 也承认需求待验证 | 保留结论但把证据强度改为"中/弱（推断）"，需求侧证据写"待问卷/评论抽样 N≥200"；关闭标准：O1 证据强度与 B 自述一致 |
| B-P2-4 | §7 机会点 O3、§3 矩阵"包内编辑" | 修复 B-P1-1 后，"包内读-改-写"并非空白（BetterZip 已支持原地编辑，Bandizip 帮助目录亦有 ZIP/ZIPX 内编辑页；7-Zip 无通用就地编辑仍成立）。差异化应改为"**跨平台（Win/macOS/Linux）一致 + 7z/TAR 等格式可写回**"，而非"编辑本身没人做" | 调整 O3 表述与强度；关闭标准：O3 明确列出已有竞品（BetterZip/Bandizip）与真正空白点 |
| B-P2-5 | §2 表 Bandizip 定价与"标准版免费含广告"（约 L46） | 结论正确但证据可升级：Bandizip **版本对比页**明确"标准版 去除广告 ❌ / 专业版 ✅ / 企业版 ✅"，且"标准版可用于个人、家庭用户；可用于商业需求"。另有用户常忽略的免费版限制：**解压线程 标准 16 / 专业 64 / 企业 32**；专业版还含密码管理器、反恶意软件扫描；企业版 ¥133/台（≥2 台）、可离线注册 | 补引版本对比页作为 A 级证据；并在 O1/定价节加入"线程限制 16/64"这一免费版硬限制。关闭标准：Bandizip 定价行附版本对比页链接且提及线程数 |
| B-P2-6 | §5.2 用户评价（L155–160） | 全部标为轶事，做法正确；建议把"Bandizip 标准版含广告"从推断升级为官方事实（见 B-P2-5），而"用户都讨厌广告"仍保持轶事 | — |
| B-P2-7 | §2 表 7-Zip "Linux/macOS 包，细节待复核"；A 自身 v1 的"无 macOS/Linux GUI" | 现已核实：7-Zip 26.06 官方下载页对 **Linux 与 macOS 仅提供 console 版本**（linux x64/x86/arm64/arm；mac arm64/x86-64）；无官方 Linux/macOS GUI（p7zip 为独立项目） | B 把"待复核"改为"官方仅 CLI"；关闭标准：7-Zip 平台格写明"Windows GUI + Linux/macOS 官方 console" |
| B-P2-8 | §2 表 BreeZip 的 Store 数字、Keka App Store ¥24 | B 的 Store 数据（4.4/824、$9.99/年 或 $19.99 买断）自称抓自 JSON-LD；A 本轮抓取 apps.microsoft.com 页面仅返回标题（JS 渲染），**无法独立复验**；Keka ¥24 为区域/时点价 | 保留 [B]/[推测] 标注并在待验证清单保留；关闭标准：标明"另一分析员未能复验"或提供可复现抓取方式 |
| B-P2-9 | §4.2 第 10 条 CPUI | B 写"Apache-2.0 + NOTICE（渲染器源自 Winc）"与设计预研一致；A v1 相关表述（DragOut 自实现）有误，已在 A v2/v3 修正，不构成 B 问题 | — |
| B-P2-10 | §1 观察 3"7-Zip、NanaZip、WinRAR、BreeZip、WinZip 基本以 Windows 为主" | WinRAR 另有 macOS/Linux；7-Zip 另有 console 版——需限定为"以 Windows GUI 为主" | 微调措辞；关闭标准：无绝对化表述 |

### 1.3 已复核为正确的 B 声明（无需修改）

- Bandizip：v8.03（2026-12-20）、Pro ¥199、Enterprise ¥133/台（≥2 台）、Pro 含去广告/密码管理器/密码恢复/图片预览/修复、标准版含广告（版本对比页证实）、可商用（[版本对比页](https://www.bandisoft.com/bandizip/help/edition-comparison/)、[官网](https://www.bandisoft.com/bandizip/)）。
- zstd crates.io 许可 **BSD-3-Clause**（B 正确；A v1 曾误写 MIT/Apache，A v2/v3 已改）。
- 7-Zip 许可构成（LGPL + 部分 unRAR restriction + BSD）；NanaZip 许可组合；WinRAR EULA 禁止重建 RAR 压缩器；`unrar` crate 为 UnRAR C 库封装而 crate 元数据不能覆盖 restriction（[7-Zip License](https://www.7-zip.org/license.txt)、[unrar crate](https://crates.io/crates/unrar)）。
- `unar` crate 是 unix ar（设计预研的校正正确）。
- Keka 仓库根目录无 LICENSE → 不能假设可复用（同 B-P1-2，需改的是"开源"标签）。
- ZipLark/Ziplyn 的 RAR 依赖 UnRAR 派生代码、MIT 许可与 NOTICE 做法。

## 2. 对技术预研 / 架构设计的评审意见（`docs/design/tech-research.md` @ `5e3cb09`）

> 主设计 v1 提交后将在 §2.3 追加逐项评审；以下针对技术预研中已足以影响选型/许可边界的内容。

### 2.1 事实性错误与选型风险（P1）

| ID | 位置（行号/小节） | 问题 | 证据（A 级，2026-12-30） | 建议修改 / 关闭标准 |
|---|---|---|---|---|
| D-P1-1 | L134–140 库表 `bzip2` 行、L280 架构图 `bzip2 0.6.1(C)`、§4.1 许可表"zstd（C）/ bzip2（C）"、§3.2 决定启用 `bzip2-rs` | **bzip2 默认后端判断错误**：预研称"默认经 bzip2-sys（C）；feature 仅 bzip2-sys/default/static，无纯 Rust 后端开关"，并据此在 §2.2 决定启用 zip 的 `bzip2-rs` feature（= `bzip2/bzip2-sys` → C）。crates.io 实际：`bzip2` 0.6.1 **default = ["dep:libbz2-rs-sys"]**（纯 Rust，libbz2-rs-sys 0.2.8），`bzip2-sys` 为可选 C 后端；zip `bzip2` feature → `bzip2/default` → **纯 Rust**，zip `bzip2-rs` feature → `bzip2/bzip2-sys` → **C**。结论恰好相反 | [crates.io bzip2](https://crates.io/api/v1/crates/bzip2)（features 字段）；[crates.io libbz2-rs-sys](https://crates.io/api/v1/crates/libbz2-rs-sys)（0.2.8，描述"a drop-in compatible rust bzip2 implementation"，仓库 trifectatechfoundation/libbzip2-rs）；[zip Cargo.toml](https://github.com/zip-rs/zip2/blob/master/Cargo.toml) | 启用 zip 的 `bzip2`（纯 Rust）而不是 `bzip2-rs`；删除"bzip2(C)"；S-8 的 bzip2 后端对比改为"默认纯 Rust vs 可选 C"，并以 cargo tree 验证默认构建**不含** bzip2-sys/libbz2；关闭标准：Cargo 特性清单不含 `bzip2-rs` 且方案文本、架构图、许可表一致 |
| D-P1-2 | L140/L280/§4.1 许可表 | **许可证表遗漏默认后端许可**：因启用纯 Rust libbz2-rs-sys，其 crates.io 许可字段为 **bzip2-1.0.6**（不是 MIT/Apache）；`bzip2` 包装 crate 才是 MIT OR Apache-2.0。须在 SBOM/声明中附 libbz2-rs-sys 的 bzip2-1.0.6 文本与署名 | 同上 [libbz2-rs-sys](https://crates.io/api/v1/crates/libbz2-rs-sys) | 许可表加一行"libbz2-rs-sys（bzip2 默认后端）| bzip2-1.0.6 | 附许可文本与署名"；关闭标准：许可表/SBOM 列出该组件 |
| D-P1-3 | L20、L147、L182–184 RAR 读取方案 | **`rars` 默认特性含 `write`**：预研决定"默认 RAR 读取走 rars；RAR 写入不开放；rars writer 不暴露给用户"，但 rars 0.13.6 `default = ["write","parallel","recovery","encryption","cjk-names"]`——默认依赖即编译进 RAR 写入器代码与能力。这与"不开放 RAR 写入/降低专有算法与法务暴露"的目标不一致，也扩大攻击面 | [crates.io rars](https://crates.io/api/v1/crates/rars)（features 字段、默认值、Apache-2.0、MSRV 1.89）；[rars 仓库](https://github.com/bitplane/rars) | 改为 `rars = { version = "=0.13.6", default-features = false, features = ["parallel","recovery","encryption","cjk-names"] }`（按 S-10 需要逐项论证），明确"write 不开启"写进锁与 CI（cargo tree/特性审计）；并在 S-10 门槛中同时评估"独立实现合法性/专有算法风险"的法务结论。关闭标准：依赖声明显式关闭 write，且 S-10 通过标准含法务签字 |
| D-P1-4 | L17、L132、L201 安全基线 "zip >= 9.0.0" | **修复下限不足且安全结论漏项**：① RUSTSEC-2026-0548 修复版本为 **>= 9.0.5**；② 0548 修复为 opt-in：`ZipStreamReader::enforce_header_consistency(true)`（默认关闭），升级本身不改变 ZipStreamReader 行为；③ 0545（CVSS 6.5，修复 >=9.0.0）影响 **AES 条目读取**（by_name_decrypt 等，aes-crypto 特性）——"不调用 extract()"不足以覆盖；④ 0547 仅在 `legacy-zip`（预研已禁用，正确）；0368/0369 修复 >=9.0.0 | [RUSTSEC-2026-0548](https://rustsec.org/advisories/RUSTSEC-2026-0548.html)（raw 原文已抓）；[RUSTSEC-2026-0545](https://rustsec.org/advisories/RUSTSEC-2026-0545.html)；[RUSTSEC-2026-0368](https://rustsec.org/advisories/RUSTSEC-2026-0368.html)；[RUSTSEC-2026-0369](https://rustsec.org/advisories/RUSTSEC-2026-0369.html)；[RUSTSEC-2026-0547](https://rustsec.org/advisories/RUSTSEC-2026-0547.html) | 基线改为 `zip >= 9.0.5`（推荐 =9.10.1）；安全管道加"若用 ZipStreamReader 必须开启 enforce_header_consistency(true)"；S-11 测试样本加入截断 AES 条目、空 AES 条目、头不一致条目；关闭标准：§2.5 表含 0545/0547/0548 行并更新下限 |
| D-P1-5 | L184 / L182 RAR 后备策略 | "若 rars 未通过 S-10，默认分发**不提供 RAR 读取**或仅用户自装外部工具"——与"替代 Bandizip"目标冲突：Bandizip 免费版/7-Zip/WinRAR/PeaZip/BreeZip 均默认读 RAR，RAR 读取是用户迁移的**硬门槛**（B §5.2 issue 也显示用户拿它与 Bandizip 的 RAR 互通对比）。默认版没有 RAR 读取会直接失去替代资格 | 竞品矩阵（本报告 §8、B §2）；[Bandizip 官网格式表](https://www.bandisoft.com/bandizip/)（解压含 RAR/RAR5）；[7-Zip 下载页](https://www.7-zip.org/download.html)（7-Zip 含 RAR 读，受 unRAR restriction） | 把"RAR 读取上线"列为 P0 级别前置依赖，给出两条并行路径与决策树：路径 1 `rars`（纯 Rust，过 S-10 与法务）；路径 2 带 unRAR 8.x（或 `unrar` crate，MIT 包装 + UnRAR restriction 声明）的**显式可选组件/安装器选项**，由法务签字；不允许"二者都失败就砍掉 RAR"。关闭标准：RAR 读取有明确默认路径与可接受后备，并写入 MVP 验收 |
| D-P1-6 | L18/L134/L289 纯 Rust 边界与 C 边界清单 | 预研称默认构建的 C 边界仅 zstd（+可选 unrar），但因 D-P1-1 误判又多加了 bzip2(C)；此外若默认启用 `zip` 的 `zstd` feature，则 zstd C（zstd-sys）进入默认构建；"纯 Rust 优先"需给出**精确的默认 C 依赖清单**与 CI 断言（cargo tree / deny），否则无法验收"纯 Rust 为主" | [crates.io zstd](https://crates.io/api/v1/crates/zstd)（0.14.6，BSD-3-Clause，`rust-backend` feature）；zip 特性表（预研 L155） | 主设计写明"默认构建 C 依赖 = zstd-sys（若启用 zip zstd 或直接 zstd）"或改选纯 Rust 后端（列为 Spike 对比，成熟度待验证）；CI 加 `cargo tree -e features` 白名单。关闭标准：默认特性清单与"纯 Rust 边界"章节一致且可被 CI 验证 |

### 2.2 可测性与文档严谨性（P2）

| ID | 位置 | 问题 | 建议 / 关闭标准 |
|---|---|---|---|
| D-P2-1 | L155、L266 | `deflate64`：预研称 crates.io 9.10.1 feature 列表未见该项、A 有误、待验证。crates.io 9.10.1 的 `default` 数组确实包含 `deflate64`，Cargo.toml 有可选依赖 `deflate64`（隐式 feature）。A 原先说法正确 | 将 `deflate64` 列入 zip feature 清单（纯 Rust，来源见 crates.io）；"P0 只启用必要 feature"时明确是否保留默认 `deflate64`；关闭标准：特性表与 crates.io 默认集一致，"待验证"项关闭 |
| D-P2-2 | L210 方案 D 表述 | "外部 7z CLI … GPL/LGPL 义务"：7-Zip 是 **LGPL 2.1+**（含 unRAR restriction 片段与 BSD），不是 GPL；若仅调用用户已安装的 7z 而不分发其二进制，我方并无 LGPL 分发义务，但应提示用户其自身许可 | 改为"LGPL2.1+（+unRAR restriction 片段、BSD）"；区分"调用用户已装"与"随包分发"两种情形的义务；关闭标准：措辞准确 |
| D-P2-3 | L231 S-10、L234 S-12、L212 触发 C | 验收标准不可直接度量：① S-10 "正确率 ≥99%" 未定义分母（归档级/文件级/按文件字节加权）、样本量 N、语料构成（RAR3/4/5/7、固实、加密头、多卷、SFX、损坏包、跨工具生成）、"无静默错误"定义；② S-12 "解压吞吐 ≥ 7-Zip 的 70%" 未定义硬件/OS/数据集（文件类型配比、大小、固实/非固实、压缩级）、单线程/多线程/CPU 亲和、测量口径（墙钟/CPU 时间/首字节延迟）、重复次数与统计方式；"取消 ≤100 ms" 未定义起止点；"峰值内存可控"无数值；③ "无法接受的数据损坏/性能差距"无数值阈值，上游"30 天"起算点不明 | 每项补：语料清单与数量（N≥300 或公开可复制）、指标定义与公式、基线环境（CPU/内存/NVMe/OS 版本/工具版本）、统计（3 次取中位）、通过线与例外清单。关闭标准：第三方照文可复跑并得到相同结论 |
| D-P2-4 | L207 方案 A 表"sevenz-rust2 … LZMA2/AES/solid/主要编解码器" 与 §0 第 5 条 "覆盖 LZMA2/AES-256/固实/基础格式" | 能力以未实测/未逐项核实的 README 为准却写成事实；同一表另一列又写"多卷/加密头/恢复记录等未证实"。应区分"上游声称"与"已验证" | 在 §0 第 5 条加"（以 S-9 实测与上游文档为准；加密头/多卷/恢复记录默认不承诺）"；S-9 验收加"加密头、多卷、NTFS 安全描述符保留"明确列为"支持或明确拒绝/降级"；关闭标准：能力表述带 [A]/[待验证] 并可在 S-9 表中对应 |
| D-P2-5 | L333–334 R-01/A-01 | 证据链使用宿主本地绝对路径（`D:\Code\ZIP\review\review-framework.md`、本地分支 m00165），不可移植、他人不可复核 | 改为仓库相对路径 + commit（如 `review/review-framework.md @ <hash>`、`docs/analysis-a/competitor-analysis.md @ c719bc8`）；关闭标准：无需本机环境即可定位 |
| D-P2-6 | L18/L134 许可表 vs 代码块 | 许可表把 `bzip2` 归入"C 绑定"、SBOM 未列 libbz2-rs-sys；`zstd-safe` 许可写"MIT OR Apache-2.0（待逐 crate 核）" | 与 D-P1-1/2 一并修正；zstd-safe 许可以 crates.io 复抓为准；关闭标准：许可表逐组件保留 crates.io 字段与核对日期 |
| D-P2-7 | §1 CPUI 评估引用"DragOut（0.4.x 官方文档）"、"0.2 ms/帧、28 MB 空闲" | A 本轮未能复抓 CPUI docs（raw.githubusercontent 抓取失败），无法独立确认 DragOut 0.4.1/0.4.3 API 与性能数字；设计已把 0.2ms/28MB 限定为"官方自述、非验收承诺"（L237）做法正确 | 保留 [A] 标注并在细节处附 docs.rs 链接到具体 item（如 `cpui::DragOut`），以便复核；关闭标准：CPUI 能力条目有 docs.rs 链接 |
| D-P2-8 | §1.6 退路 T1–T5 与 L?: egui 2–4 人周估算 | 触发条件 T3"≤2 人周内无法完成迁移"与估算"egui 迁移 2–4 人周"需说明估算依据（原型移植范围）；属推断 | 标注 [推断] 或给出依据（如 CPUI 控件数/代码行规模）；关闭标准：估算带假设 |

### 2.3 主设计 v1 评审（待设计提交后追加）

> 本轮 task-4 仍为 in_progress，`docs/design/` 主设计 v1 尚未提交。提交后 A 将在此追加：格式策略、许可边界、性能目标、安全与 GUI 选型的逐条意见。当前仅完成 `docs/design/tech-research.md`（@ `5e3cb09`）评审。

## 3. 对 A 自身 v2 的连带修正（透明记录）

交叉核对发现 A v2 仍有以下需在 v3 修正（与评审员 R1 问题一并）：

1. **bzip2 后端**：v2 §8.1 相关表述仍写"历史上默认 bzip2-sys（C）"，与 crates.io 不符 → 改为"bzip2 0.6.1 默认 libbz2-rs-sys（纯 Rust，许可 bzip2-1.0.6），可选 bzip2-sys（C）"。
2. **J4 RAR 写入**：v2 仍写"RAR 只能读不能写"为普适 → 改为"使用 UnRAR 派生代码时只读；独立实现 rars 自述可写但产品不开放（成熟度 + 法务）"。
3. **CPUI DragOut**：v2 称 DragOut 为"自研"→ 改为 CPUI 0.4.x 官方提供 DragOut（files/files_later，0.4.1 起），并注明 A 未能本轮复抓 docs.rs。
4. **7-Zip 平台**：v2 写"无 macOS/Linux GUI"需精确为"官方仅 console 版（Linux/macOS）；GUI 仅 Windows"。
5. **Bandizip**：v2 的"标准版含广告"改用版本对比页（去除广告 标准 ❌/专业 ✅）为 A 级证据，并补充解压线程 16/64/32 限制。
6. **BetterZip**：更新为官网完整能力（CLI、原地编辑、AES-256、密码管理器、30 天试用无订阅、$35）。
7. **zstd 许可**：保持 crates.io BSD-3-Clause（v2 已改）；`zstd-safe` 许可字段待逐 crate 核。
8. **`rar` 0.6.2**：补 MIT 许可、仅解压、不成熟。

## 4. 结论与流程状态

- **B v1 总体判断**：覆盖面与证据意识良好（11+ 竞品、官方定价/许可分层、轶事证据隔离、待验证清单）；但存在 **6 项 P1**（BetterZip 行多处错误、Keka 误标开源、liblzma 误读、bzip2 后端相反且缺 lzma-rust2/lz4_flex、RAR 创建绝对化、zip 修复下限与 opt-in 缺口/rar 许可）与若干 P2。按现状**不建议直接定稿**，修订并关闭 P1 后可进入复审。
- **tech-research 总体判断**：选型方向（CPUI 主选 + 纯 Rust 压缩栈 + 7z 唯一默认写入 + RAR 只读）合理且有退路；但 **6 项 P1**（bzip2 后端与许可表、rars 默认 write、zip >=9.0.5/opt-in/AES 读取、RAR 读取作为替代门槛、默认 C 边界 CI）须在并入主设计前修正；S-9/S-10/S-12 验收标准与证据路径需可度量、可移植。
- **任务状态**：task-1 completed；task-5 因 task-4 未完成暂不可 claim（blocked_by=["task-2","task-4"]）；本文件为 task-5 的 B v1 + 技术预研部分，待主设计提交后追加 §2.3 并 claim/完成 task-5，届时向 Lead 报告。
- **下一步**：① 等 `docs/design` 主设计 v1 提交；② 依据评审员复审意见将 A 文档修订为 v3；③ 不合并任何分支（合入由评审员完成）。

## 5. 本轮新增/复核的证据链接（访问日期 2026-12-30，A 级）

| # | 证据 | 链接 | 用于 |
|---|---|---|---|
| 1 | Bandizip 版本对比页（标准/专业 ¥199/企业 ¥133 台；线程 16/64/32；去广告标准 ❌；标准版可商用） | https://www.bandisoft.com/bandizip/help/edition-comparison/ | B-P2-5、A v3 |
| 2 | Bandizip 官网（v8.03 2026-12-20；压缩/解压格式；Pro 功能） | https://www.bandisoft.com/bandizip/ | B-P2-5、B-P2-7 |
| 3 | BetterZip 官网（$35、30 天试用、无订阅；CLI、原地编辑、AES-256、密码管理器） | https://macitbetter.com/ | B-P1-1 |
| 4 | 7-Zip 下载页（26.06 2026-11-06；Linux/macOS 仅 console） | https://www.7-zip.org/download.html | B-P2-7 |
| 5 | crates.io bzip2 0.6.1（default=libbz2-rs-sys；features） | https://crates.io/api/v1/crates/bzip2 | B-P1-4、D-P1-1 |
| 6 | crates.io libbz2-rs-sys 0.2.8（纯 Rust；许可字段 bzip2-1.0.6） | https://crates.io/api/v1/crates/libbz2-rs-sys | B-P1-4、D-P1-2 |
| 7 | crates.io liblzma 0.4.9（"Rust bindings to liblzma … forked from xz2"） | https://crates.io/api/v1/crates/liblzma | B-P1-3 |
| 8 | crates.io rars 0.13.6（Apache-2.0；default 含 write；读取/提取/写入/修复） | https://crates.io/api/v1/crates/rars | B-P1-5、D-P1-3 |
| 9 | crates.io rar 0.6.2（MIT；仅提取、nom 实现、19 次下载） | https://crates.io/api/v1/crates/rar | B-P1-6 |
| 10 | RustSec-2026-0548（>=9.0.5；opt-in header consistency） | https://rustsec.org/advisories/RUSTSEC-2026-0548.html | B-P1-6、D-P1-4 |
| 11 | RustSec-2026-0545（AES 条目读取，>=9.0.0） | https://rustsec.org/advisories/RUSTSEC-2026-0545.html | B-P1-6、D-P1-4 |
| 12 | RustSec-2026-0368 / 0369 / 0547 | https://rustsec.org/advisories/RUSTSEC-2026-0368.html · …/RUSTSEC-2026-0369.html · …/RUSTSEC-2026-0547.html | D-P1-4 |
| 13 | crates.io zstd 0.14.6（BSD-3-Clause；rust-backend） | https://crates.io/api/v1/crates/zstd | B-P1-4、D-P1-6 |
| 14 | crates.io lzma-rust2 / lz4_flex（纯 Rust） | https://crates.io/api/v1/crates/lzma-rust2 · https://crates.io/api/v1/crates/lz4_flex | B-P1-4 |
| 15 | rustsec.org 公告索引页（多条 zip 公告聚合） | https://rustsec.org/advisories/ | B-P1-6 |

> 未能复抓/复验：apps.microsoft.com BreeZip 页（JS 渲染仅返回标题）；rars README raw、CPUI CHANGELOG raw（ECONNRESET）；WinRAR rarlab 价格页与 EULA（本轮未抓，沿用 B [E18]）；NanaZip Sponsor Edition 价格；Keka 许可。

## 6. 评审员复审结论与 v3 补遗（2026-12-30）

### 6.1 对评审员复审（`review/r1-re-review-a.md` @ 8e0110f）的回应

- **结论**：复审判定 A v2 的 P1-1..P1-6、P2-1..P2-10 全部关闭、通过；遗留 **N1（P2，不阻断）**：`competitor-analysis.md` 中「RustSec 修复均为 ≥9.0.0 口径」不准确。**采纳**，v3 已修正为：2026 年除 RUSTSEC-2026-0548（**修复 >=9.0.5**）外为 >=9.0.0；RUSTSEC-2025-0168 为 **>=2.3.0**；安全下限 **>=9.0.5**，本项目锁 `zip` **9.10.1**（2026-12-22 发布）。同步更新 §1.2 J6、§8.2-4、§11.1 解压安全行、§12 E35/E56。
- **补充事实（E56）**：RUSTSEC-2026-0548 的修复是 **opt-in** 头一致性校验（`ZipStreamReader::enforce_header_consistency(true)`、`ZipReadOptions::enforce_header_consistency(true)`、`ZipArchive::validate_header_consistency()`），默认关闭，仅升级不改变默认行为；RUSTSEC-2026-0545 属 `aes-crypto` 的 AES 条目**读取**路径（HMAC 仅在达到声明压缩大小后校验；截断/空条目被接受），修复 >=9.0.0；0547 仅影响 `legacy-zip` 特性且修复 >=9.0.0。均已写入 §8.2-4 与 §11.1 缓解。
- **对架构师/技术调研的传达**：§6.2 的 bzip2 证据与复审转述的架构师说法相反，需以 crates.io 元数据为准（见 6.2）；建议架构师在 PoC 中直接运行 `cargo tree -e features` 核验，不要仅凭特性名。

### 6.2 bzip2 后端与 zip 特性映射（证据更正，供架构师与 B 采用）

**事实（crates.io API 2026-12-30，E53/E54；A 级）**：

- `bzip2` **0.6.1**（2025-10-16，MIT OR Apache-2.0，MSRV 1.82，仓库 trifectatechfoundation/bzip2-rs）：`default = ["dep:libbz2-rs-sys"]`——**默认后端是纯 Rust 的 `libbz2-rs-sys`**；`bzip2-sys` 为可选 C 后端（`bzip2-sys = ["dep:bzip2-sys"]`；`static = ["bzip2-sys?/static"]`）。
- `libbz2-rs-sys` **0.2.8**（2026-12-15）：纯 Rust 移植（约 5.4k 行，仓库 trifectatechfoundation/libbzip2-rs），crates.io 许可字段为 **bzip2-1.0.6**（分发需带 bzip2 许可文本，具体义务待法务）。
- `zip` **9.10.1** 特性：`bzip2 = ["bzip2/default"]` → **纯 Rust**；`bzip2-rs = ["bzip2/bzip2-sys"]` → **C**（特性名易误导）；`zstd = ["dep:zstd"]` → **C（zstd-sys）**；`zstd-rs = ["zstd/rust-backend"]` → 纯 Rust 后端存在（成熟度待验证）；`lzma`/`xz` → `lzma-rust2`（依赖 **^0.26.0**）；`default` 中除 `zstd` 外均为纯 Rust。
- `zstd` **0.14.6**（2026-12-22）：crates.io 许可字段 **BSD-3-Clause**（v2 中「MIT/Apache 待验证」已更正）；默认 C 后端。
- `liblzma` **0.4.9**（2026-10-19，MIT OR Apache-2.0，MSRV 1.85，仓库 portable-network-archive/liblzma-rs）：描述「Rust bindings to liblzma … forked from xz2」，features 含 `liblzma-sys`/`bindgen`/`static`/`parallel` → **C 绑定确认**。
- `lzma-rust2`：最新 **0.27.0**（2026-12-20，Apache-2.0），但 `zip` 9.10.1 依赖 **^0.26.0**（0.x caret 不跨 minor）；若 `sevenz-rust2` 0.30 依赖 0.27，则可能出现两版本并存（`cargo tree -d` 检查）。
- `rars` **0.13.6**（2026-12-22，Apache-2.0，MSRV 1.89，bitplane/rars，2026-05-13 首发，累计下载 311,417，约 17.8 万行 Rust）：默认特性 `write,parallel,recovery,encryption,cjk-names`——**默认包含写入**；仅作读取须 `default-features = false`，且独立 RAR 写入的法务风险未评估。`rar` **0.6.2**（2026-12-28，MIT，仅提取，19 次下载）。

**与复审转述的差异**：复审信息项称「架构师 tech-research 已用 zip 9.10.1 源码包 Cargo.toml 证明 bzip2 特性启用 bzip2/default(C)、bzip2-rs 实际启用 bzip2/bzip2-sys(C)，bzip2 0.6.1 仅 bzip2-sys 后端」——**前两句与 E53 的 crates.io 元数据相反**（`bzip2/default` 经 `libbz2-rs-sys` 为纯 Rust；`bzip2-rs` 为 C），第三句「仅 bzip2-sys 后端」也被 `bzip2` 0.6.1 的 `default = ["dep:libbz2-rs-sys"]` 否定。可能的解释：`libbz2-rs-sys` 在 zip 的 `bzip2` 特性下仍会走 `bzip2-sys`？不，`bzip2-sys` 需显式特性。**建议以 `cargo tree -e features -i libbz2-rs-sys` 或读取实际解析的 bzip2 0.6.1 Cargo.toml 为最终判据**，并回填主设计 §4.1/§5（当前「zstd 0.14.6(C) + bzip2 0.6.1(C)」口径会夸大 C 边界；应为默认 C 仅 zstd，可选 C++ 为 unrar）。

### 6.3 对架构师 tech-research v1 的补遗意见（主设计落地时核对）

- **P1（须改）**：默认 C 依赖边界应按 6.2 更正；`rars` 默认 `write` 必须在任何读取方案中显式关闭并标注法务；`zip` 安全下限改为 **>=9.0.5** 且显式启用 0548 校验（默认关闭）；RAR 读取作为「替代 Bandizip」的门槛应保留为可选 feature（不是默认关闭而缺失）；CI 需 `cargo tree` 断言默认构建的 C 依赖清单（zstd-sys 与可选 unrar-sys），`cargo tree -d` 检查 lzma-rust2 0.26/0.27 并存。
- **P2（建议）**：明确 S-10（RAR 替代实验）成功/失败判据与回退（unrar 0.5.8）；S-12 基线量化；S-9「无法接受」的触发器与阈值；7z 许可措辞区分 7-Zip 组件（LGPL + unRAR restriction）与 crates（Apache/MIT）；本地绝对路径（R-01/A-01）改相对/文档内链接；`sevenz-rust2` 仓库字段与公开 URL 不一致标注；`unrar-sys`/`liblzma` C 绑定许可文本补证（`unrar` 0.5.8 后 `unrar-sys` 许可待核；liblzma C 库 0BSD 待法务复核，勿把 crate 的 MIT/Apache 当成 C 库许可）。
- **A 级新增证据**：E51 Bandizip 版本比较页支撑「免费不含去广告/修复/预览，线程分层」的差异化论证；E52 7-Zip 仅 Windows GUI 支撑跨平台机会；E49 BetterZip 证明「包内原地编辑 + 密码库 + CLI」在 macOS 闭源竞品已是成熟能力，O3 不宜以「包内编辑」为独家卖点。

### 6.4 文件与提交

- 修订文件：`docs/analysis-a/competitor-analysis.md`（v3，新增 E49–E59、更新 E35/E40/E41/E42、§13 v3 行）与 `docs/analysis-a/review-notes.md`（本节）。
- 状态：**不合并任何分支**（合入由评审员操作）；待主设计 `docs/design` 落地（02–05 文档）后在 `review-notes.md` 追加 §2.3 主设计交叉评审并 claim/complete task-5。
