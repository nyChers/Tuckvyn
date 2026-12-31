# 跨平台桌面压缩工具「Tuckvyn」— 研究与架构文档

用 Rust 构建跨平台桌面归档管理器，长期目标替代 Bandizip 的日常使用。本仓库当前处于**研究与架构设计阶段**：两轮独立竞品分析（含 HatchZip 专项、功能需求与 Rust 生态）、PRD/MVP、架构、安全与格式、技术选型、双模式架构、功能规划、AI 交付计划、路线与测试、多轮评审记录与最终总览；**暂无产品实现代码**（按用户要求，先完成研究与架构设计再进入实现）。

## 阅读入口

- [最终总览 docs/00-final-overview.md](./docs/00-final-overview.md) — 一页结论、两轮研究更新、竞品格局、v1.0 范围、双模式架构、路线估算与风险
- [文档总索引 docs/README.md](./docs/README.md) — 全部文档、评审记录、阅读路径与版本约定
- [设计索引 docs/design/README.md](./docs/design/README.md) — 设计主干（v2.0 rev5，定稿基线 `design@f0c7746`）
- [第二轮评审记录 review/r2-review.md](./review/r2-review.md) — 问题关闭总表、设计定稿结论与合入记录
- [命名建议 docs/naming-proposal.md](./docs/naming-proposal.md) — 原工作名 Kestrel 淘汰理由与替代候选（Tsummo、Tuckvyn、Caskove、Kistoro、Pakkari；2026-12-31 初筛）；用户于 2026-12-31 选定 **Tuckvyn** 为正式名称

## 核心结论（详见总览）

- **可行，但有条件**：Rust 生态已覆盖 ZIP/TAR/单流/7z 核心读写与 RAR 只读候选；约束在 CPUI 成熟度、7z/RAR 互通与性能实测、纯 Rust 达标程度、许可合规和范围口径。
- **定位**：安全默认、无广告、响应快、中文体验优秀的跨平台归档管理器；以 v1.0 的可验收操作清单作为“替代 Bandizip 日常使用”的判据。
- **双模式**：**HP 高性能（默认）**按算法目标选择（Deflate→libdeflate、Zstd→C zstd、LZMA/XZ/BZip2/AES/CRC 用 Rust 等，待 S-COD 认证）；**PR 纯 Rust**全链路无第三方 C/C++ 编解码（zlib-rs、ruzstd、lzma-rust2、libbz2-rs-sys、brotli、lz4_flex、RustCrypto；Zstd 写在 G4 前关闭）。模式差异只在 `archive-codec` 端口与 provider；纯 Rust 成为默认是**条件目标**（最早 v1.3，最晚 v2.0 评估；未达标保持 HP 默认）。
- **范围**：v1.0 只做日常基线（Shell 右键、智能解压、编码检测、拖出缓存、测试、深色/高 DPI、MOTW、批量、CLI、双模式、ZIP/7z 读写、RAR 只读）；图片预览、ZIP 包内编辑、流式拖出、分卷、便携、密码本、哈希 → v1.1；7z 包内编辑、MCP、SFX 读、有限 ZIP 修复 → v2.0。
- **HatchZip 式低磁盘原地解压**：不进入 v1.0（仅解压前空间预算预检）；v1.1 仅默认关闭的实验 PoC；GA 门槛在 v2.0；默认解压永远“私有暂存根 + 原子提交”，原包不被逐步截断；journal 先于截断、恢复不覆盖不静默丢弃、先拒绝高风险包。
- **安全不外包**：自研解压计划器与写入管道；拒绝路径穿越与链接；配额按实际输出计数；禁 `zip::extract()`；高风险功能（包内编辑/流式拖出/原地解压）各有独立原子或恢复协议与 kill-point 测试。
- **估算**：v1.0 约 697 AI 活跃小时、日历低/中/高 14.0/18.0/25.0 周；v1.1 905 h；v2.0 1,168 h / 中档约 29.5 周（均为估算非承诺，详见 08）。
- **状态**：第二轮评审定稿通过（P0 1/1、P1 7/7、P2 16/16 全关闭）；实现未开始，所有性能/互通为待实测目标，先做 M0/Spike（S-1..S-14、S-COD-0..6、S-Shell-1、SPIKE-DRAG-1、SPIKE-EDIT-7Z）。
- **命名**：正式名称定为 **Tuckvyn**（2026-12-31 用户选定，原工作代号 Kestrel）；命名初筛曾推荐 Tsummo（Tuckvyn 位列第二）。本仓库文档、CLI 与标识已统一更名为 Tuckvyn/tuckvyn；正式商标与域名检索仍待办（详见总览 Q8 与命名建议）。

## 基线

- `dev@0ea9882`：评审员合入的第二轮最终文档（设计 `docs/design@f0c7746` v2.0 rev5；分析 A `docs/analysis-a@533a31f`；分析 B `docs/analysis-b@0a99d5a`；评审记录 `review/notes@acdd07d`）。
- Lead 在 dev 上更新 `docs/00-final-overview.md`、`docs/README.md`、根 `README.md` 后合入 `main`。
- 2026-12-31 命名初筛：`docs/naming-proposal.md`（分析员 A/B 独立筛查 + 评审员复核 + Lead 综合）；未做官方商标检索，不构成法律意见。
- 日期：2026-12-30（第一轮）、2026-12-31（第二轮）（Asia/Hong_Kong）；产品正式名称 Tuckvyn（2026-12-31 用户选定，原工作代号 Kestrel）；所有竞品价格为当日快照，引用见各文档证据表。
