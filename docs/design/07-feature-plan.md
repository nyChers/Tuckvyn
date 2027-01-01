# 07 · 特色功能规划：证据、平台路径、风险与目标版本

> 版本：v2.1（2027-01-02，同步模块命名为 `Tuckvyn-*`/`tuckvyn-*`；内容仍为 v2.0 rev4（2026-12-31）：虚拟拖放所有权统一 `tuckvyn-platform`，D-R2-17）· 状态：第二轮设计 + v2.1 命名同步，待评审 · 关联：00 §3、01 §2、02 §4、03 §3–§5、04 §1、05 §2/§4、06、08、analysis-b r2、analysis-a r2、reviewer-r2 r2-review
> 本文取代 v1.x 中"包内编辑=P2（且不做原地修改）"、"拖出=预解压到缓存目录"、"智能解压 P1"、"CLI/MCP=P2 产品化"的口径；优先级与目标版本以本文与 08 为准。旧功能的主体验（打开/浏览/解压/创建/测试/编码切换/密码）不变。
> 估算口径：每项"AI 活跃工时（h）"= AI 代理实际执行的小时数，不含人类评审等待；与 08 的 WBS 逐项对账（v1.0 总量 **697 h**，rev3；F↔K 对账见 §2.2）。**所有工时为估算不是承诺。**
> **rev2（按 analyst-b-r2《feature-demand-and-rust-ecosystem.md》commit 89fdeac 的证据）**：预览、包内编辑、流式'无临时文件'拖出、分卷、SFX 读、MCP、便携、密码本、哈希清单、有限修复 的 P 级与目标版本下调/后移（P1/P2 → v1.1/v2.0）；引用改为 B r2 真实章节（§2.x）；深色/Win11 右键/智能解压/编码/测试/CLI 是竞品标配追平项（不包装为差异化）；需求表述如实分档（见 §0/§1/§2）。
> **rev3（reviewer-r2 首轮 D-R2-01..13）**：§3.6 补写前 intent 与 R1–R4 恢复规则（未 claim 残留不得当「既有输出」拒绝、不得覆盖）；流式拖出统一 v1.1；固实包图片预览预算（§3.1）；编辑写回安全性对比（§3.4）；F 表工时按 08 对账校正 + 新增 §2.2 F↔K 对账表；TAR 编辑移出范围；F 表 21 项（F-01..F-21）。

## 0. 一页结论

- **v1.0 的功能画像（rev2）**：Bandizip 级**日常基线**（Shell 右键、智能解压、编码检测、拖出缓存基线、测试、深色/高 DPI、MOTW、批量）+ 7-Zip 级读写能力（ZIP/7z 读写/加密/固实、CLI 产品化）+ 安全默认不变 + 双模式（06）。**预览、包内直接编辑、流式无临时文件拖出、分卷读写、SFX 读、MCP、便携、密码本、哈希清单、有限修复不进入 v1.0**，按 P1/P2 进入 v1.1/v2.0（证据：公开需求信号弱/未量化，多为竞品付费差异点——[推断]，B r2 §2.0）。**低磁盘原地解压（HatchZip 式）不进入 v1.0**；v1/v1.x 只交付低风险的「解压前空间预算预检（O6，v0.2）」，**v1.1 仅为实验性 PoC（独立 feature、默认关闭，不承诺 GA），正式 GA 门槛在 v2.0**（G1–G12 与 A1–A12 全过且不削弱 v1 验收）；默认解压路径永远是"暂存根 + 原子提交"。
- **证据分档（B r2 §2.0）**：深色、Win11 右键、智能解压、编码、CLI、测试、高 DPI 是**竞品标配且有公开热度**（P0 追平，不包装为差异化卖点）；图片预览、包内编辑、流式拖出是**竞品付费差异点、公开需求信号弱**（7-Zip 仓库 preview 3 条 / "modify archive" 14 条但唯一相关 0 评论 / 拖出临时目录 3 条；[推断]），列为 P1 差异化候选；校验和粘贴、便携、密码本、分卷、SFX、MCP 需求弱或未验证（P1/P2）。本文逐项标注证据等级，不把"竞品有"当"用户要"。
- **拖出"无临时文件"**：Windows 用自实现 OLE `IDataObject`（`CFSTR_FILEDESCRIPTORW` + `CFSTR_FILECONTENTS` 流式渲染）可行；macOS 用 `NSFilePromise`（AppKit/objc2 或小 shim）可行；Linux 无标准虚拟文件拖放协议 → 只能回到有界临时缓存。CPUI 0.4.3 的 `DragOut` 只支持路径 → 需 `tuckvyn-platform` 自研 COM/AppKit 适配或上游贡献，列入 **v1.1（P1）**（Windows/macOS 统一 v1.1；v1.0 只交付缓存基线），不阻塞 v0.3 的缓存实现。
- 风险最高的是三项"会动用户文件"的能力：**包内编辑**（重写失败/半写坏包）、**低磁盘原地解压**（原包被逐步截断）、**流式拖出**（跨进程流式解码失败/取消）。三者都必须有独立的原子/恢复协议与 kill-point 测试，未过门槛不得发布。

## 1. 需求证据的读法与分级

| 等级 | 含义 | 本文用法 |
|---|---|---|
| A | 官方文档/帮助/源码/定价页/发布记录/可复现 benchmark | 功能存在性、平台、限制 |
| B | 官方 issue/投票、应用商店评价、社区教程、可核对的下载/star 趋势 | 需求强度信号 |
| C | 论坛讨论、评测转述、个人体验 | 仅作方向参考，不作排期依据 |

- 不把营销词（"智能""一键"）当使用率；凡"高需求"无量化数据时标 **[推断]** 并写明验证方式（用户访谈 n≥8、GitHub Discussions 投票、beta 遥测——遥测默认关闭，只统计用户主动上报）。
- "竞品支持"≠"我们必须做"：每项决策在 §2 给出采纳/替代/不做的理由。
- 证据来源：analysis-b r2《feature-demand-and-rust-ecosystem.md》（commit 89fdeac）§2.0 总览表、§2.1–§2.12 逐项需求、§4 生态、§5 候选表；analysis-a r2《hatchzip-analysis.md》（commit 8776785）HatchZip 机制与体验；首轮 analysis-a/b 竞品矩阵（Bandizip/7-Zip/WinRAR/Ziplyn/ZipLark 等）。本文引用 `B §2.x` = B r2 的 §2.x；`A §n` = A r2 的 §n；正文给出证据现象与抓取日期 2026-12-31。B r2 未评估的功能（F-15 密码本、F-17 批量、F-19 搜索/差异、F-21 .br）引首轮证据或标 [推断]。

## 2. 功能总表

> P 级：**P0** = v1.0 必须；**P1** = v1.x 增补；**P2** = v2.0+ 或研究项；**不做** = 明确排除（理由见 §2.1）。"目标版本"给出首次交付（可为 beta）与 GA 版本。

