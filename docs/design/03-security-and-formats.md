# 03 · 格式与编解码策略、安全模型、跨平台抽象

- 版本：v1.2（2026-12-30，按设计评审 D-P1-2/3/4 与 P2 修订：no-follow 句柄相对写入、名称规则冻结、方法总表）　相关：[tech-research.md](./tech-research.md)｜[02-architecture.md](./02-architecture.md)｜[04-tech-selection.md](./04-tech-selection.md)
- 证据：库版本/许可的逐条来源见 [tech-research.md](./tech-research.md) §2、§6（访问日期 2026-12-29/30）；本文只引用结论与设计影响。未实测项以 **[待验证]** 标注。

---

## 1. 格式能力矩阵（P0/P1/P2 与回退）

> 读/写能力以"目标能力"列出；"实现"列给出技术路径；"降级/回退"是当实现不满足或未通过 Spike 时的行为。

| 格式族 | 变体/方法 | 读 | 写 | 实现路径（版本见 04 §3） | 降级/回退 |
|---|---|---|---|---|---|
| **ZIP** | Store / Deflate | P0 | P0 | `zip` 9.10.1（写：Store/Deflate，`flate2` 后端可配） | — |
| | Deflate64 | P0 读 | 不写 | `zip` `deflate64` 特性（纯 Rust `deflate64`） | 读取失败→报 `UnsupportedMethod`（每条目），不崩溃 |
| | Bzip2 | P0 读 | P1（写） | `zip` `bzip2` → `bzip2/default` → `libbz2-rs-sys`（**纯 Rust**，两档均可用）；**禁止 `bzip2-rs`（C）** | 解码失败→逐条错误；写不承诺 P0 |
| | Zstd | P0 读（标准构建）；`pure-rust` 档视 S-8 | P1（写） | `zip` `zstd`（标准版 C `zstd-sys`）；`pure-rust` 档 `zstd-rs`/`rust-backend` [待验证] | pure-rust 档未过 S-8 关闭 zstd→明确提示"本构建不支持"，不静默失败 |
| | LZMA / XZ | P0 读 | P1（写） | `zip` `lzma`/`xz` → `lzma-rust2`（纯 Rust） | 写不承诺 P0 |
| | PPMd | P0 读 | 不写 | `zip` `ppmd` → `ppmd-rust` | 解码失败→逐条错误 |
| | ZipCrypto | P0 读 | 不写 | `zip` 内置（`aes-crypto` 之外的 legacy 解密） | — |
| | AES-256 (AE-2) | P0 读 | **P0 写** | `zip` `aes-crypto` | `AE-1` 读支持[待验证]，不支持则明确报错 |
| | ZIP64 | P0 | P0 | `zip`（`large_file` 等） | — |
| | 分卷（split） | P1 读 | P2 | `zip` 分卷 API[待验证]；自研拼接保底 | P0 打开分卷→明确提示"P1 支持"；不能误当损坏 |
| **TAR** | ustar / PAX / GNU 长名 | P0 | P0 | `tar` 0.4.47（MIT OR Apache-2.0，纯 Rust；只手写 header/entry，落盘走安全管道） | — |
| | tar.gz | P0 | P0 | `tar` + `flate2`（miniz_oxide 默认；可选 zlib-rs） | — |
| | tar.xz / tar.bz2 / tar.zst | P0 读 | P1（zst/xz/bz2 写） | `lzma-rust2`（纯 Rust）/ `bzip2`→`libbz2-rs-sys`（纯 Rust）/ `zstd`（标准版 C）+ `tar` | pure-rust 档仅 zst 可能降级（S-8）；bz2 两档可用 |
| | tar.lz4 | P1 读 | P2 | `lz4_flex`（纯 Rust） | P0 不支持时明确报错 |
| **单流** | gz / bz2 / xz / zst | P0 读（解压） | P0 仅 gz；bz2/xz/zst 写 P1 | `flate2`（纯 Rust）/ `bzip2`→`libbz2-rs-sys`（纯 Rust）/ `lzma-rust2`（纯 Rust）/ `zstd`（标准版 C） | pure-rust 档 zst 写降级；其余同上 |
| **7z** | LZMA / LZMA2 / COPY | P0 | P0（写 LZMA2；COPY 可） | `sevenz-rust2` 0.30 | 若 S-9 发现互通缺陷→按 7z 回退策略（§2.2） |
| | BZIP2 / PPMd / DEFLATE | **P0 读**（`sevenz-rust2` 的 bzip2/ppmd/compress 特性；每条方法 1 个 7-Zip 26.06 生成样本 + 1 个损坏样本，AC-F-04）；**条件：S-9 验证** | 不承诺 | 同上 | 若 S-9 证明某方法不可用→该行降 P1 并在 03 同步 |
| | LZ4 / ZSTD | P1 读（仅 S-9 证实 crate 支持；zstd 纯 Rust 档视 S-8） | 不承诺 | 同上 | P0 遇到→逐条错误"方法暂不支持" |
| | BCJ / DELTA | P0 读（过滤器；随 LZMA2 样本覆盖）；BCJ2 仅解压 | 不承诺 | 同上 | S-9 验证 |
| | 固实（solid） | P0 | P0（默认 true） | 同上 | S-9 验证 |
| | AES-256（数据） | P0 | P0（**条件 S-9**） | `sevenz-rust2` `aes256` | 实际互通以 S-9 为准；未过→降 P1/已知限制 |
| | 加密头 | P1 | P1（若 S-9 证实 crate 支持；否则 P2/不做） | 同上 [待验证] | 不支持→明确提示 |
| | 多卷 / 恢复记录 | P1/P2 | 不做（P0/P1 不承诺） | [待验证] | — |
| **RAR / RAR5** | 读（普通/固实/加密头/分卷） | **P1**（P0 不含） | **不做**（任何阶段不承诺） | 默认候选 `rars` 0.13.6（自述纯 Rust，Apache-2.0；**`default-features=false`，不含 `write`**）**须过 S-10 四门槛**；未过→路径 2 opt-in `unrar` 独立组件（法务签字） | 见 §2.2；通过前不得称"纯 Rust RAR 读取" |
| **其他** | ISO/CAB/LZH/WIM/ALZ/EGG… | 不做（P2 评估） | 不做 | — | 明确"不支持此格式" |

