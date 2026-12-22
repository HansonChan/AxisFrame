#!/bin/bash
# Reuse the exact app shipped in the PKG so both install methods stay identical.
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(/usr/libexec/PlistBuddy -c 'Print CFBundleShortVersionString' assets/Info.plist)
base="dist/AxisFrame-$version-macOS-$(uname -m)"
name="AxisFrame 2.0.app"
work=$(mktemp -d)
cleanup() {
    if [[ -d "$work/mount/$name" ]]; then
        hdiutil detach "$work/mount" -quiet || return
    fi
    rm -rf "${work:?}"
}
trap cleanup EXIT
pkgutil --expand-full "$base.pkg" "$work/pkg"
app="$work/pkg/Payload/$name"
codesign --verify --strict "$app"
[[ "$(/usr/libexec/PlistBuddy -c 'Print CFBundleShortVersionString' "$app/Contents/Info.plist")" == "$version" ]]
mkdir "$work/disk" "$work/mount"
ditto "$app" "$work/disk/$name"
ln -s /Applications "$work/disk/Applications"
cp "$app/Contents/Resources/AxisFrame.icns" "$work/disk/.VolumeIcon.icns"
SetFile -a C "$work/disk"
hdiutil create -volname "AxisFrame 2.0" -fs HFS+ -format UDZO -srcfolder "$work/disk" "$work/installer.dmg"
hdiutil verify "$work/installer.dmg"
hdiutil attach -readonly -nobrowse -noautoopen -mountpoint "$work/mount" "$work/installer.dmg"
[[ "$(readlink "$work/mount/Applications")" == /Applications ]]
codesign --verify --strict "$work/mount/$name"
diff -qr "$app" "$work/mount/$name"
hdiutil detach "$work/mount"
mv "$work/installer.dmg" "$base.dmg"
shasum -a 256 "$base.dmg"
