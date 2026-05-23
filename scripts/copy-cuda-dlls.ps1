# Kopiuje wymagane CUDA runtime DLLs do target/{debug,release}/
# żeby exe je znalazł. Konieczne po świeżym `cargo clean` lub na nowej maszynie.
#
# CUDA 13 trzyma DLLs w bin\x64\ (wcześniejsze wersje miały je w bin\).
# Aplikacja na release (Phase 8) bundle'uje je przez tauri.conf.json.

$ErrorActionPreference = 'Stop'

$cudaPath = $env:CUDA_PATH
if (-not $cudaPath) {
    $cudaPath = 'C:\Program Files\NVIDIA GPU Computing Toolkit\CUDA\v13.2'
}
$cudaBinX64 = Join-Path $cudaPath 'bin\x64'
if (-not (Test-Path $cudaBinX64)) {
    # Fallback dla starszych CUDA (DLLs w bin\)
    $cudaBinX64 = Join-Path $cudaPath 'bin'
}
if (-not (Test-Path $cudaBinX64)) {
    Write-Error "Nie znalazłem CUDA bin dir. Sprawdź `$env:CUDA_PATH lub zainstaluj CUDA Toolkit."
    exit 1
}

$projectRoot = Split-Path -Parent $PSScriptRoot
$targets = @(
    (Join-Path $projectRoot 'src-tauri\target\debug')
    (Join-Path $projectRoot 'src-tauri\target\release')
    (Join-Path $projectRoot 'src-tauri\resources')   # bundled w MSI/NSIS
)

$patterns = @('cudart64_*.dll', 'cublas64_*.dll', 'cublasLt64_*.dll')

foreach ($tgt in $targets) {
    # resources/ MUSI istnieć (bundle.resources w tauri.conf.json wskazuje na nią)
    if ($tgt -like '*resources*') {
        New-Item -ItemType Directory -Force -Path $tgt | Out-Null
    }
    if (-not (Test-Path $tgt)) {
        Write-Output "Skip (no target dir): $tgt"
        continue
    }
    Write-Output "→ $tgt"
    foreach ($p in $patterns) {
        Get-ChildItem -Path $cudaBinX64 -Filter $p -ErrorAction SilentlyContinue | ForEach-Object {
            Copy-Item -Path $_.FullName -Destination $tgt -Force
            Write-Output "  Copied $($_.Name) ($([math]::Round($_.Length/1MB,1)) MB)"
        }
    }
}
