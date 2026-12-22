[Setup]
AppId=world.shuai.axisframe.studio
AppName=AxisFrame 2.0
AppVersion={#Version}
AppPublisher=HansonChan
AppPublisherURL=https://github.com/HansonChan/AxisFrame
DefaultDirName={localappdata}\Programs\AxisFrame 2.0
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=AxisFrame-{#Version}-Windows-x64-Setup
SetupIconFile=..\assets\AxisFrame.ico
UninstallDisplayIcon={app}\axisframe-studio.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
DisableProgramGroupPage=yes
[Files]
Source: "..\target\x86_64-pc-windows-msvc\release\axisframe-studio.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"
Source: "..\assets\fonts\SourceHanSans-LICENSE.txt"; DestDir: "{app}"
[Icons]
Name: "{userprograms}\AxisFrame 2.0"; Filename: "{app}\axisframe-studio.exe"
[Run]
Filename: "{app}\axisframe-studio.exe"; Description: "{cm:LaunchProgram,AxisFrame 2.0}"; Flags: nowait postinstall skipifsilent
