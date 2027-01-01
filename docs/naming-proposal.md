# 项目命名建议：替换工作代号 Kestrel（已定名 Tuckvyn）

> **定名结果（2026-12-31）**：用户选定 **Tuckvyn** 为正式名称（/ˈtʌk.vɪn/，塔克文；拼写固定为首字母大写 Tuckvyn），原工作代号 Kestrel 退役。全仓库文档、CLI 与产品标识（`tuckvyn`、`.tuckvyn-*` 临时前缀、`Tuckvyn`/`Tuckvyn-rust` 构建名等；未来纯 Rust 变体成为默认时 HP 构建名再改为 `Tuckvyn-hp`）已统一更名；本文件 §2、§4 与复核记录中的 Kestrel 为命名史料，原样保留。**正式商标与域名检索仍未进行，定名不等于权利已清理。**
> 日期：2026-12-31（Asia/Hong_Kong）。性质：**命名初筛与建议**，不是法律意见，也不构成商标/FTO 检索。
> 范围：在公开渠道对候选名做一次性初筛，并给出推荐排序；初筛阶段不改产品代码、不改设计结论、不在全仓库重命名。用户确认 Tuckvyn 后已另行统一更新文档与标识（无产品实现代码）。
> 参与：分析员 A（task-18，东方语言/箱匣意象组）、分析员 B（task-19，英文/自造词组）独立筛查；评审员（task-20）独立复核 6 个短名单候选与 Kestrel 淘汰结论；Lead 综合成文。
> 关联：[文档总索引](./README.md) · [最终总览](./00-final-overview.md) · [设计索引](./design/README.md)

## 1. 结论先行

**推荐 5 个（按品牌与风险综合排序，2026-12-31 初筛）：**

| 排名 | 名称 | 读音（近似） | 含义/记忆点 | 公开渠道初筛（2026-12-31） | 初步风险 | 建议 |
|---|---|---|---|---|---|---|
| ① | **Tsummo** | /ˈtsʊmoʊ/；楚莫 / 苏莫 | 取自日语 包む・積む（tsumu，包起来/叠放），双写 m 作品牌化拼写；"把东西收拢成包" | GitHub `Tsummo` 精确同名 0；crates.io / npm / PyPI 精确名均未命中；`.com` 与 `.dev` RDAP 均为 404；web 仅见 SoundCloud 用户名与近名 | **低** | **首选** |
| ② | **Tuckvyn** | /ˈtʌk.vɪn/；塔克文 | tuck（收拢/塞好，tuck in）+ 自造后缀 -vyn；简洁、有现代工具感 | GitHub 精确同名 0；三包仓库精确名均未命中；`.com` 与 `.dev` RDAP 均为 404；近名 Tuckyn、Toolvyn | **低-中**（近名搜索噪声） | **已选定（2026-12-31 用户决定）** |
| ③ | **Caskove** | /ˈkæs.koʊv/；卡斯考夫 | cask（密封木桶/容器）+ cove（小湾/安稳角落）；"把文件收进稳妥的容器" | GitHub 精确同名 0；三包仓库精确名均未命中；`.com` 与 `.dev` RDAP 均为 404；近名 Caskov Oy（芬兰科技服务公司，非软件品牌） | **低** | 推荐 |
| ④ | **Kistoro** | /kɪˈstɔːroʊ/；基斯托罗 | kist（英语/苏格兰语"箱子"）+ oro（意大利语"金"）→"金匣"；与归档/收纳有隐喻关联 | GitHub 精确同名 0；三包仓库精确名均未命中；`.com` 与 `.dev` RDAP 均为 404；存在同名主体 KISTORO LLC（美国加州，第三方实体库摘要） | **低-中**（同名非软件主体） | 可用 |
| ⑤ | **Pakkari** | /ˈpɑkːɑri/；帕卡里 | 芬兰语普通词，pakkari ≈ packer（打包者），与英文 pack 一眼可见 | GitHub 精确同名 0；三包仓库精确名均未命中；`.com` 与 `.dev` RDAP 均为 404 | **低-中**（普通词/描述性，显著性弱） | **有条件保留** |

> 说明：上表的"RDAP 404"仅表示 **2026-12-31 当日注册局无该域名记录**，不等于可注册；"三包仓库未命中"仅表示当日查询时无同名公开包，crates.io 的保留名/未发布包不可查。风险等级为初筛命中密度与品牌判断，不是法律结论。
>
> **首推 Tsummo**：两个字音节、拼写短、语义与"打包/收纳"相关、初筛噪声最低、`.com`/`.dev` 当日均无记录。若希望英文用户一眼看出 "pack"，则 ② Tuckvyn 与 ⑤ Pakkari 更直观；若强调"安全容器"的意象，③ Caskove 最贴切。

