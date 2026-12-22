<#
.SYNOPSIS
  Run the economy and level suite (simulated friends playing a year) and open its report.

.DESCRIPTION
  The same as `cargo economy`. The report is report.html with a CSV for every chart
  and table, in target\economy-report (under CARGO_TARGET_DIR if that is set), or in
  BANADA_SIM_OUT. It opens even when the run fails on something Broken.

.EXAMPLE
  .\scripts\economy.ps1
#>
param()

$ErrorActionPreference = "Continue"
$root = Split-Path -Parent $PSScriptRoot
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root "target" }
if (-not $env:BANADA_SIM_OUT) { $env:BANADA_SIM_OUT = Join-Path $target "economy-report" }
$report = Join-Path $env:BANADA_SIM_OUT "report.html"
$started = Get-Date

Push-Location $root
cargo economy
$code = $LASTEXITCODE
Pop-Location

# Not last run's report when this one never got that far.
if ((Test-Path $report) -and (Get-Item $report).LastWriteTime -ge $started) { Invoke-Item $report }
exit $code
