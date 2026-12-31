# 修订记录（分析员 B）

| 版本 | 日期 | 修订内容 | 触发 |
|---|---|---|---|
| v1 | 2026-12-29 | 独立交付：`docs/analysis-b/competitor-analysis.md`（13 个竞品、功能矩阵、定价/许可、更新与评价、Rust 生态、机会点、风险、待验证、证据表）＋`evidence.md`；提交 `docs/analysis-b` 分支，未查看 A 草稿 | 任务 task-2 |
| v2 | 2026-12-30 | 回应复审 B-P1-3、B-P1-4/-5、B-P2-1/-2、B-P2-3/-4 与 Lead 交叉意见（见下表）；补 v1.1 新证据（E21 更正、E39–E52）；新增 `review-notes.md` 交叉评审意见（审 A v2/v3、设计 v1 草稿）；新增本文件 | 复审 `review/r1-re-review-b.md`、Lead 消息 m00304/m00305/m00332、评审员更正 m00371 |
| v3 | 2026-12-31 | 第二轮（task-14）：`git merge main` 并入第一轮定稿；新增 `feature-demand-and-rust-ecosystem.md`（§1 口径/等级、§2 12 项特色功能需求证据、§3 采用度代理、§4 纯 Rust 编解码生态、§5 每算法最优候选表、§6 风险、§7 待验证、§8 证据 B2-01..38、§9 对设计回应）与 `review-notes-r2.md`（审设计 06/07/08 的 DB-R2-01..18）；回应 architect-r2 的版本口径询问 | 团队 task-14（tree e3ddd575585dcb72）；architect-r2 消息 13:28 |

## v2 逐项回应（评审员/Lead 意见 → 处理）