| ID | 功能 | 需求证据（摘要） | 平台实现路径 | 主要难点/风险 | AI 活跃工时(h) | P 级 / 目标版本 |
|---|---|---|---|---|---|---|
| F-01 | 核心归档操作（打开/浏览/解压/创建/测试） | 首轮已立：Bandizip/7-Zip 基线能力；不增证据要求 | 既有 02/03 设计；双模式端口（06） | 安全管道/容器一致性（既有） | 见 08 WBS（≈250） | P0 / v0.1–v0.2 |
| F-02 | 图片/媒体预览（文本/hex 已有） | 竞品差异点：Bandizip 图像预览仅 Pro/企业（仅图片 JPG/BMP/GIF/PNG/PSD/TIFF/WEBP、不支持固实 7z/RAR）；BetterZip 6 包内查看器（$35）；7-Zip 仓库 preview 仅 3 条（#195 4 评论 0👍）→ 公开需求信号弱（[推断]）[B §2.1][A §体验] | CPUI 内图片解码为 RGBA 纹理；纯 Rust `image` 9.x 限格式 PNG/JPEG/GIF(首帧)/WebP/BMP；文本/hex 既有；音视频只显示元数据+"用系统程序打开"（走有界临时文件） | 解码器 CVE/解压炸弹像素放大；CPUI 图像 API 需 K-8；动画/大图内存 | 24（图片预览 v1.1，K-1.1-02）+ 8（媒体元数据 v2.0，K-2.0-05 中的 8） | P1 / v1.1（图片预览）；P2 / v2.0（媒体元数据/打开方式） |
| F-03 | Shell 右键菜单 + 文件关联 | 标配且有公开热度：#4 Win11 右键 21 评论 19👍（2024-01 起 open）；WinRAR 7.30/NanaZip/Bandizip 已适配 Win11 菜单；Ziplyn 用 Sparse MSIX+HKCU verbs；macOS Quick Actions；Linux .desktop；[B §2.2][A §体验] | 见 §3.3：Win v0.3 HKCU verbs（经典菜单/"显示更多选项"）；v1.0 签名 Sparse MSIX+IExplorerCommand 顶层菜单；macOS v0.3 `NSServices`/快捷操作 + 关联，v1.0 Finder 扩展顶层菜单（非纯 Rust shim，仅 HP 构建）；Linux .desktop actions；入口只 spawn CLI，不在 Shell 进程内解包 | 命令行注入/引号；COM 注册与卸载残留；macOS 扩展需签名/沙箱；纯 Rust 声明与 shim 的例外（§3.3）；v0.3 在 Win11 只出现在"显示更多选项"、顶层菜单 v1.0 才有——承认这是对 Win11 用户的感知缺口（B ⑥） | 58（v0.3 基础 30：Win 14 + macOS 10 + Linux 6；v1.0 增强 28：Win11 Sparse MSIX+IExplorerCommand 18（K-0.5-05）+ macOS Finder 扩展 10（K-0.5-06）） | P0 / v0.3（基础），v1.0（顶层菜单 GA） |
| F-04 | 包内直接编辑（添加/删除/重命名/替换） | 竞品付费差异点：Bandizip 仅 ZIP/ZIPX（分卷 ZIP 不可编辑，原包留 `.old`，外部编辑经 `%temp%\BNZ.xxx` 回写、多窗口可丢改动）；BetterZip $35 原地编辑 + 外部编辑回写；7-Zip 仓库 "modify archive" 14 条但唯一相关 #202 0 评论 → 公开需求信号弱（[推断]）[B §2.3] | 见 §3.4：读旧包→写同目录临时新包→未改条目 raw-copy→校验→fsync→原子替换；ZIP v1.1（含 edit kill-point 测试）；7z v2.0（SPIKE-EDIT-7Z 后按"重打包或重写"实现）；RAR 只读（隐藏编辑入口，提供"转换为 ZIP/7z"）；不改原包字节 | 半写坏包/断电；加密重新加密；7z 固实块重写；条目名安全（防造毒包）；raw-copy 与 zip fork（06 §2.3）；Windows 文件占用 | 74（ZIP 34 @v1.1；7z 40 @v2.0） | P1 / v1.1（ZIP）；P2 / v2.0（7z） |
| F-05 | 拖出解压（缓存 → 流式无临时文件） | 竞品事实：7-Zip FAQ 拖到 Explorer 经临时目录（实现选择）；WinRAR `Rar$LS*` 操作后立即删除；Bandizip Fast Drag-and-Drop 官方宣称直接解到目标、不经临时目录（不与 MSE/Sandbox 同用）；7-Zip 仓库拖出临时目录仅 3 条 → 需求未量化（[推断]）[B §2.4]；HatchZip 在 Win/Linux 经临时目录（≤1 GiB）、macOS Finder 直写 [A §体验] | 见 §3.5：v0.3 预解压到有界缓存 + `DragOut::files/files_later`（CPUI）；v1.1 Windows 自研 `IDataObject`（CF_HDROP 兼容 + CFSTR_FILEDESCRIPTORW/CFSTR_FILECONTENTS 流式，SPIKE-DRAG-1 先过）；v1.1 macOS `NSFilePromise`；Linux 无标准流式 → 保留缓存（明确降级） | COM STA/重入；流式解码取消/错误；solid 归档随机访问慢；加密条目中途密码；缓存配额；SPIKE-DRAG-1 未过则只保留缓存基线并明示 | 38（缓存 12 @v0.3 + Win 16 + macOS 10 @v1.1；Linux 降级缓存不另计，收尾含 K-1.1-07） | P0 / v0.3（缓存基线）；P1 / v1.1（Win/macOS 流式） |
| F-06 | 智能解压（按包名建夹/避免嵌套/单目录自动提升） | 标配追平：Bandizip Extract Here (Smart) 与 NanaZip Smart Extraction 官方提供；7-Zip 原生未证实；"smart extraction" 2 条（#203 4 评论 2👍、#271 已关闭）[B §2.5] | `tuckvyn-app` 规划层：解压前预演（列表）→目标目录决策：单文件→当前目录；全部内容在单一文件夹→当前目录（或该夹）；否则创建 `<包名>/`；重名用 `(2)` 后缀；冲突时询问合并/重命名；支持"解压到此处/解压到文件夹"两个显式入口；设置可改默认 | 目标名清洗（尾随点/空格/保留名/长度）；与"拖入默认解压当前目录"一致性；误判单目录导致多一层/少一层 | 8 | P0 / v0.3 |
| F-07 | 编码检测（自动识别 + 一键切换 + 记忆） | 标配追平：Bandizip 自动代码页检测（启发式，不保证 100%）+ 手动选择；7-Zip #36 26 评论（仓库讨论最热的特色项之一）；中文 Windows 生成的 ZIP（GBK/CP936）文件名乱码是迁移痛点 [B §2.6]；首轮 H 级证据 | `encoding_rs` + `chardetng`（均纯 Rust）对**条目名字节**做检测；顺序：bit11→合法 UTF-8→检测器置信度阈值→CP437 兜底；7z=UTF-16、RAR Unicode 标志优先；UI 显示当前编码与来源，可逐包切换 GBK/GB18030/Big5/Shift-JIS/CP437 并记住（会话/设置）；不静默替换字节；检测准确率用自建语料验证（AC） | 误判→错误显示；检测耗时（仅名字，毫秒级）；GBK/Shift-JIS 重叠字符；P0 切换/回退必须可用 | 12（v0.2 手动切换 8，K-0.2-04 + v0.3 自动检测 4，K-0.3-02 中的 4） | P0 / v0.2（切换）、v0.3（自动） |
| F-08 | 测试/校验与有限修复 | 测试标配（7-Zip/WinRAR/Bandizip 有"测试"）；修复需求弱（"repair" 命中 1 条且不相关）：WinRAR 7.30 恢复记录/恢复卷/Repair、Bandizip 修复仅 Pro/仅 ZIP 头部损坏（输出 `.repair.zip`、不修数据区）；[B §2.7] | 测试：全条目 CRC/AES 认证/HMAC 校验，逐条报告（错误码、条目名、方法），可导出文本/JSON；v0.3。有限修复（v2.0）：ZIP 中央目录/EOCD 损坏时由本地文件头重建索引，未损坏条目 raw-copy 到新包；7z 恢复记录修复视 `sevenz-rust2` 能力（P2）；**重新压缩/解密损坏数据不做**，RAR 修复不做 | 修复=解析不可信残缺输入，需同样配额/fuzz；加密/损坏数据不可恢复须明示；输出必须新文件 | 26（测试/报告 8 + 修复 18） | P0 / v0.3（测试）；P2 / v2.0（有限修复 ZIP） |
| F-09 | 分卷读取与创建 | 竞品均有分卷读；创建分卷是进阶需求（[推断]，无量化证据）；7-Zip #78/#307 为 `.001` 实现缺陷报告（"split" 5 条）[B §2.8] | 读：ZIP 分卷 v1.1；7z 多卷 v1.1（依 sevenz-rust2 能力与 S-9）；RAR 分卷 v1.1（依 rars S-10）；写：ZIP 分卷 v1.1；7z 分卷写 v1.2 评估（依 sevenz-rust2，若无能力则 P2）；RAR 从不写 | 分卷命名/缺卷检测/卷序校验；分卷 ZIP 的中央目录与偏移；攻击面（跨卷一致性） | 20（读 12 + ZIP 写 8；7z 写另计 8 @v1.2） | P1 / v1.1（读 + ZIP 写）、v1.2（7z 写评估） |
| F-10 | SFX（自解压） | 7-Zip/WinRAR 可创建 SFX；读取 SFX 是日常（[推断]）；SFX 讨论少（#63 0 评论 0👍）[B §2.8] | 读：v2.0 扫描前缀 stub 定位 ZIP/RAR/7z 签名并解压（只读）；写：**不做**；不捆绑 7-Zip SFX stub（LGPL），v2 研究自研 stub 或明确放弃 | 误识别内嵌签名；stub 可执行文件的安全提示（MOTW/SmartScreen）；创建 SFX 的许可与杀毒误报 | 读 8；写 0（研究另列） | P2 / v2.0（只读）；写不做 |
| F-11 | CLI 产品化 | 能力基线：7-Zip/WinRAR/Bandizip/PeaZip/BetterZip 均有 CLI；"command line" 32 条（#10 CLI 回显密码 6👍）；脚本友好（--json/退出码/密码 stdin）是差异化 [B §2.10] | `tuckvyn` CLI 子命令：`list/extract/create/test/info/edit`（edit 需 `--allow-write`/`--yes`）；`--json` 事件流；稳定退出码（0 成功，1 错误，2 用法，3 部分成功，4 取消）；`--password-stdin`（不回显/不进 argv）；复用 tuckvyn-app；v0.1 仅内部 dev CLI，v0.4 beta，v1.0 GA | 退出码/JSON 稳定性契约；密码泄漏（argv/日志）；并发写锁；与 GUI 同引擎一致性 | 18 | P0 / v0.4（beta）、v1.0（GA） |
| F-12 | MCP 服务器 | 低/未验证：无主流压缩工具原生 MCP；"7z mcp" 19 仓库（ZipLark 37★ 头部、桌面+CLI+MCP）、"winrar/bandizip mcp" 0 [B §2.11]；先行者证明可行，不证明有人用（[推断]） | `tuckvyn mcp`（stdio，本地）；只读工具：list/inspect/test/preview；写工具（extract/edit）显式开启 + 逐次确认/allowlist；输出大小限制；不监听网络端口；无遥测；v2.0 先只读后写 | 提示注入/越权写；路径 allowlist；大输出；工具描述与模型误用；安全默认；需求未验证 | 26（只读 14 + 写 12） | P2 / v2.0（只读+写工具；先只读） |
| F-13 | 深色主题 / 高 DPI / 无障碍 | 桌面基本盘：深色 7-Zip 仓库 8 条、头部 #54 13 评论 17👍 / #205 18/10👍 / #2 11👍 / #73 8👍 / #134 5👍，WinRAR 7.30 Dark/跟随系统、NanaZip/PeaZip 有主题；高 DPI 属基线（#31 4K 菜单 1 评论 0👍）[B §2.9]；CPUI 0.4.3 含主题与 AccessKit | CPUI 主题跟随系统（浅/深/高对比）；DPI 125/150/200% 实测；键盘全流程；NVDA/VoiceOver/Orca（K-6）；v0.3 主题+DPI 打磨，v0.5 无障碍专项 | CPUI 主题/无障碍 API 成熟度（S-2/S-6，退路 T5） | 18（v0.3 深色/高DPI/无障碍首测 10，K-0.3-05 中的 10 + v0.5 无障碍专项 8，K-0.5-01 中的 8；zh/en 文案 4 h 在 K-0.5-01，属非功能项） | P0 / v0.3、v0.5 |
| F-14 | 便携版（Windows zip）+ 设置迁移 | 低成本差异化（[推断]）："portable" 12 条（#173 4👍、#91 1 评论）；7-Zip 官方提供 `.7z` 便携包、PeaZip natively portable [B §2.9] | Windows 便携 zip（v1.1）；设置/密码本按"便携模式=设置随 exe 目录，禁用 OS keychain 改用便携库（默认关）"；导入/导出设置为 JSON（无密码） | 便携目录写权限；设置迁移冲突；密码库安全 | 8 | P1 / v1.1 |
| F-15 | 密码本 / 密码管理与 MOTW | 密码本：首轮证据（Ziplyn 有密码本；7-Zip 无；[推断]，B r2 未评估）；MOTW 为 Windows 通用安全机制 | OS keychain（Windows Credential Manager/macOS Keychain/Linux Secret Service via keyring crate——纯 Rust 绑定，若 Linux 无 Secret Service 则降级为不持久化）；默认关闭；MOTW 透传（Windows Zone.Identifier 读/写） | keyring 依赖的平台库；密码泄漏（日志/内存清零/核心转储）；MOTW 在解压时按需移除并提示 | 14（密码本 10 @v1.1，含 keyring 边界；MOTW 4 @v0.3） | P0 / v0.3（MOTW）；P1 / v1.1（密码本） |
| F-16 | 哈希清单/校验 | 需求信号弱（[推断]）：7-Zip 24.09 起哈希算法覆盖（SHA-512/384/SHA3-256/MD5、XXH64/BLAKE2sp、.sha256 文件）；#282 粘贴期望值比对 0 评论 0👍 [B §2.12] | 测试面板内 SHA-256/CRC-32 清单（可复制/导出）+ 粘贴期望值比对；单文件哈希工具入口 | 大文件耗时（后台任务、可取消）；哈希与解压并行 | 6 | P1 / v1.1 |
| F-17 | 批量增强（队列/并发/重试） | 多包批处理（首轮 P1；[推断]，B r2 未评估） | 队列与 worker 池既有；批量压缩/解压、失败重试、每任务并发上限；v0.3 | 与并行解压（06）争抢 CPU；同目录互斥 | 0 另计（队列/任务模型/重试已含 K-0.1-09 26 h） | P0 / v0.3 |
| F-18 | **低磁盘原地解压（HatchZip 式）** | HatchZip 4.3k star、官网/中文社区传播、"解压 200G 游戏不需 400G"；一线痛点真实但属高风险高级功能；[A 全文 §8；B r2 未覆盖 in-place，按 A 证据] | 见 §3.6：**v1.0 不做**；v1/v1.x 先做 **O6 空间预算预检**（v0.2）；v1.1 仅实验性 PoC（独立 feature `lowspace-poc`、默认构建不含、显式确认）：ZIP(stored/deflate 单文件)+未压缩 TAR，独立 `tuckvyn-inplace` 模块与 `ExtractMode::LowDiskInPlace`；v1.2 仅 7z 评估 spike；**GA 门槛在 v2.0**（G1–G12 + A1–A12 全过）；RAR 不提供；submit 顺序 write→fsync→读回→rename→目录 fsync→journal→fsync→truncate；journal 在用户私有 profile、OS 身份绑定、不信任归档旁 sidecar | **原包被逐步截断，不可回退**；崩溃恢复；solid 块/整包空间；FAT/exFAT/云同步/杀软；"看起来完成实则丢数据"；用户教育 | 72（v1.1 PoC 48 + v1.2 评估 24；GA 硬化计入 v2.0） | P1 / v1.1（实验 PoC）、v1.2（7z 仅评估）、v2.0（GA 门槛） |
| F-19 | 重复文件/解压后清理/压缩包内搜索/差异 | 小众；Ziplyn 有 grep/diff（首轮分析；[推断]；B r2 未评估） | 不进入 v1.0；v2.0 研究（包内搜索基于已解码流限额；差异=两包条目/哈希对比） | 需求弱、易膨胀；搜索性能与安全 | 0（未估） | P2 / v2.x 研究 |
| F-20 | 自动更新 | 分发便利；安全更新通道 | v2.0 前不做（下载页/通知即可）；若做：HTTPS+签名清单，无遥测 | 更新通道=攻击面；签名密钥管理 | 0 | P2 / v2.x |
| F-21 | 更多单流格式（.br 等） | Brotli 单流 `.br` 少量需求；已在 06 编解码表内 | `.br` 仅当 PR/HP provider 都具备时开放（Brotli 实现已有）；版本随 06 判定 | 格式认知度低 | 0（研究项，不计入 v1.0 预算） | P2 / v1.x 视 06 |

