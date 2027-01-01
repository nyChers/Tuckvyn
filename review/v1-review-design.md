# 评审报告：设计 v1（00-prd / 01-mvp / 02-architecture / 03-security-and-formats）

> 更名注（2026-12-31）：原文产品工作代号 Kestrel 已由用户正式定名为 **Tuckvyn**，产品名与标识已统一替换；评审结论与日期不变。
> 模块名注（2027-01-02，v2.1）：本文评审时使用的旧模块名（如 `desktop-cpui`）已于 v2.1 统一为 `tuckvyn-*`、`tuckvyn-desktop`（见 REVISION §10）；评审原文作为历史记录保留，结论与日期不变。
- 评审人：评审员（独立）；日期：2026-12-30
- 评审基线：design 分支 `1d9d5a1`（00-prd.md、01-mvp.md）+ 评审时未提交的工作树版本 02-architecture.md、03-security-and-formats.md（v1.0）；tech-research.md 见另册 `tech-research-review.md`。截至评审时 design 树尚无 04-tech-selection.md、05-roadmap-and-testing.md、REVISION.md。
- 方法：通读四份文档 + 交叉核对 00/01/02/03 与 tech-research 的条款一致性 + 对涉及的事实声明做一手复核（crates.io API、RustSec）。
- 结论：**架构方向与拆分正确，文档质量高；P0=0，P1=7，P2=9——暂不通过定稿**。P1 均为可在 v1.1 内收口的条款级修订（事实更正、口径统一、验收可执行化、引用文档落地），不推翻架构。P1 全部关闭且 04/05 落地复核后，设计定稿通过（见 §5）。

## 1. 总体评价（值得保留的设计决策）

- 引擎/UI 严格解耦（仅 `desktop-cpui` 依赖 cpui）、安全在引擎路径（禁用各库 `extract()`）、单进程无 WebView、有界队列与协作式取消、格式层不做安全写盘——与用户"纯 Rust 优先 + 跨平台桌面级"目标一致，也把 A/B 两方事实吸收到了可验收条款。
- 安全默认（P0 拒绝一切链接条目、路径词法+组件校验+符号链接组件检查、配额与"超限不截断"、逐条原子提交且不做跨目录事务）比 ZipLark/Ziplyn 公开做法更严且写明了代价（部分成功语义、AC-S-06）。
- P0/P1/P2 分期与"不做"清单清晰；RAR 写不做、7z 不默认链 7-Zip C++、unrar 仅 opt-in 且 CI 断言默认树无 UnRAR 派生件——合规边界正确。
- 风险与未验证项标注（[A]/[B]/[待验证]/Spike S-9/S-10 等）基本到位，`sevenz-rust2` 互通、CPUI 0.1.0 版本级 API、打包签名均列为 Spike 而非既成事实。

## 2. P0 问题

无。

## 3. P1 问题（阻断定稿，按严重程度）

### D-P1-1 [P1] `bzip2` 后端事实错误已扩散进四份设计文档，导致 pure-rust 档能力/许可/依赖审计结论反向
- 位置：00-prd §6 H7「默认构建链接 C 后端（zstd/bzip2）」；01-mvp §2.1「默认构建（C 后端 zstd/bzip2 允许）」、§3 #2 备注「纯 Rust 档无 bzip2（写/读均降级）」；02 §1.5「少量 C（zstd/bzip2）」、§2.1 能力矩阵 bzip2 行与表下注「默认构建无 C 不成立：默认含 zstd/bzip2 C 后端」；03 §1 矩阵 Bzip2 行/ZIP、tar.bz2 行、单流 bz2、「pure-rust 档 bz2/zst 降级」、§1.1「接受 C 后端 bzip2-sys」、§5.1「pure-rust 构建（无 C zstd/bzip2）」。
- 事实（评审员 2026-12-30 用 crates.io API 复核，详见 `tech-research-review.md` 顶部更正与 TR-P1-4）：zip 9.10.1 `bzip2 = ["dep:bzip2","bzip2/default","_bzip2_any"]`、`bzip2-rs = ["dep:bzip2","bzip2/bzip2-sys",…]`；bzip2 0.6.1 `default = ["dep:libbz2-rs-sys"]`，libbz2-rs-sys 0.2.8 为纯 Rust 实现、许可 `bzip2-1.0.6`。**默认 `bzip2` 特性是纯 Rust；`bzip2-rs` 才是 C。** 只有 zstd 默认是 C（`zstd-rs` 才加 `zstd/rust-backend`）。
- 影响：pure-rust 档应支持 BZIP2（ZIP 读、tar.bz2、单流 bz2），"纯 Rust 档无 bz2/降级"不成立；H7 的许可与构建成本对象应改为 zstd C（及可选 bzip2-sys，若启用）；验证要求"无 C 符号/依赖树"的预期包集合也反了。
- 关闭条件：四份文档上述位置全部翻转；给出标准构建与 pure-rust 档的**显式特性清单**（zip：aes-crypto、bzip2、deflate、deflate64、lzma、ppmd、xz、time，zstd 视档；**禁止启用 bzip2-rs**）；pure-rust 档 = 无 C（zstd 关闭或 `zstd-rs` 过 S-8 后开启）；libbz2-rs-sys 的 `bzip2-1.0.6` 许可与归属文本经法务确认并随包 NOTICE；CI 断言 pure-rust 树含 `libbz2-rs-sys`、不含 `bzip2-sys`；01-mvp AC-F-03/AC-P-04、00 §6 H7 相应更新。