> 注：ZIP 写入的方法集合 P0 固定为 Store/Deflate/AES-256；其余写方法（bzip2/zstd/lzma/xz/ppmd）一律"解析到但不在 UI 提供写入"，避免跨工具兼容风险。ZIP 写入参数：Deflate 级别映射 `flate2::Compression` 0–9；`large_file` 触发 ZIP64；UTF-8 文件名标志位设置，见 §4。

### 1.2 格式×方法×加密×P 级×AC 编号总表（验收对照的唯一来源）

> 每条 P0 读方法：**1 个外部参考工具（7-Zip 26.06 / GNU tar 1.35+ / xz / bzip2 / zstd）生成的样本 + 1 个损坏样本**；样例来源与版本见 05 §4.2。加密列只列 P0 范围。

| 格式 | 方法/加密 | P 级（读/写） | 样本来源 | 对应 AC | 条件/回退 |
|---|---|---|---|---|---|
| ZIP | Store / Deflate | P0 / P0 | 自研 + 7-Zip 26.06 | AC-F-01/02 | — |
| ZIP | Deflate64 / BZIP2 / ZSTD / LZMA / XZ / PPMd | P0 读 / 不写 | 7-Zip 26.06 | AC-F-02 | ZSTD 在 `pure-rust` 档视 S-8 |
| ZIP | ZipCrypto | P0 读 / 不写 | 7-Zip 26.06（`-p` 传统加密） | AC-F-02/12 | — |
| ZIP | AES-256 (AE-2) | P0 读 / P0 写 | 7-Zip 26.06 | AC-F-01/02 | 写为 AE-2；`zip` `aes-crypto` |
| ZIP | AES-128 (AE-1/AE-2) | P0 读 / 不写 | 7-Zip 26.06（AES-128 选项） | AC-F-02 | **依 S-8 实测**：`zip` 能否读 AE-1 待验证；不支持则 AC-F-02 该子项降 P1 并在 03/01 同步 |
| ZIP | CRC/认证篡改、提前 EOF、空 AES 条目、头名不一致 | 安全用例（P0） | 自研生成 | AC-S-05 | 0545/0548 |
| TAR | ustar / PAX / GNU 长名 | P0 / P0 | GNU tar 1.35+ | AC-F-03 | — |
| TAR | gzip | P0 / P0 | GNU tar + gzip | AC-F-03 | — |
| TAR | xz / bzip2 / zstd | P0 读 / P1 写 | GNU tar + xz 5.4+ / bzip2 1.0.8+ / zstd 1.5+ | AC-F-03（读） | bz2 两档可用；zst 纯 Rust 档视 S-8 |
| 单流 | .gz / .bz2 / .xz / .zst | P0 读；写仅 .gz P0（bz2/xz/zst 写 P1） | gzip / bzip2 / xz / zstd | AC-F-03 | 同上 |
| 7z | LZMA / LZMA2 / COPY | P0 读 / P0 写（LZMA2/COPY） | 7-Zip 26.06 | AC-F-04 | S-9 条件 |
| 7z | BZIP2 / PPMd / DEFLATE | P0 读 / 不写 | 7-Zip 26.06 | AC-F-04 | S-9 条件；未证则降 P1 |
| 7z | BCJ / DELTA（过滤器） | P0 读 / 不写 | 7-Zip 26.06 | AC-F-04 | S-9 条件 |
| 7z | LZ4 / ZSTD | P1 读 / 不写 | 7-Zip 26.06 | —（P1） | S-9 证实支持才列 P1 |
| 7z | Solid / AES-256 | P0 | 7-Zip 26.06 | AC-F-04 | **条件 S-9**；未过→降 P1/已知限制 |
| 7z | 加密头 | P1 | 7-Zip 26.06 | — | S-9 证实才列 P1 |
| RAR/RAR5 | 普通/固实/加密头/分卷 | P1 读 / 不写 | WinRAR 7.30 / rar CLI | —（P1） | S-10 四门槛；未过转路径 2 |
| ZIPX / 40+ 长尾 | — | 不做（P2 评估） | — | AC-F-10 | 明确报错 |

### 1.1 编码/解码后端边界

- **纯 Rust crate 优先（默认）**：`miniz_oxide`（flate2 默认）、`zlib-rs`、`lzma-rust2`、`lz4_flex`、`deflate64`、`ppmd-rust`、`zopfli`、`tar`、`sevenz-rust2`、`rars`（过 S-10 后）；**`bzip2` 默认后端 = `libbz2-rs-sys`（纯 Rust 重实现，许可 bzip2-1.0.6），标准版与 `pure-rust` 档都用它**。
- **接受宽松许可的 C 后端（仅标准构建）**：`zstd-sys`（BSD-3-Clause，随源码静态编译）。**`bzip2-sys`（C）不启用**；`zip` 的 `bzip2-rs` 特性（名字有迷惑性）实际启用 C，**禁用**；纯 Rust 档仅关闭/替换 zstd。
- **不引入**：`xz2`/`liblzma`（前者停更、后者 C 绑定且无必要）、`lz4` C；zstd C 在 pure-rust 档禁用。
- **C++ 后端**：`unrar`（UnRAR restriction）、7-Zip C++（LGPL2.1+unRAR restriction+BSD）**仅 opt-in、不进默认分发**（§2.2、§2.3）。每个 C/C++ 依赖必须记录"封装层许可"与"内嵌源码/二进制许可"两层（04 §5）。

