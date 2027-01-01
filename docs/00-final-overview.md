# 00 · 最终总览：Rust 跨平台桌面压缩工具「Tuckvyn」研究与架构结论

> 性质：**研究与架构设计交付**，不含产品实现代码，不构成实现验收。
> 基线：`dev@0ea9882`（即 `docs/design@f0c7746` v2.0 rev5；分析 A `docs/analysis-a@533a31f`；分析 B `docs/analysis-b@0a99d5a`；评审记录 `review/notes@acdd07d`；四路已由评审员合入 dev，并由 Lead 在 dev 上补充本总览与文档索引后合入 main；**2027-01-02 增补 v2.1**：编解码核心复用分层（09）、`Tuckvyn-codec-suite`、`Tuckvyn`/`Tuckvyn-rust` 构建名统一，其余结论不变）。
> 日期：2026-12-30（第一轮）、2026-12-31（第二轮：HatchZip 专项、功能需求与纯 Rust 生态、双模式设计、AI 交付计划；另含**命名初筛建议**）。用户于 2026-12-31 选定正式名称 **Tuckvyn**（原工作代号 Kestrel 退役；命名初筛曾推荐 Tsummo，Tuckvyn 位列第二，见 [naming-proposal.md](./naming-proposal.md)）。全仓库文档、CLI 与标识已统一更名为 Tuckvyn/tuckvyn；正式商标与域名检索仍待办；不使用任何竞品名称/图标。
> 本轮没有运行构建、原型、基准或任何竞品实测；文中所有性能数字、门槛与互通结论均为**待实测目标**（方法见 [05-roadmap-and-testing.md](./design/05-roadmap-and-testing.md) §4、[06-dual-mode.md](./design/06-dual-mode.md) §5）。

---

## 1. 一页结论

1. **可行，但有条件。** Rust 生态已覆盖 ZIP / TAR / 单流（gz、bz2、xz、zst、lz4）/ 7z 的核心读写与 RAR 只读候选；真正约束是 **CPUI 生产成熟度、7z/RAR 互通与性能实测、纯 Rust 达标程度、许可合规、以及“高风险的原地操作是否值得做”**。
2. **产品定位不变**：安全默认、无广告、响应快、中文体验优秀的跨平台归档管理器；以可验收的操作清单作为“替代 Bandizip 日常使用”的判据，不用无来源百分比，不逐项对标 Bandizip Pro（密码恢复、杀毒扫描等明确不做或后置）。
3. **双模式代替“单一默认纯 Rust”**：同一套代码发布两个一等构建——**HP 高性能模式（默认）**允许 C/C++ 编解码，按算法目标选择、待 S-COD 实测认证；**PR 纯 Rust 模式**全链路无第三方 C/C++ 编解码，自 v0.2 公开发布、v0.3 起标注“合规/可审计推荐构建”。**纯 Rust 成为默认是条件目标（最早 v1.3，最晚 v2.0 评估；未达标则 HP 保持默认、PR 长期可选），不是时间承诺**。
4. **v1.0 只做日常基线**：Shell 右键、智能解压、编码检测、拖出缓存、测试、深色/高 DPI、MOTW、批量、CLI、双模式、ZIP/7z 读写与 RAR 只读（v0.2 起）。图片预览、包内编辑、流式“无临时文件”拖出、分卷、便携、密码本、哈希清单 → v1.1；SFX 读、MCP、7z 包内编辑、有限 ZIP 修复 → v2.0。
5. **低磁盘原地解压（HatchZip 式）不进入 v1.0**：v1.0 只做解压前空间预算预检（O6）；v1.1 仅为默认关闭的实验 PoC；GA 门槛在 v2.0（G1–G12 + A1–A12 全过）。默认解压路径永远是“私有暂存根 + 原子提交”，原包绝不被逐步截断。
6. **交付状态**：6 份设计主干（PRD、MVP、架构、安全与格式、选型、路线与测试）+ 双模式/功能规划/AI 交付计划 3 份新设计 + 编解码核心复用分层（09，v2.1）+ 技术预研 + 两轮独立竞品分析（含 HatchZip 专项、功能需求与 Rust 生态）+ 多轮交叉评审与复审；第二轮 **P0 1/1、P1 7/7、P2 16/16 全部关闭**，设计定稿通过。实现尚未开始，进入实现前先做 M0/Spike。
7. **编解码核心可复用分层（v2.1）**：拆为 `tuckvyn-codec`（API 契约）、`tuckvyn-codec-common`（共享纯 Rust 算法，按算法 feature）、`tuckvyn-codec-hp`/`-rust`（两 provider）、`tuckvyn-codec-suite`（唯一模式装配/默认 provider，`provider()`/`caps()`）与 `tuckvyn-codec-conformance`（dev-only 双 provider 差分）；格式层只依赖 API 并由参数注入 provider，桌面/CLI/MCP 只通过 `tuckvyn-app`，核心可被外部项目直接复用。

---

## 2. 第二轮研究更新（2026-12-31）

### 2.1 HatchZip 专项（[hatchzip-analysis.md](./analysis-a/hatchzip-analysis.md)）

