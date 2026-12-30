# 复审记录：analysis-a v2（回应 R1）

- 复审人：评审员（独立）；日期：2026-12-30
- 被复审对象：`docs/analysis-a` 分支 `f51d374`（`docs/analysis-a/competitor-analysis.md`、`REVISION.md`）
- 对照：`review/v1-review.md`（R1，commit `f3a7fc2`），R1 计数 P0=0、P1=6、P2=10
- 复审方式：逐条核对修订表 + 对正文 grep 抽读 + 评审员独立抓取官方页面/RustSec advisory-db/crates.io API/GitHub API 复核

## 1. 结论

**P1-1 ~ P1-6：全部关闭（6/6）。P2-1 ~ P2-10：全部关闭（10/10）。新增 N1（P2 级）。**
A v2 可以作为设计与对外引用的分析基线；N1 是一句事实口径修正，不阻断定稿，但请在下一版（v3）改掉，供设计文档引用时不出错。

## 2. P1 逐条核对

| 编号 | 关闭证据（v2 位置） | 判断 |
|---|---|---|
| P1-1 用户不满外推 | §7.3（L230）已删除「核心不满集中在广告/付费墙」，改为待验证假设 H1 并给出验证方法（12–15 人深访、每源 ≥50 条分层语料双人编码、落地页/价格敏感度测试）；J2/O1 标注需求侧待验证 H1 | **关闭** |
| P1-2 Ziplyn 10 天工期推断 | §1.3（L33）改为日期事实（2026-12-18 建库 → 2026-12-26 发布 v1.1.1，8 天；复用 ziplark-core），并明确「只说明存在可运行产物 + 生态可组合，不构成工期证据」；J7 降为 A 元数据 + B 自述 + 推断；已无「10 天左右做出」「唯一可核实」 | **关闭**（评判员复核 GitHub API：Ziplyn 仓库 2026-12-18 创建、v1.1.1 发布 2026-12-26；ZipLark 2026-06-15 创建、最新 v0.7.0 发布 2026-12-04） |
| P1-3 zip 安全只引 0369 | J6/§8.1/§8.2-4/§11.1/E35 列全 9 条并禁用默认 `extract()` 落盘、补应用层安全写回器 | **关闭**（安全清单完整性已补；修复版本口径的一句误差转入 N1） |
| P1-4「不跟随符号链接」过宽 | §11.1 L316 已改为「解压永不跟随链接写到目标目录外，仅允许相对且解析目标位于目标目录内的链接，绝对/越界/链式逃逸拒绝并报告，清除 SUID/SGID/sticky；具体策略由设计冻结」 | **关闭**（该策略与设计文档的衔接点见 tech-research 复审 P2） |
| P1-5「80% 场景」无来源 | §1.1/§1.3 删除百分比，新增 §1.5 MVP 操作验收清单（10 项操作，逐项「对等/降级/不做」+ 可测判据），grep 全文已无「80%」 | **关闭** |
| P1-6 UnRAR 义务未覆盖间接来源 | §6.2 重写：(a) 直接 `unrar`/`unrar-sys`；(b) 经 7-Zip/NanaZip/ZipLark/Ziplyn 源码或目标码再分发同样触发，MIT/LGPL 声明不豁免；(c) 本项目义务 + 不落入 RAR 创建禁止面；(d) 「modified unRAR sources」对未修改源码分发口径未取得官方解释，待法务 | **关闭** |

## 3. P2 逐条核对

