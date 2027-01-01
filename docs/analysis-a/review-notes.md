# 交叉评审意见（分析员 A）

> 更名注（2026-12-31）：原文产品工作代号 Kestrel 已于 2026-12-31 正式定名为 **Tuckvyn**，产品名与标识已统一替换；评审意见内容与日期不变。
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

### 2.3 主设计 v1 评审（已完成，见本文件 §7）

> `docs/design` @ `74172a0`（00–05 + README + REVISION v1.1 + tech-research v1.3）的交叉评审已追加为 **§7**：0 P0、4 P1（性能主基线口径、zip `deflate`/zopfli/zlib-rs 与 lzma-rust2 0.26/0.27 并存、编码默认策略与"中文名正确"定位冲突及编码语料缺失、GUI 退路 T2 与拖出降级冲突及 egui 无 GPU 前提）、8 P2。原 2.3 占位文字保留于 git 历史。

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

**与复审转述的差异（按评审员 A-R3-P3-1 更正措辞）**：复审信息项称「架构师 tech-research 已用 zip 9.10.1 源码包 Cargo.toml 证明 bzip2 特性启用 bzip2/default(C)、bzip2-rs 实际启用 bzip2/bzip2-sys(C)，bzip2 0.6.1 仅 bzip2-sys 后端」——**第一句有误**（`bzip2/default` 经 `libbz2-rs-sys` 为纯 Rust）；**第二句正确**（`bzip2-rs` → `bzip2/bzip2-sys` → C）；第三句「仅 bzip2-sys 后端」有误（`bzip2` 0.6.1 的 `default = ["dep:libbz2-rs-sys"]`，C 后端 `bzip2-sys` 为可选）。**以 `cargo tree -e features -i libbz2-rs-sys` 或实际解析的 bzip2 0.6.1 Cargo.toml 为最终判据**；主设计 04/tech-research v1.3 已按纯 Rust 口径统一（2026-12-30 复核，见 `review-notes.md` §7.3）。

### 6.3 对架构师 tech-research v1 的补遗意见（主设计落地时核对）

- **P1（须改）**：默认 C 依赖边界应按 6.2 更正；`rars` 默认 `write` 必须在任何读取方案中显式关闭并标注法务；`zip` 安全下限改为 **>=9.0.5** 且显式启用 0548 校验（默认关闭）；RAR 读取作为「替代 Bandizip」的门槛应保留为可选 feature（不是默认关闭而缺失）；CI 需 `cargo tree` 断言默认构建的 C 依赖清单（zstd-sys 与可选 unrar-sys），`cargo tree -d` 检查 lzma-rust2 0.26/0.27 并存。
- **P2（建议）**：明确 S-10（RAR 替代实验）成功/失败判据与回退（unrar 0.5.8）；S-12 基线量化；S-9「无法接受」的触发器与阈值；7z 许可措辞区分 7-Zip 组件（LGPL + unRAR restriction）与 crates（Apache/MIT）；本地绝对路径（R-01/A-01）改相对/文档内链接；`sevenz-rust2` 仓库字段与公开 URL 不一致标注；`unrar-sys`/`liblzma` C 绑定许可文本补证（`unrar` 0.5.8 后 `unrar-sys` 许可待核；liblzma C 库 0BSD 待法务复核，勿把 crate 的 MIT/Apache 当成 C 库许可）。
- **A 级新增证据**：E51 Bandizip 版本比较页支撑「免费不含去广告/修复/预览，线程分层」的差异化论证；E52 7-Zip 仅 Windows GUI 支撑跨平台机会；E49 BetterZip 证明「包内原地编辑 + 密码库 + CLI」在 macOS 闭源竞品已是成熟能力，O3 不宜以「包内编辑」为独家卖点。

### 6.4 文件与提交

- 修订文件：`docs/analysis-a/competitor-analysis.md`（v3 → v3.1，见 §7 与文档 §14）与 `docs/analysis-a/review-notes.md`（本节与 §7）。
- 状态：**不合并任何分支**（合入由评审员操作）；v3.1 已追加 §7 对主设计 v1 的交叉评审并 claim/complete task-5。

---

## 7. 对主设计 v1（`docs/design` @ `74172a0`）的交叉评审意见（2026-12-30）