- **是什么**：`xevrion/hatchzip`（MIT OR Apache-2.0 + `LICENSE-UNRAR` 随附 C++ unrar 绑定，**不是纯 Rust**），Rust + Slint 的桌面 App + CLI，2026-10-21 创建、约 10 周 17 个 release（v0.1.0 → v0.2.1，4.3k stars 快照）。读 ZIP/7z/RAR/tar/单流/ISO/UDF 等；0.2.0 起可 `pack` ZIP/7z/zst，0.2.1 起可 `convert`/`edit`（仅 ZIP，整包副本，不是原地）/`cleanup`/`watch`。
- **核心机制**：解压时从归档尾部逆序按格式 unit 解码，写一个 unit 后 `ftruncate`/`SetEndOfFile` 缩短归档；靠 `.hatchzip` journal（版本 3–20）、`.hatchzip-tail`/`.hatchzip-folders`/`.hatchzip-replaced` 等旁路文件记录进度与恢复信息；`restore` 可重封、`--salvage` 抢救。空间峰值≈输出 + 最大 unit + 余量（不是“只要输出大小”）；大文件用 hole punch 并周期回读确认。加密包不可就地；solid RAR 只 keep。
- **风险教训**：作者公开的 `security-triage.md` 有 9 条公告（4 High，v0.1.3–v0.1.11 修复），集中在不可信 resume/journal/tail sidecar、符号/硬链接写出、折叠名覆盖、截断覆盖已消耗归档——**信任锚必须是 OS 句柄/身份，sidecar 不可信不能驱动截断**。其性能是作者自报（紧盘 2.37–2.44GB 解出 2.31GB；宽裕盘普通解压反而更慢），未独立复现，不作我方承诺。
- **我方取舍**：见 [07-feature-plan.md](./design/07-feature-plan.md) §3.6 与 [03-security-and-formats.md](./design/03-security-and-formats.md) §3.11。提交顺序为 `写 part → flush/fsync → 回读校验 → rename → fsync 目录 → 原子写 journal → fsync journal → ftruncate → fsync 归档`；journal 在用户私有 profile、OS 身份绑定；**journal 先于截断**；崩溃恢复以 `run_id`/计划清单 + CRC 补记 committed，不覆盖、不静默丢弃已校验输出；先拒绝加密头/链接/覆盖/跨盘/分卷/压缩 tar/固实等；FS 白名单 NTFS/APFS/ext4/btrfs。

### 2.2 功能需求与 Rust 生态（[feature-demand-and-rust-ecosystem.md](./analysis-b/feature-demand-and-rust-ecosystem.md)）

- **需求证据分级**：深色、Win11 右键、智能解压、编码、CLI、测试、高 DPI 是竞品标配且有公开热度（P0 追平，不包装为差异化）；图片预览、包内编辑、流式拖出是竞品付费差异点、公开需求信号弱（P1 候选，`[推断]`）；分卷/SFX/MCP/便携/密码本/哈希需求弱或未验证。B 的 `review-notes-r2.md` 记录了第二轮 18 条交叉意见与处置。
- **纯 Rust 编解码现状（多为 A 级自述/第三方 dashboard，待 S-COD 复测）**：
  - Deflate：`zlib-rs` 0.6.10 自述与 zlib-ng 持平，但 `sirocco` 0.4.3 自述解压比 libdeflate 1.26 快 25–95%、比 zlib-rs 0.6 快 55–155% → 反推 zlib-rs 解码约为 libdeflate 的 51–80%，**G1≥95% 很可能不达标**；G2 存疑。另一候选 `libdeflate_nrp` 0.4.0（MIT，与 libdeflate 1.26 逐字节一致）MSRV 1.100 与项目 1.93 冲突。
  - Zstd：Trifecta `libzstd-rs-sys` 0.0.1-prerelease.2（2026-12-19 dashboard，对比 zstd 1.5.7，级别 1/3/19）压缩 cycles 0.98–1.01×、解压 1.03–1.09×，但**仍是预发布、编码侧清理未完成**；`zstd-rs` 0.1.0 大帧压缩慢 1.5–2.3×；`ruzstd` 0.9.1 慢 1.4–3.5×。旧文“2027 Q1 路线图”无一手核实，已删。
  - LZMA/XZ：`lzma-rust2` 0.27 自述解码更快、编码 0–3 超 liblzma、4–9 持平；BZip2：`libbz2-rs-sys` 0.2.8 自述快 4.5–14.9%；LZ4：`lz4_flex` 1.0.1 与 C lz4 1.10 持平或更快；Brotli 无 C 对比数据；AES ≥1.5GB/s 未实测。

---

## 3. 竞品格局（2026-12-29/31 快照）

一手证据与访问日期见 [分析 A 证据表](./analysis-a/competitor-analysis.md) §12/§14、[HatchZip 专项](./analysis-a/hatchzip-analysis.md) 与 [分析 B 证据清单](./analysis-b/evidence.md)。

