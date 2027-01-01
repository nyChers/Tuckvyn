# 对两份分析文档的书面评审意见（v1）

- 评审人：产品架构师　日期：2026-12-30（分析文档访问日期 2026-12-29）
- 被评审对象：
  - 分析员 A：`docs/analysis-a/competitor-analysis.md`（**v2**，含 `REVISION.md`，分支 `docs/analysis-a`，Lead 报 HEAD f51d374）
  - 分析员 B：`docs/analysis-b/competitor-analysis.md` + `evidence.md`（**v1**，分支 `docs/analysis-b`，Lead 报 HEAD 8587ca1）
- 评审目的：把研究结论转成可实施的设计决策；指出**会误导架构或范围的错误/过强表述**，逐条给出依据、建议修订与设计侧处理。本文件不修改分析员文档。
- 级别定义：**P0** = 事实错误或会直接导致错误架构/合规决策，必须修正后才可被设计引用；**P1** = 结论过强/范围冲突/证据不足，需修订或降级为假设；**P2** = 澄清、措辞、补充证据。
- 总体：两份分析独立完成、互补性好——A 在竞品覆盖、定价、CPUI 专项与可验收清单上更完整；B 在版本/许可元数据、CPUI 鉴权边界与"待验证"纪律上更克制。**没有事实性 P0 阻断设计**；但 B 的 RAR 结论、A 的 RAR/CPUI 细节需要修正（见下）。设计不因分析员结论而照搬：冲突处按一手证据与设计文档决定。

---

## 1. 对分析员 A（v2）的评审

### 1.1 A 做得好的方面（继续保留）

- §1.5 操作验收清单替代了无来源的"80% 场景"，可验收、可直接映射验收标准（设计 01-mvp 采纳其"对等/降级/不做"口径）。
- §8.1/§8.2 把 `zip` 默认特性指向 C 后端写清楚，列出 9 条 RustSec 并明确"禁止默认 `extract()` 落盘 + 自建安全写回器 + 锁 >=9.0.0"——与设计 03 §3 一致。
- §6.2 把 UnRAR restriction 覆盖到直接与间接/派生路径，引用了原文；设计采纳（03 §5、04 §5）。
- §9.1/§9.2 对 CPUI 的事实（平台 Verified、0.4.3 修复 Windows 文本渲染与 X11 XIM CJK IME panic、控制表、约 1 个月项目史、单一组织）与谨慎结论正确。
- §11.3 迁移阻塞清单（默认程序/右键/密码本/长尾格式/品牌信任）已转为设计 01-mvp 的 P1 壳集成与非目标说明。

### 1.2 逐条意见