## 2. 7z 与 RAR 的边界

### 2.1 7z 写入策略：`sevenz-rust2` 唯一默认实现

**决定**：默认构建只使用 `sevenz-rust2` 0.30（Apache-2.0，纯 Rust，MSRV 1.93），**不默认引入 7-Zip C++**。P0 对用户开放的 7z 写入范围是 **LZMA2 压缩 + 可选 AES-256 加密 + 固实缺省**；其他方法/加密头/多卷/恢复记录按下列分期。

理由（证据见 tech-research §2.2、§3）：
1. **许可**：7-Zip 主体 LGPL-2.1+，含 unRAR restriction 代码与 BSD；即便动态链接，分发方也需提供 7-Zip 源代码/重链接义务，且 unRAR 部分会带来 RAR 相关义务；静态链接/修改更复杂。`sevenz-rust2` 为 Apache-2.0，无这些牵连。
2. **构建**：MSVC/MinGW/GCC 跨平台构建 7-Zip C++ 的成本高（需维护 C++ 工具链/编译缓存），与"Rust + CPUI 小团队"不匹配。
3. **能力**：对比 `sevenz-rust`（0.6.1，停更、无有效维护、**禁用**），`sevenz-rust2` 活跃维护并支持写入、过滤、AES-256、固实写入——是唯一可行的纯 Rust 默认路径。**[B] 自述能力，未实测 → S-9。**

**回退/触发条件（何时才考虑 7-Zip C++ 后端）**：满足全部：
- S-9 显示 P0 必需写入场景与 7-Zip 26.06/Bandizip 8.03 互通失败 > 0，或存在不可接受的损坏/性能差距（如 >2×）；且
- 上游 30 天内无修复/无可行绕过；且
- 产品评审确认该场景为 P0 必需（LZMA2+AES-256 基础场景几乎不可能，故实际触发概率低）。
触发后的做法：**可选 feature `backend-7z-cpp`，通过动态库或独立进程（更隔离许可/崩溃）封装；不进默认分发；法务确认 LGPL 合规（随附许可/源码获取方式）**；默认仍走 `sevenz-rust2`。前端 `ArchiveWriter` trait 不变，迁移成本限于一个 writer 实现（~1–2 人周，估）。
- 若 S-9 证明 `sevenz-rust2` 的 **AES-256 写入** 或 **固实写入** 不满足 P0：优先收窄 P0 承诺（加密头/多卷本就不在 P0），并把"7z AES-256 写入"降为 P1/已知限制；**不因此引入 C++**（除非同时满足上述触发）。这避免"为小场景背上 C++ 许可/维护负担"。

### 2.2 RAR 解压的合法路径与分发边界

**事实基线**（2026-12-29，见 tech-research §2.4）：
- `rars` 0.13.6（Apache-2.0，纯 Rust，MSRV 1.89，仓库 2026-05 创建）README 自述支持 RAR14–RAR70 的读、写、修复；`docs/writer-limits.md` 给出各版本写入能力表；自述"could use more testing at volume"。**是否可写不是"不可能"，成熟度未验证**。
- `unrar` / `unrar-sys` 0.5.8 封装 RARLAB UnRAR C++；crate 封装代码 MIT OR Apache-2.0，但内嵌 UnRAR 源码受 **UnRAR restriction**（禁止用其开发 RAR 兼容压缩器；可再分发但须保留限制声明；不得称原版）。需 C++ 工具链；能力限于 list/extract/test/memory，不支持创建/随机访问。
- UnRAR restriction 的**间接取得**：7-Zip、NanaZip、ZipLark、Ziplyn 的 RAR 支持来自 UnRAR 派生代码。RARLAB restriction 字面针对"修改过的 UnRAR 源码"的分发，对未修改源码/纯二进制的义务范围无官方解释；**本项目的合规政策按保守/最坏情况假设**（待法务确认）：默认分发不引入任何 UnRAR 派生的源码或目标码。义务来源拆两栏：**字面义务** = 不分发修改过的 UnRAR 源码（不得用其构建兼容 RAR 的压缩器）；**保守范围** = 默认产物不含任何 UnRAR 派生源码/目标码（含 7-Zip/NanaZip/ZipLark/Ziplyn 的 RAR 组件）。因此默认依赖树不得包含 UnRAR 派生件（CI 检查，04 §6）；"用别人的二进制"不隔离风险。
- crates.io `unar` 0.1.2 是 unix `ar` 归档工具（2021 年停更），**与 RAR 无关**，不选；The Unarchiver 的 `unar` CLI 是另一项目，许可/分发条款待法务，不进 P0/P1。
- WinRAR EULA 禁止用 RAR/WinRAR/UnRAR 源码或二进制重建 RAR 压缩器（来源：WinRAR EULA 原文，见 tech-research §4/§5 许可表，访问日期 2026-12-29；**待法务确认条款解释**）；这是对**UnRAR 派生路径**的约束，不是对所有独立实现的数学不可能声明。

