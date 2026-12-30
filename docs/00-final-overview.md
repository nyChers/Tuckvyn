# 00 · 最终总览：Rust 跨平台桌面压缩工具「Kestrel」研究与架构结论

> 性质：**研究与架构设计交付**，不含产品实现代码，不构成实现验收。
> 基线：`dev@ca9d3a7`（设计 `docs/design@86ed94d`，v1.3 / tech-research v1.4；分析 A v3.1 `3c1d6a8`；分析 B v2.2 `7ec8025`；评审记录 `review/`）。
> 日期：2026-12-30。产品代号 **Kestrel** 暂定，正式命名待立项确定；不使用任何竞品名称/图标。
> 本轮没有运行构建、原型、基准或任何竞品实测；文中所有性能数字与互通结论均为**待实测目标**（方法见 [05-roadmap-and-testing.md](./design/05-roadmap-and-testing.md) §4）。

---

## 1. 一页结论

1. **可行，但有条件。** Rust 生态已能覆盖 ZIP / TAR / 单流（gz、bz2、xz、zst）/ 7z 的核心读写，多数有纯 Rust 实现；RAR 只读有 `rars` 纯 Rust 候选与 `unrar` 可选 C++ 封装。真正的约束不是“能不能写”，而是 **CPUI 的生产成熟度、7z/RAR 互通与性能的实测、纯 Rust 边界与许可合规、以及“替代 Bandizip 日常”的范围口径**。
2. **产品定位**：安全默认、无广告、响应快、中文体验优秀的跨平台归档管理器；以「P0 + P1 的可验收操作清单」作为“替代 Bandizip 日常使用”的判据，不用“覆盖 80% 场景”这类无来源表述，也不逐项对标 Bandizip Pro（修复、密码恢复、杀毒扫描、图像预览等增值能力明确不做或后置）。
3. **技术路线**：Rust workspace；UI 用 **CPUI 锁定 `=0.4.3`**（仅存在于 `desktop-cpui`，有 T1–T5 退路）；格式与安全层自研编排，压缩算法复用成熟库；**两档构建**——标准版（唯一默认 C 后端是 `zstd`/`zstd-sys`）与 pure-rust 档（不含 zstd）；7z 用纯 Rust `sevenz-rust2` 0.30；**RAR 只读用 `rars` 0.13.6（过 S-10 后），`unrar` 永不默认**；**RAR 写入不进入产品范围**（成熟度与法务风险，而非“法律禁止”）。
4. **安全不外包**：自研解压计划器与写入管道，禁止调用 `zip` 的 `extract()` 落盘 API；拒绝路径穿越、默认拒绝链接、配额对实际输出字节计数、私有暂存根 + 逐条 rename 提交（已提交条目保留并报告，不声称整任务回滚）。
5. **交付状态**：4 份设计主干 + 技术预研 + 两份独立竞品分析 + 多轮交叉评审与复审；**P0=0，所有 P1 关闭**，设计定稿通过。实现尚未开始，因此**没有实现验收**；进入实现前先做 M0 的 Spike S-1…S-13。

---

## 2. 竞品格局（2026-12-29/30 快照）

一手证据与访问日期见 [分析 A 证据表](./analysis-a/competitor-analysis.md) §12/§14 与 [分析 B 证据清单](./analysis-b/evidence.md)。

