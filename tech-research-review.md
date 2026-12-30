# 评审报告：design/tech-research.md v1.0

- 评审人：评审员（独立）；日期：2026-12-30
- 被评审对象：`docs/design` 分支 `5e3cb09` 的 `tech-research.md`（348 行）
- 说明：主设计（架构主体）尚未落地，本报告只评预研文档；设计定稿验收（AC）待主设计 v1 出具后另行评审。
- 复审方式：通读全文 + 对关键声明用 crates.io API、GitHub API、RustSec advisory-db 原文复核（2026-12-30）。

## 1. 结论

**总体质量高**：CPUI 事实基线（版本/许可/平台/控件/限制）与 crates.io 复核一致，选型有证据分级、退路触发条件与 Spike 清单；"解压不调用库的 extract()、自研安全管道""默认不引入 7-Zip C++""不选停更 crate"等硬约束正确。
**P0=0；P1=4；P2=5。** P1 均可在修订版内小改关闭，不推翻技术路线。

> **2026-12-30 更正（本评审员的独立错误）**：本报告初稿 §4 曾转述 tech-research v1.0 的说法「`bzip2-rs` 特性走 C、`bzip2` 默认特性走 C」。analyst-a 指出后，评审员用 crates.io API 复核（`crates.io/api/v1/crates/zip/9.10.1`、`/zip/9.10.1/dependencies`、`/crates/bzip2`）：
> - zip 9.10.1：`default = [aes-crypto, bzip2, deflate64, deflate, lzma, ppmd, time, zstd, xz]`；`bzip2 = ["dep:bzip2","bzip2/default","_bzip2_any"]`；`bzip2-rs = ["dep:bzip2","bzip2/bzip2-sys","_bzip2_any"]`；zip 对 bzip2 依赖 `^0.6, default_features=false`。
> - bzip2 0.6.1：`default = ["dep:libbz2-rs-sys"]`；`bzip2-sys = ["dep:bzip2-sys"]`；libbz2-rs-sys 0.2.8 许可 `bzip2-1.0.6`，描述 "a drop-in compatible rust bzip2 implementation"（2026-12-15）。
> - **结论：zip 的默认 `bzip2` 特性 → 纯 Rust（libbz2-rs-sys）；`bzip2-rs` 特性（名字有迷惑性）→ C（bzip2-sys）。** 我此前转述错误。zstd 默认仍为 C（`zstd = ["dep:zstd"]`，`zstd-rs` 才加 `zstd/rust-backend`）；`deflate64` 是可选依赖的隐式特性，确在 default 中，v1.1 的更正正确。
> 因此 tech-research v1.1（3908823）把 bzip2 改成「bzip2-rs → C，所以 bzip2 默认是 C」的结论**仍然错误**，需再翻转一次（TR-P1-4）。本报告 §3 TR-P2-3 与 §4 相应表述据此更正；A 复审中「归档 zstd C、bzip2 默认 C」的备注作废，B 的 P1-3 中 bzip2 半边亦不成立（zstd C 与 liblzma 待核仍成立）。

## 2. P1 问题（阻断定稿引用，需修订 tech-research 或由主设计明确吸收）

### TR-P1-1 [P1] zip 安全版本下限与公告表不准确、未以 RustSec 一手源收口
- 位置：§0 结论 3、§2.1 zip 行、§2.2 决定、§2.5 表与结论（多次写 `zip >= 9.0.0`）；§2.5 表中 8 条公告的"修复版本"为"待核实"，来源标为 `[B] review-framework.md`。
- 评审员独立核验（`rustsec/advisory-db` `crates/zip/` 原文，2026-12-29 抓取）：
  - RUSTSEC-2025-0168：date 2025-03-16，patched `>= 2.3.0`，unaffected `< 1.3.0`；
  - RUSTSEC-2026-0367：2026-10-09，patched `>= 9.0.0`；
  - RUSTSEC-2026-0368：2026-10-09，patched `>= 9.0.0`；
  - RUSTSEC-2026-0369：**2026-10-10**（不是设计写的 2026-10-17），patched `>= 9.0.0`；
  - RUSTSEC-2026-0429：2026-10-22，patched `>= 9.0.0`；
  - RUSTSEC-2026-0546：2026-10-22，patched `>= 9.0.0`，unaffected `< 7.2.0`；
  - RUSTSEC-2026-0547：2026-10-22，patched `>= 9.0.0`，unaffected `< 5.1.0`；
  - RUSTSEC-2026-0548：2026-10-17，patched **`>= 9.0.5`**；
  - RUSTSEC-2026-0545：advisory-db 详情文件未抓到，但 rustsec.org/advisories/RUSTSEC-2026-0545.html 已核（2026-12-30）：标题「zip: AES entries returned without checking their authentication code when the data ends early or is empty」，Reported 2026-10-22，Patched `>=9.0.0`，Unaffected `<0.6.0`——修复版本 `>=9.0.0`，下限仍由 0548 的 `>=9.0.5` 决定；需在 S-8 加提前 EOF/空 AES 条目样本。
