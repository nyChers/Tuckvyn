# 修订记录（docs/design 分支）

> 更名注（2026-12-31）：本文件为历史修订记录。用户于 2026-12-31 选定正式名称 **Tuckvyn**，原工作代号 Kestrel 退役；历史条目中的产品名与标识（命令、临时前缀、构建名等）已统一替换为 Tuckvyn/tuckvyn，评审结论与日期不变。
> 分支 `docs/design`，worktree `D:\Code\ZIP\.worktrees\design`，基线 `dev`。本文件逐条记录每轮评审意见的处理状态；只记录设计文档变更，不含产品代码。
> 最后更新：2026-12-31（v2.0 rev2：第二轮设计 v2——双模式/功能版图/AI 交付计划，并逐条回应 analyst-a-r2 `8776785` §8 与 analyst-b-r2 `89fdeac`/`dcf2ffb` DB-R2-01..18，见 §9；§1–§8 保留 v1.x–v2.0 第一轮记录）。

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
| `74172a0` | 04-tech-selection、05-roadmap-and-testing、REVISION、analysis-review 追加复审；03/00/01 收口 B 系列余项 | 00–05 v1.1 + REVISION |
| `4673cd3`/`96b07e4` | 第 2 轮修订：RAR 路径 2 与默认分发唯一定义（D-R3-P1-1/2）、7 条 P2、04 §1.4 性能口径注 | v1.2 |
| `37128ff` | v1.3 定稿基线：A §7 交叉评审 4 P1 + 8 P2、评审员第 5 轮口径、B v2.2 D-B-R3-1/2、B R3-3…10、Ziplyn 口径统一 MIT | 00–05 v1.3 + tech-research v1.4 + REVISION §8 |

**文档清单**：`README.md`（索引）、`00-prd.md`、`01-mvp.md`、`02-architecture.md`、`03-security-and-formats.md`、`04-tech-selection.md`、`05-roadmap-and-testing.md`、`tech-research.md`、`analysis-review.md`、`REVISION.md`。

## 2. 对评审员设计评审（D 系列）的处理

### 2.1 P1（7 条，全部已修）

| 编号 | 问题 | 处理 | 落点 |
|---|---|---|---|
| D-P1-1 | bzip2 事实错误扩散（把 bzip2 当 C 后端、pure-rust 档降级 bz2） | 全局改口径：默认 `bzip2` 0.6.1 = 纯 Rust（`libbz2-rs-sys`）；`bzip2-rs` = C，禁用；**标准构建 C 后端仅 zstd（+ opt-in unrar/7z C++）；pure-rust 档仅关 zstd，保留 bz2**；两档显式 zip 特性清单；`libbz2-rs-sys` 许可 bzip2-1.0.6 待法务确认 + NOTICE；H7、AC-P-04、风险表、能力矩阵同步 | 00 §6 H7；01 §2.1/§3 #2/AC-P-04；02 §1.5/§2.1/表下注；03 §1 Bzip2/tar.bz2/单流 bz2 行、§1.1、§5.1；04 §2/§3/附录 A |
| D-P1-2 | 安全路径 TOCTOU：只做前置 `symlink_metadata`，无写入期 no-follow；"回滚"与"逐条 rename、已完成保留"冲突 | 选定方案：**私有暂存根（`$TMP/tuckvyn-tasks/<task_id>/`，自有 owner 标记文件）+ 句柄相对 no-follow 写入（`openat`/`O_NOFOLLOW|O_DIRECTORY`/`renameat`；Windows `FILE_FLAG_OPEN_REPARSE_POINT` + 校验 reparse tag）+ 提交段逐条 rename**；前置校验只做快速失败、不提供 TOCTOU 保护；写入期保护来自内核 no-follow 语义。措辞改为"提交前失败删临时根、目标旧文件不变；提交阶段失败已提交条目保留并报告，不声称整任务回滚"；增加预置符号链接父目录/并发替换/提交中途强杀样本 | 03 §3.1(4)/§3.2/§3.5；02 §3/§7；01 AC-S-06；05 §4.4 |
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
| D-P2-4 | 启动清扫仅清带自有 owner 标记的 `*.tuckvyn-partial-*` 目录，只清自身命名空间；临时根位于系统临时目录下自有命名空间（取舍写入 03 §3.5）；并发公式统一 `min(4, max(1, cores-1))` | 03 §3.5；02 §3/§7 |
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
| D-B-S-5 | 采纳并**限定**：市场叙事"安全默认 + 中文文件名正确 + 三平台一致"中"中文文件名正确"按 P0 口径限定为"UTF-8 与 CP437 默认可读、GBK/GB18030 一键切换后正确、不静默替换（显示编码标记）"；「GBK 无标志自动识别正确率」为 P1 AC，不作为 P0 卖点（A-D-P1-3，v1.3）；不以"无广告"首发主打；"免费无广告"保留为定位但证据标弱→中 | 00 §1.2 脚注/§3.2-3、04 §1、05 §4.4 |
| D-B-S-6 | 00 头部引用更新为 A v1–v3、B v2 | 00 头部 |
| D-B-S-7 | 密码类型：统一裁决为**分层**（UI `SecretString` → 引擎 `SecretBytes`），不是单一类型贯穿；理由与约束写入 02 §5 注（不改 B 建议的事实判断，接受其"命名统一"意图：引擎侧只出现 `SecretBytes`，`SecretString` 仅出现在 UI 边界） | 02 §5 |
| D-B-S-8 | P0 写维持 ZIP/TAR/tar.gz + 单流 `.gz`；不把 bz2 写纳入 P0；删"pure-rust 档不承诺 bz2" | 01 §2.1、03 §2.3 |

## 4. 对分析员 A v3 的采纳

