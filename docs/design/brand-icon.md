# Tuckvyn 品牌图标规范

> 状态：v0.3 `Unreleased` 增补（2027-01-03）。母版与导出资产位于 `assets/branding/`，生成脚本为
> `scripts/build-icons.py`。本文记录设计理念、几何与色彩规格、资产清单、使用规范和桌面端集成方式。

![Tuckvyn 应用图标](../../assets/branding/png/tuckvyn-256.png)

## 设计理念

Tuckvyn 的图标把「T 字母」与「拉链」合成一个符号：**横向拉链构成 T 的横画，竖向拉头构成 T 的竖画，拉孔是负形**。

- **T**：Tuckvyn 的首字母，也是产品最简短的识别单位。
- **交错咬合链齿**：拉链是归档 / 压缩工具最直接的隐喻（zip），上下两排圆角链齿交错咬合在横画中间，
  留下一条 zigzag 的蓝色缝隙；这正是「压缩」发生的接缝。
- **拉头与拉孔**：拉头从横画垂到图标下部，末端为半圆，内部一个圆角长孔让它读作拉链头而不是普通笔画；
  拉孔透出底色高光，是小尺寸下的第二个识别点。
- **超椭圆轮廓 + 蓝色渐变**：squircle（超椭圆）圆角、左上高光、顶部内描边和柔和投影，符合桌面图标
  （尤其 macOS Big Sur 之后）的语言；蓝底白标与界面强调色 `#2563EB` 同族，传达可信、克制的工具感。
- **无文字、无第三方素材**：任何尺寸下不依赖字母以外的文字；不使用竞品名称、图标或字体。

设计取舍：v1 曾使用等宽竖槽式链齿，远看像虚线缝；定稿 v2 改为上下交错、真正「咬合」的链齿，512 px
下明确可读，24–32 px 仍保留链齿节奏，16 px 时退化为一条白色 T 与拉孔，由轮廓完成识别。

## 几何构造（母版 1024 × 1024）

母版 `assets/branding/tuckvyn-icon.svg`，`viewBox="0 0 1024 1024"`，画布透明，坐标均为逻辑像素：

| 元素 | 几何 |
| --- | --- |
| 蓝色超椭圆（squircle） | `M512 56 C926.5 56 968 97.5 968 512 C968 926.5 926.5 968 512 968 C97.5 968 56 926.5 56 512 C56 97.5 97.5 56 512 56 Z`；外接 56–968（912 × 912，占画布 89.1 %） |
| 顶部内描边 | 同一路径 `scale(0.979)` 绕中心缩放，3 px 描边 |
| T 横画（两排） | 圆角矩形 `x=176..848`，`y=272..334` 与 `y=366..428`，`rx=31`；裁切区域为 `x=176 y=272 w=672 h=156 rx=78` |
| 上排链齿（8 个） | `x = 183 + 90k`（183, 273, 363, 453, 543, 633, 723, 813），`y=318`，40 × 32，`rx=10` |
| 下排链齿（7 个） | `x = 228 + 90k`（228, 318, 408, 498, 588, 678, 768），`y=350`，40 × 32，`rx=10`；与上排在中线 y=350 交错咬合 |
| T 竖画（拉头） | `M412 420 H612 V700 A100 100 0 0 1 512 800 A100 100 0 0 1 412 700 Z` |
| 拉孔 | `x=480 y=600 w=64 h=128 rx=32`，填底色渐变 + 高光 + 下部阴影 |
| 投影 | 瓦片 `dy=12 std=14 #0F172A 26 %`；白色标记 `dy=12 std=14 #0F172A 28 %` |

链齿间距 90、齿宽 40、间隔 50；上下两排错开 45（半个间距）正好落在彼此齿间的空档，形成拉链。

## 色彩规格

