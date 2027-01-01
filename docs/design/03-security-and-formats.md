# 03 · 格式与编解码策略、安全模型、跨平台抽象（v2.1）

- 版本：v2.1（2027-01-02，同步 codec 核心复用分层，详见 09；v2.0 rev4：2026-12-31，评审修订；rev4：虚拟拖放所有权统一 tuckvyn-platform 平台模块、CPUI 仅触发事件（D-R2-17）；第二轮 rev2：按第二轮分析员证据与 00/01/06/07/08 rev2 对齐功能分档——预览分档、编辑 P1 ZIP v1.1/P2 7z v2.0、拖出流式 P1 v1.1、密码本/分卷 P1 v1.1、MCP P2 v2.0；双模式编解码边界、编码自动检测升级 P0、原地解压安全规则、RAR 与 7z P 级调整、壳集成/CLI/MCP 落点；rev3：§3.11 增写前 intent + A §8.4.1 恢复规则 + A1b kill 点、FS 白名单/XFS-ZFS/FAT32 口径对齐 A §8.3/§8.4、流式拖出统一 v1.1、双模式共享 `tuckvyn-codec-common`、每算法最优改为目标选择待 S-COD 认证）；v2.1：`tuckvyn-codec-suite` 为模式装配/默认 provider，格式层仅依赖 `tuckvyn-codec` API，app 注入 provider。　相关：[tech-research.md](./tech-research.md)｜[02-architecture.md](./02-architecture.md)｜[04-tech-selection.md](./04-tech-selection.md)｜[06-dual-mode.md](./06-dual-mode.md)｜[07-feature-plan.md](./07-feature-plan.md)
- v2.0 变更摘要：① §1.1 编解码边界改为双模式（HP/PR）并指向 06 §4/§7；② RAR 只读升 P0（S-10 或路径 2）；③ §3.7 密码本 P1（v1.1；OS keychain，默认关闭）；④ §3.8 预览分档（文本/hex P0 v0.3；图片 P1 v1.1；媒体元数据 P2 v2.0）；⑤ 新增 §3.9 编辑安全、§3.10 拖出/系统打开安全、§3.11 原地解压安全（v1.1 仅实验 PoC，GA 门槛 v2.0）、§3.12 编码检测与名称隐私；⑥ §4 ZIP 编码 v0.3 自动检测；⑦ §5 壳集成/拖出/单实例更新；⑧ §5.1 双模式分发与 PR 能力表；rev2：版本分档对齐 01/07（编辑 P1 v1.1/P2 v2.0、MCP P2 v2.0），并吸收 GS 系列与 A §8 安全不变量。
- 证据：库版本/许可的逐条来源见 [tech-research.md](./tech-research.md) §2、§6（访问日期 2026-12-29/30）；本文只引用结论与设计影响。未实测项以 **[待验证]** 标注。

---

## 1. 格式能力矩阵（P0/P1/P2 与回退）

> 读/写能力以"目标能力"列出；"实现"列给出技术路径；"降级/回退"是当实现不满足或未通过 Spike 时的行为。

| 格式族 | 变体/方法 | 读 | 写 | 实现路径（版本见 04 §3） | 降级/回退 |
|---|---|---|---|---|---|
| **ZIP** | Store / Deflate | P0 | P0 | `zip` 9.10.1；编解码经 `CodecProvider`（HP libdeflate / PR zlib-rs，见 06 §4）；写：Store/Deflate/AES-256 | — |
| | Deflate64 | P0 读 | 不写 | `zip` `deflate64` 特性（纯 Rust `deflate64`） | 读取失败→报 `UnsupportedMethod`（每条目），不崩溃 |
| | Bzip2 | P0 读 | P1（写） | `zip` `bzip2` → `bzip2/default` → `libbz2-rs-sys`（**纯 Rust**，两档均可用）；**禁止 `bzip2-rs`（C）** | 解码失败→逐条错误；写不承诺 P0 |
| | Zstd | P0 读（HP 与 PR 均可用：HP C zstd 1.6.0 / PR ruzstd 0.9.1） | P1（写）；HP 可用，**PR 写关闭直到 G4 达标** | `zip` `zstd` 经 `CodecProvider`（06 §4/§6） | `CodecCaps.zstd_encode=false` 时置灰并返回 `E_UNSUPPORTED_FEATURE`，不静默回退 |
| | LZMA / XZ | P0 读 | P1（写） | `zip` `lzma`/`xz` → `lzma-rust2`（纯 Rust） | 写不承诺 P0 |
| | PPMd | P0 读 | 不写 | `zip` `ppmd` → `ppmd-rust` | 解码失败→逐条错误 |
| | ZipCrypto | P0 读 | 不写 | `zip` 内置（`aes-crypto` 之外的 legacy 解密） | — |
| | AES-256 (AE-2) | P0 读 | **P0 写** | `zip` `aes-crypto` | `AE-1` 读支持[待验证]，不支持则明确报错 |
| | ZIP64 | P0 | P0 | `zip`（`large_file` 等） | — |
| | 分卷（split） | P1 读（v1.1） | P1 写（v1.1） | 自研分卷读写（07 §3.7）[待验证 zip crate 支持]；兼容 `.z01/.z02…` 命名 | 打开不完整/缺卷→明确报错 `E_SPLIT_MISSING`，不误当损坏；分卷包不支持编辑；7z 分卷写 v1.2 仅评估 |
| **TAR** | ustar / PAX / GNU 长名 | P0 | P0 | `tar` 0.4.47（MIT OR Apache-2.0，纯 Rust；只手写 header/entry，落盘走安全管道） | — |
| | tar.gz | P0 | P0 | `tar` + `flate2`（miniz_oxide 默认；可选 zlib-rs） | — |
| | tar.xz / tar.bz2 / tar.zst | P0 读 | P1（zst/xz/bz2 写） | `lzma-rust2`（两模式）/ `bzip2`→`libbz2-rs-sys`（两模式）/ zstd 经 `CodecProvider`（HP C；PR 读 ruzstd，写按能力）+ `tar` | 两模式读均可；写 P1 视能力 |
| | tar.lz4 | P0 读（v0.3） | P2 | `lz4_flex`（两模式，HP 是否切 C 由 S-COD-4 定） | 不支持时明确报错 |
| **单流** | gz / bz2 / xz / zst / lz4 | P0 读（解压；lz4 v0.3） | P0 仅 gz；bz2/xz/zst 写 P1 | `flate2`（zlib-rs，两模式）/ `bzip2`→`libbz2-rs-sys`（两模式）/ `lzma-rust2`（两模式）/ zstd 经 `CodecProvider`（HP C；PR ruzstd 读、写按能力）/ `lz4_flex`（lz4 解码：lz4_flex，按 S-COD-4 定 C lz4） | PR 的 zst 写按 G4；其余同上 |
| **7z** | LZMA / LZMA2 / COPY | P0 | P0（写 LZMA2；COPY 可） | `sevenz-rust2` 0.30 | 若 S-9 发现互通缺陷→按 7z 回退策略（§2.2） |
| | BZIP2 / PPMd / DEFLATE | **P0 读**（`sevenz-rust2` 的 bzip2/ppmd/compress 特性；BZIP2 两模式均为 libbz2-rs-sys，DEFLATE 经 CodecProvider；每条方法 1 个 7-Zip 26.06 生成样本 + 1 个损坏样本，AC-F-04）；**条件：S-9 验证** | 不承诺 | 同上 + 06 §4 | 若 S-9 证明某方法不可用→该行降 P1 并在 03 同步 |
| | LZ4 / ZSTD | P1 读（仅 S-9 证实 crate 支持；ZSTD 经 CodecProvider：HP C、PR ruzstd，两模式读均可用） | 不承诺 | 同上 + 06 §4 | P0 遇到→逐条错误"方法暂不支持" |
| | BCJ / DELTA | P0 读（过滤器；随 LZMA2 样本覆盖）；BCJ2 仅解压 | 不承诺 | 同上 | S-9 验证 |
| | 固实（solid） | P0 | P0（默认 true） | 同上 | S-9 验证 |
| | AES-256（数据） | P0 | P0（**条件 S-9**） | `sevenz-rust2` `aes256` | 实际互通以 S-9 为准；未过→降 P1/已知限制 |
| | 加密头 | P1 | P1（若 S-9 证实 crate 支持；否则 P2/不做） | 同上 [待验证] | 不支持→明确提示 |
| | 多卷 / 恢复记录 | P1/P2 | 不做（P0/P1 不承诺） | [待验证] | — |
| **RAR / RAR5** | 读（普通/固实/加密头/分卷） | **P0 读**（v0.2 起，S-10 或路径 2） | **不做**（任何阶段不承诺） | 默认候选 `rars` 0.13.6（自述纯 Rust，Apache-2.0；**`default-features=false`，不含 `write`**）**须过 S-10 四门槛**；未过→路径 2 opt-in `unrar` 独立组件（法务签字，可发现性 AC-P-07） | 见 §2.2；通过前不得称"纯 Rust RAR 读取"；RAR 只读是"替代 Bandizip 日常"硬门槛（07 §3.3） |
| **其他** | ISO/CAB/LZH/WIM/ALZ/EGG… | 不做（P2 评估） | 不做 | — | 明确"不支持此格式" |

