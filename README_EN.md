# AxisFrame

[中文](README.md) | **English**

![AxisFrame 3D design workspace preview](axisframe.png)

AxisFrame is a constraint-driven 3D design tool for DIY makers and lightweight structural projects. It brings real-scale linear shafts, connectors, bearings, and panels into a single browser-based workspace, helping people without traditional CAD experience build understandable, editable structures and turn them into practical procurement and assembly plans.

## What's New (2026-08-07)

- Fixed Option/Alt-drag duplication lag and corrected cross-clamp bore-size and mirrored-axis matching so the physical bore aligns with the shaft.

## What's New (2026-08-06)

- Added a 2-inch threaded-stem brake caster with a Ø50 mm × 17 mm wheel, 66 mm installed height, and an M8 × 20 mm top stem. Pair selection can smart-connect the stem to an axis-aligned Ø8 mm connector bore.
- The development server is now available to devices on the same LAN while retaining the local `127.0.0.1:5173` entry point. Do not expose it directly to the public internet.

## What's New (2026-07-28)

- Added a parametric equal-bore swivel clamp in Ø8, Ø10, Ø12, and Ø15 stock variants. Its two clamp halves rotate independently and remain compatible with connections, project persistence, and GLB export.
- Added a precise 360° rotation dial, near-45° snapping, and shaft-axis movement arrows at both shaft endpoints. Length handles now use a distinct color treatment so resizing and translation are easy to distinguish.
- Added a 3:4 white-canvas component layout grouped automatically by BOM specification, material, and quantity, with adaptive preview fitting and PNG export.
- Added semi-transparent model contours across the designer, component editor, and component previews for light and dark backgrounds. Contours are display-only and are excluded from exported manufacturing geometry.
- Reference-image panels now adapt to each image's natural aspect ratio. A newly created project's first auto-save now creates a stable project record and avoids duplicate untitled names.
- Removed the incorrect LM10 catalog entry and corrected surface and contour artifacts around the swivel clamp bores.

## Key Features

- Design 3D structures made from linear shafts, connectors, bearings, and panels directly in the browser, with semi-transparent model contours that remain legible on light and dark backgrounds.
- Start quickly with a built-in component library and structural templates.
- Adjust dimensions, materials, hole positions, orientations, stock variants, and independent swivel-clamp angles with parametric controls.
- Assemble parts with smart guides, connection ports, threaded-stem/bore mating, surface-contact constraints, and overall dimension controls.
- Edit efficiently with undo and redo, copy, mirror, grouping, exploded views, reference images, multiple camera views, precise rotation, and shaft-axis movement.
- Check connection validity, structural support, and gravity-related risks while keeping the bill of materials in sync.
- Export order workbooks, project JSON backups, and 3:4 white-canvas component layouts grouped by specification and quantity.
- Save projects, reusable templates, and auto-save snapshots locally in the browser.
- Use the interface in Chinese or English, with light and dark themes and responsive layouts.

## Technology

AxisFrame is built with React 19, TypeScript, Three.js, React Three Fiber, Vite 7, and ExcelJS. It is a client-side web application and does not require a separate backend or database.

## Desktop App (Tauri 2)