| 竞品 | 许可/形态 | 平台（快照） | 用户为何用它 | 对我们的含义 |
|---|---|---|---|---|
| **Bandizip** | 闭源商业，Bandisoft | Windows 8.03（2026-12-20）；另有独立 Mac 产品 | 40+ 格式读、体验标杆、Windows 壳集成；**Standard 免费但含广告**；Pro/Enterprise 含密码管理器、修复、图像预览、密码恢复、反恶意软件扫描（Pro 中文页 ¥199 买断） | 直接对标对象；**免费≠无广告、免费≠修复/预览**；“用户对广告/付费墙敏感”是待验证假设 H1 |
| **7-Zip** | 开源：LGPL + unRAR restriction 代码 + BSD | Windows 26.06（2026-11-06）GUI；Linux/macOS 官方仅 console | 压缩率与格式参考实现、无广告 | 兼容/性能测试对照（隔离机/夹具，不随产品分发）；默认不链接其 C++，仅 S-9 触发后评估可选后端 |
| **NanaZip** | 开源：自有 MIT + 7-Zip License（及资源 CC BY-ND） | Windows 10 2004+，7.0.1935.0（2026-12-18），MSIX/便携 | 7-Zip 衍生 + 现代 Win11 右键/智能解压/MOTW/策略 | 壳集成思路参考；不派生其代码 |
| **ZipLark** | 开源 MIT（RAR 依赖 libunrar，受 UnRAR 许可约束） | Windows/macOS/Linux；Tauri 2 + Rust；CLI + MCP；版本 v0.7.0/官网 0.6.0 口径不一 | 读 ZIP/RAR/7z/tar/ISO/cab 等，写 ZIP/7z/tar，包内原地增删改，CLI `--json`，MCP | 最接近的先行者（核心 + CLI/自动化可复用）；不复制其代码；RAR 走 UnRAR 的边界需吸取 |
| **Ziplyn** | 开源 MIT（含上游 doaipm 版权；CPUI Apache-2.0 需带 NOTICE） | Windows/macOS/Linux；Rust + CPUI + `ziplark-core`；v1.1.1（2026-12-26），仓库 2026-12-18 创建 | 自述 22 读/13 写、预览、嵌套下钻、grep、diff、哈希清单；RAR 经 UnRAR 只读 | 证明 CPUI 能跑多格式 GUI；但年轻（8 天到 v1.1.1），**不作工期/性能证据**，只作 CPUI 实机参考 |
| **HatchZip** | 开源 MIT OR Apache-2.0 + vendor C++ unrar（`LICENSE-UNRAR`） | Win10/11 x64（未签名）、macOS 签名公证、Linux AppImage、Android beta；v0.2.1（2026-12-30），4.3k★ | 边解压边截断归档的**低磁盘原地解压**（紧盘省空间）、单二进制 GUI+CLI、清理压缩包 | 机制与风险教训来源（见 §2.1）；**原地解压作为默认解压不做**，仅 v1.1 PoC / v2.0 门槛；其速度不作证据 |
| **Keka** | macOS 商业/捐赠；仓库未识别到 LICENSE → **不得称开源** | macOS（官网 v1.6.8） | 拖 Dock 即压缩、7z AES-256、分卷 | macOS 交互参考；许可须实测 |
| **PeaZip** | 开源 LGPLv3，Lazarus/FreePascal | Windows/Linux/macOS；11.5.0 | 读 200+ 格式、无广告、RAR 解压开箱即用 | “全格式 + 免费”另一条路线；v1 不追长尾格式数量 |
| **WinRAR / WinZip / BetterZip** | 闭源商业 | WinRAR（Win 7.30，RAR 专有）；WinZip（订阅）；BetterZip 6（macOS，包内编辑/预览） | RAR 创建与恢复记录；企业策略；macOS 包内编辑 | 不追 RAR 创建与付费工作流；BetterZip 包内体验是 v1.1/v2.0 参照 |

补充：BreeZip（Windows，闭源免费，Premium 内购）与 The Unarchiver / `unar`（老牌只读、跨平台 CLI 参考）见两份分析文档 §3。

---

## 4. 产品定义与范围（详见 [00-prd.md](./design/00-prd.md)、[01-mvp.md](./design/01-mvp.md)、[07-feature-plan.md](./design/07-feature-plan.md)）

**目标用户**：① 中文个人日常用户（首要 Windows，覆盖 macOS 与 Linux）；② 开发/运维等技术用户（脚本、批处理、可预期退出码）；③ 进阶归档维护者（非 v1.0 重点）。

**范围口径**：`P0` = v1.0 GA 必须；`P1` = v1.x 增补（不阻塞 v1.0）；`P2` = v2.0+/研究；`Won't` = 不做。