| 令牌 | 值 | 用途 |
| --- | --- | --- |
| 瓦片渐变 `tile` | `#4F8EFF` 0 % → `#2563EB` 46 % → `#183AB2` 100 %（线性，140,88 → 892,960） | 蓝底，主色与 UI `ACCENT` 对齐 |
| 左上高光 `glow` | `#FFFFFF` 28 % → 5 % → 0（径向，中心 322,224） | 玻璃质感高光 |
| 下部阴影 `shade` | `#0B1B4D` 0 %（0.38 偏移）→ 34 %（y=968） | 让白标在下半部更突出 |
| 白色标记 `mark` | `#FFFFFF` 0 % / 62 % → `#DCE8FF` 100 %（y 272 → 800） | T 与拉链，底部微冷色收尾 |
| 内描边 `rim` | `#FFFFFF` 62 % → 18 % → 5 % | 1024 下 3 px 的顶部边缘高光 |
| 阴影色 | `#0F172A`（瓦片 26 %、标记 28 %） | 与 Slate 中性色同族 |

UI 设计令牌 `ACCENT = 0x2563eb`、`BASE_COLOR = BaseColor::Slate` 见 [UI 风格指南](ui-guidelines.md)；图标渐变
中段与强调色同值，保证应用图标、侧栏标志与主按钮是同一套蓝色。

## 小尺寸行为

- 16 px：链齿退化为横画上一条浅缝，主识别来自白色 T 轮廓 + 蓝色瓦片 + 拉孔。
- 24 / 32 px：链齿节奏可辨，拉孔仍可见；是 Windows 标题栏 / 任务栏的常见尺寸。
- 48 px 及以上：交错链齿、拉头半圆、拉孔高光与投影都清晰。
- 所有小尺寸均由 1024 px 母版以 Lanczos 预生成并提交，**不要临时从浏览器缩放 SVG 代替**，避免细齿
  在 16–32 px 出现灰边或锯齿。

## 资产清单（`assets/branding/`）

| 文件 | 规格 | 用途 |
| --- | --- | --- |
| `tuckvyn-icon.svg` | 1024 × 1024 矢量母版，透明底 | 设计源、导出源；不直接用于运行时 |
| `png/tuckvyn-{16,24,32,48,64,128,256,512,1024}.png` | RGBA、方形、透明背景 | Linux / 文档 / 运行时图标的栅格阶梯 |
| `tuckvyn.ico` | 7 帧：16, 24, 32, 48, 64, 128, 256（PNG 压缩帧） | Windows 可执行文件图标、资源管理器 |
| `tuckvyn.icns` | 11 个 PNG 块：`icp4/icp5/icp6`、`ic07..ic10`、`ic11..ic14`（含 @2x） | macOS 打包；画布 1024，母版缩至 926 居中，使瓦片约 824 px（约 80.5 %，对齐 macOS 图标网格） |

`.ico` / `.icns` 的每个尺寸都是独立栅格，不依赖系统缩放；`tuckvyn-256.png` 是当前桌面端窗口图标与
侧栏标志的嵌入源（见下）。

## 使用规范

**应当**

- 按目标尺寸选择对应栅格或容器（Windows 用 `.ico`，macOS 用 `.icns`，Linux / 应用内用对应 PNG）。
- 等比例缩放；背景可以是浅色、深色或品牌蓝（图标自带透明边距与投影）。
- 并排展示时由外部容器给出留白，不裁切母版自带的透明边距与投影。
- 保持「蓝底、白色 T、交错链齿、拉孔」四要素；要改设计先修改 SVG 母版，再跑脚本重新生成。

**不要**

- 拉伸、旋转、倾斜、镜像（会破坏上下链齿的咬合方向与拉头朝向）。
- 改色、去掉蓝底、去掉拉孔或投影、把链齿改成等宽竖槽。
- 在图标内添加文字、边框、徽章或额外阴影。
- 把 16 px 以下尺寸当作可读场景；最小使用尺寸为 16 px。

## 桌面端集成

