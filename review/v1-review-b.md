# 评审报告：analysis-b v1

- 评审人：评审员（独立）；日期：2026-12-30
- 被评审对象：`docs/analysis-b` 分支 `8587ca1`（`competitor-analysis.md` 264 行、`evidence.md` 64 行）
- 对照：`review/review-framework.md` 的 D1–D10 与 §6 抽查表 B
- 独立性：本意见基于 B 文档原文 + 评审员独立复核（crates.io API、GitHub API、Bandizip 官方英文购买页/edition-comparison/help 页、rarlab license.htm、RustSec advisory-db）。B 与 A 未互读，本报告不比较两者文风，只核对事实与逻辑。

## 1. 结论

**P0=0；P1=6；P2=6。** B v1 的证据意识强（事实/推断/轶事/待验证标注、抓取失败清单、版本与日期精确），竞品矩阵、定价与许可事实经抽查基本可靠（详见 §4），"11 竞品 + 交叉验证"可作为设计的竞品基线。但存在 6 项须在定稿前修正的 P1：广告定位外推、RAR 结论过强（漏评 `rars`）、纯 Rust 路径自相矛盾、"2–4 人月"无依据、Keka 标签矛盾、首版 7z/TAR 就地写回范围无风险论证。

## 2. P1 问题（按影响排序，关闭前阻断设计定稿引用）

### B-P1-1 [P1] 「免费 + 广告」被写成 Bandizip「最大的可攻击面」，广告厌恶被当既成事实
- 位置：§1 执行摘要关键发现 #2；§7 机会点 #1。
- 问题：官方页面只能证明「广告存在（Pro/Enterprise 含 Removal of advertisements；Standard 无此项）」与「购买页文案为移除试用版广告」；不能证明用户对广告的厌恶程度、也不能证明它是"最大"可攻击面。B 自己在 §5.2、§8.2 #10 承认未做评论抽样。与 A 的 R1 P1-1 属同一问题，需同一标准处理。
- 建议：改为「待验证假设 H1（与 A 对齐）：用户对广告/付费墙的厌恶足以驱动迁移；验证方法：分层评论抽样/问卷/落地页测试」。§7 #1 证据强度「强」改为「中：广告与去广告能力存在（官方）；用户偏好待验证」。
- 关闭条件：删除"最大可攻击面"的定性，机会点 #1 标注为依赖 H1 的假设并给验证方法。

### B-P1-2 [P1] RAR 结论过强且漏评纯 Rust 实现 `rars`
- 位置：§1 #4「RAR 解压只能走 UnRAR C/C++ 绑定（`unrar` crate 明确是 C 库包装），RAR 创建受 UnRAR restriction 与 RAR 许可明确禁止」；§6 观察 1「RAR 创建法律+技术双重不可行」；§6 表未列 `rars`。
- 证据（评审员 2026-12-30 复核 crates.io API）：`rars` 0.13.6（2026-12-22，Apache-2.0，MSRV 1.89，仓库 bitplane/rars，创建于 2026-05-13，下载约 31.1 万）；描述为 "High-level Rust API for reading, extracting, writing, and repairing RAR archives"；架构师 tech-research §2.4 引其 README 自述支持到 RAR 7、并提供写入器（含密码/加密头/恢复记录/分卷）。是否真正纯 Rust、许可是否与 RAR 专有算法相容、成熟度如何仍待法务与 Spike 验证，但**"只有 C++ 绑定"和"技术不可行"的断言已不成立**。
- 建议：补 `rars` 一行并标注成熟度自述（“could use more testing at volume”）、RAR 专有性与法务待核；RAR 写入不进入产品范围的理由改为「专有算法许可/法务风险 + 实现年轻 + 非用户核心需求」，不是"技术不可行"。
- 关闭条件：§1/§6 改写 + §6 表补 `rars`（版本/许可/风险/待验证）+ §8.2 待验证项补「rars 许可文件、纯 Rust 声明、互通实测」。

### B-P1-3 [P1] 「纯 Rust 路径基本可用」的清单与自身 §6 表矛盾
- 位置：§6 观察 1「ZIP/TAR/GZIP/BZIP2/XZ(LZMA)/ZSTD 解压的纯 Rust 路径基本可用（flate2 默认、sevenz-rust2、liblzma 待复核）」；§1 #4 同期又说 "`zstd`/`lz4` 本质是 C 库绑定"。
- 问题：同一段列出的 ZSTD、BZIP2 在 B 自己的表里都是 C 绑定或待复核；`liblzma` 被标注待复核却写进"基本可用"清单；`tar` crate 未在矩阵中核实许可。归纳与证据不一致（D3）。
- 建议：改为「已核实的纯 Rust 主路径：flate2 默认 `miniz_oxide`、`lzma-rust2`（XZ/LZMA）、`sevenz-rust2`、`lz4_flex`；默认 C 绑定：`zstd`（zstd-sys）、`bzip2`（bzip2-sys）、`lz4`、`unrar`；纯 Rust 构建必须 `default-features = false` 并逐特性选择」。
- 关闭条件：改写观察 1，使清单每项与 §6 表的后端结论一致；给出构建配置要点。