| 竞品 | 许可/形态 | 平台（快照） | 用户为何用它 | 对我们的含义 |
|---|---|---|---|---|
| **Bandizip** | 闭源商业，Bandisoft | Windows 8.03（2026-12-20）；另有独立 Mac 产品 | 40+ 格式读、体验标杆、Windows 壳集成；**Standard 免费但含广告**，去广告/高级功能属 Pro/Enterprise（Pro 中文页 ¥199 买断；企业约 ¥133/台，2 台起）；Pro 含密码管理器、修复、图像预览、密码恢复、反恶意软件扫描 | 直接对标对象；**免费≠无广告、免费≠修复/预览**；“用户对广告/付费墙敏感”是待验证假设 H1（不进入架构） |
| **7-Zip** | 开源：LGPL + unRAR restriction 代码 + BSD | Windows 26.06（2026-11-06）GUI；Linux/macOS 官方仅 console | 压缩率与格式的参考实现、无广告 | **兼容/性能测试对照**（隔离机/夹具，不随产品分发）；默认不链接其 C++ 代码，仅在 S-9 触发条件成立后评估可选后端 |
| **NanaZip** | 开源：自有 MIT + 7-Zip License（及资源 CC BY-ND） | Windows 10 2004+，7.0.1935.0（2026-12-18），MSIX/便携 | 7-Zip 衍生 + 现代 Win11 右键/智能解压/MOTW/策略 | 壳集成思路参考；**不派生其代码**（其 Windows 壳与我们三平台目标不同） |
| **ZipLark** | 开源 MIT（RAR 解压依赖 libunrar，受 UnRAR 许可约束） | Windows/macOS/Linux；Tauri 2 + Rust；CLI + MCP；快照版本 v0.7.0/官网 0.6.0 口径不一 | 读 ZIP/RAR/7z/tar/ISO/cab 等，写 ZIP/7z/tar，包内原地增删改，CLI `--json`，MCP，安全默认定位 | 最接近的先行者；说明“核心 + CLI/自动化”可复用；**不复制其代码**；RAR 走 UnRAR 的许可边界需吸取 |
| **Ziplyn** | 开源 MIT（含上游 doaipm 版权；CPUI Apache-2.0 需带 NOTICE） | Windows/macOS/Linux；Rust + CPUI + `ziplark-core`；v1.1.1（2026-12-26），仓库 2026-12-18 创建 | 自述 22 读/13 写、预览、嵌套下钻、grep、diff、哈希清单；RAR 经 UnRAR 只读 | **证明 CPUI 能跑多格式 GUI**；但年轻（8 天到 v1.1.1）样本，**不作工期/性能证据**，只作 CPUI 实机参考 |
| **Keka** | macOS 商业/捐赠，官网免费下载 + Mac App Store 付费；仓库未识别到 LICENSE → **不得称开源** | macOS（官网 v1.6.8） | 拖 Dock 即压缩、7z AES-256、分卷、格式覆盖广 | macOS 交互参考；不复制其代码/图标；许可须实测 |
| **PeaZip** | 开源 LGPLv3，Lazarus/FreePascal | Windows/Linux/macOS；11.5.0 | 读 200+ 格式、无广告、RAR 解压开箱即用、可导出 CLI 脚本 | 说明“全格式 + 免费”是另一条路线；我们不在 v1 追求长尾格式数量 |
| **WinRAR / WinZip / BetterZip** | 闭源商业 | WinRAR（Win 7.30，RAR 算法专有）；WinZip（订阅）；BetterZip 6（macOS，包内原地编辑/预览/工作流） | RAR 创建与恢复记录；企业策略与合规；macOS 包内编辑 | 不追 RAR 创建与付费工作流；BetterZip 的包内体验是 P1/P2 参照 |

补充：BreeZip（Windows，闭源免费，解压定位，Store 快照显示 Premium 内购）与 The Unarchiver / `unar`（老牌只读、跨平台 CLI 参考）见两份分析文档 §3。

---

## 3. 机会点与差异化建议（A/B 调研 → 设计取舍）

