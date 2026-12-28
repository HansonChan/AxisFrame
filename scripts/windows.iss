[Setup]
AppId=world.shuai.axisframe.studio
AppName=AxisFrame 2.0
AppVersion={#Version}
AppPublisher=HansonChan
AppPublisherURL=https://github.com/HansonChan/AxisFrame
DefaultDirName={localappdata}\Programs\AxisFrame 2.0
PrivilegesRequired=lowest
ChangesAssociations=yes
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
Source: "..\assets\Video-LICENSE.txt"; DestDir: "{app}"
[Registry]
; Do not override an existing choice. Windows keeps the user's default in UserChoice.
Root: HKCU; Subkey: "Software\Classes\.axisframe"; ValueType: string; ValueName: ""; ValueData: "AxisFrame.Project"; Flags: createvalueifdoesntexist uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\Classes\.axisframe\OpenWithProgids"; ValueType: string; ValueName: "AxisFrame.Project"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\Classes\AxisFrame.Project"; ValueType: string; ValueName: ""; ValueData: "AxisFrame Project"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\AxisFrame.Project\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\axisframe-studio.exe"",0"
Root: HKCU; Subkey: "Software\Classes\AxisFrame.Project\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\axisframe-studio.exe"" ""%1"""
[Icons]
Name: "{userprograms}\AxisFrame 2.0"; Filename: "{app}\axisframe-studio.exe"
[Run]
Filename: "{app}\axisframe-studio.exe"; Description: "{cm:LaunchProgram,AxisFrame 2.0}"; Flags: nowait postinstall skipifsilent

[Code]
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Handler: String;
begin
  if CurUninstallStep = usUninstall then
    if RegQueryStringValue(HKCU, 'Software\Classes\.axisframe', '', Handler) then
      if Handler = 'AxisFrame.Project' then
        RegDeleteValue(HKCU, 'Software\Classes\.axisframe', '');
end;
