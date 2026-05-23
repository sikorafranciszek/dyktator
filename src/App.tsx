import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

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

export default function App() {
  const [model, setModel] = useState<ModelStatus | null>(null);
  const [mics, setMics] = useState<string[]>([]);
  const [selectedMic, setSelectedMic] = useState<string>("");
  const [seconds, setSeconds] = useState<number>(5);
  const [recording, setRecording] = useState(false);
  const [result, setResult] = useState<TranscriptionResponse | null>(null);
  const [error, setError] = useState<string | null>(null);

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
  }, []);

  async function runTest() {
    setError(null);
    setResult(null);
    setRecording(true);
    try {
      const r = await invoke<TranscriptionResponse>("dev_record_and_transcribe", {
        seconds,
        device: selectedMic || null,
      });
      setResult(r);
    } catch (e) {
      setError(String(e));
    } finally {
      setRecording(false);
    }
  }

  return (
    <div className="min-h-full p-8 max-w-3xl mx-auto">
      <header className="mb-6">
        <h1 className="text-3xl font-bold">Dyktator</h1>
        <p className="text-ink-300 text-sm mt-1">Faza 2 — Audio + Whisper (debug)</p>
      </header>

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
            <p>✗ Model nie znaleziony pod: <code>{model.path}</code></p>
            <p className="text-ink-300 mt-1">
              Pobierz: <code>node scripts/download-model.mjs medium</code>
            </p>
          </div>
        )}
      </section>

      {/* Mikrofon + długość */}
      <section className="bg-ink-900 border border-ink-700 rounded-lg p-4 mb-4 space-y-3">
        <div>
          <label className="block text-xs text-ink-400 mb-1">
            Mikrofon ({mics.length} wykrytych)
          </label>
          <select
            value={selectedMic}
            onChange={(e) => setSelectedMic(e.target.value)}
            className="w-full bg-ink-800 border border-ink-700 rounded px-2 py-1 text-sm"
            disabled={recording}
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
            disabled={recording}
          />
        </div>
      </section>

      {/* Akcja */}
      <button
        type="button"
        onClick={runTest}
        disabled={recording || !model?.exists}
        className={`w-full px-4 py-3 rounded font-medium ${
          recording
            ? "bg-rec text-white animate-pulse"
            : "bg-ink-700 hover:bg-ink-600 text-ink-50"
        } disabled:opacity-40 disabled:cursor-not-allowed`}
      >
        {recording ? `Nagrywam (${seconds}s) → transkrybuję…` : `Nagraj ${seconds}s i transkrybuj`}
      </button>

      {/* Wynik */}
      {error && (
        <section className="mt-4 bg-rec-dim/30 border border-rec rounded-lg p-4">
          <h2 className="font-semibold text-rec mb-1">Błąd</h2>
          <pre className="text-xs text-ink-200 whitespace-pre-wrap">{error}</pre>
        </section>
      )}

      {result && (
        <section className="mt-4 bg-ink-900 border border-ink-700 rounded-lg p-4">
          <h2 className="font-semibold text-ink-100 mb-2">Transkrypcja</h2>
          <p className="text-base text-ink-50 mb-3 break-words">
            {result.text || "(pusto)"}
          </p>

          <div className="grid grid-cols-2 gap-3 text-xs text-ink-400 mb-3">
            <div>
              audio: <span className="text-ink-200">{result.audio_seconds.toFixed(2)}s</span>
            </div>
            <div>
              compute: <span className="text-ink-200">{result.compute_seconds.toFixed(2)}s</span>{" "}
              ({(result.compute_seconds / Math.max(result.audio_seconds, 0.01)).toFixed(2)}×)
            </div>
            <div>
              source SR: <span className="text-ink-200">{result.source_sample_rate} Hz</span>
            </div>
            <div>
              RMS:{" "}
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
              </span>{" "}
              peak: <span className="text-ink-200">{result.peak.toFixed(3)}</span>
            </div>
          </div>

          {result.rms < 0.001 && (
            <div className="text-sm text-rec bg-rec-dim/20 border border-rec/40 rounded p-3 mb-3">
              ⚠ RMS bardzo niski — mikrofon prawdopodobnie nie łapie głosu. Sprawdź:
              <ul className="list-disc list-inside mt-1 text-ink-300">
                <li>czy wybrany mikrofon jest aktywny w Windows (Ustawienia → System → Dźwięk → Wejście)</li>
                <li>czy nie jest wyciszony (LED na headsecie)</li>
                <li>spróbuj <code>(system default)</code> w dropdownie</li>
              </ul>
            </div>
          )}

          {result.raw_wav_path && (
            <div className="text-xs text-ink-400 space-y-1">
              <p>
                Debug WAV (surowy {result.source_sample_rate} Hz):{" "}
                <button
                  className="text-blue-400 hover:underline text-left"
                  onClick={() => invoke("reveal_in_explorer", { path: result.raw_wav_path! })}
                  title="kliknij żeby otworzyć w Eksploratorze"
                >
                  {result.raw_wav_path}
                </button>
              </p>
              <p>
                Debug WAV (16 kHz, to dostaje Whisper):{" "}
                <button
                  className="text-blue-400 hover:underline text-left"
                  onClick={() => invoke("reveal_in_explorer", { path: result.resampled_wav_path! })}
                  title="kliknij żeby otworzyć w Eksploratorze"
                >
                  {result.resampled_wav_path}
                </button>
              </p>
            </div>
          )}
        </section>
      )}
    </div>
  );
}
