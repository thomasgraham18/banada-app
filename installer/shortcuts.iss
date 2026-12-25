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

#ifdef AppExe
// How many of the installed exe run, ending each one if asked.
function Running(EndThem: Boolean): Integer;
var
  Locator, Service, List: Variant;
  Path: String;
  I: Integer;
begin
  Result := 0;
  try
    Path := ExpandConstant('{app}\{#AppExe}');
    StringChangeEx(Path, '\', '\\', True);
    Locator := CreateOleObject('WbemScripting.SWbemLocator');
    Service := Locator.ConnectServer('.', 'root\cimv2');
    List := Service.ExecQuery('SELECT * FROM Win32_Process WHERE ExecutablePath = "' + Path + '"');
    Result := List.Count;
    if EndThem then
      for I := 0 to List.Count - 1 do
        List.ItemIndex(I).Terminate();
  except
    // Windows won't say: the ordinary closing of programs still follows.
  end;
end;

// An update: the app closed itself before it got here. Give it ten seconds to
// be gone; what is left after that is stuck, and the files can't be replaced
// around it.
procedure EndLeftover;
var
  Waited: Integer;
begin
  Waited := 0;
  while (Running(False) > 0) and (Waited < 40) do
  begin
    Sleep(250);
    Waited := Waited + 1;
  end;
  if Running(False) > 0 then
  begin
    Log('Ending a leftover {#AppExe} that never exited.');
    Running(True);
    Sleep(500);
  end;
end;
#endif

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
#ifdef AppExe
  if WizardSilent then
    EndLeftover;
#endif
  // Looked at before anything is written: the uninstaller is there only when
  // an earlier install left it.
  WasInstalled := FileExists(ExpandConstant('{app}\unins000.exe'));
  Result := '';
end;

function NewShortcut(Link: String): Boolean;
begin
  Result := not FileExists(ExpandConstant(Link)) and not (WasInstalled and WizardSilent);
end;