**产品决定**（本项目）：
1. **RAR 写入不进入 P0/P1/P2 承诺**。理由：① `rars` 写入成熟度/测试量不足（自述），② RAR 算法为专有技术，商业分发前的法务评估未完成 **[待验证]**。这是产品/法务决定，而非"绝不能"；未来若要做，必须重新评估（不在本设计范围）。
2. **默认分发 RAR 只读，候选 `rars`**：
   - feature `format-rar-rars`（Apache-2.0 元数据；自述纯 Rust）。**在 S-10 四项门槛全部通过后进入 P1 默认构建**；P0 阶段可先以 feature 形式随 P1 开发，不进 P0 验收。
   - **S-10 四项门槛（缺一不进默认构建）**：①**兼容性**：对参考集（RAR4/RAR5、普通/固实、ZipCrypto/AES 加密头、分卷、Unicode 名、链接）与 UnRAR 对照，解压结果 ≥99% 无静默错误（字节级一致）；任何 panic/越界为阻断项。②**许可与来源**：crate LICENSE 与仓库 LICENSE 一致、提交者/代码来源可追溯、确认非 UnRAR 派生（源码比对/声明）。③**纯 Rust 验证**：`cargo tree -e features` 无 C/C++ 构建依赖，可复现构建。④**法务/专利**：RAR 算法为专有；取得法务对"rars 独立实现可分发、RAR 只读边界、不提供 RAR 写入"的签署意见。**纯 Rust 兼容性通过 ≠ 法务通过**。
   - 若任一未过：**默认构建不含 RAR 读取**（GUI 对 RAR 显示"此格式需可选组件，未随附"），按**路径 2** 转 `unrar` opt-in 独立组件（用户显式勾选、法务签字、随附 UnRAR 许可与 restriction 文本、SBOM 分项，见决定 3 与 04 §5 的"默认分发"定义）；"不自动顶替"仅指**不把 unrar 静态编入默认构建、不静默替换后端**；不静默降级、不把 RAR 计入已支持格式、不得静默砍掉 RAR。
3. **`unrar` 仅作可选 feature `format-rar-unrar`（路径 2）**：不进默认分发（定义：**默认分发 = 默认构建二进制 + 默认安装流程，默认不安装任何 UnRAR 派生组件**；五处同一定义见 00 H4 / 01 §2.2 / 03 §2.2 / 04 §5 / 05 S-10）；可经用户显式勾选安装（随安装器提供时默认不勾选、须法务签字），或由独立下载的可选组件提供。启用时须：随附 UnRAR 许可文本与 restriction 声明；源码注释与 README 醒目声明"含 UnRAR 派生代码"；法务确认；发布产物/SBOM 分项标明；CI 断言默认安装包/SBOM 不含 `unrar`/`libunrar`。**若法务否决路径 2 → 回产品层重议"替代 Bandizip"目标（与 04 §5 一致），不得静默降级为不做 RAR。**
4. **`no-rar` 构建**：同时关闭两种 feature，完全不含 RAR 相关代码；`cargo tree -e features` 检查通过。
5. 间接路径隔离：`backend-7z-cpp`（若未来启用）同样不得进默认分发；默认依赖树 CI 断言无 `unrar`/`libunrar`/`p7zip`/`7z-sys` 等。

## 3. 安全模型（解压/创建/预览统一）

> 威胁模型：恶意归档（路径穿越、链接、炸弹、名称欺骗、AES 篡改）、损坏归档、不可信文件名/编码、并发与半写状态、密码泄露、凭证/隐私。目标是**默认不写越界、不写链接、不静默截断、不留半成品、不漏密码**。

### 3.1 路径校验（Zip Slip / 路径穿越）

对每个条目路径（原始字节解码为字符串后）：
1. 统一分隔符：`\` → `/`（仅用于解析；写入时按 OS 规则）；拒绝空组件（除尾随 `/` 表示目录）。
2. 拒绝绝对路径：以 `/`、`\`、`~`（仅作为首组件时按字面处理，不展开）、Windows 盘符 `X:`、UNC `\\server\share` 开头的条目 → `Rejected(AbsolutePath)`。
3. 词法归一化：逐组件处理 `.`（跳过）与 `..`（弹出；若弹出越过根 → 拒绝 `PathTraversal`）。**仅词法，不解析符号链接**（因为不跟随链接）。
4. 根包含校验（**词法前置检查，不构成 TOCTOU 安全保证**）：以 `target_root` 的规范化绝对路径 + 归一化相对路径拼接后，校验结果仍在 `target_root` 之下（逐组件比较，不依赖 `canonicalize` 对不存在路径的失败）。**真正的安全保证来自写入器的 no-follow 句柄相对语义（§3.2）：预检中的 `symlink_metadata` 只用于尽早拒绝，明确声明"路径校验不提供 TOCTOU 保护"。**
5. 名称清洗（Windows 及三平台统一策略，默认开）：
   - **规则冻结（AC-S-03）**：Windows 保留设备名（`CON, PRN, AUX, NUL, COM1..9, LPT1..9`，含带扩展名与大小写变体）、尾随点/空格、超长组件/路径、非法字符 → **一律拒绝该条目并报告（RejectedName/WindowsNameInvalid），不改写、不自动安全改名**。三平台同一规则（在 Unix 上也执行 Windows 规则，保证跨平台一致与可移植）。
   - 拒绝 ADS：含 `:` 的组件 → 拒绝 `AlternateDataStream`（Unix 上 `:` 合法，但为跨平台一致与防 NTFS ADS 欺骗，默认拒绝；**路径/链接/名称规则 P0 不可关闭**；P2 也不放开）。
   - 控制字符（< 0x20）、保留字符（`<>:"|?*`）：三平台统一拒绝并报告（`IllegalChar`）；Unix 上也不放行，保持跨平台一致。
   - 每个组件长度/全路径长度：组件 > 255 字节或整路径超平台限制（Windows 用长路径 API 后仍 > 32767，或未启用长路径时 > 260；Unix PATH_MAX-1）→ 拒绝 `NameTooLong`，不截断、不改名。
