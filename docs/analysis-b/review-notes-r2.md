# 分析员 B · 第二轮交叉评审意见（对设计 06/07/08 与分析员 A）

> 2026-12-31 · 评审人：analyst-b-r2 · 对象：`docs/design` @ `13:14` 快照的 00/01/02/03/04/05/06/07/08/README（branch `docs/design`）+ analyst-a-r2 `docs/analysis-a/hatchzip-analysis.md`（第一轮 `review-notes.md` 的 v1.1/v1.2 复核仍有效，此处不重复）。证据编号 B2-xx 见 `feature-demand-and-rust-ecosystem.md` §6。
> 不查看 A 草稿的隔离要求只适用于首轮；本轮为公开交叉评审。

## 1. 对 07《特色功能规划》的质疑与补充

| 编号 | 级别 | 意见 | 证据 | 建议 |
|---|---|---|---|---|
| DB-R2-01 | **P0（必须改）** | §0 第 2 条写"右键/拖放、包内改一个文件、拖出即得、中文文件名、图片预览、智能解压……在 B 的需求证据中均属高使用率/高呼声类别"——与 B r2 证据相反。预览、包内编辑、流式拖出公开信号弱；高热度的是深色、Win11 右键、智能解压、编码、CLI。 | 预览：ip7z/7zip 相关 3 条，头部 #195 4 评论 0👍；"modify archive" 14 条但唯一相关 #202 0 评论；#63 SFX 0 评论 0👍；"7z mcp" 仅 19 仓库；深色 #54 13 评论 17👍、#205 18/10👍、#2 11👍、#73 8👍、#134 5👍；Win11 右键 #4 21 评论 19👍（open 自 2024-01）；编码 #36 26 评论（B2-24..31） | 改为："深色/右键/智能解压/编码/CLI 是竞品标配且有公开热度；预览、包内编辑、流式拖出是竞品付费差异点，公开需求信号弱（推断）"。F-09"创建分卷是高频进阶需求"、F-10"读取 SFX 是日常"、F-12"MCP 证据强度中"均标 [推断]/降级为"低/未验证" |
| DB-R2-02 | **P0（必须改）** | 07 全文引用 `[B §A-<n>]`、`analysis-b r2 §A`、`[B §A-磁盘]`，B r2 文档没有 §A：章节为 §2.1 预览、§2.2 右键、§2.3 编辑、§2.4 拖出/临时文件、§2.5 智能解压、§2.6 编码、§2.7 测试/修复、§2.8 分卷/SFX、§2.9 深色/高DPI/便携、§2.10 CLI、§2.11 MCP、§2.12 校验和、§2.0 总览、§4 生态、§5 候选表。F-15 密码本、F-17 批量、F-19 搜索/差异、F-21 .br **不在 B r2 文档中**；F-18 磁盘由 A r2 覆盖。 | — | 逐条改引用；无来源的条目引首轮 `competitor-analysis.md`/`evidence.md` 或标 [推断] |
| DB-R2-03 | P1 | F-04"7-Zip/WinRAR/Bandizip 均支持对 ZIP/7z 增删改"超出 B r2 核实范围。B r2 只核实：Bandizip 支持 ZIP/ZIPX 增删改/重命名/新建文件夹，仅 ZIP 系、分卷 ZIP 不可编辑、原包保留 `.old`、外部编辑器回写经 `%temp%\BNZ.xxx` 临时文件、多窗口可丢改动；BetterZip 原地增删改+外部编辑回写（$35 买断）。 | Bandizip help `Modify Archive`/`Edit File in Archive`；BetterZip features（B2-10/11/17） | 7-Zip/WinRAR 改引首轮或官方帮助；并在竞品对照里注明 7z 编辑（v0.5）无直接对标工具（Bandizip 仅 ZIP/ZIPX），属**超越竞品范围**的差异化而非追平 |
| DB-R2-04 | P1 | §3.1 写"Bandizip 图片/文本预览"未标注付费墙与限制：图像预览仅 Pro/企业（含部分格式），不支持固实 7z/RAR；文本/hex 预览免费；音视频不预览。 | B2-08/10 | 补证据与限制；固实包图片预览需先解整块，纳入预算/耗时说明或明示"固实 7z/RAR 不预览" |
| DB-R2-05 | P1 | §3.5 流式拖出可行性可升级证据：Bandizip 官方帮助 Fast Drag and Drop 明确"直接解压到目标位置、不建临时文件夹"，限制为不与 MSE（Windows Sandbox）同用；7-Zip FAQ 说明拖到 Explorer 经临时目录是 7-Zip 实现选择；WinRAR changelog 记 `Rar$LS*` 临时文件操作后立即删除。 | B2-11/12/15 | 写入 §3.5 作为 [A] 级存在性证据；practical 回退（只认 CF_HDROP 的目标程序）仍保留 |
| DB-R2-06 | P1 | §3.3 Win11：v0.3 仅经典菜单（"显示更多选项"）、顶层菜单 v1.0。Win11 顶层菜单是 7-Zip 最高声量 Shell 议题（#4，open 自 2024-01，19👍），v0.3 的 Win11 用户可能感知"不够原生"。 | B2-24 | 风险登记+发布说明承认缺口；或评估 Sparse MSIX 是否能提前（需签名证书 S-13）。不阻塞 v0.3 |
| DB-R2-07 | P1 | 07 F-12 MCP 排 P0（v0.5 实验/v1.0 只读 GA）而证据"[B §A-MCP]（证据强度中）"。GitHub 采用度代理：7z mcp 19 仓库/头部 37★（ZipLark），无主流压缩工具原生 MCP；需求未验证。 | B2-30 | 证据降为"弱/未验证，先行者存在"；排期作为产品下注保留但预算 26h 需在 08 明示可降级（P1）。写工具 v1.1 门槛（只读默认+白名单+审计）方向正确 |
| DB-R2-08 | P1 | §3.4 包内编辑安全模型：Bandizip 的 `.old`/回收站、外部编辑走 `%TEMP%\BNZ.xxx` 与"多编辑器窗口可丢改动"说明——现设计（同目录临时新包+校验+原子 replace，不改原包字节、不自动删除旧版）在原子性上**强于**对标；请在差异清单/README 如实表述为"更安全的编辑写回"，而非"编辑能力追平"。分卷加密包编辑不做、ZipCrypto 不透明写回→另存 AES-256 的取舍与 Bandizip（仅 ZIP、分卷不可编辑）一致。 | B2-10/11/17 | 文案修订，不改设计 |
| DB-R2-09 | P2 | F-08 修复：Bandizip 修复仅 Pro/企业且只修 ZIP 中央目录/头损坏（保留可恢复条目到 `.repair.zip`，不修数据区）；WinRAR 有恢复记录/恢复卷（RAR 专有）。B r2 证据支持"恢复记录/恢复卷列为 v2 研究，不做 RAR 修复"与 07 一致；09 未冲突。 | B2-08/10/15 | 无（仅记录） |
| DB-R2-10 | P2 | F-09 分卷：ZIP 分卷写 P0（v0.4 beta/v1.0），而 Bandizip 免费版已支持分卷压缩——属标配，非差异；7z 分卷写依赖 sevenz-rust2 能力（SPIKE），保留 P1 合理。 | B2-08 | 维持；能力表如实 |
| DB-R2-11 | P2 | F-02 预览 P0 v0.3：低成本、低成本差异化，B 不反对作为产品选择；但当前没有需求量化证据，验收后应回填"beta 遥测/访谈"数据再决定 v0.4 的媒体元数据 10h。 | B2-11/22 | 08 中把 v0.4 媒体 10h 列为可降级项 |

