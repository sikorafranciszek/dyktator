# build.ps1 — produkcyjny build Dyktatora.
# Wymagania: cmake, LLVM, CUDA Toolkit, MSVC Build Tools, Node, npm. Patrz DEVELOPMENT.md.

$ErrorActionPreference = 'Stop'

Write-Output "=== Dyktator production build ==="
Write-Output ""

# 1. Kopiuj CUDA runtime DLLs do resources/ (bundle weźmie je do MSI).
Write-Output "[1/4] Kopiuję CUDA runtime DLLs do resources/"
& "$PSScriptRoot\scripts\copy-cuda-dlls.ps1"
Write-Output ""

# 2. npm install (idempotent — jeśli node_modules jest aktualne, no-op).
Write-Output "[2/4] npm install"
& npm install
if ($LASTEXITCODE -ne 0) { throw "npm install failed" }
Write-Output ""

# 3. npm run tauri build — Vite production + cargo release + bundler.
Write-Output "[3/4] npm run tauri build (~10-20 min: cargo release rebuild + CUDA kernels)"
& npm run tauri build
if ($LASTEXITCODE -ne 0) { throw "tauri build failed" }
Write-Output ""

# 4. Pokaż wynik.
Write-Output "[4/4] Artefakty:"
$bundle = 'src-tauri\target\release\bundle'
if (Test-Path "$bundle\msi") {
    Get-ChildItem "$bundle\msi\*.msi" | ForEach-Object {
        Write-Output "  MSI:  $($_.FullName) ($([math]::Round($_.Length/1MB,1)) MB)"
    }
}
if (Test-Path "$bundle\nsis") {
    Get-ChildItem "$bundle\nsis\*.exe" | ForEach-Object {
        Write-Output "  NSIS: $($_.FullName) ($([math]::Round($_.Length/1MB,1)) MB)"
    }
}
Write-Output ""
Write-Output "Done."