> 注：ZIP 写入的方法集合 P0 固定为 Store/Deflate/AES-256（P1 才评估 BZip2/LZMA/XZ 写与 HP 的 Zstd 写；**PR 的 Zstd 写关闭直到 G4**）。PPMd/Deflate64 永不写；其余写方法不出现于 UI。Deflate 级别映射：HP 用 libdeflate level 1–12（UI 映射 1/6/9），PR 用 flate2(zlib-rs) 0–9；`large_file` 触发 ZIP64；UTF-8 文件名标志位设置，见 §4。**双模式方法能力 = 静态 FormatCapabilities ∩ 运行期 CodecCaps**（06 §2/§6）。

### 1.2 格式×方法×加密×P 级×AC 编号总表（验收对照的唯一来源）

> 每条 P0 读方法：**1 个外部参考工具（7-Zip 26.06 / GNU tar 1.35+ / xz / bzip2 / zstd）生成的样本 + 1 个损坏样本**；样例来源与版本见 05 §4.2。加密列只列 P0 范围。

| 格式 | 方法/加密 | P 级（读/写） | 样本来源 | 对应 AC | 条件/回退 |
|---|---|---|---|---|---|
| ZIP | Store / Deflate | P0 / P0 | 自研 + 7-Zip 26.06 | AC-F-01/02 | — |
| ZIP | Deflate64 / BZIP2 / ZSTD / LZMA / XZ / PPMd | P0 读 / 不写 | 7-Zip 26.06 | AC-F-02 | ZSTD 两模式读均可用（HP C / PR ruzstd）；PPMd 纯 Rust ppmd-rust |
| ZIP | ZipCrypto | P0 读 / 不写 | 7-Zip 26.06（`-p` 传统加密） | AC-F-02/12 | — |
| ZIP | AES-256 (AE-2) | P0 读 / P0 写 | 7-Zip 26.06 | AC-F-01/02 | 写为 AE-2；`zip` `aes-crypto` |
| ZIP | AES-128 (AE-1/AE-2) | P0 读 / 不写 | 7-Zip 26.06（AES-128 选项） | AC-F-02 | **依 S-9/编码实测**：`zip` 能否读 AE-1 待验证；不支持则 AC-F-02 该子项降 P1 并在 03/01 同步 |
| ZIP | CRC/认证篡改、提前 EOF、空 AES 条目、头名不一致 | 安全用例（P0） | 自研生成 | AC-S-05 | 0545/0548 |
| TAR | ustar / PAX / GNU 长名 | P0 / P0 | GNU tar 1.35+ | AC-F-03 | — |
| TAR | gzip | P0 / P0 | GNU tar + gzip | AC-F-03 | — |
| TAR | xz / bzip2 / zstd | P0 读 / P1 写 | GNU tar + xz 5.4+ / bzip2 1.0.8+ / zstd 1.5+ | AC-F-03（读） | bz2 两模式均为 libbz2-rs-sys；zst 写 PR 按 G4（读可用） |
| 单流 | .gz / .bz2 / .xz / .zst / .lz4 | P0 读（lz4 v0.3）；写仅 .gz P0（bz2/xz/zst 写 P1） | gzip / bzip2 / xz / zstd / lz4 | AC-F-03 | 同上；lz4 两模式均读 |
| 7z | LZMA / LZMA2 / COPY | P0 读 / P0 写（LZMA2/COPY） | 7-Zip 26.06 | AC-F-04 | S-9 条件 |
| 7z | BZIP2 / PPMd / DEFLATE | P0 读 / 不写 | 7-Zip 26.06 | AC-F-04 | S-9 条件；未证则降 P1 |
| 7z | BCJ / DELTA（过滤器） | P0 读 / 不写 | 7-Zip 26.06 | AC-F-04 | S-9 条件 |
| 7z | LZ4 / ZSTD | P1 读 / 不写 | 7-Zip 26.06 | —（P1） | S-9 证实支持才列 P1 |
| 7z | Solid / AES-256 | P0 | 7-Zip 26.06 | AC-F-04 | **条件 S-9**；未过→降 P1/已知限制 |
| 7z | 加密头 | P1 | 7-Zip 26.06 | — | S-9 证实才列 P1 |
| RAR/RAR5 | 普通/固实/加密头/分卷 | **P0 读** / 不写 | WinRAR 7.30 / rar CLI | AC-F-RAR（07 §3.3） | S-10 四门槛；未过转路径 2（opt-in unrar 组件，AC-P-07） |
| ZIPX / 40+ 长尾 | — | 不做（P2 评估） | — | AC-F-10 | 明确报错 |

