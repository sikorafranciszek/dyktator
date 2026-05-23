import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

type WhisperModel = "small" | "medium" | "large-v3";
type ModelOnDisk = {
  variant: WhisperModel;
  filename: string;
  path: string;
  exists: boolean;
  size_mb: number | null;
};

type Progress = {
  model: WhisperModel;
  downloaded_bytes: number;
  total_bytes: number;
  done: boolean;
};

const MODEL_META: Record<WhisperModel, { label: string; size: string; desc: string }> = {
  small: { label: "Small", size: "~470 MB", desc: "Najszybszy. Gorsza jakość PL — niezalecane." },
  medium: {
    label: "Medium (zalecane)",
    size: "~1.5 GB",
    desc: "Najlepszy kompromis jakość/szybkość. Domyślny.",
  },
  "large-v3": {
    label: "Large v3",
    size: "~3 GB",
    desc: "Najwyższa jakość PL. Wolniejszy, większy.",
  },
};

export function FirstRunWizard({ onDone }: { onDone: () => void }) {
  const [model, setModel] = useState<WhisperModel>("medium");
  const [downloading, setDownloading] = useState(false);
  const [progress, setProgress] = useState<Progress | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const unlisten = listen<Progress>("download-progress", (e) => {
      setProgress(e.payload);
      if (e.payload.done) {
        // Czekamy na invoke resolve (poniżej) zamiast od razu zamykać.
      }
    });
    return () => {
      unlisten.then((u) => u());
    };
  }, []);

  async function startDownload() {
    setDownloading(true);
    setError(null);
    setProgress({ model, downloaded_bytes: 0, total_bytes: 0, done: false });
    try {
      await invoke("download_model", { model });
      // Aktualizuj settings.model na wybrany, potem przejdź dalej.
      const s: { model: WhisperModel } = await invoke("get_settings");
      if (s.model !== model) {
        await invoke("save_settings", { settings: { ...s, model } });
      }
      onDone();
    } catch (e) {
      setError(String(e));
      setDownloading(false);
    }
  }

  const pct =
    progress && progress.total_bytes > 0
      ? Math.min(100, (progress.downloaded_bytes / progress.total_bytes) * 100)
      : 0;

  return (
    <div className="fixed inset-0 bg-ink-950/95 backdrop-blur-sm flex items-center justify-center z-50">
      <div className="bg-ink-900 border border-ink-700 rounded-xl p-8 max-w-2xl w-full mx-4 shadow-2xl">
        <h1 className="text-2xl font-bold mb-2">Witaj w Dyktatorze!</h1>
        <p className="text-sm text-ink-300 mb-6">
          Pierwsze uruchomienie. Wybierz model Whispera i pobierz go (jednorazowo).
        </p>

        {!downloading ? (
          <>
            <div className="space-y-2 mb-6">
              {(Object.keys(MODEL_META) as WhisperModel[]).map((v) => (
                <label
                  key={v}
                  className={`block p-4 rounded border cursor-pointer transition ${
                    model === v
                      ? "border-ink-300 bg-ink-800"
                      : "border-ink-700 bg-ink-900 hover:border-ink-500"
                  }`}
                >
                  <div className="flex items-start gap-3">
                    <input
                      type="radio"
                      name="model"
                      value={v}
                      checked={model === v}
                      onChange={() => setModel(v)}
                      className="mt-1"
                    />
                    <div className="flex-1">
                      <div className="flex items-baseline justify-between">
                        <span className="font-medium">{MODEL_META[v].label}</span>
                        <span className="text-xs text-ink-500">{MODEL_META[v].size}</span>
                      </div>
                      <p className="text-xs text-ink-400 mt-1">{MODEL_META[v].desc}</p>
                    </div>
                  </div>
                </label>
              ))}
            </div>

            <button
              onClick={startDownload}
              className="w-full px-4 py-3 bg-ink-700 hover:bg-ink-600 rounded font-medium"
            >
              Pobierz model {MODEL_META[model].label} i kontynuuj
            </button>
            <p className="text-xs text-ink-500 mt-2 text-center">
              Pobieranie z huggingface.co/ggerganov/whisper.cpp · jednorazowo · offline
              później.
            </p>
          </>
        ) : (
          <>
            <h2 className="font-medium mb-2">
              Pobieram <span className="font-mono">{model}</span>…
            </h2>
            <div className="bg-ink-800 rounded-full h-3 mb-2 overflow-hidden">
              <div
                className="bg-blue-500 h-full transition-all"
                style={{ width: `${pct}%` }}
              />
            </div>
            <p className="text-xs text-ink-400">
              {progress
                ? `${(progress.downloaded_bytes / 1024 / 1024).toFixed(1)} MB / ${
                    progress.total_bytes
                      ? (progress.total_bytes / 1024 / 1024).toFixed(0) + " MB"
                      : "?"
                  } (${pct.toFixed(1)}%)`
                : "Łączę…"}
            </p>
          </>
        )}

        {error && (
          <div className="mt-4 bg-rec-dim/30 border border-rec rounded p-3 text-xs text-ink-200">
            <p className="font-semibold text-rec mb-1">Błąd pobierania:</p>
            <pre className="whitespace-pre-wrap">{error}</pre>
          </div>
        )}
      </div>
    </div>
  );
}

/** Zwraca true gdy żaden model nie jest pobrany. */
export async function shouldShowFirstRun(): Promise<boolean> {
  try {
    const models = await invoke<ModelOnDisk[]>("list_models_on_disk");
    return !models.some((m) => m.exists);
  } catch {
    return false;
  }
}