| A v3 要点 | 处理 |
|---|---|
| ① bzip2 0.6.1 默认 `libbz2-rs-sys` 纯 Rust；`zip` `bzip2` 纯 Rust；`bzip2-rs` 才 C；zstd 默认 C；实测后写死 04 §4.1/§5 | 已采纳（04 §2/§3/§5、tech-research v1.2+）；§4.1 实为 04 §2.2/§3，措辞统一 |
| ② rars 0.13.6 默认含 `write`，仅读需 `default-features=false` | 已采纳（04 §5.2、03 §2.2、05 S-10、tech-research v1.3） |
| ③ `liblzma` 0.4.9 是 C 绑定；`lzma-rust2` 0.26（zip 依赖）与 0.27 并存风险 | 已采纳；**更正**：v1.1 曾写「04 §3.1 锁单一版本」不准确——04 §3 的实际策略为「预期两份并存（zip 9.10.1 → lzma-rust2 ^0.26.0 与我方直锁 0.27），列入 `cargo tree -d` 期望输出，由 S-11 评估体积/审计成本或对齐」，不强行单一版本（A-D-P1-2，v1.3） |
| ④ Bandizip 标准版含广告、Pro ¥199 / 企业 ¥133 每台 | 已采纳（00 §2 竞品表；不以"无广告"首发主打，D-B-S-5） |

A v3.1 对主设计 02–05 的交叉评审（@3c1d6a8 §7，2026-12-30）四条 P1 + 八条 P2 已全部采纳，见 §8。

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

## 8. 第 5 轮修订与 v1.3 定稿基线（评审员第 3–5 轮复审 + A v3.1 交叉评审 + B v2.2，2026-12-30）

评审记录：`review/design-re-review.md`（第 3 轮 @9ac6462）；A `docs/analysis-a/review-notes.md` @3c1d6a8 §7；B `docs/analysis-b/review-notes.md` @7ec8025 §2.5；评审员 2026-12-30 10:05 裁决 @96b07e4 与 10:10 追加（D-B-R3-1/2）。

### 8.1 分析员 A v3.1 交叉评审（§7，4 条 P1 + 8 条 P2；全部采纳）

| 编号 | 问题 | 处理 | 落点 |
|---|---|---|---|
| A-D-P1-1（P1） | A 原文：「AC-Q-02 与 S-12 未写明 7z 单线程 vs 默认多线程、压缩门槛缺基准对象、绝对下限与相对门槛优先级未定义」（另 2 GiB 混合集含 0.5 GiB 已压缩媒体，未指定按全文还是文本子集统计；Bandizip 官方帮助确认其提供多核压缩与并行解压，而我方 P0 默认单线程流式，性能叙事边界需写明） | 统一为：**主门槛对象 = 同机 7-Zip 26.06 CLI 单线程（`-mmt=1`，a 与 x 均显式）；多线程默认仅作对照、不设门槛**；「绝对下限与相对门槛须同时满足，任一不满足即未达」；每项标数据集子集与吞吐口径（解压=解压后字节/墙钟；压缩=输入字节/墙钟）；05 §4.3 冻结 7z 版本/参数/默认级别；00 §3.3 写明 P0 单线程不含并行性能对等、P1 评估条目级/分块并行 | 00 §3.3 性能、01 AC-Q-02/AC-Q-03、05 S-12/§4.3、04 §1.4 注、REVISION §5 |
| A-D-P1-2（P1） | A 原文：「zip `deflate` 特性实际带入 zopfli+flate2/zlib-rs，与 04『禁 zopfli』『flate2 默认 miniz_oxide』冲突；lzma-rust2 0.26/0.27 并存且 REVISION 声称的『04 §3.1 单版本』不存在」（`legacy-zip`、`bzip2-rs` 是 zip crate 的 feature 名，A 原文如此） | 04 §2.1 改为可执行表述：禁 `bzip2-rs`、`bzip2-sys`、`legacy-zip`；`zip` 的 `deflate` 特性带入 `zopfli` 与 `flate2/zlib-rs`（均纯 Rust，S-8 复核；P0 不使用 zopfli 最高档，仅走 flate2 默认档）；L0 列表与禁句统一；04 §3 增注：`lzma-rust2` 0.26（zip → ^0.26.0）与 0.27 预期两份并存，列入 `cargo tree -d` 期望输出，S-11 评估体积/审计成本或对齐；05 S-11/§4.6 CI 断言拆 crate 断言与 feature 断言，zopfli 只断言"不在默认压缩调用路径"；更正 REVISION §4 ③ 与 analysis-review §7.1 的"锁单一版本"不实引用 | 04 §2.1/§3/§5、05 S-8/S-11/§4.6、REVISION §4 |
| A-D-P1-3（P1） | 00「编码探测」在 P0 与 04 默认 CP437 不猜/仅手动切换冲突；"不担心乱码"过度承诺；"中文文件名正确"未限定 | 保留 **P0 默认 CP437 不猜 + 手动切换**；00「编码探测」改「编码识别与切换（P0：显示当前编码/一键切 UTF-8/GBK/GB18030/CP437；自动探测列 P1）」；00 定位与「不担心乱码」加 P0 编码限制脚注（同句/紧邻）；00 §3.2-3、REVISION D-B-S-5 卖点同步限定；05 §4.2/§4.4 增编码语料（GBK/GB18030/Shift_JIS/EUC-KR/CP437 × 含/不含 bit11 × 1–3 字符短名/中英混合/同包混码/非法 UTF-8），AC 写明 P0：UTF-8 与 CP437 默认可读、GBK 切换后正确、不静默替换须显示 EncodingIssue 标记；GBK 自动识别准确率为 P1 AC | 00 §1.2/§3.2-3/§3.3、01 AC-F-06b/AC-P 编码、03 §4、04 §1、05 §4.2/§4.4/§5.2 |
| A-D-P1-4（P1） | 04 L66 T2 将"拖出"列为 egui 退路触发，但 L87 K-4 已注明 S-4 不过时可降级，两者冲突；T4 缺"无 release/无回应"口径；egui 退路未含 GPU/VDI 前提 | T2 拆为 **T2a**（拖入/对话框/菜单/100k Table 任一不达标 → 评估 egui）与 **T2b**（仅 DragOut 不可用 → 执行 K-4 降级：临时目录/先解压再拖出，不换框架；除非拖入也不可用）；T4 改「30 天无提交 且 无 release 且 我方 issue 无回应（起算=最后一次提交/回应），或许可变更/安全事件未响应」；egui 退路成本列补「GPU/立即模式：VDI/RDP/无 GPU 环境可用性需 M0 Spike 验证，不通过则该退路不成立」；K-4 注互引 | 04 §1.4/§1.5、01 AC-P-06、05 S-4/§3 退路表、02 §1.1 注 |
| A §7.2-P2-1…8 | README 口径、R-5 `six`、RSS/帧率口径、S-9 分层、网络盘说明、CI crate/feature 断言、RAR 路径 2 可发现性、Bandizip 行为对照 | 全部采纳：README 各文件版本 v1.3 / ZIP >=9.0.5 / Q4 bzip2 纯 Rust、zstd 待 S-8 / 未决截至 v1.3；R-5 改 rars；K-2 改 P99 ≤16.7ms 与 RSS 分列；S-9 分必需/可选方法层；03 §3.5 与 05 §4.2 增同步盘/网络盘已知限制（原子 rename 不保证、先落临时；未实测待验证）；05 §4.6 CI 增 crate/feature 断言分组；01 AC-P-07 与 04 §5 增 RAR 路径 2 可发现性；01 §3.5 新增 Bandizip 行为对照表并标注"待用户验证/替代目标依赖该表" | 01 §3.5/AC-P-07、03 §3.5、04 §1.4/§1.5、05 §3/§4.2/§4.6、README |
| 结论 | — | A 对 02–05 的交叉评审准确、可操作：架构与模块边界认可，问题集中在条款口径一致性与证据强度；已全部采纳并升 v1.3 | — |

