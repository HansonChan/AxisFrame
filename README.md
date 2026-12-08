# AxisFrame

**中文** | [English](README_EN.md)

![AxisFrame 3D 设计工作台预览](axisframe.png)

AxisFrame 是一款面向 DIY 创客与轻量结构设计者的约束驱动 3D 设计工具。它把真实比例的光轴、连接件、轴承和层板带入同一个浏览器工作台，让不熟悉传统 CAD 的用户也能像搭积木一样完成结构方案，并生成可用于采购与装配的清单。

## 升级说明（2026-08-07）

- 修复 Option/Alt 拖拽复制卡顿，并修正十字夹智能连接的孔径与镜像轴向匹配，确保实体孔与光轴正确同轴。

## 升级说明（2026-08-06）

- 新增 2 寸丝杆刹车万向轮：轮径 Ø50 mm、轮宽 17 mm、安装高度 66 mm，顶部为 M8 × 20 mm 螺纹杆；双选后可将螺纹杆智能连接到轴向一致的 Ø8 mm 连接孔。
- 开发服务器现在可供同一局域网中的设备访问，同时保留本机 `127.0.0.1:5173` 入口；请勿直接暴露到公网。

## 升级说明（2026-07-28）

- 新增参数化同径万向夹，提供 Ø8、Ø10、Ø12 和 Ø15 四种库存规格，左右夹体可独立旋转，并支持连接、保存和 GLB 导出。
- 新增 360° 精密旋转盘、接近 45° 自动吸附，以及光轴两端的轴向移动箭头；长度手柄采用独立配色，便于区分缩放与移动操作。
- 新增按 BOM 规格、材质和数量自动编组的 3:4 白底组件排布图，可自适应放大组件预览并导出 PNG。
- 为设计器、组件编辑器和组件预览加入适配明暗背景的半透明模型轮廓；轮廓只用于显示，不会进入导出的制造几何。
- 参考图面板现在会按图片原始比例自适应；新建项目的首次自动保存会创建稳定的项目记录，并避免未命名项目重名。
- 移除不正确的 LM10 组件条目，并修复万向夹孔位附近的表面与轮廓显示。

## 主要功能

- 在浏览器中完成光轴框架、连接件与层板的 3D 组合设计，并用适配明暗背景的半透明轮廓辅助辨认模型外形。
- 使用内置组件库和结构模板快速起步，并按库存规格调整尺寸、材质、孔位、方向和万向夹独立角度。
- 通过智能参考线、连接端口、螺纹杆与孔配对、表面接触约束及整体尺寸调整辅助装配。
- 提供撤销/重做、复制、镜像、分组、爆炸图、参考图、多视角检查、精密旋转和光轴轴向移动等编辑能力。
- 实时检查连接关系、结构支撑与重力风险，并同步生成 BOM。
- 导出订单工作簿、项目 JSON，以及按规格和数量自动编组的 3:4 白底组件排布图；项目、模板与自动保存数据默认保存在当前浏览器。
- 支持中英文界面、明暗主题与响应式布局。

## 技术栈

React 19、TypeScript、Three.js、React Three Fiber、Vite 7 和 ExcelJS。应用为纯前端项目，不需要单独配置后端或数据库。

## 桌面版（Tauri 2）