**v1.0 总工时 697 h**（rev3；v0.1–v1.0 全部 WBS：核心/双模式/平台/安全/打包/测试 + K-0.1-15（3 h）、K-0.2-09（14 h）、K-0.5-05（18 h）、K-0.5-06（10 h）；逐任务见 08 §2.1–§2.6 与 §2.8；此处不重复加总，F↔K 对账见 §2.2）。

### 2.1 明确不做 / 降级的（v1.0 口径）

| 项 | 结论 | 理由 |
|---|---|---|
| RAR 创建 | 不做（全阶段） | UnRAR 许可禁止做 RAR 兼容压缩器；专利/实现成本；首轮口径保留 |
| ZIPX 写入、专有 WinZip 方法 | 不做 | 需求低、格式复杂 |
| 密码恢复/破解 | 不做 | 安全定位与法律风险 |
| 真正的损坏数据恢复（加密/压缩流内） | 不做 | 数学上不可恢复；只做有限的结构修复（F-08） |
| Low-disk in-place 作为默认解压 | 不做 | 见 §3.6 取舍：默认路径必须保证原包不被破坏 |
| 拖出无临时文件（Linux） | 不做（降级为缓存） | Linux 无标准虚拟文件拖放协议；xdg-desktop-portal 无对应能力 |
| SFX 创建 | v1.x 不做；P2 研究 | 不捆绑 LGPL 的 7-Zip SFX stub；自研成本/误报 |
| AI 聊天式操作、云同步、移动端 | 不做 | 与定位无关 |
| 自研视频/音频解码播放 | 不做 | 编解码器许可/攻击面/体积；媒体仅预览元数据与图片 |
| 包内编辑 RAR / 分卷加密包编辑 | 不做 | RAR 只读；分卷在 v1.x 仅支持"读取/解压"，编辑需整卷重建，留待 P2 |

### 2.2 F↔K 工时对账（rev3，按 reviewer-r2 D-R2-07）

> 口径：F 表只列「功能相关」的 AI 活跃工时；08 的 WBS 还含基础设施（workspace/CI、打包、发布、目录/文档、QA 缓冲、安全/平台底座），因此 **ΣF ≠ 697 h**。对账不要求逐项相等，但每个 F 的 h 必须能指到具体 K 行，且同一 K 行不重复计入两个 F。

| F | 07 h | 对应 08 任务（h） | 对账说明 |
|---|---|---|---|
| F-01 核心归档操作 | 不单列 | K-0.1-01..15 + K-0.2-01..09（v0.1–v0.2 全部 429 h，含双模式/基建/打包/QA/Spike） | 基建与核心功能在 v0.1–v0.2 不可切分，故不单列 F-01；核心容量/回归计入 K-0.1-14、K-0.2-07/08 |
| F-02 图片/媒体预览 | 24 + 8 | K-1.1-02（24）；K-2.0-05 中的媒体元数据 8 | K-2.0-05（16）= SFX 读 8 + 媒体元数据 8 |
| F-03 Shell/关联 | 58 | K-0.3-01（30：Win 14 + macOS 10 + Linux 6）；K-0.5-05（18）；K-0.5-06（10） | v0.3 基础 30 + v1.0 增强 28（WBS 行在 v0.5 RC 阶段完成，随 v1.0 GA 交付） |
| F-04 包内编辑 | 34 + 40 | K-1.1-03（34，ZIP）；K-2.0-02（40，7z；含 SPIKE-EDIT-7Z 结论后的硬化） | §3.4 正文与 F 表一致：7z 40 h；SPIKE-EDIT-7Z 6 h 单列 K-0.2-09 |
| F-05 拖出解压 | 38 | K-0.3-03（12，缓存）；K-1.1-04（26：Win 16 + macOS 10） | Linux 不投入流式（降级缓存），不另计；收尾并入 K-1.1-07（12 h 壳层兼容/beta 修复） |
| F-06 智能解压 | 8 | K-0.3-02 中的 8 | K-0.3-02（12）= F-06 8 + F-07 自动检测 4 |
| F-07 编码检测 | 12 | K-0.2-04（8，手动/来源/记忆）；K-0.3-02 中的 4（自动检测） | 合计 12 |
| F-08 测试/有限修复 | 26 | K-0.3-04（8，测试报告）；K-2.0-03（18，有限修复 ZIP） | — |
| F-09 分卷 | 20 + 8 | K-1.1-05（20：读 12 + ZIP 写 8）；K-1.2-03（8：7z 分卷写评估/SFX 研究） | 7z 分卷写仅评估，不承诺实现 |
| F-10 SFX 读 | 8 | K-2.0-05 中的 8 | 与媒体元数据合并 16 h |
| F-11 CLI | 18 | K-0.4-02（18，产品 CLI） | 内部 dev CLI 在 K-0.1-10（14，与 testkit 合并），不计入产品 CLI |
| F-12 MCP | 26 | K-2.0-04（26：只读 14 + 写 12） | — |
| F-13 深色/高DPI/无障碍 | 18 | K-0.3-05 中的 10（深色/高 DPI 打磨 + 无障碍首测）；K-0.5-01 中的 8（无障碍专项） | K-0.3-05（14）= F-13 10 + F-15 MOTW 4；K-0.5-01（12）= F-13 8 + zh/en 文案定稿 4（非功能项） |
| F-14 便携版 | 8 | K-1.1-06 中的 8 | K-1.1-06（24）= 便携 8 + 哈希 6 + 密码本 10 |
| F-15 密码本/MOTW | 14 | K-0.3-05 中的 4（MOTW）；K-1.1-06 中的 10（密码本，含 keyring 边界） | 旧 18 h 拆分后无重复计数 |
| F-16 哈希清单 | 6 | K-1.1-06 中的 6 | — |
| F-17 批量增强 | 0 另计 | K-0.1-09（26，任务模型/队列/取消/重试基础） | 批量/重试在任务模型内实现，不单列工时 |
| F-18 低磁盘原地解压 | 72 | K-1.1-01（48，PoC）；K-1.2-01（24，7z 评估 spike）；GA 硬化含 K-2.0-01（条件 50 h 的一部分） | v2.0 GA 仅在 G1–G12 + A1–A12 全过时触发 |
| F-19/F-20 | 0 | — | 研究项，不计入预算 |
| F-21 .br | 0 | — | 研究项，视 06 实现与需求，不计入 v1.0 预算 |

**合计校验**：08 §2.8 模块族合计 697 h；上表各 K 行（含 v1.0 期间完成的 K-0.1-15、K-0.2-09、K-0.5-05/06）之和 + 非功能/基建行（workspace/CI、打包、发布文档、QA 缓冲、安全/平台底座等）构成 697 h。F 表不重复加总，排期以 08 为准。

## 3. 重点功能的实现路径与门槛

### 3.1 图片/媒体预览（F-02）

> 证据补注（B §2.1）：Bandizip 图像预览仅 Pro/企业版；仅图片（JPG/BMP/GIF/PNG/PSD/TIFF/WEBP），不支持固实 7z/RAR；文本预览免费。7-Zip 仓库 preview 仅 3 条（#195 4 评论 0👍）→ 公开需求弱；本条为 P1 差异化（v1.1 图片预览 / v2.0 媒体元数据）。