### 8.2 分析员 B v2.2 追加（D-B-R3-1/2，评审员 10:10 裁决均成立）

| 编号 | 问题 | 处理 | 落点 |
|---|---|---|---|
| D-B-R3-1（P1） | 04 仍写 Ziplyn = GPL-3.0 / v1.0.0-rc.2 / 仅 Windows / 7z FFI，与 00 及仓库一手证据（MIT、v1.1.1 2026-12-26、Win/macOS/Linux 发布物、Rust+CPUI+ziplark-core、RAR 经官方 UnRAR C++ 只读）矛盾 | 全部改为「MIT；v1.1.1（2026-12-26）；Rust + CPUI + ziplark-core；Win/macOS/Linux 均有发布物（可用性/质量未经本机实测，平台结论仍以 S-1…S-6 为准）；RAR 只读经官方 UnRAR C++（`unrar_sys`）」；「不复制竞品代码」理由改为独立实现政策/来源卫生/许可合规，不再援引"Ziplyn GPL-3.0"；ZipLark 许可更新为「已核 MIT（B E12），RAR 直连 libunrar C API」；00 L44 标级统一为 [A/B]；tech-research Z-19 与矩阵同步 | 00 §2、04 §1.2/§1.4/§5/附录 A/§5.2 假设表、tech-research §1/§2.4/§5 |
| D-B-R3-2（P1） | rars 默认特性 `["write","parallel","recovery","encryption","cjk-names"]`（B E38/E49）；`default-features=false` 同时关掉 encryption/cjk-names/recovery/parallel，与 S-10 要求覆盖"加密/加密头/分卷/CJK 名"冲突，不可写成已成立 | 04 §5/§6 附录 A、05 S-10、tech-research 改为「`default-features=false` + **显式读取子集**（候选 parallel/recovery/encryption/cjk-names）；各特性作用（是否读加密/解码 CJK 名/读恢复记录所需、是否依赖 write）在 **S-10 P-0** 以 `cargo metadata` + 源码核实后冻结；S-10 必验：①所需读取特性已启用，可读 AES/加密头/分卷/CJK 名语料 ②`write` 未启用（`cargo tree -e features`/编译断言，写相关依赖不出现）③若任一必要读取能力只能由 `write` 特性获得 → 不静默削能力，升级为设计变更（路径 2 或重议 P1 范围）」。特性字段依据为 B 2026-12-30 crates.io 记录，本机直连 crates.io/raw.githubusercontent 超时未复核（待验证） | 04 §5/§6 附录 A、05 S-10、tech-research §2.5/§5/§8、REVISION §5 |
| B R3-3…R3-10 | 商业化与竞品价格时效性、评估以个人版为主、参考环境分层、RAR 语料分层 | 采纳且不改变架构/范围：「替代 Bandizip 日常」的达成时点与商业模型（个人版优先）列为**待用户验证假设**，不写入许可承诺；价格/许可时效以 00 §2 表注为准；05 §1.3 参考环境改为 Win11 24H2 主 / Win10 22H2 冒烟 / macOS 13 冒烟 / AlmaLinux 8 主基线 / Debian 10 仅兼容验证，与 S-13 同步；§4.4 末追加 RAR 语料构成表（RAR4/RAR5 分层） | 00 §2/§3.3、05 §1.3/§4.4/§5、REVISION §5 |

### 8.3 本轮结论与待验证

- **已关闭**：D-P1×7、D-B-P1×8、A §7 4 条 P1 + 8 条 P2、D-B-R3-1/2 全部处理；评审员第 3 轮 2 条 P1（RAR 路径 2、默认分发包定义）与 A-D-P1-1…4 全部落盘。
- **待验证口径**：`rars` 0.13.6 特性源码级定义（B crates.io 字段 E38/E49，本机网络超时未复核）→ S-10 P-0；`libbz2-rs-sys` 许可文本（法务）；S-1…S-13 全部未本机实测。
- **待用户确认**：P0 范围是否把"替代 Bandizip 日常使用"接受为 P0+P1（RAR 只读 + 右键/关联）后达成；商业模型与价格策略。
- **下一步**：评审员第 5 轮复核（`review/design-re-review.md` 第 5 轮）→ 定稿记录 → 合入 dev（由协调者执行，本分支不合并）。

---

## 9. 第二轮设计 v2（2026-12-31，rev2 定稿）

> 证据来源：analyst-a-r2 `docs/analysis-a/hatchzip-analysis.md`（初版 `8776785`，修订 `533a31f`：§8.4.1 崩溃恢复用例、A1b、A9 收窄、§9 确认回执）；analyst-b-r2 `docs/analysis-b/feature-demand-and-rust-ecosystem.md`（`89fdeac` + `dcf2ffb`，终稿 `0a99d5a`）及其 `review-notes-r2.md`（DB-R2-01..18）；reviewer-r2 首轮评审（D-R2-01..14）；首轮 `analysis-review.md` v2 与 `tech-research.md` v1.4 仍有效。

### 9.1 第二轮交付与 rev2 变更