从 [GitHub Releases](https://github.com/HansonChan/AxisFrame/releases) 下载对应安装包：

- macOS：Apple Silicon（M 系列，macOS 12+），选择 `*_aarch64.dmg`。
- Windows：Windows 11 x64，选择 `*_x64-setup.exe`。安装器已带 WebView2 离线运行时。

预览版可能没有正式代码签名或 Apple 公证，请以对应 Release 的说明为准。桌面版无需启动本地服务，项目和设置与浏览器版分别保存；可通过导入、导出项目 JSON 迁移。JSON、Excel、组件排布图 PNG 和 GLB 通过系统保存对话框导出。Codex Skill 仍在 Codex 内运行，生成的项目 JSON 也可导入桌面版。

从 0.1.1 起，打开 **创建** 即可离线使用四个内置结构模板：单层置物架、双层置物架、洞洞板支架、手办架。模板 JSON 随程序打包，不必手动导入；已有的本地模板仍单独保存。

自行构建时，先安装 [Tauri 2 的平台构建依赖](https://v2.tauri.app/start/prerequisites/)，然后在对应平台运行：

```bash
npm ci
# Apple Silicon Mac
npm run tauri -- build --target aarch64-apple-darwin --bundles dmg -- --locked
# Windows x64（Visual Studio C++ 构建工具）
npm run tauri -- build --target x86_64-pc-windows-msvc --bundles nsis -- --locked
```

安装包在 `src-tauri/target/<target>/release/bundle/`；运行 `npm run tauri -- dev` 可独立启动桌面开发版（需先释放 5173 端口）。[桌面构建工作流](.github/workflows/desktop.yml) 分别在原生 macOS 和 Windows runner 产出安装包，验证后再发布到 Release。

## 安装与运行

准备以下环境：

- Node.js `^20.19.0` 或 `>=22.12.0`
- npm
- 支持 WebGL 的现代桌面浏览器

克隆并安装依赖：

```bash
git clone https://github.com/HansonChan/AxisFrame.git
cd AxisFrame
npm ci
```

启动本地开发服务器：

```bash
npm run dev
```

然后可在本机访问 [http://127.0.0.1:5173](http://127.0.0.1:5173)。开发服务器同时监听局域网；同一网络中的设备可使用启动日志显示的 `Network` 地址访问，例如 `http://<本机局域网 IP>:5173`。请勿将开发服务器直接暴露到公网。

## 生产构建

```bash
npm run build
npm run preview
```

生产文件会生成在 `dist/`，预览服务默认使用本机地址。若要部署到静态托管平台，发布 `dist/` 目录即可。

## 用 Codex Skill 设计光轴结构

仓库内的 [`axisframe-diy-designer`](skills/axisframe-diy-designer/SKILL.md) 可把尺寸和使用需求转成可在 AxisFrame 编辑的结构方案，适合光轴置物架、支架和推车等。它是 Codex 的设计工作流，不是网页里的自动生成按钮。

1. 按上面的步骤克隆仓库并运行 `npm ci`，在 Codex 打开仓库根目录。本 Skill 的校验脚本需要 Node.js 22.18+ 和 Python 3.10+。
2. 在 Codex 指向 `skills/axisframe-diy-designer/SKILL.md`，例如：

   > 按 `skills/axisframe-diy-designer/SKILL.md` 设计一台 600 × 320 × 900 mm（宽 × 深 × 高）的双层落地置物架，每层约放 5 kg，想用木纹板。请推荐光轴直径并生成 AxisFrame 项目 JSON 和零件清单。

3. 回答影响方案的问题，例如尺寸是外径还是净空、载荷、摆放方式、光轴直径、层板和表面处理。有已确认的项目时，可附上原项目 JSON 并说明要修改的位置。
4. 在 AxisFrame 的 **创建 → 导入 JSON** 中选取生成的 `AxisFrame_*.json` 项目文件。配套设计说明包含零件清单、切料尺寸和装配顺序。`*.validation.json` 是工程校验输入，不能导入。

若 Codex 已发现此 Skill，也可用 `$axisframe-diy-designer` 调用。执行校验时仍需打开 AxisFrame 仓库，因为脚本会直接加载当前项目格式和组件规则。

开发者可在仓库根目录运行 Skill 的回归测试：

```bash
python3 -B -m unittest discover -s skills/axisframe-diy-designer/scripts -p test_validate_design.py
node --test skills/axisframe-diy-designer/scripts/test_validate_project_import.mjs skills/axisframe-diy-designer/scripts/test_validate_project_clearances.mjs
```

校验覆盖组件匹配、支撑关系、项目格式和模型干涉，不代表实物承重认证。采购或加工前应核实零件额定载荷、供应尺寸和安装条件。

## 项目结构

```text
AxisFrame/
├── src/             # 页面、3D 场景、编辑器和领域逻辑
├── src-tauri/       # Tauri 2 桌面窗口、导出权限和安装包配置
├── public/assets/   # 网页运行时使用的模型、图片与预览资源
├── skills/          # 光轴 DIY 设计 Skill、规则和校验脚本
├── index.html       # Web 入口
├── package.json     # 依赖与运行命令
└── vite.config.ts   # Vite 开发服务器配置
```

## 数据说明

AxisFrame 当前把项目数据保存在浏览器本地存储中。清除站点数据或更换浏览器前，请先导出项目 JSON 备份。导入的参考图片也会随项目快照保存在本地。

## 许可证

本项目采用 [MIT License](LICENSE)。