> 审阅范围：`README.md`、`00-prd.md`、`01-mvp.md`、`02-architecture.md`、`03-security-and-formats.md`、`04-tech-selection.md`、`05-roadmap-and-testing.md`、`REVISION.md`（v1.1）、`tech-research.md`（v1.3）。已关闭的 D-* 条目不再重开。级别：**P0** 阻断定稿；**P1** 定稿前须改；**P2** 建议修。证据：E60–E63（A 级，2026-12-30 抓取，见 `competitor-analysis.md` §14）；zip 9.10.1 `Cargo.toml`（A 级，<https://docs.rs/crate/zip/9.10.1/source/Cargo.toml>，2026-12-30 抓取）。

**总体判断：P0 = 0 项；P1 = 4 项；P2 = 8 项。** 主设计 v1 结构完整、bzip2/zstd/RAR/C 边界已按 A v3 口径统一，AC↔S 映射、参考环境、基准协议与降级路径基本可执行；下列 P1 均为"文字/表格口径"修订即可关闭，不需要新增实验（仅 P1-2 需一次 `cargo tree` 解析核对，P1-3 可二选一：补检测规则或删卖点）。

### 7.1 P1（须在定稿前修）

**A-D-P1-1 性能主基线未写死、绝对下限与相对门槛无优先级（`01-mvp.md` AC-Q-02 L147；`05-roadmap-and-testing.md` §2 S-12、§4.3、§3；`02-architecture.md` §3 L88）**
- 问题：AC-Q-02 写「DEFLATE 解压 ≥150 MB/s 且 ≥同机 7-Zip 26.06 的 70%」「7z LZMA2 解压 ≥30 MB/s 且 ≥70%」「DEFLATE 压缩 ≥同机 60%」——未写明比较对象是 7-Zip 单线程还是默认多线程；压缩门槛的「≥同机 60%」省略了基准对象。05 §4.3 已承认「7z CLI 用 -mmt 默认 vs 我们默认单线程需注明（公平性）——同时给出 7-Zip 单线程/多线程两组数据并标注」，但门槛文字仍歧义 → S-12/AC-Q-02 不可判定。其次，150/30 MB/s 绝对下限与 70%/60% 相对门槛的优先级未定义（一个满足一个不满足算过否）。再次，2 GiB 混合集含 0.5 GiB 已压缩媒体，"≥150 MB/s"未指定按全文还是文本子集统计。最后，Bandizip 官方帮助确认其提供多核压缩与并行解压（E60/E61，A 级），竞品以多线程为卖点，而我方 P0 默认单线程流式（02 §3）——「替代 Bandizip」的性能叙事边界需写明。
- 关闭条件：① AC-Q-02 与 S-12 写明主比较对象（建议 `7z a/x -mmt=1` 单线程为门槛；多线程仅作对照不设门槛，或列为 P1 目标）；② 写明优先级（建议两者均须满足才算 S-12 通过，AC-Q-02 注「任一不满足即未达」）；③ 每项指标写明数据集子集与计算口径（全文/文本/随机；解压后字节/墙钟），S-12 报告冻结；④ 05 §3/§6 增一行「P0 单线程 vs Bandizip 多核/并行：P1 评估 ZIP 条目级并行（store/deflate）或压缩分块并行」，00 §3.3 写明「替代 Bandizip」不含并行性能对等。
- 证据：E60/E61（A）；设计内部文本（A）。