## 2. 对 07 §3.6 / 08 版本口径的回应（architect 询问）

**不冲突。** HatchZip/低磁盘原地解压属 analyst-a-r2 的证据域（B 未覆盖该工具）；B r2 证据中没有支持 in-place 更早 GA 的数据，也无反对 v1.1 仅实验 PoC（独立 feature 默认关）、GA 门槛推至 v2.0 的证据。相反，Bandizip/WinRAR 的修复/恢复属付费或专有能力、7-Zip 官方对损坏 7z 的恢复指引指向第三方工具（B2-10/15），说明"恢复/原地"类能力风险与成本高，放 P1/P2 合理。唯一附条件：07 §0 的"高呼声"表述须按 DB-R2-01 改；v1.1 PoC 的安全模型（journal 写 profile、OS 身份绑定、先拒绝清单、restore+保守过报）方向正确，B 无补充。

## 3. 对 06《双模式架构》的质疑与补充（纯 Rust 生态证据）

| 编号 | 级别 | 意见 | 证据 | 建议 |
|---|---|---|---|---|
| DB-R2-12 | **P0（影响路线图）** | G1/G2 与 C-2 缺两个新纯 Rust DEFLATE 候选：`sirocco` 0.4.3（MIT/Apache，2026-10-17 建、1.85M 下载，纯 Rust no_std；自述 Apple M4/Silesia：解压比 libdeflate 1.26 快 25–95%、比 zlib-rs 0.6 快 55–155%；压缩 L1 477 MB/s≈2.6×zlib、L9 134 MB/s≈6.4×zlib，同 level 压缩率≈zlib）；`libdeflate_nrp` 0.4.0（MIT，2026-11-17 建、5,735 下载，纯 safe `#![no_std]`、`forbid(unsafe_code)`、零依赖，与 libdeflate 1.26 逐字节一致 levels 0,2–9；**MSRV 1.100** 与项目 1.93 冲突，当前不可用）。按 sirocco 自述反推：zlib-rs 的解压吞吐约为 libdeflate 的 51–80% → **G1≥95% 很可能不达标，G2≥90% 也悬**；而 G1/G2 是"PR 默认"的硬门槛，"2027 窗口"的瓶颈可能同时在 Deflate。 | B2-02..07（libdeflate_nrp README/crates.io；sirocco README/crates.io；zlib-rs 自述 0.88–1.05× zlib-ng） | ①S-COD-1 参照改用同机 libdeflate 1.27（不是 1.26），把 sirocco 与 libdeflate_nrp 列为复测对象（两者都太新，必须 fuzz+复现，不直接进产品）；②C-2 从"可达"改"存疑"；③"若 G2 不达标则自研 150–250h"之前先评估这两条更便宜路径；④若 sirocco 复测成立，HP 的 Deflate 参照可能被纯 Rust 反超——HP 选"最快"时应允许 HP 也用 sirocco，但参照基准仍用 libdeflate 1.27 避免移动靶 |
| DB-R2-13 | **P0（影响 G3/G4 窗口）** | G3/G4 的 Zstd 证据需更新。Trifecta 官方 dashboard（我抓 2026-12-19 快照；libzstd-rs-sys 0.0.1-prerelease.2 vs zstd 1.5.7 gcc；3 文件 re2/silesia/zip64，级别 1/3/19）显示**压缩 cycles 比 0.98–1.01、解压 1.03–1.09**——编码内核吞吐已≈C；Trifecta 博客（2026-06-01）说编码侧清理未完成、寻求资助、版本为预发布。设计写的"编码器路线图 2027 Q1"B 未在一手材料核实；"libzstd-rs 2026-05 首发"应为 2026-06-01 公告/预发布。`zstd-rs` 0.1.0（Avarok，2026-09-28，MIT/Apache，forbid unsafe）自述大帧压缩慢 1.5–2.3×、解码慢约 1.6×（vs zstd 1.5.7）→ 估达不到 G4，保留观察；ruzstd 0.9.1 仍只作兜底（29–71%）。 | B2-13/14/19/20 | ①S-COD-2 直接测 `zstd 0.14.6` + `rust-backend`（=libzstd-rs-sys 0.0.1-prerelease.2；`zip` 9.10.1 的 `zstd-rs` 特性即此路径，`sevenz-rust2` 的 `zstd` 特性是 `dep:zstd`，接入现成）的**编码+解码**，参照用 zstd 1.6.0（dashboard 是 1.5.7）；②若 G4 达标（编码≥90% 吞吐+压缩率≤C×1.01，级别 1/3/9）可提前给 PR 开 `zstd_encode`；③G3 判定优先用 zstd+rust-backend 而非 ruzstd；④C-1 措辞从"编码不可用/乱码"改为"预发布、编码侧清理与 API 成熟度未验证，吞吐已≈C"；⑤"2026-05 首发"→"2026-06-01" |
| DB-R2-14 | P1 | §2.3/§4 PR 中 `zip`/`sevenz-rust2` 的 Zstd 读：优先让 fork/feature 走 `zstd` crate 的 `rust-backend`（API 与 C zstd 相同，改动最小），ruzstd 仅作备选；需在 SPIKE-COD-0 里一并验证 zip 9.10.1 `zstd-rs` 特性与 PR 特性组合（默认特性含 `zstd`(C)，必须 `default-features=false`）。 | B2-18/19/20 | SPIKE-COD-0 增加一项子任务；C-5 更新 |
| DB-R2-15 | P1 | G10 LZ4：`lz4_flex` 1.0.1 README bench vs C lz4 1.10.0（lzzzz 0.3.0，Zen5/Graviton4）持平或更快（Zen5 66KB JSON 2979 vs 2722 MiB/s 压缩、11422 vs 11175 解压；10MB dickens 547 vs 541 / 5173 vs 5024）。HP 也可直接用 lz4_flex（减少 C 面）；C 参照应写"lz4 1.10.0（lz4-sys 1.11.1+lz4-1.10.0；crate 版本 1.28.1）"。 | B2-21 | G10 参照修订；C-4 的 LZ4 半项可改"自述持平/更快（待复测）" |
| DB-R2-16 | P2 | G8/G9 Brotli：README 无 C 对比数据（9.1.6 仅称优化 Q5–8、降内存），仍未知；G5–G7 的数值（lzma-rust2 "level0–3 超 liblzma、4–9 持平、解码更快"；libbz2-rs-sys 压 cycle 少 9.7–14.9%/解 4.5–10%）B 未独立复核，README 中无 bench 数值。`lzma-rust2` 0.27.0 crate 内有 `benches/comparison.rs`（criterion 对比 liblzma），R0 可直接跑。 | B2-22 等 | G5–G7 的"当前判断"统一标"A 级自述（非本团队复现）"，R0 跑 `benches/comparison.rs`；G11 AES 1.5GB/s 同样待 S-COD-5 |
| DB-R2-17 | P2 | §5.2 G4 失败退路与 07 版本口径一致（v2.0 未达不切默认、PR 保留只读 Zstd），与 B 证据一致。若 S-COD-2 证明 zstd+rust-backend 编码达标，R3/R4 时间表可前移，06 §5.3 与 08 v1.2 的"仅评估 spike"需随之更新。 | — | 记为条件触发更新 |
| DB-R2-18 | P2 | §7.1 若采纳 libzstd-rs-sys/sirocco/libdeflate_nrp，许可分别为 BSD-3-Clause（**crates.io 0.0.1-prerelease.2 + Cargo.toml 双证已核，2026-12-31**）/MIT OR Apache-2.0（sirocco 0.4.3，双证已核）/MIT（libdeflate_nrp 0.4.0，双证已核），须进 NOTICE/SBOM；预发布依赖须在 Cargo.lock 钉死并在 SBOM 标注 `0.0.1-prerelease.2`。 | B2-12/13/19 | 更新 §7.1 表 |