| 版本 | 目标 | 内容 |
|---|---|---|
| **v0.1.0-alpha（内部）** | 引擎与骨架 | workspace、格式/安全/平台底座、双模式端口、CPUI 骨架、内部 dev CLI |
| **v0.2.0-alpha（公开）** | 可试用 | 核心归档操作（打开/浏览/解压/创建/测试）；手动编码切换；RAR 只读（S-10 通过则默认，否则路径 2 opt-in）；解压前空间预算预检（O6）；PR 预览构建 |
| **v0.3.0-beta** | 日常基线 | Shell 基础（Win 经典菜单 / macOS Services / Linux .desktop）、文本/hex 预览、拖出缓存、智能解压、编码自动检测、测试、深色/高 DPI、MOTW、批量 |
| **v0.4.0-beta** | 并行与 CLI | 并行解压、`tuckvyn` 产品 CLI（beta） |
| **v0.5.0-rc** | 硬化 | 无障碍、稳定性、Win11 顶层菜单与 macOS Finder 扩展、i18n 定稿 |
| **v1.0.0 GA** | 替代日常 | 上述全部 + 双模式 + CLI GA；目标“Bandizip 级日常 + 7-Zip 级读写 + 安全默认” |
| **v1.1.0** | 差异化 | 图片预览、ZIP 包内编辑（原子重写）、Win/macOS 流式“无临时文件”拖出、分卷读 + ZIP 分卷写、便携版、密码本、哈希清单、单流扩展写、**低磁盘原地解压实验 PoC（默认关闭）** |
| **v1.2.0** | 收敛与评估 | 纯 Rust 收敛判定（G3/G4，Zstd 读写）、7z 分卷写评估、原地解压 7z 仅评估 |
| **v1.3.0（条件）** | 提前切换 | 仅当 G1–G12 全过 + 六条硬条件 → 纯 Rust 成为默认；否则不设新日期 |
| **v2.0.0** | 完成形态 | 7z 包内编辑、MCP（只读+写，写默认关闭）、SFX 只读、有限 ZIP 结构修复、媒体元数据、原地解压 GA 门槛（条件） |

**Won't / 不做**：RAR 创建（全阶段；许可、算法专有与实现成本）、密码恢复/破解、真正损坏数据恢复（只做 ZIP 有限结构修复）、杀毒扫描、云同步、移动端、AI 聊天式操作、自研音视频解码播放、SFX 创建、包内编辑 RAR 与分卷加密包、ALZ/EGG 等长尾格式、Linux 无临时文件拖出（降级为有界缓存）、低磁盘原地解压作为默认解压。

**“替代 Bandizip 日常使用”**：由 v1.0 的可验收清单（格式互通、安全、性能、壳集成、编码、CLI 等）构成，最终是否达成属**待用户验证**的产品假设（H1），不是本轮结论。

---

## 5. 双模式架构与推荐技术栈（详见 [06-dual-mode.md](./design/06-dual-mode.md)、[02-architecture.md](./design/02-architecture.md)、[04-tech-selection.md](./design/04-tech-selection.md)）

### 5.1 两个变体、同一套代码

- **HP（高性能，默认）**：每算法/每方向（压缩、解压分别）选“实测最优”实现，允许并实际使用 C/C++ 编解码。
- **PR（纯 Rust）**：构建产物中不含任何第三方 C/C++ 编解码；仅允许 OS 系统 API 的薄 FFI（白名单 + CI 断言：`windows-sys`/`objc2`/X11/Wayland/libc 等，新增需评审）。容器层、安全层、应用层、CLI、CPUI 壳全为 Rust。
- 模式差异**只允许出现在 `CodecProvider` 边界**：`tuckvyn-codec`（API 契约/能力/错误）← `tuckvyn-codec-common`（共享纯 Rust：`lzma-rust2` 0.27.0、`libbz2-rs-sys` 0.2.8、`brotli`、`lz4_flex`、RustCrypto AES/ZipCrypto、`crc32fast`、流适配；按算法 feature、默认空）← `tuckvyn-codec-hp`/`-rust` 两 provider；`tuckvyn-codec-suite` 是唯一模式装配/默认 provider（`provider()`/`caps()`，`mode-hp` 默认/`mode-rust` 互斥），`tuckvyn-codec-conformance` 仅 dev（直接依赖两个 provider 做差分）。格式层 `tuckvyn-format-*` 只依赖 `tuckvyn-codec` 并由 app 参数注入 provider，不得直接调用压缩库；`tuckvyn-app` 为产品装配根，桌面/CLI/MCP 只依赖 app。每个平台两个构建，运行时探测硬件但不运行时切模式（详见 09）。

### 5.2 每算法目标选择（**待 S-COD 认证**；产品文案写“按算法目标选择，性能以 S-COD 实测为准”，不得写“每算法最优”）

| 算法 | HP（默认） | PR（纯 Rust） |
|---|---|---|
| Deflate | libdeflate 1.27（`libdeflater` 1.27.1；若 `sirocco` 实测更快且 fuzz/复现通过可替换） | `zlib-rs` 0.6.10（备选 `miniz_oxide`；G1/G2 很可能不达标） |
| Zstd | C zstd（`zstd-sys` 2.2.1，1.6.0） | 只读 `ruzstd` 0.9.1；写候选 `zstd` 0.14.6 + `rust-backend`（`libzstd-rs-sys` 预发布），**G4 通过前写关闭** |
| LZMA/LZMA2/XZ | `lzma-rust2` 0.27.0（失败再评估 liblzma C） | `lzma-rust2` 0.27.0 |
| BZip2 | `libbz2-rs-sys` 0.2.8 | `libbz2-rs-sys` 0.2.8 |
| Brotli | 视 S-COD-5（C libbrotli 或 Rust `brotli` 9.1.6） | `brotli` 9.1.6 |
| LZ4 | `lz4_flex` 1.0.1 或 C lz4 1.28.1（待 S-COD-4） | `lz4_flex` 1.0.1 |
| AES/ZipCrypto | RustCrypto（AES-NI 运行时探测） | 同 HP（两模式同源） |
| CRC-32 | `crc32fast` | 同 HP |

