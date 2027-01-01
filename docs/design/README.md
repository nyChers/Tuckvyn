# 设计文档索引（docs/design）

> 项目：用 Rust 构建跨平台桌面归档管理器　正式名称：**Tuckvyn**（2026-12-31 用户选定；原工作代号 Kestrel 退役，不使用任何竞品名称/图标）
> 分支：`docs/design`　作者：产品架构师　访问日期：2026-12-29；预研修订 2026-12-30；**第二轮修订 2026-12-31（v2.0 rev2：双模式 + 功能版图 + AI 交付计划；按 analyst-a-r2/b-r2 证据调档；reviewer-r2 评审修订 v2.0 rev3：06/07/08 与 00–05 同步，FS 白名单、原地解压恢复规则、G 表映射、工时 697 h；rev5 为 D-R2-15..18 旧口径清理，无范围/架构变更；rev5：G7 追溯对齐（05 S-COD-3 纳入 BZip2、06 C-3 依据列）；**v2.1（2027-01-02）：编解码核心复用分层（新增 09：API/common/provider/suite/conformance），模块族同步为 Tuckvyn-*；不改范围、工时与门槛）**）
> 阶段：**研究/设计文档，不含产品实现代码，不复用竞品源码**

## 阅读顺序

| 顺序 | 文件 | 内容 | 状态 |
|---|---|---|---|
| 0 | [tech-research.md](./tech-research.md) | 技术预研 v1.4：CPUI 评估与证据、Rust 压缩库矩阵、7z 写入策略、RAR 边界、许可/打包约束、Spike S-1..S-13 | 已提交（v1.4，2026-12-30；Spike 编号冻结，新增项见 05 §2/06 §5） |
| 1 | [analysis-review.md](./analysis-review.md) | 对分析员 A v1–v3、B v1–v2 的书面评审意见（P0/P1/P2、逐条依据、设计采纳映射、事实更正） | v2（第一轮）；第二轮：A `hatchzip-analysis.md`（r2，commit 8776785）+ B `feature-demand-and-rust-ecosystem.md`（r2，commit 89fdeac/dcf2ffb），已并入，逐条回应见 REVISION §9 |
| 2 | [00-prd.md](./00-prd.md) | 目标用户、场景/JTBD、竞品取舍、PRD 需求、非目标、假设与验证 | **v2.1**（内容基线 v2.0 rev4） |
| 3 | [01-mvp.md](./01-mvp.md) | MVP 范围与 P0/P1/P2 优先级、不做清单、验收标准（Given/When/Then + 指标） | **v2.1**（内容基线 v2.0 rev4） |
| 4 | [02-architecture.md](./02-architecture.md) | 总体架构、workspace/crates（含编解码六 crate 分层）、进程与线程模型、任务/取消/背压、关键数据流、接口/数据模型、错误模型、可观测性、可测试性 | **v2.1**（含 CodecProvider 端口） |
| 5 | [03-security-and-formats.md](./03-security-and-formats.md) | 格式与编解码策略（读写矩阵/回退）、安全模型（Zip Slip/链接/炸弹/权限/临时文件/原子写/密码）、跨平台抽象、打包分发 | **v2.1** |
| 6 | [04-tech-selection.md](./04-tech-selection.md) | 综合技术选型：CPUI 主选与退路决策表、GUI 对比、双模式与 C/C++ 边界、MSRV、7z/RAR 决定、许可合规与 SBOM | **v2.1**（双模式选型） |
| 7 | [05-roadmap-and-testing.md](./05-roadmap-and-testing.md) | Spike 清单、测试策略、性能目标与基准方法、风险登记表、AC 追踪（路线/排期以 08 为准，WBS 降级为历史参照） | **v2.1** |
| 8 | [06-dual-mode.md](./06-dual-mode.md) | **高性能模式 vs 纯 Rust 模式**：CodecProvider 边界、构建变体/feature flags、按算法目标选择表（待 S-COD 认证）、纯 Rust 收敛路线与 benchmark 门槛（G 表；唯一映射见 §5.3）、许可/体积/性能风险 | **v2.1** |
| 9 | [07-feature-plan.md](./07-feature-plan.md) | 基于证据的功能优先级与目标版本：预览/媒体、Shell 右键、包内编辑、拖出解压、智能解压、编码检测、测试/修复、分卷/SFX、CLI/MCP；CPUI 缺口与降级、安全/一致性/原子性（含低磁盘原地解压取舍与恢复规则）；v2.1 仅命名同步 | **v2.1**（内容基线 v2.0 rev4） |
| 10 | [08-ai-delivery-plan.md](./08-ai-delivery-plan.md) | 版本迭代路线图 v0.1→v1.0→后续；按版本/模块/任务拆解；AI 活跃工时、三档日历、token 预算与假设、校准检查点、超支控制（**估算非承诺**） | **v2.1** |
| 11 | [09-codec-core-reuse.md](./09-codec-core-reuse.md) | 编解码核心复用分层：六 crate（api/common/rust/hp/suite/conformance）、依赖方向、feature 归属、外部复用示例、发布与验收（v2.1 新增） | **v2.1** |
| 12 | [REVISION.md](./REVISION.md) | 设计文档各轮修订记录（含对评审员/分析员意见的逐条回应） | **v2.1（§1–§8 第一轮 v2.0；§9 第二轮 rev2/rev3/rev4/rev5；§10 v2.1 编解码复用分层与命名同步）** |