## 4. 对分析员 A 的呼应

- A r2 的 HatchZip 事实（`hatchzip-analysis.md` §3/§4.2/§8：作者自测空间记账多次短 3.2KB–38MB、6/9 安全公告与 in-place 有关、sidecar 信任问题）与 B 对竞品恢复能力的观察（Bandizip 修复仅 Pro/ZIP 头、WinRAR 恢复记录为 RAR 专有）共同支持 07 §3.6 的"v1.1 仅实验 PoC + v2.0 GA 门槛"结论。B 无新增反驳。
- 提醒：A 的"B 需求证据"被 07 转述时夸大（DB-R2-01），请 A 与其评审意见同样以 B r2 §2.0/§2.x 的等级列为准，避免在合入稿中重复"高呼声"表述。

## 5. 结论（rev1 设计时点，保留记录）

设计 06/07/08 的总体方向（双模式、按算法最优、PR 门槛化、版本闸门、低磁盘 PoC）与 B r2 的证据不冲突；合入前需处理 **DB-R2-01/02（事实与引用）、DB-R2-12/13（生态证据与 G1–G4 判定，属路线图输入）**，其余为精度与文案。B 的 v3 修订已同步到 `feature-demand-and-rust-ecosystem.md`（见 REVISION.md v3）。

> **B-R2-02 更新**：以上是审 rev1 设计时的结论。对 `docs/design` @ `55b0ffc`（rev2）的逐条复核见 §6；合入前剩余以 §6 为准。

