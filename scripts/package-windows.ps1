param([switch]$Portable)
$ErrorActionPreference = 'Stop'
Set-Location "$PSScriptRoot\.."
$version = (Get-Content Cargo.toml | Select-String '^version = "(.+)"').Matches[0].Groups[1].Value
$rc = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\rc.exe" | Sort-Object FullName -Descending | Select-Object -First 1
$iscc = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
if (!$rc -or (!$Portable -and !(Test-Path $iscc))) { throw 'Install Windows SDK and Inno Setup 6.' }
New-Item -Force -ItemType Directory -Path target | Out-Null
'1 ICON "assets\\AxisFrame.ico"' | Set-Content target\icon.rc -Encoding ascii
& $rc.FullName /fo target\icon.res target\icon.rc
if ($LASTEXITCODE) { throw 'Icon compilation failed' }
# Apply the same C runtime to native dependencies and the executable.
$target = 'x86_64-pc-windows-msvc'
$env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = '-C target-feature=+crt-static'
if ($Portable) {
    cargo rustc --target $target --features portable --release --locked --bin axisframe-studio -- -C "link-arg=$PWD\target\icon.res"
    if ($LASTEXITCODE) { throw 'Portable build failed' }
    New-Item -Force -ItemType Directory -Path dist | Out-Null
    $stage = Join-Path $env:TEMP ([Guid]::NewGuid().ToString())
    $root = Join-Path $stage 'AxisFrame Portable'
    New-Item -ItemType Directory -Path $root -Force | Out-Null
    try {
        Copy-Item "target\$target\release\axisframe-studio.exe" "$root\AxisFrame.exe"
        Copy-Item LICENSE,assets\fonts\SourceHanSans-LICENSE.txt,assets\Video-LICENSE.txt -Destination $root
        Copy-Item scripts\portable.txt "$root\README.txt"
        Compress-Archive -LiteralPath $root -DestinationPath "dist\AxisFrame-$version-Windows-x64-Portable.zip" -Force
    } finally {
        Remove-Item -LiteralPath $stage -Recurse -Force
    }
    return
}
cargo rustc --target $target --locked --release --bin axisframe-studio -- -C "link-arg=$PWD\target\icon.res"
if ($LASTEXITCODE) { throw 'Build failed' }
& $iscc "/DVersion=$version" scripts\windows.iss
if ($LASTEXITCODE) { throw 'Installer build failed' }
