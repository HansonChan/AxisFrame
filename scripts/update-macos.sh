#!/bin/bash
# Run after tests. Stage and verify the new client before asking the installed copy to quit.
set -euo pipefail
cd "$(dirname "$0")/.."
name='AxisFrame 2.0.app'
target="/Applications/$name"
version=$(/usr/libexec/PlistBuddy -c 'Print CFBundleShortVersionString' assets/Info.plist)
bundle=$(/usr/libexec/PlistBuddy -c 'Print CFBundleIdentifier' assets/Info.plist)
export AXISFRAME_OUTPUT="$PWD/dist/$version/$name"
./scripts/package.sh
if [[ -e "$target" ]]; then
    [[ ! -L "$target" && "$(/usr/libexec/PlistBuddy -c 'Print CFBundleIdentifier' "$target/Contents/Info.plist")" == "$bundle" ]]
fi
stage=$(mktemp -d /Applications/.axisframe-update.XXXXXXXX)
ditto "$AXISFRAME_OUTPUT" "$stage/$name"
codesign --verify --strict "$stage/$name"
old="$stage/previous.app"
cleanup() {
    if [[ -d "$old" && ! -e "$target" ]]; then mv "$old" "$target"; fi
    if [[ -d "$target" || ! -e "$old" ]]; then rm -rf "${stage:?}"; fi
}
trap cleanup EXIT
osascript -l JavaScript <<'JS'
ObjC.import("AppKit")
const apps=$.NSRunningApplication.runningApplicationsWithBundleIdentifier("world.shuai.axisframe.studio.prototype")
for(let i=0;i<apps.count;i++){
    const app=apps.objectAtIndex(i)
    if(ObjC.unwrap(app.bundleURL.path)==="/Applications/AxisFrame 2.0.app") app.terminate
}
JS
running() { pgrep -f '^/Applications/AxisFrame 2[.]0[.]app/Contents/MacOS/axisframe-studio( |$)' >/dev/null; }
for ((n=0; n<40; n++)); do
    if ! running; then break; fi
    sleep 0.25
done
if running; then echo '旧窗口尚未退出，已保留原版本。' >&2; exit 1; fi
if [[ -d "$target" ]]; then mv "$target" "$old"; fi
mv "$stage/$name" "$target"
if ! codesign --verify --strict "$target" || ! open -g -n "$target"; then
    mv "$target" "$stage/$name"
    exit 1
fi
sleep 2
if ! running; then
    mv "$target" "$stage/$name"
    exit 1
fi
# Refresh only this bundle after in-place upgrades, without resetting user defaults.
register=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
if [[ -x "$register" ]]; then
    "$register" -f "$target" || echo 'Launch Services did not refresh the application.' >&2
fi
echo "AxisFrame $version installed and running from $target"
