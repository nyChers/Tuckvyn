# 文档总索引 · Rust 跨平台桌面压缩工具（代号 Kestrel）

> 阶段：**研究与架构设计**（用户要求先研究分析、输出架构文档，**尚未开始实现**，仓库内无产品代码）。
> 定稿基线：`dev@ca9d3a7`（设计 `docs/design@86ed94d` v1.3 / tech-research v1.4；分析 A v3.1 `3c1d6a8`；分析 B v2.2 `7ec8025`；评审记录 `review/`）。
> 日期：2026-12-29 至 2026-12-30（Asia/Hong_Kong）。产品代号 Kestrel 暂定，正式命名待立项；不使用任何竞品名称/图标。

## 从哪里开始

- **只想看结论** → [00-final-overview.md](./00-final-overview.md)（Lead 整合总览：竞品格局、产品范围、架构、决策、路线、风险、文档地图）。
- **评审/决策者** → 总览 → [design/README.md](./design/README.md) 一页结论 → [00-prd.md](./design/00-prd.md) → [01-mvp.md](./design/01-mvp.md) 验收 → [design/REVISION.md](./design/REVISION.md) 修订记录 → [review/README.md](../review/README.md) 各轮结论。
- **实现者** → 总览 → [01-mvp.md](./design/01-mvp.md) → [02-architecture.md](./design/02-architecture.md) → [03-security-and-formats.md](./design/03-security-and-formats.md) → [04-tech-selection.md](./design/04-tech-selection.md) → [05-roadmap-and-testing.md](./design/05-roadmap-and-testing.md)（M0 Spike 先行）。
- **研究复核** → 两份独立分析（A/B 互不参看草稿完成 v1，之后交叉评审与修订）：[分析 A](./analysis-a/competitor-analysis.md) 与 [分析 B](./analysis-b/competitor-analysis.md)，证据分别在 A §12/§14 与 [B 证据清单](./analysis-b/evidence.md)。

## 设计文档（docs/design，定稿基线 @86ed94d）

| 文件 | 内容 | 版本 |
|---|---|---|
| [tech-research.md](./design/tech-research.md) | 技术预研：CPUI 评估与证据、Rust 压缩库矩阵、7z 写入策略、RAR 边界、许可/打包约束、Spike S-1..S-13 | v1.4 |
| [analysis-review.md](./design/analysis-review.md) | 架构师对分析 A/B 的书面评审与采纳映射 | v2 |
| [00-prd.md](./design/00-prd.md) | 目标用户、场景/JTBD、竞品取舍、PRD 需求、非目标、假设与验证 | v1.3 |
| [01-mvp.md](./design/01-mvp.md) | MVP 范围与 P0/P1/P2、不做清单、验收标准（AC，Given/When/Then + 指标） | v1.3 |
| [02-architecture.md](./design/02-architecture.md) | 总体架构、workspace/crates、进程与线程模型、任务/取消/背压、数据流、接口/数据模型、错误模型、可观测性、可测试性 | v1.3 |
| [03-security-and-formats.md](./design/03-security-and-formats.md) | 格式/编解码读写矩阵与回退、安全模型（Zip Slip/链接/炸弹/权限/临时文件/原子写/密码）、跨平台抽象、打包分发 | v1.3 |
| [04-tech-selection.md](./design/04-tech-selection.md) | CPUI 主选与退路 T1–T5、GUI 对比、纯 Rust 与 C/C++/系统库边界、MSRV、7z/RAR 决定、许可合规与 SBOM | v1.3 |
| [05-roadmap-and-testing.md](./design/05-roadmap-and-testing.md) | 里程碑、Spike 计划、测试策略、性能目标与基准方法、风险登记、任务拆分 | v1.3 |
| [REVISION.md](./design/REVISION.md) | 各轮修订与对评审员/分析员意见的逐条回应 | v1.3（第 5 轮） |
| [README.md](./design/README.md) | 设计索引、一页结论、当前未决问题 Q1–Q6、反馈方式 | — |

## 独立竞品分析（docs/analysis-a、docs/analysis-b）