- **范围（rev2 版本归属）**：**文本/hex 查看器随核心（P0，v0.3 起交付，随 CLI 的 `preview`/列表可用）**；**图片预览（PNG/JPEG/GIF 首帧/WebP/BMP；TIFF 视 `image` 特性与内存预算，可 v1.1 再加）为 P1 / v1.1**；音视频仅元数据（容器/时长/编码名）+ "用系统默认程序打开"（先解压到有界预览缓存，退出清理；明确告知发生了临时文件）为 P2 / v2.0。
- **数据流**：`Preview{entry}` 低优先级任务 → 取条目流（密码条目先解锁）→ 有界读取（默认上限：文本 1 MiB、hex 64 KiB、图片解码后 ≤64 MP 且 ≤256 MiB RGBA；超限给出"过大，不预览"而非截断显示）→ 文本：编码解码为字符串（不执行任何标记）；图片：解码为 RGBA → 事件回传 → CPUI 纹理显示（K-8：CPUI 0.4.3 图片/纹理渲染路径、DPI 缩放、超大图降采样）。
- **固实包图片预览的预算（DB-R2-04）**：7z solid / RAR solid 内的条目无法独立跳转，预览目标图片必须从固实块头解码到该条目（整块数据经过解码器）。预算：单次预览解码读取 ≤256 MiB 解压后数据或估算耗时 ≤3 s（参考机，先到为准）；估算 = 块压缩后剩余字节 ÷ 该算法参考吞吐（S-COD 实测值）。超预算或块无法定位时**不预览**，UI 显示「固实块过大/未定位，不预览」+ 体积估算，**不允许整块落盘**；流式解码在 worker 执行、可取消、受字节/像素/内存三重限额。Bandizip 对固实 7z/RAR 同样不支持图片预览；文本/hex 查看器受同一固实块预算约束。
- **安全**：图片解码器是攻击面——`image` crate 钉版本、仅启用上述格式、设置像素/内存上限、fuzz（`image` 为纯 Rust，但不等于无 bug）；**不预览 SVG**（脚本/XXE/外部引用）、不渲染 HTML、不执行宏；预览解码全部在 worker，不阻塞 UI；不写盘（除"用系统程序打开"的显式缓存路径）。
- **验收**：AC-F-Preview-1（v1.1 图片）：上列格式各 3 个样本（含 1 个损坏/截断/超大像素）正确预览或给出明确"不可预览"；100k 条目列表中选中大图时 UI 帧不掉；预览任务可取消；恶意语料（解压炸弹式 PNG）被限额拦截且不 OOM。AC-F-Preview-0（v0.3 文本/hex）：编码探测、限额、超大不截断、不执行内容。
- **工作量**：24 h（v1.1 图片预览 + 文本/hex 查看器打磨；v0.3 文本/hex 基础随核心）+ 8 h（v2.0 媒体元数据/打开方式，K-2.0-05 中的 8）。

### 3.2 智能解压（F-06）与编码检测（F-07）

- **智能解压规则**（确定性、可关闭）：
  1. `智能解压`（默认右键/工具栏动作）：列出条目 → 若所有文件都在同一个顶层目录 `X/` 下（且无同级文件/散条目）→ 目标是当前目录（不创建 `X/` 的重复一层）；否则目标 = `<当前目录>/<包名去扩展名>/`。
  2. 显式"解压到 <包名>/"总是创建文件夹；"解压到此处"总是平铺当前目录（不再二次判定）。
  3. 目标名清洗：去掉尾随点/空格、Windows 保留名/非法字符、限制 255 字节/段；与 `tuckvyn-security` 现有 `sanitize_names` 同源。
  4. 目标已存在：询问（合并/重命名/取消），不静默覆盖；与既有冲突模型一致。
- **编码检测规则**：bit 11 UTF-8 → 若全部名字节合法 UTF-8 则 UTF-8 → `chardetng` 对拼接的名字字节流检测，置信度 ≥ 中阈值（如 0.75，V-ENC-1 校准）才采用，否则 CP437 → UI 显示 `编码: <name>（自动/标志/默认/手动）` 与"切换编码"；切换即时重绘，不改文件字节；切换结果按包路径+大小+mtime 记入会话缓存；7z 用 UTF-16LE；RAR 先 Unicode 标志再 OEM（由 crate 给出）。
- **验收**：AC-F-Smart-1：4 类样本（单顶层目录 ZIP、散条目 ZIP、嵌套单目录、GBK 无标志 ZIP）目标目录符合规则；AC-F-Enc-1：GBK/GB18030/Big5/CP437/Shift-JIS/UTF-8 语料自动检测准确率 ≥95%（在 05 §4.2 编码语料上；误判必须可一键纠正且字节还原 100%）；不静默替换。

### 3.3 Shell 右键菜单与文件关联（F-03）

> 证据补注（B §2.2）：#4 Windows 11 右键 21 评论 19👍（2024-01 起 open）；WinRAR 7.30/NanaZip/Bandizip 已适配 Win11 菜单。**感知缺口声明**：v0.3 的 Win11 用户只在'显示更多选项'里看到 Tuckvyn（经典 verbs），顶层 IExplorerCommand 菜单要到 v1.0（需签名 Sparse MSIX）；这是对 Win11 最高声量 Shell 议题的已知体验差距，发布说明须如实写明，不宣称 v0.3 已追平 Win11 现代菜单。

**共同原则**：Shell 集成**只做入口**——右键动作 = 启动 `tuckvyn.exe`（HP 或 PR 安装的同一入口）并传入模式参数与单引号/双引号安全的路径列表；不在 Explorer/Finder 进程内解析归档、不常驻后台、不加载解压库。所有路径以 argv 数组传递，禁止拼 shell 字符串。