- **新增**：`06-dual-mode.md`（HP/PR 双模式、CodecProvider 端口、feature flags、按算法目标选择表（待 S-COD 认证）、G 表与收敛路线、许可/体积/性能风险）；`07-feature-plan.md`（证据分档、F-01..F-21 总表与目标版本、§3.1–§3.9 平台路径/CPUI 缺口/安全与原子性、§3.6 低磁盘原地解压的 HatchZip 取舍、§4 风险）；`08-ai-delivery-plan.md`（v0.1→v1.0→后续路线、WBS、AI 活跃工时、三档日历、token 预算与假设、CP-0..CP-4 校准、超支控制；估算非承诺）。
- **重写/修订**：`00-prd.md`、`01-mvp.md`、`02-architecture.md`、`03-security-and-formats.md`、`04-tech-selection.md`、`05-roadmap-and-testing.md`、`README.md` 至 v2.0（旧 Won't「包内编辑」「单 C 后端」、旧 P 级、旧 826 h 排期作废）。
- **rev2（本轮，按 A r2/B r2 证据）**：功能分档回归证据——v1.0 = 日常基线（Shell 右键、智能解压、编码、拖出缓存、测试、深色/高 DPI、MOTW、批量、CLI、双模式）；图片预览、ZIP 包内编辑、流式无临时文件拖出、分卷读写、便携、密码本、哈希清单移至 v1.1；7z 编辑、MCP（只读+写，写默认关闭）、SFX 读、有限 ZIP 修复、媒体元数据移至 v2.0；原地解压维持「v1.0 不做 + v1.1 仅实验 PoC + GA 门槛 v2.0」。**v1.0 估算 826 h/中档 20–21 周 → 652 h/低档 13.5 周/中档 17 周/高档 24 周；全周期至 v2.0 约 1123 h/中档 28.5 周**（08 rev2、01 rev2、README 同步）。
- **06 G 表 rev2**：G1/G2 候选新增 `sirocco` 0.4.3 与 `libdeflate_nrp` 0.4.0（MSRV 1.100 与项目 1.93 冲突，当前不可用）；G3/G4 首选候选改为 `zstd 0.14.6 + rust-backend`（= `libzstd-rs-sys` 0.0.1-prerelease.2），参照 zstd 1.6.0；G10 参照改 lz4 1.10.0；G5–G7/G11 标「A 级自述（非本团队复现）」；H10 改 [待验证]；新增 H16（`zstd+rust-backend` 预发布路径）、H17（sirocco/libdeflate_nrp 新库）。
- **rev3（reviewer-r2 首轮 D-R2-01..14 + A/B 修订稿）**：08 补 Shell 增强 WBS 与 Spike（K-0.5-05 18 h、K-0.5-06 10 h、K-0.1-15 3 h、K-0.2-09 14 h），**v1.0 697 h / 日历 14.0–25.0 周（低/中/高 14.0/18.0/25.0）；v1.1 905 h、v2.0 1,168 h / 中档 29.5 周**；06 §5.3 增唯一 G→阶段→08 版本→动作映射表与「条件目标」终局口径，R4 只做默认切换不判 G；HP/PR 共享纯 Rust 实现抽为 `tuckvyn-codec-common`；06 §4 所有单元格标「目标选择；待 S-COD 认证」；03 §3.11/07 §3.6 写入前 intent、A1b kill 点、A §8.4.1 恢复规则（补记 committed / 三选一）与 D-R2-14 验收原文；FS 白名单 NTFS/APFS/ext4/btrfs（XFS/ZFS 须先入 S-14 矩阵；FAT32/exFAT 理由更正）；流式拖出 Win/macOS 统一 v1.1（02/03/05/00/01/README）；TAR 编辑移出范围（07 §3.4）；00/01/02/03/04/05/README 同步至 v2.0 rev3。

### 9.2 对 analyst-b-r2 DB-R2-01..18 的逐条回应

