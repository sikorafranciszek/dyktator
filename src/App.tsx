import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

type ModelStatus = {
  path: string;
  exists: boolean;
  size_mb: number | null;
};

type TranscriptionResponse = {
  text: string;
  audio_seconds: number;
  compute_seconds: number;
  rms: number;
  peak: number;
  source_sample_rate: number;
  raw_wav_path: string | null;
  resampled_wav_path: string | null;
};

type DictationDone = {
  text: string;
  audio_seconds: number;
  compute_seconds: number;
};

type DictationState = "idle" | "recording" | "processing" | "injecting";

const HOTKEY = "Ctrl + Shift + Space";

export default function App() {
  const [model, setModel] = useState<ModelStatus | null>(null);
  const [mics, setMics] = useState<string[]>([]);
  const [selectedMic, setSelectedMic] = useState<string>("");
  const [seconds, setSeconds] = useState<number>(5);
  const [running, setRunning] = useState(false);
  const [result, setResult] = useState<TranscriptionResponse | null>(null);
  const [error, setError] = useState<string | null>(null);

  // Stan dyktowania via hotkey (events z backendu)
  const [dictState, setDictState] = useState<DictationState>("idle");
  const [lastDictation, setLastDictation] = useState<DictationDone | null>(null);
  const [hotkeyError, setHotkeyError] = useState<string | null>(null);

  useEffect(() => {
    invoke<ModelStatus>("whisper_model_status")
      .then(setModel)
      .catch((e) => setError(`whisper_model_status: ${e}`));
    invoke<string[]>("list_microphones")
      .then((list) => {
        setMics(list);
        setSelectedMic(list[0] ?? "");
      })
      .catch((e) => setError(`list_microphones: ${e}`));

    const unlistens: Array<Promise<() => void>> = [
      listen<string>("dictation-state", (e) => setDictState(e.payload as DictationState)),
      listen<DictationDone>("dictation-done", (e) => setLastDictation(e.payload)),
      listen<string>("dictation-error", (e) => setError(`dictation: ${e.payload}`)),
      listen<string>("hotkey-conflict", (e) => setHotkeyError(e.payload)),
    ];
    return () => {
      unlistens.forEach((p) => p.then((unl) => unl()));
    };
  }, []);

  async function runTest() {
    setError(null);
    setResult(null);
    setRunning(true);
    try {
      const r = await invoke<TranscriptionResponse>("dev_record_and_transcribe", {
        seconds,
        device: selectedMic || null,
      });
      setResult(r);
    } catch (e) {
      setError(String(e));
    } finally {
      setRunning(false);
    }
  }

  const stateBadge = (() => {
    switch (dictState) {
      case "recording":
        return <span className="text-rec">● nagrywam</span>;
      case "processing":
        return <span className="text-yellow-400">● transkrypcja</span>;
      case "injecting":
        return <span className="text-blue-400">● wklejam</span>;
      default:
        return <span className="text-ink-500">○ idle</span>;
    }
  })();

  return (
    <div className="min-h-full p-8 max-w-3xl mx-auto">
      <header className="mb-6">
        <h1 className="text-3xl font-bold">Dyktator</h1>
        <p className="text-ink-300 text-sm mt-1">Faza 3 — global hotkey + injection</p>
      </header>

      {/* Status hotkeya */}
      <section className="bg-ink-900 border border-ink-700 rounded-lg p-4 mb-4">
        <h2 className="font-semibold text-ink-100 mb-2">Push-to-talk</h2>
        <div className="flex items-center justify-between text-sm">
          <div>
            Skrót: <kbd className="px-2 py-1 bg-ink-800 border border-ink-700 rounded text-xs">{HOTKEY}</kbd>
          </div>
          <div className="text-xs">{stateBadge}</div>
        </div>
        <p className="text-xs text-ink-400 mt-2">
          Trzymaj skrót, mów po polsku, puść — tekst wklei się w aktywnym oknie.
        </p>
        {hotkeyError && (
          <p className="text-xs text-rec mt-2">⚠ {hotkeyError}</p>
        )}
        {lastDictation && (
          <div className="mt-3 pt-3 border-t border-ink-700">
            <p className="text-xs text-ink-400 mb-1">Ostatnie dyktowanie:</p>
            <p className="text-sm text-ink-100">{lastDictation.text}</p>
            <p className="text-xs text-ink-500 mt-1">
              audio {lastDictation.audio_seconds.toFixed(2)}s · compute{" "}
              {lastDictation.compute_seconds.toFixed(2)}s
            </p>
          </div>
        )}
      </section>

      {/* Status modelu */}
      <section className="bg-ink-900 border border-ink-700 rounded-lg p-4 mb-4">
        <h2 className="font-semibold text-ink-100 mb-2">Model Whispera</h2>
        {model === null ? (
          <p className="text-sm text-ink-400">Sprawdzam…</p>
        ) : model.exists ? (
          <p className="text-sm text-ink-300">
            ✓ {model.path}{" "}
            <span className="text-ink-500">({model.size_mb?.toFixed(0)} MB)</span>
          </p>
        ) : (
          <div className="text-sm text-rec">
            <p>✗ Model nie znaleziony: <code>{model.path}</code></p>
            <p className="text-ink-300 mt-1">
              Pobierz: <code>node scripts/download-model.mjs medium</code>
            </p>
          </div>
        )}
      </section>

      {/* Dev test panel */}
      <details className="bg-ink-900 border border-ink-700 rounded-lg p-4 mb-4">
        <summary className="font-semibold text-ink-100 cursor-pointer">Dev test (nagraj N sekund bez hotkeya)</summary>
        <div className="mt-3 space-y-3">
          <div>
            <label className="block text-xs text-ink-400 mb-1">
              Mikrofon ({mics.length} wykrytych)
            </label>
            <select
              value={selectedMic}
              onChange={(e) => setSelectedMic(e.target.value)}
              className="w-full bg-ink-800 border border-ink-700 rounded px-2 py-1 text-sm"
              disabled={running}
            >
              {mics.length === 0 && <option value="">(brak wykrytych)</option>}
              {mics.map((m) => (
                <option key={m} value={m}>
                  {m}
                </option>
              ))}
            </select>
          </div>
          <div>
            <label className="block text-xs text-ink-400 mb-1">
              Długość nagrania (s): {seconds}
            </label>
            <input
              type="range"
              min={1}
              max={20}
              value={seconds}
              onChange={(e) => setSeconds(parseInt(e.target.value))}
              className="w-full"
              disabled={running}
            />
          </div>
          <button
            type="button"
            onClick={runTest}
            disabled={running || !model?.exists}
            className={`w-full px-4 py-3 rounded font-medium ${
              running
                ? "bg-rec text-white animate-pulse"
                : "bg-ink-700 hover:bg-ink-600 text-ink-50"
            } disabled:opacity-40 disabled:cursor-not-allowed`}
          >
            {running ? `Nagrywam (${seconds}s) → transkrybuję…` : `Nagraj ${seconds}s i transkrybuj (do schowka, nie wkleja)`}
          </button>

          {result && (
            <div className="mt-2 bg-ink-800 border border-ink-700 rounded p-3">
              <p className="text-sm text-ink-50 break-words">{result.text || "(pusto)"}</p>
              <p className="text-xs text-ink-400 mt-2">
                audio {result.audio_seconds.toFixed(2)}s · compute {result.compute_seconds.toFixed(2)}s ·{" "}
                RMS{" "}
                <span
                  className={
                    result.rms < 0.001
                      ? "text-rec font-bold"
                      : result.rms < 0.01
                      ? "text-yellow-400"
                      : "text-green-400"
                  }
                >
                  {result.rms.toFixed(4)}
                </span>
              </p>
              {result.raw_wav_path && (
                <p className="text-xs text-ink-500 mt-1">
                  <button
                    className="text-blue-400 hover:underline text-left"
                    onClick={() => invoke("reveal_in_explorer", { path: result.raw_wav_path! })}
                  >
                    📁 {result.raw_wav_path}
                  </button>
                </p>
              )}
            </div>
          )}
        </div>
      </details>

      {error && (
        <section className="bg-rec-dim/30 border border-rec rounded-lg p-4">
          <h2 className="font-semibold text-rec mb-1">Błąd</h2>
          <pre className="text-xs text-ink-200 whitespace-pre-wrap">{error}</pre>
          <button
            className="text-xs text-ink-400 hover:text-ink-200 mt-2 underline"
            onClick={() => setError(null)}
          >
            zamknij
          </button>
        </section>
      )}
    </div>
  );
}
