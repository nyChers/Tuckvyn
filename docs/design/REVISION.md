# 修订记录（docs/design 分支）

> 分支 `docs/design`，worktree `D:\Code\ZIP\.worktrees\design`，基线 `dev`。本文件逐条记录每轮评审意见的处理状态；只记录设计文档变更，不含产品代码。
> 最后更新：2026-12-30（v1 → v1.1 修订轮，回应评审员 `review/v1-review-design.md`@1084d13、`review/tech-research-review.md`@1084d13、分析员 B v2 `review-notes.md`@c22fa4f、分析员 A v3 @2f0c758 与 Lead 转述意见）。

## 1. 提交历史

| 提交 | 内容 | 文档状态 |
|---|---|---|
| `5e3cb09` | tech-research v1.0（CPUI 评估、库矩阵、7z/RAR 边界、Spike 清单） | tech-research v1.0 |
| `3908823` | 设计索引 + analysis-review v1（对 A v2/B v1）；tech-research v1.1（zip 9.10.1 默认特性更正） | tech-research v1.1 |
| `1d9d5a1` | PRD（00-prd.md）与 MVP/验收（01-mvp.md）v1 | 00/01 v1 |
| `bcb1c9c` | tech-research v1.2：`zip >=9.0.5`；`bzip2` 0.6.1 默认 `libbz2-rs-sys`（纯 Rust）；链接口径；rars 四门槛；0545/0548 核实 | tech-research v1.2 |
| `3a38ccc` | tech-research v1.3：补 0545/0548 原文、rars 禁 `write`（`default-features=false`）、RAR 硬门槛与路径 2 | tech-research v1.3 |
| `76855e4` | 02-architecture + 03-security-and-formats v1.1（bzip2 纯 Rust、全阶段拒绝链接、rars 四门槛、TOCTOU 重写） | 02/03 v1.1 |
| `c83df27` | 00/01/02/03 v1.1 完成版：吸收 D-P1-1…7 与 D-P2 全部可条款级修订 | 00–03 v1.1 |
| （本轮） | 04-tech-selection、05-roadmap-and-testing、REVISION、analysis-review 追加复审；03/00/01 收口 B 系列余项 | 00–05 v1.1 + REVISION |

**文档清单**：`README.md`（索引）、`00-prd.md`、`01-mvp.md`、`02-architecture.md`、`03-security-and-formats.md`、`04-tech-selection.md`、`05-roadmap-and-testing.md`、`tech-research.md`、`analysis-review.md`、`REVISION.md`。

## 2. 对评审员设计评审（D 系列）的处理

### 2.1 P1（7 条，全部已修）

