# 合入记录 — task-10（docs/analysis-a、docs/analysis-b、docs/design、review/notes → dev）

日期：2026-12-30（Asia/Hong_Kong）；执行人：评审员（reviewer）；任务：task-10；tree：tree-7bd5188818922242。

## 1. 合入前状态与前置条件

| 项 | 值 |
|---|---|
| dev 基线 | `125cd2f chore: 初始化研究与文档仓库` |
| main | `125cd2f`（与 dev 相同；**评审员全程未触碰 main**） |
| 已评审通过基线 | `docs/analysis-a@3c1d6a8`（A v3.1）、`docs/analysis-b@7ec8025`（B v2.2）、`docs/design@86ed94d`（设计 v1.3 / tech-research v1.4） |
| 评审记录分支 | `review/notes@60460ef` → 结构整理 `1c6befc` |
| 前置条件 | 设计定稿 P0/P1 全部关闭（`review/design-re-review.md` 第 5 轮；`review/r1-re-review-a.md` §7/§8；`review/r2-re-review-b.md` §5/§6）；无未关闭阻断项 |

## 2. 合入步骤与结果

全部使用 `git merge --no-ff`，保留各分支历史；**未变基、未 force、未覆盖他人文件**。

| 顺序 | 来源 | 命令 | 结果 dev commit | 冲突 |
|---|---|---|---|---|
| 1 | `docs/analysis-a` `3c1d6a8`（A v3.1，3 文件） | `git merge --no-ff docs/analysis-a` | `a340188` | **无** |
| 2 | `docs/analysis-b` `7ec8025`（B v2.2，4 文件） | `git merge --no-ff docs/analysis-b` | `e31eac9` | **无** |
| 3 | `docs/design` `86ed94d`（设计 v1.3，10 文件+tech-research v1.4） | `git merge --no-ff docs/design` | `0a74f23` | **无** |
| 4 | `review/notes` `1c6befc`（评审记录 11 文件，置于 `review/` 下） | `git merge --no-ff review/notes` | `f1dff72` | **无**（见 §3 处理） |
| 记录 | 本文件 | `git add review/merge-record.md && git commit` | 紧随 `f1dff72` 的提交 | — |

## 3. 冲突与障碍处理记录

1. **docs 三支**：各自只改 `docs/analysis-a/`、`docs/analysis-b/`、`docs/design/`，与 dev 现有 `docs/README.md` 不重叠，全部干净合入；**无需通知实现工程师解决冲突**。
2. **review/notes 的结构障碍（合入前发现并处理，评审员自行完成、未动他人文件）**：
   - 障碍 A：`review/notes` 分支树根是仓库根（`README.md`、`.gitignore`、`docs/README.md` 与 `review-*.md` 等），直接合入 dev 会改写仓库根 README/`.gitignore` 并把评审记录散落在根目录。
   - 障碍 B：评审工作树原位于 `D:/Code/ZIP/review`，嵌套在 dev 主工作树内（dev `git status` 显示 `?? review/`）；直接合入会与未跟踪目录冲突（`untracked working tree files would be overwritten`）。
   - 处理：① `git worktree move D:/Code/ZIP/review D:/Code/ZIP/.worktrees/review`，把评审工作树与其他 worktree 并列，释放 dev 的 `review/` 路径；② 在 `review/notes` 上用 `git mv` 将全部 11 个记录文件移入 `review/` 前缀（commit `1c6befc`，文件内容不变），使 dev 仓库中评审记录落在 `review/` 目录；③ `git merge --no-ff review/notes` 干净合入（`f1dff72`）。
3. 全流程零内容冲突（`Merge made by the 'ort' strategy`，无冲突标记）；无开发分支，无代码冲突。

## 4. 合入后验证（2026-12-30 10:20 前后）

- `git rev-parse --short main` = `125cd2f`：**main 未动**；`dev` = `f1dff72`（随后 + 本记录提交）。
- 四个来源子树与分支 tip 逐目录 diff 为空：
  - `git diff --stat docs/analysis-a dev -- docs/analysis-a` → 空
  - `git diff --stat docs/analysis-b dev -- docs/analysis-b` → 空
  - `git diff --stat docs/design dev -- docs/design` → 空
  - `git diff --stat review/notes dev -- review` → 空
- dev 树中 `docs/analysis-a`、`docs/analysis-b`、`docs/design`、`review` 共 28 个受控文件（A 3 + B 4 + design 10 + review 11）。
- 合入后 dev 工作树未跟踪项：`.cap/`（运行时产物）、`.worktrees/`（其他 agent 的 worktree 基础设施）——不属合入内容，未提交。
- 未改写任何分析/设计/源码文件；仅合入已评审通过的分支，并新增本评审员记录。

## 5. 未做/禁止项与结论

- **未合入 main**（main 只由 Lead 从 dev 合入）；未直接或间接改写他人文档/源码；未替他人解决冲突。
- **实现验收结论**：本阶段用户明确"只做研究与架构设计，不实现代码"，仓库无实现代码、无开发分支，故**无实现验收结论、无实现分支合入**；设计定稿通过 ≠ 实现验收，S-1…S-13 与各 AC 留待实现阶段按 05 逐项验证（见 `review/design-re-review.md` 第 5 轮 §5.3）。
- 交付物位置（dev `review/`）：评审框架 `review-framework.md`；首轮意见 `v1-review.md`、`v1-review-b.md`、`v1-review-design.md`、`tech-research-review.md`；复审记录 `r1-re-review-a.md`（A v2→v3.1，§7/§8 为第 4 轮与 A §7 关闭核对）、`r2-re-review-b.md`（B v2→v2.2）、`design-re-review.md`（第 1–5 轮，§5.3 定稿结论）；关键事实抽查 `docs/README.md`；本合入记录 `merge-record.md`。
