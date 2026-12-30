# 01 · MVP 范围、优先级与验收标准

- 版本：v1.1（2026-12-30，按 v1 评审 D-P1-3/4/7 与 P2 修订）　相关：[00-prd.md](./00-prd.md)｜[02-architecture.md](./02-architecture.md)｜[03-security-and-formats.md](./03-security-and-formats.md)｜[05-roadmap-and-testing.md](./05-roadmap-and-testing.md)
- 原则：**先窄而正确，再宽**。P0 只做"打开、看清单、解压、创建、测试"这五件事，并把安全、取消、错误、中文做到可交付；任何 P1 能力不得挤占 P0 的 CPUI/三平台打包/安全回归硬风险验证。
- **定位（D-P1-7）**：P0 = 基础 MVP（打开/解压/创建/测试 + 三平台交付）；**"可替代 Bandizip 日常使用"不是 P0 的验收声明**，它在 **P0 + P1（RAR 只读、Windows 右键/文件关联、拖出）** 完成后才成立，且"右键/RAR 是迁移首要因素"属待用户验证假设（H1，见 00 §6）。

---

## 1. 优先级定义

| 级别 | 含义 | 时间窗（估） | 进入标准 |
|---|---|---|---|
| **P0（MVP）** | 不做就不构成基础归档 MVP（打开/解压/创建/测试）；三平台交付。**完整替代 Bandizip 的日常使用在 P0+P1 达成**（待 H1 验证） | M0–M2（人日估时见 05 §2，待 M0 末校准） | M0 Spike 关键项（S-1、S-3、S-9）通过，否则按退路/降级处理 |
| **P1（Beta/GA 增补）** | 补齐竞品对等项与差异化（RAR 读、预览、拖出、壳集成、校验、单流扩展写） | M3（估时见 05 §2，待 M0 校准） | P0 稳定；S-4/S-10/S-5 通过对应项 |
| **P2（后续）** | 包内编辑、CLI/MCP、搜索/差异、外部后端、完整性测试报告等（真正的压缩包修复不做，见 §2.4） | M4+ | 依用户验证与社区需求 |

**估算前提**：2–4 人（1 名 Rust 引擎、1 名 UI/CPUI、1 名平台/打包兼测试；不足 3 人时 P1 整体后移）。所有"周"为工程估时，**未含法务/公证等待**，是待验证的计划假设。

## 2. 范围清单（P0/P1/P2/不做）

### 2.1 P0（MVP）

**格式（读写能力详见 03 §2）**
- ZIP：读（Store/Deflate/Deflate64/Bzip2/Zstd/LZMA/XZ/PPMd；ZipCrypto/AES-256；**纯 Rust 档的 Zstd 以 S-8 通过为条件**；AES-128/ZipCrypto 与 AE-1/AE-2 以 S-8 实测定级）；写（Store/Deflate；AES-256；ZIP64）；分卷**读** P1。逐方法 P 级与样本见 03 §1.2 总表。
- TAR：读/写（ustar/PAX/GNU 长名）；`.tar.gz` 读/写；`.tar.xz`、`.tar.bz2`、`.tar.zst` 读（bz2 两档均可用；zst 纯 Rust 档视 S-8）。
- 单流：`.gz`、`.bz2`、`.xz`、`.zst` 读（解压，P0）；**P0 写仅 `.gz`**；`.bz2/.xz/.zst` 单流写 P1（bz2/xz 两档可用，zst 纯 Rust 档视 S-8）。
- 7z：读/写基础（LZMA2、AES-256、固实缺省；sevenz-rust2；读方法集见 03 §1.2）；**P0 承诺以 S-9 通过为条件，S-9 未过则 7z 写入相关场景降为 P1/已知限制；多卷/加密头/恢复记录不在 P0**。
- 不支持格式：明确错误与"不支持此格式"提示，不虚构能力。

