# 05 · 路线图、Spike、测试基准与风险登记

- 版本：v2.1（2027-01-02，同步 09 codec 核心复用分层与命名统一）　状态：设计 v2.1（基于 v2.0 rev5；v2.1 仅改 crate 分层/构建命令/CI 门禁与残留旧名，Spike/门槛/工时不变），随主设计评审
- 相关：[00-prd.md](./00-prd.md)｜[01-mvp.md](./01-mvp.md)｜[02-architecture.md](./02-architecture.md)｜[03-security-and-formats.md](./03-security-and-formats.md)｜[04-tech-selection.md](./04-tech-selection.md)｜**双模式/功能版本/AI 计划：[06-dual-mode.md](./06-dual-mode.md)｜[07-feature-plan.md](./07-feature-plan.md)｜[08-ai-delivery-plan.md](./08-ai-delivery-plan.md)**｜[09-codec-core-reuse.md](./09-codec-core-reuse.md)｜[tech-research.md](./tech-research.md)（Spike 原始条目 §3）
- 证据标记：**[A]** 一手/已核；**[B]** 仓库自述，未独立复现；**[推断]** 判断；**[待验证]** 未实测。**本文所有日期/人日/性能数字均为计划值或目标值，须由 v0.1/v0.2 Spike 与 S-COD 实测校准；不是既成事实。**
- 本文不含实现代码。Spike 产出在实现阶段落到 `docs/spikes/`（脚本、样本、数据、结论各一份），本阶段只定义方法与判据。

---

## 1. 路线与时间口径（v2.0：以 08 为准）

> **v1.x 的 M0–M3 里程碑、"2–3 名工程师 / 86–116 人日 / 10–12 周 P0"与 §1.1 人日分解在 v2.0 废止**（保留于文末修订记录仅作对照）。v2.0 的版本序列、AI 活跃工时、三档日历、token 预算、检查点与超支控制见 [08-ai-delivery-plan.md](./08-ai-delivery-plan.md)；功能到版本的映射见 [07-feature-plan.md](./07-feature-plan.md)；编解码双模式与收敛路线见 [06-dual-mode.md](./06-dual-mode.md)。本节只保留里程碑 → 版本的对照。

| 首轮里程碑 | v2.0 版本 | 说明 |
|---|---|---|
| M0 预研/骨架 | v0.1（内部 alpha）+ 08 §2.1 | Spike（含 S-COD-0..6、S-14、S-Shell-1、SPIKE-EDIT-7Z、SPIKE-DRAG-1）+ 骨架 + 双变体构建 |
| M1 引擎/UI | v0.1–v0.2 | 引擎 P0、CPUI 最小壳、PR 预览构建公开发布（v0.2） |
| M2 集成/验收/打包 | v0.3–v0.5 → v1.0 | 文本/hex 预览、拖出缓存、编码、右键、CLI 等按 07 进入 v0.3–v0.5（rev2）；图片预览/ZIP 编辑/流式拖出 v1.1；v1.0 GA |
| M3 P1 增补 | v1.1–v2.0 | v1.1：图片预览、ZIP 编辑、流式拖出、分卷、便携、密码本、哈希清单、原地解压仅实验 PoC（GA 门槛 v2.0）；v2.0：7z 编辑、MCP（只读+写，写默认关闭）、SFX 读、有限修复、媒体元数据；O6 空间预算预检 v0.2 |

**估算非承诺**：08 的 AI 活跃工时、三档日历与 token 预算均为**估算区间**（低/中/高三档，token ±40%），不是交付承诺；CP-0..CP-4 校准（08 §5）。日历周 ≠ 承诺日期；人类评审/法务/证书/上游等待按 08 §3.2 计入。旧的 M0–M2 范围与 v0.1–v0.2 相近，但旧 P0 不含预览/右键/编辑/CLI（那些在旧 P1/P2）；v2.0 的 v1.0 含它们（07），故中档日历比旧 P0 长（08 §3）。
---

## 2. Spike 清单（S-1..S-13；与 tech-research §3 一致，编号冻结）

> S-1..S-6、S-13 是 CPUI 与交付专项；S-7 平台集成；S-8 安全管道与 CodecProvider 正确性（禁 extract 等；各编码后端的正确性/性能归 S-COD）；S-9 7z（**HP 与 PR 两变体**）；S-10 RAR（**P0 门槛**）；S-11 依赖审计（分变体）；S-12 HP 性能门槛与 PR G 表；**S-COD-0..6 编解码门槛（06 §5；v0.1 先做 SPIKE-COD-0、v0.2 首轮复测，此后每季度）**；S-14 原地解压安全评审（v1.1 仅实验 PoC；GA 复评 v2.0）；S-Shell-1 壳集成（v0.3/v1.0）；SPIKE-EDIT-7Z（7z 编辑前置研究，Spike 在 v0.2，实现 v2.0）；SPIKE-DRAG-1（Win/macOS 流式拖出前置研究，Spike 在 v0.2，实现 v1.1）。**判据为通过线初值；实测数据回填 01/04 与 03 的"待验证"。**

