; OmniMouse Studio - Inno Setup 6 Windows Installer Script
; Compiled automatically via GitHub Actions: iscc /DAppVersion=2.0.0 installers\windows\OmniMouse.iss

#ifndef AppVersion
  #define AppVersion "2.0.0"
#endif

#ifndef OutputFileName
  #define OutputFileName "omnimouse-v" + AppVersion + "-windows-x64-setup"
#endif

[Setup]
AppId={{8F4C9E2B-3D71-4A1E-9B0C-5E7D21A8F901}
AppName=OmniMouse Studio
AppVersion={#AppVersion}
AppPublisher=OmniMouse Studio
AppVerName=OmniMouse Studio {#AppVersion}
DefaultDirName={localappdata}\OmniMouse
DefaultGroupName=OmniMouse Studio
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
OutputDir=..\..\dist-release
OutputBaseFilename={#OutputFileName}
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
UninstallDisplayName=OmniMouse Studio
UninstallDisplayIcon={app}\OmniMouse.exe
SetupIconFile=..\..\assets\omnimouse.ico
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a &Desktop shortcut"; GroupDescription: "Additional shortcuts:"
Name: "startup"; Description: "Launch OmniMouse Studio automatically with &Windows"; GroupDescription: "Startup:"

[Files]
Source: "..\..\target\release\OmniMouse.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\OmniMouse.json"; DestDir: "{app}"; Flags: onlyifdoesntexist
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\OmniMouse_Master_Cheatsheet_Complete.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\OmniMouse Studio"; Filename: "{app}\OmniMouse.exe"
Name: "{group}\Uninstall OmniMouse Studio"; Filename: "{uninstallexe}"
Name: "{autodesktop}\OmniMouse Studio"; Filename: "{app}\OmniMouse.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "OmniMouse"; ValueData: """{app}\OmniMouse.exe"""; Flags: uninsdeletevalue; Tasks: startup

[Run]
Filename: "{app}\OmniMouse.exe"; Description: "Launch OmniMouse Studio now"; Flags: nowait postinstall skipifsilent
