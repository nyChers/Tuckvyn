# 文档总索引 · Rust 跨平台桌面压缩工具 Tuckvyn

> 阶段：**v0.3 beta 已实现**（`0.3.0-beta.1`，2027-01-02）：v0.1 内核/CLI/CPUI 桌面壳、v0.2 归档浏览与插件体系、v0.3 体验基线（Shell 集成、智能解压、编码检测与手动覆盖、测试报告、深色主题与高 DPI、拖出缓存、LZ4 只读）均已落地；实测结果、性能基线与未验证项见 [v0.3 验收测试报告](./v0.3-test-report.md)（历史版本见 [v0.2 报告](./v0.2-test-report.md) 与 [v0.1 报告](./v0.1-test-report.md)）。以下文档主体保留研究与架构设计阶段的内容与基线。
> 定稿基线：`dev@4bdef96`（设计 `docs/design@f0c7746` v2.0 rev5；分析 A `docs/analysis-a@533a31f`；分析 B `docs/analysis-b@0a99d5a`；评审记录 `review/notes@acdd07d`；四路已由评审员合入 dev，总览与索引由 Lead 补充后合入 main）。**2027-01-02 v2.1 增补**：编解码核心复用分层（09-codec-core-reuse.md）、`Tuckvyn-*` 模块族命名同步；其余结论不变。命名建议另见 [naming-proposal.md](./naming-proposal.md)（2026-12-31 初筛；用户于 2026-12-31 选定 **Tuckvyn** 为正式名称，未做正式商标检索）。
> 日期：2026-12-29 至 2027-01-02（Asia/Hong_Kong）。**正式名称为 Tuckvyn**（2026-12-31 用户选定，原工作代号 Kestrel 退役）；命名初筛曾推荐 Tsummo、Tuckvyn 位列第二。全仓库文档、CLI 与标识已统一更名为 Tuckvyn/tuckvyn；正式商标与域名检索仍待办；不使用任何竞品名称/图标。

## 版本交付文档（验收与发布）

| 版本 | 验收测试报告 | 发布说明 | 其它 |
|---|---|---|---|
| v0.3.0-beta.1 | [v0.3-test-report.md](./v0.3-test-report.md) | [v0.3-release-notes.md](./v0.3-release-notes.md) | [v0.3-interop-report.md](./v0.3-interop-report.md)（如本次有刷新） |
| v0.2.0-alpha.1 | [v0.2-test-report.md](./v0.2-test-report.md) | [v0.2-release-notes.md](./v0.2-release-notes.md) | [v0.2-interop-report.md](./v0.2-interop-report.md) |
| v0.1.0-alpha.1 | [v0.1-test-report.md](./v0.1-test-report.md) | [CHANGELOG.md](../CHANGELOG.md) | — |

## 从哪里开始

- **只想看结论** → [00-final-overview.md](./00-final-overview.md)（Lead 整合总览：两轮研究结论、竞品格局、v1.0 范围、双模式架构、路线估算、风险、文档地图）。
- **评审/决策者** → 总览 → [design/README.md](./design/README.md) 一页结论 → [06-dual-mode.md](./design/06-dual-mode.md) → [07-feature-plan.md](./design/07-feature-plan.md) → [08-ai-delivery-plan.md](./design/08-ai-delivery-plan.md) → [review/r2-review.md](../review/r2-review.md) 定稿结论。
- **实现者** → 总览 → [02-architecture.md](./design/02-architecture.md) → [03-security-and-formats.md](./design/03-security-and-formats.md) → [06-dual-mode.md](./design/06-dual-mode.md) → [07-feature-plan.md](./design/07-feature-plan.md) → [04-tech-selection.md](./design/04-tech-selection.md) → [05-roadmap-and-testing.md](./design/05-roadmap-and-testing.md)（M0/Spike 先行）→ [08-ai-delivery-plan.md](./design/08-ai-delivery-plan.md) WBS。
- **研究复核** → 两份独立分析（A/B 互不参看草稿完成初版，之后交叉评审与修订）：[分析 A](./analysis-a/competitor-analysis.md) 及 [HatchZip 专项](./analysis-a/hatchzip-analysis.md)、[分析 B](./analysis-b/competitor-analysis.md) 及 [功能需求与 Rust 生态](./analysis-b/feature-demand-and-rust-ecosystem.md)，证据分别在 A §12/§14 与 [B 证据清单](./analysis-b/evidence.md)。
- **命名决策** → [命名建议 naming-proposal.md](./naming-proposal.md)：**用户选定 Tuckvyn**；5 个初筛推荐（Tsummo、Tuckvyn、Caskove、Kistoro、Pakkari 条件保留）、Kestrel 淘汰理由、已淘汰名称、方法与局限。

