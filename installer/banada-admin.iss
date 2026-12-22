; Inno Setup 6 script for Banada Admin's installer. It is the owner's own tool
; and is never published: scripts\release.ps1 builds this installer into
; target\admin-gui\<version>\ (beside the repository, not the site), then
; runs it silently when Banada Admin isn't open. By hand:
;   ISCC.exe /DAppVersion=0.9.0 /DSourceExe=..\target\release\banada-admin-gui.exe /DRepoFile=repo.txt installer\banada-admin.iss
;
; Per-user install, no administrator rights: the tool goes to
; %LOCALAPPDATA%\Programs\Banada Admin, with a Start menu and a desktop
; shortcut. Its settings (%APPDATA%\banada-admin) and the workspace are not
; touched by installing or uninstalling.
;
; repo.txt (next to the exe) names the repository the release came from:
; the installed tool finds its next build and the release script through it.
;
; Updates: Banada Admin's "Restart to update" runs a newer copy of this
; installer with /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /LAUNCH=1, which
; starts the new version when it's done. The release script leaves out
; /LAUNCH, so a release doesn't open a window.

#ifndef AppVersion
  #error Pass /DAppVersion=x.y.z (scripts\release.ps1 does this)
#endif
#ifndef SourceExe
  #define SourceExe "..\target\release\banada-admin-gui.exe"
#endif
#ifndef RepoFile
  #error Pass /DRepoFile=<file holding the repository's path> (scripts\release.ps1 does this)
#endif

[Setup]
; AppId identifies Banada Admin to Windows and to Inno Setup across versions.
; It must NEVER change, or updates would install a second copy.
AppId={{D58D1858-B0E4-46E0-83BC-D3ED40319D01}
AppName=Banada Admin
AppVersion={#AppVersion}
AppVerName=Banada Admin {#AppVersion}
AppPublisher=Banada
AppPublisherURL=https://github.com/thomasgraham18/banada-app
DefaultDirName={localappdata}\Programs\Banada Admin
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputBaseFilename=banada-admin-{#AppVersion}-setup
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
; Close a running Banada Admin (the release script only installs when it
; isn't open; "Restart to update" closes itself first) and start it again
; through [Run], not the Restart Manager.
CloseApplications=yes
RestartApplications=no
SetupIconFile=..\assets\icon\banada-admin.ico
UninstallDisplayIcon={app}\banada-admin-gui.exe
UninstallDisplayName=Banada Admin
SetupLogging=yes

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "banada-admin-gui.exe"; Flags: ignoreversion
Source: "{#RepoFile}"; DestDir: "{app}"; DestName: "repo.txt"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Banada Admin"; Filename: "{app}\banada-admin-gui.exe"; Check: NewShortcut('{autoprograms}\Banada Admin.lnk')
Name: "{autodesktop}\Banada Admin"; Filename: "{app}\banada-admin-gui.exe"; Tasks: desktopicon; Check: NewShortcut('{autodesktop}\Banada Admin.lnk')

[Run]
; Normal install: offer to start it on the last page.
Filename: "{app}\banada-admin-gui.exe"; Description: "{cm:LaunchProgram,Banada Admin}"; Flags: nowait postinstall skipifsilent
; "Restart to update": start the new version.
Filename: "{app}\banada-admin-gui.exe"; Flags: nowait; Check: LaunchAfter

[Code]
function LaunchAfter: Boolean;
begin
  Result := WizardSilent and (ExpandConstant('{param:LAUNCH|0}') = '1');
end;

#include "shortcuts.iss"
