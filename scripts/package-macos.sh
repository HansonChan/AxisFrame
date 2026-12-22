#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(/usr/libexec/PlistBuddy -c 'Print CFBundleShortVersionString' assets/Info.plist)
bundle=$(/usr/libexec/PlistBuddy -c 'Print CFBundleIdentifier' assets/Info.plist)
export AXISFRAME_OUTPUT="$PWD/dist/$version/AxisFrame 2.0.app"
./scripts/package.sh
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/root"
ditto "$AXISFRAME_OUTPUT" "$work/root/AxisFrame 2.0.app"
pkgbuild --analyze --root "$work/root" "$work/components.plist"
plutil -replace 0.BundleIsRelocatable -bool NO "$work/components.plist"
/usr/libexec/PlistBuddy -c 'Set :0:BundleOverwriteAction upgrade' "$work/components.plist"
pkg="dist/AxisFrame-$version-macOS-$(uname -m).pkg"
pkgbuild --root "$work/root" --component-plist "$work/components.plist" --identifier "$bundle" --version "$version" --install-location /Applications "$pkg"
pkgutil --expand-full "$pkg" "$work/unpacked"
app="$work/unpacked/Payload/AxisFrame 2.0.app"
codesign --verify --strict "$app"
cmp "$app/Contents/MacOS/axisframe-studio" "$AXISFRAME_OUTPUT/Contents/MacOS/axisframe-studio"
cat "$work/unpacked/PackageInfo"