## 6. 对 design@55b0ffc 的复核（B-R2-02，2026-12-31 14:2x 逐条核对 `git show 55b0ffc:docs/design/{06,07,08,REVISION}.md`）

| DB-R2 | 状态 | 复核依据（rev2 落盘位置） |
|---|---|---|
| 01 | **关闭** | 07 §0/§1/F-01..F-22 证据分档已改为「标配且有公开热度 vs 付费差异点、公开需求信号弱（推断）」；F-09/F-10/F-12 证据降级；版本下调。 |
| 02 | **关闭** | 07 全文引用改为真实 §2.1–§2.12；`[B §A-*]` 已删。 |
| 03 | **关闭** | 07 F-04 证据列改为 Bandizip 仅 ZIP/ZIPX（分卷不可编辑、`.old`、`%temp%\BNZ.xxx` 回写、多窗口丢改动）+ BetterZip 原地+回写；7-Zip 仅引 14 条中唯一相关 #202 0 评论；附录已删「均支持 ZIP/7z 增删改」（§6 差异清单第 1 条：7z 编辑 v2.0、P1 ZIP 为差异化）。 |
| 04 | **部分关闭 / 未关闭** | 07 §3.1 已加证据补注（Bandizip 图像预览仅 Pro/企业、仅 7 类图片、不支持固实 7z/RAR、文本免费、#195 0👍）；图片预览已移 P1/v1.1。**仍缺**：我方对固实 7z/RAR 的图片预览路径/预算/耗时说明（整块解压上限/超时/取消，或明示不预览）；08 K-1.1-02 任务行亦只写「PNG/JPEG/GIF 首帧/WebP/BMP，白名单、限额、worker」，未提固实包约束。 |
| 05 | **关闭** | 07 §3.5 证据补注已写入 Bandizip Fast DnD（直接解到目标、不经临时目录、不与 MSE/Sandbox 同用）、7-Zip FAQ（临时目录是其实现选择）、WinRAR `Rar$LS*` 操作后立即删除；流式拖出 v1.1、缓存基线 v0.3 保留；`CF_HDROP` 回退保留。 |
| 06 | **关闭** | 07 §3.3 已加感知缺口声明（v0.3 Win11 仅「显示更多选项」，顶层 IExplorerCommand 到 v1.0）；REVISION v2 记风险登记+发布说明承认；Sparse MSIX 提前列为评估但需签名证书 S-13，不阻塞 v0.3。 |
| 07 | **关闭** | 07 F-12 证据降为「低/未验证，先行者存在」、P2/v2.0（只读后写）、26h；08 §6 降级顺序把 P2 列为可延后。 |
| 08 | **未关闭（仅文案）** | 07 §3.4 已写同目录临时新包→校验→fsync→原子 replace→不改原包字节→旧包保留；但 grep 全文无「更安全/强于 Bandizip/不自动删旧版」表述（REVISION §9.2 声称已采纳）；07 §1 差异清单只写「原子重写，不是原地改字节」。请补一句明确对比文案。 |
| 09 | **关闭** | 07 F-08：测试 P0/v0.3 + 有限修复 ZIP P2/v2.0（26h）、不修数据区、RAR 不修复；恢复记录/恢复卷 v2.0 研究。 |
| 10 | **关闭** | 07 F-09：读/ZIP 写 P1/v1.1；7z 分卷写 v1.2 仅评估（依赖上游否则 P2）；F-09 未再称「高频」。 |
| 11 | **关闭** | 07 F-02 图片预览 P1/v1.1、媒体元数据 P2/v2.0；08 K-1.1-02 可降级。 |
| 12 | **部分关闭 / 未关闭** | 06 §4/G1/G2 已纳 sirocco 0.4.3、libdeflate_nrp 0.4.0 为复测对象，S-COD-1 参照改 libdeflate 1.27、C-2 改「存疑」、G2 不达标先评估两条新路径再考虑自研；**仍缺**：①§4 Deflate 行 HP「备选」只写 zlib-rs、PR 备选只写 miniz_oxide，无「HP 若选最快可用 sirocco」的候选表述；②§7.1 许可表无 libdeflate_nrp 行、无 libzstd-rs-sys 行（仅 sirocco 行）。设计 REVISION 自记 D-R2-05 尚待补。 |
| 13 | **关闭** | 06 §4/G3/G4：首选候选 `zstd 0.14.6 + rust-backend`（libzstd-rs-sys 0.0.1-prerelease.2）；dashboard 压缩 0.98–1.01×、解压 1.03–1.09×（vs 1.5.7）；博客日期改 2026-06-01；「2027 Q1」标未核实；ruzstd 降兜底；`zstd-rs` 0.1.0 慢 1.5–2.3× 保留观察；C-1 改预发布口径；S-COD-2 直接测编+解参照 1.6.0。 |
| 14 | **未关闭** | 06 rev2 全文 grep 无「特性组合」；`SPIKE-COD-0`（06 §2.3）仍只写 raw 读写入口三选一，未见「zip 9.10.1 `default-features=false` + `zstd-rs` 特性与 sevenz-rust2 `zstd=dep:zstd` 的实际特性组合验证」子任务（REVISION §9.2 称已加，但只写在回应里，未落 06 正文）；§8 S-COD-2 同样未列该子项。 |
| 15 | **关闭** | 06 G10 参照改 lz4 1.10.0（lz4-sys 1.11.1 + lz4-1.10.0；crate 1.28.1）；lz4_flex 0.1 自述持平/更快保留为 A 级待复测；HP 可用 lz4_flex 已写入 G 表。 |
| 16 | **关闭** | 06 G5–G7、G11 标「A 级自述（非本团队复现）」；G8/G9 Brotli 写「未测」；R0 列 lzma-rust2 `benches/comparison.rs`。 |
| 17 | **关闭（记录）** | 07/06 口径一致；REVISION §9.2 记为条件触发（S-COD-2 达标则前移），当前不改。 |
| 18 | **部分关闭 / 未关闭** | 06 §7.1 已加 sirocco 候选许可行（MIT OR Apache-2.0）；**仍缺** libzstd-rs-sys（BSD-3-Clause，现 crates.io + Cargo.toml 双证已核，2026-12-31）与 libdeflate_nrp（MIT，双证已核，MSRV 1.100 冲突）两行；§7.1 对候选仅一句通用「进 NOTICE/SBOM；预发布/新库须 fuzz 与复现审计」，未见「预发布依赖 Cargo.lock 钉死 + SBOM 标注 0.0.1-prerelease.2」的明确要求（仅在 REVISION 回应中）。 |