| 编号 | 问题 | 处理 | 落点 |
|---|---|---|---|
| D-P1-1 | bzip2 事实错误扩散（把 bzip2 当 C 后端、pure-rust 档降级 bz2） | 全局改口径：默认 `bzip2` 0.6.1 = 纯 Rust（`libbz2-rs-sys`）；`bzip2-rs` = C，禁用；**标准构建 C 后端仅 zstd（+ opt-in unrar/7z C++）；pure-rust 档仅关 zstd，保留 bz2**；两档显式 zip 特性清单；`libbz2-rs-sys` 许可 bzip2-1.0.6 待法务确认 + NOTICE；H7、AC-P-04、风险表、能力矩阵同步 | 00 §6 H7；01 §2.1/§3 #2/AC-P-04；02 §1.5/§2.1/表下注；03 §1 Bzip2/tar.bz2/单流 bz2 行、§1.1、§5.1；04 §2/§3/附录 A |
| D-P1-2 | 安全路径 TOCTOU：只做前置 `symlink_metadata`，无写入期 no-follow；"回滚"与"逐条 rename、已完成保留"冲突 | 选定方案：**私有暂存根（`$TMP/kestrel-tasks/<task_id>/`，自有 owner 标记文件）+ 句柄相对 no-follow 写入（`openat`/`O_NOFOLLOW|O_DIRECTORY`/`renameat`；Windows `FILE_FLAG_OPEN_REPARSE_POINT` + 校验 reparse tag）+ 提交段逐条 rename**；前置校验只做快速失败、不提供 TOCTOU 保护；写入期保护来自内核 no-follow 语义。措辞改为"提交前失败删临时根、目标旧文件不变；提交阶段失败已提交条目保留并报告，不声称整任务回滚"；增加预置符号链接父目录/并发替换/提交中途强杀样本 | 03 §3.1(4)/§3.2/§3.5；02 §3/§7；01 AC-S-06；05 §4.4 |
| D-P1-3 | 01 验收不可执行/冲突（互读 100% 无环境；日志 vs 显示名；拒绝或改名；7z AES 条件；AC-S-08 锁不可判定） | (1) 兼容矩阵执行表：产物跨平台生成、Windows 参考 VM 固定版本验证（7-Zip 26.06、Bandizip 8.03、WinRAR 7.30 仅 RAR P1 夹具）；(2) 统一：**日志默认 info 不记文件名/路径/密码/卷标**（只记 task id/格式/计数/错误码/耗时，文件名仅 debug 且经脱敏）→ 改 02 §4.2/§8 与 AC-P-03 一致；(3) 冻结拒绝规则：路径穿越/绝对路径/含 Windows 保留名或非法字符/ADS/链接一律**拒绝并报告，不改写**，确定性可判定；(4) 7z AES-256/固实 P0 写入标注 **S-9 条件**（不过则降级 P1）；(5) AC-S-08 改为确定期望：同目标并发任务由**单实例任务队列串行化**（S-7）；若 S-7 失败→跨进程文件锁提前到 P0，期望"第二个进程取得锁失败并给出明确提示，不写目标" | 01 AC-F-01/02/04、AC-P-03、AC-S-03/08；02 §4.2/§8；03 §3.1/§3.5；05 §4.1/§4.2 |
| D-P1-4 | P0 验收未覆盖 P0 读承诺（ZIP XZ/PPMd/AES-128；7z BZIP2/PPMd/DEFLATE/LZ4/ZSTD 读） | 03 §1.2 给出"格式×方法×加密×P 级×AC 编号"总表；每条 P0 读方法配 1 个外部工具样本 + 1 个损坏样本；AC-F-02 补 XZ/PPMd/AES-128；7z 读方法按 S-9 验证定 P0/P1（未证即降级并同步 03 表）；`AE-1`（WinZip AES-128）并入本条 | 03 §1/§1.2/§1.3；01 AC-F-02/04、§7 表；05 §4.3 夹具清单 |
| D-P1-5 | 04/05/REVISION 未提交、02/03 未提交、交叉引用无法核对 | 02/03 已提交 `76855e4`；00–03 v1.1 `c83df27`；本轮提交 04/05/REVISION 与 03/00/01 收口 | 本文件 §1 |
| D-P1-6 | rars 门槛缺许可/来源（H4/03 §2.2/05 S-10） | rars 四门槛写入 00 H4、01 §2.1/§8、03 §2.2、05 S-10：①**兼容性**：对 UnRAR 参考集（RAR4/RAR5、普通/固实、ZipCrypto/AES 加密头、分卷、Unicode 名、链接）N≥300，解压 ≥99% 归档零静默错误、字节级一致、无 panic/越界；②**许可与来源**：crate LICENSE 与仓库 LICENSE 一致、提交者/来源可追溯、声明非 UnRAR 派生并经源码比对；③**纯 Rust 验证**：`cargo tree -e features` 无 C/C++ 构建依赖、可复现构建、明确 `default-features=false` 禁 `write`；④**法务/专利**：RAR 专有算法，取得法务对"rars 独立实现可分发、RAR 只读边界、不提供 RAR 写入"的书面签署。通过前不得称"纯 Rust RAR 读取"；任一未过转路径 2（opt-in `unrar`，不进默认分发，须法务签字），不得静默砍掉 RAR | 00 H4；01 §2.1/§8；03 §2.2；05 S-10 |
| D-P1-7 | 范围/定位矛盾（P0 称"可替代 Bandizip 日常使用"但 RAR/右键在 P1；单流分级；7z 写入无 S-9 条件） | P0 = 面向中文用户的**基础 MVP**（ZIP/TAR/7z 读写 + gz 单流 + 安全默认）；**P0+P1 达到"替代 Bandizip 日常使用"**（加 RAR 只读 + 右键/关联 + 预览/拖出/批量），并列为待用户验证假设；单流：**读 P0（gz/bz2/xz/zst/tar.*），写 P0 仅 `.gz`**（bz2/xz/zst 写 P1）；7z 写入 P0 场景加 **S-9 条件** | 00 §3.3/§7/§8；01 §1/§2.1/§8；03 §1 注/§2.3；05 §3 |

