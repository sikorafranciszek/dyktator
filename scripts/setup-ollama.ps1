# Setup Ollama dla Dyktator post-processing.
# Sprawdza czy ollama działa, pulluje Bielika (PL LLM fine-tuned na polskim).
#
# Bielik-11B-v2.3-Instruct-Q4_K_M ~7 GB. Mniejsze warianty: Q4_0 (~7GB), Q5_K_M (~8GB).
# Lista modeli na: https://huggingface.co/speakleash/bielik-11b-v2.3-instruct-GGUF

$ErrorActionPreference = 'Stop'

# 1. Czy ollama zainstalowane?
$ollama = Get-Command ollama -ErrorAction SilentlyContinue
if (-not $ollama) {
    Write-Output "Ollama nie zainstalowane. Pobierz: https://ollama.com/download"
    Write-Output "Albo: winget install --source winget Ollama.Ollama"
    exit 1
}
Write-Output "ollama: $($ollama.Source)"

# 2. Czy daemon działa?
try {
    $null = Invoke-WebRequest -Uri 'http://127.0.0.1:11434/api/tags' -UseBasicParsing -TimeoutSec 2
    Write-Output "Daemon Ollama działa"
} catch {
    Write-Output "Daemon Ollama nie działa. Uruchom w osobnym terminalu: ollama serve"
    Write-Output "Następnie odpal ten skrypt ponownie."
    exit 1
}

# 3. Pulluj Bielika
$model = if ($args.Count -gt 0) { $args[0] } else { 'SpeakLeash/bielik-11b-v2.3-instruct:Q4_K_M' }
Write-Output ""
Write-Output "Pobieranie modelu: $model"
Write-Output "(może potrwać kilka minut, ~7 GB)"
& ollama pull $model

# 4. Lista zainstalowanych modeli
Write-Output ""
Write-Output "=== Dostępne modele Ollama ==="
& ollama list

Write-Output ""
Write-Output "Skopiuj nazwę modelu do Dyktator → Ustawienia → Post-processing → Ollama → Model."