- **安全默认**：路径穿越/链接/炸弹/保留名/ADS/临时文件与 TOCTOU 全部进引擎强制路径，并在 UI/报告中给出逐条拒绝与原因；竞品多把安全作为实现细节，安全默认 + 可审计报告可作为可感知差异（对应 `archive-security` 独立 crate、完整验收 AC-S）。
- **中文文件名体验**：无 UTF-8 标志位的 GBK 名称按 CP437 兜底显示、不猜测，提供编码菜单一键切换 GBK/GB18030，非法 UTF-8 显示替换符并标记 `EncodingIssue`；自动检测 GBK 不作 P0（Bandizip 官方帮助自述自动检测按 DOS 代码页估算、不保证 100% 准确，E60–E63）。
- **无广告、无遥测、轻量、跨平台一致**：P0 操作抓包无出站请求，默认日志不含文件路径/名称（AC-P-03）。
- **纯 Rust 优先 + 两档构建**：默认使用纯 Rust 编解码库，标准版只保留 `zstd` 一个 C 后端；pure-rust 档去掉 zstd。供应链可控，便于打包审计与 SBOM（S-11）。
- **内核与 UI 解耦**：`archive-app` 命令/事件模型可无头测试，为 CLI（P0 内部/测试用；P2 对外稳定）与未来的自动化能力保留空间。
- **预览/检索**：新一代竞品（ZipLark、Ziplyn）已展示预览、检索、校验、diff 的形态；我们只把**包内预览**放进 P1；搜索/差异、包内编辑、完整性测试报告等留在 P2（校验按 [01-mvp.md](./design/01-mvp.md) 的 P1 条目处理），避免 MVP 被长尾功能拖垮。
- **不追**：RAR 创建、密码恢复、完整修复（仅“完整性测试 + 尽力恢复”，真正修复不做）、杀毒扫描、云同步、移动端、40+ 长尾格式的“全覆盖”。

---

## 4. 产品定义与范围（详见 [00-prd.md](./design/00-prd.md)、[01-mvp.md](./design/01-mvp.md)）

**目标用户**：① 中文个人日常用户（首要 Windows，覆盖 macOS 与 Linux；频繁下载/解压、对广告与付费墙敏感）；② 开发/运维等技术用户（脚本、批处理、可预期退出码）；③ 进阶归档维护者（非 MVP 重点）。

**核心场景（JTBD）**：打开并浏览包内、保留目录结构安全解压、批量解压/压缩、创建可分享的归档（ZIP/7z/TAR）、密码与错误诊断、拖放与右键的快速路径、跨平台一致的轻量体验。

| 级别 | 内容 |
|---|---|
| **P0（MVP）** | ZIP / TAR / 单流（读 gz、bz2、xz、zst；写仅 `.gz`）的浏览、解压、创建、测试；7z 基础读写（LZMA2、固实缺省、AES-256 单卷加密；以 S-9 通过为条件）；CPUI 三平台壳（拖入、文件对话框、队列、进度/取消、密码提示、zh-CN/en） |
| **P1** | RAR 只读（经 S-10 后默认候选 `rars`）；右键/文件关联等壳集成；包内预览；文件拖出；批量队列增强；分卷 |
| **P2** | 包内编辑、对外稳定 CLI/MCP、完整性测试报告、外部后端（触发条件下评估） |
| **Won't** | RAR 创建；密码恢复；真正的损坏修复；杀毒扫描；云同步；移动端；ALZ/EGG 等长尾格式 |

**“替代 Bandizip 日常使用”的达成时点**：**P0 + P1** 才构成替代（P0 缺失 RAR 只读/右键/预览的前置），最终是否达成属**待用户验证**的产品假设，不是本轮结论。

