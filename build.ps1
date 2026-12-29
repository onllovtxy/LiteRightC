param(
    [switch]$Run,
    [switch]$Package,
    [string]$Version = ""
)

$ErrorActionPreference = "Stop"
$dir = Split-Path -Parent $MyInvocation.MyCommand.Path
$cargoToml = Join-Path $dir "Cargo.toml"

if ([string]::IsNullOrWhiteSpace($Version)) {
    $tomlText = Get-Content -Path $cargoToml -Raw -Encoding UTF8
    if ($tomlText -match '(?m)^version\s*=\s*"([^"]+)"') {
        $Version = $Matches[1]
    } else {
        $Version = "0.1.0"
    }
}

# Only stop LiteRightC if running from this project directory (never kill user's installed copy)
Get-Process -Name "LiteRightC" -ErrorAction SilentlyContinue | Where-Object {
    $_.Path -and $_.Path.StartsWith($dir, [System.StringComparison]::OrdinalIgnoreCase)
} | Stop-Process -Force
Start-Sleep -Milliseconds 150

Push-Location $dir
try {
    & cargo build --release
    if ($LASTEXITCODE -ne 0) {
        throw "Cargo build failed with exit code $LASTEXITCODE"
    }
}
finally {
    Pop-Location
}

$outExe = Join-Path $dir "target\release\LiteRightC.exe"
if (-not (Test-Path $outExe)) {
    throw "Built executable not found at $outExe"
}

Write-Host "Built Rust release binary: $outExe (v$Version)"

if ($Package) {
    $isccCandidates = @(
        "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
        "C:\Program Files (x86)\Inno Setup 6\ISCC.exe",
        "C:\Program Files\Inno Setup 6\ISCC.exe"
    )
    $iscc = $isccCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1
    if (-not $iscc) {
        $cmd = Get-Command iscc -ErrorAction SilentlyContinue
        if ($cmd) { $iscc = $cmd.Source }
    }
    if (-not $iscc) {
        throw "Inno Setup 6 (ISCC.exe) not found. Please install Inno Setup 6."
    }

    $issPath = Join-Path $dir "installer\LiteRightC.iss"
    & $iscc "/DMyAppVersion=$Version" $issPath
    if ($LASTEXITCODE -ne 0) {
        throw "Inno Setup packaging failed with exit code $LASTEXITCODE"
    }

    $setupExe = Join-Path $dir "dist\LiteRightC-$Version-x86_64-setup.exe"
    Write-Host "Packaged installer successfully: $setupExe"
}

if ($Run) {
    Start-Process -FilePath $outExe
    Write-Host "Launched LiteRightC.exe"
}