### D-P1-2 [P1] 安全路径校验存在 check-then-act（TOCTOU）缺口，设计只写了"校验前置"，未写"写入时如何保证不跟随"
- 位置：03 §3.1 第 4 步（`symlink_metadata` 检查父目录链、最终写入路径 `starts_with(root)` 且无链接组件）；§3.2「创建前以 `symlink_metadata` 对已存在路径不跟随检查」；02 §4.3.2 第 4~6 步（临时根建在 `target_root/.tuckvyn-partial-<taskid>/` → 逐条写 → rename）；03 §3.5 同。
- 问题：① 校验与落盘/rename 之间存在时间窗：攻击者（同机进程/另一并发任务/用户正在操作的目标目录）可在校验后把目标下任一既有父目录换成符号链接（或 junction/挂载点），后续按路径字符串写入即越界；② 临时根直接建在 `target_root` 下，创建与遍历本身就要穿越已存在的父组件链；③ 03 §3.5 自己写「逐条目临时文件 → 逐个 rename」且超限"回滚"——已 rename 的成功条目无法回滚，与 §3.3「超限语义：中止并回滚」、AC-S-06「无半成品、原文件不受影响」措辞冲突（若中途超限或崩溃，前几条已提交）。
- 关闭条件（三选一并在设计写明选中理由，推荐 A 或 B+C）：
  - A. 所有阶段（建临时根/建子目录/写文件/rename）用逐组件 **no-follow 打开与创建**：Unix `openat(2)` + `O_NOFOLLOW|O_DIRECTORY`/`mkdirat`，Windows `CreateFileW` `FILE_FLAG_OPEN_REPARSE_POINT` 打开父句柄并校验 reparse tag，句柄相对操作；preflight 的 `symlink_metadata` 只作拒绝前置、不作为安全依据；提交时在同一句柄上 rename。
  - B. 在**同盘新建的私有暂存目录**（O_EXCL，不穿越目标内任何既有组件；如 `<target_root>` 的同盘兄弟目录 `<parent>/.tuckvyn-tmp-<random>`，或目标盘根下应用私有目录）内物化全部条目与目录树，最后以 no-follow 语义逐顶层条目 rename 入目标；如仍逐条实现，明确"顶层提交前为全量准备、提交段为短临界区"。
  - C. 无论 A/B：在 `ExtractPolicy`/`SafeRelPath` 合约里写明"路径校验不提供 TOCTOU 保护，保护由写入器 no-follow 语义提供"；AC-S-06/AC-S-01 增加测试：目标内预置符号链接父目录、并发替换父目录、目录条目与文件条目交错、提交中途强杀；并同步修正 §3.3/§3.5/AC-S-06 的"回滚"措辞为「已提交条目保留并报告 CompletedWithWarnings；提交前失败/超限删除临时根；覆盖语义下提交前旧文件不变」。