**验收要点**（Given/When/Then 与指标全文见 01 §4、03 §1.2）：
- 格式互通：ZIP 创建与 7-Zip 26.06/Bandizip 8.03 互读、AES-256、ZIP64、UTF-8 中文名；ZIP 读取方法全集（Store/Deflate/Deflate64/Bzip2/Zstd/LZMA/XZ/PPMd + ZipCrypto/AES-128/AES-256）；TAR 与单流；7z LZMA2/固实/AES-256 互通（S-9 条件）。
- 安全：越界/链接/保留名/ADS 一律拒绝不改写；配额超限报错不截断；CRC/AES 认证/提前 EOF 检查；取消或失败时不留下半成品（提交前失败删暂存根，提交阶段失败已提交条目保留并逐条报告，不声称整任务回滚）。
- 可交付性：两档构建断言（标准版仅 `zstd-sys` 为 C 后端；pure-rust 档无 `zstd-sys`）、无广告无遥测（P0 抓包无出站）、三平台冒烟、i18n、密码不落日志。
- 不可信输入不崩溃、不支持格式不写盘；10k/100k 列表后台解析；取消在分块边界生效（≤200ms 为 S-12 校准目标）。

---

## 5. 推荐架构（详见 [02-architecture.md](./design/02-architecture.md)、[03-security-and-formats.md](./design/03-security-and-formats.md)）

### 5.1 Workspace 与依赖方向

```
apps/desktop-cpui ──► archive-app ──► archive-core
archive-app ──► archive-security ──► archive-core, archive-platform
archive-app ──► archive-format ──► archive-format-{zip,tar,sevenz,rar,stream}
archive-cli ──► archive-app（无 GUI，可无头测试）
```

| Crate | 职责 | 硬约束 |
|---|---|---|
| `archive-core` | 数据模型、Reader/Writer trait、错误码、能力描述 | 不依赖任何格式 crate、`cpui`、不写盘 |
| `archive-security` | `ExtractPlan`、路径规范化与包含校验、配额、链接策略、临时文件/原子写、名称清洗 | 不依赖格式 crate；UI 与格式层都不得绕过 |
| `archive-platform` | 文件系统能力、原子替换、锁、临时目录、可用空间、路径字节↔显示、壳集成 trait | 无 GUI 类型 |
| `archive-format-*` / `archive-format` | 各格式 Reader/Writer 与探测 façade | 不做路径安全检查、不做安全写盘；禁 `zip::extract()` |
| `archive-app` | `AppService`、命令/事件、任务队列、取消/背压、视图模型、设置、密码 broker、预览（P1）、诊断 | 不依赖 `cpui`；`cargo test -p archive-app` 无头可跑 |
| `archive-cli` | CLI（P0 内部/测试；P2 对外稳定） | 复用 `archive-app` |
| `archive-testkit` | 合成数据、恶意样本构建、兼容运行器（仅 dev） | 仅测试夹具 |
| `apps/desktop-cpui` | 三平台 UI 壳（壳窗口、原生窗口/托盘、CPUI 界面与事件映射） | **唯一依赖 `cpui` 的 crate**；不直接依赖格式库 |

### 5.2 运行模型与关键数据流

- **线程/任务**：UI 线程只做事件、布局与绘制；每个任务由 `archive-app` 的 worker 执行，进度/结果以事件流回传，队列原子/并发参数由设置控制；打开/浏览后台解析。取消在**分块边界**生效，不以“立即中断线程”为承诺。
- **打开/浏览**：文件句柄 → 格式探测（魔数优先于扩展名）→ 后台解析 → 虚拟列表（10k/100k 不可阻塞 UI）→ 条目元数据（含编码与能力标记）。
- **解压**：Worker 解析元数据（不信任声明的大小/路径）→ `archive-security::build_extract_plan`（accepted/rejected/totals）→ 配额与名称策略检查 → 数据流写入**私有暂存根**（句柄相对 no-follow）→ 提交阶段逐条 rename 到目标 → 事件逐条报告；拒绝即不改写。
- **压缩**：条目枚举 → 读取源文件 → 写入临时输出 → 完成后原子替换目标；任何失败保留原目标不变。
- **拖入/拖出/预览/替换更新**：拖入属 P0；拖出与预览属 P1（拖出可先解压到私有临时目录再交给 OS，退出时清理；预览不可信图片受限解码）；包内替换/更新/删除属 P2。