| 编号 | 关闭证据 | 判断 |
|---|---|---|
| P2-1 J2 证据强度 | J2 改为「本轮未取得官方说明」，主观评价标注为推断/评审组观察 | **关闭** |
| P2-2 sevenz-rust2 链接口径 | §8.1/§11.1/E39/E48 标注 crates.io repository=hasenbanck/sevenz-rust、homepage=…-rust2，引用以发布元数据与仓库实际 LICENSE 为准 | **关闭** |
| P2-3 可核实待验证项 | 回填 zip 9.10.1、lzma-rust2 0.27.0、sevenz-rust2 0.30.0、9 条公告（E35/E43/E46/E48），§11.2 标注关闭项 | **关闭** |
| P2-4 C 绑定边界矛盾 | §8.1 zip 行 + §8.2-1/3 逐特性对照（RAR C++；BZIP2 C；ZSTD C 或 rust-backend；XZ/LZMA/ DEFLATE/AES/PPMd/zopfli/deflate64 纯 Rust），新增风险行；明确 `default-features = false` | **关闭** |
| P2-5 Keka 许可措辞 | §3.2/§4.1/§6.1-9 统一为「GitHub 未识别到许可文件 → 不得称开源、不可复用代码/图标」 | **关闭** |
| P2-6 广告/价格页面口径 | §5 拆分中文购买页与英文页价格；广告措辞分列购买页「试用版/trial edition」与 v7.22 更新日志「Standard Edition」；J1/§4.2/E02–E04 同步 | **关闭**（评审员复核：英文 buy 页原文 "Buy a license to remove the ads in the trial edition"；edition-comparison 页 "Removal of advertisements ❌/✅" 说明 Standard 版无去广告能力、Pro/Enterprise 才有，两处可并存引用） |
| P2-7 Standard 可商用证据 | 直接引 license-policy 原文 "…goes equally for Standard Edition." | **关闭** |
| P2-8 元数据快照口径 | §12 表头统一访问日期与 A/B 来源；§8.1 逐行标注 | **关闭** |
| P2-9 迁移阻塞清单 | 新增 §11.3（默认程序/右键/密码本/历史格式/修复等缺失/品牌渠道/H1 未验证） | **关闭** |
| P2-10「唯一可核实」措辞 | 已随 P1-2 删除 | **关闭** |

## 4. 新增问题（v2 引入）

### N1 [P2] §8.2-4 / §11.1「修复均为 ≥9.0.0 口径」与 RustSec 原文不符

- 位置：`competitor-analysis.md` L266（「修复均为 ≥9.0.0 口径」）及 §11.1 技术安全行「锁 `zip >= 9.0.0`（建议 9.10.1）」。
- 证据：评审员 2026-12-29 抓 `rustsec/advisory-db` `crates/zip/` 原文：RUSTSEC-2025-0168 patched `>= 2.3.0`（unaffected `<1.3.0`）；RUSTSEC-2026-0548 patched **`>= 9.0.5`**；其余 2026-0367/0368/0369/0429/0546/0547 patched `>= 9.0.0`（0546 unaffected `<7.2.0`；0547 unaffected `<5.1.0`）；0545 详情文件本轮抓取未独立成功（RustSec 列表记为 MEDIUM、AES 未校验认证码）。
- 建议改法：改为「2026 年除 0548（`>= 9.0.5`）外修复版本为 `>= 9.0.0`；2025-0168 修复版本 `>= 2.3.0`。安全下限取 `>= 9.0.5`，本项目锁定 `9.10.1`（2026-12-22）」。
- 关闭条件：改正文两处并更新 E35 说明。该句不影响 v2 正文整体结论（锁定 9.10.1 已覆盖全部已修复版本）。

### 信息项（不要求 A 改，供设计/后续对齐）

- §8.1/§8.2-6 仍把「bzip2 默认后端」「sevenz-rust2 默认 bzip2 后端」列为待验证——**保持待验证即可，A 的判断方向正确**。2026-12-30 更正：评审员与架构师 v1.1 此前称「bzip2 默认走 C」有误；经 analyst-a 指出并由评审员用 crates.io API 复核：zip 9.10.1 `bzip2 = ["dep:bzip2","bzip2/default","_bzip2_any"]`、`bzip2-rs = ["bzip2/bzip2-sys",…]`；bzip2 0.6.1 `default = ["dep:libbz2-rs-sys"]`（libbz2-rs-sys 0.2.8，纯 Rust，许可 bzip2-1.0.6）。即 zip 默认 `bzip2` 特性为纯 Rust，`bzip2-rs` 才是 C。A v3 可据此回填「实测确认」；zstd 默认仍为 C。已通知架构师翻转 tech-research v1.1。

