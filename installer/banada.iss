; Inno Setup 6 script for Banada's installer. Build it with scripts\release.ps1
; (which passes the version and the exe), or by hand:
;   ISCC.exe /DAppVersion=0.2.0 /DSourceExe=..\target\release\banada.exe installer\banada.iss
;
; Per-user install, no administrator rights: the app goes to
; %LOCALAPPDATA%\Programs\Banada. Its data (receipts, backups, settings,
; logs) lives in %LOCALAPPDATA%\BanadaMods and is NOT removed on uninstall:
; the receipts are what lets Banada undo mods it installed in games.
;
; Run by hand there is nothing to press: a progress bar, then Banada opens
; (errors still show).
;
; Banada updates itself by running a newer copy of this installer with
; /VERYSILENT /SUPPRESSMSGBOXES /NORESTART; the [Run] section then starts
; the new version again.

#ifndef AppVersion
  #error Pass /DAppVersion=x.y.z (scripts\release.ps1 does this)
#endif
#ifndef SourceExe
  #define SourceExe "..\target\release\banada.exe"
#endif

[Setup]
; AppId identifies Banada to Windows and to Inno Setup across versions (it
; is how an update finds the existing install and its uninstall entry).
; It must NEVER change, or updates would install a second copy.
AppId={{D093E6F1-FB85-43CA-A58A-C9D0C9D2BDB9}
AppName=Banada
AppVersion={#AppVersion}
AppVerName=Banada {#AppVersion}
AppPublisher=Banada
AppPublisherURL=https://github.com/thomasgraham18/banada-app
AppSupportURL=https://github.com/thomasgraham18/banada-app/issues
AppUpdatesURL=https://github.com/thomasgraham18/banada-app/blob/main/CHANGELOG.md
DefaultDirName={localappdata}\Programs\Banada
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
DisableFinishedPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputBaseFilename=banada-{#AppVersion}-setup
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
; Close a running Banada (it closes itself before an update, but it may be
; sitting in the tray, where a normal close only hides it, so "force") and
; don't restart it through the Restart Manager: [Run] starts the new version.
CloseApplications=force
RestartApplications=no
SetupIconFile=..\assets\icon\banada.ico
WizardImageFile=..\assets\icon\banada-wizard.bmp
WizardSmallImageFile=..\assets\icon\banada-wizard-small.bmp
UninstallDisplayIcon={app}\banada.exe
UninstallDisplayName=Banada
SetupLogging=yes

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "banada.exe"; Flags: ignoreversion

[Icons]
; The AppUserModelID lets Banada's Windows pop-ups show under its own name
; (services/background.rs APP_ID). It must match that, and never change.
Name: "{autoprograms}\Banada"; Filename: "{app}\banada.exe"; AppUserModelID: "Banada.App"; Check: NewShortcut('{autoprograms}\Banada.lnk')
Name: "{autodesktop}\Banada"; Filename: "{app}\banada.exe"; Check: NewShortcut('{autodesktop}\Banada.lnk')

[Registry]
; "Start Banada when I sign in" (Settings) adds this value; uninstalling removes it.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "Banada"; Flags: uninsdeletevalue dontcreatekey

[Run]
; Start Banada: after a hand-run install, and after a silent one (an update
; from inside Banada). This one line covers both, so it starts once.
Filename: "{app}\banada.exe"; Flags: nowait

; An update ends a leftover banada.exe that never exited (shortcuts.iss).
#define AppExe "banada.exe"
#include "shortcuts.iss"

var
  Pressed: Integer; // the last page pressed past, so none is pressed twice

// Inno Setup shows its Ready page even with every page off, and stops to ask
// when Banada is open (it sits in the tray). Press Next on those two. A
// Preparing page without that question is an error: leave it up.
procedure CurPageChanged(CurPageID: Integer);
begin
  if WizardSilent or (Pressed = CurPageID) then
    exit;
  if (CurPageID = wpReady) or ((CurPageID = wpPreparing) and WizardForm.PreparingYesRadio.Visible) then
  begin
    Pressed := CurPageID;
    // WM_COMMAND, as a click sends it: works with the window in the background.
    PostMessage(WizardForm.NextButton.Parent.Handle, $0111, 0, WizardForm.NextButton.Handle);
  end;
end;
