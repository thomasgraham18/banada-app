# Runs chosen parts of WinUtil (winutil.ps1) for Banada, without its window.
#
# Banada starts this as administrator with $BanadaRequest set (see run.rs).
# WinUtil's script is checked against the SHA-256 in the request, read once,
# and never started as a whole: only its functions and lists are taken from
# it, and then the same functions its own buttons call are called here.
#
# Progress goes to the request's `out` file, one JSON object per line. The
# last line has `done`. Keep this file ASCII: Windows PowerShell 5.1 reads it.

$ErrorActionPreference = 'Continue'
# Started from PowerShell 7, this would inherit its module folders, and then
# Windows PowerShell can't load its own modules (WinUtil needs some for winget).
$env:PSModulePath = @(
    [Environment]::GetFolderPath('MyDocuments') + '\WindowsPowerShell\Modules'
    "$env:ProgramFiles\WindowsPowerShell\Modules"
    "$PSHOME\Modules"
) -join ';'
$request = $BanadaRequest
$outStream = [IO.FileStream]::new($request.out, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::ReadWrite)
$outWriter = [IO.StreamWriter]::new($outStream, [Text.UTF8Encoding]::new($false))
$outWriter.AutoFlush = $true

function Write-BanadaLine {
    param([hashtable]$Line)
    $json = $Line | ConvertTo-Json -Compress -Depth 5
    [Threading.Monitor]::Enter($outWriter)
    try { $outWriter.WriteLine($json) } finally { [Threading.Monitor]::Exit($outWriter) }
}