## 设计文档（docs/design，v2.1 基于定稿基线 @f0c7746 增补）

| 文件 | 内容 | 版本 |
|---|---|---|
| [tech-research.md](./design/tech-research.md) | 技术预研：CPUI 评估与证据、Rust 压缩库矩阵、7z 写入策略、RAR 边界、许可/打包约束、Spike S-1..S-13 | v1.4（第一轮；Spike 编号冻结，第二轮新增见 05/06） |
| [analysis-review.md](./design/analysis-review.md) | 架构师对分析 A/B 的书面评审与采纳映射 | v2（第一轮）；第二轮回应并入 REVISION §9 |
| [00-prd.md](./design/00-prd.md) | 目标用户、场景/JTBD、竞品取舍、PRD 需求、非目标、假设与验证 | v2.1（内容基线 v2.0 rev4） |
| [01-mvp.md](./design/01-mvp.md) | MVP 范围与 P0/P1/P2、不做清单、验收标准（AC，Given/When/Then + 指标） | v2.1（内容基线 v2.0 rev4） |
| [02-architecture.md](./design/02-architecture.md) | 总体架构、workspace/crates（含编解码六 crate 分层）、任务/取消/背压、数据流、接口/数据模型、错误模型、可观测性、可测试性 | v2.1（含 CodecProvider 端口与复用分层） |
| [03-security-and-formats.md](./design/03-security-and-formats.md) | 格式/编解码策略、安全模型、跨平台抽象、打包分发、编辑与原地解压原子性/恢复规则 | v2.1（含 §3.9–§3.11） |
| [04-tech-selection.md](./design/04-tech-selection.md) | CPUI 主选与退路 T1–T5、GUI 对比、双模式与 C/C++ 边界、MSRV、7z/RAR 决定、许可合规与 SBOM | v2.1 |
| [05-roadmap-and-testing.md](./design/05-roadmap-and-testing.md) | Spike 清单（S-1..S-14、S-COD-0..6 等）、测试策略、性能目标与基准方法、风险登记、AC 追踪 | v2.1（排期以 08 为准） |
| [06-dual-mode.md](./design/06-dual-mode.md) | **双模式**：CodecProvider 边界、构建变体/feature、每算法目标选择表、纯 Rust 收敛路线与 G1–G13 门槛、许可/体积/安全 | v2.1（suite/common 分层与 CI 口径同步 09） |
| [07-feature-plan.md](./design/07-feature-plan.md) | **功能规划**：证据分级、F-01..F-21、目标版本、CPUI 缺口与降级、包内编辑/流式拖出/原地解压的取舍与恢复规则 | v2.1（内容基线 v2.0 rev4） |
| [08-ai-delivery-plan.md](./design/08-ai-delivery-plan.md) | **版本路线与 AI 交付估算**：v0.1→v2.0 WBS（含 codec 复用分层任务范围）、AI 活跃工时、三档日历、Token 预算、校准与超支控制（估算非承诺） | v2.1 |
| [09-codec-core-reuse.md](./design/09-codec-core-reuse.md) | **编解码核心复用分层**：`tuckvyn-codec`（API）/`-common`（共享纯 Rust）/`-rust`/`-hp`（provider）/`-suite`（唯一模式装配）/`-conformance`（dev-only）六 crate、依赖方向、feature 归属、外部复用示例、发布与验收 | v2.1（2027-01-02 新增） |
| [REVISION.md](./design/REVISION.md) | 各轮修订与对评审员/分析员意见的逐条回应 | v2.1（§1–§9.7 + §10） |
| [README.md](./design/README.md) | 设计索引、一页结论、当前未决问题 Q1–Q9 | v2.1 |
| [ui-guidelines.md](./design/ui-guidelines.md) | **桌面 UI 风格指南**（v0.3 Unreleased）：原则、设计令牌、侧栏外壳、三页与对话框约定、验证与截图 | v0.3 UI 重塑 |
| [brand-icon.md](./design/brand-icon.md) | **品牌图标规范**（v0.3 Unreleased）：T 形拉链理念、几何与色彩、PNG/ICO/ICNS 资产、使用规范、桌面端集成与再生成 | v0.3 图标 |