### 5.3 安全模型（摘要）

1. 路径穿越/绝对路径/`..` 通过规范化与包含校验拒绝（不接受 `zip` 库自带 `extract()` 作为安全接口；安全下限 `zip >= 9.0.5`，并启用头一致性校验以覆盖 RUSTSEC-2026-0548）。
2. 默认拒绝所有符号链接/硬链接条目，不创建任意链接。
3. 保留设备名、ADS（`:` 流）、尾随点/空格、超长/非法字符统一拒绝，三平台一致。
4. 配额按实际解压输出计数，不按声明大小预分配；超限 `LimitExceeded`，不截断产物。
5. 完整性：CRC/加密认证码/AES 认证/提前 EOF/空 AES/头文件名与中央目录一致性检查；损坏即失败且不提交。
6. 临时文件与原子性：每任务独立私有暂存根；提交前失败清理暂存根、旧文件不变；提交阶段失败**已提交条目保留并逐条报告**（不声称整任务回滚）；句柄相对 no-follow 操作防 TOCTOU。
7. 权限：落盘去 SUID/SGID/世界可写位；默认不复制 xattr/ACL。
8. 并发：P0 进程内同一目标根互斥；跨进程锁依赖 S-7 的单实例方案，若失败则锁文件机制提前到 P0。
9. 密码与日志：密码不落日志/崩溃转储；默认日志不含任何文件名/路径，调试级可记 basename；崩溃转储需脱敏。

### 5.4 格式与编解码矩阵（与 03 §1.2 一致）

| 格式/能力 | P0 | 后续 | 库与说明 |
|---|---|---|---|
| ZIP 读/写 | ✅ | — | `zip` 9.10.1，`default-features=false` + 显式特性；禁 `extract()` |
| TAR + 单流（gz/bz2/xz/zst） | 读解压 ✅；写 `.gz` ✅（tar 打包） | 更多单流写入方法 P1/P2 | `tar`、`flate2`、`lzma-rust2`、`lz4_flex`、`bzip2`（纯 Rust 后端） |
| 7z 读/写（LZMA2、固实、AES-256 单卷） | ✅（以 S-9 互通过为条件） | 可选读取方法失败仅降该方法到 P1；写入用到的压缩方法（如 BZip2/Deflate）互操作同属 S-9 | `sevenz-rust2` 0.30（Apache-2.0，MSRV 1.93）；损坏样本任何情况阻断 |
| RAR/RAR5 只读 | ❌（P1） | 分卷/SFX/加密头等能力以 S-10 结果为准 | 默认候选 `rars` 0.13.6（Apache-2.0，纯 Rust）；`unrar` 仅 opt-in，永不默认 |
| RAR 写入 | ❌ | ❌（Won't） | 成熟度与法务风险；非技术不可能 |
| RAR 加密头 / 分卷等细节 | ❌ | P1 评估 | 03 §1.2 逐格标注；未实测一律不作承诺 |
| 长尾格式（ALZ/EGG/CAB/WIM/ISO/DEB/RPM 等） | ❌ | 明确不做或 P2 以后 | 不支持时明确报错、不写盘（AC-F-10） |

编码：中文文件名不自动猜测 GBK；默认 CP437 兜底 + 一键切换；见 §3。

### 5.5 技术选型（详见 [04-tech-selection.md](./design/04-tech-selection.md)）