| ID | 目的 | 方法要点 | 通过判据 | 失败后果 |
|---|---|---|---|---|
| **S-1** | CPUI 三平台构建/启动；大列表/虚拟滚动；高 DPI；CJK 文本 | 空工程引入 `cpui =0.4.3`（及 `cpui-desktop`）；三平台各出一个最小可执行包（S-13 前置）；100k 行 Table/Tree；Win 125/150/200%、macOS Retina、Linux Wayland+X11 | 三平台可构建/启动并显示中文归档列表；100k 行滚动 P99 帧 ≤16.7 ms（目标；参考机见 §4.3），RSS 目标 <200 MB（S-1 校准）；中文无豆腐块/截断；无阻塞级缺陷 | 触发 04 §1.3 T1/T2；退路 egui（2–4 人周，迁移 Spike 校准） |
| **S-2** | Table/Tree 多选、排序、键盘导航；平台进程行为 | 原型：Ctrl/Shift 范围选择、全选、排序后选中态、键盘操作；中文 IME 输入筛选框；Unix 下写已关闭管道的 SIGPIPE 行为（Rust 默认忽略 → 应用处理写错误 `BrokenPipe` 不崩溃） | 多选/排序/键盘可用；IME 可输入；SIGPIPE/写错误被作为可恢复错误处理、不崩溃 | 多选/排序缺口→应用层模型补（成本≤3 人日）；IME 阻塞→T1 退路 |
| **S-3** | 拖入与原生文件对话框 | 三平台拖入文件/多文件/非 UTF-8 名；`open_files`/`open_folder`/`save_file`；Linux 无 portal 时的回退 | 三平台拖入与对话框可用；不可用场景有明确 `Unavailable` 与应用内替代（路径输入），无阻塞/崩溃 | 应用内替代方案并如实标注；若拖入在任一平台阻塞→T2 评估退路 |
| **S-4** | **文件拖出（DragOut）** | 0.4.3 下 `files`/`files_later` 拖到 Explorer/Finder/Nautilus；解压缓存路径；拖放目标在解压中请求（不冻结 UI） | 三平台拖出成功（**缓存拖出是 v0.3 基线**，本地临时文件语义）；`prepare` 不承担长解压；释放后清理临时文件（或由用户设置保留）；缓存配额与 LRU 可配 | **T2b（仅拖出不可用→K-4 降级，不换框架；01 AC-F-12/AC-P-06）**：降级为"解压到临时目录 + 打开"并标注；不承诺虚拟文件拖出；若拖入也不可用才按 T2a 评估退路；流式拖出（Win/macOS 统一 v1.1）另由 SPIKE-DRAG-1 验证（K-0.2-09，07 §3.5、08） |
| **S-5** | 壳集成：Windows 右键/关联（Sparse MSIX 或 HKCU verbs）、macOS 文件关联/Quick Actions/Dock 拖放、Linux .desktop | 验证 `cpui-desktop` 能力边界；`open -a`/Dock drop 事件；Windows 11 顶层菜单 | 双击 `.zip`/拖 Dock 能打开目标归档；Windows 右键"解压到…"可出现在顶层菜单（或经典菜单） | 登记为已知缺口并降 P2；不影响 P0 |
| **S-6** | 无障碍 + 编码体验 | NVDA/VoiceOver/Orca 读 Table 行与选中态；键盘全流程；CPUI 下拉/菜单切换编码（当前编码显示、切 UTF-8/GBK/GB18030/CP437） | 主要任务可仅键盘完成；行名称/选中态可读；编码可显示并切换（AC-F-06b） | T5：评估补丁；仍不行切 Iced |
| **S-7** | 单实例/跨进程锁/托盘 | `cpui-desktop` 0.4.3 的 SingleInstance/托盘在三平台；GNOME 无托盘扩展；**SingleInstance 在同目标根并发解压时是否可用** | 可选托盘缺失时降级不崩；单实例能阻止两实例同时写同一目标根（或跨进程锁文件方案可行，03 §3.6） | **跨进程文件锁提前到 P0**（AC-S-08）；托盘降级 |
| **S-8** | 解压安全管道与编码器后端 | 恶意样本（路径穿越/链接/ADS/保留名/炸弹/AES 篡改/提前 EOF）；`flate2` rust_backend vs `zlib-rs`、`zip` `deflate` 特性经 `flate2/zlib-rs` 与 `zopfli`（均纯 Rust，复核）的正确性与 P0 不使用 zopfli 最高档；`zstd` C vs `zstd/rust-backend` vs 独立 `zstd-rs` 0.1.0、`bzip2` 纯 Rust（libbz2-rs-sys）的正确性与性能；`cargo tree` crate 断言与 feature 断言两组、两档 | 恶意样本 100% 拦截；两档构建可跑；后端选定并写入 `Cargo.toml`；crate/feature 断言分组通过；基准数据（MB/s、RSS）入 S-12 | `pure-rust` 档关闭 zstd；性能不达标则标准版评估宽松 C 后端（保持默认纯 Rust 优先） |
| **S-9** | 7z 互通与能力（**分层判据**） | 与 7-Zip 26.06/Bandizip 8.03 生成的 LZMA2/AES/solid/多卷/加密头包互测；我们创建后由两者打开；**必需方法**：LZMA2/DEFLATE（写）、LZMA2/DEFLATE（读）；**可选读方法**：BZIP2/PPMd/LZ4/ZSTD/BCJ/DELTA 逐项（03 §1.2）；性能；**HP 与 PR 两变体各跑一遍**（PR 的 Zstd 写关闭，读经 ruzstd；BZIP2/DEFLATE 经 PR 端口） | **必需方法 + 必需场景（LZMA2/固实/单卷、AES-256 单卷包）100% 互通**（两变体各自）；可选读方法通过则留 P0，**失败仅降该方法 P1 并同步 03 §1.2/AC-F-02/03，不触发 C++ 评估**；**任何数据损坏/静默错误一律阻断发布**（多卷、加密头属 P1） | 必需方法/场景失败或数据损坏：7z 写入/高级能力降 P1 或已知限制（同步 00 §7 P0 加 S-9 条件），不得静默降级；仅满足 04 §4 触发条件才引 7-Zip C++ opt-in 后端；可选方法失败→仅降该方法 P1；PR 的 Zstd 写缺口属已声明能力差异（不是失败） |
| **S-10** | RAR 读取入门槛（四项 + 前置验证 P-0，缺一不进默认） | **P-0（rars 特性子集，D-B-R3-2）**：取得 `rars` 0.13.6 Cargo.toml/源码，列出 `write, parallel, recovery, encryption, cjk-names` 实际作用；用显式 `default-features=false, features=[读所需…]`（不含 `write`）+ 编译期断言 + `cargo tree -e features` 证明 `write` 未启用。①兼容性：`rars` vs `unrar` 对照（**RAR4/RAR5 格式**（含 WinRAR 7.x 生成的 RAR5）、固实、加密、分卷、损坏包；**语料 N≥300 归档；构成见 §4.4 末 RAR 语料表**）校验和/字节级一致；②许可与来源：crate LICENSE 与仓库 LICENSE 一致、贡献者/代码来源可追溯、非 UnRAR 派生；③纯 Rust：`cargo tree` 无 C/C++ 构建依赖且最终特性集不含 `write`（P-0 核实；不再固定写 `default-features=false`）；④法务/专利书面签署 | P-0 通过（能保留读能力且排除 write）；四项全过：兼容性 ≥99% 归档零静默错误且无 panic/越界；许可来源核对通过；纯 Rust 验证通过；法务签署 | 转路径 2：`unrar` opt-in 独立组件，**默认分发（默认构建二进制+默认安装流程）不含**；若随安装器提供须默认不勾选、用户显式选择、随附 UnRAR 许可/restriction 文本与 SBOM 分项、法务签字；或法务否决路径 2→回到产品层重议"替代 Bandizip"目标，不得静默砍掉；通过前不得称"纯 Rust RAR 读取"；P-0 若无法两全（读能力与 write 不可分离）→ 判定不通过，走路径 2 |
| **S-11** | 依赖安全审计（**分变体**） | `cargo-audit`/`cargo-deny` 对锁文件跑；核对 zip 全部 2026 公告修复版本（0545/0548 等）；许可核对（libbz2-rs-sys 的 bzip2-1.0.6 文本、HP 新增 libdeflate MIT/zstd BSD-3、按门槛 brotli MIT/lz4 BSD-2/liblzma、CPUI NOTICE）；**crate 断言与 feature 断言两组，HP 与 PR 各跑**（§4.6）；**`cargo tree -d` 期望输出归档**（含 `lzma-rust2` 0.26.x 与 0.27.x 并存：zip 9.10.1 `deflate`/`lzma` 依赖 `^0.26`，`sevenz-rust2` 直锁 0.27，见 04 §3 注）；SBOM 工具（分变体） | 0 个 unpatched high/critical；许可白名单通过；`unrar` 不在默认树；**PR 树无任何 C 编解码 crate（AC-P-01 白名单 06 §7.3）**；SBOM 双变体生成；两组断言通过且 `cargo tree -d` 与期望输出一致 | 阻断发布，降级/替换依赖；补丁版本升级 |
| **S-12** | 性能基线（**HP 相对竞品；PR 记录 G 表**） | ZIP/7z 压缩与解压吞吐、CPU、RSS、取消延迟（1 GiB 数据集）对比 **7-Zip 26.06 CLI 单线程（`-mmt=1`，`a` 与 `x` 均显式指定）= 主门槛**（HP 变体）；Bandizip 8.03（参考）/NanaZip（可选）/7-Zip 多线程默认（仅对照，不设门槛）；PR 变体跑同一协议，逐算法填 06 §5 的 G 表（差距登记、不设绝对门槛）；协议见 §4.3 | HP：**绝对下限与相对门槛须同时满足**：解压吞吐 ≥150 MB/s **且** ≥7-Zip 单线程 70%；压缩吞吐 ≥30 MB/s **且** ≥7-Zip 单线程 60%；每项标注子集；取消 ≤200 ms（目标）；峰值 RSS 可控；100k 列表 ≤1.5 s（S-1 校准）。PR：每算法有实测吞吐/压缩比/RSS，与 06 门槛比较并注明达标/差距 | HP 未达：书面豁免入 §6 风险，必要时优化或按 06 §4 换实现（不得悄悄改阈值，变更走 REVISION）；PR 未达：不阻断发布，登记差距并在"关于"页标注（不承诺与 HP 同性能） |
| **S-13** | 打包与签名/公证 | `cargo-packager` 产物在干净虚拟机安装/启动；macOS 公证；Windows 签名/SmartScreen；Linux glibc 2.28 构建（**AlmaLinux 8 为主基线**；Debian 10 仅兼容验证）；最低支持系统冒烟（Win10 22H2、macOS 13、Ubuntu 24.04）；**HP 与 PR 两变体各出一包** | 三平台安装包（两变体）可启动并完成"打开+解压+创建 ZIP"冒烟；卸载干净；Linux 在 glibc 2.28 运行；Win10 22H2 与 macOS 13 冒烟通过（矩阵见 §4.2） | 改用各平台原生打包脚本；不阻塞架构，但阻塞 GA |
| **S-COD-0** | `CodecProvider` 端口与 `zip` raw/最小 fork | v0.1（K-0.1-15）：在 `tuckvyn-codec` 端口两侧各接一个实现（HP libdeflate/zstd C；PR zlib-rs/ruzstd），跑同一 conformance 套件；核实 `zip` 9.10.1 的 raw 读写入口能否注入压缩/解压实现，不足则评估最小 fork 成本（06 §3/§9）；并跑特性组合断言：`zip` 9.10.1 `default-features=false` + `zstd-rs`、`sevenz-rust2` `zstd = dep:zstd`、PR 侧 `zstd 0.14.6 + rust-backend` 的编译/能力（DB-R2-14，06 §2.3/§8） | 两变体跑同一 conformance 套件绿（解压字节一致、损坏样本报错一致）；zip raw 路径可用于 HP 与 PR；fork 范围/成本有结论 | 调整端口/容器封装；fork 作为 v0.1 关键路径（+5–15 h，08 缓冲）；不得绕开端口在容器内直接调 C |
| **S-COD-1** | Deflate：libdeflate vs zlib-rs / sirocco（门槛 G1–G2） | 同机同数据（文本/日志、已压缩媒体、随机）跑压缩 level 1/6/9 与解压；同一 harness；HP 基准 libdeflate 1.27.1；PR zlib-rs；sirocco 0.4.3 为 HP/PR 候选（需 fuzz+复现+认证） | HP libdeflate 达标（≥7-Zip 单线程 60%/70%，S-12）；PR zlib-rs 解压 ≥ libdeflate 的 95%（G1）、压缩 ≥90%（9 级 ≥85%，G2），未达登记差距；解压若 zlib-rs 更快则 HP 解压也用它（S-COD-1 备选）；sirocco 仅在认证后按 06 §4 采用 | HP 维持 libdeflate（或按 06 §4 认证 sirocco）；PR 不改实现，登记 G 表差距；zopfli 仅 P2 |
| **S-COD-2** | Zstd 压缩/解压：C 参照 vs ruzstd / `zstd 0.14.6 + rust-backend`（=libzstd-rs-sys 预发布） / zstd-rs（G3/G4） | 同机测 ruzstd 0.9.1 读性能、候选 `zstd + rust-backend` 编+解吞吐与压缩率（参照 zstd 1.6.0）；覆盖 `zip` 9.10.1 `default-features=false` + `zstd-rs`、`sevenz-rust2` `zstd = dep:zstd`、`zstd + rust-backend` 特性组合（DB-R2-14，06 §8）；`zstd-rs` 0.1.0 仅观察；「2027 Q1」为未核实自述，不作承诺 | G3 解压 ≥95%、G4 压缩 ≥90%（level 9 ≥85%）；达标且候选发布版+许可/审计/fuzz 通过 → PR 开放 `zstd_encode`；未达 → PR 维持只读 | PR 继续 ruzstd 读 + 写关闭（能力门禁显示）；不改 R0–R2 范围 |
| **S-COD-3** | LZMA/LZMA2/XZ（G5–G6）与 BZip2（G7）：lzma-rust2 vs liblzma；libbz2-rs-sys vs libbz2 | 同数据跑 7z LZMA2 与 tar.xz，level 0–9，对比 C liblzma；tar.bz2/7z BZip2 对照 bzip2 1.0.8（libbz2-rs-sys） | lzma-rust2 两模式；PR 解码 ≥ liblzma 的 100%（G5）且压缩 level 4–9 ≥95%（G6）；HP 未达 100% 则解压切 liblzma（C，0BSD 兼容，06 §4）；**BZip2 压缩/解压均 ≥100%（G7）**；未达 → HP 可启用 C libbz2 备选（许可审查），PR 保留纯 Rust 并标注（06 §5.3） | HP 按门槛切 liblzma（许可/体积评审）；BZip2 未达按 06 §5.3 降级（HP 可启用 C libbz2 备选需许可审查，PR 保留纯 Rust 并标注）；PR 登记差距；不改变 zstd 口径 |
| **S-COD-4** | LZ4：lz4_flex vs C lz4（G10） | 单流 .lz4 与 tar.lz4 读/写（PR 读 P0 起）；对比 C lz4 1.10.0（lz4-sys 1.11.1 + lz4-1.10.0，crate 1.28.1） | PR lz4_flex 1.0.1 解码/编码各 ≥ C 的 95%（G10）；HP 若 C 快 >10% 且许可/体积可接受则切 lz4（BSD-2） | HP 切 C lz4（需 06 §7 许可/体积核对）；PR 登记差距 |
| **S-COD-5** | Brotli 与 AES（G8–G9、G11）+ CRC（G12）/Store（G13） | Brotli q5/q9 压缩、解码 vs C brotli；AES-256 CTR/CBC（含 HMAC/KDF）vs OpenSSL AES-NI；CRC-32 vs zlib-ng/crc32fast 对照 | Brotli 两模式：解压 ≥ C 的 95%（G8）、压缩 ≥90%（q9 ≥85%，G9）；AES ≥90% 且 ≥1.5 GB/s（G11 参考机）；CRC-32 ≥95%（G12）、Store 透传同实现（G13）；HP 不达标项按 06 §4 切 C（brotli-sys MIT）/评估 OpenSSL 绑定（需许可与体积评审，PR 不换） | HP 切 C brotli / 评估 OpenSSL（评审）；PR 登记差距；AES/CRC/Store 两模式同实现 |
| **S-COD-6** | 体积与构建（非 G 表门禁；G12 CRC/G13 Store 已由 S-COD-5 覆盖） | 两变体 release 包体积、构建时间、CI 产物；HP 增量 ≤3.5 MB 目标；PR 构建无隐藏 C 编译（`cargo tree` + `cc` 调用审计） | HP 增量体积 ≤3.5 MB（超则评估裁剪/说明）；PR 构建零 C/C++ 编解码编译；两变体 CI 时长可接受 | 裁剪/说明；PR 无 C 断言失败即阻断（AC-P-01） |
| **S-14** | 原地解压（低磁盘模式）安全评审（v1.1 仅实验 PoC；GA 复评 v2.0） | 设计/安全评审（G1–G12 威胁模型：sidecar 不可信、part 链接、折叠名、覆盖、崩溃窗口）+ kill-point 矩阵（**intent 写前/写一半/落盘→写 part→flush/fsync→读回校验→rename 后→fsync 目录→原子 journal 写前/写一半→fsync journal→truncate→fsync 归档→删归档** 每步 kill -9 + 断电/拔盘模拟 + 磁盘满 + 取消）+ 100 归档逐字节一致 + restore 验证 + 峰值预测不低估（过报 ≤10% 初值）；拒绝条件测试（先拒绝清单：加密/链接/覆盖/跨盘/网络盘/云同步/分卷/压缩 tar/solid 7z/RAR/SFX/FAT32/exFAT/折叠名/保留名） | **验收用例原文 = analyst-a-r2《hatchzip-analysis.md》§8.4 的 A1–A12（含 A1b 与 §8.4.1）与 §8.3 的 G1–G12**；其中 G8（「保留归档」按钮直达普通解压、首屏显示预检所需/可用/预计峰值）、A5（取消 ≤1 s、part 清理或可识别、残留清理且不误删用户文件）、A10（同归档/输出并发保护、句柄相对 no-follow 测试）、A11（`check` <1 s）按 A 文执行并逐条验收（D-R2-14）；**A1b（rename 后 journal 前）：最终名存在且按 run_id/计划清单+归档身份+CRC 读回校验相符 → 补记 committed 后继续，绝不覆盖、不静默丢弃；不符或不存在 → 不动该文件，转 recover 三选一**；`recover` 三选一不静默删数据；归档在任何失败点可 restore 为普通归档；FS 白名单 NTFS/APFS/ext4/btrfs（XFS/ZFS 须先纳入本矩阵并通过后才开放；FAT32/exFAT 拒绝理由=分配单元/元数据/崩溃一致性未验证且不在本矩阵）；不满足卷不提供入口 | 未过则 v1.1 不提供实验开关（砍掉）且永久不做；v2.0 才可能 GA；不影响 v1.0（07 §3.6/03 §3.11） |
| **S-Shell-1** | 壳集成（v0.3 基础 / v1.0 增强） | Windows：HKCU verbs（v0.3）、Win11 Sparse MSIX + IExplorerCommand（v1.0，签名/安装/升级体验）；macOS：CFBundleDocumentTypes + NSServices + Open with/Dock drop（v0.3）、Finder 扩展（v1.0，HP 构建）；Linux：.desktop MIME + Actions（AppImage/deb） | 各平台双击/右键/服务菜单能打开归档（v0.3）；v1.0 Win11 顶层菜单可用（否则经典菜单展开项）；不自动装证书 | 降级经典菜单/不阻塞（07 §3.3、AC-F-13/AC-P-08） |
| **SPIKE-EDIT-7Z** | 7z 包内编辑（v2.0） | 固实重写、raw-copy 块、恢复记录不保留提示、加密头（v2.0 不写）、分卷拒绝；与 7-Zip 互读 | 7-Zip 26.06 打开编辑产物 100%；旧包 rename 前不变；取消/失败删临时包；恢复记录移除有提示 | 7z 编辑延后（v2.0；spike 不可行则保持 P2 研究/不做）；ZIP 编辑不阻塞 v1.0（P1/v1.1）（07 §3.4/§3.6） |
| **SPIKE-DRAG-1** | Win/macOS 流式拖出（v1.1） | IDataObject/IStream（CFSTR_FILECONTENTS/TYMED_ISTREAM）拖到 Explorer；macOS 以 NSFilePromise（AppKit/objc2 或小 shim）同批验证；损坏/取消/配额/100 文件场景 | Explorer 成功接收；损坏/取消显示失败、绝不"成功截断"；不写应用临时文件；字节/配额限制生效 | 维持缓存拖出（v0.3 基线；降级路径，AC-F-12b）；macOS 流式统一 v1.1 |

