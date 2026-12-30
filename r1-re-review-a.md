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
