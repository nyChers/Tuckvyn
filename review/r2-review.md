# 第二轮独立评审（R2）：分析 A @8776785 / 分析 B @dcf2ffb / 设计 @55b0ffc

> 更名注（2026-12-31，评审定稿后）：原文产品工作代号 Kestrel 已由用户正式定名为 **Tuckvyn**，产品名与标识已统一替换；评审结论与日期不变。
> 模块名注（2027-01-02，v2.1）：本文评审时使用的旧模块名（`archive-*`、`desktop-cpui` 等）已于 v2.1 统一为 `tuckvyn-*`、`tuckvyn-desktop`（见 REVISION §10）；评审原文作为历史记录保留，结论与日期不变。
- 评审员：reviewer-r2（独立评审员）　日期：2026-12-31（Asia/Hong_Kong）
- Tree / Task：`tree-e3ddd575585dcb72` / 团队 `task-16`（review-v2）
- 评审基线（已 `git merge main --no-edit` 后核对）：`main = b3d740b`；`dev = 52a339c`
- 被评审快照：
  - `docs/analysis-a@8776785`：`hatchzip-analysis.md` 新增（422 行）、`competitor-analysis.md` v3.2、`REVISION.md`
  - `docs/analysis-b@dcf2ffb`：`feature-demand-and-rust-ecosystem.md`、`review-notes-r2.md`、`REVISION.md` v3（另含 `competitor-analysis.md`、`evidence.md`）
  - `docs/design@55b0ffc`：新增 `06-dual-mode.md`、`07-feature-plan.md`、`08-ai-delivery-plan.md`；修订 `00–05`、`README.md`、`REVISION.md`
- **最终定稿快照（2026-12-31，第 5 次复审后）**：
  - `docs/analysis-a@533a31f`（A-R2-01/02 修订完成）
  - `docs/analysis-b@0a99d5a`（B-R2-01/02/03 修订完成）
  - `docs/design@f0c7746`（设计 v2.0 rev5；中间修订：rev3 = `0c38380`、rev4 = `bda52a4`、rev5 = `f0c7746`）
  - `review/notes` 本轮评审记录提交（含本文件最终版）
- 评审方法：逐文件读取与 `git diff` 核对 00–05 的 rev2 改动；`grep` 核对版本号/工时/条目口径；对 crates.io API 与 GitHub API 做独立抽查（见 §4）；核对三分支文件清单（仅 `.md` 与 `.gitignore`，**无产品实现代码**）。
- 交付性质：本文件为评审记录，只写入 `review/`；不改写任何人的文档或源码。

---

## 0. 结论摘要（首轮意见发出时）

设计 06/07/08 将分析员的证据转成了可执行的路由、门槛与 WBS，方向与 B r2 的证据大体相容；A 的 HatchZip 事实与 6/9 公告关联给了「v1.1 PoC + v2.0 GA 门槛」充分依据。但存在 **1 项 P0（低磁盘模式的崩溃窗口在自身协议下未定义，且与「输出已存在一律拒绝」冲突）**、**5 项 P1（流式拖出版本三处矛盾；06 G 表阶段与 §5.3 判定清单不一致；v1.0 平台壳层无工时；REVISION 4 条「已落盘」声明正文缺失；08 WBS 未给强制 Spike 配时）**，以及 7 项 P2（工时对账、FS 白名单与拒绝理由、token 算术、纯 Rust 收敛终局、共享代码归属、TAR 编辑与笔误、"每算法最优"表述强度）。A 有 1 项 P1（G5 提交顺序缺「rename 后 fsync 目录」步骤，A1 kill 点亦缺）与 1 项 P2（A4 阈值与设计重定义不一致）；B 有 3 项 P2（libzstd-rs-sys 许可可由 crates.io 复核为已确认；对 rev2 的关闭复核缺失；F-08 P1 与设计 P2 的表面差异需一句话对齐）。

**最终状态（2026-12-31，第 5 次复审后）：通过**——P0 1/1 关闭；P1 7/7 关闭（设计 D-R2-02..06、D-R2-15；A-R2-01）；P2 16/16 关闭（设计 12、A 1、B 3）。设计定稿 `docs/design@f0c7746`（v2.0 rev5）通过，已由 review/notes 合入 `dev`（**未动 `main`**）。逐条依据见 §4.5，结论见 §5，合入见 §7。

---

## 1. 问题清单（按严重程度排序）

> 说明：以下为各轮意见发出时的原文（行号指发出时快照）：首轮见 P0 D-R2-01；P1 D-R2-02..06、A-R2-01；P2 D-R2-07..13、A-R2-02、B-R2-01..03。第 2–4 轮追加 D-R2-14..19（正文见 §4 各轮复审记录与 §4.5 关闭总表）。各条 `状态` 已统一改为已关闭，最终状态以 §4.5 为准。

### P0

#### D-R2-01（P0，安全/一致性）：低磁盘「崩溃窗口」在协议里没有定义，且 G3 与恢复语义冲突

- **位置**：`docs/design/07-feature-plan.md:155`（§3.6 第 4 条九步协议）、`:157`（第 6 条先拒绝清单）、`:159`（第 8 条 recover 三选一）；`docs/design/03-security-and-formats.md` §3.11（G3/G5/recover）；`docs/design/05-roadmap-and-testing.md:50`（S-14 明列「崩溃窗口」必须做 kill-point）。
- **证据**：
  - 07 §3.6 第 4 条的提交顺序为 `①写 part → ②flush/fsync file → ③回读校验 → ④原子 rename 到最终名 → ⑤fsync 上层目录 → ⑥原子写 journal 记录 committed 长度/committed_units → ⑦fsync journal → ⑧才截断归档 → ⑨fsync 归档`。
  - 第 6 条却写「**输出已存在一律拒绝**」；第 8 条的 recover 只定义两类情形：journal 已记录的输出（逐字节校验后保留）、归档已截断但未记录（丢弃后对剩余归档重做）。
  - 因此在 **④rename 成功之后、⑥journal 写入完成之前**（或 journal 写了一半）崩溃时：最终名输出已存在，但 journal 没有它的 committed 记录。按第 6 条会被「一律拒绝」；按第 8 条不属于任何一类（输出不存在于已记录集合；归档尚未截断也不触发「已截断未记录」分支）；若按「丢弃重做」处理，则要么覆盖一个已经完整、校验过的输出，要么 rename 时撞上已存在文件失败。**这正是 S-14 要求覆盖的「崩溃窗口」**，也是 HatchZip 9 条公告中 6 条与 in-place 相关的结构性风险点（`docs/analysis-a/hatchzip-analysis.md:215`）。
  - 该窗口还与 G5 的不变量表述「journal never claims a file before the file is durable」有关：④rename 之后必须 ⑤fsync 目录，rename 才持久；⑥journal 的 claim 才成立。协议顺序本身正确（A 侧 G5 文字顺序相反，见 A-R2-01），但恢复规则没有利用这一点。
- **要求（任选其一，写明在 07 §3.6 与 03 §3.11，并同步 S-14 的 A1 kill-point 矩阵）**：
  1. **写前登记**：⑥之前先写「意图」记录（plan/run_id + 目标最终名清单），recover 时凡「意图中且最终名存在」的文件按 CRC 校验后补记 committed（无需重做）；
  2. **临时名留存**：④→⑥ 之间若崩溃，最终名只可能来自本 run，recover 以 run_id/归档身份+CRC 识别并采用/清理；
  3. 或明确「未 claim 的最终名输出一律保留并校验，若与计划匹配且 CRC 正确则补记，否则改名隔离、不覆盖」。
  - 无论哪种，必须回答：既有用户文件与「本 run 残留最终名」如何区分；无 hole-punch 流式下 restore 是否清除未 claim 残留；kill-point 矩阵新增「rename 后、journal 前」与「journal 写一半」两点。
- **关闭标准**：07 §3.6 第 4/6/8 条与 03 §3.11 给出上述规则；S-14/A1 用例包含该窗口；A 侧 G5/A1 同步（A-R2-01）。状态：**已关闭**（复审见 §4）。
- **复审记录**：见 §4.5 问题关闭总表。

### P1

#### D-R2-02（P1，版本口径）：流式拖出的引入版本至少四处与 F-05/08/01/00/05 矛盾