6. 最大路径深度（组件数）默认 16（与 `max_depth` 一致；另设嵌套归档深度单独限额，P1 嵌套预览）。
7. 路径碰撞（大小写/Unicode 归一化）：**按目标文件系统实测**——Windows NTFS 与默认 macOS APFS 大小写不敏感，但 macOS APFS 可格式化为大小写敏感，须探测（Windows 固定不敏感；Unix 按 per-directory case 语义：默认敏感，若目标挂载为 casefold/不敏感则按不敏感处理；探测失败保守按不敏感处理）。两个条目解析到同一目标（`A.txt`/`a.txt`）→ 检测并报告 `CaseCollision`；macOS 上额外将名称按 HFS+/APFS 规则做 NFD 归一化后比较（NFC 的 `é` 与 NFD 的 `e`+U+0301 是同一文件）：碰到的后者**拒绝并报告**，不静默改名。碰撞检测在规划阶段完成，写入器仍以 `O_EXCL`/`CREATE_NEW` 兜底。

**实现位置**：`archive-security::validate_entry_path`；任何写盘路径必须来自 `SafeRelPath`（不透明类型，无法从外部构造绕过）。

### 3.2 符号链接 / 硬链接 / 特殊条目

- **全阶段（P0/P1/P2）唯一策略：拒绝所有符号链接、硬链接、设备/块/字符/FIFO 条目**——不创建入磁盘，写入 `rejected` 列表（`EntryKind` 来自元数据，判断在规划阶段）。**不再规划 `SafeRelativeOnly`**；`LinkPolicy` 只保留 `RejectAll`（枚举保留为将来扩展位的类型，但不存在第二个可用取值）。**理由**：与 A v2「整体拒绝」口径统一（评审 TR-P1-2 二选一）；链接链/TOCTOU/绝对链接/跨根链接的检查复杂，压缩工具核心场景不需要创建链接；创建归档时也跳过链接条目并警告。若未来要支持链接保留，属于产品范围变更，需重新安全评审，不在本设计内。
- **重解析点/Junction/挂载点**（Windows）：目标目录已存在链接组件 → 拒绝；不在根内创建。所有文件系统操作以 no-follow 句柄相对语义执行（§3.2 写入器保证），预检的 `symlink_metadata` 不是安全依据。
- **文件属性**：P0 不恢复 xattr/ACL/Windows ADS/资源叉；POSIX mode 仅保留 `0o777`，清除 SUID/SGID/sticky（AC-S-07）；mtime 恢复（默认开；失败警告不致命）；只读属性按需。

### 3.3 压缩炸弹与配额（不信任声明）

- **不信任声明大小**：所有读取经流式计数（每 read 累加）；不为条目预分配 `Vec::with_capacity(declared_size)`（`zip` 2025–2026 共 9 条 RustSec：明确涉及分配的为 RUSTSEC-2026-0429 unbounded-allocation/DOS 与 RUSTSEC-2026-0547 panic/allocation；其余多属 `extract()` 的符号链接/权限/路径处理与解析差分，见 04 §3.2——禁止 `extract()` 与按声明预分配）。
- 默认配额（`ExtractPolicy`）：**路径/名称/链接规则属于安全底线，P0 不可关闭**；字节/条目/深度配额可配置，"关闭配额"必须显式设置并在 UI 与任务报告里警示（不允许静默忽略安全阈值）。
  - `max_entries = 1_000_000`（总数，含目录；超出→任务级中止报 `LimitExceeded`，删临时根，已提交条目保留并报告）。
  - `max_entry_bytes = 64 GiB`（单条目解压后；可配至无上限但不建议）。
  - `max_total_bytes = min(可用空间 − 1 GiB 预留, 500 GiB)`（默认；可配）；目标盘可用空间在开始时检查并在写入中持续检查 `ENOSPC`。
  - **比率策略（已裁决）**：字节配额是硬边界（硬拒）；比率触发的是"确认/拒绝"动作。压缩比 > 1000:1 且解压总量 > 1 GiB 时，任务达到警告阈值即以 `ConfirmRequired` 事件暂停等待用户确认（不静默继续）；默认 `Ask`，可配置为 `Reject`（继承企业/批量策略）或 `Allow`（仍受字节配额约束）。理由：硬拒比率会误伤零填充、日志等合法高压缩数据。任何情况下不得超过 `max_total_bytes`。
- 超限语义：**任务级中止，不截断**；**提交前失败→删除临时根，目标中旧文件不受影响、无半成品；提交后失败→已提交条目保留并逐条报告，任务 `CompletedWithWarnings`/`Interrupted`**（不存在跨条目的整任务回滚）。区分"安全规划阶段拒绝的条目（可继续其他条目，`CompletedWithWarnings`）"与"运行时配额超限（任务级中止）"。README/Docs 写明。
- 内存：解码器的中间缓冲有界（由 crate 决定；如 PPMd 内存模型、7z 固实块字典——7z 字典大小可声明极大，需在打开时校验字典/内存预算并拒绝超预算归档，`MaxMemory` 策略）+ 单任务缓冲 ≤4 MiB。
- 嵌套归档：P0 不递归自动解压（用户手动），避免嵌套炸弹；P1 预览嵌套时同样限额与深度 ≤2。

### 3.4 完整性与认证