- **UI**：CPUI **`=0.4.3`**（Apache-2.0；Windows 10 / macOS 13 / Linux glibc 2.28 为目标，均未实测）。退路条件 T1–T5：T1 平台阻塞/IME 30 天未修或连续 2 minor → egui；T2a 关键能力缺口（拖入/对话框/右键/100k 列表性能）→ egui 迁移评估；T2b 仅拖出不可用 → 按 K-4 降级（先解压到私有临时目录再拖出，退出时 + LRU 清理），不换框架；T3 升级破坏迁不完 → 冻结或切退路；T4 维护中断（30 天无提交且无 release 且 issue 无回应，或许可变更/安全事件）→ 冻结 + 启动迁移评估；T5 无障碍不达标 → 适配，仍不行切 Iced 或 Tauri。退路顺序 egui → Iced → Tauri 2.x；迁移成本 2–10 人周（取决于档位）。
- **两档构建**：标准版（zip 特性 `aes-crypto,bzip2,deflate,deflate64,lzma,ppmd,xz,time,zstd`；唯一默认 C 后端 `zstd`/`zstd-sys`）与 **pure-rust 档**（同上但无 `zstd`；若 S-8 证实 `zstd-rs` 可用再纳入）。两档均禁用 `legacy-zip` 与 `bzip2-rs`（后者是 C 绑定）；`bzip2` 0.6.1 默认 → `libbz2-rs-sys`（纯 Rust，许可 bzip2-1.0.6，待法务/NOTICE S-11）。
- **7z**：纯 Rust `sevenz-rust2`；7-Zip C++ 封装默认不引入，仅在 S-9 发现的缺失方法/互操作问题触发条件下评估为可选后端（动态库/独立进程，LGPL + unRAR restriction 合规）。
- **RAR**：默认候选 `rars`（Apache-2.0）；`unrar`/`unrar-sys`（UnRAR restriction）仅显式 feature、不进默认分发、随附许可。rars 的读取特性子集（`default-features=false` + 显式子集）属 **S-10 P-0** 冻结项。
- **MSRV 1.93**（`sevenz-rust2` 0.30 要求），`Cargo.lock` + `rust-toolchain` 固定；Rust 版次与工具链策略见 04。
- **不选**：`lzma-rs`、`xz2`、`sevenz-rust` 0.6.1、C `lz4`、`unar` 等（理由见 04 §3 的分层表）；`liblzma` C 仅作为备选记录，默认不用。
- **许可/供应链**：`cargo deny`/`cargo audit`、SBOM、两档 crate/feature 断言、`cargo tree -d` 归档（S-11）；许可清单与 NOTICE 义务见 04 §4。所有许可结论为工程判断，**不是法律意见**，关键项（libbz2-rs-sys 文本、unrar 路径、rars 特性子集源码）须在进入实现前由法务/源码核对确认。

---

## 6. 关键决策一览

| 决策 | 选择 | 被否决/退路 | 理由 |
|---|---|---|---|
| UI 框架 | CPUI 0.4.3（锁 patch） | egui / Iced / Tauri 2.x（条件 T1–T5） | Rust 原生、轻量、与现有 Ziplyn 样本同栈；但生态年轻，用“锁版本 + 隔离 crate + 退路”控制风险 |
| 7z 写入 | 纯 Rust `sevenz-rust2` | 默认引入 7-Zip C++ | 默认无 C++；若 S-9 发现缺失/互通问题再按触发条件评估可选 C++ 后端 |
| RAR 读取 | `rars` 候选（过 S-10 后默认） | 把 `unrar` C++ 作为默认 | `unrar` 受 UnRAR restriction 约束且永不默认；RAR 只读是 P1（“替代 Bandizip 日常”的必需项）；S-10 不过则按路径 2 重新裁决 |
| RAR 写入 | 不做 | 用 `rars` 开放创建 | 0.13.x 年轻、维护面大、算法专有与独立实现法务风险未评估；非“法律禁止” |
| 纯 Rust | 两档构建（标准版含 `zstd` C 后端；pure-rust 档去掉 zstd） | 强制“全纯 Rust”（去掉 zstd） | 避免为了纯 Rust 牺牲标准版性能；pure-rust 档满足合规/分发偏好；S-8 决定是否可加 `zstd-rs` |
| 中文编码 | 不猜测；CP437 兜底 + 编码菜单一键切换 GBK/GB18030；非法 UTF-8 显式标记 | 默认自动检测 GBK | 自动检测不保证正确（Bandizip 帮助自述）；体验可用且可解释；自动检测留 P1 评估 |
| 性能承诺 | 目标：解压 ≥150 MB/s 且 ≥7-Zip 26.06 单线程 70%；压缩 ≥30 MB/s 且 ≥单线程 60%；100k 列表 ≤1.5s；取消 ≤200ms | “比 7-Zip 快/全面领先” | 不拿未实测数字做承诺；阈值全部为 S-12 待实测目标，方法见 05 §4 |
| 解压/O 写盘 | 私有暂存根 + 逐条 rename；不调用库自带 `extract()`；不声称整任务回滚 | 直接解到目标目录/整任务回滚承诺 | 防 TOCTOU 与半成品；部分提交语义如实报告 |
| 替代口径 | P0+P1 可验收清单；SDK/MVP 无“80% 场景” | 无来源百分比/逐项对标 Bandizip Pro | 可验收、可解释；避免范围蔓延 |

