import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { SettingsPage } from "./pages/Settings";
import { HistoryPage } from "./pages/History";
import { FirstRunWizard, shouldShowFirstRun } from "./pages/FirstRun";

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

type Tab = "dictation" | "history" | "settings";

export default function App() {
  const [tab, setTab] = useState<Tab>("dictation");
  const [hotkey, setHotkey] = useState<string>("Ctrl+Shift+Space");
  const [firstRun, setFirstRun] = useState<boolean | null>(null); // null = jeszcze sprawdzamy

  // Dyktowanie state
  const [model, setModel] = useState<ModelStatus | null>(null);
  const [dictState, setDictState] = useState<DictationState>("idle");
  const [lastDictation, setLastDictation] = useState<DictationDone | null>(null);
  const [hotkeyError, setHotkeyError] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  // Dev test
  const [mics, setMics] = useState<string[]>([]);
  const [selectedMic, setSelectedMic] = useState<string>("");
  const [seconds, setSeconds] = useState<number>(5);
  const [running, setRunning] = useState(false);
  const [result, setResult] = useState<TranscriptionResponse | null>(null);

  useEffect(() => {
    shouldShowFirstRun().then(setFirstRun);
    invoke<ModelStatus>("whisper_model_status").then(setModel).catch((e) => setError(String(e)));
    invoke<string[]>("list_microphones").then((list) => {
      setMics(list);
      setSelectedMic(list[0] ?? "");
    });
    invoke<{ hotkey: string }>("get_settings").then((s) => setHotkey(s.hotkey)).catch(() => {});

    const unlistens = [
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

  return (
    <div className="min-h-full">
      {firstRun && (
        <FirstRunWizard
          onDone={() => {
            setFirstRun(false);
            invoke<ModelStatus>("whisper_model_status").then(setModel);
          }}
        />
      )}
      <header className="px-8 pt-8 pb-4 border-b border-ink-800">
        <div className="max-w-3xl mx-auto flex items-center justify-between">
          <div>
            <h1 className="text-3xl font-bold">Dyktator</h1>
            <p className="text-ink-400 text-xs mt-1">Voice-to-text PL na Windows</p>
          </div>
          <nav className="flex gap-1 bg-ink-900 border border-ink-700 rounded-lg p-1">
            <TabBtn active={tab === "dictation"} onClick={() => setTab("dictation")}>
              Dyktowanie
            </TabBtn>
            <TabBtn active={tab === "history"} onClick={() => setTab("history")}>
              Historia
            </TabBtn>
            <TabBtn active={tab === "settings"} onClick={() => setTab("settings")}>
              Ustawienia
            </TabBtn>
          </nav>
        </div>
      </header>

      <main className="px-8 py-6 max-w-3xl mx-auto">
        {tab === "dictation" && (
          <DictationTab
            hotkey={hotkey}
            dictState={dictState}
            lastDictation={lastDictation}
            hotkeyError={hotkeyError}
            model={model}
            mics={mics}
            selectedMic={selectedMic}
            setSelectedMic={setSelectedMic}
            seconds={seconds}
            setSeconds={setSeconds}
            running={running}
            result={result}
            runTest={runTest}
          />
        )}
        {tab === "history" && <HistoryPage />}
        {tab === "settings" && <SettingsPage />}

        {error && (
          <section className="mt-4 bg-rec-dim/30 border border-rec rounded-lg p-4">
            <div className="flex items-start justify-between">
              <pre className="text-xs text-ink-200 whitespace-pre-wrap flex-1">{error}</pre>
              <button
                className="text-xs text-ink-400 hover:text-ink-200 ml-2"
                onClick={() => setError(null)}
              >
                ✕
              </button>
            </div>
          </section>
        )}
      </main>
    </div>
  );
}

function TabBtn({
  active,
  onClick,
  children,
}: {
  active: boolean;
  onClick: () => void;
  children: React.ReactNode;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className={`px-4 py-1.5 rounded text-sm transition ${
        active ? "bg-ink-700 text-ink-50" : "text-ink-300 hover:text-ink-100"
      }`}
    >
      {children}
    </button>
  );
}

function DictationTab(props: {
  hotkey: string;
  dictState: DictationState;
  lastDictation: DictationDone | null;
  hotkeyError: string | null;
  model: ModelStatus | null;
  mics: string[];
  selectedMic: string;
  setSelectedMic: (v: string) => void;
  seconds: number;
  setSeconds: (v: number) => void;
  running: boolean;
  result: TranscriptionResponse | null;
  runTest: () => void;
}) {
  const stateBadge = (() => {
    switch (props.dictState) {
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
    <div className="space-y-4">
      <section className="bg-ink-900 border border-ink-700 rounded-lg p-4">
        <h2 className="font-semibold text-ink-100 mb-2">Push-to-talk</h2>
        <div className="flex items-center justify-between text-sm">
          <div>
            Skrót:{" "}
            <kbd className="px-2 py-1 bg-ink-800 border border-ink-700 rounded text-xs font-mono">
              {props.hotkey}
            </kbd>
          </div>
          <div className="text-xs">{stateBadge}</div>
        </div>
        <p className="text-xs text-ink-400 mt-2">
          Trzymaj skrót, mów po polsku, puść — tekst wklei się w aktywnym oknie.
        </p>
        {props.hotkeyError && <p className="text-xs text-rec mt-2">⚠ {props.hotkeyError}</p>}
        {props.lastDictation && (
          <div className="mt-3 pt-3 border-t border-ink-700">
            <p className="text-xs text-ink-400 mb-1">Ostatnie dyktowanie:</p>
            <p className="text-sm text-ink-100">{props.lastDictation.text}</p>
            <p className="text-xs text-ink-500 mt-1">
              audio {props.lastDictation.audio_seconds.toFixed(2)}s · compute{" "}
              {props.lastDictation.compute_seconds.toFixed(2)}s
            </p>
          </div>
        )}
      </section>

      <section className="bg-ink-900 border border-ink-700 rounded-lg p-4">
        <h2 className="font-semibold text-ink-100 mb-2">Model Whispera</h2>
        {props.model === null ? (
          <p className="text-sm text-ink-400">Sprawdzam…</p>
        ) : props.model.exists ? (
          <p className="text-sm text-ink-300">
            ✓ {props.model.path}{" "}
            <span className="text-ink-500">({props.model.size_mb?.toFixed(0)} MB)</span>
          </p>
        ) : (
          <p className="text-sm text-rec">✗ Brak: {props.model.path}</p>
        )}
      </section>

      <details className="bg-ink-900 border border-ink-700 rounded-lg p-4">
        <summary className="font-semibold text-ink-100 cursor-pointer">
          Dev test (bez hotkeya)
        </summary>
        <div className="mt-3 space-y-3">
          <div>
            <label className="block text-xs text-ink-400 mb-1">
              Mikrofon ({props.mics.length} wykrytych)
            </label>
            <select
              value={props.selectedMic}
              onChange={(e) => props.setSelectedMic(e.target.value)}
              className="w-full bg-ink-800 border border-ink-700 rounded px-2 py-1 text-sm"
              disabled={props.running}
            >
              {props.mics.map((m) => (
                <option key={m} value={m}>
                  {m}
                </option>
              ))}
            </select>
          </div>
          <div>
            <label className="block text-xs text-ink-400 mb-1">
              Długość: {props.seconds}s
            </label>
            <input
              type="range"
              min={1}
              max={20}
              value={props.seconds}
              onChange={(e) => props.setSeconds(parseInt(e.target.value))}
              className="w-full"
              disabled={props.running}
            />
          </div>
          <button
            type="button"
            onClick={props.runTest}
            disabled={props.running || !props.model?.exists}
            className={`w-full px-4 py-3 rounded font-medium ${
              props.running
                ? "bg-rec text-white animate-pulse"
                : "bg-ink-700 hover:bg-ink-600 text-ink-50"
            } disabled:opacity-40`}
          >
            {props.running
              ? `Nagrywam (${props.seconds}s)…`
              : `Nagraj ${props.seconds}s i transkrybuj (bez wklejania)`}
          </button>
          {props.result && (
            <div className="bg-ink-800 border border-ink-700 rounded p-3">
              <p className="text-sm text-ink-50 break-words">{props.result.text || "(pusto)"}</p>
              <p className="text-xs text-ink-400 mt-2">
                audio {props.result.audio_seconds.toFixed(2)}s · compute{" "}
                {props.result.compute_seconds.toFixed(2)}s · RMS{" "}
                <span
                  className={
                    props.result.rms < 0.001
                      ? "text-rec font-bold"
                      : props.result.rms < 0.01
                      ? "text-yellow-400"
                      : "text-green-400"
                  }
                >
                  {props.result.rms.toFixed(4)}
                </span>
              </p>
            </div>
          )}
        </div>
      </details>
    </div>
  );
}