- 结论：安全下限应为 **`>= 9.0.5`**（推荐锁定 9.10.1），"锁 >=9.0.0"不覆盖 2026-0548；设计作为实现依据不能把 8 条公告的核心事实留作"待核实"并引用评审记录作来源。0369 日期也需改正。
- 关闭条件：§0/§2.1/§2.2/§2.5/§2.6 安全句统一改为 `>= 9.0.5`（或明确"锁定 9.10.1，安全下限 9.0.5"）；§2.5 表按上述逐条填全，来源改 RustSec 原文 URL；0545 按 rustsec.org 页面填 `>=9.0.0` 并注明其场景是提前 EOF/空 AES 条目。

### TR-P1-2 [P1] 符号链接/硬链接策略与 analysis-a v2 不一致，需在设计中冻结为唯一口径
- 位置：§0 结论 3「拒绝跟随符号链接/硬链接」；对照 A v2 §11.1：仅允许相对且解析目标位于目标目录内的链接，绝对/越界/链式逃逸拒绝并在结果报告列出，清除 SUID/SGID/sticky；具体策略由设计冻结。
- 问题：两种表述在验收时会对"包内存在合法相对符号链接"给出相反结果（整体拒绝 vs 允许目录内相对链接）。设计需选定一种并写明理由与验收判据，且主设计与分析文档之间不得一稿两制。
- 建议：冻结为"A 口径"或"更严格口径"之一，并在 §2.2/主设计安全章节写明：是否创建符号链接条目、创建条件（相对、解析目标位于目标目录内、不写穿）、绝对/越界/链式逃逸拒绝并计入报告、清除 SUID/SGID/sticky；同步写进 Spike S-8 的恶意样本与合法样本清单。
- 关闭条件：tech-research 或主设计给出唯一规则，并修正 §0 的概括使其不再与规则矛盾。

### TR-P1-3 [P1] `rars` 作为默认 RAR 读取主候选的定性证据不足，需补齐许可/来源/纯 Rust 证据门槛
- 位置：§0 结论 6、§2.1 rars 行、§2.4 事实与决定 1；S-10 只测兼容性。
- 评审员复核：crates.io `rars` 0.13.6（2026-12-22，Apache-2.0，MSRV 1.89，bitplane/rars，2026-05-13 创建，下载约 31.1 万）确为真实 crate，crates.io 描述 "reading, extracting, writing, and repairing RAR archives"；其纯 Rust 自述、RAR 7 支持与 "could use more testing at volume" 均来自 README（B 级）。
- 问题：RAR 格式专有，采用第三方实现前需确认：仓库 LICENSE 原文、是否包含/移植 UnRAR 源码或算法（若有则受 UnRAR restriction）、算法来源与清洁室声明、以及法务对"独立实现能否规避专有算法风险"的意见。S-10 目前只覆盖兼容性，不覆盖许可与来源。
- 建议：S-10 增加门槛：① 许可文件与依赖树核对（Apache-2.0 与是否夹带 UnRAR 派生代码）；② 算法来源声明；③ 法务签署意见；④ 通过前产品文案不得写"纯 Rust RAR 读取"。若任一项不过，按设计既有回退（不默认提供 RAR 读取/外部 unar 适配器）执行。
- 关闭条件：§2.4/§3 S-10 补上述门槛与退出条件；§0 的 RAR 结论加"待 S-10 通过"限定。（默认不开放 RAR 写入的结论正确，保留。）

## 3. P2 问题

