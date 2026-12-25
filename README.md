# AxisFrame 2.0

[English](README_EN.md) · [软件主页](https://hansonchan.github.io/AxisFrame/) · [版本记录](https://github.com/HansonChan/AxisFrame/releases)

用光轴、连接件和层板设计置物架。直接在电脑上搭建模型、调整尺寸、检查孔位，再导出采购清单和板材尺寸图。无需账号或本地服务器。

## 下载安装 · [0.8.19](https://github.com/HansonChan/AxisFrame/releases/tag/v0.8.19)

本页与[官网](https://hansonchan.github.io/AxisFrame/#download)自动同步 GitHub 正式版。四个安装包和校验文件齐全后，下载链接才会更新。[查看最近三个版本](https://hansonchan.github.io/AxisFrame/#history)

| 系统 | 安装包 | 安装位置 |
| --- | --- | --- |
| macOS · Apple M 芯片 | [下载 DMG](https://github.com/HansonChan/AxisFrame/releases/download/v0.8.19/AxisFrame-0.8.19-macOS-arm64.dmg) · [下载 PKG](https://github.com/HansonChan/AxisFrame/releases/download/v0.8.19/AxisFrame-0.8.19-macOS-arm64.pkg) | 应用程序 → AxisFrame 2.0 |
| Windows · x64 | [下载 EXE](https://github.com/HansonChan/AxisFrame/releases/download/v0.8.19/AxisFrame-0.8.19-Windows-x64-Setup.exe) | 当前用户的开始菜单 |
| Windows · x64 便携版 | [下载 ZIP](https://github.com/HansonChan/AxisFrame/releases/download/v0.8.19/AxisFrame-0.8.19-Windows-x64-Portable.zip) | 完整解压后运行 AxisFrame.exe |

**网盘下载**　[百度网盘（提取码 gj48）](https://pan.baidu.com/s/15srqefgmg0rfBHy9vHzwfg?pwd=gj48) · [夸克网盘（提取码 42DM）](https://pan.quark.cn/s/2e0b76607c81?pwd=42DM)

Mac 上打开 DMG，将 AxisFrame 2.0 拖到 Applications 文件夹，或使用 PKG 按向导安装。两种方式任选一种。

Windows 便携版请解压到可写文件夹。工程默认保存在 `Data/Projects`，设置、模板和自动保存也在 `Data` 里。换电脑前请退出软件并复制整个文件夹，升级前备份 Data。另存到外部的文件要单独复制。

升级前请保存工程并退出应用。

### 签名与首次打开

- **Mac**　应用采用临时签名（ad hoc），无法验证开发者身份。DMG 和 PKG 均未签名，未经过 Apple 公证。
- **Windows**　安装程序和便携版中的可执行文件 均未签名，系统可能显示“未知发布者”或 SmartScreen 提醒。

请核对 [SHA-256 校验值](https://github.com/HansonChan/AxisFrame/releases/download/v0.8.19/SHA256SUMS.txt)。校验值一致只说明文件与发布版本相符。来源不明、校验不符或系统报告恶意软件时，请停止安装。 [查看校验步骤和首次打开说明](https://hansonchan.github.io/AxisFrame/#signing)

[![AxisFrame 2.0](docs/studio.webp)](https://hansonchan.github.io/AxisFrame/#preview)

[下载双层板示例](https://hansonchan.github.io/AxisFrame/sample.axisframe) · [查看对应的 Excel 清单和孔位图](https://hansonchan.github.io/AxisFrame/sample.xlsx)

## 从一个双层架开始

1. 从模板创建，或打开 [示例工程](examples/双层贯穿与间距.axisframe)。拖入光轴和连接件，用「连接全部」连接匹配的孔。
2. 通过「矩形排列」复制支撑。在「属性」里设置层板尺寸、材质和离地高度，用「层板定位」调整净空。
3. 光轴穿过层板时，检查孔径增加量，批量打孔。导出 Excel 查看采购汇总、零件明细、孔位和尺寸图。加工前请复核缩放比例、孔位和余量。

工程保存为 .axisframe 文件。旧版 JSON 备份可用「打开」导入，请另存新文件并保留原备份。旧网页版本保存在 [归档分支](https://github.com/HansonChan/AxisFrame/tree/archive/axisframe-web-v1)。

## 0.8.18 装配操作

点击「创建」可新建空白工程或使用模板。选中画布上的零件后，在右侧「属性」里直接操作。拖动旋转圆环可绕 X、Y、Z 轴旋转，右键菜单提供 ±45° 和 ±90° 快捷旋转。

### 编组吸附与多选对齐

- 开启智能吸附，拖动编组或多选的零件。光轴靠近组外匹配的空孔，或组内的空孔靠近组外光轴时，整组一起吸附。拖动过程中按住 Option（Windows 用 Alt）可临时暂停吸附。
- 多选后右键点选中的零件，按 X、Y、Z 轴选择两侧或居中对齐。最后选中的零件或编组保持原位，其他编组按整体外轮廓对齐。多选平行的独立光轴还可以「对齐并等长」。

### 层板打孔

选中一个孔，横向和纵向尺寸默认从最近的板角量到孔心。拖过中线时，测量基准自动切换。也可以为当前孔临时指定板角或中心。导出的孔位表和尺寸图始终按每个孔最近的板角标注。

### 三孔直角连接件

在「连接件」中搜索「三孔」或「转角」，右键选孔径，添加后也可以在「属性」中更改。中孔穿过立柱，两侧横杆分别从端部插入。开启吸附后，选中接头，选好轴向，点击同直径光轴即可接入对应的空孔。绕立柱每旋转 90° 可切换到另一个转角方向。

| 孔径 (mm) | 外形长 × 宽 × 厚 (mm) | 模型侧孔深度 (mm) | 紧定螺丝 |
| --- | --- | --- | --- |
| 4、6、8 | 25 × 25 × 15 | 10 | M4 × 5，3 颗 |
| 10、12 | 30 × 30 × 20 | 10 | M4 × 5，3 颗 |
| 14、16 | 40 × 40 × 25 | 15 | M5 × 5，3 颗 |
| 18、20 | 45 × 45 × 30 | 15 | M5 × 5，3 颗 |

孔径、外形和螺丝参考[淘宝 FA 岩田工厂 L 型三孔夹](https://item.taobao.com/item.htm?id=844464298790)。商家未标注侧孔深度，模型按横杆插到中央方块外壁计算，螺孔及圆角简化。按实际接头复核插入深度后再下料。

## 检查更新（0.8.17 起）

在「工程 → 检查更新」里可以立即查询，也可以关闭自动检查。默认在启动时和持续运行期间每 24 小时向 GitHub 查询[最新正式版](https://github.com/HansonChan/AxisFrame/releases/latest)，不发送工程内容。发现新版会显示提示条，可查看发布页或稍后提醒。下载和安装由你决定。自动检查遇到网络问题不会弹窗，手动检查可以重试。使用更早版本的用户请先手动升级到 0.8.17 或更高版本。

## 开发与打包

使用 Rust 1.93 或更高版本，界面基于 egui，渲染使用 wgpu。运行 `cargo run --locked --release`。

- macOS 需要 Xcode 命令行工具。运行 `cargo test --release --locked --all-targets` 和 `./scripts/package-macos.sh`。再运行 `./scripts/package-dmg.sh`，从 PKG 中提取同一份应用制作 DMG。
- Windows x64 需要 MSVC、Windows SDK 和 Inno Setup 6。在 PowerShell 运行 `./scripts/package-windows.ps1`。图形界面回归测试依赖 Mac 的 Metal 环境。 运行 `./scripts/package-windows.ps1 -Portable` 可生成带独立 Data 目录的免安装 ZIP。

安装包生成在 `dist/`。项目采用 [MIT 许可](LICENSE)，思源黑体遵循 [SIL OFL](assets/fonts/SourceHanSans-LICENSE.txt)。
