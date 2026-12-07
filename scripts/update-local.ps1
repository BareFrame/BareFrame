# BareFrame Local Owner Hot-Update Script
# Compiles BareFrame locally and hot-swaps C:\Users\makaf\AppData\Local\BareFrame\BareFrame.exe
param(
  [switch]$NoLaunch
)

$ErrorActionPreference = 'Stop'
$llvmBin = "$env:USERPROFILE\.local\llvm-mingw\bin"
$env:PATH = "$env:USERPROFILE\.cargo\bin;$llvmBin;$env:PATH"
$env:RUSTUP_TOOLCHAIN = 'stable-x86_64-pc-windows-gnullvm'
$repoRoot = Split-Path -Parent $PSScriptRoot
$manifest = Join-Path $repoRoot 'src-tauri\Cargo.toml'
$builtExe = Join-Path $repoRoot 'src-tauri\target\release\BareFrame.exe'
$builtDll = Join-Path $repoRoot 'src-tauri\target\release\WebView2Loader.dll'
$installDir = Join-Path $env:LOCALAPPDATA 'BareFrame'
$installExe = Join-Path $installDir 'BareFrame.exe'
$installDll = Join-Path $installDir 'WebView2Loader.dll'

Write-Host '[1/3] Building BareFrame.exe (release)...' -ForegroundColor Cyan
& cargo build --release --manifest-path $manifest
if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit code $LASTEXITCODE" }

if (-not (Test-Path $builtExe)) {
  throw "Expected built binary at $builtExe"
}

Write-Host '[2/3] Replacing installed BareFrame.exe + WebView2Loader.dll...' -ForegroundColor Cyan
Get-Process -Name 'BareFrame' -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 400
if (-not (Test-Path $installDir)) {
  New-Item -ItemType Directory -Path $installDir -Force | Out-Null
}
Copy-Item -Path $builtExe -Destination $installExe -Force
if (Test-Path $builtDll) {
  Copy-Item -Path $builtDll -Destination $installDll -Force
}
Write-Host "[OK] Updated $installExe" -ForegroundColor Green

if (-not $NoLaunch) {
  Write-Host '[3/3] Relaunching BareFrame...' -ForegroundColor Cyan
  Start-Process -FilePath $installExe
}