---

## 7. 路线、验证与验收（详见 [05-roadmap-and-testing.md](./design/05-roadmap-and-testing.md)）

**里程碑（估算，非承诺）**：M0 约 2 周（Spike + 骨架 3–4 人日，退出：关键 S 有结论、两档断言可跑、CPUI 锁定）→ M1 约 4 周（引擎 P0 + 安全管道 + CPUI 壳；AC-F 主干与 AC-S 全过，P0 合计约 86–116 人日/10–12 周）→ M2 约 4.5 周（三平台验收、基准、打包签名、RC）→ M3 约 4 周（P1：RAR 只读、预览、拖出、壳集成；按 S-10 决策）。

**Spike 清单（S-1…S-13，全部未实测）**：S-1..S-6 CPUI 平台/DragOut/壳集成/无障碍与编码；S-7 单实例与跨进程锁；S-8 安全管道 + 编码器后端（含两档构建与基准）；S-9 7z 互通（必需项失败→阻断，可选读方法失败→仅降该方法 P1）；S-10 RAR 四门槛 + P-0（rars 读取特性子集源码核实；无法与 write 解耦则失败→路径 2：`unrar` opt-in 或重新裁决）；S-11 依赖审计/SBOM/树断言；S-12 性能基线（含取消时延）；S-13 三平台打包分发（Win NSIS、macOS 公证、Linux glibc 2.28/AppImage）。**任何 Spike 的失败都按 05 的 Go/No-go 显式处理并写 REVISION，不静默降级。**

---

## 8. 未决问题与主要风险（详见 [design/README.md](./design/README.md)「当前未决问题」与 05 §5）

| # | 未决/风险 | 影响 | 处理 |
|---|---|---|---|
| Q1 | `rars` 0.13.6 对 RAR3/4/5/7、固实、加密头、分卷的兼容性与正确性未实测 | RAR 只读是否进 P1/默认构建 | S-10，2027-01 中前结论；含 P-0 特性子集源码核实（本机网络超时未取得） |
| Q2 | `sevenz-rust2` 0.30 的加密头、多卷、恢复记录、NTFS ACL 与 7-Zip 26.06/Bandizip 8.03 互通未实测 | 7z P0 能力边界、是否触发 7-Zip C++ 可选后端 | S-9 |
| Q3 | CPUI 0.4.3 拖出/IME/大列表/无障碍/文件对话框边缘行为未实测 | P1 拖出与 P0 交互设计 | S-1..S-6 |
| Q4 | `zstd` `rust-backend` 成熟度；`libbz2-rs-sys` 许可文本 | pure-rust 档是否含 zst、NOTICE 义务 | S-8、S-11（法务确认） |
| Q5 | 用户对广告/付费墙的敏感度（H1）未验证 | 定位与商业模式（不影响架构） | A 已给验证方法；产品/市场 |
| Q6 | 产品名、商标检索、商业模式未定；RAR 路径 2 的 `unrar` 可选分发需法务签署 | 品牌、分发范围 | 立项后处理；`unrar` 永不默认 |
| R-1 | 所有性能/互通阈值均为未实测目标；本轮无代码、无构建、无性能数据 | 任何数字不得对外当事实 | M0/M1 实测并回填文档 |
| R-2 | 7-Zip C++ 评估条件未触发；`libbz2-rs-sys` 许可、rars 特性子集、SBOM 未完成 | 许可/供应链 | 04 §4、S-10/S-11 |
| R-3 | 文档中的价格/评分/星标/版本为 2026-12-29/30 快照 | 对外引用需注明日期 | 分析文档已标注证据强度与访问日期 |