### 1.1 编解码后端边界（v2.0：双模式，以 06 §4/§7 为准）

- **两种构建变体**：**HP（高性能，默认）** = 按算法目标选择实现（**待 S-COD 认证**；Deflate→libdeflate；Zstd→C zstd 1.6.0；LZMA/BZip2/AES/CRC→Rust 纯实现；Brotli/LZ4 由 S-COD-4/5 判定是否切 C）；**PR（纯 Rust，一等变体）** = 零第三方 C/C++ 编解码 crate（Deflate→zlib-rs；Zstd 读→ruzstd、写关闭直到 G4；LZMA/BZip2/Brotli/LZ4→纯 Rust；AES/CRC→RustCrypto/crc32fast）。**每算法「目标选择」表见 06 §4（所有「最优」声明须经 S-COD 认证，未认证前称目标选择）。**
- 共享归属（D-R2-11，v2.1 调整）：HP/PR 均依赖 `tuckvyn-codec-common`（纯 Rust：lzma-rust2、bzip2/libbz2-rs-sys、brotli、lz4_flex、RustCrypto AES/ZipCrypto、crc32fast；按算法 feature 可选），HP 只对 C 加速算法追加 C 绑定（06 §2.1/§3.1）。模式 feature `mode-hp`/`mode-rust` 只由 `tuckvyn-codec-suite` 拥有并互斥；`tuckvyn-format-*` 只依赖 `tuckvyn-codec` API 并由参数注入 provider；`tuckvyn-app` 是唯一依赖 suite 的产品 crate（09）。
- 容器与压缩解耦：`bzip2`→`libbz2-rs-sys`（纯 Rust 重实现，许可 bzip2-1.0.6，两模式相同）；`lzma-rust2`（两模式相同）；`sevenz-rust2` 容器两模式相同，仅 Zstd 编解码注入；`zip` 容器经 `CodecProvider`。
- **不引入**：`xz2`（停更）、`bzip2-sys`（C）、`zip` 的 `bzip2-rs` 特性（名字有迷惑性，实际启用 C）。**PR 禁用** `zstd-sys`/`libdeflater`/`brotli-sys`/`lz4-sys`/`unrar*` 等 C 编解码 crate（白名单见 06 §7.3 / AC-P-01）。
- **C/C++ 后端**：`unrar`（UnRAR restriction）仅路径 2 opt-in 独立组件（永不默认，AC-P-07）；7-Zip C++ **不默认、不在 P0/P1 引入**（仅触发条件后评估，§2.1）。每个 C 依赖记录"封装层许可"与"内嵌源码/二进制许可"（04 §5）；HP 的 C 代码跑 ASan/UBSan（06 §8）。
- 许可结论：HP 追加 libdeflate(MIT)、zstd(BSD-3)、按判定可能 brotli(MIT)/lz4(BSD-2)/liblzma(0BSD 兼容)；PR 无 C。bzip2-1.0.6 文本与署名随 NOTICE；SBOM 分变体。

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
5. 名称规则（**冻结：拒绝而非改写**；`ExtractPolicy.sanitize_names` 字段为兼容保留但默认 false，不再表示"清洗"）：
   - **规则冻结（AC-S-03）**：Windows 保留设备名（`CON, PRN, AUX, NUL, COM1..9, LPT1..9`，含带扩展名与大小写变体）、尾随点/空格、超长组件/路径、非法字符 → **一律拒绝该条目并报告（RejectedName/WindowsNameInvalid），不改写、不自动安全改名**。三平台同一规则（在 Unix 上也执行 Windows 规则，保证跨平台一致与可移植）。
   - 拒绝 ADS：含 `:` 的组件 → 拒绝 `AlternateDataStream`（Unix 上 `:` 合法，但为跨平台一致与防 NTFS ADS 欺骗，默认拒绝；**路径/链接/名称规则 P0 不可关闭**；P2 也不放开）。
   - 控制字符（< 0x20）、保留字符（`<>:"|?*`）：三平台统一拒绝并报告（`IllegalChar`）；Unix 上也不放行，保持跨平台一致。
   - 每个组件长度/全路径长度：组件 > 255 字节或整路径超平台限制（Windows 用长路径 API 后仍 > 32767，或未启用长路径时 > 260；Unix PATH_MAX-1）→ 拒绝 `NameTooLong`，不截断、不改名。
6. 最大路径深度（组件数）默认 16（与 `max_depth` 一致；另设嵌套归档深度单独限额，P1 嵌套预览）。
7. 路径碰撞（大小写/Unicode 归一化）：**按目标文件系统实测**——Windows NTFS 与默认 macOS APFS 大小写不敏感，但 macOS APFS 可格式化为大小写敏感，须探测（Windows 固定不敏感；Unix 按 per-directory case 语义：默认敏感，若目标挂载为 casefold/不敏感则按不敏感处理；探测失败保守按不敏感处理）。两个条目解析到同一目标（`A.txt`/`a.txt`）→ 检测并报告 `CaseCollision`；macOS 上额外将名称按 HFS+/APFS 规则做 NFD 归一化后比较（NFC 的 `é` 与 NFD 的 `e`+U+0301 是同一文件）：碰到的后者**拒绝并报告**，不静默改名。碰撞检测在规划阶段完成，写入器仍以 `O_EXCL`/`CREATE_NEW` 兜底。