## 一页结论（TL;DR，v2.1）

1. **双模式（新）**：每个平台发布两个一等变体——**HP 高性能（默认）**：按算法目标选择（待 S-COD 认证；Deflate→libdeflate；Zstd→C zstd 1.6.0；LZMA/XZ、BZip2、AES/CRC 用 Rust 实现；Brotli/LZ4 由 S-COD-4/5 判定是否切 C；Store 直通）；**PR 纯 RUST**：零第三方 C/C++ 编解码（Deflate→zlib-rs；Zstd 只读 ruzstd、**写关闭直到 G4**；LZMA→lzma-rust2；BZip2→libbz2-rs-sys；Brotli→brotli；LZ4→lz4_flex；AES/CRC→RustCrypto）。容器/安全管道与编解码之间是自研 **`CodecProvider` 端口**（`tuckvyn-codec`）；变体由互斥 feature `mode-hp`/`mode-rust` 决定，CI 分变体断言（PR 无 C 编解码）。**旧"默认仅 C zstd"口径废止**。详见 [06-dual-mode.md](./06-dual-mode.md)（rev3：HP/PR 共享 `tuckvyn-codec-common`；G 表判定阶段与 08 版本一一映射、R4 只做默认切换、终局为条件目标；见 06 §5.3）。**v2.1 复用分层**：`tuckvyn-codec`（API 契约）← `tuckvyn-codec-common`（共享纯 Rust 算法，按算法 feature）← `tuckvyn-codec-hp`/`-rust` 两 provider；`tuckvyn-codec-suite` 是唯一模式装配/默认 provider（`provider()`/`caps()`，`mode-hp` 默认、`mode-rust` 互斥）；`tuckvyn-codec-conformance` 仅 dev 双 provider 差分。格式层只依赖 API 并由 app 注入 provider，核心可被外部项目直接复用（见 [09-codec-core-reuse.md](./09-codec-core-reuse.md)）。
2. **UI 用 Rust + CPUI，锁定 `=0.4.3`**（升级仅 0.4.x 且过 S-1..S-6 回归与 REVISION）；CPUI 只在 `tuckvyn-desktop`，核心/格式/安全/应用层不依赖 CPUI 类型；退路 T1–T5 见 04 §1。
3. **格式**：ZIP（`zip` 9.10.1，禁 `extract()`）、TAR 系列、GZ/XZ/BZ2/ZST/LZ4 单流、7z（`sevenz-rust2` 0.30，两变体）、**RAR 只读为 P0（v0.2 起）**：默认候选 `rars` 0.13.6 过 S-10 四门槛，否则路径 2 opt-in `unrar`（AC-P-07）；**RAR 写入不做**；**不做密码恢复算法**；有限结构修复仅 ZIP、P2 / v2.0（A §7、B §2.6；07 §3.7）。
4. **功能优先级（rev2，按 B r2 证据调档；v1.0 = 日常基线、不堆功能）**：**v0.3** 文本/hex 预览、Shell 右键/关联（Win 基础）、拖出缓存基线、智能解压、编码自动检测、测试；**v0.4** 并行解压、CLI beta（`edit` 随 ZIP 编辑 v1.1）；**v0.5** 无障碍、稳定性硬化；**v1.0** Shell 完整（Win11 顶层；macOS Finder 顶层条件 SF-10）、MOTW、批量、CLI GA、双模式；**v1.1** 图片预览、ZIP 包内编辑（原子重写）、流式"无临时文件"拖出（Win/macOS）、分卷读+ZIP 分卷写、便携版、密码本、哈希清单、单流扩展写；**v1.2** 纯 Rust 收敛判定（G3/G4，Zstd 读写）、7z 分卷写评估、原地解压 7z 评估；**v1.3 最早** 纯 Rust 默认切换（条件，通过才发生）；**v2.0** 7z 包内编辑、MCP（只读+写，写默认关闭）、SFX 读、有限结构修复（ZIP）、媒体元数据。**低磁盘原地解压（HatchZip 式）不是 v1.0 功能、不是默认解压模式**：v1.0 只做解压前空间预算预检（O6）；v1.1 仅实验 PoC（独立 feature `lowspace-poc`、默认构建不含、显式确认、独立引擎、OS 非伪造 profile 句柄、restore 可恢复；G1–G12 + A1–A12 全过；GA 门槛 v2.0），未过门槛不发布（07 §3.6、03 §3.11）。E 表证据分档见 07 §0；详见 [07-feature-plan.md](./07-feature-plan.md)。
5. **安全不外包**：自研解压计划器 + 写入管道；默认拒绝符号链接/硬链接、越界路径、ADS/保留名；配额超限报错不截断；私有暂存根 + 逐条 rename（不声称整任务回滚）；句柄相对 no-follow 防 TOCTOU（03 §3.4/§3.5）。预览/媒体不执行内容、白名单+限额+worker 隔离（03 §3.8）；编辑为原子重写（03 §3.9）；拖出缓存/流式不写"成功截断"（03 §3.10）；原地解压 journal 先于 truncate（03 §3.11）。
6. **交付计划（新）**：v0.1（内部 alpha）→ v0.2（公开 alpha，PR 预览发布）→ v0.3–v0.5 → v1.0 GA → v1.1 → v1.2/v2.0；**AI 活跃工时 + 三档日历（低/中/高）+ token 预算（输入/输出，±40%）**，估算非承诺；CP-0..CP-4 校准与 80%/100% 超支控制见 [08-ai-delivery-plan.md](./08-ai-delivery-plan.md)（v1.0 累计约 697 AI 活跃小时，日历低档 ~14.0 周 / 中档 ~18.0 周 / 高档 ~25.0 周；全周期至 v2.0 约 1168 h / 中档 29.5 周；这些是估算，不是承诺）。
7. **MSRV 统一 Rust 1.93**（`sevenz-rust2` 0.30 要求；Cargo.lock + rust-toolchain 固定）。
8. **未实测项全部登记为 Spike**：S-1..S-14、S-COD-0..6、S-Shell-1、SPIKE-EDIT-7Z、SPIKE-DRAG-1（05 §2、06 §5）；不得把自述数字写成验收承诺。