### 5.3 纯 Rust 收敛门槛与切换点

| 门槛 | 要求 | 判定阶段（08 版本） |
|---|---|---|
| G1/G2 | Deflate 解压 ≥95% / 压缩 ≥90%（9 级 ≥85%）C 最优 | R1：v0.3–v0.4 |
| G3/G4 | Zstd 解压 ≥95% / 压缩 1·3·9 级 ≥90%（9 级 ≥85%） | R3：v1.1–v1.2（仅决定是否开放 PR zstd_encode） |
| G5/G6 | LZMA2/XZ 解压 ≥100% / 压缩 0–3 级 ≥100%、4–9 级 ≥95% | R0：v0.1–v0.2 |
| G7 | BZip2 压缩与解压均 ≥100% | R0：v0.1–v0.2（S-COD-3 含 G7） |
| G8/G9 | Brotli 解压 ≥95% / 压缩 q5·q9 ≥90%（q9 ≥85%） | R1/R2 |
| G10 | LZ4 双向 ≥95% | R2：v0.5–v1.0 |
| G11/G12/G13 | AES-256 CTR/CBC ≥90% 且 ≥1.5GB/s；CRC-32 ≥95%；Store 100% | R0 |

附加硬条件：压缩率 ≤ C × 1.01、互操作 100%、连续 2 个 minor 不回落 >3 个百分点、无未修复高危、SBOM 无 C 编解码、许可合规、Lead+评审员书面确认。**R4（最早 v1.3，否则 v2.0 评估）只做“是否切换默认”**；到 v2.0 未达标则 HP 保持默认、PR 长期可选；R5（v2.x）才移除 C 后端。优先向上游贡献（遵守其 AI 贡献政策，需人类提交），自研仅在门槛失败且上游 >6 个月无望时评估，不自研 Zstd 编码器。

### 5.4 Workspace 与依赖方向

```
apps/tuckvyn-desktop ──► tuckvyn-app ──► tuckvyn-core / tuckvyn-security
tuckvyn-cli / tuckvyn-mcp ──► tuckvyn-app
                         tuckvyn-app ──► tuckvyn-codec-suite ──► tuckvyn-codec-hp（mode-hp，默认）
                         │                                      └──► tuckvyn-codec-rust（mode-rust）
                         │                   两个 provider ──► tuckvyn-codec-common（纯 Rust 共享）──► tuckvyn-codec（API）
                         ├──► tuckvyn-format-{zip,tar,sevenz,rar,stream} ──► tuckvyn-codec（仅 API，provider 由 app 注入）
                         ├──► tuckvyn-platform / tuckvyn-inplace（v1.1 实验）
                         └──► tuckvyn-codec-conformance（dev-only，直接依赖两个 provider）
```

| Crate | 职责 | 硬约束 |
|---|---|---|
| `tuckvyn-core` | 数据模型、Reader/Writer trait、错误码、能力描述 | 不依赖格式 crate/`cpui`/不写盘 |
| `tuckvyn-security` | `ExtractPlan`、路径规范化与包含校验、配额、链接策略、原子写、名称清洗 | 不依赖格式 crate；UI 与格式层不得绕过 |
| `tuckvyn-platform` | 文件系统能力、原子替换、锁、临时目录、可用空间、壳集成、拖放流适配、journal 句柄 | 无 GUI 类型；OWN 拖放流与 journal（CPUI 仅事件） |
| `tuckvyn-format-*` | 各格式 Reader/Writer 与探测 façade | 不做路径安全检查/安全写盘；禁 `zip::extract()`；只经 `tuckvyn-codec` API，provider 由参数注入，不依赖 suite/具体 provider |
| `tuckvyn-codec*` | API 契约、共享纯 Rust 算法、HP/PR provider、suite 装配、一致性套件 | 只有这里是模式/算法差异；`mode-hp`/`mode-rust` 只由 suite 拥有；conformance 仅 dev |
| `tuckvyn-app` | `AppService`、命令/事件、任务队列、取消/背压、设置、密码 broker、预览、诊断 | 不依赖 `cpui`；无头可测；产品装配根（依赖 suite，向格式层注入 provider） |
| `tuckvyn-cli` | CLI（v0.1 内部 dev → v0.4 beta → v1.0 GA） | 复用 `tuckvyn-app` |
| `tuckvyn-testkit` | 合成数据、恶意样本、兼容运行器 | 仅 dev |
| `apps/tuckvyn-desktop` | 三平台 UI 壳 | **唯一依赖 `cpui` 的 crate** |