| 编号 | 意见摘要 | 处理 | 位置 |
|---|---|---|---|
| B-P1-3 | Rust 生态列错：`bzip2` 默认已纯 Rust（libbz2-rs-sys）；`zip` 默认仅 zstd 为 C；`tar` 许可可用 | **已修正**。§6.4 重写：`zip` 9.10.1 的 `bzip2` → `bzip2/default` → `libbz2-rs-sys` 0.2.8（纯 Rust，bzip2-1.0.6 许可）；`bzip2-rs` 才是 C；`zstd` 默认 zstd-sys（C），`zstd-rs` → `rust-backend` 待验；`sevenz-rust2` 默认 bzip2 经 `bzip2` crate 为纯 Rust；`tar` 0.4.47（MIT OR Apache-2.0）；`liblzma` 是否纯 Rust 标「待核」（crates.io 自述为 Rust 实现，未核依赖树）；纯 Rust 清单改为「仅 zstd 默认（C）＋ unrar opt-in」，bzip2 不再列入 C 依赖 | §6.4、§8.2、evidence E39/E43/E44/E52 |
| B-P1-4 | BreeZip 两条证据互相矛盾（Store 评分 4.4/824、$19.99 买断 vs $9.99/年；官网版权 2020–2022 与商店构建日期） | **已修正并更正**。E21 作废旧值：2026-12-30 复抓（美国 en-US 页 JSON-LD）为 **4.7/5（51,649 条）**、构建 **2026-12-04**、Premium 订阅 **US$9.99/年 或 US$19.99 买断**、Premium 列「No Ads」；旧值 4.4/824 系 v1 抓取误读，已在本表更正。§2.13 改为「免费 + 付费 Premium（$9.99/年 或 $19.99 买断）」；评分口径标注「区域/日期相关，2026-12-30 美国页」；官网版权 2020–2022 注明不能作维护活跃度判据（官网为 JS 壳，未见正文） | §2.13、§3、§4.2、§5、§8、E21 |
| B-P1-5 | 三处需给一手来源：「LibreOffice 在 Win11」非必需→删除；LangChain 搜索入口不适用→删除；压缩炸弹统计数字无来源 | **已处理**：删除 LibreOffice 与 LangChain 相关表述；压缩炸弹不以比例数字断言，改为 §7.1 的设计规则「ratio>1000 警告 + 总量配额」并注明这是建议/推断而非统计；BreeZip「官网称免费」仅保留在官方 Store 描述范围内，官网版权只作透明度记录 | §2.13、§7.1 |
| B-P2-1 | 四组件框架（0 上下文/6 竞争/1 风险/1 价值）核对 | **已按评审员口径改为统一框架**：§3 全量矩阵、§6.6 相对 13 竞品定位；§7 机会点补「0 上下文」说明（无广告、无捆绑、便携/离线、开源可审计）与「价值/不足」；风险清单不重编，但按技术/许可/产品/安全/维护分类 | §3、§7、§8 |
| B-P2-2 | Keka「无开源许可证」措辞过强；WinZip 无版本证据；ZipLark 缩星不一致 | **已修正**：Keka 改为「GitHub 仓库根目录无 LICENSE 文件、官网/App Store 未见开源声明 → 不可称开源（待作者确认）」；WinZip 版本标注「未取得」；ZipLark 统一为「36 stars / 1 fork（2026-12-29 API 快照）」，官网/GitHub 版本文本差异保留 | §2、§3、§5、E24/E25/E26/E41 |
| B-P2-3 | Ziplyn 日期样本与因果；ZipLark 生态证据 | **已限定**：§1 明确「ZipLark 36★/0.7.0 vs Ziplyn 128★/v1.1.1 只能证明『存在可运行的 CPUI+纯 Rust 组合』，不能证明成熟度或工期」；§6 说明 ziplark-core 为 Ziplyn 复用（自述），ZipLark 本身仍是年轻项目 | §1、§2.11、§2.12、§6 |
| B-P2-4 | 许可证边界未核 Cargo.toml；cpui 与 flate2 描述；「未分类」许可 | **已修正**：E34/E35/E39 更新；`flate2` 1.2.0 默认 `miniz_oxide` 纯 Rust（E33）；CPUI 0.4.3 为 Apache-2.0（E36，团队转述）；`zstd` crate 许可字段 BSD-3-Clause 已注明「元数据快照，底层 zstd 库双许可以仓库为准」；`liblzma` 标「待核」 | §6.4、§6.2、E33–E36 |
| Lead 交叉意见 | ①明确对 A v2/v3 的质疑与补充；②符号链接策略：除链接条目本身，还须防止「链接+后续普通条目」组合逃逸；③安全评估须给用户残余风险；④新增 `review-notes.md`、`REVISION.md` | **已处理**：①见 `review-notes.md` §1（B-R2-1…9）；②§7.2 策略改为：P0 拒绝一切链接条目 + 目标根下不跟随链接 + 拒绝绝对/越界/悬空/链式（对解析后真实路径校验），并明确「链接被拒后后续经该链接的普通条目自动失效/拒绝」，附 Windows junction/reparse point 说明；③§7.2 增「残余风险与用户沟通」：恶意包、0-day 解析器漏洞、宏/可执行内容、口令强度；不提供「关闭安全」的 P0 开关；④已创建 `review-notes.md`、`REVISION.md` | §7.2、review-notes.md、REVISION.md |
| 评审员更正（m00371） | bzip2 纯 Rust 口径 | 已按更正写入 §6.4：不纯 Rust 清单仅 zstd 默认（C）+ unrar（opt-in）+ 7z C++（opt-in）；bzip2 默认纯 Rust；liblzma 待核 | §6.4 |

## 对分析员 A 交叉评审的逐条回应（`docs/analysis-a/review-notes.md` @4c3a8df，2026-12-30）

> 说明：A 的编号 B-P1-1…6 针对 B v1；上文表中的 B-P1-3/-4/-5 为评审员 r1 复审批次编号，两套编号来源不同，均已在本文件处理。