### 2.2 P2（12 条，全部已处理或标注）

| 编号 | 处理 | 落点 |
|---|---|---|
| D-P2-1 | ZIPX 归因改为"多方法 ZIP 扩展（WinZip 提出），跨工具兼容不一致，我们不承诺写"，删"Bandizip 扩展格式" | 00 §3.3、03 §2.3、技术调研 §2 |
| D-P2-2 | 精确化 9 条 RustSec 归类（0429 unbounded-allocation/DOS、0547 panic/allocation；其余为 extract() 符号链接/权限/路径处理/解析差分）；写明"路径/链接/名称规则 P0 不可关闭；配额可配，关闭需显式且 UI 提示风险" | 03 §3.3、02 §4.3.2 |
| D-P2-3 | 删 ADS 括号误写；大小写按目标文件系统探测（macOS 可格式化 APFS 大小写敏感）；Unicode NFD/NFC 归一化碰撞纳入 `CaseCollision` 检测；AC-S-03 加样本 | 03 §3.1、01 AC-S-03、05 §4.4 |
| D-P2-4 | 启动清扫仅清带自有 owner 标记的 `*.kestrel-partial-*` 目录，只清自身命名空间；临时根位于系统临时目录下自有命名空间（取舍写入 03 §3.5）；并发公式统一 `min(4, max(1, cores-1))` | 03 §3.5；02 §3/§7 |
| D-P2-5 | 术语统一：`SecurityPolicy`（OnReject/冲突行为 `ConflictPolicy`）；AppEvent 补 `ConflictDetected`、`PasswordRequired`、`PasswordResult`；密码：UI 层 `SecretString`、worker `SecretBytes = Zeroizing<Vec<u8>>`，入队边界即转，不跨层混用（B D-B-S-7：建议的单一 `SecretBytes` 贯穿——裁决为**分层**：`secrecy::SecretString` 仅 UI 输入封装，任务/格式层统一 `SecretBytes`，不使 UI 依赖暴露于引擎；已在 02 §5 注） | 02 §4.1/§4.3.2/§5 |
| D-P2-6 | 05 §1 给出人日分解（Spike 8–10、引擎 18–24、安全管道 10–14、应用层 8–10、CPUI 壳 16–20、平台 5–8、打包 5–7、测试 QA 10–14、文档法务 3–5；M0 1.5 周、M1 4 周、M2 4.5 周、M3 4 周；P0 约 83–112 人日）；标注"占位，M0 末校准"；风险 R-1..R-15 含 CPUI/sevenz-rust2/rars 法务/签名四红线与范围裁剪顺序 | 05 §1/§1.1/§6 |
| D-P2-7 | 性能基线统一：**7-Zip 26.06 为主、Bandizip 8.03 为可选参考（不计入门槛）**；PRD 与 MVP AC-Q 同一口径 | 00 §4、01 AC-Q-02、05 §4.2 |
| D-P2-8 | 创建归档遇到源符号链接：**跳过并警告（不跟随），继续其余条目**；报告列出"已跳过符号链接 N 项" | 02 §4.3.3、03 §3.6、01 验收 |
| D-P2-9 | 删除 P0 单流写"可选"；P0 写仅 `.gz`，bz2/xz/zst 写 P1 | 01 §2.1、03 §1 注 |
| D-P2-10 | ZIP 编码默认顺序冻结：bit11 置位 → UTF-8；未置位 → 合法 UTF-8 严格校验通过则 UTF-8（注意短 GBK 序列的启发式边界，见 05 编码样本）→ 否则 CP437；中文环境预置可切换 GB18030/GBK（全局设置，不改写包内名）；UI 显示原名 + 编码来源 | 03 §4、05 §4.3 |
| D-P2-11 | AE-1（WinZip AES-128）并入 D-P1-4：03 §1.2 列为 P0 读（`zip` `aes-crypto` 支持，S-8 验证）；AC-F-02 补 AES-128 样本 | 03 §1.2、01 AC-F-02 |
| D-P2-12 | AC-S-05 增补 RUSTSEC-2026-0545 场景样本（截断 AES 条目、提前 EOF、空 AES 条目不得提交明文），引 rustsec.org/advisories/RUSTSEC-2026-0545.html；S-8 验证 `zip` 9.10.1 读取路径确实校验认证码 | 01 AC-S-05、03 §3.4、05 §4.4 |