- **UI**：CPUI 锁定 `=0.4.3`（Apache-2.0），仅存在于 `tuckvyn-desktop`；退路 T1–T5（egui → Iced → Tauri 2.x），CPUI 0.4.3 的拖出/预览/扩展能力缺口由 `tuckvyn-platform` 自研 IDataObject/NSFilePromise 或降级（Linux 缓存），不阻塞 v1.0。
- **7z**：两模式均用 `sevenz-rust2` 0.30；7-Zip C++ 仅在 S-9 发现缺失/互通问题后评估为可选后端（动态库/独立进程，LGPL + unRAR restriction）。
- **RAR**：默认候选 `rars` 0.13.6（Apache-2.0，纯 Rust，过 S-10 四门槛后 v0.2 起默认）；未过则路径 2：`unrar` 显式 feature opt-in、不进默认分发、随附许可；RAR 只读，写入不做。
- **MSRV 1.93**（`sevenz-rust2` 0.30 要求），`Cargo.lock` + `rust-toolchain` 固定。
- **许可/供应链**：分变体 `cargo deny`/`cargo audit`、SBOM、feature/依赖树断言；所有许可结论为工程判断，不是法律意见；`libbz2-rs-sys` 文本、UnRAR 路径、C 依赖 NOTICE 须法务/源码核对（S-11）。

---

## 6. 安全模型与关键数据流（详见 [03-security-and-formats.md](./design/03-security-and-formats.md)、[02-architecture.md](./design/02-architecture.md)）

1. **路径**：穿越/绝对路径/`..` 规范化与包含校验拒绝；禁 `zip::extract()` 落盘；安全下限 `zip >= 9.0.5`（覆盖 RUSTSEC-2026-0548）；头与中央目录一致性检查。
2. **链接与特殊条目**：默认拒绝符号链接/硬链接；保留设备名/ADS/尾随点空格/超长与非法字符三平台一致拒绝。
3. **配额**：按实际解压输出字节计数，不按声明大小预分配；超限 `LimitExceeded` 不截断产物。
4. **完整性**：CRC / 加密认证码 / AES 认证 / 提前 EOF / 空密码检查；损坏即失败且不提交。
5. **临时文件与原子性**：每任务独立私有暂存根（句柄相对 no-follow）；提交前失败清理、旧文件不变；提交阶段失败**已提交条目保留并逐条报告**，不声称整任务回滚。写同目录临时新包→校验→fsync→原子替换（压缩、编辑、修复均如此）。
6. **权限与元数据**：落盘去 SUID/SGID/世界可写位；默认不复制 xattr/ACL；Windows MOTW 透传。
7. **并发与锁**：进程内同一目标根互斥；跨进程/单实例依赖 S-7。
8. **密码与日志**：密码不落日志/不生成默认崩溃转储；默认日志不含路径/文件名；CLI 密码走 `--password-stdin`，不进 argv。
9. **高风险功能独立协议**：包内编辑（原子重写、kill-point 测试）、流式拖出（所有权在 `tuckvyn-platform`，跨进程取消/失败兜底）、低磁盘原地解压（§2.1，OS 句柄绑定、journal 先于截断、恢复三选一；默认关闭，未过门槛不发布）。
10. **预览/媒体**：图片白名单解码 + 限额；不执行内容；音视频只元数据；固实包预览设安全预算。

---

## 7. 关键决策一览

| 决策 | 选择 | 被否决/退路 | 理由 |
|---|---|---|---|
| 纯 Rust 策略 | 双模式：HP 默认 + PR 一等变体；纯 Rust 默认是条件目标 | 强制全纯 Rust / 单一默认 C zstd | 纯 Rust 在 Deflate/Zstd 上当前可能不达标；不牺牲默认性能，也不放弃合规变体 |
| UI 框架 | CPUI 0.4.3（锁版本，隔离 crate） | egui / Iced / Tauri 2.x（条件 T1–T5） | Rust 原生、轻量、有 Ziplyn 样本；年轻生态用锁版本 + 退路控制 |
| 7z 读写 | `sevenz-rust2` 0.30（两变体） | 默认引入 7-Zip C++ | 纯 Rust；S-9 发现缺失/互通问题再按条件评估可选后端 |
| RAR 读取 | `rars` 0.13.6，过 S-10 后 v0.2 起默认 | `unrar` C++ 默认 | UnRAR restriction 只允许 opt-in；不过则路径 2 |
| RAR 写入 | 不做 | 用 `rars` 开放创建 | 年轻、算法专有、法务未评估；非“法律禁止” |
| 包内编辑 | ZIP v1.1 / 7z v2.0；原子重写、不改原包字节 | 原地修改；RAR 编辑 | 安全与崩溃一致性要求高；RAR 只读 |
| 拖出 | v0.3 缓存基线；v1.1 Win/macOS 流式（`tuckvyn-platform` 自研 COM/AppKit）；Linux 缓存 | 依赖 CPUI DragOut | CPUI 0.4.3 仅路径；Linux 无标准协议 |
| 低磁盘原地解压 | v1.0 不做；v1.1 实验 PoC；v2.0 GA 门槛；默认永远暂存根 | 做成默认解压 / 照搬 HatchZip | 原包逐步截断不可逆；9 条安全公告教训；收益真实但高风险 |
| 编码 | 自动检测（编码器置信度阈值，CP437 兜底）+ 可切换/记忆；不静默替换字节 | 仅手动 / 全猜 GBK | 竞品标配；但中文乱码仍是痛点；P0 手动回退始终可用 |
| 性能承诺 | 目标阈值 + S-COD/S-12 实测；不对外承诺未测数字 | “比 7-Zip 快” | 所有数字为待实测目标；按算法/方向分别门槛 |
| 替代口径 | 可验收清单（v1.0 GA 范围）；不写“覆盖 80% 场景” | 无来源百分比 / 逐项对标 Pro | 可验收、可解释 |

