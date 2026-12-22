# Shared by release-now.ps1, release.ps1 and install-server.ps1 (dot-sourced): the event
# file Banada Admin follows a release by, the one-release-at-a-time lock, and the check
# that new files land where they are written. ASCII only (Windows PowerShell 5.1).

# Started from a PowerShell 7 window (or anything it started), Windows PowerShell inherits
# 7's module folders and can't load its own: Get-FileHash and others go missing.
if ($PSVersionTable.PSEdition -ne "Core") {
    $env:PSModulePath = (@($env:PSModulePath -split ';' | Where-Object { $_ -and $_ -notmatch '\\PowerShell\\(7[^\\]*\\)?Modules' }) -join ';')
}

# Set by the caller: where events go ("" = nowhere).
if (-not (Test-Path variable:script:EventsFile)) { $script:EventsFile = "" }

function Now-Seconds { [int64][Math]::Floor(([DateTime]::UtcNow - [DateTime]"1970-01-01").TotalSeconds) }

# One JSON object per line. A write that fails is retried, then dropped: it must never
# stop a release.
function Write-Event([string] $name, [hashtable] $more = @{}) {
    if (-not $script:EventsFile) { return }
    $line = @{ v = 1; t = (Now-Seconds); event = $name }
    foreach ($key in $more.Keys) { $line[$key] = $more[$key] }
    $text = (ConvertTo-Json $line -Compress -Depth 5) + "`n"
    foreach ($try in 1..5) {
        try {
            [System.IO.File]::AppendAllText($script:EventsFile, $text, (New-Object System.Text.UTF8Encoding $false))
            return
        } catch { Start-Sleep -Milliseconds 200 }
    }
}
function Write-Step([string] $id) { Write-Event "step" @{ id = $id } }
function Write-Mark([string] $id, $data = @{}) { Write-Event "mark" @{ id = $id; data = $data } }
function Write-Problem([string] $id, [string] $text) { Write-Event "problem" @{ id = $id; text = $text } }

# Held open for as long as this process lives; Windows lets go of it after a crash or a
# restart. Returns $null when another release holds it.
function Lock-Release([string] $root, [string] $owner) {
    $dir = Join-Path $root "target"
    [void](New-Item -ItemType Directory -Force $dir)
    foreach ($try in 1..10) {
        try {
            $lock = [System.IO.File]::Open((Join-Path $dir "release.lock"), "OpenOrCreate", "ReadWrite", "None")
            [System.IO.File]::WriteAllText((Join-Path $dir "release.owner"), $owner)
            return $lock
        } catch { Start-Sleep -Milliseconds 100 }
    }
    return $null
}

# Windows can quietly send the new files of a program started from inside a packaged app
# to that app's own private folder. The background server's task would never see them.
# Returns where $file really is when that is somewhere else, else "".
function Redirected-To([string] $file) {
    if ($env:OS -ne "Windows_NT") { return "" }
    try {
        if (-not ("Banada.FinalPath" -as [type])) {
            Add-Type -Namespace Banada -Name FinalPath -MemberDefinition @'
[System.Runtime.InteropServices.DllImport("kernel32.dll", CharSet = System.Runtime.InteropServices.CharSet.Unicode, SetLastError = true)]
public static extern uint GetFinalPathNameByHandle(Microsoft.Win32.SafeHandles.SafeFileHandle file, System.Text.StringBuilder path, uint size, uint flags);
'@
        }
        $open = [System.IO.File]::Open($file, "Open", "Read", "ReadWrite")
        try {
            $buffer = New-Object System.Text.StringBuilder 2048
            $length = [Banada.FinalPath]::GetFinalPathNameByHandle($open.SafeFileHandle, $buffer, 2048, 0)
        } finally { $open.Close() }
        if ($length -eq 0) { return "" }
        $real = $buffer.ToString() -replace '^\\\\\?\\', ''
        if ($real -match '\\Packages\\[^\\]+\\LocalCache\\' -and $file -notmatch '\\Packages\\') { return $real }
    } catch { }
    return ""
}

# The same question about a folder, asked with a file made (and removed) there.
function Folder-Redirected-To([string] $folder) {
    if ($env:OS -ne "Windows_NT") { return "" }
    $probe = Join-Path $folder "banada-probe-$PID.tmp"
    try {
        [System.IO.File]::WriteAllText($probe, "")
        $real = Redirected-To $probe
        Remove-Item $probe -Force -ErrorAction SilentlyContinue
        return $real
    } catch { return "" }
}
