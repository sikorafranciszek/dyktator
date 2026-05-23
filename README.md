# Dyktator

**Voice-to-text dla Windows, wyłącznie po polsku.** Trzymasz skrót, mówisz, puszczasz — tekst pojawia się w aktywnym oknie. Wszystko lokalnie (whisper.cpp na GPU), bez wysyłania audio do chmury. Opcjonalnie AI post-processing przez Bielika (lokalnie) lub Claude (cloud).

![status](https://img.shields.io/badge/status-active-brightgreen) ![platform](https://img.shields.io/badge/platform-Windows%2010%2F11-blue) ![license](https://img.shields.io/badge/license-MIT-lightgrey)

## Co potrafi

- **Globalny push-to-talk** w dowolnej aplikacji (Notepad, Word, Chrome, VS Code, Slack…)
- **Whisper medium na GPU** — ~0.12× realtime na RTX 4060 Ti (10s mowy = 1.2s transkrypcji)
- **Polskie diakrytyki** — perfekcyjnie (ą, ć, ę, ł, ń, ó, ś, ź, ż)
- **Post-processing PL** — polskie cudzysłowy „…", kapitalizacja, interpunkcja
- **Tryby LLM** — Plain / Mail formalny / Slack / Commit message (EN) / Kod
- **Słownik własny** — wstrzykiwany do prompta Whispera (nazwy firm, branżowe terminy)
- **Historia** — ostatnie 50 wpisów (SQLite), search, re-paste
- **Tray icon + transparent overlay** — minimalne distrakcje
- **Konfigurowalny hotkey, mikrofon, model, metoda wklejania**
- **Brak telemetrii. Brak analytics. Brak crash reportingu.**

## Wymagania sprzętowe

- **Windows 10/11**
- **NVIDIA GPU** z ≥4 GB VRAM (zalecane; możliwy build CPU-only ale wolny)
- **~3 GB miejsca** (1.5 GB model + 1.5 GB binarka + CUDA runtime)

## Instalacja

1. Pobierz `Dyktator_x.y.z_x64-setup.exe` (NSIS) lub `Dyktator_x.y.z_x64.msi` z [Releases](https://github.com/sikorafranciszek/dyktator/releases) (gdy dostępne).
2. Zainstaluj. Pierwsze uruchomienie pokaże wizard — wybierz model (zalecany Medium) i poczekaj na pobranie (~1.5 GB, jednorazowo).
3. Wciśnij `Ctrl+Shift+Space`, mów, puść.

> Dla deweloperów: zobacz [DEVELOPMENT.md](DEVELOPMENT.md).

## Domyślny workflow

```
[trzymasz Ctrl+Shift+Space]
     ↓
[mówisz po polsku]
     ↓
[puszczasz skrót]
     ↓
[overlay: nagrywam → transkrybuję → wklejam]
     ↓
[tekst pojawia się w aktywnym oknie]
```

Cała pętla: ~1-2 sekundy na 5-sekundową wypowiedź (GPU CUDA).

## Konfiguracja

Otwórz **Ustawienia** (lewy klik tray) — wszystko jest klikalne:

| Sekcja | Co konfigurujesz |
|---|---|
| **Skrót** | Hotkey push-to-talk (default: `Ctrl+Shift+Space`) |
| **Mikrofon** | System default lub konkretne urządzenie |
| **Model Whispera** | Small / Medium / Large-v3 (jakość ↔ szybkość) |
| **Metoda wklejania** | Clipboard+Ctrl+V (szybkie, default) lub SendInput Unicode (działa w polach blokujących paste) |
| **Uruchamianie z Windows** | Start z systemem |
| **Post-processing** | Reguły PL (zawsze ON), opcjonalnie LLM (Bielik via Ollama lub Claude API) |
| **Słownik własny** | Nazwy/akronimy/imiona które Whisper często myli |

## Post-processing — przykład

Bez LLM (tylko reguły PL):

> *„ej no sprawdziłem ten error i wszystko ok"*
> →
> Ej no sprawdziłem ten error i wszystko ok.

Z Mail formalny (Bielik):

> *„ej no sprawdziłem ten error i wszystko ok"*
> →
> Sprawdziłem zgłoszony błąd — wszystko jest w porządku.

## Prywatność

Dyktator wykonuje połączenia sieciowe **tylko** w trzech przypadkach:

1. **Pobranie modelu Whispera** z `huggingface.co` — jednorazowo, przy pierwszym uruchomieniu.
2. **Ollama** na `localhost:11434` — tylko jeśli włączysz LLM post-processing z Bielikiem.
3. **Anthropic API** na `api.anthropic.com` — tylko jeśli włączysz LLM z Claude i podasz API key.

Audio NIGDY nie opuszcza komputera. Whisper.cpp działa lokalnie na GPU/CPU.

Dane lokalne:

- `%APPDATA%\Dyktator\settings.json` — ustawienia
- `%APPDATA%\Dyktator\models\ggml-*.bin` — modele Whispera
- `%APPDATA%\Dyktator\history.db` — historia (cap 50 wpisów)
- `%APPDATA%\Dyktator\logs\dyktator.YYYY-MM-DD` — logi (rolling daily)
- `%APPDATA%\Dyktator\debug\*.wav` — opcjonalne debug nagrania

## FAQ

### „Hotkey is already registered"

Inna aplikacja zarejestrowała `Ctrl+Shift+Space`. Otwórz Ustawienia → Skrót → zmień na np. `Ctrl+Shift+D`.

### Whisper transkrybuje cisza/garbage (`[TEST]`, `[Music]`)

Wybrałeś niewłaściwy mikrofon. UI ostrzeże gdy RMS < 0.001. Zmień mic w Ustawieniach, najlepiej zacznij od `(system default)`.

### Brak GPU / NVIDIA — Whisper jest wolny

Z medium na CPU: 4-6× realtime (10s mowy = 40-60s transkrypcji). Rozważ model small (~470 MB), lub kup używaną GTX 1660+ (8GB VRAM nie wymagane dla small/medium).

### Diakrytyki nie idą do gier / niektórych password fields

Przełącz w Ustawieniach → Metoda wklejania → **SendInput Unicode**. Wolniejsze, ale działa wszędzie.

### Slack/Electron czasem wkleja stary clipboard

Zwiększ opóźnienie przywrócenia schowka w Ustawieniach → Metoda wklejania → suwak (default 200ms, dla wolnych Electron apek spróbuj 500ms).

### Bielik nie pulluje się

Patrz `scripts/setup-ollama.ps1`. Wymaga uruchomionego `ollama serve` (osobny terminal).

## Licencja

MIT. Whisper.cpp: MIT. Bielik: CC-BY-NC-SA. Claude: komercyjne API.

## Autor

[Franciszek Sikora](https://github.com/sikorafranciszek). Współpraca z Claude (Anthropic).