- ZIP：CRC32 在写入完成后校验；AES 条目需校验认证码（HMAC）。RUSTSEC-2026-0545（2026-10-22，修复 `zip >= 9.0.0`）场景为 **AES 条目在数据提前结束或为空时返回而未校验认证码**；影响 AES 读取路径（`by_name_decrypt` 等，`aes-crypto`），**不只是 `extract()`**。锁定 9.10.1 只是前提，实现层还必须确认/保证读取路径校验认证码，并把篡改、截断、提前 EOF、空 AES 条目样本纳入回归（AC-S-05）；错误 → 该条目失败、不提交明文、删临时文件。
- 7z：每个文件 CRC；固实块错误可能导致后续条目不可读（报告）。
- TAR/GZ：CRC/校验和（gzip trailer）校验；不通过则失败。
- 设计：`EntryStream` 在 EOF 暴露校验结果（或包装器读完后调用 `verify()`），安全写入器在**提交前**确认校验通过；不通过→删除该条目的暂存文件、记录 `EntryIssue`，不进入提交阶段。
- 测试归档 = 全量流式读取并校验，不落盘（`TestSink` 丢弃数据并计数）。

### 3.5 临时文件、原子写入与并发（D-P1-2 方案）

**安全不变量**：解码数据只写入**私有暂存区**；对目标目录的修改只发生在**提交段**（逐条原子改名）；目标既有组件的链接/重解析点不会被跟随；写入期保护来自**句柄相对 no-follow 语义**，不依赖路径字符串上的预检。

1. **打开目标根**：从可信锚点（用户选择路径的最近存在祖先）逐组件以 no-follow 打开目录句柄；任何组件是 symlink/reparse point（非目录）→ 拒绝 `LinkInTarget`。之后的 `target_root` 即持有句柄。
   - Unix：`openat(parent_fd, name, O_RDONLY|O_DIRECTORY|O_NOFOLLOW|O_CLOEXEC)` 逐级；创建目录用 `mkdirat`，文件用 `openat(..., O_CREAT|O_EXCL|O_WRONLY|O_NOFOLLOW, 0600)`。
   - Windows：`CreateFileW` 带 `FILE_FLAG_OPEN_REPARSE_POINT|FILE_FLAG_BACKUP_SEMANTICS` 打开父句柄并调用 `GetFileInformationByHandleEx(FileAttributeTagInfo)` 校验 `ReparseTag == 0`（IO_REPARSE_TAG_MOUNT_POINT/SYMLINK 一律拒绝）；文件/目录创建与改名用 NT 句柄相对调用（`NtCreateFile` 以 `RootDirectory` + `NtSetInformationFile(FileRenameInformation...ReplaceIfExists=FALSE)`，或 `SetFileInformationByHandle` 等价 API）；不以拼接路径字符串写文件。
2. **建私有暂存根**：在同盘 `target_root` 下以 `mkdirat(root_fd, ".kestrel-partial-<task_id>", 0700)` 创建（O_EXCL 语义；已存在或失败即错误，不占用他人目录）；目录内写 `.kestrel-owner` 标记（安装 ID、task_id、pid、起始时间，仅这些，无路径/用户名）。若 `target_root` 不可写则在开始前失败返回，不静默换盘。
3. **物化**：按 §3.1 校验后的相对路径在暂存根内逐组件 `mkdirat`（已存在即失败，不跟随）/ `openat(O_CREAT|O_EXCL|O_NOFOLLOW)` 写文件；写完关闭后校验（§3.4）。**预检 `symlink_metadata` 只用于尽早拒绝，不是安全依据。**
4. **提交段**：逐条目从暂存根到目标——从 `root_fd` 重新逐组件 no-follow 打开/创建目标父目录句柄（`O_NOFOLLOW|O_DIRECTORY` / Windows 重解析点校验），再 `renameat(stage_parent_fd, name, dest_parent_fd, name)`（Linux 可加 `RENAME_NOREPLACE` 按冲突策略；Windows 用句柄相对改名；覆盖仅在用户显式选择时用原子替换 API `ReplaceFileW`/`SetFileInformationByHandle`）。**每次改名只针对单个文件/目录，无跨条目回滚。**
5. **失败语义（非"回滚"）**：
   - **提交前失败**（解码/校验/配额/取消/进程强杀在提交前）：删除暂存根；目标中旧文件不受影响，不出现任何半成品。
   - **提交阶段失败或强杀**：已提交条目**保留**并逐条报告（`CompletedWithWarnings`/`Interrupted`，含已提交/未提交清单）；未提交条目留在暂存根中由清扫删除，不得出现在目标中；UI 不称"已全部解压"。
   - 取消/磁盘满同此语义：`Io(ENOSPC)` 在提交前→删暂存根，提交中→已提交保留并报告；提示清理空间。
6. **创建压缩包**：`<dest_dir>/.<dest_name>.kestrel-partial-<task_id>`（同盘，用 above 句柄相对创建）→ finish 校验 → 原子 rename 到 `<dest>`；目标已存在按冲突策略，以 `RENAME_NOREPLACE`/`ReplaceFileW` 实现"绝不静默覆盖"。
7. **清扫**：启动时只清扫匹配 `.kestrel-partial-*` 且**内含合法 `.kestrel-owner` 标记（安装 ID 匹配、为本用户所有、目录非链接/重解析点）**的目录；不递归清理其他文件、不跟随链接；无法确认归属的遗弃目录仅告警不删除（记录 `orphan_staging`，不含路径，仅任务计数）。
8. **并发**：进程内同目标根互斥（`Mutex<HashMap<RootKey, TaskId>>`，后到任务排队或显式拒绝；RootKey 为根句柄标识而非路径字符串）；跨进程：P0 依赖 S-7 通过的 SingleInstance/锁文件（`lockfile` 于暂存之外的私有锁目录）；**若 S-7 失败，跨进程文件锁提前到 P0**（AC-S-08）。提交段的逐条改名受目标父句柄 no-follow 保护，即使另一进程并发替换父目录为链接也不会写出根外。