> 说明：S-1 帧时间与 S-12 吞吐是**待实测目标**；CPUI 官方自述数字（如 0.2 ms/帧、28 MB 空闲）仅作先验参考，不得写成验收承诺。S-10 的"语料 N≥300"是归档数（含不同版本/加密/分卷/损坏），不是条目数。

---

## 3. 路径决策（Spike 失败时的确定动作）

| Spike | 失败条件 | 确定动作（不临时发明） |
|---|---|---|
| S-1/S-2/S-6 | CPUI 构建/输入/无障碍阻塞且触发 T1/T5 | 冻结 CPUI 0.4.3 → 切 egui（第一退路）；`tuckvyn-desktop` 重写为 `desktop-egui`，`tuckvyn-*` 核心不变；估 2–4 人周；更新 04 §1.3 决策记录 |
| S-3 | 拖入/原生文件对话框在任一平台阻塞 | 应用层补丁或替代 UX（路径输入）；**T2a** 评估退路 |
| S-4 | **仅**拖出不可用 | **T2b**：按 K-4 降级（解压到临时目录/先解压再拖出），**不换框架**；P1 拖出条目写明降级验收（01 AC-P-06） |
| S-7 | SingleInstance 不可用 | 跨进程文件锁（锁文件 + 心跳/租约，03 §3.6）提前到 P0；AC-S-08 执行 |
| S-8 | 安全管道/编码器正确性失败 | 修正或在 P0 阻断（安全样本 100% 拦截）；编码实现正确性分流到 S-COD（差距登记，不阻断）；`pure-rust` 旧档口径废止 |
| S-9 | 7z 互通失败/损坏（**分层**） | 必需方法（LZMA2/DEFLATE）或必需场景失败/数据损坏→7z 写入/高级场景降 P1 或已知限制（同步 00 §7 P0 加 S-9 条件）；**不因此默认引 C++**；仅满足 04 §4 触发时上 opt-in C++ 后端；可选读方法失败→仅降该方法 P1 并同步 03 §1.2/AC-F-02/03；同步修订 00 §6 H3、01 §4 AC-F-04、03 §1/§2 |
| S-10 | 四门槛任一未过 | 路径 2：`unrar` opt-in 独立组件；或法务否决→重议产品目标；不得静默砍掉 RAR 读取，不得称"纯 Rust RAR 读取" |
| S-11 | unpatched high/critical 或许可问题 | 阻断发布；评估降级/替换（如 `zip` 安全 patch、`libbz2-rs-sys` 法务意见、zstd 档位调整） |
| 性能并行（P1/P2） | 多线程/并行解压作为 P1/P2 性能评估 | P0 单线程流式不变（04 §1.4 注）；v1.x 评估归档内并行（LZMA2 块/非固实分片需引擎改并行，难度高），不改变 S-12 主门槛口径 | 05 §4.3/S-12 |
| S-12 | 性能未达 AC-Q | 书面豁免入 §6 风险；必要时优化/换后端；不得悄悄改 AC 数字（变更需 REVISION 记录与评审）；HP 按 06 §4 换实现；PR 登记差距 |
| S-COD-0 | zip raw 入口不足/端口不够 | 最小 fork（+5–15 h，08 缓冲）或调整容器封装；不得在容器内绕过端口直调 C |
| S-COD-1..6 | 某算法门槛未达 | PR：不改实现，登记 G 表差距并在"关于"页标注（不承诺同性能）；HP：按 06 §4 切换实现（liblzma/brotli-sys/lz4），需许可/体积评审（06 §7）；zstd 写保持关闭直到 G4；不阻断发布 |
| S-14 | 原地解压评审/门槛未过 | v1.1 不提供实验开关（砍掉）且永久不做；v2.0 GA 需复评全过；v1.0 不受影响；不得以"默认解压"名义上线（07 §3.6） |
| S-Shell-1 | 壳集成平台差异 | 降级经典菜单/Services/关联；不阻塞；已声明为平台能力差异（AC-P-08） |
| SPIKE-EDIT-7Z | 7z 编辑失败/经验证不可行 | 7z 编辑延后（v2.0；spike 不可行则保持 P2 研究/不做）；ZIP 编辑不阻塞 v1.0（P1/v1.1）；不得以未过 AC 的编辑形态发布（07 §3.4/§3.6） |
| SPIKE-DRAG-1 | Win/macOS 流式拖出失败 | 维持缓存拖出（v0.3 基线）；Win 与 macOS 流式分别判定，未过的一方在 v1.1 仅保留缓存基线并明示（SPIKE 在 v0.2 出结论）；UI 标注缓存路径（不当隐藏） |
| S-13 | 打包/签名受阻 | 换原生脚本；证书延期则 RC 标"未签名预览"且不对外发布；GA 仍以签名为门槛 |

