[Code]
// Shared by Banada's installers: an update never touches a shortcut.
//
// Inno Setup writes an [Icons] entry by deleting the .lnk and making a new
// one. On every update that moved the desktop icon, could drop a taskbar pin
// and brought back shortcuts the person had deleted. So every [Icons] entry
// carries  Check: NewShortcut('<path of its .lnk>') :
//   * a shortcut that is there is left exactly as it is;
//   * a silent update (the app updating itself) makes no shortcut at all, so
//     one the person deleted stays deleted;
//   * a first install, or running the installer by hand, makes what's missing.
// .github/workflows/installers.yml proves it on Windows.

var
  WasInstalled: Boolean;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  // Looked at before anything is written: the uninstaller is there only when
  // an earlier install left it.
  WasInstalled := FileExists(ExpandConstant('{app}\unins000.exe'));
  Result := '';
end;

function NewShortcut(Link: String): Boolean;
begin
  Result := not FileExists(ExpandConstant(Link)) and not (WasInstalled and WizardSilent);
end;