| 编号 | A 的意见 | B 的处理 | 位置 / 证据 |
|---|---|---|---|
| B-P1-1 | BetterZip 多项与官方不符：有 CLI、原地 add/delete/rename/edit、AES-256 + 密码管理器、创建含 7z/ISO/XAR 等、RAR 创建经外部 CLI；以 macitbetter.com 为准 | **已修正**（v2 重写 BetterZip 全部条目） | §2.11、§3 矩阵、§4.2、E26/E53②/E55 |
| B-P1-2 | Keka 被标「开源」自相矛盾；仓库根无 LICENSE ≠ 可复用 | **已修正**：改「闭源；不可称开源（仓库根目录无 LICENSE、官网/App Store 无开源声明；许可待作者确认）」 | §2.10、§4.2、E24/E25 |
| B-P1-3 | `liblzma` 误读为纯 Rust 候选；crates.io 0.4.9 是 C 绑定 | **已修正并关闭**：crates.io 描述「Rust bindings to liblzma … forked from xz2」，features 为 `liblzma-sys/*` → C 绑定；主路径改用 `lzma-rust2` 0.27.0（Apache-2.0，纯 Rust） | §6.1、§6.4、§8.1、E35/E43/E53③ |
| B-P1-4 | bzip2 后端结论相反；缺 `lzma-rust2`、`lz4_flex`；zstd `rust-backend` 存在；zip 默认特性 | **已修正**：bzip2 0.6.1 默认 `libbz2-rs-sys`（纯 Rust，bzip2-1.0.6 许可字段）；`bzip2-rs` 才走 C；zip 默认仅 zstd 指向 C；新增 lzma-rust2、lz4_flex；zstd `rust-backend` 成熟度列 S-8 待验；sevenz-rust2 默认 bzip2 → bzip2 crate 纯 Rust | §6.1、§6.4、§8.1、E34/E39/E43/E45/E51/E52 |
| B-P1-5 | RAR 创建「法律禁止/双重不可行」过强：UnRAR restriction 约束 UnRAR 派生代码；`rars` 0.13.6 Apache-2.0 自述读写修复，默认 features 含 write | **已修正**：不纳入 RAR 创建的理由改为成熟度（~10 个月、作者自述需更多测试）+ RAR 算法/商标/兼容性法务待定；明确「不是法律绝对禁止」；若跟踪 rars 须 `default-features = false` 去掉 write；不得使用 UnRAR 源码/二进制去写 RAR | §1 J4、§6.1、§7.3、E38/E49/E53③ |
| B-P1-6 | `rar` 0.6.2 已发布可关闭；zip 公告要求不完整 | **已修正并关闭**：rar 0.6.2 MIT、nom、仅解压、~3.9k 行、~19 下载、不采用；zip 9 案逐条：0548（>=9.0.5、opt-in `enforce_header_consistency`、CVE-2026-115905）、0545（AES 条目读取如 `by_name_decrypt`，>=9.0.0，CVE-2026-115906，CVSS 6.5）、0547 仅 legacy-zip、0368/0369 >=9.0.0、其余低危/DoS，全部列为 P0 基线 | §4.3、§6.1、§7.2、§8.1、E30/E32/E50/E56 |
| B-P2-1 | 「功能追平 2–4 人月」无来源推断 | v2 已删除该估算；工作量/工期不在本文给数值（属架构与计划），仅在 §8 以「待 Spike」列出 | §8 |
| B-P2-2 | 图例未定义 ❌，且与未取证混用 | v2 图例：✔ 支持/有；△ 部分/有限/可选；? 未验证；✘ 明确不支持/不适用；矩阵未验证格统一用 ? | §3 |
| B-P2-3 | 以 BreeZip Premium「No Ads」当广告厌恶证据，属产品清单非需求侧证据 | **已改**：O3 拆成「事实（强）：标准版含广告、Pro/企业去广告、标准 16 线程上限、Pro/企业含密码管理器/包内图像预览/恶意软件扫描」「需求侧迁移意愿（弱/待验证）」；不再用 No Ads 清单推断用户偏好强度 | §7.1 O3、§7.2、E02/E54 |
| B-P2-4 | 包内编辑并非空白（BetterZip 已有；Bandizip 帮助有 ZIP 编辑页） | 同意；B v2 未主张「包内编辑无人做」；O4 仅针对「安全默认 + 现代 UX + 跨平台一致」的组合定位，并把原地编辑列为对标项而非新功能 | §2.11、§7.1 O4、§7.2 |
| B-P2-5 | Bandizip 证据可升级：版本对比页明确去广告、线程数、标准版可商用、企业 ¥133/台 | **已补**：E53/E54 与 §2.1、§4.1、O3；版本对比页含「移除广告 ❌/✅/✅」「普通用途线程 16/64/32」「Commercial purpose 三版均 ✅」「密码管理器/包内图像预览/修复/密码恢复 Pro 与企业」 | §2.1、§4.1、§7.1 O3、E53/E54 |
| B-P2-6 | 广告事实与用户态度分离；前者升为官方事实，后者保持轶事 | 同意，同 B-P2-3 处理 | §2.1、§5.2、§7.1 O3 |
| B-P2-7 | 7-Zip Linux/macOS 官方仅 console | **已写入**：§2.2 注明「官方 Linux/macOS 仅 console（A 2026-12-30 复核，E53④；B 未独立抓取）」；§1 措辞改为「以 Windows GUI 为主」 | §1、§2.2、E6/E53④ |
| B-P2-8 | BreeZip Store 数字 A 无法复验；请给抓取方法与 URL；Keka ¥24 为地区价 | **已处理**：E21 于 2026-12-30 二次抓取（美国 en-US 原始 HTML，内嵌 JSON-LD）：4.7/5（51,649 条）、构建 2026-12-04、Premium US$9.99/年 或 US$19.99 买断；v1 的 4.4/824 作废，更正记录见 evidence.md §C；复现方式：`curl -sL` 取原始 HTML 解析 JSON-LD（不经 JS 渲染）。Keka App Store 约 ¥24 为地区/时点价，仅记待验证，未进入定价结论 | §2.13、§4.2、E21、evidence §C |
| B-P2-9 | CPUI 描述与设计预研一致 | 无异议 | — |
| B-P2-10 | 「Windows 为主」需限定为 Windows GUI | 已改为「以 Windows GUI 为主」，并注明 WinRAR（Win/macOS/Linux/Android/FreeBSD）与 7-Zip console 例外 | §1、§2.2、§2.5 |

