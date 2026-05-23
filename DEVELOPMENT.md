# DEVELOPMENT.md — Dyktator

Notatki dla developera. README użytkownika będzie w `README.md` (Faza 8).

## Wymagania

- **Windows 10/11**
- **Rust** stable (MSVC toolchain) — `rustup default stable-x86_64-pc-windows-msvc`
- **Node** 22+ z **npm** (nie używamy pnpm — patrz „Znane problemy")
- **Visual Studio Build Tools 2022** z workloadem „Desktop development with C++" (potrzebne do whisper.cpp + tauri-build)
- **CMake** 3.20+ (`winget install --source winget Kitware.CMake`) — wymagany przez `whisper-rs`
- **LLVM** (libclang.dll) — `winget install --source winget LLVM.LLVM` — wymagany przez `bindgen` w `whisper-rs-sys`
- **CUDA Toolkit 12+ (default 13.2)** — `winget install --source winget Nvidia.CUDA` — Whisper z `cuda` feature. Bez tego whisper jest 30-50× wolniejszy (CPU only).

## Pierwsze uruchomienie

```powershell
git clone <repo> dyktator
cd dyktator
npm install
npm run tauri dev
```

Pierwszy build potrwa **10-15 minut** (cargo download + compile whisper.cpp + CUDA kernels). Kolejne — sekundy (incremental).

**Po świeżym `cargo clean`** (lub na nowej maszynie) skopiuj CUDA runtime DLLs do `target/`:

```powershell
.\scripts\copy-cuda-dlls.ps1
```

Bez tego `dyktator.exe` startuje z `STATUS_DLL_NOT_FOUND` (brakuje `cudart64_13.dll`, `cublas64_13.dll`).

## Struktura projektu

```
dyktator/
├─ src/                     # Frontend React/TS
│  ├─ App.tsx               # okno Settings (main)
│  ├─ pages/Overlay.tsx     # okno overlay (transparent, on-top)
│  ├─ pages/Settings.tsx    # (Faza 5)
│  ├─ pages/History.tsx     # (Faza 7)
│  ├─ pages/FirstRun.tsx    # (Faza 8 — wizard)
│  ├─ components/           # waveform, hotkey picker, mic selector...
│  ├─ hooks/                # useRecording, useSettings
│  ├─ main.tsx              # routing: #/overlay → Overlay, else → App
│  └─ styles/globals.css    # tailwind + body bg
├─ src-tauri/               # Rust backend
│  ├─ src/
│  │  ├─ main.rs            # entrypoint → lib::run()
│  │  ├─ lib.rs             # Tauri Builder + plugin registration + invoke_handler
│  │  ├─ commands/          # Tauri IPC commands
│  │  ├─ audio/             # cpal → WASAPI 16kHz mono f32
│  │  ├─ whisper/           # whisper-rs (lang="pl" forced)
│  │  ├─ injection/         # clipboard / SendInput
│  │  ├─ hotkey/            # global-shortcut (push-to-talk)
│  │  ├─ tray/              # tray icon + menu
│  │  ├─ postprocess/       # PL rules + opt. LLM (Bielik/Claude)
│  │  └─ store/             # settings.json + SQLite history
│  ├─ Cargo.toml
│  ├─ tauri.conf.json
│  ├─ capabilities/default.json    # permissions per window
│  └─ .cargo/config.toml    # http.check-revoke = false (Windows TLS quirk)
├─ tailwind.config.js
├─ postcss.config.js
├─ vite.config.ts           # port 5173, strict, ignores src-tauri/
└─ package.json
```

## Często używane komendy

| Komenda | Co robi |
|---|---|
| `npm run dev` | sam Vite (HMR frontu, bez Tauri) — szybkie iteracje UI |
| `npm run tauri dev` | Vite + Tauri okno (Rust kompiluje się przy pierwszym i przy zmianie Rust kodu) |
| `npm run build` | TS check + Vite produkcyjny build (bez Tauri) |
| `npm run tauri build` | pełny build aplikacji + MSI/NSIS w `src-tauri/target/release/bundle/` |
| `cargo check` (z `src-tauri/`) | szybka weryfikacja Rust kodu bez linkowania |
| `npm run lint` | ESLint frontend |

## Dodawanie nowej komendy IPC

1. Implementuj funkcję w `src-tauri/src/commands/<group>.rs`:
   ```rust
   #[tauri::command]
   pub fn my_command(arg: String) -> Result<String, String> { ... }
   ```
2. Zarejestruj w `src-tauri/src/lib.rs` w `tauri::generate_handler![...]`.
3. Jeśli wymaga permissions na froncie, dodaj do `src-tauri/capabilities/default.json`.
4. Wywołaj z frontu: `import { invoke } from "@tauri-apps/api/core"; const r = await invoke<string>("my_command", { arg: "x" })`.

## Logi

W dev: stdout. W release (Faza 8): rolling daily plików w `%APPDATA%\Dyktator\logs\dyktator.YYYY-MM-DD.log`.

## Znane problemy w środowisku użytkownika

### TLS / cert revocation

Cargo, curl i winget na Windowsie tej maszyny nie mogą sprawdzić odwołania certyfikatu (`CRYPT_E_NO_REVOCATION_CHECK 0x80092012`) — endpointy CRL/OCSP są zablokowane.

- **Cargo**: rozwiązane przez `src-tauri/.cargo/config.toml` z `http.check-revoke = false`. Walidacja certyfikatu wciąż działa, tylko soft-fail na revocation (jak na Linux/Mac).
- **Winget**: zawsze używaj `winget install ... --source winget` (skip msstore source).
- **pnpm**: psuje się na tarballach z npmjs.org — **używaj `npm`**, nie pnpm.

### Cmake nie znaleziony

```
CMake Error: failed to find CMake at ...
```

Zainstaluj: `winget install --source winget Kitware.CMake`. Zrestartuj terminal (PATH refresh).

### STATUS_DLL_NOT_FOUND po `cargo clean`

`dyktator.exe` exit code `0xc0000135` przy starcie = brakuje CUDA DLLs. Uruchom:

```powershell
.\scripts\copy-cuda-dlls.ps1
```

### whisper-rs-sys build failed: CudaToolkitDir is empty

CUDA Toolkit zainstalowany ale env var `CUDA_PATH_V13_2` nie widoczny dla MSBuild. Rozwiązane przez `src-tauri/.cargo/config.toml [env]` — ale jeśli zmienisz wersję CUDA, zaktualizuj tam ścieżki.

### Hotkey conflict („Failed to register shortcut")

Jakaś inna aplikacja zarejestrowała ten skrót. Otwórz Settings → Hotkey i wybierz inny.

## Faza developmentu

Aktualnie: **Faza 1 (Szkielet)** — Tauri + React + Tailwind + plugin registration + module skeleton.

Następne fazy w `C:\Users\sikor\.claude\plans\c-users-sikor-downloads-polishwhisper-p-generic-brook.md`.