---

## 8. 路线、验证与估算（详见 [05-roadmap-and-testing.md](./design/05-roadmap-and-testing.md)、[06-dual-mode.md](./design/06-dual-mode.md)、[08-ai-delivery-plan.md](./design/08-ai-delivery-plan.md)）

### 8.1 AI 活跃工时与日历估算（**估算非承诺**；口径=AI 实际执行小时，不含人类等待）

| 版本 | 增量 AI h | 累计 AI h | 日历低/中/高（周，含等待） | 累计 Token 输入/输出（M） |
|---|---|---|---|---|
| v0.1.0-alpha | 301 | 301 | 5.0 / 6.5 / 10.0 | 647 / 57.2 |
| v0.2.0-alpha | 128 | 429 | 7.0 / 9.5 / 14.0 | 922 / 81.5 |
| v0.3.0-beta | 88 | 517 | 8.5 / 11.5 / 17.0 | 1112 / 98.2 |
| v0.4.0-beta | 52 | 569 | 10.5 / 13.5 / 19.5 | 1223 / 108.1 |
| v0.5.0-rc | 98 | 667 | 13.0 / 17.0 / 24.0 | 1434 / 126.7 |
| v1.0.0 GA | 30 | **697** | **14.0 / 18.0 / 25.0** | 1499 / 132.4 |
| v1.1.0 | 208 | 905 | 17.5 / 22.5 / 32.0 | 1946 / 172.0 |
| v2.0.0 | 263 | **1168** | **23.0 / 29.5 / 41.5** | 2511 / 221.9 |

- 校准口径：每周有效 AI 活跃小时低/中/高 80/55/35；Token 每小时 2.15M 输入 / 0.19M 输出（±40%）；WBS 按 `K-x.y-nn` 编号可直接映射团队任务；CP-0..CP-4 校准点与 80%/100% 超支控制见 08 §5–§6。
- 首轮人日口径（86–116 人日 / 10–12 周）仅为范围参照，不再用于排期。

### 8.2 Spike 与待验证项（全部未实测）

| 编号 | 验证内容 | 决定什么 |
|---|---|---|
| S-1..S-6 | CPUI 平台/拖入/对话框/IME/大列表/无障碍 | P0 交互与壳集成；触发退路 T1–T5 |
| S-7 | 单实例与跨进程锁 | 并发写安全 |
| S-8 | 解压安全管道与编码器正确性（性能基准归 S-COD，原地解压安全归 S-14） | 解压默认路径安全；恶意样本 100% 拦截 |
| S-9 | `sevenz-rust2` 0.30 与 7-Zip/Bandizip 互通（HP 与 PR 两变体） | 7z 能力边界 / 是否评估 C++ 后端 |
| S-10 | `rars` 0.13.6 兼容性、崩溃/资源、特性子集 P-0、维护性 | RAR 只读默认或路径 2 |
| S-11 | 分变体依赖审计/SBOM/许可/NOTICE 法务 | 两变体合规清单 |
| S-12 | 性能基线（吞吐、取消时延、100k 列表） | 性能承诺目标 |
| S-13 | Windows NSIS/签名、macOS 公证、Linux 打包 | 分发 |
| S-14 | 低磁盘原地解压安全评审矩阵（NTFS/APFS/ext4/btrfs；XFS/ZFS 先入矩阵）与 A1–A12（含 A1b/§8.4.1） | In-place PoC/GA 是否可做 |
| S-COD-0..6 | 各编解码纯 Rust vs C 同机基准、`zip` raw 入口、许可/体积/测试 | HP 每算法目标选择、PR G 表达标、默认切换 |
| S-Shell-1 / SPIKE-DRAG-1 / SPIKE-EDIT-7Z | Shell 扩展签名与安装、流式拖放、7z 原子重写 | v1.0/v1.1/v2.0 对应功能 |
| H1/C-1..C-3 | 用户对广告/付费墙敏感度与功能需求排序；第三方自述数据复核 | 定位与优先级；验收承诺 |

---

## 9. 未决问题与主要风险（详见 [design/README.md](./design/README.md)「当前未决问题」Q1–Q9、[07-feature-plan.md](./design/07-feature-plan.md) §4、[review/r2-review.md](../review/r2-review.md)）