## 3. 对分析员 B v2 review-notes（D-B 系列）的处理

| 编号 | 处理 | 落点 |
|---|---|---|
| D-B-P1-1 | bzip2 口径全改（同 D-P1-1）；标准构建 C 仅 zstd；pure-rust 档不降级 bz2；H7/AC-P-04/风险表/能力矩阵同步；`zstd-sys` 许可元数据补全 `BSD-3-Clause AND BSD-2-Clause` | 00/01/02/03/04 |
| D-B-P1-2 | tech-research §5/§6.5/§4.3 残留旧 bzip2 结论已删（v1.2/v1.3） | tech-research §4.3/§5/§6 |
| D-B-P1-3 | 03 §2.2 改写：UnRAR 间接取得拆"字面义务 + 保守合规政策（待法务）"，默认分发不引入任何 UnRAR 派生源码/目标码 | 03 §2.2、04 §5.2/§5.3 |
| D-B-P1-4 | 03 §3.5/§3.7 原子替换改为：Linux/macOS 同卷 `rename(2)`；Windows 目标已存在优先 `ReplaceFileW`（文档化 API），不可用回退 `MoveFileExW(REPLACE_EXISTING)` 并在失败时可解释；验收不假设 Windows 替换严格原子 | 03 §3.5/§3.7、01 AC-S-06/08 |
| D-B-P1-5 | 范围矛盾裁决：P2 只做**完整性测试/损坏条目定位报告**；真正的压缩包修复与密码恢复**不做（非目标）**；00 §3.3/§7、01 §2.3/§2.4、03 同步 | 00 §3.3/§7；01 §2.3/§2.4/§8；03 |
| D-B-P1-6 | 两档构建验收口径：AC-F-02/03、PRD §7 加"标准构建全方法；pure-rust 档 zstd 依 S-8 结果，关闭时对 `.zst`/`.tar.zst` 明确报 `UnsupportedFeature`，不静默失败" | 01 AC-F-02/03、00 §7、03 §1.1 |
| D-B-P1-7 | AC-S-06 与提交语义统一（同 D-P1-2） | 01 AC-S-06 |
| D-B-P1-8 | tar 0.4.47（MIT OR Apache-2.0）写入 03/04 | 03 §1、04 §3 |
| D-B-S-1 | rars 四门槛写进 03 §2.2 与 S-10（不仅写入侧）；读取默认分发也需法务 | 03 §2.2；05 S-10 |
| D-B-S-2 | 跳过源符号链接在 UI/报告明示"已跳过符号链接 N 项" | 02 §4.3.3、01 |
| D-B-S-3 | AC-F-07 注明取消延迟是**分块边界**；格式库内部单次不可中断调用上限由 S-12 实测校准，最坏取消延迟列为已知限制 | 01 AC-F-07、05 §2 S-12、§6 |
| D-B-S-4 | 拖出预解压缓存：系统临时目录自有命名空间 + 配额 + 退出时清理 + LRU；**P1 验收 AC-P-05** | 01 AC-P-05、05 §4 |
| D-B-S-5 | 采纳：市场叙事以"安全默认 + 中文文件名正确 + 三平台一致"为可验证卖点，不以"无广告"首发主打；"免费无广告"保留为定位但证据标弱→中 | 00 §2/§3、04 §1 |
| D-B-S-6 | 00 头部引用更新为 A v1–v3、B v2 | 00 头部 |
| D-B-S-7 | 密码类型：统一裁决为**分层**（UI `SecretString` → 引擎 `SecretBytes`），不是单一类型贯穿；理由与约束写入 02 §5 注（不改 B 建议的事实判断，接受其"命名统一"意图：引擎侧只出现 `SecretBytes`，`SecretString` 仅出现在 UI 边界） | 02 §5 |
| D-B-S-8 | P0 写维持 ZIP/TAR/tar.gz + 单流 `.gz`；不把 bz2 写纳入 P0；删"pure-rust 档不承诺 bz2" | 01 §2.1、03 §2.3 |