| 编号 | 裁决 | 处理与落点 |
|---|---|---|
| DB-R2-01（P0） | 采纳 | 07 §0/§1 删除「均属高使用率/高呼声」；改为「深色/右键/智能解压/编码/CLI/测试/高 DPI 是竞品标配且有公开热度；预览/包内编辑/流式拖出是竞品付费差异点、公开需求信号弱（推断）」；F-09 分卷、F-10 SFX 读、F-12 MCP 证据降级为「低/未验证（推断）」；目标版本随之下调（v1.1/v2.0）；00-prd、01-mvp、08 同步。 |
| DB-R2-02（P0） | 采纳 | 07 全文引用改为 B r2 真实章节（§2.1–§2.12、§4、§5）；删除 `[B §A-*]` / `B r2 §A` 映射（含 F-18 行）；B r2 未覆盖的 F-15 密码本、F-17 批量、F-19 搜索/差异、F-21 .br 改引首轮证据或标 [推断]/[待验证]。 |
| DB-R2-03（P1） | 部分采纳 | F-04 改为「Bandizip 仅 ZIP/ZIPX 可编辑（分卷 ZIP 不可编辑、原包留 `.old`、外部编辑经 `%temp%\BNZ.xxx` 回写、多窗口可丢改动）；BetterZip 原地编辑+回写；7-Zip/WinRAR 编辑能力按首轮/官方帮助表述，不再说三家均支持 ZIP/7z 增删改」；7z 编辑（v2.0）注明为超越 Bandizip 范围的差异化，不包装为追平。 |
| DB-R2-04（P1） | 采纳 | F-02 标注 Bandizip 图像预览仅 Pro/企业、不支持固实 7z/RAR、文本/hex 免费、音视频不预览；07 §3.1 增加固实包图片预览需整块解压的预算/耗时说明（或明示不预览）；图片预览移至 v1.1。 |
| DB-R2-05（P1） | 采纳 | 07 §3.5 把 Bandizip Fast Drag-and-Drop（不建临时文件夹、不与 MSE 同用）、7-Zip FAQ（经临时目录是实现选择）、WinRAR `Rar$LS*` 作为 [A] 级存在性证据；保留 `CF_HDROP` 回退；流式拖出改为 v1.1，缓存基线 v0.3 不变。 |
| DB-R2-06（P1） | 采纳 | 07 §3.3 风险登记+发布说明承认 v0.3 Win11 仅经典菜单（「显示更多选项」），顶层菜单 v1.0；评估 Sparse MSIX 提前（需签名证书 S-13）；不阻塞 v0.3。 |
| DB-R2-07（P1） | 采纳 | F-12 MCP 证据降为「弱/未验证、先行者存在」；保留产品下注但改 P2/v2.0（只读+写同列，写默认关闭、显式开启、每次确认+审计）；26 h 在 08 标可降级项。 |
| DB-R2-08（P1） | 采纳（文案） | 07 §3.4 与差异清单注明「同目录临时新包+校验+fsync+原子 replace、不改原包、不自动删旧版」是**更安全的编辑写回**，强于 Bandizip；不称「编辑能力追平」。 |
| DB-R2-09（P2） | 记录 | 有限修复仅 ZIP、P2/v2.0；不做 RAR 修复；恢复记录/恢复卷列 v2.0 研究。 |
| DB-R2-10（P2） | 部分采纳 | 分卷写是 Bandizip 免费版已有能力 → 属标配而非差异；ZIP 分卷读写 v1.1、7z 分卷写 v1.2 仅评估；能力表如实。 |
| DB-R2-11（P2） | 采纳 | v1.1 图片预览保留为产品选择；验收后回填 beta 遥测/访谈再决定 v2.0 媒体元数据；08 标为可降级。 |
| DB-R2-12（P0） | 采纳 | 06 §4/§5 S-COD-1 参照改 libdeflate 1.27.1；`sirocco` 0.4.3、`libdeflate_nrp` 0.4.0 列为复测对象（太新，须 fuzz+复现，不直接进产品；libdeflate_nrp MSRV 1.100 冲突）；C-2 由「可达」改「存疑」；G2 不达标先评估这两条路径再考虑自研 150–250 h；HP 选「最快」时允许采用 sirocco，基准仍 libdeflate 1.27.1 避免移动靶。06 §4 所有 HP/PR 单元格已改称「目标选择；待 S-COD 认证」，认证前不得写「已认证/每算法最优」（D-R2-13）。 |
| DB-R2-13（P0） | 采纳 | S-COD-2 直接测 `zstd 0.14.6 + rust-backend`（libzstd-rs-sys 0.0.1-prerelease.2）编+解，参照 zstd 1.6.0；dashboard 压缩 cycles 0.98–1.01×、解压 1.03–1.09×；博客 2026-06-01（非 2026-05）；`zstd-rs` 0.1.0 慢 1.5–2.3× 保留观察；「2027 Q1」标未核实；C-1 改「预发布、编码侧清理与 API 成熟度未验证，吞吐≈C」；G4 达标可提前开 `zstd_encode`。06 §5.3 唯一映射：G3/G4→R3·v1.2（S-COD-2 通过即开放 PR Zstd 写）；R4 只做默认切换、不判 G。 |
| DB-R2-14（P1） | 采纳 | 06 §4 注明 zip 9.10.1 `default-features=false`、`zstd-rs` 特性与 sevenz-rust2 `zstd = dep:zstd`；06 §2.3 SPIKE-COD-0（K-0.1-15）已增 `zip` 9.10.1 `default-features=false` + `zstd-rs`、`sevenz-rust2` `zstd = dep:zstd`、PR 侧 `zstd 0.14.6 + rust-backend` 三组合子项；06 §8 S-COD-2 行已列（D-R2-05/14）。 |
| DB-R2-15（P1） | 采纳 | 06 G10 参照改 lz4 1.10.0（lz4-sys 1.11.1 + lz4-1.10.0；crate 1.28.1）；`lz4_flex` 自述持平/更快（待复测）；HP 亦可直接采用 lz4_flex 减少 C 面。 |
| DB-R2-16（P2） | 采纳 | 06 G5–G7、G11「当前判断」统一标「A 级自述（非本团队复现）」；R0 跑 lzma-rust2 `benches/comparison.rs`；Brotli 无 C 对比数据记 [待验证]。 |
| DB-R2-17（P2） | 记录 | 条件触发：若 S-COD-2 证明 `zstd+rust-backend` 编码达标，06 §5.3 与 08 v1.2 的「仅评估 spike」随之前移；当前口径不变。 |
| DB-R2-18（P2） | 采纳 | 06 §7.1 增候选许可行：sirocco MIT OR Apache-2.0；libdeflate_nrp MIT（MSRV 1.100 冲突）；libzstd-rs-sys BSD-3-Clause（crates.io + Cargo.toml 双证已核，去 [待验证]）；预发布须 Cargo.lock 钉死并在 SBOM 标注 `0.0.1-prerelease.2`；sirocco/libdeflate_nrp 许可已核（MIT OR Apache-2.0 / MIT）。 |

### 9.3 对 analyst-a-r2 的回应（hatchzip-analysis.md §8 G1–G12 / A1–A12 与消息四点）