---

## 4. 测试策略、夹具与基准方法

### 4.1 测试层级与职责

| 层级 | 对象 | 手段 | 覆盖 AC |
|---|---|---|---|
| 单元 | 路径校验/名称规则/限额/编码器/格式解析（无 IO 或内存 IO） | `cargo test`；属性测试（proptest，可选） | AC-S-01/02/03/04/05、格式解析边界 |
| 集成（无头） | `tuckvyn-app` 命令→事件序列（真实临时目录或 `MockFs`） | 脚本化任务：打开/解压/创建/取消/冲突/密码；断言事件与最终文件树 | AC-F-01..12、AC-S-06/08 |
| 兼容矩阵 | 外部工具产物 ↔ 我们的产物 | 固定参考 VM/容器（§4.2）；夹具库 | AC-F-01/02/03/04 |
| 编解码一致性（conformance） | `tuckvyn-codec` 端口 vs 参考工具（7-Zip/zstd/gzip/xz/bzip2/lz4）；HP 与 PR 同一用例集；由 `tuckvyn-codec-conformance` 完成（dev-only，直接依赖两个 provider 做差分；产品依赖图永不双接，09 §3） | 两变体跑同一 conformance 套件：解压字节一致、损坏样本报错一致、加密正确；差分样本见 06 §5；S-COD | AC-P-01、AC-F-01..04 |
| 编辑/拖出/原地解压 | 包内编辑（ZIP/7z）、拖出缓存与流式、原地解压 kill-point 矩阵 | 临时包原子重写测试；拖出准备/清理；kill -9/磁盘满/取消矩阵（03 §3.9–3.11、07 §3.4–3.6） | AC-F-Edit-1..3、AC-F-12/12b、AC-S-10 |
| 恶意样本回归 | 安全样本集（§4.4） | 每次 CI 跑；断言无越界写入、无明文提交、无崩溃 | AC-S-01..08 |
| UI 手工清单 | 三平台 GUI：中文/IME/拖入/拖出/高分屏/对话框/无障碍/安装 | 发布前逐项勾选，记录版本/日期 | AC-F-06/09/11、AC-P-02、K-1..K-7 |
| 性能基准 | 解压/压缩/列表/取消/RSS | §4.3 协议；夜间或发版前跑 | AC-Q-01/02/03 |
| CI 门禁 | fmt/clippy、两档构建、cargo-deny/audit、cargo tree 断言、SBOM | GitHub Actions 三平台矩阵 | AC-P-01/03/04 |

### 4.2 兼容性矩阵执行表（固定参考环境）

| 环境 | 固定版本 | 用途 | 许可与来源记录 |
|---|---|---|---|
| Windows 参考 VM（**Win11 24H2 x64 为主**，干净快照；另 Win10 22H2 x64 为最低支持版冒烟环境；Win11 23H2 保留作兼容项） | 7-Zip 26.06、Bandizip 8.03、WinRAR 7.30（仅 RAR P1 夹具）、NanaZip（可选） | 生成/校验 ZIP/7z/RAR 夹具；AC-F-01/04 的 Bandizip 校验；Win10 22H2 冒烟 | 工具仅测试用，不入产品分发；记录下载 URL/版本/许可；VM 不联网或断网运行 |
| Linux 参考环境（Ubuntu 24.04 容器/VM） | GNU tar 1.35+、xz 5.4+、bzip2 1.0.8+、zstd 1.5+、7z CLI 26.06（同版本） | 生成/校验 TAR/单流/7z 夹具；**glibc 2.28 构建基线用 AlmaLinux 8 容器**（支持至 2029）；Debian 10 已 EOL，仅作 glibc 2.28 兼容验证并注明镜像归档来源（B D-B-R3-9） | 开源工具版本与许可随夹具记录 |
| macOS 参考环境（macOS 14 VM 或物理机为主；**另 macOS 13 为最低支持版冒烟环境**） | 7z CLI 26.06（或送 Windows 参考 VM 校验）；`ditto`/`tar` 系统工具 | 生成校验样本；S-13 公证/安装冒烟；macOS 13 冒烟 | — |
| 夹具库 `tests/fixtures/compat/` | 由上述工具生成，记录 `manifest.json`（工具、版本、日期、生成命令、预期校验和） | 二进制夹具按许可与仓库策略入库或由脚本重建（大文件不入库，CI 按清单生成） | 第三方专有二进制（Bandizip/WinRAR）不入仓库；样本仅测试 |
| 编码语料 `tests/fixtures/encoding/` | Python `zipfile` 显式写原始文件名字节（不依赖第三方 Java/工具）；生成脚本入库 | GBK/GB18030/Shift_JIS/EUC-KR/CP437 × 含/不含 bit11 × 1–3 字符短名/中英混合/同包混码/非法 UTF-8（§4.4 编码行） | 确定性脚本生成，清单记录；AC-F-06b |
| 网络盘（增量，P1 验证） | SMB（Windows 参考 VM 映射共享）、NFS（Linux） | 解压/原子提交/rename 可见性验证；结果记入 03 §3.5 已知限制 | 仅测试 |

> 结论口径：**"100% 互读"只在 01 §4.1 的必需场景内**（我们的 ZIP/TAR/GZ/7z P0 产物 × 7-Zip 26.06 + Bandizip 8.03 的 ZIP/7z；TAR 与 GNU tar；单流与对应工具）；不是"所有工具所有平台"。

### 4.3 性能基准协议（可复现）