## 4. 对分析员 A v3 的采纳

| A v3 要点 | 处理 |
|---|---|
| ① bzip2 0.6.1 默认 `libbz2-rs-sys` 纯 Rust；`zip` `bzip2` 纯 Rust；`bzip2-rs` 才 C；zstd 默认 C；实测后写死 04 §4.1/§5 | 已采纳（04 §2/§3/§5、tech-research v1.2+）；§4.1 实为 04 §2.2/§3，措辞统一 |
| ② rars 0.13.6 默认含 `write`，仅读需 `default-features=false` | 已采纳（04 §5.2、03 §2.2、05 S-10、tech-research v1.3） |
| ③ `liblzma` 0.4.9 是 C 绑定；`lzma-rust2` 0.26（zip 依赖）与 0.27 并存风险 | 已采纳（04 §3.1 锁单一版本策略 `cargo tree -d` 检查；tech-research 矩阵） |
| ④ Bandizip 标准版含广告、Pro ¥199 / 企业 ¥133 每台 | 已采纳（00 §2 竞品表；不以"无广告"首发主打，D-B-S-5） |

A 对主设计 02–05 的交叉评审待其追加；届时在 §5 追记。

## 5. 未关闭/未采纳项与待验证项

1. **未实测项（S-1…S-13，均为"待验证"）**：CPUI 三平台构建/大列表/Table 多选/IME/拖入/拖出/原生对话框/无障碍（S-1…S-6）、单实例/跨进程锁（S-7）、安全管道与 zstd 纯 Rust/编码器后端（S-8）、sevenz-rust2 与 7-Zip 互通及 AES/固实（S-9）、rars 四门槛（S-10）、依赖审计（S-11）、性能基线（S-12）、打包签名公证（S-13）。见 05 §2。
2. **7z 写入 P0**：以 S-9 通过为条件；未过则 7z 写入相关 P0 场景降 P1。AES-256/固实同条件。
3. **pure-rust 档 zstd**：`zstd` `rust-backend` 需 S-8 验证；未通过则 pure-rust 档关闭 zstd 并对 `.zst`/`.tar.zst` 明确报支持等级（标准构建仍含 C zstd）。
4. **rars 法务**：四门槛任一未过转路径 2（opt-in `unrar`），不得静默砍 RAR。
5. **`libbz2-rs-sys` 的 bzip2-1.0.6 许可文本/署名与 NOTICE**：待法务确认（04 §7）。
6. **CPUI 锁 0.4.x 与退路**：P0 开工即锁 `=0.4.3`；T1–T5 触发条件见 04 §1.4；升级迁移超 2 人周触发评估。
7. **签名/公证证书**：Windows 代码签名、macOS Developer ID + 公证、Linux 包签名均未定，列入 S-13 与风险 R。
8. **占位估算**：人日/周数为占位，M0 结束后校准（05 §1 注）。
9. **A 交叉评审**：待 A 追加（见 §4）。
10. **分析员 A/B 的 v2/v3 文档内个别旧结论**：本设计已按其最新更正口径（bzip2、rars 等）执行；A/B 文档自身由分析员维护，不在本分支修改。

## 6. 与早期分析评审意见的更正