**实现位置**：`tuckvyn-security::validate_entry_path`；任何写盘路径必须来自 `SafeRelPath`（不透明类型，无法从外部构造绕过）。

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
2. **建私有暂存根**：在同盘 `target_root` 下以 `mkdirat(root_fd, ".tuckvyn-partial-<task_id>", 0700)` 创建（O_EXCL 语义；已存在或失败即错误，不占用他人目录）；目录内写 `.tuckvyn-owner` 标记（安装 ID、task_id、pid、起始时间，仅这些，无路径/用户名）。若 `target_root` 不可写则在开始前失败返回，不静默换盘。
3. **物化**：按 §3.1 校验后的相对路径在暂存根内逐组件 `mkdirat`（已存在即失败，不跟随）/ `openat(O_CREAT|O_EXCL|O_NOFOLLOW)` 写文件；写完关闭后校验（§3.4）。**预检 `symlink_metadata` 只用于尽早拒绝，不是安全依据。**
4. **提交段**：逐条目从暂存根到目标——从 `root_fd` 重新逐组件 no-follow 打开/创建目标父目录句柄（`O_NOFOLLOW|O_DIRECTORY` / Windows 重解析点校验），再 `renameat(stage_parent_fd, name, dest_parent_fd, name)`（Linux 可加 `RENAME_NOREPLACE` 按冲突策略；Windows 用句柄相对改名；覆盖仅在用户显式选择时用原子替换 API `ReplaceFileW`/`SetFileInformationByHandle`）。**每次改名只针对单个文件/目录，无跨条目回滚。**
5. **失败语义（非"回滚"）**：
   - **提交前失败**（解码/校验/配额/取消/进程强杀在提交前）：删除暂存根；目标中旧文件不受影响，不出现任何半成品。
   - **提交阶段失败或强杀**：已提交条目**保留**并逐条报告（`CompletedWithWarnings`/`Interrupted`，含已提交/未提交清单）；未提交条目留在暂存根中由清扫删除，不得出现在目标中；UI 不称"已全部解压"。
   - 取消/磁盘满同此语义：`Io(ENOSPC)` 在提交前→删暂存根，提交中→已提交保留并报告；提示清理空间。
6. **创建压缩包**：`<dest_dir>/.<dest_name>.tuckvyn-partial-<task_id>`（同盘，用 above 句柄相对创建）→ finish 校验 → 原子 rename 到 `<dest>`；目标已存在按冲突策略，以 `RENAME_NOREPLACE`/`ReplaceFileW` 实现"绝不静默覆盖"。
7. **清扫**：启动时只清扫匹配 `.tuckvyn-partial-*` 且**内含合法 `.tuckvyn-owner` 标记（安装 ID 匹配、为本用户所有、目录非链接/重解析点）**的目录；不递归清理其他文件、不跟随链接；无法确认归属的遗弃目录仅告警不删除（记录 `orphan_staging`，不含路径，仅任务计数）。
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
- **密码本（P1，v1.1；默认关闭）**：OS keychain 存储（Windows Credential Manager / macOS Keychain / Linux Secret Service），或会话内内存；绝不写日志、不写入设置导出（AC-F-Pwd-1）。keychain 不可用 → 降级为不持久化并提示。CLI 的密码输入用 `--password-stdin`（不落 argv）；MCP 不接收密码参数（UI/调用方经环境或交互提供；v2.0 MCP 写工具另有白名单与日志）。

### 3.8 预览安全（P0：文本/hex v0.3；P1：图片 v1.1；P2：媒体元数据 v2.0）

- 不执行任何归档内内容（无脚本/宏/HTML 渲染；**不预览 SVG/HTML/Office 宏**）；图片（P1，v1.1）仅在内存解码（白名单 PNG/JPEG/GIF 首帧/WebP/BMP），**限额 64 MP 像素 / ≤256 MiB 内存**，解码在 worker（panic 转错误/`E_PREVIEW_*`），解码后释放；文本 ≤1 MiB、hex ≤64 KiB；不把预览内容写入磁盘缓存（拖出/媒体缓存另论 §3.10/§5）。
- 图片解压炸弹：对容器内嵌入图像的解码同样受像素/内存限额与 zlib 展开限额约束，超限 → `E_PREVIEW_TOO_LARGE` 并显示"不可预览"；不接受 SVG（XML 实体/远程引用风险）与任何需要执行代码的格式；不带出不信任的 EXIF 到日志。
- 媒体元数据（P2，v2.0）：仅解析 MP3/MP4/OGG/FLAC 的时长/标签/编码参数（symphonia/lofty/mp4 等纯解析库，选型 04 复核），不播放、不解码音频帧；"用系统程序打开"经 `OpenSystem`：解压到有界缓存（≤256 MiB/≤10 文件，与拖出缓存共用配额）后交系统默认程序，**MOTW 传播**（Windows `Zone.Identifier` 由用户选择的系统程序决定；我们不剥离 MOTW；从互联网下载的归档整体带 MOTW 时，打开的缓存文件按平台规则传播）。

### 3.9 包内编辑安全（P1：ZIP v1.1 / P2：7z v2.0）

- 编辑 = **原子重写**：读旧包 → 写同目录临时新包 → 校验 → rename 覆盖；**永不原地改字节**（那是实验性原地解压（v1.1 PoC）的领域，且只用于解压）。
- 名称规则：新增/重命名条目套用 §3.1 冻结规则（拒绝而非改写）+ 重名/大小写/目录冲突检查（`E_EDIT_NAME_*`）；冲突在规划阶段全部预检，不做部分提交。
- raw-copy 未变条目：压缩字节与本地头原样复制（ZIP：不重压缩、不改 CRC/方法/加密参数；7z：按块/固实块复制）；raw-copy 条目在目标包中的名称若被重命名，只改目录元数据，不改压缩数据；头名与中央目录一致性检查（`enforce_header_consistency`）在编辑读取路径同样开启；旧包中既有不一致按"保留原样 + 警告"，不放大。
- 安全边界：编辑写新包仍经 `tuckvyn-security` 名称/路径规则与 `AtomicCommit`；不写目标目录外的路径；拒绝 ADS/保留名/控制字符；锁定/NTFS 重解析点 → 失败且旧包不变；临时包 `.tuckvyn-partial-edit-<task_id>` 同盘，启动清扫。
- 7z：固实重写（整块）；恢复记录不保留（结果明示 `RecoveryRecordRemoved`）；加密头不支持写（v2.0 仅非加密头；读时保留密码参数）；分卷拒绝编辑。
- RAR：拒绝编辑 → 提示"转换为 ZIP/7z 后编辑"；TAR：不支持条目级编辑（流式）。
- 失败/取消语义：rename 前任何失败/取消 → 删临时包，旧包不变；rename 完成后取消被忽略并报成功；旧包保持有效直到 rename 成功（AC-F-Edit-2）。