**GUI（CPUI 0.4.3）**
- 打开（菜单/文件对话框/拖入到窗口）；浏览列表（名称、大小、压缩后大小、修改时间、CRC/方法列可 P1）；进入子目录与 `..`；多选、排序、键盘导航；地址/面包屑；列宽调整持久化。
- 解压到默认目录或指定目录；拖入默认解压到当前目录；"全部解压"/"选中解压"。
- 新建压缩包（添加文件/文件夹、选择格式 ZIP/7z/TAR/tar.gz、压缩级别、可选密码 AES-256、查看密码）。
- 测试归档（完整性）；进度条（字节/条目/百分比）、暂停不承诺（取消即可）、取消按钮。
- 密码提示（只读/写一致）、错误报告面板（失败条目列表 + 原因 + "复制"）。
- 任务队列（多个解压/压缩可排队，串行或有限并行）、完成通知（应用内 + 系统托盘可选 P1）。
- 设置：默认输出目录、冲突策略、解压后打开目录、语言 zh-CN/en、日志级别。
- i18n：zh-CN 完整、en 完整；其他语言 P2。
- 安全默认（03 §3）：路径检查、链接拒绝（P0）、配额、超限报错不截断、原子写回、临时文件清理。

**平台/交付**
- Windows 10/11 x64：NSIS 安装包；文件关联 P1（P0 至少"打开方式"可用）；托盘/单实例（cpui-desktop）；**若 S-7 失败，跨进程锁/单实例保护提前到 P0（见 03 §3.6）**。
- macOS 13+（arm64，x64 视 CI 成本）：`.app`/dmg；ad-hoc 或 Developer ID 签名+公证（取决于证书，待验证）；打开文件/拖入可用。
- Linux x86_64（glibc ≥2.28）：deb + AppImage；`xdg-open` 关联 P1。
- 打包产物在干净虚拟机冒烟（S-13）。
- 语言/构建：MSRV Rust 1.93；默认构建（**C 后端仅 zstd；bzip2 为纯 Rust `libbz2-rs-sys`**）与 `pure-rust` 档（仅关闭/替换 zstd，见 04 §3）；两档均禁 `bzip2-rs`（C）与 `legacy-zip`。

**明确不在 P0**
- RAR 读（P1；P0 打开 RAR 显示"该格式将在 P1 支持"或"未启用"）；预览；拖出；右键菜单/文件关联/Quick Actions；批量增强（并发批量、批量重命名）；分卷；7z 加密头/多卷；包内编辑；CLI 产品化/MCP；密码本；真正的修复/密码恢复（非目标；P2 仅完整性测试报告）；MOTW；单流 bz2/xz/zst 写与 tar.zst/xz/bz2 写。

### 2.2 P1（M3）

| 能力 | 说明 | 进入条件 |
|---|---|---|
| RAR/RAR5 只读 | `rars`（自述纯 Rust，Apache-2.0；**依赖 `default-features=false` 且不含 `write`**）为默认候选；feature `format-rar-rars`；未通过 S-10 四门槛 → 转**路径 2**：`unrar` crate/独立组件作可选组件——**默认分发（默认构建二进制+默认安装流程）不含**；若随安装器提供须默认不勾选、用户显式勾选、随附 UnRAR 许可与 restriction 文本、SBOM 分项、法务签字；法务否决路径 2 → 回产品层重议"替代 Bandizip"目标；不得静默砍掉 RAR；通过前不得称"纯 Rust RAR 读取" | S-10 四门槛全过（兼容性 ≥99% 归档零静默错误/无 panic；LICENSE 一致与非 UnRAR 派生；`cargo tree` 无 C/C++ 且不含 `write`；法务书面签署） |
| 预览 | 文本（编码探测、限额）、图片（尺寸/像素限额）、hex；worker 读取，限额；不随包执行任何内容 | S-8 安全；CPUI 渲染能力（可先用图片解码到 RGBA 纹理） |
| 完整性校验 / 哈希 | CRC 校验（ZIP/TAR/7z）；SHA-256 清单（可选）；结果报告 | 随引擎完成 |
| 文件拖出（拖到资源管理器/Finder/文件管理器） | 预解压到缓存目录，`DragOut::files/files_later` 只传路径；**prepare 内不做长任务**（0.4.3 同步执行）；清理策略（退出/定时） | S-4 三平台通过 |
| 壳集成 | Windows 11 Sparse MSIX 顶层菜单（或经典 HKCU verbs）+ 文件关联；macOS Quick Actions/文件关联/Dock 拖放（S-5）；Linux .desktop/脚本 | S-5/S-7 通过；签名证书就绪 |
| 批量增强 | 多任务并行度设置、失败项重试、按条目解压/跳过 | 队列稳定 |
| ZIP 分卷读 | 分卷识别与拼接解压 | `zip` crate 支持度核对 |
| 7z 增强 | 加密头、多卷、恢复记录（按 S-9 结论取舍）；若 sevenz-rust2 不支持则留 P2 或外部后端 | S-9 |
| 密码本 | 可选，OS keychain（DPAPI/macOS Keychain/Secret Service），zeroize；默认关闭 | 安全评审 |
| MOTW | Windows 解压 Office/脚本类时可选传播；确认弹窗仅一次 | 安全评审 |
| 单流与 tar 扩展写 | 单流 `.bz2/.xz/.zst` 写与 tar.zst/tar.xz/tar.bz2 写（P0 已读；zst 纯 Rust 档视 S-8） | 引擎可用性（S-8/S-9 后） |