- 采纳 §8 全部 G 条款与 A1–A12 验收（A 修订 `533a31f`：§8.4.1 恢复用例、A1b、A9 收窄；B 终稿 `0a99d5a`）：`03 §3.11`（原地解压安全，v1.1 仅实验性 PoC；GA 门槛 v2.0）与 `07 §3.6`（HatchZip 机制、取舍、版本闸门、提交协议、信任锚、先拒绝清单、restore/空间记账、崩溃可恢复态、kill-point 矩阵、与 HatchZip 的差异）为定稿口径；`05 S-14` 登记对抗测试与安全评审签字。
- **A 消息四点逐条确认**：
  1. **顺序与持久化与恢复（采纳 A §8.4.1 修订版，D-R2-01）**：03 §3.11 / 07 §3.6 第 4 条：`⓪ 写前 intent 原子落盘（tmp→fsync→rename→fsync 目录）→ 写 .part → flush/fsync 文件 → 读回逐字节/CRC-32(AES) 校验 → 原子 rename 到最终名 → fsync 目录 → 原子写 journal 的 claim/committed（tmp→fsync→rename→fsync 目录）→ fsync journal → 才 ftruncate 归档 → fsync 归档`；核心不变量「数据持久化并校验前不 claim；归档永不先于 journal 持久化被截断」。**rename 后 journal 前（A1b）崩溃**：最终名存在且按 `run_id`/计划清单 + 归档身份 + CRC 读回校验相符 → **补记 committed（原子写 journal + fsync）后继续，绝不覆盖、不静默丢弃已校验输出**；不符或不存在 → 不动该文件，转 `recover` 三选一（继续重做该 unit / restore / 放弃并保留剩余归档）；启动前已存在的用户文件仍按 G3 拒绝。
  2. **优先级与版本（采纳）**：v1.0（P0）不做 in-place，只做 O6「解压前空间预算预检」（v0.2 起）；v1.1 仅实验 PoC（独立 feature `lowspace-poc`、默认关闭、显式打开+二次确认、独立引擎/独立不变量/独立 UI、不削弱 v1 验收）；正式 GA 门槛 v2.0，未过则永久不做。07 §3.6 已写成门控，不把 v1.1 当承诺交付。
  3. **先拒绝清单（采纳）**：加密条目/加密头、符号/硬链接/特殊文件、输出已存在、跨文件系统/网络盘/只读卷/云同步目录、分卷（split ZIP/多卷 7z/RAR）、压缩 tar/单流、solid 7z/RAR、SFX 前缀、路径穿越/保留名/ADS、`.tuckvyn*` 名、大小写/Unicode 折叠冲突、重名、unit>可用 50%、FAT32/exFAT 等全部写入 03 §3.11/07 §3.6；格式/FS 白名单（ZIP stored/deflate 单文件+未压缩 TAR；**NTFS/APFS/ext4/btrfs** + 分配单元/元数据/hole-punch 能力检测；**XFS/ZFS 须先纳入 S-14 实测矩阵并通过后才开放**；FAT32/exFAT 拒绝理由更正为「分配单元/元数据/崩溃一致性未验证且不在 S-14 矩阵，无 hole-punch 仅为附加理由」）[待验证：A9 FS 矩阵实测]。
  4. **信任锚（采纳）**：journal/tail/进度写用户私有 profile（非归档旁 sidecar）；sidecar 一律不信任、不作授权来源；绑定 OS 生成的不可伪造身份（DPAPI/Credential Manager、Keychain、Secret Service；最低 0600+UID）；resume/restore 仅当 token+archive 身份+output 路径+journal CRC/版本全匹配才受理；不跟随链接；不因 journal 声明删除/覆盖目标文件；必须提供 `restore`（tail+journal 重封剩余前缀并重开核对）；空间记账按 FS 分配单元+元数据保守过报；「归档已消耗但输出未完成」必须可 restore 或继续。
- **复审**：A 若发现 03 §3.11 与 G1–G12/A1–A12 的逐条措辞仍有缺口，请在定稿前按「文件+条款号」指出，架构师在下一轮补；本轮不再变更版本闸门。

### 9.4 未关闭与待验证（第二轮）

- **S-COD-1**：sirocco 0.4.3、libdeflate_nrp 0.4.0（MSRV 冲突）、libdeflate 1.27.1 同机基准；**S-COD-2**：zstd 0.14.6+rust-backend（0.0.1-prerelease.2）编/解吞吐与压缩率、预发布合规审计、`zip`/`sevenz-rust2` 特性组合；**S-COD-4/5**：Brotli 无 C 数据、AES 1.5 GB/s 待测；**S-14**：in-place kill-point 与 FS 矩阵（A9 如 btrfs 不可达则明示覆盖范围）；S-14 用例原文已映射 A §8.4 A1–A12（含 A1b/§8.4.1）+ G8/A5/A10/A11（D-R2-14，07 §3.6 第 9 条、03 §3.11、05 S-14）。
- 06 G 表 H10 改 [待验证]；H16/H17 新增；所有「自述」数字不得当验收承诺（沿用 README 证据约定）。
- 08 CP-0..CP-4 校准后回写工时/日历/token；H1 用户研究、beta 遥测/访谈（预览/编辑排序）待执行。
- rev3 已按 reviewer-r2 D-R2-01..14 与 A 修订稿（`533a31f`）处置（见 §9.5）；reviewer-r2 复审 `0c38380` 已确认 D-R2-01..14 **全部关闭**。A 确认回执的 4 项「未见明文」按 D-R2-14 已落盘（07 §3.6 第 9 条、03 §3.11、05 S-14）。

### 9.6 对 reviewer-r2 复审 D-R2-15..18 的逐条处置（rev4）

| 编号 | 级别 | 处置 | 落点（文件/节） |
|---|---|---|---|
| D-R2-15 | P1 | (1) 00 §3.3（:75–76）：有限结构修复 v1.1→v2.0；lz4 读 v0.3（随核心）；**SFX 读 v2.0；分卷读（ZIP/RAR/7z 多卷）与 ZIP 分卷写 v1.1；7z 分卷写 v1.2 仅评估**（与 07 F-09/F-10、08 K-2.0-05、01 §2 一致）。(2) 05 SPIKE-EDIT-7Z 行（:52）与降级表（:77）统一为「7z 编辑延后（v2.0；spike 不可行则保持 P2 研究/不做）；ZIP 编辑不阻塞 v1.0（P1/v1.1）」。(3) 05 SPIKE-DRAG-1 失败行（:78）统一为 Win/macOS 分别判定、v0.2 出结论；05 S-COD-1/4/5/6 的 G 编号与门槛对齐 06 §5.2（G1–G2、G10、G8–G9+G11、G12/G13；S-COD-6 标非 G 门禁） | 00 §3.3（:75–76）；05 §2（:52/:77/:78、S-COD-1/4/5/6 行 :44/:47/:48/:49）；REVISION §9.6 |
| D-R2-16 | P2 | 00 §6 H5（:110）改为与 H10、06 §5.2 C-1 一致：Zstd 纯 Rust 解码 ruzstd 自述 1.4–3.5× 慢（A 级），但候选 `zstd 0.14.6 + rust-backend`（=`libzstd-rs-sys` 0.0.1-prerelease.2）dashboard 压缩 cycles 0.98–1.01×、解压 1.03–1.09×（≈C，A 级未复核；编码侧清理未完成、预发布）；`zstd-rs` 0.1.0 慢 1.5–2.3× 保留观察；2027 Q1 无一手核实；G3/G4 待 S-COD-2（v0.2 首轮）；H12（:117）改「v0.2 出结论（K-0.2-09），v1.1 交付」 | 00 §6 H5/H12（:106/:113）；06 §5.2 C-1 |
| D-R2-17 | P2 | 02 §5（:181）密码本 v0.4→v1.1（F-15 / K-1.1-06）；虚拟拖放源所有权统一为 `tuckvyn-platform`（`-win` 的 `virtual_drag`：`IDataObject`+`IStream`；`-macos` 的 `NSFilePromise`），`tuckvyn-desktop` 仅负责触发/进度/取消 UI 事件；03 §4.4（:278）、07 §3.5（:170）、08 K-1.1-04 三处同一口径；SPIKE-DRAG-1 若判定上游 CPUI `DragOut::virtual_files` 更优，须三处同步改口径后再实施 | 02 §5（:181）；03 §4.4（:278）；07 §3.5（:170）；08 K-1.1-04；REVISION §9.6 |
| D-R2-18 | P2 | 00 §0（:11）rev3 引用块从 rev2 行尾拆为独立引用行（原字面 `` `n `` 修正为真正换行）；已校验该行不再含字面 `` `n ``；§0 行 11 现为 rev2 引用行 + 空行 + rev3 引用行 + rev4 引用行 | 00 §0（:11–15）；REVISION §9.6 |