### 3.10 拖出与会话外文件安全（P0：拖出 v0.3 缓存；P1：v1.1 Win/macOS 流式）

- **拖出缓存**（v0.3 基线，所有平台）：预解压到 `<cache>/dragout/<session>/<task_id>/`（自有命名空间，复用名称冻结规则与安全写入器；配额默认 1 GiB 可配；LRU+退出清理）。`prepare` 只登记路径与清理（不在其中解压）。缓存条目属"用户主动拖出的文件"，权限 0600/继承用户 umask；带 MOTW 传播（Windows）按平台规则。
- **流式拖出（P1，v1.1；Win/macOS）**：数据由归档流式解码进 OS 提供的目标流/临时 URL，**应用不写自己的临时文件**；损坏/取消 → 该文件流失败（目标显示失败，绝不"成功截断"）；不预读出界；字节计数/配额限制单文件与总量（防炸弹拖出）；仍不执行内容。
- **Linux**：无标准虚拟文件拖放协议 → 缓存并在 UI 标注"已预解压到缓存"（降级不当隐藏）。
- **系统打开**（媒体/其他）：只对白名单/用户显式请求的条目解出到 Media 缓存（≤256 MiB/≤10 文件），过期清理；不自动打开、不在下载/解压后自动执行归档内程序（`Autorun` 类条目即便存在也永不执行）。

### 3.11 原地解压（低磁盘模式）安全（v1.1 仅实验性 PoC；正式 GA 门槛 v2.0）

> 依据：analyst-a-r2《hatchzip-analysis.md》§4.2/§8.3 G1–G12/§8.4 A1–A12/§9（2026-12-31）；本节为该分析意见的设计采纳与固化。

