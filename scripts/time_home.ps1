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

function Time-Home([string]$checkout, [string]$label) {
    Push-Location $checkout
    try {
        cargo run --release -p banada-ui --example home_speed -- $Out $label
        if ($LASTEXITCODE -ne 0) { throw "timing $label failed" }
    } finally { Pop-Location }
}

if (-not (Test-Path $old)) {
    git -C $repo worktree add --detach $old v0.100.0
    if ($LASTEXITCODE -ne 0) { throw "could not check out v0.100.0 (try: git fetch --tags)" }
}
# The same program, without what is newer than 0.100.0.
$lines = Get-Content -Encoding UTF8 (Join-Path $repo "ui\examples\home_speed.rs") | Where-Object { $_ -notmatch "// new since 0\.100" }
[IO.File]::WriteAllLines((Join-Path $old "ui\examples\home_speed.rs"), [string[]]$lines)

Add-Content -Path $Out -Value "== $(Get-Date -Format s)"
Time-Home $repo "now"
Time-Home $old "0.100.0"
Write-Host "Results: $Out"
Get-Content $Out
