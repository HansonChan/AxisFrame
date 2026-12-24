# AxisFrame 2.0

[中文](README.md) · [Website](https://hansonchan.github.io/AxisFrame/) · [Release history](https://github.com/HansonChan/AxisFrame/releases)

Design shelving with shafts, connectors and panels. Assemble the model, adjust dimensions and check hole positions on your computer, then export a shopping list and dimensioned panel drawings. No account or local server required.

## Download and install · [0.8.18](https://github.com/HansonChan/AxisFrame/releases/tag/v0.8.18)

This page and the [website](https://hansonchan.github.io/AxisFrame/#download) sync with stable GitHub Releases once all four packages and the checksum file are available. [See the last three releases](https://hansonchan.github.io/AxisFrame/#history).

| Platform | Installer | Where to find the app |
| --- | --- | --- |
| macOS · Apple M-series | [Download DMG](https://github.com/HansonChan/AxisFrame/releases/download/v0.8.18/AxisFrame-0.8.18-macOS-arm64.dmg) · [Download PKG](https://github.com/HansonChan/AxisFrame/releases/download/v0.8.18/AxisFrame-0.8.18-macOS-arm64.pkg) | Applications → AxisFrame 2.0 |
| Windows · x64 | [Download EXE](https://github.com/HansonChan/AxisFrame/releases/download/v0.8.18/AxisFrame-0.8.18-Windows-x64-Setup.exe) | Current user’s Start menu |
| Windows · x64 Portable | [Download ZIP](https://github.com/HansonChan/AxisFrame/releases/download/v0.8.18/AxisFrame-0.8.18-Windows-x64-Portable.zip) | Extract the entire folder and run AxisFrame.exe |

**Download mirrors**　[Baidu Netdisk (code gj48)](https://pan.baidu.com/s/15srqefgmg0rfBHy9vHzwfg?pwd=gj48) · [Quark Drive (code 42DM)](https://pan.quark.cn/s/2e0b76607c81?pwd=42DM)

On a Mac, open the DMG and drag AxisFrame 2.0 into Applications, or run the PKG installer. Choose one method.

For Windows Portable, extract the ZIP to a writable folder. Projects default to `Data/Projects`. Settings, templates and drafts stay under `Data`. Quit and copy the entire folder when moving to another PC. Back up Data before upgrades. Copy files saved elsewhere separately.

Save and quit before updating.

### Signing and first launch

- **Mac** uses an ad hoc signature for the app. It does not verify the developer’s identity. The DMG and PKG are unsigned and have not been notarized by Apple.
- **Windows** Setup and AxisFrame.exe in the portable ZIP are unsigned. You may see “Unknown publisher” or a SmartScreen warning.

Compare the downloaded file against [SHA256SUMS.txt](https://github.com/HansonChan/AxisFrame/releases/download/v0.8.18/SHA256SUMS.txt). A match confirms that the file matches the release. Stop if the source is uncertain, the hash differs or the system reports malware.

In the download folder, replace `filename` with the full file name and run `shasum -a 256 "filename"` in Terminal on Mac or `Get-FileHash -LiteralPath "filename" -Algorithm SHA256` in PowerShell on Windows. See [Apple’s guidance](https://support.apple.com/en-us/102445) and [Microsoft SmartScreen](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation).

[![AxisFrame 2.0](docs/studio.webp)](https://hansonchan.github.io/AxisFrame/#preview)

[Download the two-panel sample](https://hansonchan.github.io/AxisFrame/sample.axisframe) · [View the matching Excel parts list and drawings](https://hansonchan.github.io/AxisFrame/sample.xlsx)

## Start with a two-tier shelf

1. Pick a template or open the [sample project](examples/双层贯穿与间距.axisframe). Drag in shafts and connectors, then connect all matching holes.
2. Duplicate the supports in a rectangular array. Set panel dimensions, material and height in Properties, then position the panels to adjust clearance.
3. Where shafts cross panels, review the diameter allowance and drill the holes together. Export Excel for a purchase summary, parts, hole locations and drawings. Check scale, hole positions and allowances before fabrication.

Save projects as .axisframe files. Use Open to import legacy JSON backups. Save to a new file and keep the original backup. The web version is available on the [archive branch](https://github.com/HansonChan/AxisFrame/tree/archive/axisframe-web-v1).

## Assembly in 0.8.18

Choose Create to start with a blank project or a template. Selecting a part on the canvas opens Properties with actions for that part. Drag a rotation ring to rotate around X, Y or Z, or right-click to rotate by ±45° or ±90°.

### Group snapping and alignment

- With snapping on, drag a group or a multi-selection. The whole selection snaps when a shaft approaches a compatible free bore outside the selection, or a selected bore approaches an external shaft. Hold Option (Alt on Windows) during the drag to suspend snapping.
- Right-click a selected part to align either edge or the center along X, Y or Z. The last selected part or group stays fixed. Each group aligns by its outer bounds and moves as a unit. For parallel ungrouped shafts, choose **Match shaft ends** to match lengths as well.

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

Bores, body sizes and fasteners follow the [FA Iwata L-shaped three-way clamp on Taobao](https://item.taobao.com/item.htm?id=844464298790). The seller does not specify socket depth. The model seats each rail at the wall of the central block and simplifies screw holes and fillets. Verify insertion depth on the actual clamp before cutting.

## Check for updates (from 0.8.17)

Open Project → Check for updates to check now or turn automatic checks off. By default, the app checks GitHub for the [latest stable release](https://github.com/HansonChan/AxisFrame/releases/latest) at startup and every 24 hours while running. No project content is sent. A banner lets you view the release or defer the reminder. You choose when to download and install. Background network errors are silent. Manual checks offer a retry. Users of earlier versions need to upgrade manually to 0.8.17 or later.

## Development and packaging

Use Rust 1.93 or later. The UI uses egui and rendering uses wgpu. Run `cargo run --locked --release`.

- macOS requires Xcode Command Line Tools. Run `cargo test --release --locked --all-targets` and `./scripts/package-macos.sh`. Then run `./scripts/package-dmg.sh` to create a DMG from the app in the PKG.
- Windows x64 requires MSVC, the Windows SDK and Inno Setup 6. Run `./scripts/package-windows.ps1` in PowerShell. Graphical regression tests require Metal on a Mac. Run `./scripts/package-windows.ps1 -Portable` to build a standalone ZIP with a local Data folder.

Installers are written to `dist/`. The project uses the [MIT license](LICENSE). Source Han Sans is distributed under the [SIL OFL](assets/fonts/SourceHanSans-LICENSE.txt).