| 平台 | v0.3（基础） | v1.0（GA 增强） | 安全/合规 |
|---|---|---|---|
| **Windows** | 安装器（用户级）写 `HKCU\Software\Classes\*\shell\Tuckvyn`、`Directory\shell\Tuckvyn`、`Directory\Background\shell\Tuckvyn`、`SystemFileAssociations\.zip` 等：`解压到此处`、`解压到 <name>\`（智能）、`用 Tuckvyn 打开`、`压缩为 ZIP/7z…`（多选时聚合）。Win11 显示在"显示更多选项"；文件关联 `.zip/.7z/.rar/.tar/.gz/.xz/.bz2/.zst` 以用户级 `OpenWithProgids` 注册，不劫持默认程序（用户手动选择）。升级/卸载清理注册表键。 | 签名 **Sparse MSIX** + `IExplorerCommand`（COM 在 Rust 中用 `windows` crate 实现，注册到 MSIX 的 `desktop4:FileExplorerContextMenus`）进入 Win11 顶层菜单；多选命令（`IEnumExplorerCommand` / `IExplorerCommand::GetState`），图标；不要求管理员；需代码签名证书（S-13）。 | 命令注入（含 `&`/`"`/空格/UNC 路径必须走 argv 转义规则，测试矩阵含 `a&b`, `x"y`, 中文/emoji/超长路径）；MSIX 签名/证书；卸载残留键；不写 HKLM（无提权）。 |
| **macOS** | `Info.plist` 注册文档类型（`CFBundleDocumentTypes`：zip/7z/rar/tar/gz/xz/bz2/zst）与 `NSServices`（服务菜单"用 Tuckvyn 解压/打开"），`NSRequiredContext` 限文件 URL；Finder 右键可经"快速操作/服务"使用；不需要原生代码（Info.plist 为数据）。 | 签名 Finder 扩展（App Extension，Swift/ObjC 小 shim，仅标准版/HP 构建）提供顶层右键"快速操作"；纯 Rust 构建保留 Services 路径（无顶层菜单）；`NSFilePromise` 拖出见 §3.5。 | App Sandbox/公证；扩展只调 NSWorkspace open URLs 启动主程序；不注入 Finder。 |
| **Linux** | 安装 `.desktop` + 图标 + MIME 关联（`mimeapps.list` 用户级，xdg-mime 等价写入），`Actions` 提供"解压到此处/打开"；文件管理器支持度：Nautilus/Dolphin 对 actions 显示有限；提供 `tuckvyn --install-actions` 与卸载脚本（用户级 `~/.local/share`）。 | 与各文件管理器插件（Nautilus Python 插件/Dolphin servicemenu）的兼容评估；默认只做 .desktop，不内置插件。 | 不依赖 root；尊重 XDG 目录；不要 `Exec=` 未引用变量注入（.desktop 字段码转义）。 |

- **纯 Rust 声明**：Windows COM（`windows` crate）与 Linux `.desktop` 不需要非 Rust 代码；macOS 顶层 Finder 扩展若采用 Swift/ObjC shim 则仅 HP 构建提供，`Tuckvyn-rust` 构建保留 Services 级集成——这一例外在 06 §1/§7.3 白名单与"关于"页如实写明；若不接受 shim，则 macOS 顶层菜单对所有构建都不做（备选）。
- **验收**：AC-F-Shell-1（Windows）：干净 VM 安装后，对 1 个/多个/含空格与 `&` 的文件路径、目录、UNC 路径，右键三个动作均正确启动并完成；卸载后相关键无残留；AC-F-Shell-2（macOS）：文档关联与 Services 工作，Quick Actions 在 Finder 可见（若启用扩展）；AC-F-Shell-3（Linux）：`.desktop` 安装后 xdg-open 与 actions 工作，XDG 目录无 root 写入。

### 3.4 包内直接编辑（F-04）—— 原子性与格式约束

**目标交互**：在归档窗口内直接"新建文件夹/添加文件/替换所选/删除所选/重命名所选/修改后保存"。不是对原包就地字节修改，**永远是"读旧包 → 写同目录临时新包 → 校验 → fsync → 原子 rename 覆盖旧包 → fsync 目录"**。

> **写回安全性对比（DB-R2-08）**：Bandizip 编辑 ZIP/ZIPX 时原包留 `.old`、外部编辑经 `%temp%` 回写、多窗口可丢改动；我们采用同目录临时新包 + 校验 + fsync + 原子 replace，**不改原包、不自动删除旧版**（不留 `.old`）——这是**更安全的编辑写回，写回安全性强于 Bandizip**；但**不称「编辑能力追平」**（Bandizip 编辑范围仅 ZIP/ZIPX；7z 编辑是我们的 v2.0 差异项）。

- **格式能力**：
  - **ZIP（STORE、DEFLATE、BZIP2、LZMA/XZ、ZSTD（HP 写/PR 读）、AES-256/ZipCrypto 读）**：v1.1 开放 add/replace/delete/rename/mkdir；未改条目 **raw-copy 压缩字节**（保持原方法/原加密/原 CRC），新条目用默认方法（可在编辑对话框选方法）；ZIP64 保持；**ZipCrypto 加密包编辑**：不支持保持原算法——提示"需另存为新 ZIP（AES-256）或取消"，不做算法转换的透明写回；AES-256 包编辑需密码，未改条目 raw-copy 密文+认证码，新条目用 AES-256 加密（同密码）；分卷 ZIP 不允许编辑（提示"分卷包请解压后重新创建"）。
  - **7z（单卷）**：v2.0 起 add/delete/rename（替换=删除+添加）；非固实包逐条目重建，固实包整块重写（提示耗时/空间）；AES-256 加密包需密码并保持加密头策略；恢复记录（若源有）重写后**不保留**，编辑确认框明示"恢复记录将丢失"；7z 多卷不编辑。`sevenz-rust2` 对"修改现有 7z"的支持需 SPIKE-EDIT-7Z 结论；若不支持，按"解包到临时目录→重打包→原子替换"实现（语义相同，成本更高，条目压缩方法可能从 LZMA2 变默认）。
  - **RAR/TAR/GBK 等**：RAR 只读（隐藏编辑入口，提供"转换为 ZIP/7z"）；**TAR 不支持条目级编辑**（流式格式；原「可选，P1」作废），只提供"转换为 ZIP/7z"；未知/不支持的压缩方法：只能 raw-copy 未改条目、不可新增同方法条目时用默认方法，若容器不支持则拒绝并解释。
- **原子性与失败语义（硬要求）**：
  1. 临时文件必须与旧包**同目录同卷**：`.<name>.tuckvyn-edit-<task>.tmp`；写完 `flush + fsync(file)`；校验（重新打开新包：结构解析 + 所有条目 CRC/认证校验——未改 raw-copy 条目可只校验元数据，改/新条目全量校验；默认"快速校验"，可选"完整校验"）。
  2. 替换：POSIX `rename`（同卷原子）；Windows `ReplaceFileW`/`MoveFileExW(MOVEFILE_REPLACE_EXISTING)`（旧文件被占用时失败 → 保留旧包与临时包，报告"文件被占用，编辑未生效"）；替换后 `fsync(dir)`（POSIX）。
  3. 任何失败（读错/空间不足/取消/崩溃）→ 旧包保持完整；临时包保留供诊断或清理（启动时清扫 `.tuckvyn-edit-*`，仅清理超过 24h 或可证明属于本机任务的）。**不存在"部分条目已改、部分未改"的可见状态**：要么旧包，要么新包。
  4. 并发：编辑任务与解压/预览/另一编辑对同一路径互斥（进程内 per-archive 锁 + 跨进程锁文件，沿用 02 §3/S-7）；编辑期间旧包只读打开，不锁定独占（Windows 允许读共享；替换时才需关闭句柄——**编辑完成前关闭旧包句柄**再 rename）。
  5. 空间预检：目标卷可用空间 ≥ 新包估值 ×1.1 + 安全余量（否则拒绝，不进入写）。
  6. **安全命名**：新增/重命名条目必须通过与解压相同的名字冻结规则（不创建路径穿越、绝对路径、ADS、Windows 设备名、尾随点/空格、非法字符、超长；大小写冲突/重名拒绝），防止把攻击性名字写进别人的归档。目录条目与同名文件冲突拒绝。
  7. 加密：编辑需密码；密码只经 `Zeroizing` 传递；写回时旧条目密文 raw-copy，新条目用同密码 AES-256；错误密码在开始重写前检测（读首条目认证），避免白写临时包。
- **安全/一致性风险**：raw-copy 时保留未知 extra field/注释——需白名单/透传策略（保留而非解析）；中央目录与本地头不一致的恶意旧包（enforce_header_consistency 读取时已拦截，编辑入口同策略）；大包重写的磁盘/时间成本（进度/取消语义：取消=丢弃临时包旧包不变）；7z 固实重写中断（同上，旧包不变）。
- **验收**：AC-F-Edit-1：ZIP 添加/替换/删除/重命名各 10 轮后 7-Zip 26.06 与 Bandizip 8.03 打开并校验 100%；未改条目压缩字节逐字节未变（raw-copy 检查）；AC-F-Edit-2：在写临时包/校验/rename 三个阶段各注入 kill -9 与断电模拟（FailInject）→ 旧包可打开且内容完整，或（仅 rename 后）新包完整，无中间态；AC-F-Edit-3：加密 ZIP 编辑后原密码可解、错误密码拒绝；AC-F-Edit-4：拒绝不合法名字/重名/大小写冲突；AC-F-Edit-5：同名文件被其他进程占用时编辑失败且旧包不变；AC-F-Edit-6：7z 同套（v2.0）；AC-F-Edit-7：编辑期间对同一包发起解压/编辑被互斥拒绝或排队，无交叉写。
- **工作量**：ZIP 34 h（v1.1，K-1.1-03）+ 7z 40 h（v2.0，K-2.0-02；另有 SPIKE-EDIT-7Z 6 h 在 v0.2，K-0.2-09）。

### 3.5 拖出解压：临时文件与'无临时文件'的可行性（F-05）

> 证据补注（B §2.4）：7-Zip FAQ 明说拖到资源管理器会先解到临时目录（是 7-Zip 的实现选择，不是平台必然）；WinRAR 的 Rar* 临时文件操作结束后立即删除；Bandizip Fast Drag-and-Drop 官方宣称直接解到目标、不经临时目录，限制为不与 Microsoft Defender SmartScreen/Windows Sandbox 同用。用户不满的量级未量化（7-Zip 仓库拖出临时目录仅 3 条）→ 仅作 P1 体验差异化，先过 SPIKE-DRAG-1。

**现状与 CPUI 差距**：CPUI 0.4.3 的 `DragOut::files(count, files_provider)` / `files_later(count, prepare)` 只向系统提供**文件系统路径**（`CF_HDROP`/`text/uri-list`/`NSFilePromise` 的路径变体）；`prepare` 在窗口线程同步执行（02 §4.3.5）。因此 v0.3 唯一安全做法是**预解压到有界缓存目录**再拖出。

| 平台 | 系统机制 | 可行性 | 我们的路径 | 降级 |
|---|---|---|---|---|
| **Windows** | OLE `IDataObject`：`CFSTR_FILEDESCRIPTORW`（文件清单/名字/大小）+ `CFSTR_FILECONTENTS`（按条目返回 `IStream`，Explorer 拉取时我们解压该条目并流式写入 Explorer 的缓冲区）→ Explorer 自行写到目标目录，**无需中间文件** | 可行，成熟机制（WinRAR/7-Zip 类软件用虚拟文件；部分目标程序如某些 IDE 只接受 `CF_HDROP` → 需同时提供 `CF_HDROP` 仅对缓存路径场景；纯虚拟文件在 Explorer/桌面复制场景工作） | v1.1：**所有权归 `tuckvyn-platform-win`**（`virtual_drag` 模块），Rust 用 `windows` crate 定义 `IDataObject`/`IEnumFORMATETC`/`IStream`（COM STA，对象在 UI 线程；`GetData` 立即返回流对象，`IStream::Read` 在工作线程解码，错误经 `IStream` 返回；取消=Explorer 丢弃流→任务取消）。**`tuckvyn-desktop` 仅负责触发/进度/取消 UI 事件，不承载拖放源**；若 SPIKE-DRAG-1 判定上游 CPUI 提供 `DragOut::virtual_files` 更优，须在 03/07/08 三处同步改口径后再实施（默认所有权 = `tuckvyn-platform`）。 | 任何失败（加密未解锁、solid 随机访问慢、超时、目标程序只认 `CF_HDROP`）→ 回退到 v0.3 缓存路径拖出并提示 |
| **macOS** | `NSFilePromiseProvider`/`NSFilePromiseWriteDataCompletionHandler`（AppKit）；Finder 等目标请求时写数据到目标 URL；`objc2` 可定义 Objective-C 类（纯 Rust FFI 到 AppKit），或小 Swift shim（仅 HP） | 可行；`NSFilePromise` 需目标应用支持（Finder/预览/多数 Cocoa 应用）；**App Store 沙箱外**分发无需沙箱；使用 `NSFilePromise` 的拖出在 Finder 中不产生临时文件 | v1.1（SPIKE-DRAG-1 在 v0.2 出结论后实现；不早于 v1.0 发布）：`tuckvyn-platform-macos` 的 `FilePromiseSource`，`objc2`/`objc2-app-kit`；若判定 objc2 定义类不可行 → Swift shim（HP 构建；PR 构建保留缓存路径并如实说明）。 | 目标不接受 promise → 缓存路径拖出 |
| **Linux** | X11 `Xdnd`/Wayland `data_device` 只传 MIME 数据；文件管理器接受 `text/uri-list`（必须本地路径）；无 `NSFilePromise`/虚拟文件对应物；GVfs 无公开流式写入拖放 API | **不可行（标准协议内）** | 不投入；保留缓存路径拖出（有界缓存 + 清理）并标注"Linux 拖出会使用临时缓存" | 唯一路径 |

**流式拖出的语义与风险**：
- 名字：从归档条目名清洗为**单段文件名**（去路径分隔符/保留名/尾随点空格；重名自动 `name (2).ext`）；目录拖出 = 递归展开为多个项（嵌套结构由 `FILE_ATTRIBUTE_DIRECTORY`/目录条目表达）。
- 安全：目标路径由 OS/用户决定，我们只流式提供内容；保持配额上限（单条目/总字节）、取消即停、解码错误必须让目标收到失败（不能静默截断成"成功复制"）；不得在 `Read` 中 panic；C 后端在 HP 模式仍受同样权限约束。
- 性能/一致性：ZIP 非固实条目可独立流式解码（快）；7z 固实块/多条目拖出时每个条目都可能需从头解码 → 策略：仅当条目为非固实/可随机访问或一次拖出全部条目时启用流式，否则回退缓存；加密归档：拖出前要求解锁（密码对话框在拖放开始前），不在拖放中途弹密码框（Explorer 的拖放会话中无法安全交互）；MOTW 不随虚拟流传播（目标文件不带 Zone.Identifier）——文档化。
- **验收**：AC-F-Drag-1（v0.3 缓存）：三平台拖出到 Explorer/Finder/Nautilus 得到内容一致文件；缓存配额与清理生效；AC-F-Drag-2（v1.1 Win 流式）：拖出 1 个/3 个/50 个文件到资源管理器，目标目录最终文件内容 CRC 一致，**缓存目录为空且无新增临时文件**（进程监视 + 快照）；拖出期间取消（按 Esc/删除）→ 无残留半文件或目标显示错误；拖出 1 GiB 单文件 RSS 峰值 ≤ 预算；AC-F-Drag-3（v1.1 macOS）：Finder 同套；目标应用不支持 promise 时回退缓存且提示；AC-F-Drag-4：Linux 走缓存，UI 明示。

### 3.6 HatchZip 式低磁盘原地解压：取舍（F-18）

**HatchZip 机制（analyst-a-r2 核实，2026-12-31，[A：hatchzip-analysis.md §3/§4.2/§8]）**：从归档尾部按 "unit" 逆序解压（ZIP=1 条目，7z=1 固实块，tar=1 条目）；尾部索引在任何截断前先存到 tail；进度写 journal（JSON：format/parts/tail_start/tail_crc/output/committed_len/resume/done/keep…，版本 3→20，旧版拒读新版）；输出先写 part → flush → 回读逐字节/CRC 校验 → rename → 原子 journal claim（tmp→fsync→rename→fsync 目录）→ 才 `truncate` 归档到批起点；**不变量「journal 永不先于文件持久化声明；归档永不先于 journal 持久化被截断」**。磁盘峰值 ≈ 输出 + 最大不可分 unit（ZIP/tar=单文件，7z=最大固实块）+ 余量，**不是严格"只需解压后大小"**；作者自测空间记账多次短 3.2 KB–38 MB；宽裕盘性能通常慢于最快系统工具（1.5–3×，作者自报）。sidecar 在归档旁、靠用户 profile 绑定防伪造；约 2 个月 9 条已发布安全公告（4 High）中 6 条与 in-place/sidecar/链接/截断/折叠名有关（含不可信 resume sidecar 任意截断/删除、part 名处链接写出、链接条目逃逸、进度文件覆盖输出），说明这是结构性风险点。许可 MIT OR Apache-2.0；RAR 解码用 UnRAR 仅在 feature；版本 0.2.1（2026-12-30）；4.3k star。

**取舍（我们的决定，按 analyst-a-r2 §8.1–§8.5 修订）**：
1. **不把 in-place 作为默认解压**。默认路径永远是「暂存根 `.tuckvyn-partial-*` + 逐条校验 + 原子提交」（02 §4.3.2）；in-place 会逐步截断用户唯一的原始归档，任何崩溃/断电/杀软拦截/取消都可能留下"必须完成解压才能恢复"的状态；普通解压失败必须保证原包不变（AC-S-06）。**不复制 HatchZip 的默认消耗归档行为**。
2. **版本闸门（采纳 A §8.1/§9.2）**：**v1.0（P0）不做**；v1/v1.x 先交付低风险替代 **O6「解压前空间预算预检」**（v0.2 起：列出标准解压所需 X = 归档 + 输出 + 余量、可用 Y、差多少与三条建议——换目标盘 / 清理 / 先备份再删源归档后解压；不足时绝不开始；按 FS 分配单元保守过报）。**v1.1 仅为实验性 PoC**：独立构建 feature `lowspace-poc`（默认构建不含、入口隐藏）、设置显式打开 + 二次确认 + `check` 预演；仅支持 **ZIP（stored/deflate 单文件，未加密）与未压缩 TAR**；**不是 GA 承诺**。**正式 GA 最早 v2.0**，前提是 G1–G12 与 A1–A12 全部通过、S-14 安全评审/对抗测试签字、不削弱 v1 验收；未达标则**永久不做**（差异化靠 O6/O7/O9 + B 的功能调研）。v1.2 对 7z 单固实块/非固实 block 的任何工作都只是评估 spike，不构成实现/GA 承诺；RAR、压缩 tar 流式、分卷、加密头、SFX 前缀首版**一律不做**。
3. **独立引擎、独立不变量、独立 UI**：新增 `tuckvyn-inplace` 模块（独立计划器/提交协议/恢复语义/威胁模型），**不复用、不改写**普通解压的暂存根路径与「提交前失败全删、提交阶段逐条报告」语义；普通解压代码不为它加分支（仅 `ExtractMode::LowDiskInPlace` 枚举与调度，feature 关闭时不可达）；独立临时名 `.tuckvyn-inplace-<id>.part`、独立 journal（写**用户私有 profile 目录**，非归档旁 sidecar）、独立文案「低磁盘解压（实验，会逐步消耗归档）」。
4. **提交协议（G5，必须按序；采纳 A §8.3 G5 与消息核对；rev3 增写前意图，D-R2-01）**：**⓪ 写前 intent**：在写任何 `.part` 之前，先把本批 unit 的 intent 原子落盘到 journal（tmp→fsync→rename→fsync 目录）：run_id、archive 身份（路径解析 + 首尾 hash 样本）、archive 截断前长度与 tail 位置/CRC、每个 unit 的最终输出名与输出路径、unit 在归档内的字节区间、期望解压后长度与内容 CRC-32、part 临时名、运行开始时该最终名不存在的记录、reserved 峰值。intent 一经落盘不得改写，只能追加 claim / abort / adopted 记录。① 写 unit 到 `.tuckvyn-inplace-<id>.part`（含 run_id）→ ② `flush/fsync(file)` → ③ 读回逐字节/CRC-32（AES 认证）校验 → ④ 原子 rename 到最终名 → ⑤ `fsync` 上层目录 → ⑥ 原子写 journal 的 claim（tmp→fsync→rename→fsync 目录；记录 committed 长度、committed_units、archive 截断位置 committed_len、版本、run_id、archive 身份、output 路径）→ ⑦ `fsync(journal)` → ⑧ **才** `truncate` 归档到批起点（`SetEndOfFile`/`ftruncate`）→ ⑨ fsync 归档。**不变量：「数据持久化并校验前不 claim；任何可能已出现在最终名的输出，都必有先于它、已落盘的 intent；归档不在 claim 持久化前截过该 unit」**。任何一步失败/中断：不截断未提交字节；kill -9 注入覆盖 ⓪ intent 写前/写一半/落盘后、①–③ 写 part 中、④ rename 前/后、⑤ fsync 目录前/后、⑥ journal claim 写前/写一半/rename 后、⑦ fsync 前/后、⑧ truncate 后、⑨ fsync 前（A1–A2）。崩溃后的恢复规则见第 8 条（R1–R4）与 03 §3.11。
5. **信任锚（G4，采纳 A §8.3 G4）**：journal/tail 永不作为授权来源。resume/restore 仅在 **OS 生成的不可伪造身份**（Windows DPAPI/Credential Manager、macOS Keychain、Linux Secret Service；最低 0600 + 用户 UID 所有权）绑定的 profile token + archive 身份（路径解析 + 首尾 hash 样本）+ output 绝对路径 + journal CRC/版本**全部匹配**时才受理，否则拒绝且不动任何文件；不跟随 sidecar/临时名链接；journal 权限 0600、原子写、旧版本拒读新 journal；**绝不因 journal 声称就删除/覆盖目标文件**——删除只针对本应用创建且经身份校验的 `.tuckvyn-inplace-*` 自有文件；归档内条目名与 sidecar/临时名同名一律拒绝。
6. **先拒绝清单与白名单（G2/G3/G7/G12，采纳 A §8.3）**：A1–A12 证据齐全前全部拒绝——加密条目/加密头、符号/硬链接/其他特殊文件、输出路径已存在文件（无 `--replace` 前一律拒绝；`--replace` 首版不做；**例外**：属于本次 run 的未 claim 残留按第 4/8 条恢复规则处理——不当作「既有输出」直接拒绝，也绝不覆盖）、跨文件系统/网络盘（SMB/NFS）/只读卷/云同步目录（含 `.dropbox`/OneDrive/Google Drive 检测）、分卷（split ZIP/多卷 7z/RAR）、压缩 tar（.tar.gz/.bz2/.xz/.zst）与单流、7z solid 或 LZMA2 重启点流式、RAR（含 solid）、SFX 前缀、路径穿越/保留名/ADS/Windows 保留名、大小写或 Unicode 折叠冲突（按 FS 实测规则）、名称以 `.tuckvyn*` 或临时名后缀结尾的条目、重名条目、unit 大小 > 可用空间 50%（保守）、FAT32/exFAT（**拒绝理由**：分配单元/元数据/崩溃一致性未验证且不在 S-14 实测矩阵；无 hole-punch 仅为附加理由——无 hole-punch 只影响流式释放，任意中断点仍可 restore）。FS 白名单（A9 实测矩阵）：**NTFS/APFS/ext4/btrfs** 普通目录，实测 + 分配单元/元数据/hole-punch 能力检测通过才开放；**XFS/ZFS 须先纳入 S-14 实测矩阵并通过后才开放（当前白名单不覆盖）**；网络盘/跨卷/VFS 拒绝。每扩展一种格式/特性单独立项重过门。
7. **恢复与空间记账（G6/G7/A4/A6）**：必须提供 `restore`：用保存的 tail + journal 把剩余前缀重封为普通 ZIP/tar（补尾索引/结束块；保留原 SFX stub/偏移约定），在新归档重新打开核对剩余条目清单；覆盖式恢复先保存被覆盖字节、失败不损坏剩余数据、restore 自身可重跑；无流式释放（无 hole punch）时任意中断点都可 restore。空间按 FS 分配单元（4 KiB–1 MiB）+ 每文件/目录元数据常数 + 运行自身 sidecar + 保留余量（默认 ≥2 GiB 或可用空间 10% 取大）**保守过报**；估算不确定（clone/快照/共享 extent/预读块）→ 直接拒绝并回落普通解压；运行中每批前复核空间，不足停在安全点、不截断未提交字节；拒绝时不动任何东西。**峰值预测必须 ≥ 实测（不低估）**，过报幅度在 UI 明示并由 S-14 标定；A4：不出现负余量、过报率 ≤ 约定阈值（初值 10%，以 S-14 为准）。
8. **崩溃/中断后的失败原子性与可恢复状态（rev3 定义未 claim 残留规则，D-R2-01）**：所有可能出现在最终名的输出都先有 intent（第 4 条 ⓪）。`recover` 必须先把 journal（含 intent/claim/adopted）与归档实际长度、目标目录状态对账，再按以下规则处理，**不静默删任何数据**：
   - **R1 已 claim**（journal 有 claim）：按 claim 继续（未截断的归档字节仍在 → 可继续；已截断到 committed_len → 从下一 unit 继续）。归档实际长度 > committed_len → 仅补截断到 committed_len（幂等）；< committed_len（异常）→ 用保存的 tail 触发 restore，不猜测、不覆盖。
   - **R2 未 claim 但最终名已存在**（rename 后 ⑤/⑥/⑦ 前崩溃，或 ⑥ 写一半）：这是**本次 run 的未 claim 残留**，不是「既有输出」，不得被「输出已存在一律拒绝」挡死。仅当 intent 的 run_id + archive 身份 + 输出路径 + 期望长度 + CRC-32 全部匹配、且 intent 记录了运行前该名不存在时，`recover` 把它**补记为 claim**（journal 追加 adopted 记录并 fsync），再按 R1 继续；**不 rename、不覆盖、不删除**。匹配失败（同名但长度/CRC/身份不符、journal 不可信/缺失）→ **不动该文件**，转 `recover` 三选一（继续重做该 unit / restore 为普通归档 / 放弃并保留剩余归档），不静默删除、不覆盖；**启动前已存在的用户文件仍按 G3 拒绝**（intent 记录了运行前已存在 → 启动即拒绝，不进入本协议）。
   - **R3 未 claim 且最终名不存在**：按 intent 清理属于本 run 的 `.part`（名字含 run_id 且私有 profile journal 有 intent）或继续重做该 unit（`recover` 三选一）；**不删除任何无 intent 的文件**。
   - **R4 intent 缺失/损坏**（⓪ 写前或写一半崩溃、journal 损坏）：若最终名已存在 → **不动该文件**，转 `recover` 三选一（继续重做该 unit / restore / 放弃并保留剩余归档，同 R2 失败分支）；若不存在 → 可从最后 committed 点重做或 restore；不截断未 claim 的 unit。
   > 恢复规则与 analyst-a-r2《hatchzip-analysis.md》§8.4.1（commit 533a31f）一致并直接引用其用例：**rename 后 journal 前崩溃**时，最终名存在且按 `run_id`/计划清单 + 归档身份 + CRC 读回校验相符 → **补记 committed（原子写 journal + fsync）后继续，绝不覆盖、绝不静默丢弃已校验输出**；不符或不存在 → 不动该文件，转 `recover` 三选一（继续重做该 unit / restore / 放弃并保留剩余归档）。`recover` 只有三选一（继续 / restore 为普通归档 / 放弃并保留剩余归档），在 R1–R4 判定之后给出，不静默删任何数据；状态「归档已消耗但输出未完成」必须能 restore 或继续；取消/失败停在安全点；同目标/同归档并发拒绝或排队；损坏输入停在错误点且不截断未校验 unit。**未 claim 残留不得被当作「既有输出一律拒绝」，也不得被覆盖或静默删除**；恢复动作自身只写私有 profile journal 与经授权的归档截断。
9. **验收（G1–G12 / A1–A12，详见 03 §3.11 与 05 S-14）**：kill-point 矩阵（**intent 写前/写一半/落盘**→写 part→flush→读回→**rename 前/后**→**目录 fsync 前/后**→**journal claim 写前/写一半**→**claim rename 后**→**fsync 前/后**→truncate→fsync→删归档每步 kill -9 + 真实断电/拔盘脚本 + 磁盘满 + 取消，每批多次）100%；**D-R2-01 四点必测：rename 后 fsync 前、fsync 后 journal 前、journal 写入一半、journal fsync 前**；覆盖 R1–R4 全部恢复分支（补记 claim / 拒绝自动处置 / 拒绝覆盖 / intent 缺失）；resume 后输出与源归档逐字节一致（SHA-256）；restore 在任意中断点可被 7-Zip/unzip/tar 打开并完整解压剩余条目；100 归档与标准路径逐字节一致；对抗样本（预置伪造 journal/篡改 profile/part 处链接/归档内 sidecar 名/折叠名/穿越/炸弹）全部拒绝且目标目录与归档前后哈希一致；FS 矩阵 NTFS/APFS/ext4/btrfs(如可达；XFS/ZFS 未测前不放行)；性能（低磁盘模式慢 ≤3×，紧盘更慢提示）；feature 关闭时普通解压零差异回归；发布说明披露安全模型变化并需评审员与安全测试签字。**验收用例原文 = analyst-a-r2《hatchzip-analysis.md》§8.4 的 A1–A12（含 A1b 与 §8.4.1）与 §8.3 的 G1–G12**；其中 **G8**（「保留归档」按钮直达普通解压、首屏显示预检所需/可用/预计峰值）、**A5**（取消 ≤1 s 停下、part 清理或可识别、残留清理且不误删用户文件）、**A10**（同归档/输出并发保护、句柄相对 no-follow 测试）、**A11**（`check` 对 ≤约定规模归档 <1 s，不含读取目标数据）均按 A 文执行并逐条验收（D-R2-14）。**v1.1 未过门不发布（仅实验开关或砍掉），v2.0 GA 需全部通过。**
10. **与 HatchZip 的差异（诚实说明）**：HatchZip 默认即原地并扩展 pack/convert/edit；我们默认保留归档、原地是实验性选项，首版只覆盖 ZIP(stored/deflate 单文件)+未压缩 TAR，以恢复/放弃与标准路径完整性优先；只借鉴公开机制思想（从尾截断、tail 先存、journal 不变量、读回校验、restore 重封、按 FS 分配单元记账、profile 绑定、归档内 sidecar 名拒绝），**不复制代码/测试素材/文档文本**，自有命名与 journal schema（G10）；不引入其 UnRAR 路径。**编辑永远是原子重写（§3.4），不是原地改字节**。
- **工作量（估算非承诺）**：v1.1 实验 PoC 48 h；v1.2 仅 7z 评估 spike 24 h 预算（不承诺实现）；GA 硬化计入 v2.0。未计入 v1.0。
### 3.7 测试/有限修复（F-08）与分卷/SFX（F-09/F-10）

- **测试**：v0.1 基本测试（解压管线内建校验）；v0.3 独立"测试归档"报告：逐条 CRC/认证结果、错误码、方法、是否加密；汇总（通过/失败/跳过/不支持）；导出 JSON/TXT；大包后台、可取消、不写盘。与 `extract` 共用 `ArchiveReader::test`，但性能上只读不写。哈希清单（F-16）同面板。
- **有限修复（v2.0）**：ZIP 仅"结构级"修复：扫描本地文件头（`PK\x03\x04`）重建中央目录/EOCD；条目数据区完整且 CRC 可验证者保留（raw-copy 到新包），损坏/不可解条目跳过并在报告中列出（不猜测内容）；ZIP64 也需支持；加密条目原样 raw-copy（保留密文与 AES 记录）→ 结果仍可解（需密码）；写新文件 `<name>.repaired.zip`，绝不覆盖原文件；无法解析到任何完整条目则失败并解释。7z 恢复记录修复取决于 `sevenz-rust2`/上游（未证实），列 P2；RAR 不修复。风险：残缺/重叠/伪造头 → 全部在沙箱式解析器中跑，配额/fuzz；输出校验。验收：AC-F-Repair-1：3 类损坏 ZIP（EOCD 截断/中央目录破坏/中间条目数据损坏）→ 可恢复条目 100% 内容一致，损坏条目在报告中，不会将损坏数据写成"成功"。
- **分卷（rev2：读与写均 P1 / v1.1）**：读：ZIP 分卷 v1.1、7z 多卷 v1.1（`sevenz-rust2` 支持性 S-9 核实）、RAR 分卷 v1.1（`rars` S-10 覆盖）；均依赖 crate 能力核实，未过则如实降级并记入 08 范围（不阻塞 v1.0）。缺卷/乱序 → 明确错误，不尝试"尽力解压"。写：ZIP 分卷 v1.1（`zip` crate 或自研分卷写；每卷大小整数 MiB，最后卷可小；`.z01…zip` 命名；7-Zip/Bandizip 校验）；7z 分卷写 v1.2 仅评估（若 `sevenz-rust2` 不支持写分卷，则 P2 或不做，**不引 C++ 7-Zip**）。
- **SFX 读**：v2.0：`probe` 在文件头 1 MiB + 尾部窗口扫描 ZIP EOCD / RAR 签名 / 7z 签名（`7z\xBC\xAF\x27\x1C`）；命中后按对应格式解压（密码/分卷规则一致）；对 PE/ELF/Mach-O stub 不执行、不信任；只读不写。验收：7-Zip 生成的 SFX（ZIP/7z/RAR 各 1）可解；带附加数据的 ZIP（SFX 常见）不误报；扫描窗口限制且不整文件读入。

### 3.8 CLI 与 MCP（F-11/F-12）

**CLI 契约（v0.4 beta 起冻结 1.0）**：
```
tuckvyn list   <archive> [--json] [--encoding auto|utf8|gbk|...] [--password-stdin]
tuckvyn extract<archive> [-o DIR] [--mode standard|smart] [--json] [--password-stdin] [--allow-overwrite?]
tuckvyn create <archive> <inputs...> [--format zip|7z|tar|tar.gz] [--level ...] [--encrypt aes256 --password-stdin]
tuckvyn test   <archive> [--json] [--password-stdin]
tuckvyn info   <archive> [--json]
tuckvyn edit   <archive> [--add f...] [--delete name...] [--rename a=b] [--allow-write --yes]
tuckvyn mcp    [--read-only(default) | --allow-write --yes]
```
- `--json` 输出 NDJSON 事件（与 `AppEvent` 同源：started/row/progress/finished/failed），stdout 只放事件、日志走 stderr；`--password-stdin` 避免 argv 泄漏；`--allow-write`/`--yes` 是写操作与 MCP 写工具的门（对应首轮"写需显式开关"）；退出码：0 成功、1 错误（含不支持）、2 用法、3 部分成功（`CompletedWithWarnings`）、4 取消；信号/中断 → 清理临时包、旧包不变（沿用 02 §4.3.2/§3.4）。
- **MCP（rev2：P2 / v2.0；需求低/未验证）**：`tuckvyn mcp` 以 stdio JSON-RPC（MCP 规范）暴露只读工具 `list_archive`、`inspect_archive`、`test_archive`、`preview_entry`（文本/图片仅元数据，大小受限）；无网络监听；每个工具的路径须在用户配置的允许目录（默认为空，首次配置需在 GUI 中确认）；输出截断与配额；**不**调用 shell。写工具（`extract_archive` 需目标在 allowlist 且 `--allow-write`、`edit_archive` 需 `--allow-write --yes` 且 GUI 不在运行或显式互斥）同列 v2.0，**默认关闭、显式开启、每次确认**并写本地审计日志（不含文件内容与密码）。风险：模型误用/提示注入→默认只读+路径白名单+无执行能力；MCP 工具说明与 CLI 的批准门槛在 README 写明。
- **验收**：AC-F-CLI-1：所有子命令 `--json` 事件 schema 有版本字段，稳定字段集有契约测试；退出码矩阵测试；密码不出现在 argv/日志（抓取测试）；AC-F-CLI-2：`edit` 无 `--allow-write --yes` 拒绝；`extract` 输出与 GUI 同引擎同结果；AC-F-MCP-1：只读工具列表/调用符合 JSON-RPC，拒绝白名单外路径、拒绝超限输出、无网络端口；写工具默认不可用，开启后每次都有确认/审计。

### 3.9 深色/高 DPI/便携/密码本（F-13/F-14/F-15）

- 深色/浅色/跟随系统：CPUI 主题 API（S-2 已过）v0.3 全界面对齐；高 DPI 125/150/200% 实测截图对比；字体 CJK 回退。
- 无障碍：键盘全流程、焦点可见、读屏标签（AccessKit，K-6）；v0.5 专项；NVDA/VoiceOver/Orca 手工清单（05 §4.5）。CPUI 无障碍不达标 → T5 退路（04 §1.3）。
- 便携版（rev2：P1 / v1.1）：Windows zip 发行版；设置存 exe 目录 `tuckvyn-settings.json`（无密码/无密码本）；检测只读目录回退 `%APPDATA%`；导入/导出设置（v1.1，随便携版）。
- 密码本：默认关闭；开启后条目存 OS keychain（`keyring` crate；Linux 需 Secret Service，否则不可用并提示）；主密码可选（v1.x）；密码永不出现在日志/崩溃报告/设置导出；内存 `Zeroizing`；会话内记忆（可选）。

## 4. 安全与一致性风险登记（新增项；与 05 §6 合并）

| 风险 | 影响 | 缓解 | 验收/门槛 |
|---|---|---|---|
| E-1 包内编辑半写/坏包 | 用户数据丢失 | 同目录临时新包+fsync+校验+原子 rename；失败保留旧包；kill-point 测试；占用检测；空间预检 | AC-F-Edit-2/5 |
| E-2 编辑产生恶意条目名 | 下一位解压者受害 | 写入前套用与解压相同的名字冻结规则；重名/大小写冲突拒绝 | AC-F-Edit-4 |
| E-3 raw-copy 保留未知字段被解析器利用 | 解析差异 | 保留不解析；新包读回校验；`enforce_header_consistency` 对旧包与新包都启用 | AC-F-Edit-1/6 |
| E-4 7z 编辑丢恢复记录/方法变化 | 用户预期 | 确认框明示；报告变化项；固实重写提示耗时 | AC-F-Edit-6 |
| E-5 流式拖出半文件/静默截断 | 目标得到坏文件 | 解码错误让 `IStream::Read`/promise 失败；取消传播；CRC 在流末尾核对并失败；集成测试用损坏条目 | AC-F-Drag-2 |
| E-6 拖出期间密码/加密 | 中途弹窗阻塞拖放 | 拖出前解锁；未解锁条目不可流式拖出（回退缓存/先输密码） | AC-F-Drag-2 |
| E-7 预览解码器 0-day/炸弹 | 崩溃/内存破坏/DoS | `image` 钉版本、格式白名单、像素/内存上限、worker 解码、fuzz；不预览 SVG | AC-F-Preview-1 |
| E-8 编码检测误判 | 显示错误 | 置信度阈值+显示来源+一键切换+字节级还原；不静默替换 | AC-F-Enc-1 |
| E-9 低磁盘 in-place 丢数据 | **不可恢复的数据丢失** | v1.1 仅实验 PoC（独立 feature、默认关、OS 身份绑定、journal 在 profile）；二次确认/check 预演/先拒绝清单/逐件校验/restore/kill-point 全绿；GA 门槛 v2.0 | §3.6 G1–G12/A1–A12 |
| E-10 Shell 命令注入 | 任意命令执行 | argv 数组传路径（不经 shell）；参数转义测试矩阵；扩展只调主程序 | AC-F-Shell-1 |
| E-11 MCP 越权写/提示注入 | 文件被改/外泄 | 默认只读；路径白名单；写工具显式开关+确认；无网络；审计日志；输出限额 | AC-F-MCP-1 |
| E-12 密码本/密码泄漏 | 凭据泄漏 | 默认关闭；OS keychain；不记日志；设置导出不含密码；`Zeroizing` | AC-F-Pwd-1（测试：日志/设置 grep 无密码） |
| E-13 MOTW 处理错误 | 安全提示被削弱 | 仅对用户显式解压的文件按系统规则传播/保留；不在预览中移除；文档化 | 手工清单 |
| E-14 工作量大/范围膨胀 | 交付延期 | 08 的分阶段版本+超支控制；v1.0 功能冻结在 v0.4；低磁盘（仅 v1.1 实验 PoC、GA 门槛 v2.0）/修复/MCP 写不进 v1.0 | 08 §5 |

## 5. 平台能力与 CPUI 缺口汇总

| 能力 | CPUI 0.4.3 | 我们的处理 | 目标版本 |
|---|---|---|---|
| 虚拟列表/表格 100k 行 | 有 API，性能待 S-1（已过） | 沿用；虚拟化 + 视图模型 | v0.1 |
| 拖入、文件对话框、右键 Context Menu（应用内） | 有（S-3） | 沿用 | v0.1 |
| `DragOut` 路径拖出 | 有（S-4） | 预解压缓存 + `files/files_later` | v0.3（P0 基线） |
| 拖出无临时文件（IDataObject/NSFilePromise） | **无** | `tuckvyn-platform` 自研（Windows `windows` crate；macOS `objc2`/小 shim）或贡献 CPUI API（SPIKE-DRAG-1 二选一；未过则只保留缓存基线并明示） | v1.1（Win + macOS，P1） |
| 图片/纹理预览 | **需验证**（K-8） | `image` 解码为 RGBA 后上传 CPUI 纹理；不达标则用 CPUI 的位图 API 拼接或降级为外部打开 | v1.1（P1） |
| Shell 右键菜单（Explorer/Finder/Nautilus） | **无**（应用外） | 平台层 + 安装器（§3.3） | v0.3/v1.0 |
| 深色/高 DPI | 有主题/缩放（S-2；K-5） | 打磨 + 回归 | v0.3 |
| 无障碍（AccessKit） | 有基础，成熟度待 K-6 | v0.5 专项；不达标 T5 | v0.5 |
| 系统托盘/单实例 | 非 CPUI（S-7） | platform 层 | v0.1 |
| 纹理/渐变/图标渲染 | 有（待 K-8 验证图片管线） | 无 | — |

## 6. 与旧口径的差异清单（供 00–05 对齐）

1. **包内编辑**：旧 P2 / "不做原地修改（P2 后评估）" → 新（rev2）**P1**：ZIP v1.1、7z v2.0；实现=原子重写，不是原地改字节；RAR 仍只读。B r2 证据：公开需求信号弱，竞品 Bandizip（ZIP/ZIPX）与 BetterZip（$35）属付费差异点。
2. **拖出**：旧"预解压到缓存，prepare 只传路径" → 新（rev2）：v0.3 缓存基线（P0）；v1.1 Windows 流式 `IDataObject` + macOS `NSFilePromise`（P1，先过 SPIKE-DRAG-1）；Linux 缓存（降级）；CPUI `DragOut` 仍用于缓存路径。
3. **智能解压/自动编码检测**：旧 P1（M3，仅"解压到 <包名>/"，自动检测评估）→ 新 P0：v0.3 完整规则与检测（含置信度/一键切换）。
4. **预览**：旧 P1（文本/图片/hex）→ 新（rev2）P1：文本/hex 查看器随核心（v0.3 打磨）；图片预览 v1.1，媒体元数据/打开方式 v2.0（P2）；格式白名单与限额如 §3.1；B r2 证据为公开需求弱（付费差异点）。
5. **Shell 集成**：旧 P1 → 新 P0（v0.3 基础）；Win11 顶层菜单/Finder 扩展 v1.0 条件交付。
6. **CLI/MCP**：旧 P2 → 新（rev2）CLI P0（v0.4 beta、v1.0 GA，脚本友好是差异化）；MCP P2/v2.0（只读+写工具同列；写默认关闭、显式开关/确认/审计）；B r2：MCP 需求低/未验证（"7z mcp" 19 仓库，为主流工具无原生 MCP）。
7. **修复**：旧"不做" → 新（rev2）：测试 P0（v0.3）；有限结构修复 P2（v2.0，仅 ZIP 头部/中央目录；Bandizip 同限且仅 Pro）；加密/压缩数据恢复仍不做。
8. **分卷/SFX**：旧 ZIP 分卷读 P1、7z 分卷 P2、ZIP 分卷写 P2 → 新（rev2）：分卷整体 P1：读（ZIP/RAR/7z 多卷）与 ZIP 分卷写 v1.1；7z 分卷写 v1.2 评估；**SFX 读 P2/v2.0**（"读取 SFX 是日常"标 [推断]），SFX 写不做。
9. **低磁盘原地解压**：旧无此功能 → 新 P1：v1/v1.x 先做 O6 空间预算预检（v0.2）；v1.1 仅实验性 PoC（ZIP/TAR，独立 feature 默认关）；v2.0 才可能 GA（G1–G12 + A1–A12 全过）；默认解压不变；风险与门槛见 §3.6（采纳 analyst-a-r2 §8/§9 的版本与信任锚意见）。
10. **明确不做**新增：Linux 无临时文件拖出、SFX 创建（v1.x）、视频解码播放、RAR 编辑/创建、in-place 用于加密 7z/分卷。
11. **旧"估算前提 2–4 人"** → 新：AI 主导 + 人类评审，见 08；工时数字全部改为 AI 活跃小时（本文各项相加应与 08 的 WBS 对账）。
12. **旧"P0 不含...预览/拖出/右键/编辑/CLI"** → 新（rev2）：v0.1 的 MVP 仍窄（见 01 §2.1 的 v0.1 子集）；**产品 P0（v1.0）** 现在包含右键、拖出缓存基线、CLI、智能解压、编码、深色/高DPI、测试，**不再包含**预览、包内编辑、流式拖出、分卷、SFX 读、MCP、便携、密码本、哈希清单、有限修复（P1/P2 → v1.1/v2.0）。两套词不混用：文中"P0"= v1.0 必须，"v0.1 MVP"= 首版范围。
13. **rev3 修订（reviewer-r2 D-R2-01..13）**：低磁盘增加「写前 intent + R1–R4 恢复规则」（§3.6 第 4/6/8 条、03 §3.11）；流式拖出统一 v1.1（§0/§3.5/02 §4.3.5/03 §4.4/05 §2）；Shell 增强 WBS 28 h（K-0.5-05/06）与 Spike 17 h（K-0.1-15、K-0.2-09）计入 08，v1.0 697 h；F 表工时按 08 校正并有 §2.2 对账；固实包图片预览预算（§3.1）、编辑写回安全对比（§3.4）；TAR 编辑移出范围；纯 Rust 终局为条件目标（06 §5.3）。