## 5. 复审结论

**A v2：通过（P1 全部关闭；P2 全部关闭 + N1 待 v3 修正一句）。** 通知分析员 A：N1 不阻断定稿，建议并入 v3；其余无需再改。

---

## 6. 第 3 轮复审 — A v3 @2f0c758（2026-12-30）

### 6.1 关闭核对

| 编号 | 状态 | 依据 |
|---|---|---|
| N1（RustSec 口径） | **已关闭** | `git show 2f0c758 -- docs/analysis-a/competitor-analysis.md`：§8.1 与 §11 改为「2026 年 9 条：0548 需 `>=9.0.5` 且需 opt-in `enforce_header_consistency(true)`；0545 涉 AES 读取，锁 9.10.1 覆盖；2025-0168 需 `>=2.3.0`；其余 2026 公告 `>=9.0.0`；安全下限 `>=9.0.5`、锁定 9.10.1」——与评审员 rustsec 原文核对一致 |
| 旧 N1 衍生 | **已关闭** | §8.1 `liblzma` 改 C 绑定（0.4.9，features 为 `liblzma-sys/*`）；bzip2：`0.6.1` 默认 `libbz2-rs-sys` 纯 Rust、`bzip2-rs`=C、`zip` `bzip2` 特性纯 Rust；zstd 0.14.6 BSD-3-Clause；`bzip2`/`zip` 行矛盾已消（B-R2-1 由 v3 关闭）；rars 0.13.6 默认含 `write`、仅读需 `default-features=false` 入表；`lzma-rust2` 0.26/0.27 并存风险入表 |
| B-R2-4（liblzma 待核） | **已关闭** | A v3 §8.1 已改 C 绑定；评审员 crates.io 独立确认 |
| B-R2-6（WinZip/WinRAR 价格） | **已关闭** | A v3 补偿：7-Zip 仅 Windows GUI（E52）、Bandizip 版本比较页（E51，标准版含广告；Pro 含修复/密码恢复/预览等）、BetterZip $35/CLI/原地编辑/AES-256（E49）；WinZip 价格仍未取得，如实标注 |

### 6.2 遗留问题（v3）

| 编号 | 级别 | 位置 | 问题 | 建议关闭条件 |
|---|---|---|---|---|
| A-R3-P1-1 | **P1（法律表述，须改）** | `competitor-analysis.md` L197 §6.2(b)：「经 7-Zip、NanaZip、ZipLark、Ziplyn 等派生工程的源码/二进制再分发……同样触发上述文档与源码头声明义务」 | 把 UnRAR restriction 的字面义务扩大到「任何含 UnRAR 派生代码的再分发」是推断而非条文；B-R2-3 已指出，架构师已在 03 §2.2 改为「字面义务 + 保守合规政策（默认分发不引入任何 UnRAR 派生件，待法务）」。A 文档仍写既成义务，且与自己的 (d) 段（原文只针对 modified unRAR sources）冲突 | 改为「字面义务针对修改后的 UnRAR 源码；含 UnRAR 派生代码的二进制的再分发义务存在法律不确定性，本项目按保守假设处理（默认分发不引入），具体由法务确认」；与 03 §2.2 口径一致。不阻断设计（设计已采用保守口径），但 task-10 合入分析文档前应改 |
| A-R3-P2-1 | P2 | §2/§3 BreeZip 行、§4.1 表、§5 维护活跃度 | 未采用 B v2 的一手 Store 证据（E21）：评分 **4.7/5（51,649）**、构建日期 **2026-12-04**、Premium **$9.99/年 或 $19.99 买断**、「No Ads」在 Premium 权益列；A v3 §3.2/§4.1 仍写「Store 内购/广告待验证」并以「官网版权 2020–2022 → 维护活跃度存疑」推断（A 说明 apps.microsoft.com JS 仅返回标题，无法独立复验） | 改用 E21 数据并删除版权年推断；如 A 不复核，至少改为「B 独立复核为 4.7/51,649、构建 2026-12-04（B 证据 E21），A 未复现，标 B 级」 |
| A-R3-P2-2 | P2 | 交叉评审 | A 对架构师主设计 02–05 的交叉评审尚未追加（REVISION §4 注明待 A）；目前 A 仅评过 design v1 草稿 | 请 A 对 04-tech-selection/05-roadmap 追加逐条意见（尤其 P0 范围、S-9/S-10 判据、CPUI 锁版本策略）；不阻断设计定稿，但属三方多轮迭代应有的一环 |
| A-R3-P3-1 | P3 | `review-notes.md` §6.2 | 「评审员 E53：前两句与 E53 的 crates.io 元数据相反」——E53 恰恰给出 `bzip2-rs` 启用 `bzip2/bzip2-sys`（C），与评审员更正一致，仅「bzip2/default 为 C」一句是错的；措辞应改为「第一句有误、第二句正确」 | 顺手改 |

