# Throwaway: what Prism's official installer does when run with /S.
$ErrorActionPreference = "Stop"
if (-not $env:CI) { throw "this installs Prism: CI only" }
$work = Join-Path $env:RUNNER_TEMP "prism-try"
New-Item -ItemType Directory -Force $work | Out-Null
$rel = Invoke-RestMethod "https://api.github.com/repos/PrismLauncher/PrismLauncher/releases/latest" -Headers @{ "User-Agent" = "installer-test"; Authorization = "Bearer $env:TOKEN" }
$v = $rel.tag_name.TrimStart("v")
$asset = $rel.assets | Where-Object name -eq "PrismLauncher-Windows-MSVC-Setup-$v.exe"
$setup = Join-Path $work $asset.name
Invoke-WebRequest $asset.browser_download_url -OutFile $setup
$hash = "sha256:" + (Get-FileHash $setup -Algorithm SHA256).Hash.ToLower()
"asset $($asset.name) size $($asset.size) digest matches: $($hash -eq $asset.digest)"
"signature: $((Get-AuthenticodeSignature $setup).Status)"
"--- redist inside the archive:"
7z l $setup | Select-String -Pattern "redist|\.msi|Type =" | ForEach-Object Line

Add-Type @"
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class Win {
  delegate bool P(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(P p, IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  public static List<string> Visible() {
    var r = new List<string>();
    EnumWindows((h, l) => { if (IsWindowVisible(h)) { var s = new StringBuilder(256); GetWindowText(h, s, 256); uint pid; GetWindowThreadProcessId(h, out pid);
      if (s.Length > 0) r.Add(pid + " " + s); } return true; }, IntPtr.Zero);
    return r;
  }
}
"@
function Names { (Get-CimInstance Win32_Process | ForEach-Object { "$($_.ProcessId) $($_.Name)" }) }
$dir = Join-Path $env:LOCALAPPDATA "Programs\PrismLauncher"
"there before: $(Test-Path $dir)"
$before = Names; $winBefore = [Win]::Visible()
$seenProc = @{}; $seenWin = @{}
$sw = [Diagnostics.Stopwatch]::StartNew()
$p = Start-Process $setup -ArgumentList "/S" -PassThru
$null = $p.Handle
while (-not $p.HasExited -and $sw.Elapsed.TotalSeconds -lt 300) {
    foreach ($n in Names) { if ($before -notcontains $n) { $seenProc[$n] = 1 } }
    foreach ($w in [Win]::Visible()) { if ($winBefore -notcontains $w) { $seenWin[$w] = 1 } }
    Start-Sleep -Milliseconds 200
}
if (-not $p.HasExited) { "STILL RUNNING after 300 s" } else { "exit code $($p.ExitCode) after $([math]::Round($sw.Elapsed.TotalSeconds, 1)) s" }
"exe there at exit: $(Test-Path (Join-Path $dir 'prismlauncher.exe'))"
"processes seen while it ran: $($seenProc.Keys -join '; ')"
"windows seen while it ran: $($seenWin.Keys -join '; ')"
Start-Sleep 10
"prismlauncher running after: $([bool](Get-Process prismlauncher -ErrorAction SilentlyContinue))"
"new windows left: $(([Win]::Visible() | Where-Object { $winBefore -notcontains $_ }) -join '; ')"
"--- registry:"
foreach ($hive in "HKCU:", "HKLM:") {
    Get-ItemProperty "$hive\Software\Microsoft\Windows\CurrentVersion\Uninstall\*", "$hive\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*" -ErrorAction SilentlyContinue |
        Where-Object DisplayName -like "Prism Launcher*" |
        ForEach-Object { "$($_.PSPath -replace '.*::','') | DisplayName=$($_.DisplayName) | InstallLocation=$($_.InstallLocation) | DisplayVersion=$($_.DisplayVersion) | Uninstall=$($_.UninstallString)" }
}
"--- shortcuts:"
foreach ($f in "Desktop", "Programs") { Get-ChildItem ([Environment]::GetFolderPath($f)) -Recurse -Filter "*Prism*" | ForEach-Object FullName }
"data folder made: $(Test-Path (Join-Path $env:APPDATA 'PrismLauncher'))"
"portable.txt: $(Test-Path (Join-Path $dir 'portable.txt'))"
"--- again over itself:"
$sw.Restart()
$p = Start-Process $setup -ArgumentList "/S" -PassThru; $null = $p.Handle
if ($p.WaitForExit(300000)) { "exit code $($p.ExitCode) after $([math]::Round($sw.Elapsed.TotalSeconds, 1)) s" } else { "STILL RUNNING" }