## 证据与标注约定

- **[A]** 一手来源（官方文档/仓库 LICENSE/源码/Cargo.toml/RustSec/注册表），链接与访问日期见 `tech-research.md` §6、各分析员证据表。
- **[B]** 自述、未独立复现的数据或内部评审记录。
- **[推断]** 架构师判断；**[待验证]** 本轮未实测/未取得一手证据，关联 Spike ID。
- 本轮**未运行**任何竞品或原型（无性能实测、无 CPUI 实机验证、无 7z/RAR 互通实测）；所有性能数字与验收阈值均为**待实测目标**，有基准方法（05 §4、06 §5），不是既成事实。
- 术语：**P0=v1.0 必须（GA 范围）**；P1=v1.1 及后续（明确不阻塞 v1.0）；P2=更远/机会性；Won't=明确不做。版本映射见 07 §2；旧 v1.x 的 P0/P1/P2 口径由 07 §2 重述（旧 P1 的 RAR/右键/拖出缓存/编码自动 现为 P0；旧 P2 的 CLI/并行 现为 P0；图片预览=P1/v1.1；包内编辑=P1（ZIP v1.1）/P2（7z v2.0）；MCP=P2/v2.0；旧 Won't 的包内编辑、单 C 后端已改）。

## 当前未决问题（截至 v2.1）