- **定位与版本闸门**：**v1.0（P0）不做 in-place**；默认路径永远是「暂存根 `.tuckvyn-partial-*` + 逐条校验 + 原子提交」，普通解压失败必须保证原包不变（AC-S-06）。v1.1 只提供**实验性 PoC**：独立构建 feature `lowspace-poc`（默认构建不含、入口隐藏）、设置显式打开 + 二次确认；**不是 GA 承诺**。**正式 GA 最早 v2.0**，前提是 G1–G12 与 A1–A12 全部通过、S-14 安全评审与对抗测试签字、且不削弱 v1 验收；未达标则永久不做。v1/v1.x 的低风险替代是 **O6「解压前空间预算预检」**（v0.2 起）：标准解压需要 X = 归档 + 输出 + 余量、可用 Y、差多少与三条建议（换目标盘 / 清理 / 先备份再删源归档 + 解压）；不足时绝不开始；估算按 FS 分配单元保守过报。
- **独立引擎与独立不变量**：`tuckvyn-inplace` 为独立模块（独立计划器/提交协议/恢复语义），不复用普通解压的暂存根路径与「提交前失败全删、提交阶段逐条报告」语义；普通解压代码不为它加分支（仅 `ExtractMode::LowDiskInPlace` 枚举与调度，feature 关闭时不可达）；UI 文案独立（「低磁盘解压（实验，会逐步消耗归档）」），与普通解压明确区分。
- **格式/FS 白名单（G2/G12）**：首版仅 ZIP（stored/deflate 单文件，未加密）与未压缩 TAR；FS 白名单（A9 实测矩阵）**NTFS/APFS/ext4/btrfs** 的普通目录，且分配单元/元数据/hole-punch 能力检测通过才开放（无 hole punch 时所有 unit 整体提取、任意中断点仍可 restore）；**XFS/ZFS 须先纳入 S-14 实测矩阵并通过后才开放（当前白名单不覆盖）**；FAT32/exFAT/SMB/NFS/网络盘在 UI 中禁用 low-space 模式（回落普通解压）。
- **先拒绝清单（G3，A1–A12 证据齐全前全部拒绝）**：加密条目/加密头；符号链接/硬链接/其他特殊文件；**输出路径已存在文件（启动前已存在的用户文件一律拒绝；无 `--replace` 前拒绝，`--replace` 首版不做；唯一例外是本次 run 在 rename 后、journal 前留下的未 claim 输出——按 §8.4.1 恢复规则识别补记或转 recover 三选一，绝不覆盖也不静默丢弃）**；跨文件系统/网络盘（SMB/NFS）/只读卷/云同步目录；分卷（split ZIP/多卷 7z/RAR）；压缩 tar（.tar.gz/.bz2/.xz/.zst）与单流；7z solid 或 LZMA2 重启点流式；RAR（含 solid）；SFX 前缀；路径穿越/保留名/ADS/Windows 保留名；名称以 `.tuckvyn*` 或临时名后缀结尾的条目；大小写或 Unicode 折叠冲突（按文件系统实测规则）；重名条目；unit 大小 > 可用空间 50%（保守）；**FAT32/exFAT（拒绝理由：分配单元/元数据/崩溃一致性未验证且不在 S-14 实测矩阵；无 hole-punch 仅为附加理由）**；只读卷。每扩展一种格式/特性必须单独立项重过 G/A 门槛。
- **提交顺序与持久化（G5，必须按序；rev3 增写前 intent 并直接引用 A §8.3 G5/§8.4.1）**：**⓪ 写前 intent**：写任何 `.part` 之前，先把本批 unit 的 intent 原子落盘到 journal（tmp→fsync→rename→fsync 目录）：run_id、archive 身份（路径解析 + 首尾 hash 样本）、archive 截断前长度与 tail 位置/CRC、每个 unit 的最终输出名与输出路径、归档内字节区间、期望解压后长度与内容 CRC-32、part 临时名、运行前该最终名不存在的记录、reserved 峰值；intent 落盘后只可追加 claim/adopted/abort，不得改写。① 写 unit 到 `<name>.tuckvyn-inplace-<id>.part`（含 run_id）→ ② flush/fsync 文件 → ③ 读回逐字节/CRC-32（AES 认证）校验，与格式期望值一致 → ④ 原子 rename 到最终名 → ⑤ fsync 上层目录 → ⑥ 原子写 journal 的 claim（tmp→fsync→rename→fsync 目录）记录 committed 长度与 committed_units + archive 截断位置（committed_len）→ ⑦ fsync journal → ⑧ **才**截断归档到批起点（`SetEndOfFile`/`ftruncate`）→ ⑨ fsync 归档。**不变量：数据持久化并校验前不 claim；任何可能已出现在最终名的输出都必有先于它、已落盘的 intent；归档永不先于 journal 持久化被截断（归档不在 claim 前截过该 unit）**。任何一步失败/中断：不截断未提交字节、不删除/覆盖非本应用创建的文件；kill -9 注入覆盖 ⓪ 写前/写一半/落盘、part 写入中、rename 前/后、目录 fsync 前/后、journal claim 写前/写一半/rename 后、journal fsync 前/后、truncate 前/后、归档 fsync 前（A1–A2 + A1b）。**rename 后、journal 持久化前崩溃**：最终名存在但未 claim → `recover` 按 run_id/计划清单（目标最终名、大小、unit CRC）+ 归档身份 + CRC 读回校验识别为本 run 已校验输出，**补记 committed（原子写 journal + fsync）后继续，绝不覆盖、绝不静默丢弃已校验输出**；不符或不存在 → 不动该文件，转 `recover` 三选一（继续重做该 unit / restore / 放弃并保留剩余归档）；启动前已存在的用户文件仍按 G3 拒绝。
- **journal 位置与信任锚（G4，来源不可信）**：journal/tail/进度一律写在**用户私有 profile 目录**（`%LOCALAPPDATA%/Tuckvyn/lowspace`、`~/Library/Application Support/Tuckvyn/lowspace`、`$XDG_STATE_HOME/tuckvyn/lowspace`，权限 0600），**不是归档旁 sidecar**；归档旁出现的任何「进度/journal」文件一律不信任、不作为授权来源。journal 内容：schema 版本（旧程序拒绝新版本 journal）、随机 run_id、archive 身份（路径解析 + 首尾 hash 样本）、output 绝对路径、format、units、tail_start/tail_crc、committed 列表/committed_len、reserved 峰值、每 unit CRC；并绑定 **OS 生成的不可伪造身份**（Windows DPAPI/Credential Manager、macOS Keychain、Linux Secret Service；最低 0600 + 用户 UID 所有权）的 profile token。resume/restore 仅在 token + archive 身份 + output 路径 + journal CRC/版本**全部匹配**时才受理，否则拒绝且不动任何文件。不跟随 sidecar 或其临时名的链接；**绝不因 journal 声称而删除/覆盖目标文件**——删除只针对本应用创建且经身份校验的 `.tuckvyn-inplace-*` 自有文件；归档内条目名与 sidecar/临时名同名一律拒绝；旧版本拒绝新 journal。
- **恢复与空间记账（G6/G7/A4/A6）**：必须提供 `restore`：用保存的 tail + journal 把剩余前缀重封为普通 ZIP/tar（补尾索引/结束块；保留原 SFX stub/偏移约定），在新归档重新打开核对剩余条目清单；覆盖式恢复先保存被覆盖字节，恢复失败不损坏剩余数据；restore 自身可重跑；无流式释放（无 hole punch）时任意中断点都可 restore。空间记账：按 FS 分配单元（4 KiB–1 MiB）+ 每文件/目录元数据常数 + 运行自身 sidecar + 保留余量（默认 ≥2 GiB 或可用空间 10% 取大）**保守过报**；估算不确定（clone/快照/共享 extent/预读块）→ 直接拒绝并回落普通解压；运行中每批前复核可用空间，不足则停在安全点且不截断未提交字节；拒绝时不动任何东西。**峰值预测必须 ≥ 实测（不低估）**，过报幅度在 UI 明示并由 S-14 标定；A4 判据：不出现负余量、过报率 ≤ 约定阈值（初值 10%，以 S-14 实测为准）。
- **崩溃/中断后的失败原子性与可恢复状态（与 A §8.4.1 一致）**：`recover` 先对账 journal（intent/claim/adopted）与归档实际长度、目标目录状态，再按规则处理：**R1 已 claim** → 按 claim 继续；归档长度 > committed_len 仅补截断到 committed_len；< committed_len 用保存的 tail 触发 restore，不猜测。**R2 未 claim 但最终名已存在** → 按 run_id/计划清单 + 归档身份 + CRC 读回校验相符 → 补记 committed 后继续（不覆盖、不静默丢弃已校验输出）；不符 → 不动该文件，转三选一（继续重做该 unit / restore / 放弃并保留剩余归档）。**R3 未 claim 且最终名不存在** → 清理本 run 的 `.part`（有 intent 且名含 run_id）或继续重做该 unit。**R4 intent 缺失/损坏** → 最终名存在则不动文件并转三选一；不存在则从最后 committed 点重做或 restore。`recover` 三选一（继续 / restore 为普通归档 / 放弃并保留剩余归档），任何选项不静默删数据；状态「归档已消耗但输出未完成」必须能 restore 或继续；取消在 ≤1 s 内停下、part 可清理或可识别、残留清理不误删用户文件（A5），取消/失败停在安全点；同目标/同归档并发拒绝或排队（A10，句柄相对 no-follow）；损坏输入停在错误点且不截断未校验 unit。
- **对抗样本与测试（G11/A1–A12）**：kill-point 矩阵（intent 写前/写一半/落盘→写 part→flush→读回→**rename 后**→目录 fsync 前/后→**journal 写前/写一半（tmp 写入中 / rename 后 fsync 前）**→journal fsync 前/后→**truncate 前/后**→归档 fsync→删归档每步注入 kill -9 + 真实断电/拔盘模拟 + 磁盘满 + 取消，每批多次）100% 通过；**必须覆盖 A1b（rename 后 journal 前崩溃）：补记 committed 后继续 / 不匹配转三选一 / 不覆盖不静默丢弃**；resume 后输出与源归档逐字节一致（SHA-256）；A3 输出逐字节等于条目原始内容；restore 在任意中断点可被 7-Zip/unzip/tar 打开并完整解压剩余条目；100 归档输出与标准路径逐字节一致；A7/A8 预置伪造 journal（指向/路径/大小/committed_len 异常）、归档内同名 sidecar 条目、`.tuckvyn-inplace-*` 处链接、符号/硬链接条目、穿越、保留名/ADS、大小写/Unicode 折叠冲突、压缩炸弹、超大声明 size → 全部拒绝且目标目录与归档前后哈希一致；删除/篡改 profile/journal/绑定不一致 → 拒绝 resume/restore 且不动文件；A9 FS 矩阵 NTFS/APFS/ext4/btrfs(如可达) 实测（XFS/ZFS 须先纳入 S-14 矩阵并通过后才开放；FAT32/exFAT 禁用）；A10 并发/单实例；A11 性能（低磁盘模式慢 ≤3×，紧盘更慢提示，feature 关闭时零开销）；A12 回退与默认安全（默认关、关闭后普通解压回归无差异、发布说明披露安全模型变化并需评审员与安全测试签字）。**验收用例原文以 analyst-a-r2 §8.4 的 A1–A12（含 A1b/§8.4.1）与 §8.3 的 G1–G12 为准**；其中 **G8**（「保留归档」按钮直达普通解压、首屏显示预检所需/可用/预计峰值）、**A5**（取消 ≤1 s、part 清理或可识别、残留清理不误删用户文件）、**A10**（同归档/输出并发保护、句柄相对 no-follow）、**A11**（`check` <1 s）均逐条验收（D-R2-14）。
- **许可与独立实现（G10）**：只借鉴公开机制思想（从尾截断、tail 先存、journal 不变量、读回校验、restore 重封、按 FS 分配单元记账、profile 绑定、归档内 sidecar 名拒绝），不复制 HatchZip 代码/测试素材/文档文本；自有命名 `.tuckvyn-inplace-*` 与 journal schema；不引入其 UnRAR 路径作为 Tuckvyn RAR 默认方案（RAR 政策见 04 §5）。
- **版本对应**：v1.1 = 实验 PoC（仅 ZIP/TAR，feature 默认关）；v1.2 = 7z 单固实块/非固实 block 的评估 spike（不承诺实现）；v2.0 才可能 GA。未过门槛则**不发布**（实验开关也不保留或砍掉），并明确回归到「普通解压 + O6 空间预检」。
### 3.12 文件名编码检测与隐私（P0：v0.2 手动 / v0.3 自动）