### 2.3 P2（M4+）

- 包内 add/mv/rm（仅 ZIP/TAR 子集；读旧包→写新临时包→校验→原子替换；7z 重写更后）。
- CLI 产品化（`kestrel` 内部先有；P2 对外：`list/extract/create/test`，`--json`，稳定退出码，写需 `--allow-write` 或显式确认）；可选 MCP server（默认只读工具：list/test/inspect；写需显式开关与审批）。
- 包内搜索、跨包差异、SHA-256 清单可视化、安全报告 UI。
- 外部后端：7-Zip C++（动态库/独立进程，可选）与 `unrar`（可选 feature，不进默认分发）；ZIP 分卷创建；RAR 写研究（`rars`，仅研究）；完整性测试报告；更多格式（ISO/CAB/LZH 等按需求）。
- 其他语言 i18n、插件接口、便携版。

### 2.4 不做（全阶段或长期）

- RAR 创建（产品决定；理由见 03 §2）、ZIPX 写入、密码恢复、压缩包修复、杀毒扫描、云同步、移动端、广告/遥测/账号、捆绑软件、自动上传文件、企业 DLP、AI 聊天式操作。
- 32 位 Windows（Bandizip 8.0 已取消[A]）、Windows 7/8、macOS 12 及以下、musl 静态 Linux 作为首发。

## 3. 对等清单（分析 A v2 §1.5 十项的裁决）

| # | A 的场景 | P 级 | 设计裁决 | 差异/说明 |
|---|---|---|---|---|
| 1 | 新建 ZIP/7z（中文名、空目录、大文件） | P0 | 对等（ZIP 写含 AES-256；7z 写 LZMA2+AES-256 基础） | ZIPX 写不做；大文件 ZIP64 覆盖 |
| 2 | TAR 及 tar.gz/bz2/xz/zst/lz4、单流 gz/bz2/xz/zst/lz4 | P0 读 / P0–P1 写 | **分级**：P0 读 tar.xz/bz2/zst 与单流 gz/bz2/xz/zst；**P0 写仅 TAR、tar.gz、单流 .gz**；tar.zst/xz/bz2 写、单流 bz2/xz/zst 写与 lz4 读为 P1 | **bzip2 为纯 Rust（libbz2-rs-sys），两档均可读/写 bz2**；`pure-rust` 档仅 zst 视 S-8 关闭 |
| 3 | 读 RAR/RAR5（分卷、加密头） | **P1**（P0 不含） | 默认候选 `rars`（过 S-10 四门槛）；未过转路径 2（opt-in `unrar` 独立组件，法务签字）；不静默砍掉 | 不做 RAR 写；RAR 读取是替代硬门槛（A D-P1-5） |
| 4 | 解压 40+ 长尾格式 | 不做/后置 | P0 四格式族（ZIP/TAR/单流/7z，含单流读）；P1 RAR 读与 lz4；其余明确报错 | ISO/CAB 等 P2 评估 |
| 5 | 加密：ZIP AES-256 读写、7z AES-256、ZipCrypto 读、错误密码 | P0（7z 写入依 S-9 实测；S-9 未过则降 P1/已知限制） | 条件对等 | 密码不落盘/不落日志；错误密码可重试 |
| 6 | 右键、文件关联、拖放 | **P0 拖入**；右键/关联 P1；拖出 P1 | 拖入 P0；壳集成 P1 | 原因：Win11 菜单/macOS 关联/拖出三平台行为各有坑，列入 Spike |
| 7 | 包内预览（文本/图片/hex） | **P1** | 降级：免费提供，但 P1 | 未信图片受限解码；限额 |
| 8 | 批处理（多选解压/压缩/测试、进度、取消） | **P0 多选**；并发/重试 P1 | 对等（P0 任务队列与取消） | 不承诺 P0 并行解压多任务 |
| 9 | 密码本、修复、密码恢复、杀毒 | 密码本 P1；其余不做 | 不做/后置 | UI 明示边界；完整性测试替代"修复" |
| 10 | CLI/脚本（JSON、退出码） | **P2**（产品化） | 差异化后置 | 设计内 archive-cli 供测试/自动化，不承诺对外稳定 CLI 到 P2 |

