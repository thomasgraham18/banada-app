# Times Home on this PC's graphics card at each Graphics setting, with weather,
# shadows and ice and without them, and Potato against 0.100.0.
# Run it from a checkout of the branch that has it. It reads no one's Banada: the
# village shown is made up (ui/examples/home_speed.rs). A window opens for about
# two minutes; leave it in front.
#
#   powershell -ExecutionPolicy Bypass -File scripts\time_home.ps1
param(
    [string]$Out = "C:\Users\thomas\AppData\Local\banada-build-cache\home-speed.txt"
)
$ErrorActionPreference = "Stop"
$env:CARGO_TARGET_DIR = "C:\Users\thomas\AppData\Local\banada-build-cache"
$repo = Split-Path -Parent $PSScriptRoot
# Kept afterwards, and used again next time.
$old = Join-Path (Split-Path -Parent $repo) "banada-app-timing-0.100.0"

# Cargo can't tell two checkouts apart in one target folder: it takes the one it
# built last for up to date. New times on every source make it build again.
function Update-Times([string]$checkout) {
    $now = Get-Date
    Get-ChildItem -Path (Join-Path $checkout "core"), (Join-Path $checkout "ui") -Recurse -File |
        ForEach-Object { $_.LastWriteTime = $now }
}

function Build-Timing([string]$checkout, [string]$label) {
    Update-Times $checkout
    Push-Location $checkout
    try {
        cargo build --release -p banada-ui --example home_speed
        if ($LASTEXITCODE -ne 0) { throw "building $label failed" }
    } finally { Pop-Location }
    $copy = Join-Path $env:CARGO_TARGET_DIR "release\examples\home_speed_$label.exe"
    Copy-Item (Join-Path $env:CARGO_TARGET_DIR "release\examples\home_speed.exe") $copy -Force
    return $copy
}

if (-not (Test-Path $old)) {
    git -C $repo worktree add --detach $old v0.100.0
    if ($LASTEXITCODE -ne 0) { throw "could not check out v0.100.0 (try: git fetch --tags)" }
}
# The same program, without what is newer than 0.100.0.
$lines = Get-Content -Encoding UTF8 (Join-Path $repo "ui\examples\home_speed.rs") | Where-Object { $_ -notmatch "// new since 0\.100" }
[IO.File]::WriteAllLines((Join-Path $old "ui\examples\home_speed.rs"), [string[]]$lines)

$before = Build-Timing $old "0.100.0"
$after = Build-Timing $repo "now"
if ((Get-FileHash $before).Hash -eq (Get-FileHash $after).Hash) {
    throw "both builds are the same program, so the numbers would mean nothing"
}

Add-Content -Path $Out -Value "== $(Get-Date -Format s)"
& $after $Out "now" | Out-Host
if ($LASTEXITCODE -ne 0) { throw "timing now failed" }
& $before $Out "0.100.0" | Out-Host
if ($LASTEXITCODE -ne 0) { throw "timing 0.100.0 failed" }

# The main checkout shares the target folder: its next build must not take
# what was built here for its own.
$main = Split-Path -Parent (git -C $repo rev-parse --path-format=absolute --git-common-dir)
Update-Times $main
Write-Host "Results: $Out"
Get-Content $Out