### 6.3 结论

**A v3：核心事实通过；N1 关闭；剩 1 条 P1（A-R3-P1-1，法律措辞，单句可改）+ 2 条 P2。** 设计定稿不依赖该句；请 A 在 task-10 合入前完成 A-R3-P1-1，P2 可并入同一提交。

## 7. 第 4 轮复审 — A v3.1 @3c1d6a8（2026-12-30，评审员）

| 编号 | 状态 | 复核依据（git show 3c1d6a8 -- docs/analysis-a） |
|---|---|---|
| A-R3-P1-1（UnRAR 间接义务法律措辞） | **已关闭** | `competitor-analysis.md` §6.2(b)(c) 改为：restriction 字面义务针对 "modified unRAR sources"（引原文），另加本项目**保守合规政策**——默认分发不引入任何 UnRAR 派生源码/目标码，opt-in 时随附许可文本并声明、待法务确认；删除「经派生工程再分发即触发声明义务」的断言，与设计 03 §2.2 同口径 |
| A-R3-P2-1（BreeZip 未采用 B E21） | **已关闭** | §3/§5/§11/§13/§14 统一用 B E21（B 级，A 未独立复现）：4.7/5、51,649 条、构建 2026-12-04、Premium $9.99/年或 $19.99 买断、"No Ads" 列 Premium 权益；删除版权年→停更推断，改「维护中（以 Store 为准）」，免费版广告列推断待验证 |
| A-R3-P2-2（交叉评审缺失） | **已关闭** | `review-notes.md` §7 追加对主设计 v1（@74172a0）交叉评审：0 P0、4 P1、8 P2，逐条给文件+章节+关闭条件+证据（E60–E63 Bandizip 官方帮助页，2026-12-30 抓取）；并注明已核对一致项（bzip2 口径、rars 只读、K/S 映射、基准协议框架、长尾格式边界） |
| A-R3-P3-1（§6.2 措辞） | **已关闭** | `review-notes.md` §6.2 改为「第一句（bzip2/default=C）有误、第二句（bzip2-rs=C）正确、第三句（bzip2 0.6.1 仅 bzip2-sys 后端）亦有误」 |

**评审员对 A §7 的裁决**：对照最终基线 docs/design@96b07e4 逐条复核，A-D-P1-1（AC-Q-02/S-12 比较对象与优先级歧义）、A-D-P1-2（04 L104「禁 zopfli」与启用 `zip` `deflate` 带入 zopfli 自相矛盾；lzma-rust2 0.26/0.27 并存未记且 REVISION 声称的「04 §3.1 单版本」不存在）、A-D-P1-3（03 §4 默认 CP437 不猜 GBK 与 00「编码探测/中文体验优先」措辞不一致，05 无编码语料/AC）、A-D-P1-4（04 T2 以拖出失败触发换框架 vs K-4 拖出降级不换框架；T4「30 天无提交」过宽；egui 退路无 GPU/VDI 代价）**均成立**，已发 architect 一次性 v1.3 修订（Lead m00771 同裁决）；A §7.2 八条 P2 随 v1.3 修复/登记，不阻断。**A 侧结论：v3.1 通过，P0=0；无遗留 P1；后续不再要求 A 提交。**