## 4. P0 验收标准（Given/When/Then 摘要）

> 每条须在 Win/macOS/Linux 三平台（除注明）自动化或人工清单通过；夹具与自动化方法见 05 §4。编号供任务拆分与回归引用。**格式×方法×加密×P 级×AC 编号总表见 03 §1.2**——每条 P0 读方法至少 1 个外部工具生成样本 + 1 个损坏样本；调用外部工具的测试跑在固定参考环境（05 §4.2）。

### 4.1 兼容性矩阵执行表（D-P1-3(1)）

| 产物/验证 | 生成环境 | 校验环境（固定版本） | P0 必需 |
|---|---|---|---|
| ZIP（Store/Deflate/Deflate64/Bzip2/Zstd/LZMA/XZ/PPMd；ZipCrypto/AES-128/AES-256） | 我们的三平台产物 + 夹具库（7-Zip 26.06 预先制作并记录来源/许可；AES/PPMd 由 7-Zip 生成） | 7-Zip 26.06（Windows 参考 VM；Linux 用同版本 7z CLI；macOS 用同版本 7z CLI 或送 Windows VM）；Bandizip 8.03 仅在 Windows 参考 VM 校验 | 必需：ZIP 创建产物被 7-Zip 26.06 打开解出；7-Zip 生成样本被我们解出；Bandizip 8.03 至少校验 ZIP（含中文名/AES）与 7z 场景 |
| TAR/tar.gz/tar.xz/tar.bz2/tar.zst、单流 | 我们与 GNU tar 1.35+/xz 5.4+/bzip2 1.0.8+/zstd 1.5+ 互生成 | 同上 + Linux 参考环境 | 必需：与 GNU tar 互读；tar.xz/bz2/zst 解出校验和一致 |
| 7z（LZMA2/固实/AES-256；多文件/空目录/非 ASCII 名） | 我们 + 7-Zip 26.06 | 7-Zip 26.06（三平台 CLI 或 Windows VM）+ Bandizip 8.03（Windows VM） | 必需，**条件：S-9 通过**；未过则该场景移入已知限制并明示 |
| RAR（P1） | WinRAR 7.30 / rar CLI（参考 VM） | 我们的 rars 路径 + UnRAR 对照 | P1；不进 P0 |

外部工具仅用于测试夹具生成与对照，不入产品分发；测试记录工具版本、来源 URL、许可；Bandizip/WinRAR 安装于隔离参考 VM，不随仓库分发二进制。

### 4.2 功能

