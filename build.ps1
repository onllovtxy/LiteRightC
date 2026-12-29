param(
    [switch]$Run,
    [switch]$Package,
    [string]$Version = "0.1.0"
)

$ErrorActionPreference = "Stop"
$dir = Split-Path -Parent $MyInvocation.MyCommand.Path
$csc = "C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
$wpfDir = "C:\Windows\Microsoft.NET\Framework64\v4.0.30319\WPF"
$outExe = Join-Path $dir "LiteRightC.exe"
$icoPath = Join-Path $dir "assets\LiteRightC.ico"
$asmInfoPath = Join-Path $dir "AssemblyInfo.g.cs"

if (-not (Test-Path $csc)) {
    throw "csc.exe not found at $csc"
}

Get-Process -Name "LiteRightC" -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 150

$asmVersion = "$Version.0"
$asmInfo = @"
using System.Reflection;
[assembly: AssemblyTitle("LiteRightC")]
[assembly: AssemblyDescription("Lightweight single-row icon right-click menu & pane drag resizer for Windows Terminal")]
[assembly: AssemblyProduct("LiteRightC")]
[assembly: AssemblyVersion("$asmVersion")]
[assembly: AssemblyFileVersion("$asmVersion")]
"@
Set-Content -Path $asmInfoPath -Value $asmInfo -Encoding UTF8

try {
    $argsList = @(
        "/nologo",
        "/target:winexe",
        "/platform:x64",
        "/optimize+",
        "/utf8output",
        "/win32manifest:$(Join-Path $dir 'app.manifest')"
    )
    if (Test-Path $icoPath) {
        $argsList += "/win32icon:$icoPath"
    }
    $argsList += @(
        "/out:$outExe",
        "/r:System.dll",
        "/r:System.Core.dll",
        "/r:System.Drawing.dll",
        "/r:System.Windows.Forms.dll",
        "/r:System.Xaml.dll",
        "/r:$wpfDir\WindowsBase.dll",
        "/r:$wpfDir\PresentationCore.dll",
        "/r:$wpfDir\PresentationFramework.dll",
        (Join-Path $dir "LiteRightC.cs"),
        $asmInfoPath
    )

    & $csc @argsList
    if ($LASTEXITCODE -ne 0) {
        throw "Compilation failed with exit code $LASTEXITCODE"
    }
}
finally {
    Remove-Item -Path $asmInfoPath -Force -ErrorAction SilentlyContinue
}

Write-Host "Built successfully: $outExe (v$Version)"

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