### D-P1-3 [P1] 验收标准不可执行/与设计口径冲突（01-mvp §4）
- 逐条：
  1. AC-F-01/02/04 要求 7-Zip 26.06、Bandizip 8.03、WinRAR 7.30 三平台对产出的 ZIP/TAR/7z 互读 100%，但三工具并非三平台都有（Bandizip 为 Windows/macOS，WinRAR/GUI 主要 Windows），未定义在哪个环境、如何取得、许可如何；AC-F-02 的样本生成工具（7-Zip/Bandizip/WinRAR）与 00 §4 的 "互读 100%" 同样没有执行矩阵。关闭：给出兼容性矩阵执行表——例如"产物跨平台生成，统一送到 Windows 参考 VM（固定版本 7-Zip 26.06/Bandizip 8.03/WinRAR 7.30，记录下载来源与许可）验证打开/解出校验和一致；Linux runner 用 7z/tar 做可得的对照；macOS 用 7z/Keka/unzip 或只做 OUR 产物在 Windows 参考机的单向验证"；明示 P0 必需场景清单（哪些方法/加密/固实）。
  2. AC-P-03「日志不含文件名/路径（除非用户开启调试）」与 02 §8「默认 info 日志字段…仅显示名或哈希/相对名」、02 §4.2 Progress `current`「仅显示名，日志勿记全路径」、03 §3.6「日志不记路径」矛盾——默认日志到底记不记显示名/相对名？关闭：二选一并统一 01/02/03/§4；建议以"默认不记任何文件名（含显示名），只记格式/条数/错误码；调试级需显式开启"最保守，或明确"允许显示名（basename）、禁止完整路径"并给 grep 断言。
  3. AC-S-03「被拒绝**或**安全改名并在报告说明」——"或"让验收不可判定，且与 03 §3.1「设计：拒绝并报告（不自动改写）」冲突。关闭：冻结为确定性规则（保留名/ADS/尾随点空格/超长一律拒绝；或逐类给确定改名算法与冲突后缀规则），AC 与 03 同一句。
  4. 01 §2.1 与 00 §7 声称 P0 含 7z AES-256/固实写入，AC-F-04 又写"依赖 S-9，不支持则移入已知限制"；00 §1/§7 P0 未标条件。关闭：统一标注为"P0 承诺（条件：S-9 通过；否之降级 P1/已知限制）"，并在 05 里程碑给 S-9 决策点（见 D-P1-5 依赖 05）。
  5. AC-S-08「至少不互相破坏（锁**或**重命名策略）」不可判定；03 §3.5 跨进程锁为 P1，而 01 §2.1 的 P0 单实例依赖 cpui-desktop SingleInstance「若 S-7 失败则 P1」——若 P0 交付时 SingleInstance 不成立且无跨进程锁，两实例写同一目标根即无保护。关闭：写明 P0 并发保护 = 进程内同根互斥 +（SingleInstance 若可用）；若 S-7 不通过，把跨进程锁提升到 P0；AC-S-08 给确定期望（后到任务排队/拒绝，结果可解释，无混合写入）。

### D-P1-4 [P1] P0 验收未覆盖 P0 已承诺的读取能力，承诺与方法/样本清单不一致
- 位置：01 §2.1 ZIP 读承诺 Store/Deflate/Deflate64/Bzip2/Zstd/LZMA/XZ/PPMd + ZipCrypto/AES-256；AC-F-02 样本只有 Deflate64/Bzip2/Zstd/LZMA + ZipCrypto/AES-256，缺 XZ、PPMd、AES-128（03 §1 写 AE-1 读支持[待验证]）；03 §1 7z 行把 BZIP2/PPMd/DEFLATE/LZ4/ZSTD 读列为「P0（按 crate 特性默认含）」，而 01 §2.1 仅写 7z 基础 LZMA2 且 AC-F-04 样本仅 LZMA2。
- 问题：要么承诺了不可验收的能力，要么把额外解码器（新增攻击面）默默拉进 P0。A/B 都强调格式解析是攻击面，P0 范围应"窄而正确"。
- 关闭：逐方法定级并给出样本（每条 P0 读方法至少一个由外部工具生成的样本 + 一个损坏样本）；AES-128 要么给样本、要么 P0 只承诺 AES-256 并在 03 §1 改为报错不承诺；7z 的附加方法读要么降为 P1 并让 03 同步，要么在 01 §2.1/AC-F-04 列出样本与错误处理；P0 读承诺总表（格式×方法×加密×P 级×AC 编号）作为附录或在 03 §1 加"是否 P0 验收"列，01 与 03 一致。