- **位置与证据**（均为 `docs/design@55b0ffc`）：
  - `02-architecture.md:254`：「3. **macOS 流式（v1.0）**」——而同节 `:251` 标题写「拖出（P0 v0.3 缓存 / P1 v1.1 Windows 流式与 macOS 流式 / Linux 缓存）」，02 rev2 摘要（`:12`）也写「拖出流式 P1 v1.1」。
  - `03-security-and-formats.md:277`：「拖放流式（v0.4 Win / v1.0 macOS）」——同文件 `:214` §3.10 标题、`:217`「流式拖出（P1，v1.1；Win/macOS）」。
  - `07-feature-plan.md:12`（§0）：「拖出流式……列入 **v0.4–v1.0**」；§3.5 平台行：Windows「**v0.4**：archive-platform 增加 virtual_drag 模块」、macOS「**v1.0**（不早于 v0.4 末）」——而同文件 `:37` F-05 写「P1 / **v1.1**（Win/macOS 流式）」，`:131` 证据补注也引「v1.1 PoC」。
  - 一致的一方：`00-prd.md:118`、`01-mvp.md`（`:45/:55/:67/:163`）、`05-roadmap-and-testing.md:53`（SPIKE-DRAG-1 标 v1.1）、`:18/:19`（M2/M3）、`08-ai-delivery-plan.md:126`（K-1.1-04，26h）均为 v1.1。
- **分析**：若按 03:277 / 07 §0 / §3.5，Windows 流式在 v0.4、macOS 在 v1.0，则 SPIKE-DRAG-1 的决策点（v1.1 前）与 26h 预算位置都错了，v1.0 的 652h 也少了这部分。B r2 与 architect 13:28 的共识是「v1.1 交付流式」，与 F-05/08 一致。
- **要求**：02:254、03:277、07:12、07 §3.5 平台行统一改为「v1.0 只做缓存拖出（既有 P1 v0.3）；Win/macOS 流式 v1.1（SPIKE-DRAG-1 先行）」。给出全库版本检索记录（`grep -n` 结果即可）。状态：**已关闭**（复审见 §4）。

#### D-R2-03（P1，逻辑自洽）：06 G 表「责任阶段」与 §5.3 R 阶段判定清单互相矛盾，且引用了不存在的版本 v0.6

- **位置与证据**：`docs/design/06-dual-mode.md:187–201`（G1–G13 表「责任阶段」列）与 `:208–210`（§5.3 R1/R2/R3 行）；`docs/design/08-ai-delivery-plan.md` 的版本序列（v0.1、v0.2、v0.3、v0.4、v0.5、v1.0、v1.1、v1.2、v1.3、v2.0——**无 v0.6**）。
  - 表列：G1=「R1（v0.4 判定）」；G2=「R2（**v0.6** 判定）」；G3=「R3（v1.2 判定）」；G4=「R4（v2.0 窗口）」；G5–G7=R0；G8=R1；G9=R2；G10=R2；G11=R0；G12=R0；G13=R0。
  - §5.3：R1 行（`:208`）「v0.3–v0.4 … PR 构建公开推荐；**G1/G2/G8/G11/G12 判定**」；R2 行（`:209`）「v0.5–v1.0 … PR 全功能；**G2/G9/G10 判定**」；R3 行（`:210`）「v1.1–v1.2 **G3/G4 判定**；S-COD-2」。
  - 冲突：G2 同时列在 R1 与 R2；其责任列写 R2 但括号写 v0.6（08 无此版本）。G4 责任列 R4（v2.0），却被列进 R3（v1.1–v1.2）判定。G11/G12 责任列 R0，却在 R1 才判定。R4 在 §5.3 未出现一行（R4 只在 06 §5.3 的 R 定义里：「R4 = v1.2–v1.3 最早，否则 v2.0 窗口」），与 G4「v2.0 窗口」也不完全对得上。
- **要求**：以 G1–G4 的实测节奏与 08 的版本日期为准，重出一张「G 编号 → 判定阶段 → 对应 08 版本/日期 → 判定后的动作（采纳/退路）」的唯一口径表，§5.3 R 行不得再列与该表不一致的 G；删除 v0.6。同时说明 G4 若在 R3（v1.2）已判定达标，R4 是「v2.0 窗口内的转默认判定」还是「v2.0 前的再评估」——两者含义不同，需写明。状态：**已关闭**（复审见 §4）。

#### D-R2-04（P1，预算完整性）：v1.0 平台壳层（Win11 顶层菜单 Sparse MSIX/证书、macOS Finder 扩展）在 08 WBS 中没有工时行，与 07 §3.3 承诺的 v1.0 交付不符

- **位置与证据**：`docs/design/07-feature-plan.md` §3.3（F-03 壳层：v1.0「Windows：Win11 顶层菜单（Sparse MSIX + IExplorerCommand + 签名证书，S-13）；macOS：Finder 扩展（SF 10）；Linux：文件管理器集成」；F-03 表行 34h（14+12+8））；`docs/design/08-ai-delivery-plan.md`：K-0.3-01「壳层最小闭环（Win/C# stub + Linux 右键模板；**macOS 延后到 v1.0**）」30h；K-1.0 只有 K-1.0-01 发版 18h + K-1.0-02 文档 12h；K-1.1-07「壳层兼容性修复」12h。**全 WBS 无 Win11 顶层菜单、无 macOS Finder 扩展、无 Sparse MSIX/证书签名行**（08 §2 仅 CP-0 门槛列「Win11 顶层菜单签名；证书；跨平台 08 构建」）。
- **分析**：07 承诺 v1.0 交付它们；B r2 指出 Win11 右键 #4 是该类最高热度公开需求（21 评论 19👍，open 自 2024-01），若 v1.0 只是「v0.3 经典菜单 + 13:28 所述 v1.0 顶层菜单/证书」而无工时，则 v1.0 = 652h（低 13.5/中 17/高 24 周）被低估，且 CP-0 的「证书」前置没有对应的获取与验证成本；证书若为 EV/OV 还涉及组织资质与采购周期（可能影响 v1.0 日历而非 AI 工时）。
- **要求**：在 08 v1.0 WBS 增行（如「Win11 顶层菜单 Sparse MSIX + IExplorerCommand + 签名」「macOS Finder 扩展 SF 10」）并给 AI 工时与前置（证书 S-13 放置点、S-MAC-2 可行性），或明确把其中一项移到后续版本并在 07 §3.3/§5 同步；重算 v1.0 合计与日历。同时把 K-0.3-01 的 30h 与 F-03 的 34h、K-1.1-07 的 12h 关系说清（同一工作的两个阶段还是额外追加）。状态：**已关闭**（复审见 §4）。

#### D-R2-05（P1，闭环真实性）：REVISION §9.2 声称「采纳/已落盘」的 4 条，正文没有对应文本

- **位置与证据**：`docs/design/REVISION.md` §9.2（DB-R2 逐条处置）对照 `docs/design@55b0ffc` 正文：
  1. **DB-R2-04**：REVISION 写「采纳——07 §3.1 增加固实包图片预览需整块解压的预算/耗时说明（或明示不预览）」。正文 07 §2 F-02（`:34`）与 §3.1（`:76`）只有 `[B][§2.1]` 证据补注（Bandizip 图像预览仅 Pro/企业、不支持固实 7z/RAR），**没有**固实包预算/耗时说明，也没有「不预览」声明。
  2. **DB-R2-08**：REVISION 写「采纳（文案）——07 §3.4 与差异清单注明『更安全写回』强于 Bandizip」。正文 07 §3.4 未见「更安全写回/强于 Bandizip/不自动删旧版版/原子 replace」文案（全文 grep「更安全|强于|不自动删旧版」无命中），差异清单亦无。
  3. **DB-R2-12**：REVISION 写「采纳——HP 选『最快』时允许采用 sirocco（若 S-COD-1 显示解压更快，G1 基准仍 libdeflate 27.1/1.27.1）」。正文 06 §4 Deflate 行（`:159`）只写「HP 备选：zlib-rs」，**没有** sirocco 作为 HP 候选；06 §5.2 G1 责任方是 HP 侧 libdeflate，未写「若 sirocco 更快可选 sirocco」。
  4. **DB-R2-18**：REVISION 写「06 §7.1 增候选许可行：sirocco MIT OR Apache-2.0；libdeflate_nrp MIT（MSRV 1.100 冲突）；libzstd-rs-sys BSD-3-Clause（Cargo.toml 自述，[待验证]）；预发布须 Cargo.lock 钉死并在 SBOM 标注 0.0.1-prerelease.2」。正文 06 §7.1（`:259`）**只有 sirocco 一行**候选，无 libdeflate_nrp 行、无 libzstd-rs-sys 行、无预发布依赖钉死/SBOM 注记。