- 顺序（§4 更新）：① bit11 → UTF-8；② 无 bit11 但字节合法 UTF-8 → UTF-8（来源 ValidUtf8）；③ v0.3 自动：`chardetng`+`encoding_rs` 候选集 {GB18030(含 GBK), GBK, Big5, Shift_JIS, CP437, EUC-KR}，置信度 ≥0.75 采用，否则回退 CP437 并标 `FallbackCp437`；④ 来源与置信度进入 `ArchPath.source`（UI 显示"自动检测 x%"）；⑤ 用户可一键切换（单条/整包），仅重算显示，不改 raw；⑥ 非法序列 U+FFFD + `EncodingIssue`。
- **隐私**：显示名/原始字节可进入 UI 与用户主动导出的报告（用户选择），但**默认日志不记录任何名称/路径**（AC-P-03）；编码检测在 worker 内存中进行，不写盘、不上传。
- 误判纠正：v0.3 UI 在状态栏显示当前编码与来源，编码菜单列出候选（置信度），选择后重解码并记住会话内的包级选择；误判不破坏 raw 字节（字节级还原 100%）。

## 4. 文件名编码与本地化

- **ZIP 文件名（v2.0：v0.2 手动，v0.3 自动）**：读取时 ① 若通用标志位 bit 11 置位 → 按 UTF-8（非法序列→替换并标记 `EncodingIssue`，**不**回退猜测）；② 未置位且原始字节是合法 UTF-8 → 按 UTF-8（很多中文工具不设 bit11 但写 UTF-8）；③ 否则 v0.2 默认 **CP437**，可一键切换 UTF-8/GBK/GB18030/Big5/CP437/Shift_JIS/EUC-KR 重解码；**v0.3 起自动检测**（chardetng+encoding_rs，置信度 ≥0.75 才采用，否则回退 CP437 并标来源；UI 显示来源/置信度，可一键纠正；准确率 ≥95% @ 05 §4.2 语料）。`ArchPath { raw, display, encoding, source }` 保留原始字节，展示不丢信息。写入时非 ASCII 名一律 UTF-8 并置 bit 11；编辑 raw-copy 未改条目保留原名称字节。详见 §3.12、07 §3.2。
- **TAR**：GNU/PAX（UTF-8）或 ustar 字段；UTF-8/ASCII 为主，非 UTF-8 罕见；保留 raw。
- **7z**：UTF-16LE；转 Rust String（lossy 替换 lone surrogate）。
- **压缩输出**：始终 UTF-8（ZIP bit 11；TAR PAX）。
- **i18n**：界面 zh-CN（完整）、en（完整）；文案 key 管理；日期/数字按 locale；其他语言 v1.2+（P1，按社区需求）。CPUI 内置 i18n（Fluent）可复用，但应用文案由自有 i18n 表管理（避免绑定 GUI 库的翻译机制——锁版本迁移成本）。