## 独立竞品分析（docs/analysis-a、docs/analysis-b）

| 文件 | 内容 | 版本 |
|---|---|---|
| [analysis-a/competitor-analysis.md](./analysis-a/competitor-analysis.md) | 竞品全景（Bandizip、7-Zip、NanaZip、ZipLark、Ziplyn、Keka、PeaZip、WinRAR、WinZip、BetterZip、BreeZip、The Unarchiver 等）、功能矩阵、定价、许可、更新与评价、Rust 生态、CPUI 专项、机会点与风险、证据 E1–E63 | v3.2（@533a31f） |
| [analysis-a/hatchzip-analysis.md](./analysis-a/hatchzip-analysis.md) | HatchZip 专项：仓库/发布/架构、原地解压与 journal/tail 机制、空间模型、安全公告与教训、对 Tuckvyn 的取舍与门槛 A1–A12 | v1（第二轮） |
| [analysis-a/review-notes.md](./analysis-a/review-notes.md) | A 的交叉评审（第一轮 0 P0/4 P1/8 P2）与第二轮对设计/生态的补充 | v3.2 |
| [analysis-a/REVISION.md](./analysis-a/REVISION.md) | A 各版本修订记录 | v3.2 |
| [analysis-b/competitor-analysis.md](./analysis-b/competitor-analysis.md) | 独立竞品分析（事实为主）、功能矩阵、定价/许可/合规风险、更新与评价、Rust 生态边界、机会点与安全策略、风险 | v3（@0a99d5a） |
| [analysis-b/evidence.md](./analysis-b/evidence.md) | B 的证据链接清单（强度 [A]/[B]/[C] 与访问日期） | 对应 v3 |
| [analysis-b/feature-demand-and-rust-ecosystem.md](./analysis-b/feature-demand-and-rust-ecosystem.md) | 第二轮：功能需求强度（7-Zip issue 等量化）、预览/编辑/拖出/分卷等差异点评估、各编解码纯 Rust 与 C 对比、候选库与许可、G 表可行性判断 | 第二轮 |
| [analysis-b/review-notes.md](./analysis-b/review-notes.md) · [review-notes-r2.md](./analysis-b/review-notes-r2.md) | B 的交叉评审（第一轮；第二轮对设计 v2 的 DB-R2 意见与复核） | 对应 v3 |
| [analysis-b/REVISION.md](./analysis-b/REVISION.md) | B 各版本修订记录 | v3 |

## 评审记录（review/）

| 文件 | 内容 |
|---|---|
| [review/README.md](../review/README.md) | 评审入口与记录索引 |
| [review/review-framework.md](../review/review-framework.md) | 评审框架与分工（评审员不代写文档、只合入评审通过的分支） |
| [review/v1-review.md](../review/v1-review.md) · [v1-review-b.md](../review/v1-review-b.md) · [v1-review-design.md](../review/v1-review-design.md) | 第一轮评审：分析 A v1、分析 B v1、主设计 v1 |
| [review/tech-research-review.md](../review/tech-research-review.md) | 技术预研 v1.x 评审 |
| [review/r1-re-review-a.md](../review/r1-re-review-a.md) · [r2-re-review-b.md](../review/r2-re-review-b.md) · [design-re-review.md](../review/design-re-review.md) | 第一轮复审与定稿结论（基线 `design@86ed94d`） |
| [review/r2-review.md](../review/r2-review.md) | **第二轮评审**：对 HatchZip 专项、功能需求与 Rust 生态、设计 v2 rev2–rev5 的评审/复审、问题关闭总表（P0 1/1、P1 7/7、P2 16/16）、定稿结论与合入记录（`design@f0c7746`） |
| [review/merge-record.md](../review/merge-record.md) | 第一轮各分支合入 dev 的记录 |
| `review/notes`（分支） | 第二轮评审文档分支（@acdd07d，已合入 dev） |