### D-P1-5 [P1] 主设计引用文档缺失，定稿无法核对交叉条款
- 位置：00/01/02/03 均引用 `04-tech-selection.md`、`05-roadmap-and-testing.md`、`REVISION.md`；03 的「04 §3/§5/§6」（依赖版本、两层许可、CI 断言）、「05 §4/§6」（测试层级、风险登记）、02 §3/§8 的 SPIKE 引用、01 §5 的「05 §4/§6」目前都无对应文件。`02-architecture.md`、`03-security-and-formats.md` 仍为未提交工作区文件（`??`）。
- 关闭：04/05/REVISION 落地并提交，04 给出依赖表与 CI 命令（cargo-deny/audit/树断言/SBOM/许可清单）、05 给出 S-1..S-13 判据与 M0/M1/M2/M3 里程碑门、风险登记（CPUI 0.1.0 年轻、sevenz-rust2 互通、rars 法务、签名证书、Bandizip/WinRAR 许可）；把 04 §3 的依赖表与 tech-research v1.2 对齐（含 bzip2 更正）；全部提交后评审员逐条核对交叉引用。

### D-P1-6 [P1] PRD H4 / 03 §2.2 的 rars 门槛缺许可与来源项（同 TR-P1-3）
- 位置：00 §6 H4「`rars` 0.13.6 读取与 UnRAR 对照 ≥99% 无静默错误 | 自述[B]，未实测 | S-10」；03 §2.2 产品决定 2 的 S-10 判据只列兼容性与 panic；01 §2.2「RAR/RAR5 只读：`rars`（纯 Rust，Apache-2.0）为默认候选」。
- 关闭：H4 与 03 §2.2 / 05 的 S-10 判据增加：① crates.io 元数据与仓库 LICENSE 文本一致（Apache-2.0）且依赖树无 UnRAR 派生件；② 算法来源/清洁室声明与贡献者来源核查；③ 法务书面意见；④ 通过前对外不得称"纯 Rust RAR 读取"，如不通过按既有回退（可选 unrar 非默认/无 RAR）。06/03 表述与 tech-research 工作树正在补的四门槛一致后复核。

### D-P1-7 [P1] 范围与定位自相矛盾：P0 不含 RAR 读/右键关联却称"可替代 Bandizip 日常使用的最小产品"；单流格式在 PRD 内自相矛盾
- 位置：01 §1「P0（MVP）不做就不构成"可替代 Bandizip 日常使用的最小产品"」vs 01 §2.1 明确不在 P0：RAR 读、右键菜单/文件关联（均为 P1）；Bandizip 日常核心恰是右键解压与 RAR 只读。00 §1「在 ZIP/7z/TAR 上做到 Bandizip 级日常体验」收敛，但 §7 P0 列表含「tar.xz/tar.bz2/tar.zst 与单流 gz/bz2/xz/zst 读」，而同文 §3.3「P0 聚焦 4 个格式族（ZIP/TAR/GZ/7z），P1 加 RAR 读与单流压缩格式」与 §7 直接冲突；「4 个格式族（ZIP/TAR/GZ/7z）」把 GZ 与 TAR 并列也乱。
- 关闭：① PRD §3.3 与 §7/01 §2.1 统一：单流读（gz/bz2/xz/zst）定级（建议 P0，按 01 现状，则改 §3.3）；② 把"替代 Bandizip 日常"改为带条件的目标陈述（P0+P1 的 RAR 只读 + 右键/关联完成后达成；P0 是基础 MVP），并把"用户最看重右键/RAR"列为 PRD §6 待验证假设（H1 同访）；③ 00 §7 P0 7z 写入加 S-9 条件（D-P1-3 第 4 点）。

## 4. P2 问题

