<#
.SYNOPSIS
  Run the economy and level suite (simulated friends playing a year) and open its report.

.DESCRIPTION
  The same as `cargo economy`. The report is report.html with a CSV for every chart
  and table, in target\economy-report (under CARGO_TARGET_DIR if that is set), or in
  BANADA_SIM_OUT. It opens even when the run fails on something Broken.

  -Compare keeps the last run's folder as "<folder>-before" and starts the new
  report with what changed since then: run it, change a number, run it again
  with -Compare.

.EXAMPLE
  .\scripts\economy.ps1

.EXAMPLE
  .\scripts\economy.ps1 -Compare
#>
param([switch]$Compare)

$ErrorActionPreference = "Continue"
$root = Split-Path -Parent $PSScriptRoot
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root "target" }
if (-not $env:BANADA_SIM_OUT) { $env:BANADA_SIM_OUT = Join-Path $target "economy-report" }
$report = Join-Path $env:BANADA_SIM_OUT "report.html"
$started = Get-Date

$had = $env:BANADA_SIM_BEFORE
if ($Compare) {
    $before = $env:BANADA_SIM_OUT.TrimEnd('\', '/') + "-before"
    if (Test-Path (Join-Path $env:BANADA_SIM_OUT "headline.csv")) {
        if (Test-Path $before) { Remove-Item $before -Recurse -Force }
        Copy-Item $env:BANADA_SIM_OUT $before -Recurse
    }
    if (Test-Path (Join-Path $before "headline.csv")) { $env:BANADA_SIM_BEFORE = $before }
    else { Write-Host "No earlier run to compare with: this one will be it." }
}

Push-Location $root
cargo economy
$code = $LASTEXITCODE
Pop-Location
$env:BANADA_SIM_BEFORE = $had

# Not last run's report when this one never got that far.
if ((Test-Path $report) -and (Get-Item $report).LastWriteTime -ge $started) { Invoke-Item $report }
exit $code