## 命名（docs/naming-proposal.md）

| 文件 | 内容 | 状态 |
|---|---|---|
| [naming-proposal.md](./naming-proposal.md) | 用公开渠道初筛替代工作代号 Kestrel 的候选名：推荐 Tsummo、Tuckvyn、Caskove、Kistoro、Pakkari（条件）；Kestrel 淘汰；Foldvyn/Hakori 等出局；方法与局限 | **2026-12-31 用户选定 Tuckvyn，文档与标识已统一更名**；非法律意见、未查官方商标库；正式商标/域名检索待办 |

## 协作与版本约定

- **分工**：分析员 A/B 各自调研并交叉评审；架构师把调研转为设计并回应评审；评审员只评审、不改文档、合入评审通过的分支；Lead 负责总览与 main 合入。
- **分支**：`main` 只由 Lead 从 `dev` 合入；`dev` 集成文档分支（`docs/analysis-a`、`docs/analysis-b`、`docs/design`、`review/notes`）与实现分支（`dev-impl-a` … `dev-impl-e`）。实现阶段由 Lead 组织合入并做双变体验证；`docs/00-final-overview.md`、`docs/README.md` 与根 `README.md` 由 Lead 在 dev 上编写后随 dev 合入 main。
- **证据强度**：`[A]` 一手来源（官方文档/仓库 LICENSE/源码/Cargo.toml/RustSec/注册表，附链接与访问日期）；`[B]` 自述、未独立复现或内部评审记录；`[C]` 社区轶事/间接转述，不作为普遍事实。
- **事实/推断/待验证**：所有性能、互通、UI 能力均标注为 **[待验证]** 并关联 Spike（S-1..S-14、S-COD-0..6、S-Shell-1、SPIKE-DRAG-1、SPIKE-EDIT-7Z）；本轮**未运行**任何构建、原型、基准或实测，不把自述数字写成验收承诺。
- **优先级**：`P0` = v1.0 GA 必须；`P1` = v1.x 增补（不阻塞 v1.0）；`P2` = v2.0+/研究；`Won't` = 明确不做（v2.0 口径见 07 §2）。
- **修订规则**：任何范围/技术变更须写入 `design/REVISION.md` 并重新评审；不得在实现中静默偏离定稿设计。
- **访问日期**：除特别标注外，2026-12-29 至 2026-12-31（Asia/Hong_Kong）；v2.1 设计增补为 2027-01-02。价格、评分、星标、版本为当日快照。

## 交付状态与边界

- **已完成**：第一轮竞品分析（A v3.2、B v3）、HatchZip 专项与功能需求/Rust 生态第二轮调研；PRD、MVP、架构、安全与格式、选型、路线与测试 6 份主干 + 双模式、功能规划、AI 交付计划 3 份设计 + 编解码核心复用分层 1 份（09，v2.1）+ 技术预研 + 多轮评审；第二轮 P0/P1/P2 全部关闭，设计定稿 `docs/design@f0c7746` 通过；四路合入 dev（`0ea9882`），Lead 总览与索引补充后由 Lead 合入 main；**产品命名**：用户选定 Tuckvyn 并完成文档/模块命名同步（2026-12-31 初筛，2027-01-02 v2.1 模块族同步）；**根 README 重写**（2027-01-02）。
- **未完成（属后续阶段）**：产品实现代码与测试、所有 Spike 实测（S-COD、S-14、S-Shell、SPIKE-DRAG/EDIT）、法务对许可/NOTICE 的确认、正式商标/域名检索、商业模式、H1 用户研究、RAR 路径 2 分发决策、纯 Rust 达标认证、09 分层的外部复用发布验证。这些不阻断设计与评审定稿，但在实现前须逐项处理（见 [00-final-overview.md](./00-final-overview.md) §9、§11；命名见 [naming-proposal.md](./naming-proposal.md)）。