## 2. 为什么建议换掉 Kestrel

**结论：高风险，不建议保留。** 证据（2026-12-31 快照）：

1. **开发工具/服务器领域已有强品牌**：Microsoft ASP.NET Core 的 **Kestrel Web 服务器**是长期、广泛使用的官方组件（[Microsoft Learn](https://learn.microsoft.com/en-us/aspnet/core/fundamentals/servers/kestrel?view=aspnetcore-10.0)）。GitHub `Kestrel in:name` 共约 6,471 条，前 100 条中约 50 条为精确同名。
2. **同名文件管理器/桌面工具已出现，且有的支持归档**：
   - [Stolly345/kestrel](https://github.com/Stolly345/kestrel)（Rust + GTK4/libadwaita，GNOME 文件管理器，2026-10-26 创建，2026-12-10 最近推送）；
   - [malikrajat/kestrel](https://github.com/malikrajat/kestrel)（Rust，Windows 11/Linux 文件管理器，2026-12-18 创建）；
   - [RegulusArms/kes-c](https://github.com/RegulusArms/kes-c)（Ubuntu 文件管理器，代号 Kestrel；搜索摘要提及归档相关文档，未读原文）；
   - [sequester0/kestrel](https://github.com/sequester0/kestrel)（Rust 桌面数据库客户端）；
   - [twitter-archive/kestrel](https://github.com/twitter-archive/kestrel)（★2,747，已归档）及 [aspnet/KestrelHttpServer](https://github.com/aspnet/KestrelHttpServer)（★2,614，已归档）。
3. **包名被占**：crates.io [`kestrel`](https://crates.io/crates/kestrel)、npm [`kestrel`](https://www.npmjs.com/package/kestrel)（1.30.0，自托管 newsletter 客户端）、PyPI [`kestrel`](https://pypi.org/project/kestrel/)（0.9.2）、PyPI [`kestrel-explorer`](https://pypi.org/project/kestrel-explorer/)（文件管理器）均已存在。
4. **域名已注册**：`kestrel.com`（1994-03-12 注册，现属 Kestrel Group 航运代理）与 `kestrel.dev`（已注册，RDAP 到期 2027-10-15）均不可得。
5. **商标**：公开 web 摘要可见多件 KESTREL 商标记录（如注册号 3060395、3060392；具体类别需正式核查），官方 USPTO/EUIPO/CNIPA 未查。

> 结论：现有 Kestrel 仅作为**前期工作代号**保留在命名史料与历史记录注记中，不再作为正式产品名候选。用户已于 2026-12-31 选定 Tuckvyn，文档与标识已统一替换。

## 3. 推荐名逐项说明

### 3.1 Tsummo（首选）

- **读音与拼写**：/ˈtsʊmoʊ/，可近似读作"楚莫/苏莫"；6 个字母，2 个音节。`ts` 在中文、西语等部分语言中可能被读成近似 s/z，这是主要读音成本（评审提示）。
- **含义**：来自日语 包む/積む（tsumu，"包起来/叠放/装载"）的读音，双写 m 作品牌化区分；不是完全无来源的自造词。语义与归档工具"把文件收拢、叠放"自然相关。
- **初筛证据**：GitHub `in:name` total=1（`TsumMod` 为子串，非同名）；精确同名 0；crates.io/npm/PyPI 精确名无记录；`.com`/`.dev` RDAP 404（DNS 亦 NXDOMAIN）；web 仅见 SoundCloud 用户名与近名 TESTMO/STITCHMO/SUMMO；商标 web 摘要未见具体记录。
- **风险**：低。读音是唯一需要向用户解释的点，可配一句 slogan（如 "Tuck it in, keep it whole." 类意象）强化记忆。
- **建议**：优先进入正式商标检索（第 9/42 类）与域名注册。

### 3.2 Tuckvyn

- **读音与拼写**：/ˈtʌk.vɪn/，"塔克文"；7 个字母，2 个音节。
- **含义**：tuck（收拢、塞好、收进；英式 "tuck in" 还有"收好/安置"感觉）+ 自造后缀 -vyn，形成工具类产品的现代感。适合"收好文件、打包归档"的叙事。
- **初筛证据**：GitHub 精确同名 0；三包仓库精确名无记录；`.com`/`.dev` RDAP 404。**近名**：Tuckyn（食品市场 App，英国公司 TUCKYN LIMITED #16270790）、Toolvyn（`toolvyn.com`，Windows 离线 PDF/图像/视频工具）——均是近名而非同名，但可能带来搜索噪声。
- **风险**：低-中（近名混淆/搜索干扰）。
- **建议（已采用）**：用户已选定 Tuckvyn；固定拼写与大小写（Tuckvyn），并在官网/商店关键词中明确 "archive/压缩" 以区别于近名工具。

### 3.3 Caskove

- **读音与拼写**：/ˈkæs.koʊv/，"卡斯考夫"；7 个字母。
- **含义**：cask（密封的木桶/容器，安全保存）+ cove（小湾、避风角落）；"把文件锁进安全的小湾"，归档与安全意象最自然。
- **初筛证据**：GitHub 精确同名 0；三包仓库无记录；`.com`/`.dev` RDAP 404。**近名**：Caskov Oy（芬兰 Lohja，Business ID 3193150-2，2021 年成立，active，专业科技服务，非软件品牌）、Discord 群组 "The CasKove"。
- **风险**：低（存在异业近名公司，需在正式检索中确认类目）。
- **建议**：若品牌想强调"安全/私密归档"，Caskove 比 Tsummo 更直白；拼写较 Tsummo 稍长，可与短域名配合。

### 3.4 Kistoro

- **读音与拼写**：/kɪˈstɔːroʊ/，"基斯托罗"；7 个字母，3 个音节。
- **含义**：kist（英语/苏格兰语"箱子"；挪威/丹麦语 kiste）+ oro（意大利语"金"）→"金匣"，暗合金库/保险箱/封存的收纳感。
- **初筛证据**：GitHub `in:name` total=1（`dsh-memory-kistoro-plugin` 为子串，非同名），精确同名 0；三包仓库无记录；`.com`/`.dev` RDAP 404。**同名主体**：KISTORO LLC（美国加州 LLC，2018-10-01 成立，第三方实体库摘要，未查加州官方登记）；另有匈牙利 KISTÖRŐ Kft（在营，异拼）。
- **风险**：低-中（同名非软件公司；品牌与归档语义的关联不如 Tsummo 直接）。
- **建议**：可作有保留候选；若选它，需要做更正式的公司名/商标类目检索。

### 3.5 Pakkari（有条件）

- **读音与拼写**：/ˈpɑkːɑri/，"帕卡里"；7 个字母。
- **含义**：**芬兰语普通词**，pakkari ≈ packer（打包者），与英文 pack 同源；并非自造词。
- **初筛证据**：GitHub 精确同名 0（`mattbob/pakkari` 为 C 包近名，2★）；三包仓库无记录；`.com`/`.dev` RDAP 404；A 曾引 Pakkari Oy（已停业）与 `.fi` 个人持有页（本次未复测商业主体）。
- **风险**：低-中。**关键问题是对打包/归档软件属于描述性/弱显著性名称**，在芬兰/欧盟的商标显著性存在风险；适合做社区名或子品牌，不一定适合做主商标。
- **建议**：仅作为"接受显著性风险"的条件候选；若希望完全规避，第 5 位可换成备选 Tuckra 或 Bindlo（但二者 `.com` 已被注册，见下）。

## 4. 已淘汰/降级名称

### 4.1 明确不建议

| 名称 | 原因（2026-12-31 快照） |
|---|---|
| **Kestrel** | 见 §2；高风险，建议淘汰。 |
| **Foldvyn** | B 原列"低/首推"，但评审复核发现近名 **Foldyn** 是在营商业产品：[foldyn.co.uk](https://foldyn.co.uk/)（AI 印前/包装设计工具，QSTAR AI LTD，2026-10-20 上线）。与 Foldvyn 仅差一个字母、处于包装设计邻近领域，存在品牌混淆与搜索截流；风险上调为 **中-高**，移出最终名单。 |
| **Hakori** | 有俄罗斯商标 HAKORI №1158947（ООО «Анхел Трейдинг»）；GitHub 精确同名 2（[nanahara-7/hakori](https://github.com/nanahara-7/hakori)、[Thiahho/Hakori](https://github.com/Thiahho/Hakori)）；`.com` 已注册（2014-02-08）；另有 Apple Music 艺人、`hakori.vercel.app`。风险中-高，不推荐。 |
| **Packora** | 3 个在营同名产品（[packora.com](https://packora.com/) 包装、[packora.ai](https://www.packora.ai/) 电商 AI、pack-ora.cn 包装设计），GitHub 34 条子串命中。高风险。 |
| **Kistra** | [kistra.app](https://kistra.app/) 为 Windows 照片备份软件，且 KISTRA 商标注册号 5204846（web 摘要，类别未核）。高风险。 |
| **Casko** | [casko.app](https://casko.app/) 威士忌应用；印度 Class 9 商标摘要（Application 4271306）。中高。 |
| **Arkovi** | 与 RegEd "Arkovi" 社交媒体归档产品同名（在营，已收购）。中高。 |
| **Zippet** | [getzippet.com](https://getzippet.com/) 为 AI 书签管理器（存档/整理邻近）；`.dev` 已注册（2026-12-07）。中。 |
| **Packwren** | `packwren.com` 为在营压缩收纳袋品牌（packing cubes），同名 + 压缩意象重叠。中。 |

### 4.2 备选（域名 `.com` 已被注册；风险低-中）

- **Tuckra**：GitHub 精确同名 0（`tuckra/lootruns` 为 owner 匹配，0★）；三包仓库无记录；`.com` 2026-05-30 注册、`.dev` RDAP 404；近名 Tuckr（Rust dotfile 管理器）。如果只接受 `.dev`，可作第 5 位替代。
- **Bindlo**：GitHub 精确同名 0（近名 `bindlocal` 3★）；三包仓库无记录；`.com` 2026-04-15 注册（[bindlo.com](https://bindlo.com/) 为温州定制笔记本厂商，异业）、`.dev` RDAP 404；含 bind/bundle"装订成册"联想。
- **Kotelio**：GitHub 精确同名 0；三包仓库无记录；`.com` 已注册（2026-07-17 OVH，疑未建站）、`.dev` RDAP 404；芬兰语 kotelo（盒/壳）+ -io。
- **Caskyv**：三包仓库与 `.com`/`.dev` 均无记录，但拼读弱于 Caskove，仅作备用拼写。

### 4.3 第一批指定的 12 个东方/箱匣名（全部不建议作首选）

| 名称 | 主要冲突（摘要） | 风险 |
|---|---|---|
| Hako | crates/npm/PyPI 均有 hako；hako.md、hakoapp.co；HAKO GmbH US Reg 1506836 等 | 高 |
| Bako | 深圳巴科光电（bakoled.cn）；GitHub `Tiggy-Chan/bako` ★99；域名已注册 | 中高 |
| Kobako | crates `kobako` 0.27.0；`getkobako.com`；KOBAKO 商标（Kai Corp US Reg 3820287）；域名已注册 | 高 |
| Tebako | [tamatebako/tebako](https://github.com/tamatebako/tebako) ★450，单文件打包生态；tebako.org；TEBAKO 商标申请 | 高（同领域） |
| Tansu | crates/npm/PyPI 均有 tansu；[AmadeusITGroup/tansu](https://github.com/AmadeusITGroup/tansu) ★101；tansu.co SaaS | 高 |
| Furoshiki | npm/PyPI 均有；GitHub `shoes/furoshiki` ★36；日语通用词"風呂敷" | 高 |
| Tsutsumi | 日本珠宝 TSUTSUMI（tsutsumi.co.jp）；GitHub `Fuwn/tsutsumi` ★6（Nix 打包）；`.com` 已注册 | 中 |
| Nakami | 德国软件公司 nakami.de / nakami lounge GmbH；VN 商标 4-2018-35220、US 申请 90766647 | 高 |
| Hondana | hondana.io 漫画收藏 App；PyPI/npm hondana；HONDANA 商标申请遭异议 | 高 |
| Arkku | Arkku File Manager（桌面/Android 文件管理器）；域名已注册 | 高（同类） |
| Kirstu | 芬兰学校工时 SaaS kirstu.jydev.fi；Marimekko "Kirstu" 储物箱；域名已注册 | 中高 |

> 第一批 12 名的 `.com` 均已注册；其中 Tebako、Tsutsumi、Hondana、Kirstu 的 `.dev` 当日无记录，但这些名称均因同名软件、公司或商标记录而不建议。

## 5. 初筛方法与局限（必读）

- **已查**（2026-12-31）：
  - GitHub Search API `in:name`（子串匹配，含用户名/近似名）；评审员对短名单用仓库列表做了精确同名过滤（同时给出 total 与 exact）。
  - crates.io API、npm registry、PyPI JSON：**精确同名**查询（404 = 当日无同名公开包）。
  - `.com`：Verisign RDAP（`https://rdap.verisign.com/com/v1/domain/<name>.com`）；`.dev`：Google Registry RDAP（`https://pubapi.registry.google/rdap/domain/<name>.dev`）；并用 DNS NS 解析交叉核对。**404 = 当日注册局无记录，不是可注册结论**；可能有保留价、溢价、刚注册或隐私保护。
  - 通用 web 搜索（Bing/Exa/Keenable/Firecrawl 轮换；Tavily 多次 429、部分查询超时/降级）与商标关键词搜索（Justia/Trademarkia/BASE360/TSDR 索引摘要等）。
- **未查/受限**：
  - **官方 USPTO、EUIPO、CNIPA、UKIPO、WIPO 商标检索未做**（USPTO 新版为 JS 应用、Justia/Trademarkia 直连 403、EUIPO 连接失败）；本文所引商标均为公开网页摘要，**类别未逐件核实**。
  - 未系统核查 App Store / Google Play 全部同名、社交账号（X/微博/小红书/微信）、微信公众号/小程序、公司注册库全部记录。
  - 未查 `.cn/.io` 等其他 TLD、域名历史、WHOIS 历史、商标/域名抢注监控。
  - 未做正式 FTO、显著性/混淆可能性法律评估、目标市场语言含义审查。
- **术语约定**：
  - 本文一律避免"无冲突/无风险/FREE"；只写"本次初筛未发现同名"或"RDAP 404（当日无记录）"。
  - 风险等级是 **基于命中密度的初步判断**，不是法律风险评级。
  - GitHub `in:name` 的 total 是子串计数，不等于精确同名数；引用时同时看 exact。
  - 所有检索为 **2026-12-31 单日快照**，域名与包名状态随时变化。

## 6. 后续动作建议

1. **用户决策（已完成）**：用户于 2026-12-31 选定 **Tuckvyn**（初筛排序第二；初筛首选为 Tsummo）。
2. **正式检索**：委托商标代理/律师做目标市场（至少中国、美国、欧盟、英国、日本、韩国）第 9 类与第 42 类的商标检索；确认与现有在先权利不冲突；评估描述性/显著性。
3. **域名与账号**：在注册商**实查并购买** `.com`/`.dev`（或所需 TLD）；同步查并注册 GitHub、npm、crates、PyPI、应用商店与社交媒体账号。域名 RDAP 404 只说明当天无记录，不代表可购买价格。
4. **定名后统一更名（已完成，2026-12-31）**：本仓库文档、CLI 与标识已统一由 Kestrel/kestrel 替换为 Tuckvyn/tuckvyn，历史记录加更名注；固定英文拼写 Tuckvyn（非商标承诺）；图标与中文传播名待定；之后才进入实现。
5. **品牌资产**：为推荐名准备 2–3 个 slogan（如 Tsummo："Pack it. Keep it whole."；Caskove："Vault your files."），在正式检索通过前不投入大规模宣传。

## 7. 复核记录

- **独立评审员复核（2026-12-31）**：抽查 Tsummo、Pakkari、Kistoro、Tuckvyn、Foldvyn、Caskove，以及 Tuckra/Bindlo/Kotelio/Hakori/Kestrel；确认 Tsummo/Tuckvyn/Caskove/Kistoro 的精确同名 0、三包 404、`.com`/`.dev` RDAP 404；将 Foldvyn 降级为中-高（近名 Foldyn 在营）；将 Pakkari 定性为芬兰语普通词并列为条件候选；将 Kistoro 风险调整为低-中（同名 KISTORO LLC）；确认 Kestrel 淘汰。最终排序与本文 §1 一致。
- **已更正的初筛记录（不引用为最终结论）**：B 初筛报告误写 npm `kestrel` 404（实际 1.30.0）；A 初筛报告曾将 Kestrel 的 npm 列为 1.30.0（正确）；A 曾将 Kistoro 写为"无同名公司"（已补 KISTORO LLC）；A 曾将 Hakori 写为"无同名仓库"（实际 exact=2，风险不变，已出局）；A 将 Pakkari 标为"自创"（实为芬兰语普通词）。以上以本文为准。
- 初始筛查的完整临时报告：`C:\Users\Hillstone\AppData\Local\Temp\kestrel_name_screen\report-analyst-a-name.md`、`report-analyst-b-name.md`（仅作过程记录，非仓库文档）。