- **参考机**：8 物理核 x64（如 Ryzen 7 / i7 同档）、32 GB RAM、NVMe SSD、Windows 11 23H2（主）/macOS 14（arm64）/Ubuntu 24.04；记录 CPU 型号、磁盘、内存、OS build、工具版本；结果附机器指纹。
- **数据集**（固定生成脚本 + 校验和，存 `bench/`）：2 GiB 混合集 = 1 GiB 文本/日志（高压缩）+ 0.5 GiB 已压缩媒体（低压缩）+ 0.5 GiB 随机/二进制；另 10k 小文件集（各 1–4 KiB）与 100k 条目清单；大文件 1 GiB 单文件。
- **指标**：解压吞吐（MB/s，按解压后字节/墙钟）、压缩吞吐、压缩比、CPU 时间、峰值 RSS（OS 计数器或 `/usr/bin/time -v`）、取消延迟（从点击到 worker 确认 ≤200 ms 目标）、100k 条目列表打开时间、UI 帧时间（P99，S-1 原型用 FrameTiming/自埋点）。
- **方法（第 5 轮口径冻结）**：每配置 3 次运行取中位数；冷缓存（每次运行前读 4 GiB 无关文件或 OS 缓存丢弃工具，注明是否可用）与热缓存分别报告；**主门槛对象 = 同机 7-Zip 26.06 CLI 单线程（`-mmt=1`，`a` 与 `x` 均显式指定）**；7-Zip 多线程默认与 Bandizip 8.03 仅作对照、不设门槛；**冻结参数**：压缩级别固定（DEFLATE 默认级=flate2 默认；LZMA2 默认 preset 记录在案），关闭其他任务；我们默认单线程流式（02 §3/04 §1.4）。**绝对下限与相对门槛须同时满足，任一不满足即未达**。**吞吐口径**：解压 = 解压后字节/墙钟；压缩 = 输入字节/墙钟。**数据集子集**：ZIP 子集（ZIP/DEFLATE、ZIP/LZMA2 条目）与 7z 子集（固实 LZMA2 单列）分别报告，每项指标标注明所用子集与方法；仅计对应方法条目，不把已压缩媒体混入吞吐分母。
- **编码语料（P0 必跑）**：§4.2 编码语料矩阵；验证「显示当前编码 + 一键切 UTF-8/GBK/GB18030/CP437 后名称字节级还原、UTF-8 与 CP437 默认可读、不静默替换、非法序列显示 EncodingIssue 标记」；GBK 自动识别准确率为 P1 指标（不计入 P0 AC）。
- **编解码基准（S-COD，v0.2 起每季度）**：每算法（Deflate/Zstd/LZMA/XZ/BZip2/Brotli/LZ4/AES）在 HP 与 PR 两个变体上跑同一 harness：输入/输出字节、压缩/解压吞吐、压缩比、RSS；参考为同机 7-Zip 26.06（`-mmt=1` 主门槛，多线程仅对照）与官方 zstd/gzip/xz/bzip2 同版本；门槛见 **06 §5 G 表**；PR 未达门槛不改实现（登记差距），HP 按 06 §4 切换实现；zstd 写仅 HP 有基准（PR 写关闭）。
- **报告**：`docs/benchmarks/<date>-<machine>.md`：表格 + 方差 + 未达标项解释；AC-Q-02 的目标值（绝对下限 150/30 MB/s 与相对门槛 ≥70%/≥60%）以 v0.1/v0.2 S-COD/S-12 结果校准后冻结，变更走 REVISION；G 表数据回填 06 §8。
- **工具**：自研 bench harness（Rust 二进制，仅 dev）或 `hyperfine`（外部，仅测量工具）；样本生成脚本 Python/Shell 入库。

### 4.4 安全样本集（每次 CI 跑；与 AC-S 对应）

| 类别 | 样本 | 断言 |
|---|---|---|
| 路径 | `../evil`、`..\\evil`、绝对路径（`/etc/x`、`C:\\x`、UNC `\\\\server\\share`）、深层 `..`、`./` 前缀、长路径 >260/32767 | 不写到目标根外；条目拒绝并报告；目标外无变化（AC-S-01） |
| 名称 | `CON`、`NUL`、`COM1`、`CON.txt`、`a.`、`a `、`a:b`（ADS）、`<>:"|?*`、0x01 控制符、超长组件 >255 字节、NFC/NFD 与大小写碰撞（macOS APFS） | 一律拒绝并报告，不改写；不产生 ADS/链接；三平台规则一致（AC-S-03） |
| 链接 | TAR 符号链接（相对/绝对/链式）、硬链接、设备/FIFO、ZIP 外部属性标链接 | 不创建任何链接；条目拒绝并报告（AC-S-02） |
| 目标侧 | 预置目标子目录为符号链接父目录；并发把目标父目录替换为链接；提交中途强杀（`kill -9`/`TerminateProcess`）；磁盘满（小容量 loop 设备或 mock 写失败） | 语义见 AC-S-06：提交前失败→删暂存根、旧文件不变；提交中→已提交保留并报告；不越根写入 |
| 编码 | GBK/GB18030/Shift_JIS/EUC-KR/CP437 × 含/不含 bit11；1–3 字符短名；中英混排；同包混码（部分条目有 bit11、部分无）；非法 UTF-8 序列 | **v0.2 P0**：UTF-8 与 CP437 默认可读；GBK 手动切换后正确且字节级还原；不静默替换；非法序列显示 `EncodingIssue` 标记（AC-F-06b）；**v0.3**：自动检测准确率 ≥95%（语料矩阵；来源/置信度显示；误判一键纠正，AC-F-Enc-1；误判不破坏 raw 字节） |
| 编辑 | ZIP 包内添加/替换/删除/重命名 + 压缩/加密/注释/重名/大小写冲突/锁定文件/磁盘满/取消；7z 固实/恢复记录/加密/分卷 | 旧包 rename 前保持完整；临时包清理；raw-copy 未变条目压缩字节一致；冲突预检不做部分提交；7-Zip 打开产物 100%（AC-F-Edit-1..3） |
| 拖出 | 缓存配额/LRU/退出清理/多选/损坏条目/取消；Windows 流式（v1.1）损坏/取消/100 文件 | 缓存不超配；取消/损坏不产生"成功截断"；不写应用临时文件（流式）；不执行内容（AC-F-12/12b） |
| 原地解压（v1.1 仅实验 PoC） | kill-point 矩阵（**intent 落盘→写 part→flush/fsync→读回→rename→fsync 目录→原子 journal→fsync journal→truncate→fsync 归档→删归档**，含 **A1b rename 后 journal 前**）+ 断电/拔盘 + 磁盘满 + 取消 + 只读/网络盘/云同步/FAT32/exFAT/分卷/加密/压缩 tar/solid 7z/RAR/SFX/覆盖 | 验收用例原文 = A §8.4 A1–A12（含 A1b/§8.4.1）+ §8.3 G1–G12，G8/A5/A10/A11 按 A 文执行（D-R2-14）；journal 先于 truncate 落盘；崩溃后 `recover` 三选一不静默删数据；100 归档输出逐字节一致；restore 在任意中断点得普通归档；拒绝卷给出解释（AC-S-10、03 §3.11） |
| 预览/媒体 | 巨图（>64MP）、压缩炸弹嵌套图、SVG/HTML/宏、损坏图像、超大文本、非 UTF-8 文本、MP3/MP4 元数据损坏 | 不执行内容；worker 隔离 panic 转错误；限额内解码，超限拒绝；不写预览缓存；不预览 SVG/HTML/宏（AC-S-13、AC-F-17/18） |
| 壳集成 | Windows 经典 verbs / Win11 Sparse MSIX；macOS 文档类型/NSServices/Dock drop；Linux .desktop MIME/Actions；恶意文件名作参数 | 参数数组化不经 shell；不自动装证书；卸载清理；不执行归档内 Autorun（AC-F-13、AC-P-08） |

**RAR 语料构成（S-10 用，N≥300 归档；格式版本表述为 RAR4/RAR5，含 WinRAR 7.x 生成的 RAR5；"RAR7" 不是格式名）**：

| 维度 | 取值 | 最少归档数 |
|---|---|---|
| 格式 × 压缩 | RAR4（store/压缩级别 1–5、固实/非固实）；RAR5（压缩级别 0–5、固实/非固实、BLAKE2sp 校验） | RAR4 ≥100，RAR5 ≥160 |
| 加密 | 无、仅文件加密、头加密；RAR4 AES-128/传统加密、RAR5 AES-256 | 合计 ≥80（含加密头 ≥20） |
| 分卷 | RAR4/RAR5 多卷（含缺少中间卷、卷名不连续） | ≥40 |
| 名称 | ASCII、CJK（GBK/UTF-8/Unicode NFC/NFD）、RTL、含空格/长名（>200 字符）、Unicode 路径 | ≥40 |
| 损坏/边界 | 截断头、坏 CRC/BLAKE2、错误密码、伪造大小、恢复记录、服务块、空归档、单条目大文件（>4 GiB 仅 RAR5/手工） | ≥60 |
| 生成来源 | WinRAR 7.30（Windows 参考 VM，仅测试用）、`unrar`/`rar` CLI 对照；每个样本在 `manifest.json` 记录工具、版本、命令、校验和与特性标签；`rars` 自身生成物只作对照，不单独作为正确性真值 | — |

> 各维度可交叉复用同一归档（不是相加）；语料总数 ≥300。清单与断言由 S-10 报告逐项打勾；启用特性子集（P-0）决定哪些行可参与判定，未启用特性对应的行记"不支持（已知）"而不是"通过"。
| 炸弹/配额 | 高压缩比（zip bomb）、超大声明尺寸、嵌套（zip 内 zip）、条目数/深度超限、单流无上限声明 | 限额内中止：`LimitExceeded`；流式不按声明预分配；不 OOM、不崩溃（AC-S-04） |
| 加密/完整性 | CRC 错、AES 认证码篡改、提前 EOF、空 AES 条目、头名 vs 中央目录名不一致（0548）、错误密码、截断、分卷缺失 | 报错、不提交错误/明文内容；错误密码可重试；`enforce_header_consistency(true)` 生效（AC-S-05/12） |
| 权限 | SUID/SGID/世界可写 TAR 条目 | 去特殊位；不复制 xattr/ACL（AC-S-07） |
| 损坏容器 | 随机字节、截断 ZIP/7z、坏目录项、假格式扩展名 | 明确错误码，不崩溃、不写盘（AC-F-05/10） |
| 并发 | 同目标根两进程/两任务同名文件；同目标根取消+重试 | 互斥/排队/显式拒绝；无交错半文件（AC-S-08） |

### 4.5 UI 手工清单（发布前）