- **AC-F-01 ZIP 创建**：Given 含中文名、空目录、>5 GiB 单文件（ZIP64）、嵌套目录的文件集，When 创建 ZIP（Store/Deflate，AES-256 开/关），Then 7-Zip 26.06 能打开并解出内容，UTF-8 文件名一致，时间戳在 DOS 精度内一致，CRC 正确；Bandizip 8.03 在 Windows 参考 VM 上对 ZIP/AES 场景通过（05 §4.2）。
- **AC-F-02 ZIP 解压方法覆盖**：Given 固定夹具（7-Zip 26.06 生成的 Store/Deflate/Deflate64/BZIP2/ZSTD/LZMA/XZ/PPMd，以及 ZipCrypto、AES-128、AES-256 样本；外加每种方法 1 个损坏/截断样本），When 解压，Then 正常样本校验和一致；损坏样本报错且不提交错误内容；AES 样本错误密码提示重试且不崩溃、不写部分文件。纯 Rust 档对 ZSTD 条目按构建能力提示（S-8）。
- **AC-F-03 TAR/GZ/单流**：Given ustar/PAX/GNU 长名 TAR 与 tar.gz，When 创建/解压，Then 与 `tar` 命令一致；`.tar.xz`/`.tar.bz2`/`.tar.zst` 与单流 `.gz/.bz2/.xz/.zst` 解压校验和一致（两档均含 bz2；纯 Rust 档 zst 视 S-8）；单流 `.gz` 写产物被 `gzip -t` 通过。
- **AC-F-04 7z**：Given LZMA2 内容（含固实、多文件、空目录、非 ASCII 名、各读方法见 03 §1.2），When 创建 7z（可选 AES-256），Then 7-Zip 26.06 与 Bandizip 8.03 打开并校验通过；反向：其生成的样本（含加密、LZMA2 及 P0 列出的读方法）可列出并解压。**条件：S-9 通过；若 S-9 证明某场景不支持，该场景移入已知限制并明示，降级为 P1**。
- **AC-F-05 测试归档**：Given 损坏样本（截断/CRC 错/头不一致），When 测试，Then 报告失败条目与原因；对正常样本报告通过。
- **AC-F-06 列表**：Given 10k/100k 条 ZIP，When 打开，Then 列完整（名称、大小、时间），排序/多选/键盘可用；后台解析期间 UI 可交互。
- **AC-F-07 取消**：Given 解压/压缩 1 GiB 任务进行中，When 点击取消，Then ≤200ms 内在**分块边界**停止（目标，待 S-12 校准；格式库内部单次不可中断调用——如 7z 固实块/超大条目——可能更长，其上限由 S-12 实测并列为已知限制），临时根删除，**已提交到目标的条目保留并在结果中报告 CompletedWithWarnings/已取消**，UI 展示已提交数量与剩余；见 AC-S-06 的提交语义。
- **AC-F-08 冲突**：Given 目标已存在同名文件，When 解压，Then 按设置询问/重命名/跳过/覆盖（覆盖为显式选择；写入先入临时根，提交时覆盖，提交前旧文件不变）；选择"全部应用"后不再重复询问。
- **AC-F-09 拖入**：Given 拖入一个归档文件到窗口，When 释放，Then 打开列表并可解压；拖入多个/文件夹到压缩界面则作为待压缩来源。
- **AC-F-10 不支持格式**：Given `.rar`（P0 无 RAR）或随机二进制，When 打开，Then 明确提示不支持/非归档，不崩溃、不写盘。
- **AC-F-11 i18n**：Given 切换 zh-CN/en，When 重启，Then 保留；界面无未翻译硬编码字符串（检查清单）。
- **AC-F-12 密码**：Given 加密包，When 输入密码，Then 正确密码成功；错误密码可重试；密码不出现在日志、任务报告、崩溃转储中（grep 检查）。

### 4.3 安全（由 03 §3 定义，测试见 05）