| 文件 | 内容 | 版本 |
|---|---|---|
| [analysis-a/competitor-analysis.md](./analysis-a/competitor-analysis.md) | 竞品全景（Bandizip、7-Zip、NanaZip、ZipLark、Ziplyn、Keka、PeaZip、WinRAR、WinZip、BetterZip、BreeZip、The Unarchiver 等）、功能矩阵、定价、许可、更新与评价、Rust 生态、CPUI 专项、机会点与风险、证据 E1–E63 | v3.1（@3c1d6a8） |
| [analysis-a/review-notes.md](./analysis-a/review-notes.md) | A 的交叉评审与对设计的意见（0 P0、4 P1、8 P2） | v3.1 |
| [analysis-a/REVISION.md](./analysis-a/REVISION.md) | A 各版本修订记录 | v3.1 |
| [analysis-b/competitor-analysis.md](./analysis-b/competitor-analysis.md) | 独立竞品分析（事实为主）、功能矩阵、定价/许可/合规风险、更新与评价、Rust 生态边界、机会点与安全策略、风险 | v2.2（@7ec8025） |
| [analysis-b/evidence.md](./analysis-b/evidence.md) | B 的证据链接清单（强度 [A]/[B]/[C] 与访问日期） | v2.2 对应 |
| [analysis-b/review-notes.md](./analysis-b/review-notes.md) | B 的交叉评审与对设计的意见 | v2.2 |
| [analysis-b/REVISION.md](./analysis-b/REVISION.md) | B 各版本修订记录 | v2.2 |

## 评审记录（review/）

| 文件 | 内容 |
|---|---|
| [review/README.md](../review/README.md) | 评审入口与记录索引 |
| [review/review-framework.md](../review/review-framework.md) | 评审框架与分工（评审员不代写文档、只合入评审通过的分支） |
| [review/v1-review.md](../review/v1-review.md) | 对分析 A v1 的首轮评审（P0/P1/P2 与逐条事实核对） |
| [review/v1-review-b.md](../review/v1-review-b.md) | 对分析 B v1 的首轮评审 |
| [review/v1-review-design.md](../review/v1-review-design.md) | 对主设计 v1 的评审（D-P1×7、P2×12 等） |
| [review/tech-research-review.md](../review/tech-research-review.md) | 对技术预研 v1.x 的评审（TR-P1×4、P2×7） |
| [review/r1-re-review-a.md](../review/r1-re-review-a.md) | A v2/v3 复审（含 N1 关闭） |
| [review/r2-re-review-b.md](../review/r2-re-review-b.md) | B v2/v2.1/v2.2 复审 |
| [review/design-re-review.md](../review/design-re-review.md) | 设计各轮复审与第 5 轮定稿结论（**通过**，基线 `design@86ed94d`） |
| [review/merge-record.md](../review/merge-record.md) | 各分支合入 dev 的记录（零冲突） |

## 协作与版本约定

- **分工**：分析员 A/B 各自独立调研（互不参看草稿）并交叉评审；产品架构师把调研转为 PRD/MVP/架构并回应评审；独立评审员只评审、不改文档、合入评审通过的分支；Lead 负责总览与 main 合入。记录见 [review/review-framework.md](../review/review-framework.md) 与 [review/merge-record.md](../review/merge-record.md)。
- **分支**：`main` 只由 Lead 从 `dev` 合入；`dev` 集成 `docs/analysis-a`、`docs/analysis-b`、`docs/design`、`review/notes`（均由评审员 `--no-ff` 合入，零冲突）；本阶段无实现分支。`docs/00-final-overview.md`、`docs/README.md` 与根 `README.md` 由 Lead 在 dev 上编写后随 dev 合入 main。
- **证据强度**：`[A]` 一手来源（官方文档/仓库 LICENSE/源码/Cargo.toml/RustSec/注册表，附链接与访问日期）；`[B]` 自述、未独立复现或内部评审记录；`[C]` 社区轶事/间接转述，不作为普遍事实。
- **事实/推断/待验证**：所有性能、互通、UI 能力均标注为 **[待验证]** 并关联 Spike（S-1..S-13）；本轮**未运行**任何构建、原型、基准或实测，不把自述数字写成验收承诺。
- **优先级**：P0 = MVP 必须；P1 = MVP 后第一迭代，**P0+P1 才构成“替代 Bandizip 日常使用”**；P2 = 后续/机会性；Won't = 明确不做。
- **修订规则**：任何范围/技术变更须写入 `design/REVISION.md` 并重新评审；不得在实现中静默偏离定稿设计。
- **访问日期**：除特别标注外，2026-12-29/30（Asia/Hong_Kong）。价格、评分、星标、版本为当日快照。

## 交付状态与边界

- **已完成**：两份独立竞品分析（A v3.1、B v2.2）及修订记录；PRD、MVP、架构、安全与格式、选型、路线与测试共 6 份主干设计 + 技术预研 + 评审意见映射；多轮评审/复审/交叉评审与定稿结论；Lead 整合总览与本索引；全部内容合入 `dev`（`ca9d3a7` 为评审员合入时的基线），之后由 Lead 合入 `main`。
- **未完成（属后续阶段）**：产品实现代码与测试、所有 Spike 实测、法务对许可/NOTICE 的确认、产品名/商标/商业模式、Bandizip 用户广告敏感度验证（H1）、RAR 路径 2 分发决策。这些不阻断设计与评审定稿，但在实现前须逐项处理（见 [00-final-overview.md](./00-final-overview.md) §8、§10）。