| # | 未决问题 | 影响 | 处理方式 | 责任 |
|---|---|---|---|---|
| Q1 | `rars` 0.13.6 对 RAR4/RAR5、固实、加密头、分卷的兼容性与正确性未实测；特性子集待 P-0 | 决定默认 RAR 只读进 v0.2 默认是否通过（P0） | Spike S-10（v0.2 前，08）；未过转路径 2 opt-in（AC-P-07） | 架构师+法务 |
| Q2 | `sevenz-rust2` 0.30 的加密头、多卷、恢复记录、ABI 与 7-Zip 26.06/Bandizip 8.03 互通未实测；PR 的 Zstd 写关闭/端口注入（rev2：S-COD-2 zstd+rust-backend 预发布路径；ruzstd 1.5.9 待测） | 决定 7z 能力边界与是否触发 7-Zip C++ 可选后端 | Spike S-9（HP 与 PR 两变体） | 架构师 |
| Q3 | CPUI 0.4.3 的拖出 `prepare` 同步、IME、大列表、无障碍、文件对话框、拖放流（IDataObject/NSPromise）、文件关联/Services | 决定拖出流式、右键、预览与交互设计 | Spike S-1..S-7、S-Shell-1、SPIKE-DRAG-1（07 §4 T-1..T-8） | 架构师+UI 实现 |
| Q4 | 双模式逐算法门槛（Deflate/Zstd/LZMA/BZip2/Brotli/LZ4/AES）与 `zip` raw 入口/最小 fork 成本未实测；v2.1 编排的 feature 组合与外部复用发布尚未实测 | 决定 HP 哪些算法切 C、PR G 表差距、体积是否 ≤3.5 MB；验证 suite/common 分层不泄漏 C 依赖 | Spike S-COD-0..6（06 §5，v0.2 起每季度复测）；K-0.1-05 的 suite 双开/双关 fail 测试与外部复用发布干跑（09 §4/§7） | 架构师 |
| Q5 | `bzip2` 纯 Rust 后端（`libbz2-rs-sys`）许可文本法务确认；HP 新增 C 依赖（libdeflate/zstd/按门槛 brotli/lz4/liblzma）+ 候选 sirocco/libdeflate_nrp（许可证以 06 §5 S-COD-1 登记为准，[待验证]）许可与 NOTICE | 决定两变体许可清单与 SBOM | Spike S-11（分变体） | 法务+架构师 |
| Q6 | 包内编辑（ZIP v1.1 / 7z v2.0）与原地解压（v1.1 仅实验 PoC；GA 门槛 v2.0）的原子性/崩溃恢复门槛 | 决定编辑进入版本与原地解压是否提供实验开关/GA | SPIKE-EDIT-7Z、S-14（07 §3.4/§3.6、03 §3.9–3.11） | 架构师+评审员 |
| Q7 | Bandizip 用户对广告/付费墙的敏感度（H1）与功能需求排序（B 第二轮）未验证 | 影响定位、商业模式与功能优先级 | H1 用户研究；已并入 B r2（commit 89fdeac/dcf2ffb）；需求证据见 07 §0/§1，H1 待用户研究 | 分析员/产品 |
| Q8 | 产品名已定为 Tuckvyn（2026-12-31）；正式商标检索、域名与商业模式未定 | 影响品牌与分发，不影响架构 | 商标/域名检索与商业模式立项后另行处理；设计不使用竞品名称 | Lead/产品 |
| Q9 | AI 交付估算（活跃工时/日历/token）为估算非承诺；模型/路由切换后口径可能漂移 | 影响排期与预算 | 08 §5 CP-0..CP-4 校准；±40% 区间；§6 超支控制 | 架构师/Lead |

## 如何反馈

- 评审员/分析员请按文件 + 章节 + 编号（如 `06 §4`、`07 §3.6 §3.7`、`A-R2-P1-01`）提出；设计修订在 `REVISION.md` 逐条回应并标注状态（采纳/部分采纳/不采纳+理由）。
- 已登记为"待验证"的条目不要作为事实引用；若你有一手证据推翻了某个"事实"，请给链接与访问日期，架构师会在下一版更新并同步 Spike 清单/06 G 表。