- **AC-S-01 路径穿越**：Given 含 `../`、绝对路径、`C:\`、UNC 的条目，When 解压，Then 不写到目标目录外，条目被拒并列入报告；目标目录外无任何文件变化。
- **AC-S-02 链接**：Given 含符号链接/硬链接（相对/绝对/链式）的 TAR/ZIP，When 解压，Then 不创建任何链接，条目被拒并报告；`symlink_metadata` 检查目标目录无新增链接。
- **AC-S-03 名称（冻结规则）**：Given Windows 保留设备名（CON/NUL/COM1…）、ADS（`a.txt:evil` 含冒号）、尾随点/空格、超长组件或整路径、非法字符，When 解压，Then **一律拒绝该条目并报告 RejectedName，不改写、不创建**；不产生 ADS；目标目录无对应文件；同一规则在三平台一致（不做"安全改名"）。
- **AC-S-04 炸弹/配额**：Given 高压缩比或超大声明样本，When 解压，Then 在达到上限前中止该任务，返回 `LimitExceeded`；**提交前失败删除临时根，目标中不出现该任务任何半成品**；流式读取不按声明大小预分配。
- **AC-S-05 完整性/AES 认证**：Given CRC 错、认证码被篡改、**提前 EOF、空 AES 条目、头名与中央目录不一致**的 ZIP/AES 样本，When 解压，Then 检测到错误、不提交该条目（不留下明文/错误内容），报告错误码；ZipStreamReader 路径开启 `enforce_header_consistency(true)`（对应 RUSTSEC-2026-0548）。
- **AC-S-06 原子性与提交语义（D-P1-2）**：Given 解压中（a）进程被强杀（b）磁盘满（c）目标父目录被预置为符号链接（d）并发把目标父目录替换为链接（e）提交中途强杀，When 重启/重试，Then：（1）临时根被清理或安全遗弃，不跟随链接写入；（2）**提交前失败：临时根删除，目标中旧文件不受影响、无半成品；（3）提交阶段失败或强杀：已提交条目保留并逐条报告，任务为 CompletedWithWarnings/Interrupted，未提交条目不得出现半成品，不声称整任务回滚**；（4）不写出目标根之外（受 no-follow 句柄相对写入约束，见 03 §3.2）。
- **AC-S-07 权限**：Given 含 SUID/SGID/世界可写位的条目，When 解压在 Linux/macOS，Then 落盘权限去掉特殊位；默认不复制 xattr/ACL。
- **AC-S-08 并发（冻结期望）**：Given 同一目标目录两个任务同时解压同名文件，When 执行，Then **P0 期望：进程内同根互斥保证不会并发写同一目标（第二个任务排队或拒绝并提示）；跨进程保护依赖 S-7 通过的 SingleInstance，S-7 失败则跨进程文件锁提前到 P0**；最终结果为两个任务按完成顺序各自完整提交或被显式拒绝，不出现交错半文件；测试断言该确定期望。

### 4.4 平台与交付

- **AC-P-01 构建**：Given 干净环境与锁文件，When 执行文档化构建命令，Then 三平台产出安装包；CI 记录工具链（Rust 1.93+）；标准版与 `pure-rust` 档均构建；`cargo tree -e features` 断言标准版仅含 `zstd-sys` C 后端、不含 `bzip2-sys`/`unrar`/7z C++；`pure-rust` 档无 C/C++ 后端。
- **AC-P-02 冒烟**：Given 干净虚拟机，When 安装并启动，Then 首启无崩溃，能打开/解压测试包并创建 ZIP；卸载干净（Windows 卸载后无残留服务/快捷方式）。
- **AC-P-03 无广告/无遥测与日志**：Given 抓包监控，When 执行全部 P0 操作（离线禁用更新检查），Then 无出站请求；**默认（info 级）日志不记录任何文件名或路径（含显示名/basename）**，只记格式、条目数、错误码、耗时；调试级需用户显式开启，可记录 basename 但不记录完整路径；用 grep 断言（02 §8 统一）。
- **AC-P-05 拖出缓存（P1）**：Given 连续拖出多个大包（预解压缓存），When 缓存超过配额，Then 按"退出时清理 + LRU"淘汰，UI 提示已用/上限，不导致磁盘耗尽；配额与清理优先级在 M3 验收（S-4 结论决定缓存目录位置，默认系统临时目录下的自有命名空间）。
- **AC-P-04 许可**：Given 发布产物，When 运行 `cargo-deny`/`cargo-audit` 与 SBOM 检查，Then 无未修复高危；默认构建不含 UnRAR 派生代码（`unrar`/`libunrar`/`7z` C++ 不在默认依赖树）、不含 `bzip2-rs`/`bzip2-sys`；许可清单与 NOTICE 随包（含 `libbz2-rs-sys` 的 bzip2-1.0.6 文本与署名、zstd C 的 BSD-3-Clause）。

### 4.5 性能（目标值，M0 基准后校准；方法见 05 §4）

- **AC-Q-01**：10k 条 ZIP 打开列 ≤300ms、100k 条 ≤1.5s（后台解析；UI 首帧不受阻塞）；滚动 P99 帧 ≤16.7ms。
- **AC-Q-02**：2 GiB 混合集 DEFLATE 解压 ≥150 MB/s 且 ≥同机 7-Zip 26.06 的 70%；7z LZMA2 解压 ≥30 MB/s 且 ≥70%；DEFLATE 压缩 ≥同机 60%；Bandizip 8.03 仅作参考记录，不计入门槛；测量协议见 05 §4.3（固定硬件/数据集/3 次中位/冷热缓存）。
- **AC-Q-03**：常规操作（浏览/解压 1 GiB）峰值 RSS ≤300 MB（100k 列场景），空闲 ≤150 MB（目标，待 S-1 校准）。

## 5. 验收执行方式

- 每个 AC 落到 05 §4 的测试层级：单元（路径/格式/错误映射）、集成（archive-app 无头）、兼容矩阵（外部工具产物）、恶意样本回归、手工清单（UI/IME/DnD/安装）、基准。
- P0 发布门槛：功能 AC-F 全过；安全 AC-S 全过；平台 AC-P 全过；性能未达标的项需书面豁免并列入 05 §6 风险。
- 自动化优先：能用 CLI 内部入口验证的，不放到 UI 手测。

---

*修订记录见 [REVISION.md](./REVISION.md)。*
