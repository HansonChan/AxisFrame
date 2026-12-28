#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/rust-env.sh
app="${AXISFRAME_OUTPUT:-dist/AxisFrame 2.0.app}"
cargo build --release --locked
cargo run --release --locked --example icon
mkdir -p "$app/Contents/"{MacOS,Resources}
cp target/AxisFrame.icns "$app/Contents/Resources/AxisFrame.icns"
cp assets/fonts/SourceHanSans-LICENSE.txt assets/Video-LICENSE.txt "$app/Contents/Resources/"
cp assets/Info.plist "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"
install -m 755 target/release/axisframe-studio "$app/Contents/MacOS/axisframe-studio"
codesign --force --sign - "$app"
codesign --verify --strict --verbose=2 "$app"
file "$app/Contents/MacOS/axisframe-studio"
du -sh "$app"