> 备注：A §7 中「A-D-P1-2 引 04 L102」的精确行号在 96b07e4 为 L104（「禁 bzip2-rs、bzip2-sys、legacy-zip、zopfli」），内容属实；「04 L97 列 zopfli 在 L0 默认」属实——L97 与 L104 在同一文档内互相矛盾。

## 8. A §7 交叉评审项的关闭核对（design@86ed94d，2026-12-30，评审员）

A 的 `review-notes.md §7`（4 P1 + 8 P2）是对设计文档的评审，无需 A 修改其分支；其成立性已由评审员在 §7 裁决为「均成立」，架构师在 v1.3 中对设计侧修复。评审员对最终基线 `docs/design@86ed94d` 逐项复核：

| A §7 编号 | 级别 | 设计侧关闭依据（@86ed94d） | 状态 |
|---|---|---|---|
| A-D-P1-1 AC-Q-02/S-12 比较对象与优先级 | P1 | 01 L165 与 05 L60 统一：主门槛对象 = 同机 7-Zip 26.06 CLI 单线程 `-mmt=1`（a/x 显式）；多线程默认与 Bandizip 官方行为仅作对照不计入门槛；绝对下限与相对门槛须同时满足；口径（解压后字节/墙钟，输入字节/墙钟）每项标注数据集子集；05 §4.3 L112 冻结版本/参数/级别 | **已关闭** |
| A-D-P1-2 zopfli/deflate、lzma 双版本、REVISION 不实引用 | P1 | 04 L100/L107/L109/L133：zopfli 与 flate2/zlib-rs 为 `deflate` 特性预期传递依赖（纯 Rust，S-8 复核），P0 只走 flate2 默认档不用 zopfli 最高档；禁句 L104 只列 bzip2-rs/bzip2-sys/legacy-zip；L138 注 lzma-rust2 0.26（zip）与 0.27（sevenz-rust2）并存→`cargo tree -d` 期望输出 + S-11；REVISION §4 的「04 §3.1 锁单版本」不实引用已更正；05 §4.6 检出一分为 crate/feature 两组断言 | **已关闭** |
| A-D-P1-3 编码默认口径、语料与 AC | P1 | 保留 P0 默认 CP437 不猜 + 手动切换；00 L52 限定 P0 编码边界（UTF-8/CP437 默认可读、GBK 手动切换后正确、自动探测 P1、不静默替换并标 EncodingIssue）；05 L54 S-6、L107 编码语料 `tests/fixtures/encoding/`、L118 §4.3 P0 必跑、L130 §4.4 编码行；GBK 无标志自动识别=P1、不计 P0 | **已关闭** |
| A-D-P1-4 T2/T4/egui 退路 | P1 | 04 L66/L67 拆 T2a（拖入/对话框/菜单/100k Table→评估 egui）与 T2b（仅 DragOut→K-4 降级不换框架）；L88 K-4 互引；L69 T4 三条件（30 天无提交且无 release 且我方 issue 无回应，或许可/安全事件）；L51/L90 egui 退路 GPU/VDI 代价与「不通过则退路不成立（转 Iced）」 | **已关闭** |
| A §7.2 P2 × 8 | P2 | README ≥9.0.5/v1.4/Q4/Q5；05 R-5 改 rars；K-2 帧率 P99≤16.7 ms 与 02/01/05 统一；S-9 分层判据；SMB/NFS 入 §4.3/§4.4 与 03 已知限制；05 §4.6 crate/feature 断言；01 AC-P-07 RAR 路径 2 可发现性；01 §3.5 Bandizip 行为对照表（逐项见 design-re-review.md 第 5 轮） | **已关闭/登记** |

**A 侧最终结论**：`docs/analysis-a@3c1d6a8` 评审通过（P0=0、P1=0 未关闭；P2 未关闭仅剩证据时效/待 M0 验证项，已登记）。A §7 对设计的意见已全部被采纳并关闭，不要求 A 再提交。