**A-D-P1-2 `zip` 的 `deflate` 特性实际带入 zopfli 与 flate2/zlib-rs，与 04「禁 zopfli」「flate2 默认 miniz_oxide」冲突；lzma-rust2 单版本策略与 zip 的 `^0.26.0` 依赖冲突（`04-tech-selection.md` §2 L102、§3 L119/L128/L204、L95；`REVISION.md` §4；`05-roadmap-and-testing.md` S-11/§4.6）**
- 事实（A 级，docs.rs zip 9.10.1 `Cargo.toml`，2026-12-30）：`deflate = ["deflate-zopfli", "deflate-flate2-zlib-rs"]`；依赖 `zopfli ^0.8.3`（optional）、`flate2 1.1`（optional, default-features=false）、`lzma-rust2 ^0.26.0`（std,encoder,optimization,xz）。因此：启用 `deflate` 必然把 zopfli 与 flate2（zlib-rs 后端，上游自述纯 Rust，需 S-8/S-11 复核）编入依赖树——04 L102「**禁 `bzip2-rs`、`bzip2-sys`、`legacy-zip`、`zopfli`（P0 不开最高档）**」若被理解为"不在依赖树"则不可能成立（只能"不使用其压缩级别/编码路径"）；"flate2 默认 miniz_oxide"只适用于我方直接依赖的 flate2（单流 gz），zip 的 deflate 路径实际经 flate2/zlib-rs。其次 zip 9.10.1 依赖 `lzma-rust2 ^0.26.0`，与我方直锁 `^0.27` 不兼容，`cargo tree -d` 必然出现 0.26.x 与 0.27.x 两份；`REVISION.md` §4 称"已采纳（04 §3.1 锁单一版本策略 `cargo tree -d` 检查）"，但 04 中既无 §3.1 小节也无"单版本策略"文字（grep 无"单版本|cargo tree -d"，仅 L119 写 0.27.0）——文档与实测不符。
- 关闭条件：① 04 L102 改为可执行表述：「`deflate` 特性会编译 zopfli 与 flate2/zlib-rs（纯 Rust，S-8 复核）；P0 不使用 zopfli 最高档；禁的是 C 后端 crate（bzip2-sys、zstd-sys[pure-rust 档]、unrar-sys、7z C++）」，L95 的 L0 列表与 L102 统一；② 04 §3 增注：「zip 9.10.1 → lzma-rust2 ^0.26.0（解析 0.26.x），我方直锁 0.27 用于 sevenz-rust2 → 预期两份并存；S-11 给出 `cargo tree -d` 期望输出并评估体积/审计成本，或将直锁版本对齐 0.26 并核对 sevenz-rust2 兼容」；③ 05 S-11/§4.6 的 CI 断言禁止对象写成 crate（bzip2-sys/zstd-sys/unrar-sys），zopfli 只断言"不在默认压缩调用路径"（代码审查/API 枚举），见 A-D-P2-8；④ REVISION §4 指向真实存在的章节并同步结论。
- 证据：A 级 <https://docs.rs/crate/zip/9.10.1/source/Cargo.toml>（2026-12-30，HTTP 200）；`tech-research.md` v1.3 已记 `^0.26` 但 04 未落地。

**A-D-P1-3 编码默认策略与「中文文件名正确」定位冲突；05 缺编码语料（`03-security-and-formats.md` §4 L200；`01-mvp.md` §3 #1、AC-F-06；`00-prd.md` §2 定位；`REVISION.md` D-P2-10）**
- 事实：03 §4 读 ZIP：bit11→UTF-8；未置位且合法 UTF-8→UTF-8；否则默认 **CP437**，"不自动猜 GBK"；仅 UI 可切 GB18030/GBK（P1 记设置）。这意味着中文 Windows 下由资源管理器/旧工具生成、未置 bit11 的 GBK/CP936 文件名 ZIP 默认显示 CP437 乱码——与 00/04「中文文件名正确」价值主张直接冲突（用户须先手动切换编码）。Bandizip 官方帮助《如何解决无法自动检测代码页》（E62，A 级，2026-12-30，HTTP 200）：自动检测按 DOS 代码页估算，**不保证 100% 准确**，短文本或相近文本易出错；页面含 Windows 与 macOS 截图，说明自动检测+可切换是竞品已有能力与已知边界。另 REVISION D-P2-10 称"编码样本见 05"，但 05 §4.3 数据集只有混合集/10k 小文件/100k 条目/1 GiB 单文件，无编码语料。
- 关闭条件：① 03 §4 改为"默认启发式自动检测 + 一键切换 + 显示编码来源"：顺序建议 bit11→严格 UTF-8→高置信 GB18030/GBK（仅当整名可解码且无控制符/替换符，可加 CJK 比例阈值）→CP437，阈值与规则可测；若团队仍决定不自动检测，则 00/04 定位删除"中文文件名正确"强主张并改为"可切换编码还原（P1）"，不得在对外叙事中使用该卖点；② 05 §4.3 增"编码语料"（GBK/GB18030/Shift_JIS/EUC-KR/CP437，含/不含 bit11，1–3 字符短名、中英混合、同包多编码、非法 UTF-8），并在 AC-F-06 或新 AC-F-xx 给出可判定阈值（如高置信样本默认显示正确 ≥95%，手动切换 100% 还原原始字节；阈值由产品/测试冻结）；③ 语料与样本来源在 05 §4.4 登记（保证不侵权）。
- 证据：E62（A）；Bandizip 另有《ZIP格式的UTF-8文件名》帮助页（E01/E63 目录）。