| 编号 | 位置 | 问题 | 建议 |
|---|---|---|---|
| D-P2-1 | 00 §3.3 | 「ZIPX 写入：Bandizip 扩展格式，方法集不公开/不稳定」——ZIPX 系 WinZip 提出的多方法 ZIP 变体，方法（LZMA/PPMd/XZ/BZIP2/Zstd/Deflate64 等）公开但跨厂商支持不一致、Bandizip 扩展行为未公开；归因为"Bandizip 扩展格式"不准确 | 改为"多方法 ZIP 扩展、跨工具兼容不一致、我们不承诺写"，保留不做结论 |
| D-P2-2 | 03 §3.3 | 「zip 9 条 RustSec 中多条与预分配相关」——9 条中关键词明确涉及分配的为 2026-0429（unbounded-allocation/DOS）与 0547（panic/allocation），其余多属 `extract()` 符号链接/权限/路径穿越/解析差分；表述不精确。另 §3.3「配额…含关闭但需显式」与 02 §4.3.2 第 3 步「P0 不提供忽略安全开关」需澄清 | 精确化公告归类并引 RustSec 原文；写明"路径/链接/名称规则 P0 不可关闭；配额可配，关闭需显式且 UI 提示风险" |
| D-P2-3 | 03 §3.1 第 5/7 步 | ①「含 `:` 的组件（除 TAR 的 `./` 前缀语义外）」括号与冒号 ADS 无关，疑误写；②「Windows/macOS 默认大小写不敏感」——macOS 可格式化为大小写敏感 APFS，应按目标文件系统实测/探测而非按 OS 假定；③ 未提 Unicode 规范化碰撞（APFS/HFS+ NFD 归一化下 `é` 两码点同名） | 删/改括号；大小写与归一化策略在准备阶段按目标 FS 探测并纳入 `CaseCollision` 检测；AC-S-03 加相应样本 |
| D-P2-4 | 03 §3.5、02 §3/§7 | ① 启动清扫 `.tuckvyn-partial-*` 只写"属本用户、非链接"，应要求目录内有自有标记文件（如 `.tuckvyn-owner` 含安装 ID/任务 ID），否则可能误删用户同名目录；② 隐藏临时根放在用户目标目录内，崩溃后残留对用户可见/易被误打包，说明取舍或改同盘私有暂存区；③ 02 §7「并发任务 worker = min(4, cores-1)」单核为 0，与 §3 `max(1, cores-1)` 不一致 | 清理加标记校验与只清自身命名空间；统一并发公式；临时区取舍与 D-P1-2 一并定 |
| D-P2-5 | 02 §4.1/§4.2/§4.3.2 | ① 第 3 步「策略 Strict（默认）」未定义（`ExtractPolicy` 无 Strict 字段；§4.3.2 冲突策略又是另一概念）；② AppEvent 枚举缺 `ConflictDetected`（第 5 步"UI 回复"通道未定义）与密码回复/确认事件类型；③ TaskSpec 用 `SecretString`，正文用 `zeroize::Zeroizing<Vec<u8>>` | 统一术语（`SecurityPolicy` 的 OnReject 行为 vs `ConflictPolicy`）；补齐事件枚举或改写第 5 步实现描述；统一 secret 类型 |
| D-P2-6 | 01 §1、00 §4 | 「M0–M2 约 10–12 周（2–4 人）」为未分解的占位估算，关键路径风险（CPUI 0.1.0 仅 1 个月、S-1..S-9 未做、三平台打包签名证书未定、法务等待未含）未量化；B 已因"2–4 人月"批评同类无依据估时 | 在 05 给按里程碑的人日分解或明确标"占位，M0 末校准"；风险登记列 CPUI/sevenz-rust2/rars 法务/签名四红线及触发后的范围裁剪顺序 |
| D-P2-7 | 00 §4 vs 01 AC-Q-02 | PRD 性能目标写"≥ 同机 7-Zip/Bandizip 的 70%"，MVP 只对 7-Zip；Bandizip 基线未定义平台/版本/样本 | 统一对照工具与版本（7-Zip 26.06 为主，Bandizip 8.03 为可选参考），或两边同列 |
| D-P2-8 | 02 §4.3.3 第 2 步 vs 03 §3.6 | 创建归档源符号链接"默认跳过**或**报错"未冻结；03 §3.6 已定"跳过并警告、不跟随" | 02 改为与 03 同一句；并明确目录内遇到符号链接是跳过并警告，继续其余条目 |
| D-P2-9 | 01 §2.1 第 25 行、03 §1 注 | 01「P0 可选支持压缩写入（按后端可用性）」——P0 验收不能含"可选"；03 §1 注「单流 .gz P0 可写（简单）；bz2/xz/zst 写 P1」 | 01 明确单流写 P0=仅 .gz（gz 为 P0），bz2/xz/zst 写 P1；删"可选"措辞或移到 P1 |
| D-P2-10 | 03 §4 | ZIP 非 UTF-8 名解码写"UTF-8 合法→UTF-8；GB18030 常用→可配置；默认 CP437 与 GB18030 均需用户可切换"，未给确定默认顺序；全 ASCII/短 GBK 序列的 UTF-8 合法性启发式边界未说明 | 定默认顺序（bit11 优先 → 合法 UTF-8 → CP437；中文环境设置可选 GB18030/GBK 预置）与切换 UI 语义；列入 05 的编码样本（GBK/CP437/Shift_JIS/无 bit11 的 UTF-8） |
| D-P2-11 | 03 §1 第 21 行 | 「AE-1 读支持[待验证]，不支持则明确报错」——与 D-P1-4 AES-128 定级一并闭环；`zip` 对 AE-1 支持需实际构建 S-8 验证 | 并入 D-P1-4 处理 |
| D-P2-12 | 03 §3.4 | 「ZIP…AES 条目需校验认证码（HMAC，`zip` 9.x 已修 RUSTSEC-2026-0545；仍须确认读取路径实际校验）」——评审员已核 rustsec.org：0545 = "AES entries returned without checking their authentication code when the data ends early or is empty"，patched >=9.0.0（故 9.10.1 已含），但修复针对提前 EOF/空数据；设计应把"截断 AES 条目提前返回 EOF 时不得提交明文"写成显式验收样本 | AC-S-05 增加 0545 场景样本（截断 AES 条目/AES 空条目），并引 rustsec.org/advisories/RUSTSEC-2026-0545.html |