- **窗口图标（运行时）**：`apps/tuckvyn-desktop/src/main.rs` 用
  `include_bytes!("../../../assets/branding/png/tuckvyn-256.png")` 嵌入 256 PNG，经
  `Bitmap::from_png`（`brand_bitmap()`）解码后传给 `Options::icon(brand_bitmap())`；
  `embedded_brand_icon_decodes_at_256` 单测校验资源可解码且为 256 × 256。
- **侧栏品牌区**：`DesktopApp::new` 解码一次并保存 `brand_icon: Bitmap`，`ui_sidebar` 中以
  `ui.image(&brand_icon).size(28, 28).alt("Tuckvyn 图标")` 展示，替换原先的 `FileArchive` 图标。
- **Windows 可执行文件图标**：`apps/tuckvyn-desktop/build.rs` 通过 `winresource 0.1.34`（仅在
  `cfg(windows)` 作为 build-dependency）把 `assets/branding/tuckvyn.ico` 编译进资源，并写入
  `FileDescription = "Tuckvyn Archive Manager"`、`ProductName = "Tuckvyn"`、
  `OriginalFilename = "tuckvyn-desktop.exe"`、`LegalCopyright = "Copyright (c) Tuckvyn contributors"`。
  非 Windows 构建的 `build.rs` 为空操作，窗口图标仍来自 PNG；`Cargo.lock` 仅新增 `winresource 0.1.34`（MIT）。
- 功能行为、CLI 与压缩格式能力不受影响；改动仅涉及桌面端图标与资料。

### 本地验证（Windows，2027-01-03）

- `cargo test -p tuckvyn-desktop --locked`：**83 passed / 0 failed**（含新增的 `embedded_brand_icon_decodes_at_256`）；
  无头冒烟继续生成 7 张截图，侧栏品牌区已渲染为应用图标（`target/desktop-smoke/manager-open.png`）。
- `cargo build -p tuckvyn-desktop --locked` 成功；exe 的 `VersionInfo` 显示上述四个字段与
  `FileVersion = 0.3.0-beta.1`；用 `ExtractAssociatedIcon` 抽取到 32 × 32 图标并目视确认为蓝底白色 T
  （样张 `target/branding/exe-icon-extracted.png`，不入库）。
- 导出物校验：ICNS 容器长度 / 块类型 / PNG 签名和 Pillow 回读的 11 个 representation；ICO 回读的 7 个帧尺寸；
  PNG 阶梯的尺寸、RGBA 与透明度（角 alpha 0、中心 alpha 255）。

### 未验证项

- macOS 上 `.icns` 在 Finder、Dock 与应用程序切换器中的实际呈现（本环境仅做容器与 PNG 块的结构校验）。
- Linux 桌面环境的图标主题安装（`.desktop` 的 Icon= 指向与 hicolor 主题目录）；当前仓库只提供 PNG 资产，
  v0.3 的 Shell 集成未消费该文件。
- 实际窗口标题栏 / 任务栏图标在运行中窗口上的截图确认（已传入 `Options::icon`，exe 资源也已抽取验证）。
- 高 DPI 缩放下 28 px 侧栏图像的清晰度（依赖 CPUI 缩放，未做逐像素对比）。

## 再生成

```powershell
# 从已提交的 assets/branding/png/tuckvyn-1024.png 重新派生所有 PNG、ICO、ICNS
python scripts/build-icons.py

# 先由 Edge / Chrome / Chromium（无头）把 SVG 母版渲染回 1024 PNG，再派生
python scripts/build-icons.py --render-svg
```

- 依赖 Pillow；`--render-svg` 需本机有 Chromium 系浏览器（可用 `TUCKVYN_BROWSER` 指定路径）。
  无浏览器且缺少 1024 栅格时脚本会给出明确报错。
- 步骤：SVG 以 1024 × 1024、透明底无头渲染 → 校验角落 alpha 0 / 中心 alpha 255 → Lanczos 生成 9 档 PNG →
  ICO 7 帧（PNG 压缩）→ ICNS（母版缩至 926 居中后生成 11 块）→ 校验 ICO / ICNS 结构。
- 脚本只写入 `assets/branding/`；不修改源码或构建配置。