Download the installer for your platform from [GitHub Releases](https://github.com/HansonChan/AxisFrame/releases):

- macOS: Apple Silicon (M-series, macOS 12+), `*_aarch64.dmg`.
- Windows: Windows 11 x64, `*_x64-setup.exe`. The installer includes the offline WebView2 runtime.

Preview builds may lack production code signing or Apple notarization; check the release notes. The desktop app does not require a local server. It stores projects and settings separately from the browser app, and project JSON import/export can move projects between them. JSON, Excel, component-layout PNG, and GLB exports use the native save dialog. The Codex skill still runs inside Codex; its project JSON can also be imported into the desktop app.

Starting in 0.1.1, open **Create** to use four built-in templates offline: Single-tier shelf, Two-tier shelf, Pegboard stand, and Display shelf. The template JSON ships with the app and does not need to be imported. Existing personal templates remain stored separately.

To build locally, install the [Tauri 2 platform prerequisites](https://v2.tauri.app/start/prerequisites/) and run the corresponding command on each platform:

```bash
npm ci
# Apple Silicon Mac
npm run tauri -- build --target aarch64-apple-darwin --bundles dmg -- --locked
# Windows x64 (Visual Studio C++ Build Tools)
npm run tauri -- build --target x86_64-pc-windows-msvc --bundles nsis -- --locked
```

Installers are written to `src-tauri/target/<target>/release/bundle/`. Use `npm run tauri -- dev` to start desktop development (port 5173 must be available). The [desktop build workflow](.github/workflows/desktop.yml) produces installers on native macOS and Windows runners for verification before publishing a release.

## Requirements

- Node.js `^20.19.0 || >=22.12.0`
- npm
- A modern desktop browser with WebGL support

## Installation

Clone the repository and install the locked dependencies:

```bash
git clone https://github.com/HansonChan/AxisFrame.git
cd AxisFrame
npm ci
```

Start the local development server:

```bash
npm run dev
```

Open [http://127.0.0.1:5173](http://127.0.0.1:5173) locally. The development server also listens on the LAN, so devices on the same network can use the `Network` address shown in the startup log, for example `http://<local LAN IP>:5173`. Do not expose the development server directly to the public internet.

## Production Build

```bash
npm run build
npm run preview
```

The production bundle is generated in `dist/`. To deploy AxisFrame to a static hosting service, publish the contents of that directory.

## Design with the Codex Skill

The bundled [`axisframe-diy-designer`](skills/axisframe-diy-designer/SKILL.md) turns dimensions and practical requirements into an editable AxisFrame design for shaft-based shelves, stands, and carts. It runs in Codex, not as a generation button in the web editor.

1. Clone the repository and run `npm ci` as above, then open the repository root in Codex. The skill's validation scripts require Node.js 22.18+ and Python 3.10+.
2. Point Codex at `skills/axisframe-diy-designer/SKILL.md`, for example:

   > Use `skills/axisframe-diy-designer/SKILL.md` to design a 600 × 320 × 900 mm (width × depth × height) two-tier floor shelf for about 5 kg per tier, with wood-grain panels. Recommend a shaft diameter and generate an AxisFrame project JSON and a bill of materials.

3. Answer the questions that affect the design, such as outer limits versus usable clearance, load, placement, shaft diameter, panel material, and finish. To revise an existing project, attach its project JSON and specify what should change.
4. In AxisFrame, select **Create → Import JSON** and choose the generated `AxisFrame_*.json` project file. The design notes include a bill of materials, cut lengths, and assembly order. A `*.validation.json` file is input to the engineering checks and cannot be imported.

If Codex has already discovered the skill, invoke it with `$axisframe-diy-designer`. Keep the AxisFrame repository open when running the checks, since the scripts load the checked-out project schema and component rules.

Developers can run the skill's regression tests from the repository root:

```bash
python3 -B -m unittest discover -s skills/axisframe-diy-designer/scripts -p test_validate_design.py
node --test skills/axisframe-diy-designer/scripts/test_validate_project_import.mjs skills/axisframe-diy-designer/scripts/test_validate_project_clearances.mjs
```

The checks cover fit, support topology, project format, and modeled interference. They do not certify physical load capacity. Confirm part ratings, available stock, and installation conditions before purchasing or cutting material.

## Project Structure

```text
AxisFrame/
├── src/             # Pages, 3D scenes, editor behavior, and domain logic
├── src-tauri/       # Tauri 2 desktop window, export permissions, and packaging
├── public/assets/   # Runtime models, images, and preview assets
├── skills/          # Shaft DIY design skill, references, and validation scripts
├── index.html       # Web entry point
├── package.json     # Dependencies and runtime commands
└── vite.config.ts   # Vite development server configuration
```

## Local Data

AxisFrame currently stores projects in the browser's local storage. Export a project JSON backup before clearing site data or moving to another browser. Imported reference images are also saved as part of the local project snapshot.

## License

AxisFrame is licensed under the [MIT License](LICENSE).