## v2.1 追加（2026-12-30，接续 c22fa4f）

- 正文 J5「说明」列残留的「`liblzma` 自述 Rust 实现待核」更正为「C 绑定（liblzma-sys；forked from xz2）」，与 §6.4、§9 待验证 #7（已关闭）一致。
- `review-notes.md` 新增 **§2.4 对设计 v1.1/v1.2 的复核**：核销 D-B-P1-1/2/5/6/7/8（bzip2 纯 Rust 口径已在 00/01/02/03/tech-research 同步、tar 许可、pure-rust 档 zstd 验收口径、提交前后失败语义、修复/恢复范围收敛）；保留 D-B-P1-3（UnRAR 间接义务措辞仍为法律定论，建议改为「保守合规假设，待法务」）与 D-B-P1-4 残留（§5 仍写 MoveFileEx/ReplaceFile）；新增 D-B-R2-1（02/03 引用的 04-tech-selection.md、05-roadmap-and-testing.md 尚未落地 → 断链，合入前处理）、D-B-R2-2（ZIP 文件名编码不自动检测 GBK，中文卖点 O2 需 P1 自动检测/快速切换 + 样本）、D-B-R2-3（不承诺「快于 Bandizip」，基准分两组）、D-B-R2-4（版本/索引一致性）。
- 待验证项表更新：#2 liblzma 已关闭；#6 BreeZip 构建日期 2026-12-04 已得（逐版本日志仍缺）。
- `evidence.md`：E44 tar 备注笔误修正；tar 引用统一为 E44（E47 为 Bandizip 版本对比页重复条目，保留同 E53/E54）。

## v2.2 精度修订（2026-12-30，评审员 P3 三项 + 04/05 扫描）

- `rar` 下载数：§6.4 表与待验证 #10b 的「下载量约 19」更正为「**0.6.2 版本下载 19、crate 累计 11,974**」（评审员 crates.io 复核，2026-12-30）；E50 同步。
- `rars` 下载数：§6.4 行补「crate 累计约 311k、0.13.6 版本 9,423」（评审员复核，2026-12-30）；E38 同步；结论不变（不把 311k 当作 0.13.6 单版本热度）。
- `sevenz-rust2` 默认 bzip2：J5 与 §6.4 行改为「bzip2→bzip2 crate，默认后端按 bzip2 0.6.1 默认特性映射为纯 Rust；**sevenz-rust2 侧依赖树/默认特性映射待 `cargo tree` 验证（待验证）**」，不再写成已核实事实；E37 同步。
- `review-notes.md` 新增 **§2.5 对 `docs/design@74172a0` 的 `04-tech-selection.md`/`05-roadmap-and-testing.md` 扫描**：D-B-R2-1 关闭、D-B-R2-3 关闭、D-B-R2-2/D-B-R2-4 部分关闭；新意见 D-B-R3-1..10（Ziplyn 事实更正、rars `default-features=false` 特性子集、zstd-sys 版本、CPUI stars 数字、编码/RAR 语料引用、README 下限、编号锚点、M0 人日、参考环境、RAR 版本写法）。

## 未关闭事项（v2 结束时点）