### B-P1-4 [P1] Keka 被标为「开源」但许可未取得
- 位置：§2 竞品总览表 Keka 行「开源（仓库根目录未见 LICENSE 文件）」；§3 表同；§4.2 #8 又写「不能假设其开源许可」。
- 问题：许可证未识别 ≠ 开源；同一文档自相矛盾（D3/D6）。
- 建议：改为「许可未识别（GitHub API license=null，未取得许可文本）→ 不得称开源、不可复用其代码/图标/资源，仅作功能对标」。
- 关闭条件：全表与正文统一措辞。

### B-P1-5 [P1] 「2–4 人月可到日常可用」无依据
- 位置：§1「对替代 Bandizip 的可行性判断」表第一行（功能追平 ZIP/7z/TAR/RAR 读 → 2–4 人月）。
- 问题：未定义人数、是否含 Windows 壳集成/MSIX/签名/公证/更新/安全管道/三平台 UI；B 自己同表把壳集成列为"难点被低估"，且 §6 注明 CPUI/7z 互通/RAR 均未实测。该数字在原始研究与架构设计阶段会被误读为承诺（D7）。
- 建议：删除具体人月，改为「未估算；待架构设计给出 WBS 与 Spike 结果后评估；壳集成、签名/公证、安全回归、性能基线须单独计列」。
- 关闭条件：删去"2–4 人月"并补一句估算前提。

### B-P1-6 [P1] 首版即做 ZIP/7z/TAR 的 `add/mv/rm` 原子写回，范围过大且无风险论证
- 位置：§7 机会点 #3（「首版即支持 ZIP/ZIPX/7z/TAR 内文本与常见图片预览；ZIP/7z/TAR 的 `add/mv/rm` 原子写回（写临时文件+校验+替换）」）。
- 问题：B 的 §6 生态表只评了 `sevenz-rust2` 的读/写与加密 7z，没评它的**写回**能力；7z 固实包内增删改需全量重压，加密头需密码、多卷/恢复记录/安全描述符会变化，`zip` 库的更新模式对注释/额外字段/数据描述符/分卷/ZIP64 的行为未验证；TAR 的硬链接/稀疏/长名/PAX 头在写回时需保留语义。把三格式写回并列进首版，没有列出这些依赖与回退条件（D4/D5）。
- 建议：#3 拆分为「预览（P0，按编码器分阶段）」「ZIP 写回（P0，经 Spike 验证）」「7z/TAR 写回（P1/P2，经 `sevenz-rust2` 写回能力与互通测试后再定，固实包须提示全量重写）」，并注明 ZIPX 预览依赖 LZMA/PPMd/DEFLATE64/BZIP2/ZSTD 编解码器可用性。
- 关闭条件：§7 #3 按格式/阶段拆分并补风险与回退；与架构师主设计的 P0 范围对齐。

## 3. P2 问题（修订或注明接受即可）

| 编号 | 位置 | 问题/证据 | 建议 |
|---|---|---|---|
| B-P2-1 | §1 #4、§4.3、§6 表、§7 #4 | 「2026 年 / 9 条 / 9 枚 RustSec」把 2025-0168（2025-03-16，修复 >=2.3.0）算入 2026；2026 年实际 8 条（0367/0368/0369/0429/0545/0546/0547/0548），且 0548 修复 **>=9.0.5**（评审员抓 advisory-db 原文；B 自己 §6 表写 ≥9.0.5 是对的） | 统一为「2025–2026 共 9 条（2026 年 8 条），全部已修复版本 >=9.0.5（2026）或 >=2.3.0（2025-0168）」 |
| B-P2-2 | §4.2 #7、§6 表 | zstd 许可字段已核实为 BSD-3-Clause（crates.io 0.14.6）；但许可≠纯 Rust：`zstd-sys` 2.2.1 许可为 `BSD-3-Clause AND BSD-2-Clause`（评审员复核），仍是 C 后端；B 表已标 C 绑定，仅需把「许可字段」与「绑定性质」两条线写清，避免读者误以为许可变 pure Rust | 补一句"crate 许可字段不改变其 C 绑定性质" |
| B-P2-3 | §1 #3、§8.2 #1 | Ziplyn 称「仅数月大的 Rust 新秀」；GitHub API 显示 `Astral-Yang/ziplyn` 创建于 2026-12-18，v1.1.1 于 2026-12-26，抓取时约 11 天（评审员复核）；ZipLark 2026-06-15 创建约 6 个月 | Ziplyn 写"约两周大（2026-12-18 建库）"，不要"数月大" |
| B-P2-4 | §6 表 liblzma 行 | B 写「README 称 Bindings…in Rust，是否仍链接 C 待复核」；架构师 tech-research §2.1 判为 C 绑定（从 xz2 分叉，liblzma C 库）。两文档判断不一致，B 的"纯 Rust 可用"清单若含 liblzma 不成立 | 复核 Cargo.toml/build.rs 后与设计统一口径；在结论前按"待验证"处理，不列入纯 Rust 清单 |
| B-P2-5 | §8.2 待验证项 | 「unarak」重复列于 #1 与 #14（#14 "`unarak` 相关与 RAR 专利/许可"）；WinRAR 价格 404 属可接受未取证但建议把已抓到的 EULA 原文要点（40 天试用、单机/多机、禁止克隆/修改/逆向、禁止用 RAR/WinRAR/UnRAR 重建 RAR 兼容压缩器）在正文引一句原文（评审员已抓 rarlab.com/license.htm 核实 B 的转述准确） | 合并重复项；EULA 要点可引原文 |
| B-P2-6 | §5.1 / §8.2 #9 | ZipLark 官网 0.6.0 与 GitHub 0.7.0 的差异属站点发布不一致，B 将其外推为"发布流程可能失控"属推断应标推断（B 已写"可能"）；评审员 GitHub API 复核：最新 release v0.7.0（2026-12-04），tags 含 v0.6.0；快照本身正确 | 保持"可能"，不作结论性评价 |