**A-D-P1-4 GUI 退路触发 T2 与拖出降级 K-4/S-4 处置冲突；egui 退路未验证"无 GPU/远程桌面"前提；T4 易误报（`04-tech-selection.md` §1.2 L48–56、§1.3 T2/T4、§1.4 K-4 注；`05-roadmap-and-testing.md` §2 S-4、§3）**
- 问题：T2 把"拖入/拖出、文件对话框、右键菜单、100k Table 性能不达标"一律列为"启动退路评估"，退路动作"切第一退路 egui"；但 K-4 注/S-4 后果写"若拖出不可行，P1 拖出改为解压到临时目录+打开"，不触发换框架。同一事实两种处置，S-4 出结论时团队无所适从；且 egui 自身也不内建到文件管理器的虚拟文件拖出（需平台适配 crate），换 egui 未必解决 K-4，却把"纯 CPU 自绘（无 GPU 依赖）"前提改为 GPU 立即模式（VDI/RDP/软件渲染风险），04 §1.2 未写此代价。T4"仓库 30 天无提交"对 1 个月大的单人项目易误报（发布间隙也会触发），且未说明 30 天从何时起算。
- 关闭条件：① 04 §1.3 拆 T2 为 T2a（Table/对话框/菜单/IME/渲染/拖入不可用 → 启动 egui 评估）与 T2b（仅拖出不可用 → 执行 K-4 降级并在 01 对应 P1 AC 写明降级验收；不触发换框架，除非拖入也不可用）；② T4 改为"30 天无提交 **且** 无 release **且** 我方 issue 无回应"，并写明从最后一次提交/回应起算；③ 04 §1.2/§1.3 增"egui 退路代价"一行：GPU/软件渲染（M0 迁移 Spike 在无 GPU 的 Windows VM/软件 OpenGL 上验证 egui 启动与列表性能；不通过则该退路不成立）+ 拖出仍需平台 crate；④ 05 §2 S-4 与 §3 退路表同步上述判定。
- 证据：04/05 内部文本（A）；egui GPU 依赖属公开事实（B，待 Spike 验证）。

### 7.2 P2（建议修，不阻断定稿）

**A-D-P2-1 RAR 路径 2（opt-in unrar）的"可发现性"未定义（`01-mvp.md` §3 #3 L86；`00-prd.md` H4；`04-tech-selection.md` §5；`05-roadmap-and-testing.md` S-10）** — 路径 2 "不进默认二进制/安装器、用户显式勾选"；若触发，默认安装不含 RAR 读取，而 RAR 是替代 Bandizip 的核心场景。关闭条件：01 §3 #3/§4 增 AC（路径 2 时安装器/首启/打开 RAR 明确提示"RAR 由可选组件提供"，一键打开安装入口并展示 UnRAR 许可文本；不得显示"不支持此格式"误导）+ 00/05 写明该路径下 P1 仍须 RAR 可读才称"替代日常"。

**A-D-P2-2 Bandizip 行为对照清单不完整（`01-mvp.md` §3 仅 10 项；`00-prd.md` §2）** — 官方帮助目录（E63，及 E60–E62 页面侧栏）中多项常见行为未映射到 P 级：智能解压（auto_dest，按包名建夹/避免嵌套）、自动展开文件夹树、回收站删除、压缩被占用文件、安全备份（backup）、设置导出/导入、主题、自定义文件名、多压缩包批量检测。关闭条件：01 §3 增"Bandizip 官方帮助能力 → P 级/不做"对照（至少覆盖上述各项并给"不做"理由）。

**A-D-P2-3 README 与正文口径漂移（`README.md` 第 7–9 行、Q4/Q5 及"截至 v1"标题）** — 仍写"zip 9.10.1，>=9.0.0 下限"（04 已统一 ≥9.0.5 + 0548 opt-in）、"bzip2 是否存在纯 Rust 后端未定"（已核实默认纯 Rust）、"分析员 A 的 H1"（A v3 已降级为待验证假设）。关闭条件：同步为 v1.1 口径，Q4 删除 bzip2 项或标"已核实"。

**A-D-P2-4 文档引用与书写残留（`05-roadmap-and-testing.md` §6 R-5 的 `six`；`REVISION.md` §4 的 "04 §3.1"/"04 §4.1、§5"；`04-tech-selection.md` L95 把 zopfli 列在"L0 纯 Rust 默认"而 L102 写"禁 zopfli"）** — 关闭条件：R-5 删 `six` 或改真实 crate 名（`zip`/`rars`）；REVISION 引用改真实章节（04 §2/§3/§5、tech-research §2）；L95/L102 统一（随 A-D-P1-2）。

**A-D-P2-5 RSS 与帧率口径（`01-mvp.md` AC-Q-03 L148；`05-roadmap-and-testing.md` S-1；`04-tech-selection.md` K-2）** — S-1「<200 MB（100k 列表原型目标）」与 AC-Q-03「峰值 ≤300 MB（浏览/解压 1 GiB，100k 列场景）、空闲 ≤150 MB」对象不同；建议 AC-Q-03 加注"解压 1 GiB 场景峰值以 S-1 列表目标校准后冻结"，避免误读为矛盾；04 K-2「≥55 FPS」与 S-1/AC-Q-01「P99 帧 ≤16.7 ms」统一为后一口径。