## 5. 复审与定稿通过条件

1. 四份设计文档（00/01/02/03）+ 04/05/REVISION 全部提交到 `docs/design`，`02`/`03` 不再是未提交文件；提交号回报评审员。
2. D-P1-1..D-P1-7 逐条关闭，评审员在 `review/design-re-review.md` 记「关闭/未关闭+依据」；P2 可关闭或说明取舍。
3. tech-research v1.1 工作树中对 bzip2 的翻转、§2.5 表、rars 四门槛、符号链接口径需提交后复核（见 tech-research-review.md；TR-P1-1/2/3/4）。
4. 分析员 A v3（含 N1 修正）、B v2（B-P1-1..6）已提交或逐条回应；A/B 的未关闭 P1 不阻断设计定稿，但需在设计或修订中吸收（B-P1-2 的 rars、B-P1-3 的 zstd C 表述已吸收）。
5. 满足 1–4 后，评审员在 task-6 给出「设计定稿通过」结论，并进入 task-10 合入流程。

## 6. 已核实为真的设计事实（本轮抽查）

- rustsec.org/advisories/RUSTSEC-2026-0545.html：title「zip: AES entries returned without checking their authentication code when the data ends early or is empty」；Patched `>=9.0.0`；Reported 2026-10-22。设计 03 §3.4 的"已修"结论成立。
- RustSec advisory-db 的 zip 公告关键词：2025-0168 file-overwrite/symlink/path-traversal；2026-0367 privilege-escalation/suid/sgid；0368 symlink；0369 symlink/permissions；0429 dos/symlink/unbounded-allocation/extract；0546 symlink/path-traversal/extraction；0547 panic/allocation/legacy-zip；0548 parser-differential/local-file-header/central-directory —— 设计称"9 条 RustSec"（含 0545 与 2025-0168）数量正确，与"禁用 extract()/自研安全管道"的动机一致。
- crates.io API：tar 0.4.47（MIT OR Apache-2.0，2026-12-14）、ppmd-rust 1.6.0（CC0-1.0 OR MIT-0，2026-12-11）、deflate64 0.1.12（MIT，2026-03-23）、zopfli 0.8.4（Apache-2.0）、libbz2-rs-sys 0.2.8（bzip2-1.0.6，2026-12-15）——与架构师工作树补充一致（待提交后正式引用）。

## 7. 备注（追踪）

- 评审员此前对 bzip2 后端的转述错误已在本报告与 `tech-research-review.md` 更正；以本报告 D-P1-1 为准。
- 02/03 为工作树未提交版本（评审时 `git status` 显示 `??`），若架构师在提交前已修订相关条款，以复审记录为准。
