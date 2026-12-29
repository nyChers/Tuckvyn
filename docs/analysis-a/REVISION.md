# 修订记录（竞品分析员 A）

分支：`docs/analysis-a`　范围：`docs/analysis-a/`　作者：竞品分析员 A

## v1 — 2026-12-29（独立交付，待交叉评审）

- **交付物**：`docs/analysis-a/competitor-analysis.md`（本文件同目录）。
- **范围**：执行摘要与「替代 Bandizip」可行性判断；12 个竞品（Bandizip、7-Zip、NanaZip、ZipLark、Ziplyn、WinRAR、PeaZip、BreeZip、WinZip、Keka、BetterZip、The Unarchiver/unar）+ CPUI 框架专项；功能矩阵（格式/平台/许可 + 体验/安全/商业化）；定价与商业模式；许可与合规风险；更新记录与用户评价（轶事标注）；Rust 压缩生态（zip/flate2/zstd/xz2/liblzma/lzma-rust2/lz4_flex/bzip2/sevenz-rust2/unrar 等）；机会点 5 条；风险清单与 12 项待验证；45 条证据链接表。
- **证据基线**：一手来源优先（官网、购买页、更新记录、GitHub README/License/Cargo.toml、GitHub API、RustSec）；访问日期 2026-12-29（Asia/Hong_Kong）。
- **独立性**：未读取 B 的草稿与架构师设计文档；Lead 转述的评审员抽查注记（m00162、m00191）以 B 级来源标注。
- **已知缺口（待验证，详见正文 §11.2）**：
  1. WinRAR / WinZip / Keka MAS 的价格与部分条款；BreeZip 商店页；Bandizip CLI/包内编辑/EULA；NanaZip CLI 与修复能力；ZipLark 版本口径差异与预览；Ziplyn 自述性能未复现。
  2. `zstd`/`bzip2` 的纯 Rust 后端状态与许可、`lzma-rust2` 许可、`tar` crate、`zip` 在 RustSec 的其余 2026 公告。
  3. CPUI 的 i18n 语言覆盖、无障碍实测、拖放（控件表无独立控件）、0.x 稳定性承诺。
  4. 用户评价仅 2 条 Bandizip 轶事（论坛帖 + AlternativeTo 小样本），不足以代表普遍满意度。
- **「unarak」消歧**：未检索到同名知名压缩工具，按 The Unarchiver 的命令行工具 `unar/lsar` 处理，并列入待验证；若用户所指另有其物需纠正。

## 评审记录（待填）

| 轮次 | 日期 | 评审人 | 意见摘要 | 处理 |
|---|---|---|---|---|
| — | — | — | 待 task-5 交叉评审 | — |

## 交叉评审输出（待填）

- 对 B 的分析：待填（首轮独立阶段不查看 B 草稿）。
- 对架构师设计：待填。
- 对评审意见的回应与修订：待填。
