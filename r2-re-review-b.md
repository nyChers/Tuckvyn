# 复审记录：分析员 B（v2 @c22fa4f + v2.1 @4f0396a）

- 评审员：reviewer　复审日期：2026-12-30（Asia/Hong_Kong）
- 依据：`git diff`/`grep` 核对 `docs/analysis-b/competitor-analysis.md`、`evidence.md`、`review-notes.md`、`REVISION.md`（v2 `c22fa4f`、v2.1 `4f0396a`），以及评审员对 crates.io 的独立抽查（见 §3）。
- 对应首轮意见：`review/v1-review-b.md`（B-P1-1…6、B-P2-1…4）。

## 1. 首轮 P1 关闭核对

| 编号 | 首轮问题 | 状态 | 核对依据 |
|---|---|---|---|
| B-P1-1 | 证据强度未按统一框架分层，核心结论缺一手锚点 | **已关闭** | v2 全文重写：每条关键结论标注证据编号（E01…E60）、抓取日期与 [A]/[B] 强度；`evidence.md` 重排，新增 E49–E60；首轮点名的「Unity/WebView 性能」「Bandizip 价格」等均给出官方页原文或明确标 [B] 未复现 |
| B-P1-2 | Ziplyn/ZipLark 同名歧义与宣传夸大 | **已关闭** | §2 §3 消歧：Ziplyn = Astral-Yang/ziplyn（GPL-3.0，早期 8 天/10 天样本限定为「存在可运行样本」而非性能结论）；ZipLark = ziplark.com/v0.7.0 vs 官网 0.6.0 标注不一致；36★；性能自述均标 [B]；未把自述当事实 |
| B-P1-3 | RAR/C 后端口径与「LibreOffice/LangChain」臆测 | **已关闭** | `grep -c "LibreOffice\|LangChain"` = 0（正文与证据表均已删）；bzip2 行改为「默认 libbz2-rs-sys 纯 Rust；bzip2-rs=C 禁用」（E43/E57）；zstd 默认 C、pure-rust 档待 S-8；liblzma 在 v2.1 已改为 C 绑定（见 §2） |
| B-P1-4 | BreeZip 评分/价格/更新数据不可靠 | **已关闭** | §2.5 BreeZip 行改为 Microsoft Store 2026-12-30 复抓：**4.7/5（51,649 条）**、构建日期 **2026-12-04**、Premium **US$9.99/年 或 US$19.99 买断**、「No Ads」在 Premium 权益列、10 台设备（E21）；旧 4.4/824 已撤回；评审员抽查 Store 未复核评分，但 B 给出页面快照与截图证据，且与旧值自洽修正（首轮问题正是旧值来源不明） |
| B-P1-5 | 压缩炸弹无量化、把测试当事实 | **已关闭** | 正文改用「比值 >1000 触发提示 + 总量配额 + 解压上限」的设计原则（引用设计 D-B-R2 建议）；删除无来源百分比；安全定位改为「安全默认」而非绝对安全 |
| B-P1-6 | 竞品范围遗漏/维护状态推断 | **已关闭** | 新增 2.10 Keka（闭源，不能称开源；官网免费/App Store 付费、价格待验证）、2.11 WinZip 三档订阅（金额未取得）、WinRAR 40 天试用、7-Zip/PeaZip/NanaZip；维护活跃度改以「最后版本/构建日期」为据，不再用版权年推断（BreeZip 版权年推断已在 §2.5 删除） |

首轮 P2（B-P2-1…4）：全部关闭。v2 已统一 BreeZip/ZipLark/Ziplyn/CPUI 数据口径为 [A]/[B] + 日期；CPUI 采用 GitHub API 快照（3,055★/183 fork/284 commits）；WinZip 价格缺项标「未取得」而非推断；Bandizip 价格改为 2026-12 快照并注明不用于定价决策。

## 2. v2.1（4f0396a）补充核对