| 编号 | 位置 | 问题/证据 | 建议 |
|---|---|---|---|
| TR-P2-1 | §2.6、§2.1 | `tar`、`ppmd-rust`、`deflate64`、`zopfli` 等 P0 ZIP/TAR 直接可选依赖"未在本次核查（待验证）"；这些已由 `zip 9.10.1` manifest 引用或属 TAR 容器主库 | 定稿前补齐版本/许可/纯 Rust 性质（至少与 zip 特性一一对应），或全部列入 S-11 的准入门并在 §2.1 显式标注 |
| TR-P2-2 | §1.6 Slint 行 | Slint 许可"未在本次核查"；crates.io 1.19.1 metadata 为 `GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0`（评审员复核） | 回填 metadata 并注明各分支许可（GPLv3/免版税/商业）需逐项评估；"不优先"的结论不受影响 |
| TR-P2-3 | §2.2、§0.4（v1.1 亦同） | 标准组合含 C 后端 `zstd`；`pure-rust` 档关闭 `zstd` 是否连 `zstd-rs`（`zstd/rust-backend` 待验）一并处理需写清；bzip2 默认实为纯 Rust（见顶部更正），不应列为需关闭的 C 后端。产品层需写清"纯 Rust 档对 ZSTD 容器用 Rust 后端（待验）或降级报错"的可见行为，避免对外"纯 Rust"与功能完整性打架 | 主设计补"纯 Rust 档能力矩阵/降级提示"；对齐用户"优先纯 Rust、必要时 C 绑定" |
| TR-P2-4 | §1.7、§3 | CPUI 决策被表述为"默认生效"，但 S-1~S-7 全未执行；若 Spike 不通过，触发条件 T1–T5 中部分以 30 天/2 个 minor 为观察期，可能让首个版本绑定失败框架 | 主设计写清"P0 首批 Spike 通过即锁定；未通过按触发条件在立项首月切换，不等 30 天"；里程碑中安排 UI 选型复核点 |
| TR-P2-5 | §2.4 决定 1 | RAR 读取在默认分发中依赖年轻 `rars`；若失败，默认产品无 RAR 读取，与"替代 Bandizip"的用户预期存在落差（Bandizip 免费版支持 RAR 解压）。设计已给可选 unrar/外部工具回退，但应在主设计作为产品风险显式列出 | 主设计把"RAR 只读可用性"列为 P0 验收项或带条件的已知缺口，写明对外说明口径 |

## 4. 抽查核实为真的声明（供后续引用）

- crates.io 2026-12-30：`zip` 9.10.1 MIT 2026-12-22；`flate2` 1.2.0；`zstd` 0.14.6 BSD-3-Clause 2026-12-22（zstd-sys 2.2.1 BSD-3-Clause AND BSD-2-Clause）；`unrar` 0.5.8 2025-02-19；`bzip2` 0.6.1 2025-10-16；`liblzma` 0.4.9 2026-10-19；`lzma-rust2` 0.27.0 Apache-2.0 2026-12-20；`sevenz-rust2` 0.30.0 Apache-2.0 2026-12-22；`rars` 0.13.6 Apache-2.0 2026-12-22；`cpui` 0.4.3 Apache-2.0 2026-12-21（创建 2026-11-28）；`tauri` 3.0.0-alpha.7 2026-12-13（稳定线 2.13.1 2026-12-12）；`egui` 0.38.1 2026-12-15；`iced` 0.14.0 2025-12-07；`slint` 1.19.1 2026-11-24。设计表内版本与许可全部核对一致。
- rarlab license.htm 核实 WinRAR EULA 要点（与 B 转述一致）。
- ZIP 默认特性含 `bzip2`、`deflate` 走 `deflate-zopfli`+`flate2/zlib-rs`、`lzma`/`xz` → `lzma-rust2`、`ppmd` → `ppmd-rust`、`deflate64` 为隐式默认特性——与 A v2 / 架构师 v1.1 一致；**唯独 bzip2 后端方向见顶部更正（默认 `bzip2` 为纯 Rust）**。

### TR-P1-4 [P1] `bzip2` 后端方向被 feature 名称误导，v1.1 更正错误（详见本报告顶部更正）
- 位置：tech-research v1.1（3908823）§0.4、§2.1 `zip`/`bzip2` 行、§2.2、§4.3-5、§5 组合。
- 问题：文档写「`bzip2-rs` 实际启用 `bzip2/bzip2-sys`（C）… 标准版作为许可宽松的 C 后端，`pure-rust` 档可关闭并降级」「bzip2 无已验证纯 Rust 后端」。由 crates.io API 复核：zip 默认 `bzip2` 特性 → `bzip2/default` → `libbz2-rs-sys`（纯 Rust）；`bzip2-rs` 特性才启用 `bzip2/bzip2-sys`（C）。因此"标准版含 C bzip2""纯 Rust 档不支持 BZIP2"的结论不成立（除非另有许可顾虑：libbz2-rs-sys 许可 `bzip2-1.0.6`，宽松类似 zlib，可与 MIT/Apache 兼容，需法务确认并保留 NOTICE）。
- 关闭条件：改正上述五处，明确 `default-features = false` 显式特性清单中 BZIP2 用 `bzip2`（纯 Rust，锁 libbz2-rs-sys 版本并记录许可/来源），**不得启用 `bzip2-rs`**；用 `cargo tree -e features` 或实际构建产物（无 C 符号）佐证；zstd 方向保持 C 默认 + `zstd-rs` 待验。

## 5. 复审要求

架构师修订 tech-research（或在新版主设计中明确吸收 TR-P1-1/2/3），在 `review` 分支更新复审记录；P1 关闭后本预研文档通过。主设计 v1 出具后按 `review/review-framework.md` §5 AC-1..AC-7 另行评审。
