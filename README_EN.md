# AxisFrame 2.0

[中文](README.md) · [Website](https://hansonchan.github.io/AxisFrame/) · [Release history](https://github.com/HansonChan/AxisFrame/releases)

Design shelving and workbenches with 2020 aluminium profiles, shafts and panels. Assemble the model, adjust dimensions and check hole positions on your computer, then export a shopping list, dimensioned panel drawings and a step-by-step assembly manual. No account or local server required.

## Download and install · [0.8.25](https://github.com/HansonChan/AxisFrame/releases/tag/v0.8.25)

This page and the [website](https://hansonchan.github.io/AxisFrame/#download) sync with stable GitHub Releases once all four packages and the checksum file are available. [See the last three releases](https://hansonchan.github.io/AxisFrame/#history).

| Platform | Installer | Where to find the app |
| --- | --- | --- |
| macOS · Apple M-series | [Download DMG](https://github.com/HansonChan/AxisFrame/releases/download/v0.8.25/AxisFrame-0.8.25-macOS-arm64.dmg) · [Download PKG](https://github.com/HansonChan/AxisFrame/releases/download/v0.8.25/AxisFrame-0.8.25-macOS-arm64.pkg) | Applications → AxisFrame 2.0 |
| Windows · x64 | [Download EXE](https://github.com/HansonChan/AxisFrame/releases/download/v0.8.25/AxisFrame-0.8.25-Windows-x64-Setup.exe) | Current user’s Start menu |
| Windows · x64 Portable | [Download ZIP](https://github.com/HansonChan/AxisFrame/releases/download/v0.8.25/AxisFrame-0.8.25-Windows-x64-Portable.zip) | Extract the entire folder and run AxisFrame.exe |

**Download mirrors**　[Baidu Netdisk (code gj48)](https://pan.baidu.com/s/15srqefgmg0rfBHy9vHzwfg?pwd=gj48) · [Quark Drive (code 42DM)](https://pan.quark.cn/s/2e0b76607c81?pwd=42DM)

On a Mac, open the DMG and drag AxisFrame 2.0 into Applications, or run the PKG installer. Choose one method.

For Windows Portable, extract the ZIP to a writable folder. Projects default to `Data/Projects`. Settings, templates and drafts stay under `Data`. Quit and copy the entire folder when moving to another PC. Back up Data before upgrades. Copy files saved elsewhere separately.

Save and quit before updating.

### Signing and first launch

- **Mac** uses an ad hoc signature for the app. It does not verify the developer’s identity. The DMG and PKG are unsigned and have not been notarized by Apple.
- **Windows** Setup and AxisFrame.exe in the portable ZIP are unsigned. You may see “Unknown publisher” or a SmartScreen warning.

Compare the downloaded file against [SHA256SUMS.txt](https://github.com/HansonChan/AxisFrame/releases/download/v0.8.25/SHA256SUMS.txt). A match confirms that the file matches the release. Stop if the source is uncertain, the hash differs or the system reports malware.

In the download folder, replace `filename` with the full file name and run `shasum -a 256 "filename"` in Terminal on Mac or `Get-FileHash -LiteralPath "filename" -Algorithm SHA256` in PowerShell on Windows.

[![AxisFrame 2.0](docs/studio.webp)](https://hansonchan.github.io/AxisFrame/#preview)

[Download the two-panel sample](https://hansonchan.github.io/AxisFrame/sample.axisframe) · [View the matching Excel parts list and drawings](https://hansonchan.github.io/AxisFrame/sample.xlsx)

## Start with a two-tier shelf

1. Pick a template or open the [sample project](examples/双层贯穿与间距.axisframe). Drag in shafts and connectors, then connect all matching holes.
2. Duplicate the supports in a rectangular array. Set panel dimensions, material and height in Properties, then position the panels to adjust clearance.
3. Where shafts cross panels, review the diameter allowance and drill the holes together. Export Excel for a purchase summary, parts, hole locations and drawings. Check scale, hole positions and allowances before fabrication.

An `.axisframe` file is an editable project that preserves parts, dimensions, holes and connections. After installing AxisFrame on macOS or Windows, double-click a `.axisframe` project to open it. If another app is the default, right-click the file and choose AxisFrame 2.0 under Open With. The Windows portable edition does not register file associations.

Use Open to import legacy JSON backups. Save to a new file and keep the original backup. The web version is available on the [archive branch](https://github.com/HansonChan/AxisFrame/tree/archive/axisframe-web-v1).

## Assembly

Choose **Create → Public templates** for the pegboard stand, Dahon bike rack, three shelves, desktop shelf or bookcase. All five templates are bundled for offline use. Each opens as an independent copy. Your own designs stay in **My templates**.

Selecting a part on the canvas opens Properties with actions for that part. Drag a rotation ring to rotate around X, Y or Z, or right-click to rotate by ±45° or ±90°.

Select one shaft or connector to use Quick rotate at the top of Properties, in the context menu, or under **Actions → Flip and rotate**. Hover over an angle to preview the direction and result on the canvas. Move away to cancel, or click to apply one step. Each click can be undone separately. A shaft turns around its midpoint along X, Y or Z. An attached connector turns about the centerline of its shaft. If a turn would break a connection, the part stays in place and a message explains why.

Free orbit uses mild perspective by default. Near parts look slightly larger and posts stay vertical. Turn off **View → Perspective in free view** for parallel projection. This choice persists across restarts. Front, side and top views always use parallel projection. Drag empty space to orbit continuously over and under the assembly. Press `0` to reset the view, or `1`, `2` or `3` for front, side or top views.

Change the orbit direction in **Settings → General → Canvas**. The new default (Normal) reverses both drag directions from previous versions. Choose **Reverse (legacy)** to restore the previous controls. This preference applies to the assembly canvas and 3D drilling preview and persists across restarts. Panning, zooming and part rotation are unchanged.

Use **BG** above the canvas to choose a built-in scene by thumbnail (Sofa, Counter, Window or Oak). The same choices are available under **View** and **Settings → General → Canvas**. Images crop to fit the window without stretching. The selected scene persists across restarts without changing part dimensions or positions.

Click **Preview** in the top bar to view the visible parts in read-only mode. Drag to orbit, right-drag to pan, scroll to zoom and double-click to fit. Try another background, choose an angle, switch between perspective and parallel projection or start auto rotation. Press Esc to return to your original camera, selection and project.

Click **Export** and choose a folder to save a PNG. Turn on auto-rotation to also see **Export loop video** in the **Export** menu. The MP4 makes one full turn from the current angle in 20 seconds at 30 fps. Enable repeat in your player for continuous playback. You can cancel video export at any time.

Both formats support 3:4 (default), 1:1, 9:16 and 16:9. The optional title and dimensions appear side by side in landscape. The header and footer each span about 60% of the frame width. The footer includes the app logo and the credit “使用AxisFrame2.0设计”. After export, open the folder or copy the image directly.

Drag a panel or pegboard edge, a shaft end, or a dimension in Properties to snap the final size to the nearest millimeter. Click a value to type a decimal. If a shaft is connected to a pegboard grid, edge dragging follows the hole pitch to preserve the connection.

### Group snapping and alignment

- Select two parts to see X, Y and Z edge gaps in millimeters on rulers between them. The rulers track the parts and camera. Toggle **View → Show gaps** at the bottom of the canvas. The app remembers this setting independently of **Dimensions**. An axis reads 0 if the projected outlines touch or overlap along it.
- With snapping on, drag a group or a multi-selection. The whole selection snaps when a shaft approaches a compatible free bore outside the selection, or a selected bore approaches an external shaft. Hold Option (Alt on Windows) during the drag to suspend snapping.
- Right-click a selected part to align either edge or the center along X, Y or Z. The last selected part or group stays fixed. Each group aligns by its outer bounds and moves as a unit. For parallel ungrouped shafts, choose **Match shaft ends** to match lengths as well.

### Overall size

Select multiple parts or all parts, then open **Properties → Overall size**. By default, only the dimension you edit changes. For example, widening a shelf by 100 mm extends full-width rails and panels by 100 mm and moves the uprights and connectors on each side out by 50 mm. The base center stays fixed.

Connector dimensions, shaft diameters, panel thickness and hole diameters stay fixed. Mounting holes keep their offsets from the nearest original corner. **Keep overall proportions** and the multi-selection scale handle follow the same rules. If there is too little room or a connection would break, the entire change is rejected.

### Pegboard dimensions and mounting holes

In **Move** mode, select one unlocked pegboard and drag an orange square at the midpoint of an edge. The opposite edge stays put. Thickness, hole pitch and mounting hole offsets from the corners stay fixed. When a shaft is connected to the hole grid, dragging snaps to the pitch. If resizing would break a connection, select the connected parts and use **Overall size**.

Select a pegboard and enter its length, width and thickness in **Properties**. Adjust hole diameter, pitch and margin under **Hole grid**. Each board supports up to 1,600 grid holes.

In **Drill**, click the board to add mounting holes or choose **From shafts**. In the top view, **Corner holes** previews four 6 mm through holes, each centered 12 mm from both adjacent edges. Adjust the holes individually and click **Apply**. The original grid remains visible in gray. The Excel hole table and drilling plans distinguish mounting holes from the grid.

### Panel drilling

Select a hole to measure its center from the two edges at the nearest corner. Drag it across a midline to switch edges automatically. You can temporarily choose a fixed corner or the panel center for the selected hole. Exported tables and drawings always use the nearest corner for each hole.

### Three-way corner

Search for “corner” in Joints. Right-click to choose a bore or change it in Properties. The central bore slides over a post. Each side socket accepts the end of a rail. With snapping enabled, select the corner, choose the shaft axis and click a matching shaft to fill the corresponding free port. Rotate in 90° steps around the post to face another corner.

| Bore (mm) | Body L × W × H (mm) | Modeled socket depth (mm) | Set screws |
| --- | --- | --- | --- |
| 4, 6, 8 | 25 × 25 × 15 | 10 | 3 × M4 × 5 |
| 10, 12 | 30 × 30 × 20 | 10 | 3 × M4 × 5 |
| 14, 16 | 40 × 40 × 25 | 15 | 3 × M5 × 5 |
| 18, 20 | 45 × 45 × 30 | 15 | 3 × M5 × 5 |

## Assembly manuals and draft cleanup

- In the editor, choose **Export → Assembly manual** and select a folder.
- **Preparation**　Sort parts by picture. Matching shafts, profiles, panels and fittings share a manual code. Different hole patterns or corner radii get separate panel codes. The parts list shows totals and first use.
- **Assembly**　Each step shows how many to take, with callouts and measurements for placement. Each step uses one to three new parts in green, with previous work in grey. Joint details use recorded connections to show hole centers from rail ends or board edges. Recognized drop-leaf and sliding assemblies get separate trial fitting steps. Verify actual movement with the hardware. Where the top is clear, lay the desktop and leaf face down to fit underside supports, mounts and shafts. When all upright shafts match through holes in the bottom panel, level it first, then insert and clamp one shaft at a time. Other multi-post frames start flat before adding shelves. Check support in the working pose before turning over or unclamping. MCP exports follow the same process for HTML and PDF. Placeholder items are excluded. The guide does not verify load capacity or safety.
- Exports include offline HTML and an A4 PDF. Existing names get a numbered suffix. PDF conversion uses a temporary local Chrome or Edge profile. If no compatible browser is available, open the HTML and choose **Print / Save PDF**.
- The parts list, Excel, CSV and manual show installation screw sizes and quantities for review. Counts include screws supplied in kits. Avoid ordering them twice and verify missing dimensions against the hardware. Paired MCP clients can read `screw_check` with `inspect` and use the `html` or `pdf` format with `export`.
- **Settings → Local files → Recovery → Clean up drafts** keeps the newest draft per project and moves older copies to the app’s Trash for recovery. Active drafts are protected. Named legacy drafts are grouped by file name. Unnamed or ambiguous legacy copies are merged only when identical. Emptying Trash is permanent.

## Check for updates (from 0.8.17)

Open Settings → Updates to check now or turn automatic checks off. In earlier builds, use Project → Check for updates. By default, the app checks GitHub for the [latest stable release](https://github.com/HansonChan/AxisFrame/releases/latest) at startup and every 24 hours while running. No project content is sent. A banner lets you view the release or defer the reminder. You choose when to download and install. If the GitHub API is rate-limited or unavailable, AxisFrame checks the project's GitHub release page. If both checks fail, background checks stay silent. Retry or open the release page from Settings. Users of earlier versions need to upgrade manually to 0.8.17 or later.

## Local MCP assistant

In **Settings → MCP**, start the service and copy the setup instructions to your local assistant. Compare the six-digit codes and approve the pairing in AxisFrame. Pairing returns you to the canvas. The Streamable HTTP endpoint listens only on `127.0.0.1:8765/mcp`. Initial pairing requires an assistant capable of local requests and secure key storage. Never paste a key into chat.

- Paired assistants can read and edit the active canvas, including after a project switch or restart. Cloud assistants may send project content to their model. Stop the service to pause access or revoke an individual pairing.
- Tools cover templates, parts, dimensions, materials, rotation, alignment, assembly, drilling, groups, arrays, measurements, views, inspection and exports. Paired assistants can create projects, save new files and export without repeated prompts. A checkpoint precedes each new project. Screenshots, listing or opening other projects, restores, overwrites and deletions still require approval. Existing exports are never replaced. Project files and exports use the app data folders `Projects` and `Exports`.
- Edits to a saved project start in a draft. Press ⌘Z or Ctrl+Z to undo one edit or a whole batch. After a restart, use **Settings → MCP → View checkpoints** to restore one of the last 30 pre-edit canvases. Undo does not affect camera, display options or exported files.
- Assistants should read `get_scene` and pass `expected_revision` on edits. Use `transaction` to preview, commit or discard a batch. A failed step commits nothing. Read the canvas again before retrying a timed-out request.

## Development and packaging

Use Rust 1.93 or later. The UI uses egui and rendering uses wgpu. Run `cargo run --locked --release`.

- macOS requires Xcode Command Line Tools. Run `cargo test --release --locked --all-targets` and `./scripts/package-macos.sh`. Then run `./scripts/package-dmg.sh` to create a DMG from the app in the PKG.
- Windows x64 requires MSVC, the Windows SDK and Inno Setup 6. Run `./scripts/package-windows.ps1` in PowerShell. Graphical regression tests require Metal on a Mac. Run `./scripts/package-windows.ps1 -Portable` to build a standalone ZIP with a local Data folder.

Installers are written to `dist/`. The project uses the [MIT license](LICENSE). Source Han Sans is distributed under the [SIL OFL](assets/fonts/SourceHanSans-LICENSE.txt). Video export uses bundled [OpenH264 and mp4](assets/Video-LICENSE.txt).