- 中文/英文切换、中文输入法、中文文件名/路径显示、长名截断与提示。
- 拖入（单/多/文件夹）、拖出（P1，若 S-4 通过）、右键菜单、键盘快捷键、全选/范围选择/排序后选中态。
- 100k 行列表滚动、进度节流、取消、冲突对话框（逐条/全部应用）、密码提示与重试。
- 高分屏 125/150/200%、窗口缩放/最小尺寸、明暗主题（若支持）。
- 无障碍：NVDA/VoiceOver/Orca 读取关键状态；纯键盘完成解压。
- 安装/卸载/首启、无广告无弹窗无联网（抓包）。

### 4.6 CI 门禁（v2.1；模式由 suite 拥有，产品包按包名构建，禁止 `--all-features`）

```yaml
# 结构示意，非实现
matrix:
  os: [windows-latest, macos-14, ubuntu-24.04]   # + glibc 2.28 容器（almalinux:8）
  mode: [hp, rust]                                # HP 默认 / PR 纯 Rust
steps:
  - cargo fmt --check; cargo clippy --workspace --all-targets -- -D warnings  # 禁止 --all-features；suite/产品包互斥 feature 逐包检查
  - cargo build --locked -p tuckvyn-desktop --features mode-hp                   # HP（默认变体；勿加 --no-default-features）
  - cargo build --locked -p tuckvyn-desktop --no-default-features --features mode-rust  # PR（纯 Rust）
  - cargo build --locked -p tuckvyn-cli --features mode-hp; cargo build --locked -p tuckvyn-cli --no-default-features --features mode-rust
  - cargo test --locked -p tuckvyn-codec-conformance   # 双 provider 差分（dev-only）；产品包按 HP/PR 各测一轮
  - cargo test --locked -p tuckvyn-desktop --features mode-hp; cargo test --locked -p tuckvyn-desktop --no-default-features --features mode-rust
  - HP crate 断言: 允许 C 白名单 [zstd-sys, libdeflater；按 S-COD-4/5 判定的 lz4/libbrotli/liblzma]；禁 [bzip2-sys, unrar, libunrar, lzma-rs, xz2, legacy-zip]
  - PR crate 断言: 禁 [zstd-sys, libdeflater, brotli-sys, lz4-sys, liblzma-sys, bzip2-sys, unrar, unrar-sys]（06 §7.3 白名单）；cargo tree -e features 验证无 C 编解码
  - feature 断言: 两变体均禁 [bzip2-rs(C 后端), legacy-zip]；允许 HP 的 zopfli、flate2/zlib-rs
  - cargo tree -d | assert: [lzma-rust2 0.26.x 与 0.27.x 并存为预期，S-11 核对]
  - 默认安装包与 SBOM 断言（分变体）：不含 unrar/libunrar/UnRAR 派生组件；PR SBOM 无 C 编解码
  - cargo audit; cargo deny check; cargo about generate (分变体许可清单)
  - 夜间/标签: bench（S-12 + S-COD G 表）、兼容矩阵（参考环境）、SBOM、PR/HP conformance 差分
```
---

## 5. 旧 v1.3 WBS（仅作 v0.1–v0.2 范围对照；排期/任务/工时以 08 §2 为准）

> **v2.0 起本节降级为历史参照**：任务拆解、AI 活跃工时与 token 预算见 [08-ai-delivery-plan.md](./08-ai-delivery-plan.md) §2（K-<version>-<n> 可直接建卡）；功能优先级与版本映射见 [07-feature-plan.md](./07-feature-plan.md)。下表的人日与 P1 标注仅用于对照旧范围（例如旧 T-7.1 RAR 读取现在是 P0 / v0.2；旧 T-7.2 预览现在是 P0 / v0.3；旧 T-7.4 批量/扩展写部分进入 v0.3–v0.5）。标注 `[S]` 的任务须 Spike 结论；`[评审]` 需设计/安全评审。

| Epic | 任务 ID | 任务 | 优先级 | 依赖 | AC | 估（人日） |
|---|---|---|---|---|---|---|
| **E0 Pre-M0** | T-0.1 | S-1..S-13（含 S-10 P-0）执行并写 spike 报告（并行）；锁定 CPUI 0.4.3 与依赖锁；跑 `cargo tree` 两档 | P0 | — | AC-P-01/04 | 8–10 |
| **E0 骨架** | T-0.2 | workspace/crates 骨架、CI（fmt/clippy/audit/deny）、i18n 资源骨架、错误码枚举草案 | P0 | — | AC-P-01/03/04 | 3–4 |
| **E1 核心** | T-1.1 | `ArchiveReader`/`ArchiveWriter`/`EntryStream` trait、`ArchiveError`/`ErrorCode`、探测（magic/扩展名）、`ExtractPolicy` 类型（签名级→实现） | P0 | T-0.2 | AC-F-10 | 4–5 |
| | T-1.2 | 安全管道：名称/路径规则、句柄相对写入器（Unix+Windows）、链接拒绝、限额、暂存/提交/清扫 `[评审]` | P0 | T-1.1 | AC-S-01..07 | 8–10 |
| | T-1.3 | ZIP 读（`zip` 9.10.1 显式特性、不调 extract、`enforce_header_consistency(true)`、AES 认证码/CRC、方法覆盖） | P0 | T-1.1/1.2 | AC-F-02/05/12, AC-S-05 | 5–7 |
| | T-1.4 | ZIP 写（Store/Deflate/AES-256/ZIP64/UTF-8 标志位/`finish` 校验） | P0 | T-1.3 | AC-F-01 | 3–4 |
| | T-1.5 | TAR（ustar/PAX/GNU 长名）与 tar.* 读、tar/tar.gz 写、单流 gz 写与 gz/bz2/xz/zst 读 | P0 | T-1.2 | AC-F-03 | 5–6 |
| | T-1.6 | 7z 读写封装（`sevenz-rust2` 0.30：LZMA2/AES-256/固实；读方法矩阵）`[S-9]` | P0 | T-1.1 | AC-F-04 | 5–7 |
| | T-1.7 | `pure-rust` 档与 zstd 后端决策落地（S-8）、bzip2 纯 Rust 校验 | P0 | T-0.1 | AC-P-01 | 2–3 |
| **E2 应用** | T-2.1 | 任务模型：有界队列、worker 池 `min(4,max(1,cores-1))`、取消、背压、事件流（`AppEvent`） | P0 | T-1.1 | AC-F-07 | 4–5 |
| | T-2.2 | 解压/创建编排：`ExtractPlan`、冲突往返、密码往返、摘要、结果/警告模型 | P0 | T-2.1/T-1.2 | AC-F-08/12 | 4–5 |
| | T-2.3 | 设置（冲突策略/限额/语言/主题）、会话内密码记忆、日志脱敏（默认无文件名/路径） | P0 | T-2.1 | AC-P-03 | 2–3 |
| **E3 UI 壳** | T-3.1 | 主窗口框架（工具栏/地址/列表/状态栏/任务面板/菜单）、i18n zh-CN/en、快捷键 | P0 | S-1 | AC-F-11 | 5–6 |
| | T-3.2 | 归档列表：虚拟 Table、列（名/大小/压缩后/时间/CRC）、多选/排序/键盘、详情 | P0 | T-3.1/T-2.1 | AC-F-06, AC-Q-01 | 5–6 |
| | T-3.3 | 打开/拖入/对话框接入、任务面板（进度/取消/结果/打开目录）、冲突与密码对话框 | P0 | T-3.2/T-2.2 | AC-F-09/07/08/12 | 4–5 |
| | T-3.4 | 新建/压缩面板（格式/级别/加密/固实/来源摘要）、设置页、关于/许可 | P0 | T-3.1/T-1.4 | AC-F-01/11, AC-P-04 | 3–4 |
| **E4 平台** | T-4.1 | `tuckvyn-platform`：路径/文件系统句柄抽象、打开方式、单实例/跨进程锁（S-7 结论） | P0 | T-0.1 | AC-S-06/08 | 4–6 |
| | T-4.2 | 拖出 P1（S-4 结论）、托盘、右键/关联、.desktop（P1） | P1 | S-4/S-5/S-7 | P1 AC | 5–7 |
| **E5 交付** | T-5.1 | cargo-packager 三平台产物、图标/版本、安装/卸载脚本、glibc 2.28 构建 | P0 | T-3.x | AC-P-02 | 3–5 |
| | T-5.2 | 代码签名/公证、SmartScreen、SBOM、许可/NOTICE、发布说明 | P0 | T-5.1 | AC-P-04 | 2–3 |
| **E6 QA** | T-6.1 | 夹具库（7-Zip/tar/xz/bzip2/zstd 生成）、`manifest.json`、CI 兼容矩阵接入 | P0 | T-0.1 | AC-F-01..04 | 4–5 |
| | T-6.2 | 恶意样本集与安全回归（§4.4 全类） | P0 | T-1.2 | AC-S-01..08 | 4–5 |
| | T-6.3 | bench 协议落地、S-12 基线、性能回归门槛 | P0 | T-0.1 | AC-Q-01..03 | 3–4 |
| | T-6.4 | 三平台手工清单与 RC 验收、缺陷收敛 | P0 | T-3.x/T-5.x | AC-P-02 | 4–5 |
| **E7 P1** | T-7.1 | RAR 读取：S-10 四门槛 → `rars`（S-10 P-0 冻结的显式读取子集，不含 `write`）或路径 2 opt-in `unrar` `[评审]` | P1 | S-10 | P1 AC | 6–9 |
| | T-7.2 | 预览（文本/图片/hex，限额）、哈希/完整性增强 | P1 | T-1.1 | P1 AC | 5–7 |
| | T-7.3 | 壳集成（Windows 右键/关联/MSIX、macOS 关联/Quick Actions、Linux .desktop）、MOTW | P1 | T-4.2 | P1 AC | 6–8 |
| | T-7.4 | 批量增强（批量解压/添加/转换格式）、单流与 tar 扩展写、lz4 读、ZIP 分卷读、7z 增强 | P1 | T-1.x | P1 AC | 8–10 |