| 编号（B 自编号） | 级别 | 内容 | 评审员裁定 |
|---|---|---|---|
| D-B-P1-1…8（B 的 review-notes §2.4） | B 自评已修/收敛/部分 | v2.1 自评 D-B-P1-1/2/6/7/8 已修、P1-5 已收敛、P1-3 措辞保留、P1-4 部分 | 与评审员对 design@74172a0 的核对一致：D-B-P1-3 在 03 §2.2 已按「字面义务 + 保守政策」重写 → 关闭；D-B-P1-4 Windows 替换 API 在 03 §3.5 已改 ReplaceFileW 优先、不假设原子 → 关闭（04 §5/03 L225 措辞统一列入 D-R3-P2） |
| D-B-R2-1 | P1（合入前） | 02/03 引用 04/05 悬空 | **已关闭**：04/05 已于 74172a0 提交，引用可核对；README 索引已列 00–05 + tech-research + analysis-review + REVISION |
| D-B-R2-2 | P2（产品对等） | 03 §4 ZIP 文件名默认 CP437、不自动猜 GBK，而 Bandizip 自动检测代码页 | **保留为 P2 说明，非阻断**：设计已给出「bit11→UTF-8 严格校验→CP437；中文环境预置可切换 GB18030/GBK；UI 显示原名与编码来源」并写进 05 编码样本；这是有意的安全/一致性取舍，不视为缺陷。建议在 00 §2 竞品表备注「GBK 无标志 ZIP 需手动切换编码，P0 已知限制，P1 评估按 locale 启发式」 |
| D-B-R2-3 | P2（对外口径） | P0 worker 池 min(4, cores-1) 单线程流式 vs Bandizip 多核 16–64 线程 | **保留为 P2 说明，非阻断**：AC-Q-02 以 7-Zip 单线程为门槛、Bandizip 仅参考，口径自洽；建议 00 §4 风险或 04 §1 备注「多线程解压不在 P0，P1 评估」 |
| D-B-R2-4 | P3 | 02/03 头部版本号与 README 同步、03 §5 atomic_replace 措辞 | 已在 74172a0/REVISION 更新；03 §5 残余「MoveFileEx/ReplaceFile」措辞并入 D-R3-P2 |

## 3. 评审员独立抽查（2026-12-30，crates.io API）

| # | 声明 | 抽查结果 | 置信度 |
|---|---|---|---|
| 1 | `rars` 0.13.6 Apache-2.0，默认含 `write` | max 0.13.6，Apache-2.0；default = write/parallel/recovery/encryption/cjk-names；`write` 依赖 getrandom/libc。B 的「default-features=false 仅读」正确 | 高（API + 文档） |
| 2 | `rar` 0.6.2 MIT 仅提取、近期发布 | max 0.6.2（2026-12-28），MIT，features 空；**crate 累计下载 11,974、0.6.2 版本下载 19**（B 写「累计下载 19」应更正为版本下载） | 高 |
| 3 | `liblzma` 0.4.9 是 C 绑定 | max 0.4.9（2026-10-19），MIT OR Apache-2.0，features 全为 `liblzma-sys/*`（bindgen/static/parallel/wasm 等）→ C 绑定确认；B v2.1 已关闭 | 高 |
| 4 | `zstd` 0.14.6 BSD-3-Clause | 确认；`lz4_flex` 1.0.1 MIT；`libbz2-rs-sys` 0.2.8 bzip2-1.0.6；`bzip2` 0.6.1 默认 libbz2-rs-sys（B/A/design 一致） | 高 |
| 5 | `rars` 下载量「约 311k」 | crate 累计 311,417；0.13.6 版本 9,423 → 表述应注明「crate 累计」 | 中（表述精度） |
| 6 | B §6.4「sevenz-rust2 默认 bzip2 经 bzip2 0.6 default 纯 Rust」 | 未验证（评审员未查 sevenz-rust2 Cargo.toml）；A 标「待验证」更准确。B 应同步标待验证 | — |

## 4. 结论