- 外部验证：WinZip/WinRAR 现行价格、Keka 许可/价格、rars 0.13.6 成熟度与法务（S-10）、zstd `rust-backend` 成熟度（S-8）、ZipLark 官网版本口径（`ziplark.com` 本机 404，官网内容依赖转述）。
- 已关闭：`liblzma` 实现性质（C 绑定，主路径改用 lzma-rust2）；bzip2 后端（默认纯 Rust）；`rar` 0.6.2 许可（MIT 仅解压）；`tar` 许可（MIT OR Apache-2.0）。
- 交叉评审跟踪：`review-notes.md` §1 的 B-R2-1/-2/-3 需 A 在合入前处理；§2 的 D-B-P1-1…8 需设计在下一版修正（尤其 bzip2 纯 Rust 口径在 00/01/02/03 与 tech-research §5/§6 的残留）。
- 产品级未验证假设：H1（免费/无广告/付费墙敏感→迁移意愿）仍为弱证据；H2/H3（CPUI 生产成熟度、sevenz-rust2 互读）依赖工程设计 Spike S-1..S-13，不属竞品分析范围。

## v3 第二轮（2026-12-31，task-14，接续 89fdeac）

### 新增/修改文件
- **`feature-demand-and-rust-ecosystem.md`（新增，v1）**：12 项特色功能需求证据（预览 §2.1、右键 §2.2、包内编辑 §2.3、拖出/临时文件 §2.4、智能解压 §2.5、编码 §2.6、测试/修复 §2.7、分卷/SFX §2.8、深色/高DPI/便携 §2.9、CLI §2.10、MCP §2.11、校验和 §2.12）＋需求分级（§2.0）；采用度代理（§3）；纯 Rust 生态总表（§4，zlib-rs/flate2、libdeflate_nrp、sirocco、zstd/zstd-rs/libzstd-rs-sys、ruzstd、lzma-rust2/xz2/liblzma、libbz2-rs-sys、brotli、lz4/lz4_flex、sevenz-rust2、zip 9.10.1 的 AES/编码/Deflate64）；每算法最优候选表（§5）；风险（§6）；待验证（§7）；证据 B2-01..38（§8）。
- **`review-notes-r2.md`（新增）**：对设计 06/07/08 的 DB-R2-01..18 意见（另见 §3 的 P0 项）。

### 核心结论（供合入/评审引用）
1. **需求侧**：有公开热度/竞品标配 = 深色（7-Zip 仓库 5 条 open 议题、17/10/11/8/5👍；WinRAR 7.30 深色模式、NanaZip、PeaZip）、Win11 右键（#4 21 评论 19👍，open 自 2024-01）、智能解压（Bandizip/NanaZip 官方）、编码检测（#36 26 评论）、测试、CLI（#10/#61/#187 等 32 条）、高 DPI（#31 4K 图标）。**预览、包内编辑、流式拖出属竞品付费差异点，公开需求信号弱（推断/待验证）**：预览 #195 4 评论 0👍（仅 3 条相关）；"modify archive" 14 条但唯一相关 #202 0 评论；分卷/SFX #63 0 评论 0👍；MCP 采用度代理仅 19 个 "7z mcp" 仓库（头部 ZipLark 37★），无主流工具原生 MCP → 证据弱。**07 §0 原"在 B 的证据中均属高使用率/高呼声"不实，须按 DB-R2-01 改**。
2. **版本口径（回应 architect-r2 13:28）**：**不冲突**。in-place/HatchZip 属 A 的证据域；B 无支持更早 GA 的数据，也无反对 v1.1 仅实验 PoC（独立 feature 默认关）、GA 门槛 v2.0 的证据。Bandizip 修复仅 Pro/仅 ZIP 头损坏、WinRAR 恢复记录为 RAR 专有、7-Zip 恢复指第三方工具，支持 F-08 修复 P1。**（v3.1 更正，B-R2-03）**：上述证据同样与 07 rev2 更保守的「测试 P0/v0.3 + 有限修复 ZIP P2/v2.0」相容；B 不坚持 P1，同意 P2/v2.0。
3. **生态侧（对 06 的实质输入）**：
   - **Deflate G1/G2**：按 sirocco 0.4.3 自述（解压比 libdeflate 1.26 快 25–95%、比 zlib-rs 0.6 快 55–155%）反推，zlib-rs 解码约 libdeflate 的 51–80% → **G1≥95% 很可能不达标、G2 存疑**；两个新纯 Rust 候选 sirocco（MIT/Apache，2026-10）与 libdeflate_nrp 0.4.0（MIT，safe no_std，与 libdeflate 1.26 逐字节一致，但 MSRV 1.100 与项目 1.93 冲突）应进 S-COD-1 复测；C-2 改"存疑"。
   - **Zstd G3/G4**：Trifecta 官方 dashboard（2026-12-19 快照，libzstd-rs-sys 0.0.1-prerelease.2 vs zstd 1.5.7，级别 1/3/19）压缩 cycles 比 0.98–1.01、解压 1.03–1.09 → 编码内核吞吐≈C，但预发布、编码侧清理未完成/寻求资助（博客 2026-06-01）；"编码器路线图 2027 Q1"与"2026-05 首发"B 未在一手材料核实/应为 2026-06-01。建议 S-COD-2 直接测 `zstd 0.14.6`+`rust-backend` 编码+解码（zip 的 `zstd-rs` 特性即此路径），参照 zstd 1.6.0；达标则 PR 可提前开 Zstd 写。`zstd-rs` 0.1.0 大帧压缩慢 1.5–2.3×/解码慢约 1.6× → 估不达 G4，保留观察；ruzstd 0.9.1 仍兜底。
   - **LZ4 G10**：lz4_flex 1.0.1 对 C lz4 1.10.0 持平或更快 → HP 也可用 lz4_flex；C 参照写 lz4 1.10.0（crate 1.28.1）。
   - **Brotli G8/G9、LZMA G5/G6 数值、BZip2 G7 数值**：B 未独立复核，标 A 级自述待复测；lzma-rust2 有 `benches/comparison.rs` 可在 R0 跑。