**迭代与并行**：M0 期间 UI 与引擎仅做骨架与 Spike；M1 起 E1（引擎/安全）与 E3（UI 壳）按接口 02 §3/§4 并行，E2 在 T-1.1 后接入；E6 从 M1 起持续；M3 的 T-7.1 依赖 S-10 必须在 M3 前完成（M2 期间并行验证）。

---

## 6. 风险登记表

| ID | 风险 | 概率/影响 | 触发信号 | 缓解/应对 | 关联 |
|---|---|---|---|---|---|
| R-1 | CPUI 年轻（0.x）导致 API 破坏或质量缺陷 | 中/高 | 升级失败、平台阻塞缺陷 30 天未修 | 锁定 0.4.3；仅 UI 壳依赖；退路 egui 2–4 人周；每里程碑升级评估 | 04 §1.3 T1–T5；S-1/S-2/S-6 |
| R-2 | CPUI 拖入/拖出/原生对话框/壳集成在某些平台不可用 | 中/中 | S-3/S-4/S-5 失败 | 应用层替代/降级；P1 标注；必要时退路 | S-3/S-4/S-5；AC-F-09 |
| R-3 | `sevenz-rust2` 互通缺陷/性能/单维护者 | 中/高 | S-9 失败或上游 30 天无修复 | P0 7z 写入降 P1/已知限制；仅触发条件满足才上 C++ opt-in；不默认 C++ | 04 §4；S-9 |
| R-4 | RAR 读取法务/成熟度不达标 | 中/高 | S-10 四门槛任一未过 | 路径 2 opt-in `unrar`（法务签字/声明）；法务否决→重议目标；不得静默砍 RAR | S-10；04 §5 |
| R-5 | `rars` 来源或纯 Rust 声明不实（`six` 已非其依赖，A v3/B bzr 复核） | 低/高 | `cargo tree` 发现 C/C++ 或 UnRAR 派生 | 默认不含；换后端；发布说明如实 | S-10 |
| R-6 | `zip` 新 RustSec 公告 | 中/高 | cargo-audit 告警 | 锁定最新 patch；月度审计；不调用 extract；补丁升级流程 | 03 §2.4；S-11 |
| R-7 | `libbz2-rs-sys` 许可文本/法务不确定 | 中/中 | S-11 法务反馈 | 随附文本与署名；若法务不接受→标准版评估改纯 Rust 之外的 bzip2 实现或禁用 bz2 写（需评审） | 04 §2；S-11 |
| R-8 | 纯 Rust 变体性能不达标（Deflate/Zstd/LZMA/BZip2/Brotli/LZ4/AES 各项） | 中/中 | S-COD-1..5 数据 | **PR 不改实现、登记 G 表差距并在"关于"页标注**（不承诺同性能，C-1 Zstd 写 2027 前不达标属已知）；HP 按 06 §4 门槛切实现（liblzma/brotli-sys/lz4；许可/体积评审）；不牺牲安全 | S-COD；06 §5/§6/§8 |
| R-9 | 打包/签名/公证/信誉问题 | 中/中 | S-13 失败、SmartScreen 拦截 | 提前申请证书；RC 先内部预览；GA 以签名为门 | S-13；04 §6 |
| R-10 | 竞品工具许可/测试环境（Bandizip/WinRAR/7-Zip）使用不当 | 低/中 | 夹具/VM 分发违规 | 仅参考 VM 测试，不入仓库/不分发；记录许可与版本 | 05 §4.2 |
| R-11 | 范围膨胀（40+ 格式、RAR 写、原地解压、修复、MCP 全工具） | 中/中 | 需求蔓延 | 07 §1 不做清单与 §2 优先级（P0/P1/P2 与目标版本）；变更走 REVISION；新需求进 backlog | 07 §1/§2 |
| R-12 | AI 工时/日历/token 估算乐观（估算非承诺） | 中/中 | CP-0..CP-4 实测偏差 >20%/超支 | 08 §5 检查点重估；§6 三层预算与 80%/100% 预警；降级顺序；缩范围优先于降质量 | 08 §3/§4/§5/§6 |
| R-13 | 用户迁移/定价假设 H1 不成立 | 中/高 | H1 访谈/用户研究 | 立项前验证；不影响架构；商业模式另议 | 00 §6 H1；§5 |
| R-14 | 并发/TOCTOU 残余（外部恶意进程在提交段并发替换父目录） | 低/中 | 安全测试样本（并发替换）失败 | 句柄相对 no-follow 写入 + 逐条提交；安全测试纳入 CI；残余风险写入文档 | 03 §3.5；AC-S-06 |
| R-15 | 日志/诊断泄露路径或密码 | 低/高 | grep 断言失败、评审 | 默认 info 不记任何文件名/路径；密码 Zeroizing/SecretString；脱敏诊断包 | 02 §8；AC-P-03 |
| R-16 | 纯 Rust 变体能力缺口/性能差异被误读为"劣质版" | 中/中 | 用户反馈"PR 慢/不能写 zst" | 06 §6/§7：双变体在"关于"页/`--version`/发布页展示 G 表与能力差异；PR 定位"合规/审计/静态链接"；文档不承诺同性能 | 06 §6/§7；08 §6 |
| R-17 | 新增默认 C 依赖（libdeflate/zstd，按门槛 brotli/lz4/liblzma）的许可/体积/供应链风险 | 中/中 | S-COD-6 超 3.5MB、许可疑问、CVE | 06 §7 许可清单/体积目标；SBOM 分变体；ASan/UBSan；cargo-deny/audit；超体积裁剪或说明 | 06 §7/§8；S-COD-6；S-11 |
| R-18 | 包内编辑破坏包/丢数据 | 中/高 | 编辑失败/取消/磁盘满/锁定场景 | 原子重写（临时包+校验+rename）；raw-copy；rename 前旧包不变；SPIKE-EDIT-7Z；AC-F-Edit-1..3 | 07 §3.6；03 §3.9 |
| R-19 | 流式拖出平台差异/目标崩溃 | 中/中 | SPIKE-DRAG-1 失败/Explorer 行为异常 | 缓存拖出 v0.3 基线兜底；流式损坏/取消显示失败绝不"成功截断"；降级路径 07 §3.5 | 07 §3.5；AC-F-12/12b |
| R-20 | 原地解压数据丢失/不可恢复 | 低/高 | S-14 未过/kill-point 失败 | v1.1 仅实验 PoC（独立 feature、默认关、OS 身份绑定、journal 在 profile）；显式确认 + journal 三选一 + 门槛（G1–G12/A1–A12、100 归档、峰值不低估）；未过不发布；GA 门槛 v2.0 | 07 §3.6；03 §3.11；S-14 |
| R-21 | 预览/媒体解码漏洞（巨图/炸弹/SVG/宏） | 中/高 | fuzz/安全测试发现 | 白名单格式、像素/内存/字节限额、worker 隔离、不执行内容、不写预览缓存；AC-S-13 | 03 §3.8；07 §3.1 |
| R-22 | 双变体功能漂移/CI 成本翻倍 | 中/中 | 两变体行为不一致/测试红 | 同一 conformance 套件 + 能力门禁（`CodecCaps`）；CI 矩阵两变体；AC-P-01；06 §7 | 06 §7；01 AC-P-01 |
| R-23 | AI 估算/token 口径失效（模型/路由切换） | 中/中 | 用量比率漂移 ±30% | 08 §5 CP-0/CP-5 校准；±40% 区间；预算按 token 不承诺金额；不绑定单一厂商 | 08 §4/§5 |

---

## 7. 验收追踪矩阵（AC ↔ 测试层 ↔ 任务 ↔ 阶段）

| AC 组 | 主要 AC | 测试层 | 任务 | 阶段 |
|---|---|---|---|---|
| 功能 | AC-F-01/02/03/04 | 集成 + 兼容矩阵 + 恶意样本 | T-1.3..1.6, T-6.1 | M1–M2 |
| | AC-F-05/06/07/08/09/10/11/12 | 单元/集成/UI 手工 | T-1.1/2.1/2.2/3.1–3.4 | M1–M2 |
| 安全 | AC-S-01..08 | 恶意样本回归 + 集成 | T-1.2/1.3, T-4.1, T-6.2 | M1–M2 |
| 平台 | AC-P-01/02/03/04 | CI 门禁 + 干净 VM 手工 + 抓包/grep | T-0.2, T-1.7, T-5.1/5.2 | M0–M2 |
| 性能 | AC-Q-01/02/03 | 基准协议 + UI 埋点 | T-6.3, T-3.2 | M2 |
| 格式方法总表 | 03 §1.2 每行 | 兼容矩阵（外部工具样本+损坏样本） | T-1.3..1.6, T-6.1 | M2 |
| 双模式 | AC-P-01、AC-P-05（能力差异显示） | conformance 套件 + CI 双变体 + cargo tree 断言 | 06 §7；08 K-v0.1-x | v0.1 起 |
| 编辑/拖出/原地解压 | AC-F-Edit-1..3、AC-F-12/12b、AC-S-10、AC-F-19..21 | 集成/兼容/恶意样本/kill-point 矩阵 | 07 §3.4–3.6；08 K-v0.4/v0.5/v1.1 | v0.3–v1.1（in-place 仅实验 PoC） |
| 预览/媒体/编码/智能解压 | AC-F-06b、AC-F-Enc-1、AC-F-14..18 | UI 手工 + 语料 + 恶意样本 | 07 §3.1/§3.2/§3.4 | v0.3–v2.0（图片 v1.1；媒体 v2.0） |
| 壳集成/CLI/MCP | AC-F-13、AC-P-08、AC-F-CLI-1..3、AC-MCP-1..2 | 干净 VM 手工 + 集成 | 07 §3.3/§3.10/§3.11 | v0.3–v2.0（CLI v0.4/v1.0；MCP v2.0） |