| ID | 级别 | 位置 | 意见 | 依据 | 建议修订 / 设计侧处理 |
|---|---|---|---|---|---|
| **A-P1-01** | P1 | §1.2 J4、§1.4-1/3、§1.5-3、§6.2(c)、§8.1 | **"RAR 只能读不能写 / 须承担 UnRAR 许可义务"作为普适事实不成立。** ① `rars` 0.13.6（Apache-2.0，纯 Rust，2026-12-22）README 自述支持 RAR14–RAR70 的读、写与修复，`docs/writer-limits.md` 给出各版本写入能力表；"不能创建 RAR"只对 UnRAR 派生代码成立（restriction 禁止用 unRAR 源码重建 RAR 压缩算法），并非所有独立实现都不可能写 RAR。② 只有随包分发源自 RARLAB UnRAR 的代码/二进制才承担 UnRAR 声明义务；纯 Rust `rars` 路径不触发该义务。③ 本项目**仍决定不开放 RAR 写入**（成熟度/测试量不足 + RAR 算法专有与法务风险），默认 RAR 读取候选改为 `rars`（过 S-10 后进 P1/默认构建），`unrar` 仅作不进默认分发的可选 feature。请把 J4/§1.5-3/§6.2(c) 改写为这一分层口径，并区分 crates.io `unar`（unix `ar`，停更，不可解 RAR）与 The Unarchiver 的 `unar` CLI。 | [rars README](https://github.com/bitplane/rars/blob/master/README.md)、[writer-limits](https://github.com/bitplane/rars/blob/master/docs/writer-limits.md)、[crates.io rars](https://crates.io/crates/rars)、[7-Zip License](https://www.7-zip.org/license.txt)、[crates.io unar](https://crates.io/crates/unar)（2026-12-29） | A 修订 §1.2 J4、§1.4/§1.5、§6.2、§8.1/§8.2；设计：[tech-research.md](./tech-research.md) §2.4、[03-security-and-formats.md](./03-security-and-formats.md) §2、[04-tech-selection.md](./04-tech-selection.md) §5 |
| **A-P1-02** | P1 | §9.2 第 1 条 | **"CPUI 0.4.3 控件列表未列文件拖放/拖出能力，Ziplyn 的拖放导出（DragOut）是自实现（B 级）"与一手事实不符。** CPUI CHANGELOG：0.1.0 起支持 dropped files；0.4.1 增加 `DragOut::files_later(count, prepare)`；0.4.3 docs.rs 有 `DragOut`（text/files/files_later）与 `Ui::drag_out`；文件对话框有 `open_file/open_files/open_folder/save_file` + `Ui::show_file_dialog`/`file_dialog_result`（Linux portal→zenity→kdialog→Unavailable）。**但** 0.4.3 的 `files_later::prepare` 在窗口线程同步执行（Unreleased #662 才移出），所以"拖放需实测/禁止在 prepare 内做长解压"的谨慎结论保留，仅事实表述需更新。 | [CPUI CHANGELOG](https://github.com/DEEIX-AI/cpui/blob/dev/CHANGELOG.md)、[DragOut docs.rs](https://docs.rs/cpui/0.4.3/cpui/struct.DragOut.html)、[FileDialog docs.rs](https://docs.rs/cpui/0.4.3/cpui/struct.FileDialog.html)（2026-12-29） | A 更新 §9.1/§9.2、§11.2-10（拖放/文件对话框改为"已有 API，需 Spike 验证平台行为"）；设计：tech-research §1.3、04 §2、05 S-1..S-6 |
| **A-P1-03** | P1 | §1.4、§1.5-1/2/3/6/8 | **MVP 边界偏大且顺序建议与设计相反。** §1.4 把 ZIP 分卷、TAR-lz4 写、RAR 可选 C++、包内预览、批量、Windows 11 新右键、密码本全部放进"MVP"；§1.5-2 要求首期 TAR-lz4/tar-zst 等全量写；§1.5-6 右键/文件关联要求"对等"；并建议"先引擎+CLI 再嵌 CPUI"。对 2–4 人小团队，这会稀释 CPUI 验证与三平台打包的硬风险，且与"CPUI 主选、同期验证"的策略冲突。设计侧已将 P0 收窄为：ZIP/TAR/GZ 基础 + 7z LZMA2/AES-256；RAR 只读、预览/检索、拖出、壳集成、批量增强放 P1；包内编辑/CLI/MCP 放 P2，并在里程碑 M0 同步做 CPUI Spike（不等引擎全部完成）。请 A 将 §1.4/§1.5 的目标列改为"设计确认的 P0/P1/P2"引用，或明确标注为"建议输入，非承诺"。 | [01-mvp.md](./01-mvp.md) §1–§2、[05-roadmap-and-testing.md](./05-roadmap-and-testing.md) §1–§2；团队规模与风险见 [05](./05-roadmap-and-testing.md) §5 | A 修订 §1.4/§1.5；设计：01-mvp、05-roadmap |
| **A-P1-04** | P1 | §8.2-4、§11.1 技术安全行 | **"超限截断并报告"不是正确的解压语义**：配额/炸弹超限必须中止该条目（或整个任务）并清理临时产物，**不得留下截断文件**；"符号链接仅允许相对且解析后位于目标目录内"在写入阶段存在 TOCTOU/链式依赖风险，且"解析后"措辞易被实现为"跟随后检查"。设计已冻结：P0 **默认拒绝所有符号链接与硬链接条目**（跳过并记入报告；如需保留链接，P1 仅允许"相对、无 `..`、目标在根内"的链接且以 `symlink_metadata` 校验不跟随；硬链接仅同根内普通文件）。请 A 按 03 §3 对齐措辞：路径校验用词法归一化 + 目标根包含检查；不跟随链接；超限是错误不是截断。 | [03-security-and-formats.md](./03-security-and-formats.md) §3；[RUSTSEC-2026-0369](https://rustsec.org/advisories/RUSTSEC-2026-0369.html) | A 修订 §8.2-4/§11.1；设计：03 §3 采用更严策略 |
| **A-P1-05** | P1 | §6.2 "本项目义务"、§8.2-3（RAR 行） | **"默认构建与 RAR 无关"与"默认 RAR 只读"的层次关系需明确。** 设计采用三层：`format-rar-rars`（Apache-2.0 纯 Rust，S-10 通过后**默认启用**，无 UnRAR 义务）／`format-rar-unrar`（可选 C++，**不进默认分发**，履行 UnRAR 声明义务）／`no-rar` 构建（完全不含 RAR）。A 的"默认构建与 RAR 无关"只适用于第 2、3 层。请修正 §8.2-3 与 §11.1 的措辞，并把 `rars` 写入 §8.1 表（当前缺失）。 | [tech-research.md](./tech-research.md) §2.4、§5；[04-tech-selection.md](./04-tech-selection.md) §5 | A 增补 §8.1 `rars` 行；设计：03 §2 |
| **A-P1-06** | P1 | §1.2 J6、§8.2-4、§11.1 | **"修复均 ≥9.0.0"过度概括**：E35 自己列出 RUSTSEC-2025-0168 修复于 `>= 2.3.0`；其余 2026 公告的 fixed 版本也并不相同（RustSec 页面/`advisory-db` 口径有 `>=9.0.0` 与 `>=9.0.5`）。版本下限会进 Cargo.toml 与 CI，必须逐条以 RustSec 的 `patched` 字段为准，不能写"均 ≥9.0.0"。设计决定：锁 `zip >= 9.0.0`（覆盖 2026 系列的最低 patched 下限，具体以 `cargo-audit` 结果为准）并固定 `=9.10.1`（待 S-11 核对全部 9 条 + 是否有更新修复版本）。 | [RustSec zip 包页](https://rustsec.org/packages/zip.html)、E35/E32 | A 修订 J6/§8.2-4/§11.1 的版本表述为逐条 patched 清单；设计：04 §3.1、05 S-11 |
| A-P2-01 | P2 | §6.1-10、§10 O2/O5 | CPUI 能力已按 A-P1-02 更新后，O2 的"v1 即提供包内全文检索、跨包差异、SHA-256 清单、可视化安全报告"过大：设计把**预览（文本/图片/hex）+ 完整性校验（CRC/哈希）放 P1**，包内搜索/差异/安全报告 UI 放 P2 或更后；P0 只做安全解压的执行与结果列表。请 A 把 O2 标注为"分期路线（P1/P2）"，避免被当成 MVP 承诺。 | [01-mvp.md](./01-mvp.md) §1–§2 | A 修订 §10 O2；设计采纳分期 |
| A-P2-02 | P2 | §6.1-9 | "zstd 为 BSD-3/GPLv2 双许可"需核对：crates.io `zstd` 0.14.6 版本元数据为 **BSD-3-Clause**（单许可）；`zstd-sys`/libzstd 的许可与 crates.io 声明需分别记录。请改为以 crates.io/LICENSE 为准并列出 crate 与内嵌 C 库两层。 | [crates.io zstd](https://crates.io/crates/zstd)（2026-12-29）；[tech-research.md](./tech-research.md) §2.1 | A 修订 §6.1-9；设计：04 §5 以 crate 元数据 + 仓库 LICENSE 为准 |
| A-P2-03 | P2 | §6.1-7、§8.1 `unrar` 行 | "unrar-sys 许可文本未取得"可写清两层：`unrar`/`unrar-sys` 的 crate 元数据为 MIT OR Apache-2.0（封装代码），内嵌的 RARLAB UnRAR C++ 源码适用 UnRAR restriction；两者不能混同。设计 04 §5、05 S-11 已要求 SBOM 显式标注两层许可。 | E38、[crates.io unrar](https://crates.io/crates/unrar)（2026-12-29） | A 补充行注；设计：04 §5 |
| A-P2-04 | P2 | §8.1 `liblzma` 行、§8.2-3 | 设计的 XZ/LZMA 路径选 `lzma-rust2`（Apache-2.0、纯 Rust），不选 `xz2`/`liblzma`；`liblzma` 的"实现是 Rust 还是 C"不影响设计决策，但 A 的"liblzma 是 liblzma C 库绑定"与 B "README 称 Rust"冲突，建议标"未逐行核对 build.rs，非选型对象"。 | [crates.io liblzma](https://crates.io/crates/liblzma)；[tech-research.md](./tech-research.md) §2.1 | A 标注"不选，待核"即可 |
| A-P2-05 | P2 | §3.1/§4.2/§8.1 | 细节一致化：`zip` 默认特性清单正确（已核对 9.10.1 源码 Cargo.toml：default 含 `aes-crypto, bzip2, deflate64, deflate, lzma, ppmd, time, zstd, xz`；`bzip2-rs` 实际启用 `bzip2/bzip2-sys` C 后端）；`deflate` = `deflate-zopfli` + `flate2/zlib-rs`。A 把"bzip2-rs 易误读"写对，建议在 §8.1 `zip` 行把 `deflate64` 同时标注为默认项（当前表格有，保留）。 | 2026-12-30 下载 zip 9.10.1 源码 Cargo.toml 核对 | 无需改动，仅确认一致 |
| A-P2-06 | P2 | §9.1 | CPUI 仓库指标（3.1k stars / 3055 API / 284 commits）以访问时刻为准即可；设计只引用 0.4.3、许可、平台声明与 API 事实，不引用 star 数作为结论。 | 见 tech-research §1.1 | 设计：04 §2 |
| A-P2-07 | P2 | §11.2-5/§11.2-12 | A 的 `unar` 待核项建议拆成两条：crates.io `unar`（unix `ar`，停更，不可选）与 The Unarchiver `unar` CLI（许可/格式/是否随包分发待法务）。设计不选 crates.io `unar`，外部 CLI 不在 P0/P1 范围。 | [crates.io unar](https://crates.io/crates/unar)；tech-research §2.4 | A 拆分待验证项；设计：03 §2、04 §4 |
| A-P2-08 | P2 | §10 O5 | CLI/MCP 是差异化但后置：设计把它放 P2（先稳定引擎与 GUI），且 MCP 写工具需显式授权、默认只读。A 的 O5 判断成立，优先级与设计一致即可。 | [01-mvp.md](./01-mvp.md) §2 | A 标注 P2 |

A 方面无 P0 项。**A-P1-01 至 A-P1-06 需在分析员回复或 v3 中关闭**；其余为澄清。

---

## 2. 对分析员 B（v1）的评审

### 2.1 B 做得好的方面（继续保留）

- 证据表 E01–E42 带取数方式/强度/失败记录（尤其 E20、E22、E28 等抓取失败透明），"待验证"纪律好；设计引用其价格/许可事实时以 A 的一手清单为主、B 为交叉确认。
- §4.2 对 7-Zip/NanaZip/MIT+CC BY-ND 的许可分层、§6 对 `zip` 9 条 RustSec 与"ephemeral"结论、§8 风险清单基本准确。
- §7 机会点 4（安全透明 + SBOM + 签名更新）被设计采纳为工程范围（04 §5、05 M3/M4）。

### 2.2 逐条意见

| ID | 级别 | 位置 | 意见 | 依据 | 建议修订 / 设计侧处理 |
|---|---|---|---|---|---|
| **B-P0-01** | **P0** | §1 关键发现 4、§6 观察 1、§6.4、§7 末行、§4.2-4/5 | **"RAR 解压只能走 UnRAR C/C++ 绑定；RAR 创建受 UnRAR restriction 与 RAR 许可明确禁止（法律+技术双重不可行）"是事实错误/过度断言。** ① `rars` 0.13.6（Apache-2.0、纯 Rust，2026-12-22 发布）自述支持 RAR14–RAR70 读、写、修复与 CLI/绑定，`writer-limits.md` 给出写入能力表；② UnRAR restriction 约束的是使用 UnRAR 源码重建 RAR 压缩算法/开发 RAR 兼容压缩器，并不禁止独立实现（WinRAR EULA 禁止的是用 RAR/WinRAR/UnRAR 的源码或二进制重建 RAR 压缩器）；③ 默认 RAR **读取**若走 `rars`，不触发 UnRAR restriction，只有引入 `unrar`/libunrar/7-Zip 衍生件等 UnRAR 派生代码时才触发。**本项目产品决定**仍为"RAR 写入不进入 P0/P1/P2"——理由是 `rars` 写入成熟度/测试量不足与专有算法法务评估，而非"不可能"；默认 RAR 只读候选为 `rars`（S-10 通过后进 P1 默认构建），`unrar` 仅作可选受限组件、不进默认分发。请修正 §1/§4.2/§6/§7/§8 中所有"只能/不可行/必须"表述，并把 `rars` 加入 §6 表（当前缺失，B 的 `rar` crate 0.6.2 也未核许可）。 | [rars README](https://github.com/bitplane/rars/blob/master/README.md)、[writer-limits](https://github.com/bitplane/rars/blob/master/docs/writer-limits.md)、[crates.io rars](https://crates.io/crates/rars)、[7-Zip License](https://www.7-zip.org/license.txt)、[WinRAR EULA](https://www.rarlab.com/license.htm)（2026-12-29） | B 修订 §1/§4.2/§6/§7/§8，新增 `rars` 行；设计：[tech-research.md](./tech-research.md) §2.4、[03](./03-security-and-formats.md) §2、[04](./04-tech-selection.md) §5 |
| **B-P1-01** | P1 | §4.3 末条、§6 `zip` 行、§4.2-6 | **"升级至 ≥9.0.5"与 E32 的 `>=9.0.0`/`>=9.0.5` 混用，缺逐条 patched 版本。** 设计决定：`zip >= 9.0.0`（2026 系列公告的最低 patched 下限，实际以 `cargo-audit` 为准）并固定 `=9.10.1`；2025-0168 的 patched 为 `>=2.3.0`；**无论版本如何，禁止调用 `ZipArchive::extract()`/`ZipStreamReader::extract()` 落盘**。请 B 按 RustSec 每条 `patched` 字段列清楚（含 0547 仅 `legacy-zip`），不要写"统一 ≥9.0.5"。 | E32/E31；[RustSec zip 包页](https://rustsec.org/packages/zip.html) | B 修订 §6 `zip` 行与 §4.3；设计：04 §3.1、05 S-11 |
| **B-P1-02** | P1 | §1 关键发现 4、§6 观察 1、§6 表 `bzip2`/`liblzma`/`xz2`/`zstd` 行 | **纯 Rust 覆盖范围表述不准。** ① `bzip2` crate 0.6.1 默认 C（`bzip2-sys`），`zip` 的 `bzip2-rs` 特性实际启用 `bzip2/bzip2-sys`（C），不是纯 Rust 路径；② `zstd` 默认 C（`zstd-sys`），`rust-backend` 特性存在但成熟度待验证；③ XZ/LZMA 纯 Rust 路径是 `lzma-rust2`（Apache-2.0，0.27.0），`xz2` 停更、`liblzma` 实现性质待核；④ `lz4_flex` 纯 Rust。结论应为："ZIP 默认特性不是纯 Rust；纯 Rust 默认构建需 `default-features=false` + 显式特性；标准版接受许可宽松的 C 后端（zstd/bzip2），另设 `pure-rust` 档（关闭 C 后端后 bzip2 不支持/降级）；RAR 默认读候选 rars。" 请 B 修订 §6 表与观察 1，并补 `rars`、`tar` 行。 | zip 9.10.1 源码 Cargo.toml（2026-12-30 核对）；[tech-research.md](./tech-research.md) §2.1–§2.2；[04](./04-tech-selection.md) §3 | B 修订 §6；设计：04 §3（含特性清单与两档构建） |
| **B-P1-03** | P1 | §7 机会点 3 | **"首版即支持 ZIP/ZIPX/7z/TAR 内文本与图片预览 + add/mv/rm 原子写回"范围过大**，且"ZIPX"不是可自由写入的标准格式（Bandizip 的扩展 ZIP；写 ZIPX 需明确方法集，设计不承诺 ZIPX 写入）。设计：预览（文本/图片/hex）与完整性校验放 P1；包内 add/mv/rm 放 P2（仅 ZIP/TAR 子集，7z 重写更后）；P0 只做打开/浏览/解压/创建/测试。请 B 将机会点 3 改为分期路线，勿作为首版承诺。 | [01-mvp.md](./01-mvp.md) §1–§2；[05-roadmap-and-testing.md](./05-roadmap-and-testing.md) §1 | B 修订 §7-3；设计：01-mvp、05 |
| **B-P1-04** | P1 | §1 关键发现 2、§2 表 Bandizip 行、§4.1 | **"Bandizip 免费标准版含广告"应采纳 A v2 的页面口径**：中文购买页"移除试用版中的广告"、英文购买页"trial edition"；v7.22 更新日志提及 Standard Edition 广告显示；英文 license-policy 明确 Standard Edition 可用于个人与商业。不要写"免费版一律含广告"或把"用户讨厌广告"当事实（B 已正确标注用户厌恶是推断，请保持）。 | A v2 §5/E02–E05；B §1.1/§5.2 自述 | B 统一页面口径；设计：00-prd §3 商业模式假设按此措辞 |
| **B-P2-01** | P2 | §6 表 `rar` 行 | crates.io `rar` 0.6.2（2026-12-28）许可/实现性质未取，设计不选用；请补核或移出选型候选，避免与 `rars` 混淆（`rars`=bitplane 纯 Rust 读写；`rar`= Roba1993 新 crate，未评估；`unrar`=C++ 只读）。 | [crates.io rar](https://crates.io/crates/rar)；tech-research §2.4 | B 标注"不选/待核"；设计：04 §5 不引用 `rar` |
| **B-P2-02** | P2 | §4.2-4、§6 | WinRAR EULA 已引（不得用 RAR/WinRAR/UnRAR 源码或二进制重建 RAR 压缩器），B 可保留；但请把"独立实现（rars）"与"UnRAR 派生实现"区分（同 B-P0-01）。 | [WinRAR EULA](https://www.rarlab.com/license.htm) | B 修订 §4.2-4；设计：04 §5 |
| **B-P2-03** | P2 | §4.2-9 | "zstd 许可"请按 crates.io 0.14.6 元数据为 BSD-3-Clause 记录（不是 MIT/Apache 双许可）；同时列 `zstd-sys`/libzstd 的许可以 LICENSE 为准。 | [crates.io zstd](https://crates.io/crates/zstd) | B 修订 §4.2-9/§6；设计：04 §5 |
| **B-P2-04** | P2 | E36 | CPUI 证据"经团队转述确认许可，本轮未重复抓全文"建议分析员自行抓 LICENSE/NOTICE/README；设计侧已取得（tech-research §6 C-01..C-08），B 的 CPUI 结论不受影响。 | 同上 | B 补抓或标注转述 |
| **B-P2-05** | P2 | §1/§2 | ZipLark "Tauri 2"（A v2 写 Tauri 2；B §2 写 Rust）——引用时保持"Tauri 2 桌面 + CLI + MCP"；Ziplyn 创建日期 A 写 2026-12-18、B 同；无需改。 | A v2 §3.1；B §2 | 一致性确认 |
| **B-P2-06** | P2 | §5.2/§8 | 用户评价仍为轶事（E15/E16），B 已正确不外推；MOTW 传播、Linux 剪贴板诉求可作为 P1 安全/壳集成的需求线索（设计 01-mvp P1 已含 MOTW 待验证）。 | B §5.2；[03](./03-security-and-formats.md) §6 | 设计采纳为 P1 线索 |
| **B-P2-07** | P2 | §4.3/§8 风险 | "RAR 商标使用需避免官方背书混淆"与"LGPL 静态链接"判断正确；设计 04 §5 明确不使用 RAR/Bandizip/7-Zip 等名称做背书，7-Zip C++ 仅作可选动态/独立进程后端且默认不启用。 | [04](./04-tech-selection.md) §5 | 设计：04 §5 |
| **B-P2-08** | P2 | §8.2-5/6 | Bandizip v8.0 取消 32 位/便携版、CPUI 稳定性/许可复核已由设计/预研覆盖（tech-research §1.1/§1.4）；B 的待验证项可引用设计结论关闭。 | tech-research §1 | 设计：04 §2 |

B 方面 1 项 P0（B-P0-01）、3 项 P1（B-P1-01..04，其中 P1-01/02 为版本/纯 Rust 事实）、若干 P2。**B-P0-01 关闭前，设计不引用 B 的 RAR 结论**（设计使用一手 rars/7-Zip License 证据）。

---

## 3. 两份分析的交叉不一致与设计裁决

| 议题 | A v2 | B v1 | 设计裁决（依据） |
|---|---|---|---|
| RAR 写入可行性 | J4 仍写"只能读不能写"（不准确） | "法律+技术双重不可行"（不准确） | `rars` 自述可写；**产品不开放 RAR 写入**（成熟度 + 法务），非"不可能"；见 03 §2、04 §5 |
| RAR 默认读取 | 建议 `unrar` 可选 C++、默认无 RAR | 只读经 UnRAR，默认可选 | 默认读候选 `rars`（Apache-2.0，S-10 通过后）；`unrar` 仅 opt-in、不进默认分发；no-rar 构建可选 |
| `bzip2` 纯 Rust | 默认 C，待验证 | 默认 C 待核 | 确认 C（`bzip2-sys`）；`zip` 的 `bzip2-rs` 也是 C；标准版含 C bzip2，`pure-rust` 档关闭 |
| `deflate64` | 默认特性含 | 未提 | zip 9.10.1 默认含 `deflate64`（2026-12-30 Cargo.toml 核对） |
| `liblzma` | C 绑定 | 称 README 是 Rust、待核 | 不选；XZ/LZMA 用 `lzma-rust2`（纯 Rust，Apache-2.0） |
| Bandizip 广告 | 页面口径分列，H1 待验证 | "免费含广告" | 采纳 A 的页面口径；H1 仅作为假设，不进架构承诺 |
| 机会点 O2/3 | 预览/搜索/差异"v1 即提供" | 首版即预览 + add/mv/rm | 设计收窄：P0 无预览/编辑；预览/校验 P1；搜索/差异/编辑 P2 |
| CPUI 拖放 | 称无拖放控件、Ziplyn 自实现 | 未评估 | 一手事实：CPUI 0.4.x 有 dropped files（0.1.0+）与 DragOut（0.4.1+）；`files_later` 0.4.3 的 `prepare` 在窗口线程同步执行，列入 Spike S-4 |

---

## 4. 设计对两份分析的具体采纳/否决映射

| 设计决策 | 来源 | 状态 |
|---|---|---|
| CPUI 主选 + 退路 T1–T5 + `tuckvyn-desktop` 隔离 | A §9、tech-research §1 | 采纳，并补 API/危险点证据 |
| `zip` 9.10.1、>=9.0.0、禁止 `extract()` 落盘、9 条 RustSec 回归 | A §8.2-4、B §6/§8、review-framework | 采纳；版本措辞按 A-P1-06/B-P1-01 修正 |
| `zip` 默认特性含 C 后端 → `default-features=false` + 显式特性 | A §8.2-1、B §6 | 采纳；补 `pure-rust` 档 |
| `sevenz-rust2` 0.30 唯一默认 7z 实现、MSRV 1.93、不默认 7-Zip C++ | A §8.1、review-framework | 采纳；无 P0 事实争议 |
| UnRAR restriction 直接+间接覆盖；SBOM 检查派生依赖 | A §6.2、B §4.3 | 采纳；同时用 rars 默认路径规避 |
| RAR 只读、不写；`rars` 默认候选、`unrar` opt-in | **设计裁决**（修正 A-P1-01、B-P0-01） | 采纳 |
| 安全写回器/解压计划器；P0 拒绝一切链接、超限报错不截断 | A §8.2-4 部分、B §6/§8 | 设计更严（A-P1-04） |
| P0 收窄（ZIP/TAR/GZ/7z 基础）；预览/校验/拖出/壳/RAR P1；编辑/CLI/修复 P2 | 设计裁决（修正 A-P1-03、B-P1-03） | 采纳 |
| 迁移阻塞清单 → P1 壳集成与验收 | A §11.3 | 采纳 |
| 安全透明、SBOM、签名更新、MOTW | B §7-4、B §5.2 | 采纳为 P1/P2 工程项 |
| 用户广告敏感度 H1 | A §7.3（修订后） | 作为待验证假设，不进 MVP 验收 |
| 商业模式/定价（¥199 锚点等） | A §5、B §4.1 | 仅作背景，不在本设计承诺定价 |

---

## 5. 对评审员的说明（本轮评审边界）

1. 本文件是对分析文档的评审，评审对象是 A v2 / B v1 的**内容**，不评价其过程合规（独立性、分支操作由 Lead/评审员核验）。
2. 本评审中涉及的一手抓取：rars README/writer-limits、zip 9.10.1 Cargo.toml（2026-12-30 下载 crates.io 源码包）、CPUI CHANGELOG/desktop docs、7-Zip License；其余链接与访问日期见 `tech-research.md` §6 与两分析员的证据表。
3. 所有 P0/P1 关闭后，设计文档将按 `REVISION.md` 更新对应条款；若分析员提供新的一手证据推翻本评审判断（例如 rars 实际能力与自述不符），以证据为准并同步修订设计（尤其 03 §2、05 S-10）。


## 6. 事实更正（评审员 D 系列与 B v2 核对后，2026-12-30）

| 原表述 | 更正 | 依据 |
|---|---|---|
| B-P1-02 / §3 表：`bzip2` 0.6.1 默认 C（`bzip2-sys`）；"pure-rust 档 bzip2 不支持/降级" | **错误**。`bzip2` 0.6.1 `default = ["dep:libbz2-rs-sys"]`，默认即纯 Rust（libbz2-rs-sys，许可 bzip2-1.0.6）；`zip` 的 `bzip2` 特性→`bzip2/default`（纯 Rust），`bzip2-rs` 特性→`bzip2/bzip2-sys`（C）。正确口径：标准构建 C 后端仅 zstd（+ opt-in unrar/7z C++）；pure-rust 档仅关 zstd，bz2 保留；禁止 `bzip2-rs`/`bzip2-sys` | B 证据 E39/E43/E52；tech-research v1.2+；04 §2/§3 |
| "zip 默认特性是纯 Rust"（v1 评审 B 时的表述） | 部分错误：`zip` 9.10.1 默认含 zstd（C，`zstd-sys`），因此默认构建含 C 后端 zstd；纯 Rust 默认需 `default-features=false` + 显式特性。bzip2 本身为纯 Rust 无误 | zip 9.10.1 Cargo.toml；04 §2.2 |
| `bzip2` 许可 | 包装 crate 许可 MIT OR Apache-2.0；后端 `libbz2-rs-sys` 许可 bzip2-1.0.6（需法务确认并随 NOTICE） | crates.io；04 §5.3 |
| "7z C++ 含 unRAR 片段"的表述 | 7-Zip 的 RAR 解码来自 unRAR 派生代码；UnRAR restriction 字面针对修改过的源码，间接取得/二进制分发范围无官方解释——本项目按保守政策：默认分发不引入任何 UnRAR 派生源码/目标码 | 03 §2.2；04 §5.2；B D-B-P1-3 |

## 7. 对分析员 A v3、B v2 的复审结论

### 7.1 分析员 A v3（2f0c758）

| 意见 | 级别 | 说明 | 处理 |
|---|---|---|---|
| A-v3-1 bzip2 事实 | P0→已消解 | A v3 已将 bzip2 改为默认纯 Rust（libbz2-rs-sys），明确 `bzip2-rs` 才 C、zstd 默认 C；`zip` `bzip2` 特性为纯 Rust | 接受；设计 00–04 已按此口径修正（此前的错误评审意见见 §6 更正） |
| A-v3-2 rars `write` 特性 | P1→已消解 | rars 0.13.6 默认含 `write`，只读须 `default-features=false` 且不含 `write` | 接受；写入 03 §2.2、04 §5.2、05 S-10、tech-research v1.3 |
| A-v3-3 `liblzma`/`lzma-rust2` 版本并存 | P1→设计承担 | `liblzma` 0.4.9 为 C 绑定（不进默认构建）；`lzma-rust2` 0.26（zip 传递依赖）与 0.27 并存风险 | 接受；**更正**：v1.4 交叉评审（A-D-P1-2）指出设计实际并不"锁单一版本"——04 §3 预期两份并存（zip 9.10.1 → `lzma-rust2 ^0.26.0` 与我方直锁 0.27），列入 `cargo tree -d` 期望输出，S-11 评估体积/审计成本或对齐；tech-research 矩阵同步 |
| A-v3-4 Bandizip 许可/广告 | P2→已采纳 | 标准版含广告、Pro ¥199、企业 ¥133/台 | 接受；00 §2 已更新；市场叙事不以"无广告"首发主打（D-B-S-5） |
| 结论 | — | A v3 可作为 v1 基线（bzip2/rars 等关键事实已正确），建议后续补 7z 互通实测计划与 MSRV 1.93 成本评估 | — |

### 7.2 分析员 B v2（c22fa4f，含 review-notes.md）

| 意见 | 级别 | 说明 | 处理 |
|---|---|---|---|
| D-B-P1-1…8 | 已全部处理 | 见 REVISION §3：bzip2 全局口径；tech-research 残留清理；UnRAR 间接义务改保守政策；Windows 替换 API（ReplaceFileW 优先，不假设严格原子）；修复/恢复范围改为完整性测试（真正修复不做）；两档构建验收口径；AC-S-06 提交语义；tar 许可 | 接受并落地 |
| D-B-S-1…8 | 已全部处理/裁决 | rars 四门槛进 03/S-10；跳过符号链接 UI 报告；AC-F-07 取消延迟注明（S-12 校准）；拖出缓存配额与 LRU（AC-P-05）；不主打"无广告"；引用更新；密码类型裁决为分层（UI `SecretString` → 引擎 `SecretBytes`）；P0 单流写仅 `.gz` | 接受；S-7 单类型贯穿建议未采纳，理由见 REVISION §3 D-B-S-7 |
| B v2 证据核对 | 认可 | B 证据表 E39/E43/E52（bzip2）、E07（7-Zip License）、E44（tar）与设计复核一致；对"UnRAR 字面 vs 保守"的区分被采纳 | — |
| 结论 | — | B v2 证据与建议基本准确、可操作；反驳点仅在"SecretBytes 单一类型贯穿"（保持分层，已在 02 §5 说明） | — |

## 8. 对设计自身评审的回应状态

评审员设计评审 D-P1-1…7、D-P2-1…12 的处理逐条见 [REVISION.md](./REVISION.md) §2；第 2–5 轮复审（D-B-P1×8、D-R3-P1×2、A §7 4 P1+8 P2、D-B-R3-1/2）见 §3、§7、§8。截至 v1.3，上述意见全部处理；待评审员第 5 轮复核后定稿。

## 9. 对分析员 A v3.1 交叉评审（@3c1d6a8 §7）与 B v2.2（@7ec8025 §2.5）的回应

| 意见 | 级别 | 我方回应 | 落点 |
|---|---|---|---|
| A-D-P1-1 性能主基线未写死、绝对下限与相对门槛无优先级 | P1 | **接受**：A 原文指出 AC-Q-02/05 S-12 未写明 7z 单线程 vs 默认多线程、压缩门槛缺基准对象、绝对/相对门槛优先级未定义；AC-Q-02 与 05 S-12 统一写死"主门槛对象 = 同机 7-Zip 26.06 CLI 单线程（`-mmt=1`，a/x 均显式）；多线程默认仅对照不设门槛；绝对下限与相对门槛须同时满足；每项标数据集子集与吞吐口径"；05 §4.3 冻结版本/参数；P0 不声明多线程解压性能对等 | 00 §3.3、01 AC-Q-02/03、05 S-12/§4.3 |
| A-D-P1-2 `zip` 的 `deflate` 特性实际带入 `zopfli`+`flate2/zlib-rs` 与 04「禁 zopfli」「flate2 默认 miniz_oxide」冲突；`lzma-rust2` 0.26/0.27 并存与「04 §3.1 单版本」不存在 | P1 | **接受**：04 §2.1 改为「禁 `bzip2-rs`、`bzip2-sys`、`legacy-zip`」；注明 `deflate` 特性带入 `zopfli` 与 `flate2/zlib-rs`（纯 Rust，S-8 复核），P0 走 flate2 默认档不使用 zopfli 最高档；§3 增注预期 0.26/0.27 两份并存并列入 `cargo tree -d` 期望；更正本文件 §7.1 A-v3-3 与 REVISION §4 的引用 | 04 §2.1/§3、05 S-8/S-11、REVISION §4/§8 |
| A-D-P1-3 P0 编码探测/默认 CP437/中文卖点矛盾 | P1 | **接受**：保留 P0 默认 CP437 不猜 + 手动切换；00「编码探测」改「编码识别与切换（P0 显示当前编码/一键切 UTF-8/GBK/GB18030/CP437；自动探测列 P1）」；"不担心乱码"加脚注；卖点限定为"UTF-8 与 CP437 默认可读、GBK 切换后正确、不静默替换并显示 EncodingIssue"；05 增编码语料；「GBK 无标志自动识别准确率」为 P1 AC | 00 §1.2/§3.2-3、01 AC-F-06b、03 §4、04 §1、05 §4.2/§4.4 |
| A-D-P1-4 T2 拖出退路与 K-4 冲突、T4 口径、egui GPU/VDI 前提 | P1 | **接受**：T2a（拖入/对话框/菜单/100k Table）/T2b（仅 DragOut → K-4 降级，不换框架）；T4 三条件；egui 退路补 GPU/VDI 前提 | 04 §1.4/§1.5、01 AC-P-06、05 S-4/§3 |
| A §7.2 P2×8 | P2 | 全部采纳（README 口径、R-5 改 rars、帧率/RSS 分列、S-9 分层、网络盘限制、CI crate/feature 断言、RAR 路径 2 可发现性、Bandizip 行为对照表） | README、01 §3.5、03 §3.5、04/05 |
| D-B-R3-1 Ziplyn 事实矛盾（GPL-3.0/rc.2/仅 Windows/7z FFI vs MIT/v1.1.1/三平台/ziplark-core/UnRAR C++ 只读） | P1 | **接受并更正**：00/04/tech-research 统一 MIT、v1.1.1（2026-12-26）、Win/macOS/Linux 发布物（未本机实测）、Rust+CPUI+ziplark-core、RAR 经官方 UnRAR C++（`unrar_sys`）；「不复制竞品代码」理由改为独立实现/来源卫生，不再援引"GPL-3.0"；ZipLark 已核 MIT；此为早期证据（v1.0-rc.2/当时未核实资产）未随新证据更新所致，公开更正 | 00 §2、04 §1.2/§1.4/§5/§5.2 假设表、tech-research §1/§2.4/§5 |
| D-B-R3-2 rars 默认特性含 write 与读向特性耦合 | P1 | **接受并改为待验证口径**：`default-features = false` 会同时关闭 `parallel/recovery/encryption/cjk-names`，不写成"默认关即完整"；S-10 P-0 以 `cargo metadata`+源码核实并冻结显式读取子集（候选 parallel/recovery/encryption/cjk-names）；必验 ①读取能力（AES/加密头/分卷/CJK 名语料）②`write` 未启用（`cargo tree -e features`/编译断言）③必要能力仅 `write` 可得 → 不静默削能力，升级设计变更（路径 2 或重议 P1 范围）。特性字段来源 B E38/E49，本机复核时 crates.io/raw 超时，标待验证 | 04 §5/§6 附录 A、05 S-10、tech-research §2.5/§8、REVISION §8 |
| B R3-3…R3-10（商业化/价格时效、个人版优先、参考环境分层、RAR 语料分层） | P2 | 采纳，不改变架构与范围：商业模型/「替代 Bandizip 日常」达成时点列为待用户验证假设，不写入许可承诺；参考环境与语料分层写入 05 §1.3/§4.4；价格时效以 00 §2 表注为准 | 00 §2/§3.3、05 §1.3/§4.4、REVISION §8.2 |
| 结论 | — | A 的交叉评审与 B v2.2 证据均成立；v1.3（37128ff）已全部落盘，待评审员复核 | REVISION §8 |