| # | 未决/风险 | 影响 | 处理 |
|---|---|---|---|
| Q1 | `rars` 0.13.6 对 RAR4/RAR5、固实、加密头、分卷的兼容与特性子集未实测 | RAR 只读进 v0.2 默认是否通过 | S-10，未过转路径 2 opt-in |
| Q2 | `sevenz-rust2` 0.30 加密头/多卷/恢复记录/互通未实测；PR 的 Zstd 写关闭 | 7z 能力边界 | S-9（HP 与 PR 两变体） |
| Q3 | CPUI 0.4.3 拖出/IME/大列表/无障碍/Shell/拖放流未实测 | 交互与集成设计 | S-1..S-7、S-Shell-1、SPIKE-DRAG-1 |
| Q4 | 双模式逐算法门槛全部为自述数据 | HP 选型与 PR 达标 | S-COD-0..6（v0.2 起每季度复测） |
| Q5 | `libbz2-rs-sys` 文本、HP 新增 C 依赖（libdeflate/zstd/brotli/lz4/liblzma）许可与 NOTICE | 合规与 SBOM | S-11 分变体 |
| Q6 | 包内编辑与原地解压的原子性/崩溃恢复门槛 | 功能进入版本 | SPIKE-EDIT-7Z、S-14（03 §3.9–3.11） |
| Q7 | H1 用户敏感度与功能排序未验证 | 定位与商业模式 | 用户研究 |
| Q8 | 产品名已定：**Tuckvyn**（2026-12-31 用户选定；原工作代号 Kestrel 退役）；正式商标与域名、商业模式待办；已出命名初筛建议（Tsummo 初筛首选、Tuckvyn 第二；[naming-proposal.md](./naming-proposal.md)） | 品牌与分发 | 做正式商标/域名检索并注册；文档与标识已统一更名；初筛非法律意见 |
| Q9 | AI 工时/日历/Token 为估算非承诺 | 排期与预算 | 08 CP 校准、超支控制 |
| R-1 | 所有性能/互通阈值未实测；本轮无代码/构建/基准 | 数字不得当事实 | M0/M1 实测回填 |
| R-2 | 第三方 A 级自述（sirocco、libzstd-rs-sys 等）未独立复核 | 选型依据 | S-COD 复测 |
| R-3 | 价格/版本/星标为 2026-12-29/31 快照 | 对外引用需注明日期 | 文档证据表 |

---

## 10. 文档地图

| 文档 | 内容 |
|---|---|
| [docs/README.md](./README.md) | 全量文档索引、阅读路径、版本与证据约定 |
| [naming-proposal.md](./naming-proposal.md) | 命名建议：5 个推荐、Kestrel 淘汰理由、已淘汰名称、方法与局限（2026-12-31 初筛）；用户已选定 Tuckvyn 并完成文档与标识统一更名 |
| [design/README.md](./design/README.md) | 设计索引与一页结论（v2.1） |
| [design/00-prd.md](./design/00-prd.md) · [01-mvp.md](./design/01-mvp.md) | PRD 与 MVP/验收标准（AC） |
| [design/02-architecture.md](./design/02-architecture.md) · [03-security-and-formats.md](./design/03-security-and-formats.md) | 总体架构/接口/数据流；格式矩阵、安全模型、原地解压协议 |
| [design/04-tech-selection.md](./design/04-tech-selection.md) · [05-roadmap-and-testing.md](./design/05-roadmap-and-testing.md) | 选型/CPUI 退路/许可/SBOM；Spike、测试、性能与风险 |
| [design/06-dual-mode.md](./design/06-dual-mode.md) | 双模式：CodecProvider、构建变体、每算法目标表、G1–G13 门槛与收敛路线 |
| [design/09-codec-core-reuse.md](./design/09-codec-core-reuse.md) | 编解码核心复用分层：六 crate、依赖方向、feature 归属、外部复用示例、发布与验收（v2.1） |
| [design/07-feature-plan.md](./design/07-feature-plan.md) | 功能规划：证据分级、F-01..F-21、目标版本、CPUI 缺口、原子性与恢复 |
| [design/08-ai-delivery-plan.md](./design/08-ai-delivery-plan.md) | WBS、AI 活跃工时、三档日历、Token 预算、校准与超支控制 |
| [design/REVISION.md](./design/REVISION.md) | 设计各轮修订与逐条回应（§1–§9.7 + §10 v2.1） |
| [analysis-a/](./analysis-a/) | 竞品全景 v3.2、HatchZip 专项、交叉评审、修订记录 |
| [analysis-b/](./analysis-b/) | 独立竞品分析 v3、证据清单、功能需求与 Rust 生态、r2 评审意见 |
| [review/README.md](../review/README.md) · [review/r2-review.md](../review/r2-review.md) | 评审入口；第二轮评审与问题关闭总表、定稿与合入记录 |

---

## 11. 下一步（本轮不做）

1. **不开始实现**：本交付为“先研究与架构、不实现代码”，仓库内无产品实现代码与实现分支。
2. 若立项进入实现：先做 **M0/Spike**（S-1..S-14、S-COD-0..6、S-Shell-1、SPIKE-DRAG-1、SPIKE-EDIT-7Z），按 Go/No-go 逐项回填证据，再启动 v0.1/v0.2。
3. 需用户/产品决定：正式商标/域名检索（Q8；产品名已定为 Tuckvyn，见 [命名建议](./naming-proposal.md)）、商业模式、是否接受 RAR 路径 2 opt-in（Q1/Q8）、H1 用户研究（Q7）；关键许可与商标以法务意见为准。
4. 后续任何范围/技术变更须更新 `design/REVISION.md` 并重新评审，不在实现中静默偏离本总览。