> **rev4 结论**：仅旧口径清理，无范围/架构/工时/版本门槛变更；设计 v2.0 rev4 可进入定稿，S-COD/S-14 实测与 C-1/C-2 待验证项不阻塞定稿。

### 9.7 对 reviewer-r2 复审 G7 追溯缺口的处置（rev5）

| 编号 | 级别 | 处置 | 落点（文件/节） |
|---|---|---|---|
| 复审项（G7 追溯） | P2 | 05 S-COD-3（`:46`）扩为「LZMA/LZMA2/XZ（G5–G6）与 BZip2（G7）：lzma-rust2 vs liblzma；libbz2-rs-sys vs libbz2」；测试方法补「tar.bz2/7z BZip2 对照 bzip2 1.0.8（libbz2-rs-sys）」；通过标准补「BZip2 压缩/解压均 ≥100%（G7）」；未达降级与 06 §5.3（`:236`）一致「HP 可启用 C libbz2 备选（许可审查），PR 保留纯 Rust 并标注」。06 C-3 依据列（`:358`）补「S-COD-3（含 G7）」。05/06 版本头与 README 升 rev5。 | 05 `:46`（及版本行 `:3`、修订记录 `:300`）；06 `:3`、`:358`；README L4 与 REVISION 行；REVISION §9.7 |

> **rev5 结论**：仅 G7 追溯对齐（一行 + 依据列 + 版本/记录），无范围/架构/工时/门槛变更；设计 v2.0 rev5 可进入定稿，S-COD/S-14 实测与 C-1/C-2 待验证项不阻塞定稿。

### 9.5 对 reviewer-r2 首轮评审 D-R2-01..14 的逐条处置（rev3）

| 编号 | 级别 | 处置 | 落点（文件/节） |
|---|---|---|---|
| D-R2-01 | P0 | 采纳 A §8.4.1 修订版：写前 intent、rename 后目录 fsync、journal 原子写、fsync 顺序；**A1b**（rename 后 journal 前）：校验相符→补记 committed 后继续（不覆盖/不静默丢弃），不符/不存在→不动文件转 recover 三选一；S-14/A1 kill 点纳入 | 03 §3.11（提交顺序、恢复 R1–R4、对抗测试）；07 §3.6 第 4/6/8/9 条（:155–198）；05 S-14 与 §4.4 原地解压行；00 §0 第 5 条；01 AC-S-10；REVISION §9.3 第 1 条 |
| D-R2-02 | P1 | 流式拖出统一 v1.1（Win/macOS）；SPIKE-DRAG-1 覆盖 NSFilePromise | 07 §0/§3.5；02 §4.3.5；03 §4.4；05 S-4/SPIKE-DRAG-1；00 §0 第 3 条；01 §2；README |
| D-R2-03 | P1 | 06 §5.3 新增唯一 G→判定阶段→08 版本→动作映射表：G5–G7/G11–G13→R0·v0.2；G1/G2/G8→R1·v0.4；G9/G10→R2·v1.0；G3/G4→R3·v1.2；R4 只做默认切换、不判 G；G4 的 R3/R4 分工写入 | 06 §5.3 表 + 注；06 §5.2 判定阶段列；08 §1 版本对照（R1 v0.4/R2 v1.0/R3 v1.2/R4 v1.3 最早或 v2.0）；REVISION 此表 |
| D-R2-04 | P0 | 08 补 v1.0 壳层 WBS：K-0.5-05 Win11 Sparse MSIX+IExplorerCommand 18 h、K-0.5-06 macOS Finder 扩展 10 h（共 28 h）；F-03 34→58 h；§2.8 模块族重算 | 08 §2.6/§2.8/§3；07 §2.2 对账表；README/00/01 工时同步 |
| D-R2-05 | P1 | 复核 DB-R2-04/08/12/18 正文：F-02 固实预览预算已入 07 §3.1；§3.4 写回安全对比已入；06 §4/§5 HP Deflate 允许 sirocco 且基准固定 libdeflate 1.27.1；06 §7.1 候选许可行已入并去 [待验证]；DB-R2-14 特性组合补入 06 §2.3/§8 | 07 §3.1/§3.4；06 §4/§5.2/§7.1/§2.3/§8；REVISION §9.2 DB-R2-04/08/12/14/18 |
| D-R2-06 | P1 | 08 补 Spike 工时：K-0.1-15（SPIKE-COD-0）3 h、K-0.2-09（SPIKE-EDIT-7Z 6 h + SPIKE-DRAG-1 8 h）14 h；F/L 行同步 | 08 §2.3/§2.4/§2.8；07 §2.2；05 S-COD-0/SPIKE-DRAG-1/SPIKE-EDIT-7Z |
| D-R2-07 | P1 | F↔K 逐项对账表（F-02/F-03/F-04/F-05/F-07/F-13/F-15/F-17/F-21 等）重算；F 表合计与 08 一致（v1.0 697 h；v0.1 301/v0.2 128/v0.3 88/v0.4 52/v0.5 98/v1.0 30） | 07 §2.2（对账表）+ F 表；08 §2.8/§3；00/01/README 数字 |
| D-R2-08 | P1 | FS 白名单改为 NTFS/APFS/ext4/btrfs（实测+分配单元/元数据/hole-punch 检测）；XFS/ZFS 须先纳入 S-14 实测矩阵并通过后才开放（03:227、07:157 一致）；FAT32/exFAT 拒绝理由=分配单元/元数据/崩溃一致性未验证且不在 S-14 矩阵，无 hole-punch 仅为附加理由 | 03 §3.11（:227–229）；07 §3.6 第 6 条（:186）；00 §0 第 5 条；01 AC-S-10；05 S-14；06? 无（仅 03/07） |
| D-R2-09 | P2 | token 每小时口径 2.15M 输入 / 0.19M 输出（1.5M×1.43、0.135M×1.43）；v1.0 累计输入 1,498.6M / 输出 132.4M / 未缓存 449.6M；v2.0 累计输入 2,511M / 输出 221.9M | 08 §4.1–§4.3、§7；00 §0 第 4 条 |
| D-R2-10 | P2 | 06 §0/§5.3 写入「条件目标、非时间承诺」终局口径：最快 v1.3、否则 v2.0 评估；到 v2.0 未达标保持 HP 默认、PR 长期可选；C-9 新增；08 K-1.3-01/K-2.0-01 切换部分为条件触发，未触发不消耗预算 | 06 §0 第 3/4 条、§5.3「终局口径」+ C-9、§10 第 6 条；08 §1/§5/§9；00 §0 第 1 条；README |
| D-R2-11 | P2 | 共享纯 Rust 实现抽为 `tuckvyn-codec-common`（HP/PR 普通依赖，同源）；feature 写法 `mode-hp = ["dep:tuckvyn-codec-hp"]`/`mode-rust = ["dep:tuckvyn-codec-rust"]`；PR 依赖断言阻断 C 绑定 crate、不阻断 common；§7.3 白名单允许 common | 06 §2.1（crate 树/依赖关系）、§3.1（Cargo 块 + feature 写法）、§7.3；02 §2.1（crate 行、依赖关系）；04 §2 注 |
| D-R2-12 | P2 | 07 TAR 编辑明确移出编辑范围（仅保留只读/解压）；F 表 21 项（F-01..F-21）；00/06/README/REVISION 中 F-22 引用改为 F-01..F-21 | 07 §2.2/§3.4（TAR 不支持条目编辑）；07 修订记录；REVISION §9.1；README/00 校验 |
| D-R2-13 | P2 | 06 §4 标题改「目标选择；待 S-COD 认证」，并加认证状态段（LZMA/BZip2/AES/Store/CRC 仅 A 级自述；Brotli/LZ4 HP 未定；Deflate/Zstd 待 S-COD）；§1 最优定义注明须 S-COD 认证；04/00/01/README 去掉「每算法最优/实测最优」措辞 | 06 §1/§4/§9 C-3；04 §1.4/§2/§3；00 §0 第 1 条；01 §0 第 3 条；README 第 1 条/索引 |
| D-R2-14 | P2 | 验收映射明文：07 §3.6 第 9 条 + 03 §3.11 + 05 S-14 写「验收用例原文 = A §8.4 的 A1–A12（含 A1b/§8.4.1）+ §8.3 G1–G12」，并逐条列 G8（保留归档直达、首屏预检所需/可用/预计峰值）、A5（取消 ≤1 s、part 清理/可识别、残留清理不误删用户文件）、A10（同归档/输出并发保护、句柄相对 no-follow）、A11（check <1 s）；A9 白名单同 D-R2-08；01 AC-S-10 同步 | 07 §3.6 第 9 条；03 §3.11 验收段；05 S-14 与 §4.4；01 AC-S-10 |