> 设计取舍：不做全量暂存根整树原子切换（要求目标目录不存在或整目录替换，会破坏"解压到已有目录/覆盖部分文件"的常见语义）；选择"私有暂存根 + 提交段逐条原子改名"，其代价是提交阶段非全有或全无，由第 5 条语义与 UI 报告如实呈现。预置符号链接父目录、并发替换父目录、提交中途强杀样本进 AC-S-06/05 §4。
>
> **同步盘/网络盘已知限制（A §7 P2-6）**：SMB/NFS 等网络文件系统上的 rename 可见性、租约与缓存可能导致提交期间其他端读到部分结果或 rename 延迟；这是暂存根 + 逐条原子改名的边界（05 §4.2 网络盘验证行），P0 不承诺网络盘上的全有或全无，文档须告知。

### 3.6 创建归档时的安全

- 源文件符号链接：**默认不跟随**（`lstat` 语义）；**跳过该条目并警告（不加入归档、不跟随读取目标、继续其余条目）**，最终摘要列出跳过项；防止意外打包敏感文件。目录遍历中的目录符号链接同理跳过并警告。
- 源目录遍历：不跨挂载点？P0 跟随挂载目录但检测循环（inode/设备号 + junction 重解析点）；跳过无权限文件并报告，不静默丢弃（最终摘要列出跳过项）。
- 文件名编码：写入 UTF-8；ZIP 设置通用标志位 bit 11（UTF-8）当非 ASCII；TAR 用 PAX 扩展头存 UTF-8 长名；7z 内部 UTF-16。**读取**时文件名解码策略见 §4。
- 不打包隐藏文件？**默认包含**（用户选择目录即全部），UI 明示；可在设置提供排除项（P2）。
- 敏感文件（密钥等）不特殊处理（用户责任）；日志不记路径。

### 3.7 密码处理

- 输入：密码输入框（默认掩码、可显示切换）；不写入设置（除非密码本 P1 且用户显式）；不写日志/诊断/崩溃转储/任务报告；内存 `Zeroizing`；任务结束清零；不进入 `AppEvent`（只有 `PasswordRequired` 事件，由 UI 回调 `resume_with_password` 提供）。
- 错误密码：`WrongPassword`（ZIP 可能表现为 CRC 失败，需区分"密码错"与"数据损坏"：AES 认证失败通常意味着密码错或数据损坏，UI 文案"密码错误或文件损坏，重试？"）；重试次数不限但每次重新派生。
- 密码提示：`password_hint()` 由格式层提供（不保证可信，仅展示）。
- 写密码：要求两次输入确认；强度提示（不强制）；AES-256 覆盖 ZIP/7z；ZipCrypto 不提供写入。
- P1 密码本：OS keychain 存储（不落明文），或会话内内存；绝不写日志。

### 3.8 预览安全（P1）

- 不执行任何归档内内容（无脚本/宏/HTML 渲染）；图片仅在内存解码，限制像素（如 4096×4096）与内存；文本限制字节数；hex 限制；解码器崩溃隔离在 worker（panic 转错误）；不把预览内容写入磁盘缓存（拖出缓存另论，见 §5）。

## 4. 文件名编码与本地化

- **ZIP 文件名（默认顺序冻结）**：读取时 ① 若通用标志位 bit 11 置位 → 按 UTF-8（非法序列→替换并标记 `EncodingIssue`，**不**回退猜测）；② 未置位且原始字节是合法 UTF-8 → 按 UTF-8（很多中文工具不设 bit11 但写 UTF-8）；③ 否则默认按 **CP437**。**P0 编码识别与切换**：UI 显示当前编码，可一键切换 UTF-8/GBK/GB18030/CP437（另预置 Shift_JIS、EUC-KR）重解码；**不自动猜 GBK**（避免误判；自动探测列 P1；切换记入设置 P1）。**P0 验收口径**：UTF-8 与 CP437 中文名默认可读；GBK 无标志名手动切换后名称字节级还原正确；任何非法序列一律显示 `EncodingIssue` 标记、不静默替换。`ArchPath { raw, display, encoding }` 保留原始字节，展示不丢信息。写入时非 ASCII 名一律 UTF-8 并置 bit 11。
- **TAR**：GNU/PAX（UTF-8）或 ustar 字段；UTF-8/ASCII 为主，非 UTF-8 罕见；保留 raw。
- **7z**：UTF-16LE；转 Rust String（lossy 替换 lone surrogate）。
- **压缩输出**：始终 UTF-8（ZIP bit 11；TAR PAX）。
- **i18n**：界面 zh-CN（完整）、en（完整）；文案 key 管理；日期/数字按 locale；P2 其他语言。CPUI 内置 i18n（Fluent）可复用，但应用文案由自有 i18n 表管理（避免绑定 GUI 库的翻译机制——锁版本迁移成本）。

## 5. 跨平台抽象（`archive-platform`）

**目标**：三平台同一套上层行为；OS 差异封装为 trait/函数，可注入测试。

```rust
pub trait FileSystem {
    fn metadata_no_follow(&self, p: &Path) -> io::Result<Meta>;
    fn symlink_metadata(&self, p: &Path) -> io::Result<Meta>;
    fn available_space(&self, p: &Path) -> io::Result<u64>;
    fn atomic_replace(&self, tmp: &Path, dest: &Path, overwrite: bool) -> io::Result<()>;
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;
    fn create_dir_all_nofollow(&self, root: &Path, rel: &SafeRelPath) -> io::Result<()>;
    fn set_permissions_sanitized(&self, p: &Path, mode: Option<u32>) -> io::Result<()>;
    fn set_mtime(&self, p: &Path, t: TimeStamp) -> io::Result<()>;
    fn temp_root_for(&self, target: &Path, task: TaskId) -> io::Result<PathBuf>;
}
```