4. **设计 07 其他须改**：`[B §A-*]` 引用不存在（映射见 `review-notes-r2.md` DB-R2-02）；F-04 只核实 Bandizip（ZIP/ZIPX，`.old`+`%TEMP%\BNZ.xxx` 回写）与 BetterZip；F-15/F-17/F-19/F-21 不在 B r2；Bandizip 图像预览仅 Pro/企业、不支持固实 7z/RAR（DB-R2-04）；Win11 顶层菜单 v1.0 的感知缺口（DB-R2-06）；流式拖出可补 Bandizip Fast DnD 官方证据（DB-R2-05）。

### 待验证项（v3 新增）
- sirocco / libdeflate_nrp 的第三方复测、fuzz 与安全成熟度（两者均 <3 个月、作者自述 benchmark）。
- `zstd`+`rust-backend` 编码在级别 1/3/9 的吞吐/压缩率/互操作（参照 1.6.0）与预发布依赖稳定性；~~libzstd-rs-sys Cargo 许可字段 BSD-3-Clause（crates.io 未返回）~~ → **已核（B-R2-01）**：crates.io 0.0.1-prerelease.2 = BSD-3-Clause，与 Cargo.toml 双证一致（2026-12-31）；sirocco 0.4.3 = MIT OR Apache-2.0、libdeflate_nrp 0.4.0 = MIT 亦双证已核。剩余待验证仅为预发布稳定性/审计。
- Brotli 纯 Rust vs C 对比；lzma-rust2/libbz2-rs-sys 自述数值的独立复现；AES ≥1.5GB/s。
- 预览/包内编辑/MCP 的真实使用率（遥测默认关闭；用户访谈 n≥8 / beta 数据回填）。
- 7-Zip "modify archive" 讨论质量低、Preview 仅有 3 条相关 → 不构成高呼声证据；如需更强证据需抓 GitHub Discussions/Reddit/商店评价或做访谈。

## v3.1 第三轮评审响应（2026-12-31，reviewer-r2 P2 三项）

- **B-R2-01（许可证据更新）**：`feature-demand-and-rust-ecosystem.md` §4.2 `libzstd-rs-sys` 许可列与 §9.3 第 6 条、待验证清单改为「crates.io 0.0.1-prerelease.2 + Cargo.toml 双证已核（2026-12-31）：BSD-3-Clause」；sirocco 0.4.3（MIT OR Apache-2.0）、libdeflate_nrp 0.4.0（MIT）同批双证已核。`review-notes-r2.md` §3 DB-R2-18 同步。
- **B-R2-02（design@55b0ffc 复核）**：`review-notes-r2.md` 新增 §6「对 design@55b0ffc 的复核」——DB-R2-01..18 逐条关闭/部分关闭/未关闭表 + 「合入前剩余」清单。
- **B-R2-03（F-08 结论对齐）**：§9.2 第 7 条更正、REVISION 核心结论第 2 条更正：证据与 07 rev2「测试 P0/v0.3 + 有限修复 ZIP P2/v2.0」相容，B 不坚持 P1。
- 本轮只改 `docs/analysis-b/`，不改产品实现代码或他人文档。
