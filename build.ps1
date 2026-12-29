param(
    [switch]$Run
)

$ErrorActionPreference = "Stop"
$dir = Split-Path -Parent $MyInvocation.MyCommand.Path
$csc = "C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
$wpfDir = "C:\Windows\Microsoft.NET\Framework64\v4.0.30319\WPF"
$outExe = Join-Path $dir "LiteRightC.exe"

if (-not (Test-Path $csc)) {
    throw "csc.exe not found at $csc"
}

Get-Process -Name "LiteRightC" -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 150

$argsList = @(
    "/nologo",
    "/target:winexe",
    "/platform:x64",
    "/optimize+",
    "/utf8output",
    "/win32manifest:$(Join-Path $dir 'app.manifest')",
    "/out:$outExe",
    "/r:System.dll",
    "/r:System.Core.dll",
    "/r:System.Drawing.dll",
    "/r:System.Windows.Forms.dll",
    "/r:System.Xaml.dll",
    "/r:$wpfDir\WindowsBase.dll",
    "/r:$wpfDir\PresentationCore.dll",
    "/r:$wpfDir\PresentationFramework.dll",
    (Join-Path $dir "LiteRightC.cs")
)

& $csc @argsList
if ($LASTEXITCODE -ne 0) {
    throw "Compilation failed with exit code $LASTEXITCODE"
}

Write-Host "Built successfully: $outExe"

if ($Run) {
    Start-Process -FilePath $outExe
    Write-Host "Launched LiteRightC.exe"
}