### 合入前剩余（按优先级）

1. **DB-R2-12/18（06 §7.1 + §4）**：06 §7.1 补 libzstd-rs-sys（BSD-3-Clause，双证已核 2026-12-31，去掉 [待验证]）、libdeflate_nrp（MIT，MSRV 1.100 冲突注记）两行，并写「预发布须 Cargo.lock 钉死 + SBOM 标注 0.0.1-prerelease.2」；§4 Deflate 行补「HP 若 sirocco 复测成立可选为最快实现，基准仍 libdeflate 1.27」。
2. **DB-R2-14（06 §2.3 SPIKE-COD-0 / §8 S-COD-2）**：补「zip 9.10.1 `default-features=false` + `zstd-rs`（=zstd+rust-backend）与 sevenz-rust2 `zstd=dep:zstd` 的特性组合」子项。
3. **DB-R2-04（07 §3.1 + 08 K-1.1-02）**：补固实包图片预览约束（整块解压、预算/超时/取消，或明示不预览）并在 08 任务行写明。
4. **DB-R2-08（07 §3.4/§6 差异清单，文案）**：「同目录临时新包+校验+fsync+原子 replace、不改原包、不自动删旧版」= 更安全的编辑写回、写回安全性强于 Bandizip；不称「编辑能力追平」。
5. 已关闭项可在合入说明中标注「按 55b0ffc 复核关闭」；DB-R2-04/08/14 为文案/文档级，不改变架构、路线图与版本口径；DB-R2-12/18 属许可与候选表的证据补全，许可证结论已由 B 以 crates.io API + Cargo.toml 双证确认（2026-12-31）。

