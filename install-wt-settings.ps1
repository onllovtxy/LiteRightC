$ErrorActionPreference = "Stop"

$candidates = @(
    "$env:LOCALAPPDATA\Packages\Microsoft.WindowsTerminal_8wekyb3d8bbwe\LocalState\settings.json",
    "$env:LOCALAPPDATA\Packages\Microsoft.WindowsTerminalPreview_8wekyb3d8bbwe\LocalState\settings.json",
    "$env:LOCALAPPDATA\Microsoft\Windows Terminal\settings.json"
)

$settingsPath = $candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $settingsPath) {
    throw "Windows Terminal settings.json not found."
}

$backupPath = "$settingsPath.bak"
Copy-Item -Path $settingsPath -Destination $backupPath -Force

$json = Get-Content -Path $settingsPath -Raw -Encoding UTF8 | ConvertFrom-Json
$json.copyOnSelect = $true
if ($null -eq $json.PSObject.Properties["disableAnimations"]) {
    $json | Add-Member -NotePropertyName "disableAnimations" -NotePropertyValue $true
} else {
    $json.disableAnimations = $true
}

$desiredBindings = @(
    @{ id = "Terminal.PasteFromClipboard"; keys = "f13" },
    @{ id = "Terminal.DuplicatePaneRight"; keys = "f14" },
    @{ id = "Terminal.DuplicatePaneDown";  keys = "f15" },
    @{ id = "Terminal.ClosePane";          keys = "f18" },
    @{ id = "Terminal.ResizePaneLeft";     keys = "f19" },
    @{ id = "Terminal.ResizePaneRight";    keys = "f20" },
    @{ id = "Terminal.ResizePaneUp";       keys = "f21" },
    @{ id = "Terminal.ResizePaneDown";     keys = "f22" }
)

if (-not $json.keybindings) {
    $json | Add-Member -NotePropertyName "keybindings" -NotePropertyValue @()
}

$existing = New-Object System.Collections.ArrayList
foreach ($item in $json.keybindings) {
    [void]$existing.Add($item)
}

foreach ($b in $desiredBindings) {
    $match = $existing | Where-Object { $_.id -eq $b.id -and $_.keys -eq $b.keys } | Select-Object -First 1
    if (-not $match) {
        [void]$existing.Add([PSCustomObject]$b)
    }
}

$json.keybindings = @($existing)
$json | ConvertTo-Json -Depth 16 | Set-Content -Path $settingsPath -Encoding UTF8

Write-Host "Updated Windows Terminal settings: $settingsPath"
Write-Host "Backup saved to: $backupPath"