## 10. v2.1：编解码核心复用分层与模块命名同步（2027-01-02）

> 依据：用户 2027-01-02 指示——模块设计名称同步更新；编解码核心应能被其他项目复用，可调整模块层次。本轮只调整 crate 边界/命名/构建方式，不改变 v1.0 范围、格式矩阵、性能门槛与总工时（697 h）。

| 编号 | 级别 | 处置 | 落点（文件/节） |
|---|---|---|---|
| U-01 | 架构 | 新增 `tuckvyn-codec`（纯 API 契约/能力/错误）、`tuckvyn-codec-common`（共享纯 Rust 算法，按算法 feature 默认空）、`tuckvyn-codec-hp`/`-rust`（两 provider）、`tuckvyn-codec-suite`（唯一模式装配/默认 provider、`provider()`/`caps()`、`mode-hp` 默认/`mode-rust` 互斥）、`tuckvyn-codec-conformance`（dev-only 双 provider 差分）；产品包按包名构建，禁止 `--all-features` | 09 全文；02 §2.1/§5；06 §2/§5/§7；05 §4.6；08 K-0.1-01/04/05/14、K-0.4-01、§2.8 |
| U-02 | 架构 | 格式层 `tuckvyn-format-*` 只依赖 API 并由 `tuckvyn-app` 注入 provider；桌面/CLI/MCP 只依赖 `tuckvyn-app`；外部项目可直接依赖 `tuckvyn-codec` + common/provider/suite | 09 §3/§5；02 §2；00 §5；README |
| U-03 | 命名 | 模块族/交付物统一为 `Tuckvyn-*`：`Tuckvyn-desktop`（CPUI 壳）、`Tuckvyn-tray`、`Tuckvyn-core`、`Tuckvyn-format-*`、`Tuckvyn-codec*`、`Tuckvyn-security`、`Tuckvyn-io`、`Tuckvyn-platform*`、`Tuckvyn-inplace`、`Tuckvyn-app`、`Tuckvyn-cli`、`Tuckvyn-mcp`；构建名 `Tuckvyn` 与 `Tuckvyn-rust`（PR 默认后 HP 再改 `Tuckvyn-hp`）；临时前缀 `.tuckvyn-*`；移除旧 `archive-*` 口径 | 02 §2.1/§5；03 §2/§4；04 §2；05 §4.6；06 §2/§7；08 §2.8；00 §5；根 README；`docs/analysis-a` 同步新名；评审记录保留历史原文并加版本注 |
| U-04 | 文档 | 新增 09；更新设计索引/总索引/总览/根 README；根 README 按用户要求只描述本项目愿景、功能 TODO 与大致计划，不提及其他项目 | 09；docs/design/README.md；docs/README.md；docs/00-final-overview.md；README.md |

> **v2.1 结论**：范围/工时/门槛不变；分层与命名同步完成，待实现阶段以 K-0.1-04/05 的 feature 矩阵与外部复用干跑验证。
