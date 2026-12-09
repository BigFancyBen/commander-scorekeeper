; Commander installer. Built by .github/workflows/release.yml, or locally:
;   ISCC.exe /DAppVersion=0.1.0 installer\commander.iss
; Installs for the current user only (no admin prompt) into
; %LOCALAPPDATA%\Programs\Commander, the same place install.ps1 uses.
; The app runs this silently to update itself (src/update.rs).

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif

[Setup]
AppId={{9CBBCFB2-ED9D-491C-86A3-AE169B44F651}
AppName=Commander
AppVersion={#AppVersion}
AppVerName=Commander {#AppVersion}
AppPublisher=Ben Adams
AppPublisherURL=https://github.com/BigFancyBen/commander-scorekeeper
AppUpdatesURL=https://github.com/BigFancyBen/commander-scorekeeper/releases
VersionInfoVersion={#AppVersion}
PrivilegesRequired=lowest
DefaultDirName={autopf}\Commander
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
UsePreviousTasks=yes
SetupIconFile=..\assets\commander.ico
UninstallDisplayIcon={app}\Commander.exe
UninstallDisplayName=Commander
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
CloseApplications=force
RestartApplications=no
OutputDir=..\target\installer
OutputBaseFilename=Commander-Setup
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked

[Files]
Source: "..\target\release\commander.exe"; DestDir: "{app}"; DestName: "Commander.exe"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Commander"; Filename: "{app}\Commander.exe"
Name: "{autodesktop}\Commander"; Filename: "{app}\Commander.exe"; Tasks: desktopicon

[Run]
; Also runs after a silent update, which is how the app comes back.
Filename: "{app}\Commander.exe"; Description: "Open Commander"; Flags: nowait postinstall

[UninstallDelete]
; The saved game (WebView2 profile) and window placement.
Type: filesandordirs; Name: "{localappdata}\Commander"
Type: filesandordirs; Name: "{userappdata}\Commander"
