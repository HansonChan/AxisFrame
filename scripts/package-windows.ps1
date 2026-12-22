$ErrorActionPreference = 'Stop'
Set-Location "$PSScriptRoot\.."
$version = (Get-Content Cargo.toml | Select-String '^version = "(.+)"').Matches[0].Groups[1].Value
$rc = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\rc.exe" | Sort-Object FullName -Descending | Select-Object -First 1
$iscc = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
if (!$rc -or !(Test-Path $iscc)) { throw 'Install Windows SDK and Inno Setup 6.' }
New-Item -Force -ItemType Directory -Path target | Out-Null
'1 ICON "assets\\AxisFrame.ico"' | Set-Content target\icon.rc -Encoding ascii
& $rc.FullName /fo target\icon.res target\icon.rc
if ($LASTEXITCODE) { throw 'Icon compilation failed' }
cargo rustc --locked --release --bin axisframe-studio -- -C "link-arg=$PWD\target\icon.res"
if ($LASTEXITCODE) { throw 'Build failed' }
& $iscc "/DVersion=$version" scripts\windows.iss
if ($LASTEXITCODE) { throw 'Installer build failed' }