- `analysis-review.md` v1 中对 B v1 的 `B-P1-02` 条曾写"`bzip2` 0.6.1 默认 C（bzip2-sys）"——**该事实错误**已于 tech-research v1.1/v1.2 更正（默认 `libbz2-rs-sys` 纯 Rust），并在本轮向 B 公开更正；见 analysis-review.md §6。
- 其余早期结论（zip 9.10.1 默认特性含 bzip2/zstd/deflate64 等、`bzip2-rs` 为 C）经复核无误。

## 7. 第 2 轮修订（复审 design@74172a0 带条件通过，2026-12-30）

评审记录：`review/design-re-review.md` 第 3 轮（commit 9ac6462）——D-P1×7、D-B-P1×8、D-P2×12 全部关闭；剩 2 条条款级 P1 + 7 条 P2。

| 编号 | 问题 | 处理 | 落点 |
|---|---|---|---|
| D-R3-P1-1 | 03 §2.2 决定 2/3「未过不自动用 unrar 顶替」「法务不通过此 feature 也不发布」与 00 H4/01/04/05/tech 不一致 | 决定 2 改为：任一门槛未过 → 默认构建不含 RAR 读取；转路径 2 `unrar` opt-in 独立组件（用户显式勾选、法务签字、随附 UnRAR 许可/restriction 文本与 SBOM 分项）；"不自动顶替"限定为"不把 unrar 静态编入默认构建、不静默替换后端"；不得静默砍掉 RAR。决定 3 补：法务否决路径 2 → 回产品层重议"替代 Bandizip"目标（与 04 §5 一致），不得静默降级为不做 RAR | 03 §2.2 决定 2/3；同步 00 H4、01 §2.1/§2.2、04 §5、05 S-10/§4.6 |
| D-R3-P1-2 | 04 §5「不进默认二进制/安装器；安装器可选组件」自相矛盾 | 给出唯一定义并五处一致：**默认分发 = 默认构建二进制 + 默认安装流程（默认不安装任何 UnRAR 派生组件）**；路径 2 组件若随安装器提供须默认不勾选、用户显式选择、独立 UnRAR 许可/restriction 文本与 SBOM 分项、CI 校验默认产物/默认安装包/SBOM 不含 `unrar`/`libunrar`；不随默认安装包提供亦可 | 04 §5 表与术语定义；03 §2.2 决定 3；00 H4；01 §2.1/§2.2；05 S-10 与 §4.6 CI（新增默认安装包/SBOM 断言行） |
| D-R3-P2-1 | 01 L49 残留「修复/恢复」 | 改为"真正的修复/密码恢复（非目标；P2 仅完整性测试报告）" | 01 §2.4 不做清单 |
| D-R3-P2-2 | 00 头部 A v2/B v2 | 更新为 A v3 / B v2.1 | 00 头部 |
| D-R3-P2-3 | 02 L135 Progress.current 注释「日志勿记全路径」 | 改为"仅 UI 显示名；不写入日志、不落盘" | 02 §4.2 |
| D-R3-P2-4 | 05 S-9「多卷单卷」 | 改为"单卷"（多卷/加密头属 P1） | 05 S-9 |
| D-R3-P2-5 | 04 L133「2026 年 9 条」 | 改为"2025 年 1 条（0168）+ 2026 年 8 条（0367/0368/0369/0429/0545/0546/0547/0548）" | 04 §3.2 |
| D-R3-P2-6 | 03 WinRAR EULA 句无来源 | 补来源（tech-research §4/§5 许可表，访问日期 2026-12-29）并注明"待法务确认条款解释" | 03 §2.2 决定 1 后说明 |
| D-R3-P2-7 | GBK 无标志 ZIP 默认 CP437 已知限制；多线程解压不在 P0 | 00 §1.3 差异点 3 加"P0 已知限制：无 UTF-8 标志的 GBK 名默认按 CP437 需手动切换 GBK/GB18030，默认不自动猜测"；04 §1.4 末补"性能口径注：多线程解压不在 P0…单归档内多线程解压列 P1/P2 性能评估"（`4673cd3` 漏落盘，本提交补上） | 00 §1.3；04 §1.4 |

**本轮结论**：P1×2 与 P2×7 全部处理；待评审员复核后定稿（v2）。