---

## 9. 文档地图

| 文档 | 内容 |
|---|---|
| [docs/README.md](./README.md) | 全量文档索引、阅读路径、版本与证据约定 |
| [design/README.md](./design/README.md) | 设计索引与一页结论（v1.3，定稿基线） |
| [design/00-prd.md](./design/00-prd.md) | PRD：用户、场景、竞品取舍、非目标、假设 |
| [design/01-mvp.md](./design/01-mvp.md) | MVP 范围与 P0/P1/P2、验收标准（AC） |
| [design/02-architecture.md](./design/02-architecture.md) | 总体架构、workspace/crate、线程/任务模型、数据流、接口/模型、错误与可观测性 |
| [design/03-security-and-formats.md](./design/03-security-and-formats.md) | 格式读写矩阵与回退、编解码策略、安全模型、跨平台抽象、打包分发 |
| [design/04-tech-selection.md](./design/04-tech-selection.md) | 选型决策、CPUI 退路 T1–T5、纯 Rust 与 C 边界、MSRV、许可与 SBOM |
| [design/05-roadmap-and-testing.md](./design/05-roadmap-and-testing.md) | 里程碑、Spike S-1…S-13、测试策略、性能目标与基准方法、风险、任务 |
| [design/tech-research.md](./design/tech-research.md) | 技术预研 v1.4：CPUI 评估、Rust 压缩库矩阵、7z/RAR 决策证据 |
| [design/analysis-review.md](./design/analysis-review.md) | 架构师对 A/B 分析的评审与采纳映射 |
| [design/REVISION.md](./design/REVISION.md) | 设计各轮修订与对评审员/分析员意见的逐条回应 |
| [analysis-a/competitor-analysis.md](./analysis-a/competitor-analysis.md) | 分析 A v3.1：竞品全景、功能矩阵、定价、许可、生态、CPUI 评估、差异化与风险 |
| [analysis-b/competitor-analysis.md](./analysis-b/competitor-analysis.md) | 分析 B v2.2：独立竞品分析、Rust 生态边界与建议 |
| [analysis-b/evidence.md](./analysis-b/evidence.md) | 分析 B 的证据链接清单（含强度与访问日期） |
| [review/README.md](../review/README.md) | 评审记录入口（框架、各轮评审、复审、定稿结论、合入记录） |

---

## 10. 下一步（本轮不做）

1. **不开始实现**：本交付为用户要求的“先研究与架构、不实现代码”，仓库内无实现代码与开发分支。
2. 若立项进入实现：先完成 **M0 Spike**（尤其 S-1..S-4 CPUI、S-8 后端与安全管道、S-9/S-10 互通、S-11 许可与构建断言、S-12 基准、S-13 打包），按 05 的退出标准逐项回填证据，再启动 M1。
3. 需用户/产品侧决定：产品名与商标（Q6）、商业模式与是否接受 RAR 路径 2 的 opt-in 分发（Q1/Q6）、H1 验证（Q5）；关键许可以法务意见为准。
4. 后续任何范围/技术变更须更新 `design/REVISION.md` 并重新走评审，不在实现中静默偏离本总览。