**A-D-P2-6 S-9 统一"失败率>0"触发过于一刀切（`05-roadmap-and-testing.md` §2 S-9；`03-security-and-formats.md` §1.2；`04-tech-selection.md` §4）** — 7z 读方法 P0 集合若某冷门方法单样本失败，现文字"失败率>0 → 记录 + 降 P1 或评估 C++"可能导致整个 7z 写入 P0 被一票否决或诱入 C++。关闭条件：S-9 写明"P0 必需方法（LZMA2/DEFLATE）任一失败 → 7z 写入 P0 条件不满足；其他方法失败 → 仅该方法降 P1 并同步 03 §1.2 与 AC-F-02/03，不触发整体 C++ 评估；数据损坏/静默错误一律阻断"。

**A-D-P2-7 同盘暂存根对网络盘/同步盘的边界未列入环境矩阵（`03-security-and-formats.md` §3.5 L165/L172；`05-roadmap-and-testing.md` §4.2/§4.4）** — `.tuckvyn-partial-<task_id>` 出现在目标目录（云同步/版本控制目录会被同步/索引；SMB/NFS 上隐藏语义不保证）；若目标在 SMB/NFS 上 `openat/O_NOFOLLOW/renameat`/句柄相对改名不完整，安全管道可能无法工作却未测试。关闭条件：05 §4.2/§4.4 增"网络盘（SMB，至少一例）"条款：检测到网络文件系统 → 明确提示暂不支持安全解压或仅解压到本地，不得静默降级；03 §3.5 加一行"暂存根对同步盘可见性已知限制（UI 不承诺目标目录不出现该隐藏目录）"。

**A-D-P2-8 CI 断言对象（crate vs feature）措辞（`05-roadmap-and-testing.md` §4.6 `assert-no: [bzip2-sys, unrar, libunrar, legacy-zip]`、AC-P-01）** — `legacy-zip`、`bzip2-rs` 是 zip 的 feature 不是 crate；`unrar` 是 crate，`unrar-sys` 才是 C 绑定。关闭条件：断言拆为"crate 断言（`cargo tree -e features -i <crate>`：bzip2-sys、zstd-sys[pure-rust 档]、unrar-sys、7z C++ 不存在）"与"feature 断言（`cargo tree -e features`/`cargo metadata`：未启用 legacy-zip、bzip2-rs；`deflate` 的 zopfli/zlib-rs 属预期，见 A-D-P1-2）"两组并附预期输出样例。

### 7.3 已核对一致、无需重提

- bzip2 口径（默认纯 Rust `libbz2-rs-sys`；zip `bzip2` 纯 Rust、`bzip2-rs` 为 C）在 03/04/tech-research v1.3 已统一，与 A v3 E53/E54 一致。
- `rars` 仅读须 `default-features=false` 且不含 write（04 §5、03 §2.2、05 S-10）；UnRAR 字面义务 + 保守合规政策、默认不引入任何 UnRAR 派生代码（03 §2.2）。
- 7z 写 P0 带 S-9 条件、RAR 读 P1 且不静默砍掉、判据与退路（egui→Iced→Tauri）及迁移隔离（`tuckvyn-app` 不暴露 CPUI 类型）结构完整。
- K-1..K-7 ↔ S-1..S-13 映射、05 §4.2 参考环境、§4.3 基准协议（3 次中位数/冷热缓存/固定级别/参考机/数据集）已具备可复现框架（只差门槛文字写死，见 7.1-1）。
- 长尾格式（ISO/CAB/LZH/WIM/ALZ/EGG 等）已在 03 §1 表列"不做/P2 评估"、01 §3 #4 明确"其余明确报错"，范围边界成立。

### 7.4 结论与定稿门槛

- 定稿门槛建议：7.1 四条全部关闭 + README 口径同步（7.2-3）；其余 P2 登记到 `REVISION.md` §5 待验证项，不阻断定稿。对评审员 A-R3 的回应：**A-R3-P2-2 已于本节完成**（逐条列 04/05 与 02/03 的主设计意见，含 P0 范围/S-9/S-10/CPUI 锁版本）；A-R3-P1-1、P2-1、P3-1 见下一提交对 `competitor-analysis.md` v3.1 与 §6.2 的修订。