---

## 8. 未决问题（设计阶段已知缺口，需后续裁决/验证）

1. **编解码门槛与端口**：S-COD-0..6（06 §5/§9）——`zip` raw 入口/最小 fork、Deflate/Zstd/LZMA/LZ4/Brotli/AES 门槛、体积目标；S-COD 未出前不得宣称"与 C 同性能"或"纯 Rust 已达标"。
2. **7z 互通与 PR 变体**：S-9 对 HP 与 PR 各跑；PR 的 Zstd 写关闭、BZip2/Deflate 经 PR 端口；`sevenz-rust2` 0.30 特性名以 v0.1 SPIKE-COD-0 的 `cargo metadata` 为准；`rars` 特性子集 P-0 待 S-10。
3. **`rars` 特性子集**：S-10 P-0（不含 `write` 的显式读子集）+ 四门槛；未过转路径 2 opt-in（AC-P-07）。
4. **RAR 路径 2 安装器形态**：独立可选组件/单独 feature 构建，待 S-10 与法务结论；不进默认二进制。
5. **CPUI 缺口与降级**：S-1..S-7 与 07 列出的缺口（富文本预览/JSON hex/MIME/文件关联与 Services/拖放流/自动更新/无障碍/压缩包图标/codemap）的降级路径与版本；T-1..T-8 见 07 §4。
6. **壳集成形态**：S-Shell-1（Win11 Sparse MSIX 签名/安装/升级；macOS Services/Dock drop/Quick Actions；Linux .desktop）与 AC-P-08。
7. **拖出流式与缓存**：SPIKE-DRAG-1（Windows IDataObject/IStream）；缓存配额默认 1 GiB 的可配范围（S-4 校准）。
8. **编辑**：SPIKE-EDIT-7Z（7z 固实重写/恢复记录/加密头/分卷）；ZIP 编辑 P1/v1.1、7z 编辑 P2/v2.0（rev2，07 §3.4）；raw-copy 与名称不一致保留策略（03 §3.9）。
9. **原地解压**：S-14 设计/安全评审与 kill-point 矩阵、journal 格式与 `recover`/`restore` UX、峰值预测不低估（过报 ≤10% 初值）、拒绝卷检测（云同步目录/FAT32/exFAT/SMB/NFS/加密/压缩 tar/solid 7z/RAR/SFX/覆盖）、OS 身份绑定信任锚；**v1.1 仅实验 PoC，GA 门槛 v2.0**。
10. **预览/媒体**：图片格式白名单（PNG/JPEG/GIF 首帧/WebP/BMP）与 64MP/256MiB 限额校准；媒体元数据解析库选型（v2.0 复核）；系统打开缓存配额（≤256 MiB/≤10 文件）。
11. **性能数字**：HP 的 150 MB/s、70%/60%、100k ≤1.5 s、取消 ≤200 ms、RSS 目标待 S-12/S-1 校准；PR 的 G 表数据待 S-COD 首轮；HP 增量体积 ≤3.5 MB（S-COD-6）。
12. **AI 估算**：08 的 AI 活跃工时/三档日历/token 预算均为估算非承诺；CP-0..CP-4 校准；模型/路由切换后重校准（08 §4/§5/§6）。
13. **H1 用户需求验证**（是否真的替代 Bandizip 日常）不在本设计阶段完成；影响商业模式与优先级；B 分析员证据显示 RAR 只读/低磁盘原地解压/包内编辑/媒体预览是需求，但产品取舍以 07 §2 为准。
14. **许可证与商标**：Tuckvyn 名称检索；CPUI 商标/署名口径；`libbz2-rs-sys` 文本法务确认（S-11）；HP 新增 C 依赖许可（libdeflate MIT/zstd BSD-3/brotli MIT/lz4 BSD-2/liblzma）与 NOTICE 分变体。
15. **AC 变更**：v2.0 新增/修订的 AC（AC-P-01 双变体、AC-P-05、AC-P-07、AC-P-08、AC-F-06b/Enc-1/12/12b/13/14..21、Edit-1..3、CLI/MCP、AC-S-10..13、AC-Q-04/05）见 01 §4；旧 AC 编号延续，冲突以 01 v2.0 为准。
16. **用户反馈/分析质疑**：analyst-a-r2、analyst-b-r2 的最终文档（docs/analysis-a/hatchzip-analysis.md、docs/analysis-b/feature-demand-and-rust-ecosystem.md）落盘后需并入并在 REVISION 记录回应；其质疑未闭环前，06/07/08 的相应假设标注为待验证。
---

## 附录：修订记录（本文档）

- v1.0（2026-12-30）：初版。里程碑 M0–M3 与人日分解（10–12 周拆解）；S-1..S-13 判据与失败路径；测试层级、兼容矩阵执行、性能协议、安全样本集、CI 门禁；WBS 任务拆分与 AC 追踪；风险登记表 R-1..R-15；未决问题。待评审。
- v1.3（2026-12-30）：按分析员 A §7（4 P1 + 8 P2）与评审员第 5 轮口径修订：S-12/AC-Q-02 单线程主门槛与绝对/相对双门槛、吞吐口径与子集；T2a/T2b 与 K-4 降级；T4 三条件与 egui 无 GPU 代价；S-9 分层；S-11 crate/feature 断言与 lzma-rust2 并存期望；编码语料（§4.2/§4.3/§4.4 编码行）与 S-6；SMB 网络盘行；R-5 笔误；R-8 与 04 §2 联动；M0 人日 11–14；最低支持系统冒烟环境；RAR4/RAR5 表述与 §4.4 末 RAR 语料构成表；S-10 增 rars 特性 P-0（D-B-R3-2）。
- v2.0（2026-12-31，第二轮）：§1 废止 M0–M3/人日口径 → 以 08 版本序列/AI 活跃工时/三档日历/token 预算/检查点为准（里程碑→版本对照保留）；Spike 增 S-COD-0..6（06 §5 门槛）、S-14、S-Shell-1、SPIKE-EDIT-7Z、SPIKE-DRAG-1；S-4 拖出改为 v0.3 缓存基线 + 流式 SPIKE-DRAG-1；S-9/S-11/S-12/S-13 改双变体口径；§3 路径决策增 S-COD/S-14/S-Shell/EDIT/DRAG 行；§4.1 增 conformance/编辑/拖出/原地解压测试层；§4.3 增编解码基准（G 表）；§4.4 编码行改 v0.2 手动/v0.3 自动 + 编辑/拖出/原地解压/预览/壳集成样本；§4.6 CI 改 mode-hp/mode-rust；§5 WBS 降级为历史参照（排期以 08 为准）；§6 风险 R-8/R-11/R-12 更新 + R-16..R-23；§7 AC 追踪增双模式/编辑/拖出/原地解压/预览/壳/CLI/MCP；§8 未决问题重写（16 项，含分析员文档并入）。
- v2.0 rev3（2026-12-31，reviewer-r2 D-R2-01..14 修订）：S-14 与 §4.4 原地解压测试对齐 A §8.4.1 恢复规则、写前 intent 与 A1b kill 点、FS 白名单（NTFS/APFS/ext4/btrfs；XFS/ZFS 先入 S-14 矩阵；FAT32/exFAT 拒绝理由更正）；补 D-R2-14 验收用例原文映射（G8/A5/A10/A11）；流式拖出 Win/macOS 统一 v1.1（S-4/SPIKE-DRAG-1）；SPIKE-DRAG-1/SPIKE-EDIT-7Z 前置研究在 v0.2、实现 v1.1/v2.0；SPIKE-COD-0 在 v0.1 并含特性组合（DB-R2-14）；M0 字样随 08 版本序列清理。
- v2.0 rev4（2026-12-31，reviewer-r2 复审 D-R2-15..18）：SPIKE-EDIT-7Z 行（:52/:77）统一为「7z 编辑延后 v2.0（spike 不可行则 P2 研究/不做）；ZIP 编辑不阻塞 v1.0（P1/v1.1）」；SPIKE-DRAG-1 失败行（:78）统一 Win/macOS 分别判定、v0.2 出结论；S-COD-1/4/5/6 的 G 编号与门槛对齐 06 §5.2（G1–G2、G10、G8–G9+G11、G12/G13；S-COD-6 标非 G 门禁）。
- v2.0 rev5（2026-12-31，reviewer-r2 复审 G7 追溯缺口）：S-COD-3 扩为 LZMA/LZMA2/XZ（G5–G6）与 BZip2（G7），补 tar.bz2/7z BZip2 对照 bzip2 1.0.8（libbz2-rs-sys）与 ≥100% 门槛及 06 §5.3 降级口径；06 C-3 依据列补 S-COD-3（含 G7）。
