; Inno Setup 6 script for Banada Panel's installer. Build it with
; scripts\release-panel.ps1 (which passes the version and the exe), or by hand:
;   ISCC.exe /DAppVersion=0.1.0 /DSourceExe=..\target\release\banada-panel.exe installer\banada-panel.iss
;
; Per-user install, no administrator rights: the app goes to
; %LOCALAPPDATA%\Programs\Banada Panel. Its settings and log live in
; %APPDATA%\banada-panel and are kept on uninstall. Nothing in the server folder the
; owner picks is ever touched by the installer.
;
; The app updates itself by running a newer copy of this installer with
; /VERYSILENT /SUPPRESSMSGBOXES /NORESTART; the [Run] section then starts
; the new version again.

#ifndef AppVersion
  #error Pass /DAppVersion=x.y.z (scripts\release-panel.ps1 does this)
#endif
#ifndef SourceExe
  #define SourceExe "..\target\release\banada-panel.exe"
#endif

[Setup]
; AppId identifies the app to Windows and to Inno Setup across versions (it
; is how an update finds the existing install and its uninstall entry).
; It must NEVER change, or updates would install a second copy. It is not
; Banada's AppId: the two apps install side by side.
AppId={{58255AB2-B017-47DD-B0BD-BC835F19B854}
AppName=Banada Panel
AppVersion={#AppVersion}
AppVerName=Banada Panel {#AppVersion}
AppPublisher=Banada Panel
AppPublisherURL=https://github.com/thomasgraham18/banada-panel
AppSupportURL=https://github.com/thomasgraham18/banada-panel/issues
AppUpdatesURL=https://github.com/thomasgraham18/banada-panel/releases
DefaultDirName={localappdata}\Programs\Banada Panel
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputBaseFilename=banada-panel-{#AppVersion}-setup
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
; Close a running copy (it closes itself before an update) and don't
; restart it through the Restart Manager: [Run] starts the new version.
CloseApplications=yes
RestartApplications=no
SetupIconFile=..\assets\icon\banada-panel.ico
UninstallDisplayIcon={app}\banada-panel.exe
UninstallDisplayName=Banada Panel
SetupLogging=yes

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "banada-panel.exe"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Banada Panel"; Filename: "{app}\banada-panel.exe"; Check: NewShortcut('{autoprograms}\Banada Panel.lnk')
Name: "{autodesktop}\Banada Panel"; Filename: "{app}\banada-panel.exe"; Tasks: desktopicon; Check: NewShortcut('{autodesktop}\Banada Panel.lnk')

[Run]
; Normal install: offer to start the app on the last page.
Filename: "{app}\banada-panel.exe"; Description: "{cm:LaunchProgram,Banada Panel}"; Flags: nowait postinstall skipifsilent
; Silent install (an update from inside the app): start the new version.
Filename: "{app}\banada-panel.exe"; Flags: nowait; Check: WizardSilent

#include "shortcuts.iss"