try {
    $bytes = [IO.File]::ReadAllBytes($request.script)
    $sha = [Security.Cryptography.SHA256]::Create()
    $hash = ([BitConverter]::ToString($sha.ComputeHash($bytes)) -replace '-', '').ToLowerInvariant()
    if ($hash -ne $request.sha256) { throw 'WinUtil was changed after Banada checked it.' }
    $text = [Text.UTF8Encoding]::new($false).GetString($bytes).TrimStart([char]0xFEFF)

    $tokens = $null
    $parseErrors = $null
    $ast = [Management.Automation.Language.Parser]::ParseInput($text, [ref]$tokens, [ref]$parseErrors)
    if ($parseErrors.Count -gt 0) { throw 'This WinUtil release could not be read.' }

    # Everything up to the point where WinUtil decides how to start: its
    # functions, the shared $sync table and the lists. Its admin check, its
    # relaunch and its window are left out.
    $parts = [Collections.Generic.List[string]]::new()
    $foundStart = $false
    foreach ($statement in $ast.EndBlock.Statements) {
        $source = $statement.Extent.Text
        if ($statement -is [Management.Automation.Language.IfStatementAst] -and $source -match '^if \(\$Preset -or \$Config\)') {
            $foundStart = $true
            break
        }
        $keep = $statement -is [Management.Automation.Language.FunctionDefinitionAst] -or
            ($statement -is [Management.Automation.Language.AssignmentStatementAst] -and
                $source -match '^\$(sync|PARAM_OFFLINE|inputXML|WinUtilAutounattendXml|winutildir|dateTime)\b') -or
            $source -match '^\$sync\.configs\.\w+\.PSObject\.Properties \| ForEach-Object'
        if ($keep) { $parts.Add($source) }
    }
    if (-not $foundStart) { throw 'This WinUtil release starts in a way Banada does not know.' }
    . ([scriptblock]::Create($parts -join "`r`n"))

    $needed = 'Initialize-WinUtilRunspacePool', 'Close-WinUtilRunspacePool', 'Start-WinUtilJob', 'Step-WinUtilJob',
        'Write-WinUtilConsoleProgress', 'Show-WinUtilMessage', 'Invoke-WPFtweaksbutton', 'Invoke-WPFundoall',
        'Invoke-WPFToggleSelections', 'Invoke-WPFFeatureInstall', 'Invoke-WPFInstall', 'Invoke-WPFUnInstall',
        'Invoke-WPFAppxRemoval', 'Invoke-WPFButton', 'Set-WinUtilRegistryComboState', 'Stop-WinUtilActiveWork'
    $missing = @($needed | Where-Object { -not (Get-Command $_ -CommandType Function -ErrorAction SilentlyContinue) })
    if ($missing.Count -gt 0) { throw "This WinUtil release no longer has: $($missing -join ', ')" }

    $sync.logPath = $request.log
    $sync.BanadaOut = $outWriter
    $sync.BanadaStep = 0

    # WinUtil prints progress here when it has no window. The workers copy
    # every function when the pool opens, so this must be set before that.
    function Write-WinUtilConsoleProgress {
        param([string]$Status, [int]$Percent = -1)
        $line = @{ step = $sync.BanadaStep; status = "$Status"; percent = $Percent } | ConvertTo-Json -Compress
        [Threading.Monitor]::Enter($sync.BanadaOut)
        try { $sync.BanadaOut.WriteLine($line) } finally { [Threading.Monitor]::Exit($sync.BanadaOut) }
    }
    Initialize-WinUtilRunspacePool | Out-Null

    # From here on, and only for questions asked before a job starts: the
    # person has already said yes in Banada. A question from inside a job
    # still gets WinUtil's own answer for "nobody is there": no.
    function Show-WinUtilMessage {
        param([string]$Message, [string]$Title, $Button = 'OK', $Icon)
        if ("$Button" -like 'YesNo*') { return 'Yes' }
        return 'OK'
    }

    function Set-BanadaSelection {
        param([string]$List, $Keys)
        foreach ($name in 'selectedApps', 'selectedTweaks', 'selectedToggles', 'selectedFeatures', 'selectedAppx') {
            $sync[$name] = [Collections.Generic.List[string]]::new()
        }
        $sync['WPFchangedns'] = $null
        if ($List) { foreach ($key in @($Keys)) { $sync[$List].Add([string]$key) } }
    }

    $stopped = $false
    $index = 0
    foreach ($step in @($request.steps)) {
        if (Test-Path -LiteralPath $request.stop) { $stopped = $true; break }
        $sync.BanadaStep = $index
        Write-BanadaLine @{ step = $index; status = ''; percent = 0 }
        $errorsBefore = $sync.LoggedErrors.Count
        $sync.LastJobResult = $null
        $problem = $null
        try {
            switch ($step.kind) {
                'tweaks' { Set-BanadaSelection 'selectedTweaks' $step.keys; Invoke-WPFtweaksbutton | Out-Null }
                'undo' { Set-BanadaSelection 'selectedTweaks' $step.keys; Invoke-WPFundoall | Out-Null }
                'toggles_on' { Set-BanadaSelection 'selectedToggles' $step.keys; Invoke-WPFToggleSelections | Out-Null }
                'features' { Set-BanadaSelection 'selectedFeatures' $step.keys; Invoke-WPFFeatureInstall | Out-Null }
                'install' { Set-BanadaSelection 'selectedApps' $step.keys; Invoke-WPFInstall | Out-Null }
                'uninstall' { Set-BanadaSelection 'selectedApps' $step.keys; Invoke-WPFUnInstall | Out-Null }
                'remove_built_in' { Set-BanadaSelection 'selectedAppx' $step.keys; Invoke-WPFAppxRemoval | Out-Null }
                'dns' {
                    Set-BanadaSelection
                    $sync['WPFchangedns'] = [pscustomobject]@{ text = [string]$step.value }
                    Invoke-WPFtweaksbutton | Out-Null
                }
                'choice' {
                    $registry = $sync.configs.tweaks.($step.keys[0]).registry
                    if (-not $registry) { throw 'This choice is not in this WinUtil release.' }
                    Set-WinUtilRegistryComboState -Registry $registry -State ([string]$step.value)
                }
                'button' { Set-BanadaSelection; Invoke-WPFButton -Button ([string]$step.keys[0]) | Out-Null }
                # Goes through WinUtil's own job code and changes nothing.
                'selftest' {
                    Start-WinUtilJob -Name 'SelfTest' -ScriptBlock { Step-WinUtilJob -Status 'Self-test' -Percent 50 } | Out-Null
                }
                default { throw "Unknown step $($step.kind)" }
            }

            $clock = [Diagnostics.Stopwatch]::StartNew()
            while ($sync.ActiveJob) {
                if (Test-Path -LiteralPath $request.stop) {
                    $stopped = $true
                    Stop-WinUtilActiveWork -TimeoutSeconds 120 | Out-Null
                    break
                }
                if ($clock.Elapsed.TotalMinutes -ge 60) {
                    $problem = 'It took more than an hour, so it was stopped.'
                    Stop-WinUtilActiveWork -TimeoutSeconds 120 | Out-Null
                    break
                }
                Start-Sleep -Milliseconds 200
            }
        } catch {
            $problem = $_.Exception.Message
        }
        $errors = @()
        if ($sync.LoggedErrors.Count -gt $errorsBefore) {
            $errors = @($sync.LoggedErrors.GetRange($errorsBefore, $sync.LoggedErrors.Count - $errorsBefore))
        }
        if ($problem) { $errors += $problem }
        $warnings = if ($sync.LastJobResult) { [int]$sync.LastJobResult.Warnings } else { 0 }
        Write-BanadaLine @{ step = $index; ended = $true; errors = @($errors | Select-Object -First 20 | ForEach-Object { "$_" }); warnings = $warnings }
        # The person asked for a way back first: without it, change nothing.
        if (@($step.keys) -contains 'WPFTweaksRestorePoint' -and ($errors.Count -gt 0 -or $warnings -gt 0)) {
            throw 'The restore point could not be made. To go on without one, untick it and try again.'
        }
        $index++
        # After a stop or a timeout something may still be winding down:
        # never start the next step beside it.
        if ($stopped -or $sync.ActiveJob) { break }
    }
    Write-BanadaLine @{ done = $true; stopped = $stopped }
    $code = 0
} catch {
    Write-BanadaLine @{ done = $true; failed = "$($_.Exception.Message)" }
    $code = 1
} finally {
    if ($sync -and $sync.runspace) { try { Close-WinUtilRunspacePool | Out-Null } catch { Write-Verbose "$_" } }
    $outWriter.Dispose()
}
exit $code
