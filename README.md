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
- **Windows**　安装程序和便携版中的可执行文件均未签名，系统可能显示“未知发布者”或 SmartScreen 提醒。

请核对 [SHA-256 校验值](https://github.com/HansonChan/AxisFrame/releases/download/v0.8.19/SHA256SUMS.txt)。校验值一致只说明文件与发布版本相符。来源不明、校验不符或系统报告恶意软件时，请停止安装。 [查看校验步骤和首次打开说明](https://hansonchan.github.io/AxisFrame/#signing)

在下载目录中打开终端，将命令里的 `文件名` 换成包含扩展名的实际文件名。Mac 使用 `shasum -a 256 "文件名"`，Windows 在 PowerShell 中使用 `Get-FileHash -LiteralPath "文件名" -Algorithm SHA256`。

[![AxisFrame 2.0](docs/studio.webp)](https://hansonchan.github.io/AxisFrame/#preview)

[下载双层板示例](https://hansonchan.github.io/AxisFrame/sample.axisframe) · [查看对应的 Excel 清单和孔位图](https://hansonchan.github.io/AxisFrame/sample.xlsx)

## 从一个双层架开始

1. 从模板创建，或打开 [示例工程](examples/双层贯穿与间距.axisframe)。拖入光轴和连接件，用「连接全部」连接匹配的孔。
2. 通过「矩形排列」复制支撑。在「属性」里设置层板尺寸、材质和离地高度，用「层板定位」调整净空。
3. 光轴穿过层板时，检查孔径增加量，批量打孔。导出 Excel 查看采购汇总、零件明细、孔位和尺寸图。加工前请复核缩放比例、孔位和余量。

`.axisframe` 是可继续编辑的工程文件，保留零件、尺寸、孔位和连接关系。安装 macOS 或 Windows 版后，双击 `.axisframe` 工程文件即可打开。若系统已设置其他默认应用，请右键选择「打开方式」中的 AxisFrame 2.0。Windows 便携版不会注册文件关联。

旧版 JSON 备份可用「打开」导入，请另存新文件并保留原备份。旧网页版本保存在 [归档分支](https://github.com/HansonChan/AxisFrame/tree/archive/axisframe-web-v1)。

## 装配操作

在「创建 → 公共模板」中可直接选用洞洞板支架、大行自行车架、三层置物架、桌面双层架或落地书架。模板随客户端提供，离线可用，每次创建都会打开独立副本。自己保存的模板仍在「我的模板」中。

选中画布上的零件后，在右侧「属性」里直接操作。拖动旋转圆环可绕 X、Y、Z 轴旋转，右键菜单提供 ±45° 和 ±90° 快捷旋转。

单选光轴或连接件后，在「属性」顶部、右键菜单或「操作 → 翻转与旋转」中使用快捷旋转。悬停角度按钮，画布会显示转向和旋转后的样子。移开即还原，点击一次转一步，可连续点击或撤销。光轴绕自身中点沿 X、Y、Z 轴旋转。连接件接入一根光轴时，转轴自动对准这根光轴的中心线。若已有连接会因此脱开，软件会保留原位并提示。

画布在所有角度都使用平行投影，同样大小的零件不会因为远近而改变显示比例。在画布空白处拖动，可连续转过顶部和底部。按 `0` 重置视角，`1`、`2`、`3` 分别切换到正视、侧视、顶视。

在「设置 → 常规 → 画布」里可以切换视角转动方向。默认的「正向」与旧版相反，选择「反向（旧版）」可恢复原来的操作。装配画布和打孔 3D 预览共用此设置，重启后保留。平移、缩放和零件旋转不受影响。

拖动层板或洞洞板的边缘、光轴的端点，或在属性中拖动尺寸值时，最终尺寸会吸附到最近的整毫米。点击数值仍可输入小数。洞洞板的规则孔已连接光轴时，按孔距调整以保留连接。

### 编组吸附与多选对齐

- 选中两个零件，画布会在它们之间自动标出 X、Y、Z 三个方向的边缘间距（毫米）。标尺随视角和零件位置更新。在画布底部的「展示 → 显示间距」中可开关标尺，软件会记住选择。此开关与「标注尺寸」相互独立。投影相接或重叠的方向显示 0。
- 开启智能吸附，拖动编组或多选的零件。光轴靠近组外匹配的空孔，或组内的空孔靠近组外光轴时，整组一起吸附。拖动过程中按住 Option（Windows 用 Alt）可临时暂停吸附。
- 多选后右键点选中的零件，按 X、Y、Z 轴选择两侧或居中对齐。最后选中的零件或编组保持原位，其他编组按整体外轮廓对齐。多选平行的独立光轴还可以「对齐并等长」。

### 整体尺寸

多选或全选后，打开「属性 → 整体尺寸」。默认只改输入的方向。例如把架子加宽 100 mm，贯穿左右的横杆和层板加长 100 mm，两侧立杆和连接件各向外移动 50 mm。底面中心保持不动。

连接件尺寸、轴径、板厚和孔径保持不变，安装孔按调整前最近的板角保留边距。「保持宽高深比例」和多选缩放手柄也遵循这条规则。若空间不足或会断开连接，整次调整不生效。

### 洞洞板尺寸与安装孔

在「移动」模式下单选未锁定的洞洞板，拖动边缘中点的橙色方块即可调整长宽。对边固定，板厚、孔距和安装孔到板角的距离不变。规则孔已连接光轴时，拖动会按孔距逐格调整。若会断开连接，改用多选后的「整体尺寸」。

选中洞洞板，在「属性」里输入长度、宽度和厚度。下方的「规则孔阵」可分别调整孔径、孔距和边距，每块板最多 1600 个规则孔。

在「打孔」里点击板面添加安装孔，或选择「按光轴打孔」。俯视图的「四角打孔」会预览四个直径 6 mm 的通孔，孔心距相邻两边各 12 mm。可逐孔调整，点「应用打孔」后生效。灰色孔阵保留，安装孔在 Excel 孔位表和尺寸图中单独标注。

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

## 检查更新（0.8.17 起）

打开「设置 → 软件更新」可以立即检查更新，也可以关闭自动检查。旧版入口为「工程 → 检查更新」。默认在启动时和持续运行期间每 24 小时向 GitHub 查询[最新正式版](https://github.com/HansonChan/AxisFrame/releases/latest)，不发送工程内容。发现新版会显示提示条，可查看发布页或稍后提醒。下载和安装由你决定。GitHub 接口限流或不可用时，会自动从项目的官方发布页核对版本。两种方式都失败时，后台检查不会弹窗，可在设置里重试或直接打开发布页。使用更早版本的用户请先手动升级到 0.8.17 或更高版本。

## 本机 MCP 助手

在「设置 → MCP」开启服务，点击「复制接入说明」，把说明发给本机助手。核对双方显示的六位请求码，再点「确认配对」。确认后自动返回画布。服务只监听本机 `127.0.0.1:8765/mcp`，使用 Streamable HTTP。首次配对需要助手支持本机请求和安全保管密钥。不要在聊天中粘贴密钥。

- 授权持续有效，助手可以查看和编辑当前画布，切换工程后仍可访问。使用云端模型的助手可能会把工程内容发给模型。关闭服务可以暂停访问，「取消配对」会撤销对应助手的权限。
- 支持模板、零件增删、尺寸与材质、旋转、对齐、装配、打孔、编组、阵列、测量、视角、检查和导出。配对后新建工程、保存新文件和导出不再弹窗。新建前自动保留恢复点。截图、列出或打开其他工程、恢复、覆盖及删除仍需确认。同名导出不会被覆盖。工程文件和导出分别使用应用数据目录中的 `Projects` 和 `Exports`。
- 修改已保存的工程时先转为草稿。用 ⌘Z 或 Ctrl+Z 撤销一次编辑，批量事务只占一步。重启后可在「设置 → MCP → 查看恢复点」恢复最近 30 次修改前的画布。视角、显示选项和已导出的文件不随工程撤销。
- 助手应先读 `get_scene`，编辑时带上 `expected_revision`。多步操作可通过 `transaction` 预览后提交或取消，任何一步失败都不会提交。请求超时先读回画布，再决定是否重试。

## 开发与打包

使用 Rust 1.93 或更高版本，界面基于 egui，渲染使用 wgpu。运行 `cargo run --locked --release`。

- macOS 需要 Xcode 命令行工具。运行 `cargo test --release --locked --all-targets` 和 `./scripts/package-macos.sh`。再运行 `./scripts/package-dmg.sh`，从 PKG 中提取同一份应用制作 DMG。
- Windows x64 需要 MSVC、Windows SDK 和 Inno Setup 6。在 PowerShell 运行 `./scripts/package-windows.ps1`。图形界面回归测试依赖 Mac 的 Metal 环境。 运行 `./scripts/package-windows.ps1 -Portable` 可生成带独立 Data 目录的免安装 ZIP。

安装包生成在 `dist/`。项目采用 [MIT 许可](LICENSE)，思源黑体遵循 [SIL OFL](assets/fonts/SourceHanSans-LICENSE.txt)。