- **分析**：REVISION 是三方闭环的审计记录；「已落盘」但正文缺失会让 B 的 P0/P1 被错误地当作已关闭（DB-R2-12/04 是 B 的 P0/P1）。评审员需按正文而非 REVISION 的自我声明来核销。
- **要求**：二者取其一：（a）在正文补上对应文本（推荐，逐条给出段落；libzstd-rs-sys 许可现已可由 crates.io 复核，可去掉 [待验证]）；或（b）修改 REVISION §9.2 对应行为「未落盘/另案」。状态：**已关闭**（复审见 §4）。

#### D-R2-06（P1，估算透明）：08 WBS 未给被 CP-0 与风险表要求「v0.1–v0.2 出结论」的 SPIKE-EDIT-7Z / SPIKE-DRAG-1（以及 SPIKE-COD-0）配任何工时行

- **位置与证据**：`docs/design/08-ai-delivery-plan.md:69`（CP-0：「S-COD-0/1/3/4/5/6 首轮数据；SPIKE-EDIT-7Z、SPIKE-DRAG-1 结论」）；`:277`（风险表：「SPIKE-EDIT-7Z/SPIKE-DRAG-1 在 v0.1–v0.2 出结论」）；`:126`（K-1.1-04 开头「先过 SPIKE-DRAG-1」）；`docs/design/06-dual-mode.md:101`（SPIKE-COD-0：M0，2–3 AI 活跃小时）。而 08 §1 的 K-0.1-01..14、K-0.2-01..08 行中没有任何一行是 SPIKE-EDIT-7Z / SPIKE-DRAG-1 / SPIKE-COD-0（K-0.1-06 只写「Win 拖出降级门 + 含 SPIKE-COD-0 结论落地 16h」，是落地不是 Spike 本身）。
- **分析**：结论截止 v0.2，但工作量没有落点，AI 工时表与日历的「不低估」声明（08 §0/§7）在同一份文件内被反例；若 Spike 由某位工程师在既有行内「顺手做」，则该行估算实际包含了隐藏工作，需拆分。
- **要求**：在 08 v0.1/v0.2 WBS 给三项 Spike 各增一行（估计 AI 活跃工时与阻塞项），或注明并入哪一行并调整该行小时数；CP-0 的产出与 WBS 行一一对应。状态：**已关闭**（复审见 §4）。

### P2

#### D-R2-07（P2，工时对账）：F 表 vs 08 WBS 至少五处工时无法对平

- **位置与证据**（`07-feature-plan.md` ↔ `08-ai-delivery-plan.md`）：
  1. F-02 媒体 10h（§2 F-02 行）vs 08 K-2.0-05 视频/音频 8h（另 K-1.1-03 预览 22h 是否含媒体解码？需注明）。
  2. F-05 拖出 42h（缓存 12 + Win 16 + mac 10 + Linux/收尾 4）vs 08 K-1.1-04 26h + 基线缓存（v0.3 已含？未列）→ 38 vs 42。
  3. F-03 壳层 34h（Win 14 + macOS 12 + Linux 8）vs 08 K-0.3-01 30h + K-1.1-07 12h = 42h（至少 30 vs 34 本身不一致；若 K-0.3-01 已含 Linux 8+Win stub 14 = 22，则余 8h 为何要 30h，需拆解）。
  4. F-04 7z 编辑 40h（F-04 行「74（ZIP 34 @v1.1；7z 40 @v2.0）」、08 K-2.0-02 40h）vs 07 §3.4 工作量正文「ZIP 34 h（v1.1）+ **7z 26 h**（v2.0）」→ 26 vs 40。
  5. F-13 无障碍 14h（8+6）vs 08 K-0.3-05 14h（含 MOTW 4 + F-13 无障碍首测 + 高对比/100% /150% 首测）与 K-0.5-01 12h（MOTW 4 + F-13 无障碍/动效/高对比全量）→ MOTW 4h 在 K-0.3-05 与 K-0.5-01 各算一次？F-15 行「18（密码本 10 + MOTW 4 + keyring 4）」要求把 MOTW 作为 F-15 一部分单列，与 08 归到 K-0.3-05 的口径不同。
- **要求**：出一张「F 编号 → 07 小时 → 08 K 行 → 08 小时 → 差因（合并/后移/删除/笔误）」对账表（可放 REVISION §9.3 或 07 附录），并重算 v1.0/v2.0 合计（v1.0 826→652 的骨架需可复算）。状态：**已关闭**（复审见 §4）。

#### D-R2-08（P2，验收一致性）：FS 白名单宽于实测矩阵；FAT32/exFAT 的「先拒绝」理由与自身「无 hole-punch 流式任意点可 restore」矛盾