- **路径**：内部统一 `/` 分隔 + `SafeRelPath`；OS 路径转换（Windows `\`、长路径 `\\?\` 前缀按需、保留非法字符拒绝）；显示用 UTF-8 lossy；不将 `OsStr` 假定为 UTF-8（Unix 非 UTF-8 文件名的创建：P0 写入时源文件名非 UTF-8 → 转 lossy 并警告或跳过？设计：源文件名非 UTF-8 时用 lossy 替换并写入警告，且归档内标志为 UTF-8；P1 可考虑原字节存储——ZIP 允许非 UTF-8 名但不互操作，故默认 lossy + 警告）。
- **原子替换**：见 §3.5；`atomic_replace` 由平台实现：Linux/macOS 同卷 `rename(2)` 原子；Windows 目标已存在时优先 `ReplaceFileW`（文档化的替换 API，保留 ACL/备用流语义需核对文档），不可用时回退 `MoveFileExW(MOVEFILE_REPLACE_EXISTING)` 并在失败时可解释；验收不假设 Windows 替换严格原子（AC-S-06/AC-S-08）。
- **临时目录**：同盘（target 下隐藏目录）；清理策略。
- **默认目录/配置目录**：`project_dirs`（或 `directories`/`dirs`）为 P1/P0 设置与日志目录（许可待核，04 §3）。
- **Shell/桌面集成**（P1，见 05 里程碑 M3）：
  - **Windows**：安装器写 HKCU 经典 verbs（"解压到…"）；Win11 顶层菜单需 Sparse MSIX 包（或 `IExplorerCommand` 注册；Ziplyn 用 Sparse MSIX + HKCU verbs 的思路可参考，不抄代码）[待验证 S-5]。注意 MSIX 签名/证书与安装体验；卸载清理。
  - **macOS**：`CFBundleDocumentTypes`（文件关联）、`Services`/`NSApplicationDelegate application:openFile:` 接收打开请求（CPUI 的 SingleInstance 不覆盖 "Open With"/Dock drop，需 Spike S-5）；Quick Actions（P1）；Dock 拖放到图标要验证。
  - **Linux**：`.desktop` MIME 关联 + 文件管理器脚本/扩展（Nautilus/Dolphin/KDE 差异）；`FileManager1` D-Bus 可选；AppImage 与 deb 两种分发的关联差异。
- **拖出缓存**：`~/.cache/kestrel/dragout/<taskid>/`（或 `dirs::cache_dir`）；退出/定时清理；磁盘空间检查。
- **打开文件（默认程序）**：`opener` crate（许可待核）。
- **单实例**：`cpui-desktop` SingleInstance（0.4.3，lib.rs 明确 Windows/macOS）；若 S-5 显示不满足文件关联打开，应用层另做单实例转发（平台相关，P1）。

### 5.1 打包与分发（`cargo-packager`，证据见 tech-research §1.4、§1.6）

| 平台 | 产物（P0） | 签名/公证 | 备注 |
|---|---|---|---|
| Windows 10/11 x64 | NSIS `.exe`（安装器）；可选 MSI（`wix`，P1） | Authenticode（证书待验证）；未签名可运行但有 SmartScreen 警告 | Sparse MSIX（Win11 菜单可选包）P1，需 MSIX 签名 |
| macOS 13+（arm64 优先，x64 待 CI 成本） | `.app` 打包为 dmg | Developer ID + notarytool 公证 + staple（证书待验证）；无证书则临时 ad-hoc，仅开发分发 | CPUI 0.4.3 平台要求 macOS 13+（Verified）；arm64/x86_64 构建 |
| Linux x86_64 | `.deb` + AppImage | 无签名（P1：GPG 发布签名/校验和） | 构建环境 glibc ≥2.28（Debian 10/AlmaLinux 8 或容器），避免高版本 glibc 符号；CJK 字体（fonts-noto-cjk）依赖需声明/检测 |

- **CI 矩阵**：Win/Mac/Linux 三平台构建；`cargo-packager` 在 Linux 用 AppImage 打包、Windows NSIS、macOS .app（打包多为平台原生）。[待验证 as of 2026-12-29：是否新增独立 `cpui-packager` 名称以 docs 为准]
- **更新**：P1/P2 可选"检查更新"（HTTPS 获取签名清单/校验和，用户可关闭；不自带后台服务）；`cargo-packager-updater` 评估但不默认启用。
- **可复现/供应链**：提交 `Cargo.lock`、`rust-toolchain.toml`（1.93.x）、构建脚本记录工具链版本；发布产物附 SHA-256；SBOM（cargo-cyclonedx）；第三方许可（cargo-about）。
- **NOTICE/商标**：分发 CPUI 需随附其 LICENSE 与 NOTICE/归属（渲染器源自 Winc 等）并遵守 TRADEMARKS（衍生分发改名政策）——由 cargo-about 生成并人工核对；不把 CPUI 名称作产品名。产品名 Kestrel 商标检索待验证。
- **纯 Rust 档分发**：`pure-rust` 构建（仅关闭/替换 C zstd；bzip2 已是纯 Rust）作为可选发布物（Linux musl 静态包候选），P0 仅构建验证，发布 P2。未过 S-8 时该档不含 zstd，分发页与"关于"页写明能力差异。

## 6. 日志/隐私与合规（与 02 §8、04 §5 一致）

- 默认无遥测、无广告、无账号；离线可用。
- 本地日志与导出诊断均脱敏；用户可一键清空。
- 许可：SBOM 两层许可（封装 vs 内嵌 C/C++）；默认构建不含 UnRAR 派生件；CI 的 `cargo-deny`/`cargo-audit`/自定义依赖树断言（04 §6）。

---

*修订记录见 [REVISION.md](./REVISION.md)。*