## 5. 跨平台抽象（`tuckvyn-platform`）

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
- **Shell/桌面集成**（**P0**：v0.3 基础，v1.0 增强；07 §3.3、AC-F-15/AC-P-08）：
  - **Windows**：v0.3 安装器写 HKCU 经典 verbs（"解压到…"/"在此解压"/"智能解压"/"添加到压缩包…"），无提权，卸载清理；v1.0 Win11 顶层菜单经签名的 Sparse MSIX + `IExplorerCommand`（S-Shell-1 验证签名/安装/升级体验；不可行则经典菜单展开项，不阻塞，不自动装证书）。文件关联（.zip/.7z/.rar/.tar/.gz…）v0.3 可选、v1.0 默认询问。
  - **macOS**：v0.3 `CFBundleDocumentTypes` + `NSServices`（服务菜单）+ `application:openFile:`/Open with/Dock drop 接收（CPUI SingleInstance 覆盖度 S-Shell-1 验证）；v1.0 Finder 扩展（Quick Actions；HP 构建用 Swift/ObjC shim，PR 保留 Services 级可用性）；`NSFilePromise` 仅拖出（v1.0）。
  - **Linux**：v0.3 `.desktop` MIME 关联 + Actions（自定义动词，`Exec=` 用参数数组）；AppImage 与 deb 的关联安装差异；无 root 写入 `~/.local/share`；不提供 Nautilus/Dolphin 原生扩展（P2）。
- **拖出缓存**：`<cache>/dragout/<session>/<task_id>/`（`dirs::cache_dir`/系统临时目录下自有命名空间；S-4 校准）；默认配额 1 GiB（可配 256 MiB–8 GiB）；LRU + 退出清理 + 配额提示；磁盘空间检查；与媒体"系统打开"缓存共用管理器（§3.10、07 §3.5）。
- **拖放流式（v1.1 Win / v1.1 macOS；v1.0 只交付缓存拖出）**：OS 拖放源实现（Windows `IDataObject`+`IStream`；macOS `NSFilePromise`）**归属 `tuckvyn-platform` 的 `-win`/`-macos` 平台模块（`virtual_drag`）**；`tuckvyn-desktop` 仅提供拖放触发、进度与取消 UI 事件，不承载拖放源；数据读取由 `tuckvyn-app::dragout::open_stream` 提供；若 SPIKE-DRAG-1 判定上游 CPUI 提供 `DragOut::virtual_files` 更优，须在 03/07/08 三处同步改口径后再实施（默认所有权 = `tuckvyn-platform`）。Linux 仅缓存（无标准虚拟文件拖放协议）。
- **打开文件（默认程序）**：`opener` crate（许可待核）。
- **单实例**：`cpui-desktop` SingleInstance（0.4.3，lib.rs 明确 Windows/macOS）；若 S-5 显示不满足文件关联/Services/菜单打开，应用层另做单实例转发（命令行参数经本地 IPC 交给运行中的 GUI；v0.3 起 P0，AC-F-Shell-1/2）；壳扩展/动词以独立进程 `tuckvyn --extract …` 或由单实例转发，命令参数数组化、不经 shell（07 §3.3）。

### 5.1 打包与分发（`cargo-packager`，证据见 tech-research §1.4、§1.6）

| 平台 | 产物（P0） | 签名/公证 | 备注 |
|---|---|---|---|
| Windows 10/11 x64 | NSIS `.exe`（安装器）+ 便携 zip；HP/PR 两包；可选 MSI（`wix`，P1） | Authenticode（证书待验证）；未签名可运行但有 SmartScreen 警告 | Sparse MSIX（Win11 顶层菜单）v1.0 增强（条件 S-Shell-1，需 MSIX 签名）；v0.3 起经典 HKCU verbs |
| macOS 13+（arm64 优先，x64 待 CI 成本） | `.app` 打包为 dmg | Developer ID + notarytool 公证 + staple（证书待验证）；无证书则临时 ad-hoc，仅开发分发 | CPUI 0.4.3 平台要求 macOS 13+（Verified）；arm64/x86_64 构建 |
| Linux x86_64 | `.deb` + AppImage | 无签名（P1：GPG 发布签名/校验和） | 构建环境 glibc ≥2.28（Debian 10/AlmaLinux 8 或容器），避免高版本 glibc 符号；CJK 字体（fonts-noto-cjk）依赖需声明/检测 |

- **CI 矩阵**：Win/Mac/Linux 三平台构建；`cargo-packager` 在 Linux 用 AppImage 打包、Windows NSIS、macOS .app（打包多为平台原生）。[待验证 as of 2026-12-29：是否新增独立 `cpui-packager` 名称以 docs 为准]
- **更新**：P1/P2 可选"检查更新"（HTTPS 获取签名清单/校验和，用户可关闭；不自带后台服务）；`cargo-packager-updater` 评估但不默认启用。
- **可复现/供应链**：提交 `Cargo.lock`、`rust-toolchain.toml`（1.93.x）、构建脚本记录工具链版本；发布产物附 SHA-256；SBOM（cargo-cyclonedx）；第三方许可（cargo-about）。
- **NOTICE/商标**：分发 CPUI 需随附其 LICENSE 与 NOTICE/归属（渲染器源自 Winc 等）并遵守 TRADEMARKS（衍生分发改名政策）——由 cargo-about 生成并人工核对；不把 CPUI 名称作产品名。产品名 Tuckvyn 商标检索待验证。
- **双模式分发（v2.0，v2.1 名称统一）**：每个平台发布两种变体（HP 默认 `Tuckvyn`、PR `Tuckvyn-rust`，PR 为一等变体：v0.2 公开预览、v0.3 合规/审计推荐；目标目录/pipeline 与 HP 同套，仅编解码实现不同）。PR 无 C/C++ 编解码依赖；zstd 读可用（ruzstd）、**zstd 写关闭直到 G4**、7z 写入以 S-9 为条件、RAR 按 S-10 或路径 2。分发页与"关于"页/`--version --json` 显示构建模式、能力差异（`CodecCaps`）与 G 表摘要；不足不静默降级。Linux musl 静态包为 PR 候选，v1.x 评估。

## 6. 日志/隐私与合规（与 02 §8、04 §5 一致）

- 默认无遥测、无广告、无账号；离线可用。
- 本地日志与导出诊断均脱敏；用户可一键清空。
- 许可（v2.0）：SBOM **分变体**两层许可（封装 vs 内嵌 C/C++）；HP 默认含 libdeflate(MIT)/zstd(BSD-3)（及按 S-COD 判定的 brotli/lz4/liblzma），PR 默认零 C 编解码；两变体均不含 UnRAR 派生件与 bzip2-sys（路径 2 的独立 unrar 组件除外，单独许可文件）；CI 的 `cargo-deny`/`cargo-audit`/自定义依赖树断言（04 §6 / 06 §7.3 / AC-P-01）。

---

*修订记录见 [REVISION.md](./REVISION.md)。*