## 4. 评审员独立抽查结果（支持 B 结论的事实）

- crates.io 2026-12-30 复核：zip 9.10.1 MIT 2026-12-22；flate2 1.2.0（B 记 2026-12-27；API 最近版本 1.2.0）、zstd 0.14.6 BSD-3-Clause 2026-12-22、zstd-sys 2.2.1 BSD-3-Clause AND BSD-2-Clause、unrar 0.5.8 MIT OR Apache-2.0 2025-02-19、bzip2 0.6.1 MIT OR Apache-2.0 2025-10-16、liblzma 0.4.9 MIT OR Apache-2.0 2026-10-19、sevenz-rust2 0.30.0 Apache-2.0 2026-12-22、rars 0.13.6 Apache-2.0 2026-12-22、cpui 0.4.3 Apache-2.0 2026-12-21。
- GitHub API 2026-12-30 复核：zhitongblog/ziplark 36★、创建 2026-06-15、pushed 2026-12-29、latest release v0.7.0（2026-12-04）；Astral-Yang/ziplyn 135★（12-29 时 128★ 合理）、创建 2026-12-18、latest release v1.1.1（2026-12-26）。两者均为真实 Rust 项目，B 对"同名/伪项目"的处理得当（未发现伪项目；ZipLyn ≠ Ziplyne）。
- Bandizip 官方（2026-12-30）：buy 页英文原文 "Buy a license to remove the ads in the trial edition"；edition-comparison 页 "Removal of advertisements ❌(Standard)/✅(Pro/Enterprise)" 支持 B「标准版含广告、Pro 付费去广告」；help 页 "How to edit a file and save it in an archive directly" 原文 NOTE "This feature works only with ZIP and ZIPX formats." 支持 B「ZIP/ZIPX 内文档编辑保存回写」（B 准确，不需改）。
- rarlab.com/license.htm 原文：40 天试用、"single computer usage license…Home users may use … all computers and mobile devices … Business users require one license per computer or mobile device"、禁止 "copy, emulate, clone, rent, lease, sell, modify, decompile, disassemble, otherwise reverse engineer"、试用版不得作为其他软件包组成部分分发 —— B §4.2 #4 转述准确。

## 5. 对照框架维度小结

- D1/D2：总体优秀（证据表 41+ 条、访问日期、A/B 级标注、抓取失败与轶事/推断分离）；扣分项为 P1-1（定性外推）、P1-5（数字无来源）。
- D3：基本自洽；P1-3、P1-4 为自身矛盾，须改。
- D4：矩阵与长尾格式意识好；P1-6 首版写回范围缺 7z 固实/加密头/多卷、TAR PAX/硬链接等异常场景。
- D5：生态成熟度、维护风险、C 绑定边界意识好；漏评 `rars`（P1-2），`tar`/`ppmd-rust`/`deflate64` 等 zip 传递可选依赖未逐一核许可（可接受待验证，但需在设计前补）。
- D6：许可矩阵与 UnRAR 派生义务意识好；Keka 标签（P1-4）须改；WinRAR/Bandizip 广告/许可事实经复核准确。
- D7：未给性能指标（对标自述标注未复现，正确）；P1-5 人月估计与 P1-6 "首版即支持"缺可验收条件。
- D8：安全清单完整（9 条公告、符号链接/硬链接/ADS/设备节点/炸弹/临时目录/权限掩码），与设计"自研安全管道"方向一致。
- D9/D10：范围声明、独立性声明、修订记录齐备；未覆盖 UI 框架对比属设计职责，已明确 defer，可接受。

## 6. 复审要求

B 修订后提交 v2，逐条回应 B-P1-1..6、B-P2-1..6，在 `review` 分支更新复审记录；P1 全部关闭后本文档通过。与 A 的交叉：A v2 已将广告表述收敛为 H1，B 需与 A、设计统一同一 H1 假设与验证方法。