**B v2/v2.1：通过。** 首轮 P1×6、P2×4 全部关闭；v2.1 新增的 D-B-R2-1（P1）已由 design@74172a0 关闭；D-B-R2-2/3 为 P2 说明项，不阻断设计定稿，已转 architect 作为备注建议；B 文档自身尚有 3 处 P3 级表述精度（`rar` 版本下载数、`rars` 累计下载口径、sevenz-rust2 默认 bzip2 断言标「待验证」），请 B 在下次修订顺手处理，不影响本阶段结论。

## 5. v2.2（7ec8025）核对与最终结论（2026-12-30）

**提交**：`7ec8025 docs(analysis-b): v2.2 精度修订（评审员 P3 三项）并追加对设计 04/05 的扫描（D-B-R2 核销与 D-B-R3-1..10）`，改动仅 `docs/analysis-b/`（REVISION/competitor-analysis/evidence/review-notes），基线 `4f0396a`。

| 项 | 评审员核对（`git show 7ec8025`） | 状态 |
|---|---|---|
| `rar` 0.6.2 下载数 | 改为「0.6.2 版本下载 19、crate 累计 11,974」（E50），注明评审员 2026-12-30 crates.io 复核 | 关闭 |
| `rars` 下载口径 | 表述改为 crate 累计约 311k、0.13.6 版本 9,423（E38/E49） | 关闭 |
| `sevenz-rust2` 默认 bzip2 后端 | J5/E37 改为「bzip2 crate 默认后端按映射为纯 Rust——**sevenz-rust2 侧依赖树/默认特性待 cargo tree 验证**」 | 关闭（已标待验证） |
| D-B-R2-1/2/3 | 已在 review-notes 核销；design@74172a0/86ed94d 已关闭（02 §4.2 图引 S-11、03 §2.2 RAR 路径 2、TR-4 三平台参考环境） | 关闭 |
| D-B-R3-1（P1）Ziplyn 事实 | B 指出 04/05 仍写 GPL-3.0/v1.0.0-rc.2/仅 Windows/7z FFI，与 00 及 B 一手证据（MIT、v1.1.1 2026-12-26、Win/macOS/Linux 发布物、Rust+CPUI+ziplark-core、RAR 经官方 UnRAR C++ 只读）矛盾 → **成立**；design@86ed94d 04 L43/L44/L142/L223/L231、00 L44、tech-research v1.4 已统一并改「独立实现/来源卫生」 | 关闭（设计侧） |
| D-B-R3-2（P1）rars 默认特性 | B 指出 rars 默认特性 `["write","parallel","recovery","encryption","cjk-names"]`（E38/E49），`default-features=false` 会一并关掉 encryption/cjk-names/recovery/parallel，与 S-10 覆盖「加密/加密头/分卷/CJK 名」冲突 → **成立为待验证口径**；design@86ed94d 04 §5/§6 附录 A、05 S-10、tech-research v1.4 改为 `default-features=false` + **显式读取子集**（候选 parallel/recovery/encryption/cjk-names，不含 write）+ S-10 P-0 以 cargo metadata/源码核实冻结，必验 ①AES/加密头/分卷/CJK 名语料 ②write 未启用 ③必要能力仅 write 可得→升级设计变更不静默削能力 | 关闭（验证项登记） |
| D-B-R3-3…10（P2/P3） | zstd→zstd-safe→zstd-sys 链与 zstd.1.6.0、CPUI ~3.1k、参考环境分层、RAR4/RAR5 语料、zstd-sys 许可字段等已落盘或登记于 REVISION §8 | 关闭/登记 |

**评审员独立验证说明**：本机对 crates.io API、GitHub API 的访问（curl 与 web_fetch）均超时不可达，rars 0.13.6 特性定义与 `rar`/`rars` 下载数采信 B 的 crates.io 字段证据（E38/E49/E50，2026-12-30），rars 特性源码级核实列为设计 S-10 P-0。B 其余 P2/P3 不阻断设计定稿（已登记 REVISION §8/§8.3）。

## 6. 最终结论

**B `docs/analysis-b@7ec8025`（v2.2）：评审通过，P0=0、P1 未关闭=0、A 侧无待办。** 与 `docs/design@86ed94d`、`docs/analysis-a@3c1d6a8` 口径一致；无进一步修订要求。