- **位置与证据**：`docs/design/03-security-and-formats.md:227` 与 `07-feature-plan.md:157` 写白名单「NTFS/APFS/ext4/btrfs/**XFS/ZFS** 普通目录+能力检测（属性/稀疏/hole-punch/元数据）」，而 `docs/analysis-a/hatchzip-analysis.md:321` A9 测试矩阵为「NTFS/APFS/ext4/btrfs（如可达）」——XFS/ZFS 未进验收矩阵。07:157 拒绝 FAT32/exFAT 的理由只写「**无 hole-punch 语义**」，但同文件 `:158` 写「首版不做 hole-punch 流式（v1.1 实验性整 unit）；无 hole punch 时整 unit 提交、任意中断点可 restore」，03 §3.11 同义——那 hole-punch 不是拒绝 FAT32/exFAT 的充分理由（不支持 hole-punch 只是走「整 unit」路径）。
- **要求**：白名单与 A9 矩阵对齐（XFS/ZFS 列为「待 S-14 验证后开放」或删），FAT32/exFAT 拒绝理由改为分配单元/崩溃一致性/无测试覆盖/FAT 簇大小与元数据限制（可保留 hole-punch 作为附加理由而非唯一）；S-14 的「拒绝条件测试」保留。状态：**已关闭**（复审见 §4）。

#### D-R2-09（P2，数字）：08 token 算术：1.5M × 1.43 = 2.145M，却写「≈2.0M」输入/h

- **位置与证据**：`docs/design/08-ai-delivery-plan.md` §7 token 表「输入/h：1.5M（DeepSeek 自动缓存命中后有效 ≈0.75M 当量）→ × 系数 1.43（评审/返工）→ ≈2.0M 输入/h」「输出/h：0.135M × 1.43 = 0.193M → ≈0.20M」。输出取整到 0.20 可接受；输入 1.5×1.43=2.145 写 2.0 是 -7%。全周期 1123 AI 活跃 h × 2.0M = 2.246B 输入，若按 2.145M 则为 2.409B，低估约 7%。
- **要求**：改为 2.15M 并同步全周期/月度汇总（或明确说明「2.0M 为保守取整、按 2.15M 上界校核」），并写明系数由 1.3 上调到 1.43 的实测依据（`docs/design/REVISION.md` 已记录 1.3→1.43 但请把实测来源链接到 08 脚注）。状态：**已关闭**（复审见 §4）。

#### D-R2-10（P2，现实性/条件预算）：纯 Rust 收敛的终局未写；G1 按设计自身证据很可能不达标

- **位置与证据**：`docs/design/06-dual-mode.md:318`（C-2 存疑：「sirocco 自述反推 zlib-rs 解码仅 51–80% libdeflate → G1≥95% 很可能不达标」）；`:187–201` G2 存疑（G2 需 ≥100%+）；G4 的 zstd+rust-backend 为 `0.0.1-prerelease.2`、B 指其编码侧清理未完成并寻求资助（2026-06-01 博客）、2027 Q1 GA 无一手核实（B DB-R2-13、`docs/analysis-b/review-notes-r2.md` §3）；`docs/design/08-ai-delivery-plan.md` v1.3（24h）、v2.0（50h）把「纯 Rust 为默认」列成必然路线。
- **问题**：文档没有写「到 v2.0 时 G1–G4 仍未达标」的最终结果——PR 是否永久保留为「一等但非默认」变体、是否继续投入解码基准（G1 每 minor 重跑）、v1.3/v2.0 的 24h/50h 预算是条件性的还是已计为沉没成本。06 §5.2 的「失败退路」只覆盖单代不达标（HP 维持），没有覆盖全代不达标；而 08 的对外口径把「一个二进制两种模式」当作既成事实（需区分「双模式架构既定」与「纯 Rust 默认既定」）。
- **要求**：06 §5 增一段「收敛终局」：分别在 G1/G2、G3/G4 到 v2.0 未达标时的产品状态、对外文案与后续投入；08 v1.3/v2.0 的 PR 相关行标注「条件：S-COD-x 达标；否则替换为对应退路工时」，并把「纯 Rust 默认」从路线图承诺降为条件目标。B 的日期问题请引用其原始快照并标注「未独立核实」即可，不要求 B 改。状态：**已关闭**（复审见 §4）。

#### D-R2-11（P2，架构清晰）：02 §2.1「hp 与 rust 互不依赖；同一构建只链接其一」与 06「HP 共享 lzma-rust2/bzip2/aes/crc32fast 实现」的代码归属未定义

- **位置与证据**：`docs/design/02-architecture.md` §2.1（「archive-codec-hp 与 archive-codec-rust 互不依赖；同一构建只链接其一」）；`docs/design/06-dual-mode.md` §3.1（archive-codec-hp 的 lzma-rust2/bzip2/aes/crc32fast「由 archive-codec-rust 与 HP 共享同一实现」；archive-codec-hp 依赖 archive-codec + 各 C crate）。
- **问题**：若 HP 要「共享 archive-codec-rust 的实现」，就须依赖该 crate——那么「互不依赖」不成立（即便只链接纯 Rust 模块不启用其 provider）；若复制代码则违反单一来源。需要明确：共享纯 Rust 实现抽成第三个 crate（如 `archive-codec-common`），或 HP 依赖 `archive-codec-rust` 仅取其纯 Rust 模块并保证不链接其 provider（「只链接其一」指 provider 而非 crate）。给出依赖图与 Cargo feature 写法（与 06 §4/§7 的建议兼容）。状态：**已关闭**（复审见 §4）。

#### D-R2-12（P2，范围/笔误）：07 §3.4「TAR 编辑走重写（可选，P1）」无表项/工时/AC；F 表 21 项却被 REVISION 称为「F-01..F-22」

- **位置与证据**：`docs/design/07-feature-plan.md` §3.4 提到「TAR 编辑走重写（可选，P1）」，但 F-04 行（`:36`）只覆盖 ZIP/7z，08 WBS 无 TAR 编辑行，00/01 无对应 AC；F 表实为 21 项（F-01..F-21）。`docs/design/REVISION.md` §9.1 写「F-01..F-22」。
- **要求**：删除「可选，P1」或补 F 项+工时+AC；笔误改 F-01..F-21。状态：**已关闭**（复审见 §4）。

#### D-R2-13（P2，表述强度）：「每算法最优」中 LZMA/BZip2/AES/Store 为 A 级自述、Brotli/LZ4 HP 仍未定

- **位置与证据**：`docs/design/06-dual-mode.md:13` 现时判断与 §4 表：LZMA/BZip2/AES/Store 的「已最优或持平」来自 crate 自述（A 级未复测）；Brotli HP 待 S-COD-5、LZ4 HP「lz4 1.28.1 或 lz4_flex 1.0.1」未定（`:166/:168`）；`docs/design/00-prd.md`/`README.md` 的表述可能被读成已定事实。
- **要求**：在 06 标题/摘要与 00/README 相关处改为「目标：每算法最优（以 S-COD 认证为准）」，并在 06 §4 表注「HP 绿=已定；黄=待 Spike；LZMA/BZip2/AES/Store 为自述待复测」。状态：**已关闭**（复审见 §4）。

#### A-R2-01（P1，安全协议）：`hatchzip-analysis.md:305` G5 的 fsync 顺序与设计 03 §3.11 / 07 §3.6 第 4 条不一致，A1 的 kill 点也缺该步

- **位置与证据**：`docs/analysis-a/hatchzip-analysis.md:305`：「写 part → **flush/fsync 文件与上层目录** → 回读校验 → 原子 rename 到最终名 → journal 原子记录 committed → 才截断归档」；`:318` A1 kill 点「选择/plan → 写 part → flush → 回读 → rename → journal → 截断 → 删归档」——**没有 fsync 上层目录**。设计侧：`docs/design/03-security-and-formats.md` §3.11 与 `docs/design/07-feature-plan.md:155` 的九步为「①写 part ②fsync file ③回读 ④rename ⑤fsync 上层目录 ⑥journal ⑦fsync journal ⑧truncate ⑨fsync 归档」。
- **分析**：A 的 G5 把「fsync 上层目录」放在 rename 之前，无法保证 rename 本身持久；随后 journal 的 claim 在崩溃后可能指向一个未落盘的最终名——「journal never claims a file before the file is durable」不成立。A1 的 kill 点缺 ⑤，则该崩溃窗口永远不会被测到（恰好是 D-R2-01 的窗口）。设计侧已采纳 A 的 G5 编号并声明「与 A §8 一致」（REVISION §9.3），所以必须由 A 修 A 文档，使三处一致。
- **要求**：G5 改为「写 part → flush/fsync 文件 → 回读校验 → rename 到最终名 → **fsync 上层目录** → 原子写 journal → fsync journal → 才截断归档 → fsync 归档」；A1 的 kill 点清单加入「rename 后、fsync 目录前/后」与「journal 写一半」（后者与 D-R2-01 的恢复规则联动，请在 A §8.4 用例中补「rename 后 journal 前」的期望行为：由设计定义，见 D-R2-01）。A2–A12 其余无需改。状态：**已关闭**（复审见 §4）。
- **附**：`hatchzip-analysis.md:215`「9 条公告 6 条与 in-place 相关」口径已核对为 6/9，保留。

#### A-R2-02（P2，阈值口径）：A4 的「峰值误差 ≤5%」与设计的「过报率 ≤10% 初值、以 S-14 为准」不一致

- **位置与证据**：`docs/analysis-a/hatchzip-analysis.md:321` A4「journal 中记录的预计/实际峰值误差在约定阈值内（如 ≤5% 且不出现负余量）」；`docs/design/07-feature-plan.md:158`「峰值预测必须 ≥ 实测（不低估），过报率 ≤ 约定阈值（初值 **10%**，以 S-14 为准）」；`docs/design/03-security-and-formats.md` §3.11 G7；`docs/design/02-architecture.md`（「峰值预测 ≥ 实测，过报率 ≤10% 初值，以 S-14 为准」）。
- **要求**：A 把 A4 的「≤5%」改为「过报率阈值由 S-14 标定（设计初值 10%）；不出现负余量（不低估）」，或注明设计采用 10% 的理由并保留 5% 为更严目标（二者择一，与 S-14 同文）。状态：**已关闭**（复审见 §4）。

#### B-R2-01（P2，证据更新）：`review-notes-r2.md` DB-R2-18 称 libzstd-rs-sys 许可「crates.io 未返回」，现已可由 crates.io 复核

- **位置与证据**：`docs/analysis-b/review-notes-r2.md` §3 DB-R2-18「BSD-3-Clause（Cargo.toml 自述，crates.io 未返回）」。评审员 2026-12-31 复核 crates.io API：`libzstd-rs-sys` 版本 `0.0.1-prerelease.2` 的 `license = BSD-3-Clause`（`https://crates.io/api/v1/crates/libzstd-rs-sys/0.0.1-prerelease.2`），同日复核 `sirocco 0.4.3 = MIT OR Apache-2.0`、`libdeflate_nrp 0.4.0 = MIT`。设计 REVISION §9.2 DB-R2-18 仍带「Cargo.toml 自述，[待验证]」。
- **要求**：B 把 DB-R2-18 的许可证据升级为「crates.io + Cargo.toml 双证已核（2026-12-31）」，以便设计去掉 [待验证] 并写入 06 §7.1 候选行（D-R2-05 第 4 条）。状态：**已关闭**（复审见 §4）。

#### B-R2-02（P2，闭环复核）：`review-notes-r2.md` §5 的「合入前需处理 DB-R2-01/02/12/13」是对 rev1 设计的结论，缺对 `docs/design@55b0ffc` rev2 的逐条复核

- **位置与证据**：`docs/analysis-b/review-notes-r2.md` §5「设计 06/07/08 的总体方向……合入前需处理 DB-R2-01/02/12/13，其余为精度与文案」；设计 rev2 `docs/design@55b0ffc`（REVISION §9.2）已有处置。其中 01/02 已实质修正；12 只落了 G 表与 C-2，未落 HP 候选与许可行（D-R2-05）；13 已落。B 未给 rev2 的关闭结论。
- **要求**：B 在 `review-notes-r2.md`（或 `REVISION.md`）新增「对 design@55b0ffc rev2 的复核」小节：逐条标 DB-R2-01..18 的关闭/未关闭（含 DB-R2-06 的披露处理、DB-R2-12 的许可行缺失），明确「合入前剩余」清单；评审员据此核销。状态：**已关闭**（复审见 §4）。

#### B-R2-03（P2，结论对齐）：B 结论「支持 F-08 修复 P1」与 07 F-08 的「有限修复 = P2 / v2.0」表面不一致

- **位置与证据**：`docs/analysis-b/review-notes-r2.md` §0 核心结论第 2 条/§1（支持 F-08 修复 P1）；`docs/design/07-feature-plan.md` F-08 行（「测试报告 P0/v0.3 + 有限修复 P2/v2.0」）与 §3.3「7-Zip 的修复由第三方工具提供；Bandizip 修复为 Pro-only ZIP 头修复、WinRAR 恢复记录 RAR 专有」。
- **要求**：B 补一句：其证据（修复为付费点/格式专有）是否与设计的更保守排期（P2/v2.0）相容，还是坚持 P1；如相容请直接写「P2/v2.0 可接受，P1 仅指能力优先级」。状态：**已关闭**（复审见 §4）。

---

## 2. 逐项核查记录（通过项）

| 核查点 | 结果 | 证据 |
|---|---|---|
| A HatchZip 事实与许可 | 通过 | 一手来源标注 A/B/C，未核部分（未逐行审计 203k 行、未跑 v0.2.1）在 §12 透明；GitHub API 复核 stars≈4.3k、license.spdx=Apache-2.0（单许可显示不否定 MIT+UNRAR）、pushed 2026-12-30 与 A 一致；6/9 公告关联见 `:215` |
| 低磁盘安全机制与门槛 | 部分通过 | G1–G12/A1–A12 与 A §8 逐条对应（REVISION §9.3）；先拒绝清单、信任锚、两步提交、终局闸门均在；**唯一缺口为 D-R2-01** |
| B 需求证据被 07 夸大 | 已修正 | 07 §0 第 2 条不再列「右键/拖放、包内改、拖出、预览」为高使用率/高呼声；新增 B §2.4 分级与付费差异点（07:131 补注）；预览/编辑/流式列为「付费差异点/公开信号弱」 |
| 平台实现路径是否被低估 | 部分通过 | 07 §3.5 给出 Win OLE IDataObject/CFSTR_FILEDESCRIPTORW、macOS NSPasteboard/NSFilePromiseProvider、Linux 缓存降级与失败退路；SPIKE-DRAG-1 在 05/06/08 有引用；**工时/版本缺口见 D-R2-02/04/06** |
| 旧 Won't 冲突澄清 | 通过 | 00/01/README/REVISION 记录「旧 Won't 的包内编辑、单 C 后端作废，由 07 §2/06 重述」；01 仅一处历史引用（`:183`）且 REVISION 有记录；旧 Won't 已不在现行条款 |
| AI 工时透明性 | 部分通过 | 08 写明 AI 活跃 h × 1.43 ↔ 小时 × 1.6 ↔ 日历 × 2.0；给出 16.5h/活跃日、144h/工作日、40h/周；校准点 M0/M1/每发布；token 系数有升级记录；**D-R2-04/06/07/09 需补** |
| 无产品实现代码 | 通过 | 三分支仅 `.md`/`.gitignore`；`docs/design` 无源码；`Cargo.toml` 仅作设计示例出现于文本 |
| 全库口径一致 | 部分通过 | 版本（D-R2-02）、G 阶段（D-R2-03）、工时（D-R2-07）、F 项数（D-R2-12）需统一；其余（路线图 v0.1–v2.0、in-place v1.1 PoC/GA v2.0、7z 写 v2.0、RAR 不做、F-01..F-21 与 08 版本映射）一致 |

---

## 3. 评审员独立核验（2026-12-31）

- crates.io API（`https://crates.io/api/v1/crates/<crate>`）：
  - `sirocco` 0.4.3：`MIT OR Apache-2.0`（updated 2026-12-27）——与 B/A 的候选许可判断一致，可用于 HP/PR 候选。
  - `libdeflate_nrp` 0.4.0：`MIT`（2026-11-30）——与 06 §5.2 G1 责任方描述一致。
  - `libzstd-rs-sys` 0.0.1-prerelease.2：`BSD-3-Clause`（2026-06-01）——crates.io 现在**有**返回许可，B 的「未返回」需更新（B-R2-01）。
  - `zstd-rs` 0.1.0：`MIT OR Apache-2.0`；`libbz2-rs-sys` 0.2.8：`bzip2-1.0.6`；`zlib-rs` 0.6.10：`Zlib`；`libdeflater` 1.27.1：`Apache-2.0`。
- GitHub API：`xevrion/hatchzip` → `stargazers_count=4301`，`license.spdx_id=Apache-2.0`，`created_at=2026-10-21`，`pushed_at=2026-12-30`；A 的 stars 4,297 与抓取时点差异在正常范围内；GitHub 单许可识别与 A 的 MIT+UNRAR 说明不矛盾。
- 说明：以上为评审员对关键外部事实的点状复核，不替代作者的一手证据链；未复核项（如 Trifecta dashboard 数值、Brotli/LZMA 自述 bench）仍按 B 的 [A]/[B] 标注与「待复测」处理。

---

## 4. 复审记录（按轮追加）

### 第 1 轮（2026-12-31，发出意见）

- 首轮意见发出：`review/r2-review.md` 本文件（commit 见 `git log review/notes`）。
- 通知：`send_message` → `analyst-a-r2`（A-R2-01/02 + §2 通过项）、`analyst-b-r2`（B-R2-01/02/03 + 通过项）、`architect-r2`（D-R2-01..13 + 通过项）。
- 要求：各作者在自己的分支修订并回复 commit；评审员复审后逐条核销（关闭/部分关闭/维持），全部 P0/P1 关闭后出定稿结论，再合入 dev（不碰 main）。

### 第 2 轮（2026-12-31，作者修订到达；复审设计 rev3）

- **A `@533a31f`（仅 `docs/analysis-a`：`REVISION.md`、`hatchzip-analysis.md`，+525 行级修订）**：A-R2-01 关闭——G5（`:305`）改为「写 part → flush/fsync 文件 → 回读逐字节/CRC-32 校验 → rename 到最终名 → **fsync 上层目录** → 原子写 journal → fsync journal → 才截断归档 → fsync 归档」；A1（`:318`）kill 点顺序同九步（含 rename 后、fsync 目录前/后）；新增 A1b（`:319`）与 §8.4.1（`:332–340`）「rename 后、journal 前」恢复用例（最终名校验相符 → 补记 committed 并继续；不符/不存在 → 不动文件转 recover 三选一）；A4（`:322`）改为「峰值预测 ≥ 实测（不出现负余量），过报率阈值由 S-14 标定（设计初值 10%，以 S-14 实测为准）」→ A-R2-02 关闭。另交 §8.6 确认回执（`:363–402`）：对照设计 `@55b0ffc` 03 §3.11 / 07 §3.6 逐条 ✅/⚠️/❌，指出 D-R2-01、D-R2-08 以及 G8/A5/A10/A11 的 4 项「未见明文」UI/验收细节（保留归档按钮直达普通解压、首屏预检所需/可用/预计峰值、取消 ≤1s 与 `.part` 残留可识别清理、与普通解压并发同归档/输出目录保护 + 无跟随句柄测试、`check` <1s）。
- **B `@0a99d5a`（仅 `docs/analysis-b/review-notes-r2.md`）**：B-R2-01 关闭——DB-R2-18（`:36`）许可证据升级为「crates.io `0.0.1-prerelease.2` + Cargo.toml 双证已核（2026-12-31），BSD-3-Clause，去 [待验证]」；B-R2-02 关闭——新增 §6「对 design@55b0ffc（rev2）的逐条复核」表（`:47–78`），逐条给出 DB-R2-01..18 关闭/未关闭与依据，并明确剩余项 DB-R2-12/18 许可行与候选、DB-R2-14 特性组合（后由设计 rev3 落盘，REVISION §9.5）；B-R2-03 关闭——F-08 结论与设计 P2/v2.0 排期相容（能力优先级 P1，排期 P2/v2.0），§6 同时确认 DB-R2-09/11 等关闭。B 指出「F-01..F-22」笔误已在 B 侧/设计侧修为 F-01..F-21。
- **设计 `@0c38380`（rev3，11 个 `docs/design/*.md`）**：D-R2-01..14 全部关闭，复核证据：
  - D-R2-01：03 §3.11（`:226–236`）写入 ⓪写前 intent（tmp→fsync→rename→fsync 目录）→ 写 `.part` → fsync file → 回读逐字节/CRC-32 → rename → fsync 目录 → 原子写 journal claim → fsync journal → 截断到批起点 → fsync 归档；recover R1（已 claim 且校验相符→保留）/R2（未 claim 但最终名存在：校验相符→补记 committed 后继续，不符→不动文件转三选一）/R3（未 claim 且不存在→按计划重做）/R4（intent 缺失→转三选一）；07 §3.6 第 4 条（`:155`）与 03 同序；第 6 条（`:157`）先拒绝清单含加密/链接/输出已存在/分卷/solid/SFX/路径穿越/保留名/ADS/折叠名/`.tuckvyn*`/unit>50% 可用/FAT32/exFAT；第 8 条（`:159`）recover 三选一；第 9 条（`:160`）A1b 文案；05 `:50` S-14 列 A1b 与「rename 后、journal 前 / journal 写一半」kill 点；01 `:183` AC-S-10 指向 A §8.4 A1–A12（含 A1b/§8.4.1）+ §8.3 G1–G12；A 回执 4 项细节（G8/A5/A10/A11）以明文落入 03 §3.11、07 §3.6 第 9 条、05 S-14 → **D-R2-14 关闭**。
  - D-R2-02：02 `:254`、03 `:277`、07 `:12`/§3.5 平台行、05 `:53`/`:18–19` 全部统一为「v1.1 流式（Win/macOS）；v1.0 仅缓存拖出」。
  - D-R2-03：06 §5.2 G1–G13「责任阶段」列（`:199–211`）改为 R0·v0.2（G5–G7、G11–G13）/R1·v0.4（G1、G2、G8）/R2·v1.0（G9、G10）/R3·v1.2（G3、G4）；06 §5.3 新增唯一映射表（`:220–242`：R1 v0.3–v0.4 判 G1/G2/G8；R2 v0.5–v1.0 判 G9/G10；R3 v1.1–v1.2 判 G3/G4；R4 只做默认切换、不判 G），`v0.6` 已删；08 §1 版本对照同步。
  - D-R2-04：08 新增 K-0.5-05（`:114`，Win11 Sparse MSIX + IExplorerCommand + 签名配合，18h）、K-0.5-06（`:115`，macOS Finder 扩展 SF-10，10h）；F-03 34→58h；00/01/README 工时同步。
  - D-R2-05：06 `:169` 与 `:170` HP Deflate 允许 sirocco（须 S-COD-1 更快 + fuzz + 第三方复现，基准固定 libdeflate 1.27.1）；06 §7.1（`:294–296`）三候选许可行齐（sirocco MIT OR Apache-2.0；libdeflate_nrp MIT + MSRV 1.100 冲突；libzstd-rs-sys BSD-3-Clause 双证已核 + Cargo.lock 钉死 + SBOM 标注 0.0.1-prerelease.2）；07 §3.1 固实包图片预览预算/耗时说明（K-1.1-02 行含「整块解压、按预算/耗时评估、默认不预览或明示约束+确认」）；07 §3.4（`:144–160`）写回安全对比（同目录临时新包 + 校验 + fsync + 原子 replace、不自动删旧版、不称编辑能力追平 Bandizip）；REVISION §9.5 逐条处置表与正文对应。
  - D-R2-06：08 新增 K-0.1-15（`:69`，SPIKE-COD-0，3h）、K-0.2-09（`:85`，SPIKE-EDIT-7Z 6h + SPIKE-DRAG-1 8h，共 14h）；CP-0/风险表与 WBS 行一一对应。
  - D-R2-07：07 §2.2（`:80–99`）新增 F↔K 对账表：F-02 24+8、F-03 58=K-0.3-01 30+K-0.5-05 18+K-0.5-06 10、F-04 34+40（07 §3.4 正文 7z 26h 笔误已改 40h）、F-05 38=12+26、F-07 12=8+4、F-08 26=8+18、F-09 28=20+8、F-13 18=10+8、F-15 14=4+10、F-17 0（另计）、F-18 72=48+24；F-01..F-21 共 21 项。评审员对 08 重算：v0.1 301（原 298 + K-0.1-15 3）、v0.2 128（原 114 + K-0.2-09 14）、v0.3 88、v0.4 52、v0.5 98（原 70 + K-0.5-05 18 + K-0.5-06 10）、v1.0 30 → 累计 697；v1.1 208→905；v1.2 62→967；v1.3 36→1,003；v2.0 165→1,168，全部与正文一致。
  - D-R2-08：03 `:227–229` / 07 `:186` 白名单 = NTFS/APFS/ext4/btrfs（能力检测通过才开放）；XFS/ZFS 须先纳入 S-14 实测矩阵并通过后才开放；FAT32/exFAT 拒绝理由改为分配单元/元数据/崩溃一致性未验证且不在 S-14 矩阵，无 hole-punch 仅为附加理由。
  - D-R2-09：08 §4.1–§4.3/§7 改为 2.15M 输入 / 0.19M 输出 每小时（1.5M×1.43、0.135M×1.43），v1.0 累计输入 1,498.6M / 未缓存 449.6M / 输出 132.4M，v2.0 累计 2,511.2M / 753.4M / 221.9M，合计复算一致。
  - D-R2-10：06 §5.3 终局口径（`:247`）+ C-9（`:359` 附近）：到 v2.0 仍未达标则保持 HP 默认、PR 长期可选、不设新默认切换日期；08 §1 v2.0.0 行（`:38`）写明条件目标、未触发不消耗预算；K-1.3-01/K-2.0-01 为条件触发；00/README 同步「条件目标、非时间承诺」。
  - D-R2-11：06 §2.1（`:33–41`）新增 `archive-codec-common`（lzma-rust2/bzip2/RustCrypto AES+ZipCrypto/crc32fast，纯 Rust，不含 C 绑定），依赖方向与 feature 写法见 06 `:122–150`；02 `:33`/`:73`、03 `:71`、04 `:304`、README `:26` 同步。
  - D-R2-12：07 §3.4 TAR 编辑「可选，P1」作废（`:149`：TAR 不支持条目级编辑，仅「转换为 ZIP/7z」）；F 项数 F-01..F-21。
  - D-R2-13：06 `:13` / `:165` 改为「目标选择/待 S-COD 认证」（LZMA/XZ、BZip2、AES、Store、CRC 仅 A 级自述）；00/README 同步；06 `:176` Brotli 待 S-COD-5、`:178` LZ4 备注待测。
- **本重复审新发现**（发 architect-r2）：**D-R2-15（P1）**——`00-prd.md:72` §6 仍写「lz4 读 v0.3；SFX 读 v0.5；分卷读 v0.3–v0.4、ZIP 分卷写 v0.4；7z 分卷写 v1.1」，与 01:55、07 F-09/F-10、08 K-2.0-05 矛盾；`05:52` 与 `05:77` 仍写「7z 编辑延后（v1.0 内后置或 v1.1）；ZIP 编辑…P0」，与 ZIP 编辑 P1/v1.1、7z 编辑 P2/v2.0 矛盾。**D-R2-16（P2）**——`00:106` H5 与 `00:111` H10/06 C-1 矛盾、`00:113` H12 SPIKE-DRAG-1 时点旧口径。**D-R2-17（P2）**——`02:181` 密码本 v0.4 与 v1.1 矛盾；拖放源所有权 03:278 / 07:170 / 08:131 不一致。**D-R2-18（P2）**——`00:11` rev2 行尾出现字面量 `` `n> **rev3…``（rev3 引用块被拼入同一行）。

### 第 3 轮（2026-12-31，rev4 复审：D-R2-15..18 关闭；新增 D-R2-19）

- **设计 `@bda52a4`（rev4，仅 11 个 `docs/design/*.md`，+59/−43）**：
  - D-R2-15 关闭：`00:75–76` 改为「有限结构修复 v2.0；lz4 读 v0.3（随核心）；SFX 读 v2.0；分卷读（ZIP/RAR/7z 多卷）与 ZIP 分卷写 v1.1；7z 分卷写 v1.2 仅评估」；`05:52` 与 `05:77` 统一为「7z 编辑延后（v2.0；spike 不可行则保持 P2 研究/不做）；ZIP 编辑不阻塞 v1.0（P1/v1.1）」；`05:78` SPIKE-DRAG-1 失败行改 Win/macOS 分别判定、v0.2 出结论；`05:44/47/48/49` S-COD-1/4/5/6 的 G 编号与门槛对齐 06 §5.2/§5.3（S-COD-1=G1–G2、S-COD-2=G3–G4、S-COD-4=G10、S-COD-5=G8–G9+G11–G13、S-COD-6 非门禁）。
  - D-R2-16 关闭：`00:110` H5 对齐 H10/06 C-1（zstd 0.14.6+rust-backend 候选≈C、编码侧清理未完成/预发布、ruzstd 1.4–3.5× 为 A 级自述、2027 Q1 无一手核实、G3/G4 待 S-COD-2）；`00:117` H12 改「SPIKE-DRAG-1（v0.2 出结论，K-0.2-09；v1.1 交付）」。
  - D-R2-17 关闭：`02:181` 密码本 v1.1（F-15 / K-1.1-06）；03 `:278`、07 `:170`、08 `:131` 统一「所有权归 `archive-platform-win/-macos` 的 `virtual_drag`（`IDataObject`+`IStream` / `NSFilePromise`），`desktop-cpui` 仅触发/进度/取消 UI 事件；若 SPIKE-DRAG-1 判定 CPUI `DragOut::virtual_files` 更优须三处同步改口径后再实施」。
  - D-R2-18 关闭：`00:11–15` 引用块拆行（rev2 行 11、空行、rev3、空行、rev4），无字面 `` `n `` 粘连。
  - 版本 bump：00/01/02/03/04/05/06/07/08/README 改 v2.0 rev4；REVISION §9.6（`:206` 起）逐条处置表 + 结论「仅旧口径清理，无范围/架构/工时/门槛变更」。
- **本重复审新发现**（发 architect-r2）：**D-R2-19（P2，追溯缺口）**——`06-dual-mode.md:205`（G7 行）与 `:236` 写 BZip2 的责任阶段为「R0 · v0.2（S-COD-3）」，而 `05-roadmap-and-testing.md:46` 的 S-COD-3 只覆盖「LZMA/LZMA2/XZ（G5–G6）」，方法只写 7z LZMA2/tar.xz，标准只写 G5/G6——G7 BZip2 在 05 无对应测试行（其余 G1–G13 均可落到 S-COD-1..5，唯独 G7 悬空；05:119 只有笼统「每算法基准」）。

### 第 4 轮（2026-12-31，rev5 复审：D-R2-19 关闭）

- **设计 `@f0c7746`（rev5，仅 4 个 `docs/design/*.md`：05/06/README/REVISION，+15/−6）**：
  - 05 `:46` S-COD-3 扩为「LZMA/LZMA2/XZ（G5–G6）与 BZip2（G7）：lzma-rust2 vs liblzma；libbz2-rs-sys vs libbz2」，方法补「tar.bz2/7z BZip2 对照 bzip2 1.0.8（libbz2-rs-sys）」，标准补「**BZip2 压缩/解压均 ≥100%（G7）**」，未达降级与 06 §5.3（`:236`）一致（HP 可启用 C libbz2 备选需许可审查，PR 保留纯 Rust 并标注）。
  - 06 `:358` C-3 依据列改「S-COD-3（含 G7）/5（v0.2，K-0.2-07）」；06 `:205`/`:236` G7 行未改（与 05 现口径一致）。
  - 05 `:3` / 06 `:3` / README `:4`/`:22` 升 v2.0 rev5；05 `:300` 修订行；REVISION §9.7（`:217–223`）处置表 + 结论「仅 G7 追溯对齐，无范围/架构/工时/门槛变更，可进入定稿」。→ **D-R2-19 关闭**。
- 复审方式：每轮 `git archive <commit> docs/design` 导出到 `.tmp/rN/` 逐行核对 + `git diff --stat` 文件清单（非 `.md` 为零）+ 旧口径检索（`v0.6|F-01\.\.F-22|可选，P1|密码本 v0\.4|v0\.4–v1\.0|内后置或 v1\.1|v0\.4 Win|v1\.0 macOS` 等，均无现行残留）；核对 05 S-COD 行与 06 G 表逐项对应。

### 第 5 轮（2026-12-31，定稿与合入）

- P0/P1 全关闭（1/1、7/7），P2 16/16 关闭。**设计定稿通过：`docs/design@f0c7746`（Tuckvyn v2.0 rev5）**。无阻塞遗留项；待验证项（S-COD/S-14 实测、C-1/C-2/C-3、Spike 结论、H1、S-13、法务与 A 级未复核数据）已写入假设表/门槛/退路与 CP 校准点，不阻塞定稿，后续阶段须在对应 CP 前闭合（见 §5）。
- 合入 `dev`：`docs/analysis-a@533a31f`、`docs/analysis-b@0a99d5a`、`docs/design@f0c7746`、`review/notes`（含本文件），全部无冲突；**`main` 未动**（`b3d740b`）。记录见 §7。

### 4.5 问题关闭总表（按编号）

| 编号 | 级别 | 归属 | 关闭依据（定稿快照/修订提交） | 状态 |
|---|---|---|---|---|
| D-R2-01 | P0 | 设计 | rev3 03 §3.11（`:226–236`）恢复 R1–R4 + A1b/G8/A5/A10/A11；07 §3.6 第 4/6/8/9 条；05 S-14；01 AC-S-10 | 关闭（`0c38380`） |
| D-R2-02 | P1 | 设计 | rev3 02:254 / 03:277 / 07:12、§3.5 / 05:53 统一 v1.1 | 关闭（`0c38380`） |
| D-R2-03 | P1 | 设计 | rev3 06 §5.2 阶段列 + §5.3 唯一映射表（`:220–242`）；v0.6 删除 | 关闭（`0c38380`） |
| D-R2-04 | P1 | 设计 | rev3 08 K-0.5-05 18h + K-0.5-06 10h；F-03 34→58h | 关闭（`0c38380`） |
| D-R2-05 | P1 | 设计 | rev3 06:169/170、06:294–296；07 §3.1/§3.4；REVISION §9.5 | 关闭（`0c38380`） |
| D-R2-06 | P1 | 设计 | rev3 08 K-0.1-15 3h（SPIKE-COD-0）、K-0.2-09 14h（EDIT-7Z 6 + DRAG-1 8） | 关闭（`0c38380`） |
| D-R2-07 | P2 | 设计 | rev3 07 §2.2（`:80–99`）F↔K 对账表 + 08 重算 697/905/1,168 | 关闭（`0c38380`） |
| D-R2-08 | P2 | 设计 | rev3 03:227–229 / 07:186 白名单与 A9 对齐；FAT32/exFAT 理由改为分配单元/元数据/崩溃一致性未验证 | 关闭（`0c38380`） |
| D-R2-09 | P2 | 设计 | rev3 08 §4/§7 改 2.15M / 0.19M、1,498.6M / 132.4M、2,511.2M / 221.9M | 关闭（`0c38380`） |
| D-R2-10 | P2 | 设计 | rev3 06 §5.3 终局口径 + C-9；08:38 条件目标、K-1.3-01/K-2.0-01 条件触发 | 关闭（`0c38380`） |
| D-R2-11 | P2 | 设计 | rev3 06 §2.1 `archive-codec-common` + `:122–150` feature 写法 | 关闭（`0c38380`） |
| D-R2-12 | P2 | 设计 | rev3 07:149 TAR 编辑作废；F-01..F-21 | 关闭（`0c38380`） |
| D-R2-13 | P2 | 设计 | rev3 06:13/165 认证状态；00/README「目标/待认证」 | 关闭（`0c38380`） |
| D-R2-14 | P2 | 设计 | rev3 A 回执 4 项（G8/A5/A10/A11）落入 03 §3.11、07 §3.6 第 9 条、05 S-14 | 关闭（`0c38380`） |
| D-R2-15 | P1 | 设计 | rev4 00:75–76；05:52/77（ZIP 编辑 P1/v1.1、7z 编辑 v2.0）；05:44/47/48/49 S-COD G 编号 | 关闭（`bda52a4`） |
| D-R2-16 | P2 | 设计 | rev4 00:110 H5、00:117 H12 | 关闭（`bda52a4`） |
| D-R2-17 | P2 | 设计 | rev4 02:181 v1.1；03:278/07:170/08:131 所有权统一 archive-platform | 关闭（`bda52a4`） |
| D-R2-18 | P2 | 设计 | rev4 00:11–15 引用块拆行（字面 `` `n `` 已拆） | 关闭（`bda52a4`） |
| D-R2-19 | P2 | 设计 | rev5 05:46 S-COD-3 纳入 G7；06:358 C-3 依据列；REVISION §9.7 | 关闭（`f0c7746`） |
| A-R2-01 | P1 | A | `533a31f` hatchzip-analysis.md:305（G5 九步）、:318（A1 kill 点含 fsync 目录）、:319（A1b）、:332–340（§8.4.1 恢复用例） | 关闭（`533a31f`） |
| A-R2-02 | P2 | A | `533a31f` hatchzip-analysis.md:322（A4：过报率阈值 S-14 标定、初值 10%、不留负余量） | 关闭（`533a31f`） |
| B-R2-01 | P2 | B | `0a99d5a` review-notes-r2.md:36（DB-R2-18 双证已核） | 关闭（`0a99d5a`） |
| B-R2-02 | P2 | B | `0a99d5a` §6 对 rev2 逐条复核（:47–78）；剩余项 DB-R2-12/18/14 由设计 rev3 落盘 | 关闭（`0a99d5a` + `0c38380`） |
| B-R2-03 | P2 | B | `0a99d5a` F-08：能力优先级 P1 与设计排期 P2/v2.0 相容 | 关闭（`0a99d5a`） |

---

## 5. 设计定稿结论

**通过（2026-12-31，reviewer-r2）**——设计定稿快照 **`docs/design@f0c7746`（Tuckvyn v2.0 rev5）**。

- **关闭情况**：P0 1/1 关闭；P1 7/7 关闭（设计 D-R2-02..06、D-R2-15；A-R2-01）；P2 16/16 关闭（设计 12、A 1、B 3），逐条依据见 §4.5。
- **关键定稿口径**：v1.0 = 日常基线 + 双模式（HP 默认），AI 活跃 697 h、日历低/中/高 14.0/18.0/25.0 周；v1.0 不含低磁盘 in-place、ZIP 编辑、流式拖出、分卷、SFX 读、MCP、便携、密码本、哈希清单（分别落 v1.1/v1.2/v2.0）。v2.0 累计 1,168 AI 活跃 h。低磁盘：v1.1 仅实验 PoC（`lowspace-poc` 独立 feature、默认不含、显式开启+二次确认）+ v2.0 GA 门槛（G1–G12/A1–A12/S-14 全过；未达则永久不做）。纯 Rust 默认为**条件目标**：最早 v1.3，否则 v2.0 评估；到 v2.0 未达标保持 HP 默认、PR 长期可选、不设新默认切换日期。每算法最优 = 目标，以 S-COD-1..6 同机复测认证为准；G1–G13 的判定阶段/版本/动作见 06 §5.3 唯一映射表。
- **假设与估算透明性**：AI 活跃 h × 1.43（评审/返工/重试系数，来自 1.3 上调的实测记录）；token 2.15M 输入 / 0.19M 输出 每小时（1.5M×1.43、0.135M×1.43）；日历换算 = AI 活跃 h×1.6 → 小时 ×2.0 → 日历（每活跃日 16.5h、每工作日 144h、每周 40h）；校准点 CP-0..CP-4 与 M0/M1/每发布回写，偏差 >25% 或 CP-3 剩余 >30h 触发范围回退（不压缩测试/安全）；v0.1–v2.0 逐版本工时/token/周数可复算（评审员独立复算见 §4 第 2 轮）。
- **不阻塞定稿的待验证项**（已写入文档假设/门槛/退路，实施阶段对应 CP 前闭合）：S-COD-1..6 同机基准（sirocco 0.4.3 / libdeflate_nrp 0.4.0 / zstd 0.14.6+rust-backend 0.0.1-prerelease.2 / lzma-rust2 / Brotli / LZ4 / AES）；S-14 安全实测（NTFS/APFS/ext4/btrfs；XFS/ZFS 待入矩阵）；C-1（Zstd 纯 Rust 2027 前不达标）/C-2（G1 存疑）/C-3（LZMA/BZip2/AES 仅 A 级自述）；SPIKE-COD-0/SPIKE-EDIT-7Z/SPIKE-DRAG-1 结论；H1 用户研究；S-13 证书签名；`rars`/UnRAR 与 `libbz2-rs-sys` 文本法务；Trifecta dashboard 等 A 级未复核数据不得当验收承诺。
- **合规/许可口径**：HP 默认 C 白名单（libdeflate 1.27.1 / zstd 1.6.0；brotli/lz4 按 S-COD-4/5 判定）；PR 零 C 编解码（`cargo tree` 断言）；候选许可 sirocco MIT OR Apache-2.0、libdeflate_nrp MIT（MSRV 1.100 与项目 1.93 冲突）、libzstd-rs-sys BSD-3-Clause（crates.io+Cargo.toml 双证；预发布须 Cargo.lock 钉死 + SBOM 标注）、libbz2-rs-sys 为 bzip2-1.0.6（纯 Rust 实现，法务确认待 S-11）；只借鉴 HatchZip 公开机制思想，不复制其代码/测试/文档文本，不引入其 UnRAR 路径；`rars` 过 S-10 四门槛前不得称「纯 Rust RAR 读取」，RAR 写入不做；Tuckvyn 商标检索为发布前待办。
- **范围/一致性**：00–08 与 README/REVISION 的版本口径（v0.1–v2.0、v1.1 流式、v2.0 SFX/有限修复/7z 编辑、ZIP 编辑 v1.1）、G 编号/判定阶段、工时（697/1,168）、F 项（21 项）与 token 汇总已一致；三分支仅 `.md`，无产品实现代码。复审中唯一新增的结构性问题是 D-R2-01（已在 rev3 关闭），此后各轮均为旧口径/追溯清理，未改范围、架构、工时或门槛。

## 6. 实现验收结论

本轮为研究/设计评审轮，无实现分支验收项。实现阶段按各开发分支另行评审（见后续记录）。

## 7. 合入记录

- **约束**：只合入 `dev`，**未合入、禁止合入 `main`**；`main` 仍为 `b3d740b`（`main` 只由 Lead 从 `dev` 合入）。
- **执行**：reviewer-r2，2026-12-31，临时 worktree `D:\Code\ZIP\.worktrees\dev-merge`（检出 `dev@52a339c`），逐分支 `git merge --no-ff`，**全部无冲突**（未触发「作者解决冲突 → 评审员复核 → 再合入」流程）：

  | # | 分支 / 快照 | dev 合入 commit | 变更摘要 |
  |---|---|---|---|
  | 1 | `docs/analysis-a@533a31f` | `4bb6108` | 3 文件 +525/−1：hatchzip-analysis.md 新增、competitor-analysis.md/REVISION.md 修订 |
  | 2 | `docs/analysis-b@0a99d5a` | `9b02ac4` | 3 文件 +445：feature-demand-and-rust-ecosystem.md、review-notes-r2.md、REVISION.md 新增 |
  | 3 | `docs/design@f0c7746` | `a347e20` | 11 文件 +1902/−566：06/07/08 新增，00–05/README/REVISION 修订 |
  | 4 | `review/notes`（含本文件最终版） | 合入提交见 reviewer-r2 交付报告（本文件无法自含其所在合并提交的 hash；合并后 `git log dev` 可见） | 评审记录/定稿结论/本合入记录 |

- **合入后核验**：`git diff a347e20 f0c7746 -- docs/design` 为空；`git diff a347e20 533a31f -- docs/analysis-a` 为空；`git diff a347e20 0a99d5a -- docs/analysis-b` 为空（dev 与三方定稿快照一致）；`dev` 历史 `52a339c → 4bb6108 → 9b02ac4 → a347e20 → (review/notes merge)`。
- **冲突处理记录**：无冲突；未改写任何作者文档/源码，未修改 `main`。
- **范围核对**：`docs/design`、`docs/analysis-a`、`docs/analysis-b` 仍只有文档（`.md` 与 `.gitignore`），**无产品实现代码**；dev 上原有 Lead 文档（`docs/00-final-overview.md`、`docs/README.md`、根 `README.md`）未被改动。
