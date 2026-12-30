# 跨平台桌面压缩工具「Kestrel」— 研究与架构文档

用 Rust 构建跨平台桌面归档管理器，长期目标替代 Bandizip 的日常使用。本仓库当前处于**研究与架构设计阶段**：两份独立竞品分析、PRD/MVP、架构、安全与格式、技术选型、路线与测试、多轮评审记录与最终总览；**暂无产品实现代码**（按用户要求，先完成研究与架构设计再进入实现）。

## 阅读入口

- [最终总览 docs/00-final-overview.md](./docs/00-final-overview.md) — 一页结论、竞品格局、产品范围、架构、关键决策、路线与风险
- [文档总索引 docs/README.md](./docs/README.md) — 全部文档、评审记录、阅读路径与版本约定
- [设计索引 docs/design/README.md](./docs/design/README.md) — 设计主干（v1.3，定稿基线 `design@86ed94d`）
- [评审记录 review/README.md](./review/README.md) — 各轮评审/复审结论与合入记录

## 核心结论（详见总览）

- **可行，但有条件**：Rust 生态已覆盖 ZIP/TAR/单流/7z 核心读写，多数为纯 Rust；约束在 CPUI 成熟度、7z/RAR 互通与性能实测、许可合规和范围口径。
- **定位**：安全默认、无广告、响应快、中文体验优秀的跨平台归档管理器；**P0+P1** 的可验收清单才构成“替代 Bandizip 日常使用”。
- **技术**：Rust workspace（`archive-core` / `archive-security` / `archive-platform` / `archive-format-*` / `archive-app` / `archive-cli` / `archive-testkit` + `apps/desktop-cpui`）；CPUI 锁 `=0.4.3` 且有 T1–T5 退路；7z 用纯 Rust `sevenz-rust2`；RAR 只读候选 `rars`（过 S-10 后），`unrar` 永不默认；RAR 写入不做；两档构建（标准版唯一默认 C 后端为 `zstd`；pure-rust 档去掉 zstd）；MSRV 1.93。
- **安全不外包**：自研解压计划器与写入管道；拒绝路径穿越与链接；配额按实际输出计数；私有暂存根 + 逐条 rename；不声称整任务回滚；禁 `zip::extract()`。
- **状态**：评审定稿通过（P0=0，所有 P1 关闭）；实现未开始，所有性能/互通为待实测目标，先做 M0 Spike S-1..S-13。

## 基线

- `dev@ca9d3a7`：评审员合入的最终文档（设计 `docs/design@86ed94d` v1.3 / tech-research v1.4；分析 A v3.1 `3c1d6a8`；分析 B v2.2 `7ec8025`；评审记录 `review/`）。
- Lead 在 dev 上新增 `docs/00-final-overview.md`、`docs/README.md`、根 `README.md` 后合入 `main`。
- 日期：2026-12-30（Asia/Hong_Kong）；产品代号暂定；所有竞品价格为当日快照，引用见各文档证据表。
