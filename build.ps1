$ErrorActionPreference = 'Stop'

# 1. Build the native COM thumbnail provider DLL first
cargo build --release -p cadthumb-shell
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

# 2. Build the standalone all-in-one installer EXE (embeds CADThumb.dll inside)
cargo build --release -p cadthumb-setup --features embed-dll
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

New-Item -ItemType Directory -Path dist -Force | Out-Null
Remove-Item -Path dist\* -Force -ErrorAction SilentlyContinue
Copy-Item -Path target\release\CADThumb.dll -Destination dist\ -Force
Copy-Item -Path target\release\CADThumb-Setup.exe -Destination dist\ -Force
Compress-Archive -Path dist\CADThumb-Setup.exe, dist\CADThumb.dll, LICENSE, README.md -DestinationPath dist\CADThumb-Windows-x64.zip -Force
Write-Host "Build complete: dist\CADThumb-Setup.exe (standalone) and dist\CADThumb-Windows-x64.zip" -ForegroundColor Green
