<#
.SYNOPSIS
  Has Banada Bot post a new Banada release in Discord.

.DESCRIPTION
  release-now.ps1 runs this once the live download is checked. The bot's address and link
  token are read from <workspace>\discord.json (the folder beside -Site), the file Banada
  Admin writes on its Health page; nothing of the bot's own is read. "Post pack updates"
  switched off there also keeps releases quiet.

  Exit code 0: posted, or nothing to do. 1: it couldn't be posted (the release stands).

.EXAMPLE
  .\scripts\announce-app.ps1 -Version 1.2.3 -Notes "- Something new" -Preview   # posts nothing
#>
param(
    [string] $Site = (Join-Path $env:USERPROFILE "Documents\banada-workspace\site"),
    [Parameter(Mandatory = $true)] [string] $Version,
    [string] $Notes,
    [string] $NotesFile,
    # Only print what would be posted.
    [switch] $Preview
)

$ErrorActionPreference = "Stop"
try {
    if ($NotesFile) { $Notes = [System.IO.File]::ReadAllText($NotesFile, [System.Text.Encoding]::UTF8) }
    $Notes = "$Notes".Trim() -replace "`r`n", "`n"
    if ($Notes.Length -gt 3000) { $Notes = $Notes.Substring(0, 2999) + [char]0x2026 }

    $url = "http://127.0.0.1:3000"
    $token = ""
    $file = Join-Path (Split-Path -Parent ([System.IO.Path]::GetFullPath($Site))) "discord.json"
    if (Test-Path $file) {
        $link = [System.IO.File]::ReadAllText($file) | ConvertFrom-Json
        if ($link.announce -eq $false) { Write-Host "  Discord: not posted, ""Post pack updates"" is off in Banada Admin."; exit 0 }
        if ($null -ne $link.url) { $url = "$($link.url)".Trim().TrimEnd("/") }
        $token = "$($link.token)".Trim()
    }

    if ($Preview) {
        Write-Host "Discord post (not sent):"
        Write-Host "  Banada $Version is out"
        $Notes -split "`n" | ForEach-Object { Write-Host "  $_" }
        if (-not ($url -and $token)) { Write-Host "  (The bot isn't set up in Banada Admin, so a release couldn't post this.)" }
        exit 0
    }
    if (-not ($url -and $token)) { throw "the bot isn't set up (Banada Admin: Health, Discord)." }

    $body = @{ pack = "Banada"; version = $Version; kind = "app"; notes = $Notes } | ConvertTo-Json
    # As bytes: Windows PowerShell would send a string as Latin-1.
    $answer = Invoke-RestMethod -UseBasicParsing -Method Post -Uri "$url/api/banada/announce" -TimeoutSec 30 `
        -Headers @{ Authorization = "Bearer $token" } -ContentType "application/json; charset=utf-8" `
        -Body ([System.Text.Encoding]::UTF8.GetBytes($body))
    Write-Host "  Discord: posted in #$($answer.channel)."
    exit 0
} catch {
    Write-Host "  Discord: Banada $Version wasn't announced: $($_.Exception.Message)" -ForegroundColor Yellow
    exit 1
}
