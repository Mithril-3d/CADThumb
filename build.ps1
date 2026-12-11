$ErrorActionPreference = 'Stop'

$targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $PSScriptRoot 'target' }

# 1. Build the native COM thumbnail provider DLL first
cargo build --release -p cadthumb-shell
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$dllPath = Join-Path $targetDir 'release\CADThumb.dll'
$env:CADTHUMB_DLL_PATH = $dllPath

# 2. Build the standalone all-in-one installer EXE (embeds CADThumb.dll inside)
cargo build --release -p cadthumb-setup --features embed-dll
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

New-Item -ItemType Directory -Path dist -Force | Out-Null
Remove-Item -Path dist\* -Force -ErrorAction SilentlyContinue
Copy-Item -Path $dllPath -Destination dist\ -Force
Copy-Item -Path (Join-Path $targetDir 'release\CADThumb-Setup.exe') -Destination dist\ -Force
Compress-Archive -Path dist\CADThumb-Setup.exe, dist\CADThumb.dll, LICENSE, README.md, README.ja.md -DestinationPath dist\CADThumb-Windows-x64.zip -Force
Write-Host "Build complete: dist\CADThumb-Setup.exe (standalone) and dist\CADThumb-Windows-x64.zip" -ForegroundColor Green
