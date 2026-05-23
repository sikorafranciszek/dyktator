import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { HotkeyPicker } from "../components/HotkeyPicker";

type WhisperModel = "small" | "medium" | "large-v3";
type InjectionMethod = "clipboard" | "send_input";
type Mode = "plain" | "mail-formal" | "slack-chat" | "commit-message" | "code-doc";
type LlmProvider =
  | { kind: "ollama"; endpoint: string; model: string }
  | { kind: "anthropic"; api_key: string; model: string };

type Settings = {
  hotkey: string;
  microphone: string | null;
  model: WhisperModel;
  injection_method: InjectionMethod;
  auto_start: boolean;
  clipboard_restore_delay_ms: number;
  custom_dictionary: string[];
  text_replacements: [string, string][];
  post_process: {
    rules_enabled: boolean;
    llm_enabled: boolean;
    llm_provider: LlmProvider | null;
    mode: Mode;
  };
};

const MODE_LABELS: Record<Mode, string> = {
  plain: "Surowy (tylko reguły PL)",
  "mail-formal": "Mail formalny",
  "slack-chat": "Slack / czat",
  "commit-message": "Commit message (EN)",
  "code-doc": "Kod / dokumentacja techniczna",
};

type ModelOnDisk = {
  variant: WhisperModel;
  filename: string;
  path: string;
  exists: boolean;
  size_mb: number | null;
};

export function SettingsPage() {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [mics, setMics] = useState<string[]>([]);
  const [models, setModels] = useState<ModelOnDisk[]>([]);
  const [saving, setSaving] = useState(false);
  const [savedAt, setSavedAt] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [dictDraft, setDictDraft] = useState<string>("");

  useEffect(() => {
    invoke<Settings>("get_settings").then((s) => {
      setSettings(s);
      setDictDraft(s.custom_dictionary.join("\n"));
    });
    invoke<string[]>("list_microphones").then(setMics).catch(console.error);
    invoke<ModelOnDisk[]>("list_models_on_disk").then(setModels).catch(console.error);
  }, []);

  async function save(updates: Partial<Settings>) {
    if (!settings) return;
    setError(null);
    setSaving(true);
    const next: Settings = { ...settings, ...updates };
    try {
      await invoke("save_settings", { settings: next });
      setSettings(next);
      setSavedAt(Date.now());
    } catch (e) {
      setError(String(e));
    } finally {
      setSaving(false);
    }
  }

  if (!settings) return <p className="p-8 text-ink-400">Ładowanie ustawień…</p>;

  const fmtSaved = savedAt ? new Date(savedAt).toLocaleTimeString("pl-PL") : null;

  return (
    <div className="space-y-4">
      {/* Hotkey */}
      <Section title="Skrót push-to-talk">
        <HotkeyPicker
          value={settings.hotkey}
          disabled={saving}
          onChange={(hotkey) => save({ hotkey })}
        />
        <p className="text-xs text-ink-400 mt-2">
          Trzymaj, mów po polsku, puść — tekst trafi do aktywnego okna.
        </p>
      </Section>

      {/* Mikrofon */}
      <Section title="Mikrofon">
        <select
          value={settings.microphone ?? ""}
          disabled={saving}
          onChange={(e) => save({ microphone: e.target.value || null })}
          className="w-full bg-ink-800 border border-ink-700 rounded px-2 py-2 text-sm"
        >
          <option value="">(system default)</option>
          {mics
            .filter((m) => m !== "(system default)")
            .map((m) => (
              <option key={m} value={m.replace(/ \[default\]$/, "")}>
                {m}
              </option>
            ))}
        </select>
      </Section>

      {/* Model */}
      <Section title="Model Whispera">
        <div className="space-y-2">
          {models.map((m) => (
            <label
              key={m.variant}
              className={`flex items-center justify-between gap-3 p-3 rounded border cursor-pointer ${
                settings.model === m.variant
                  ? "border-ink-400 bg-ink-800"
                  : "border-ink-700 bg-ink-900 hover:border-ink-500"
              } ${!m.exists ? "opacity-60" : ""}`}
            >
              <div className="flex items-center gap-3">
                <input
                  type="radio"
                  name="model"
                  value={m.variant}
                  checked={settings.model === m.variant}
                  disabled={!m.exists || saving}
                  onChange={() => save({ model: m.variant })}
                />
                <div>
                  <p className="text-sm font-medium">{m.variant}</p>
                  <p className="text-xs text-ink-400">
                    {m.exists
                      ? `${m.size_mb?.toFixed(0)} MB · ${m.path}`
                      : `nie pobrany — uruchom: node scripts/download-model.mjs ${m.variant}`}
                  </p>
                </div>
              </div>
              {!m.exists && <span className="text-xs text-rec">brak</span>}
            </label>
          ))}
        </div>
        <p className="text-xs text-ink-400 mt-2">
          Większy model = lepsza jakość PL, większe użycie VRAM. Zmiana wymusi reload (~5s).
        </p>
      </Section>

      {/* Injection method */}
      <Section title="Metoda wklejania">
        <div className="space-y-2">
          {(["clipboard", "send_input"] as InjectionMethod[]).map((m) => (
            <label
              key={m}
              className="flex items-start gap-3 p-3 rounded border border-ink-700 bg-ink-900 hover:border-ink-500 cursor-pointer"
            >
              <input
                type="radio"
                name="inject"
                value={m}
                checked={settings.injection_method === m}
                disabled={saving}
                onChange={() => save({ injection_method: m })}
                className="mt-1"
              />
              <div>
                <p className="text-sm font-medium">
                  {m === "clipboard" ? "Clipboard + Ctrl+V" : "SendInput Unicode"}
                </p>
                <p className="text-xs text-ink-400">
                  {m === "clipboard"
                    ? "Szybkie i niezawodne. Tymczasowo nadpisuje schowek."
                    : "Per-character; działa w polach blokujących wklejanie. Wolniejsze."}
                </p>
              </div>
            </label>
          ))}
        </div>
        {settings.injection_method === "clipboard" && (
          <div className="mt-3">
            <label className="block text-xs text-ink-400 mb-1">
              Opóźnienie przywrócenia schowka: {settings.clipboard_restore_delay_ms} ms
            </label>
            <input
              type="range"
              min={100}
              max={1000}
              step={50}
              value={settings.clipboard_restore_delay_ms}
              onChange={(e) =>
                save({ clipboard_restore_delay_ms: parseInt(e.target.value) })
              }
              disabled={saving}
              className="w-full"
            />
            <p className="text-xs text-ink-500 mt-1">
              Większe = pewniej (Slack/Electron paste'ują async). Mniejsze = szybsze.
            </p>
          </div>
        )}
      </Section>

      {/* Autostart */}
      <Section title="Uruchamianie z Windows">
        <label className="flex items-center gap-3 cursor-pointer">
          <input
            type="checkbox"
            checked={settings.auto_start}
            disabled={saving}
            onChange={(e) => save({ auto_start: e.target.checked })}
          />
          <span className="text-sm">Startuj Dyktatora po zalogowaniu</span>
        </label>
      </Section>

      {/* Post-processing */}
      <Section title="Post-processing">
        <label className="flex items-center gap-3 cursor-pointer mb-2">
          <input
            type="checkbox"
            checked={settings.post_process.rules_enabled}
            disabled={saving}
            onChange={(e) =>
              save({
                post_process: { ...settings.post_process, rules_enabled: e.target.checked },
              })
            }
          />
          <span className="text-sm">
            Reguły PL (cudzysłowy „…", interpunkcja, kapitalizacja) — szybkie, lokalne
          </span>
        </label>
        <label className="flex items-center gap-3 cursor-pointer">
          <input
            type="checkbox"
            checked={settings.post_process.llm_enabled}
            disabled={saving}
            onChange={(e) =>
              save({
                post_process: { ...settings.post_process, llm_enabled: e.target.checked },
              })
            }
          />
          <span className="text-sm">LLM post-processing (Ollama / Anthropic)</span>
        </label>

        {settings.post_process.llm_enabled && (
          <div className="mt-3 space-y-3 pl-7">
            <div>
              <label className="block text-xs text-ink-400 mb-1">Tryb</label>
              <select
                value={settings.post_process.mode}
                disabled={saving}
                onChange={(e) =>
                  save({
                    post_process: {
                      ...settings.post_process,
                      mode: e.target.value as Mode,
                    },
                  })
                }
                className="w-full bg-ink-800 border border-ink-700 rounded px-2 py-1 text-sm"
              >
                {Object.entries(MODE_LABELS).map(([k, v]) => (
                  <option key={k} value={k}>
                    {v}
                  </option>
                ))}
              </select>
              <p className="text-xs text-ink-500 mt-1">
                „Surowy" pomija LLM nawet jeśli włączony — pozostaje tylko regex.
              </p>
            </div>

            <div>
              <label className="block text-xs text-ink-400 mb-1">Provider</label>
              <div className="flex gap-2">
                <button
                  type="button"
                  disabled={saving}
                  onClick={() =>
                    save({
                      post_process: {
                        ...settings.post_process,
                        llm_provider: {
                          kind: "ollama",
                          endpoint: "http://localhost:11434",
                          model: "bielik:11b-v2.3-instruct-Q4_K_M",
                        },
                      },
                    })
                  }
                  className={`flex-1 px-3 py-2 rounded text-sm border ${
                    settings.post_process.llm_provider?.kind === "ollama"
                      ? "bg-ink-700 border-ink-400 text-ink-50"
                      : "bg-ink-900 border-ink-700 hover:border-ink-500"
                  }`}
                >
                  Ollama (Bielik, lokalnie)
                </button>
                <button
                  type="button"
                  disabled={saving}
                  onClick={() =>
                    save({
                      post_process: {
                        ...settings.post_process,
                        llm_provider: {
                          kind: "anthropic",
                          api_key: "",
                          model: "claude-sonnet-4-6",
                        },
                      },
                    })
                  }
                  className={`flex-1 px-3 py-2 rounded text-sm border ${
                    settings.post_process.llm_provider?.kind === "anthropic"
                      ? "bg-ink-700 border-ink-400 text-ink-50"
                      : "bg-ink-900 border-ink-700 hover:border-ink-500"
                  }`}
                >
                  Anthropic (Claude API)
                </button>
              </div>
            </div>

            {settings.post_process.llm_provider?.kind === "ollama" && (
              <>
                <div>
                  <label className="block text-xs text-ink-400 mb-1">Endpoint</label>
                  <input
                    type="text"
                    value={settings.post_process.llm_provider.endpoint}
                    onChange={(e) =>
                      save({
                        post_process: {
                          ...settings.post_process,
                          llm_provider: {
                            ...settings.post_process.llm_provider!,
                            endpoint: e.target.value,
                          } as LlmProvider,
                        },
                      })
                    }
                    disabled={saving}
                    className="w-full bg-ink-800 border border-ink-700 rounded px-2 py-1 text-sm font-mono"
                  />
                </div>
                <div>
                  <label className="block text-xs text-ink-400 mb-1">Model</label>
                  <input
                    type="text"
                    value={settings.post_process.llm_provider.model}
                    onChange={(e) =>
                      save({
                        post_process: {
                          ...settings.post_process,
                          llm_provider: {
                            ...settings.post_process.llm_provider!,
                            model: e.target.value,
                          } as LlmProvider,
                        },
                      })
                    }
                    disabled={saving}
                    className="w-full bg-ink-800 border border-ink-700 rounded px-2 py-1 text-sm font-mono"
                  />
                  <p className="text-xs text-ink-500 mt-1">
                    Pull przez <code>scripts/setup-ollama.ps1</code> lub{" "}
                    <code>ollama pull &lt;model&gt;</code>.
                  </p>
                </div>
              </>
            )}

            {settings.post_process.llm_provider?.kind === "anthropic" && (
              <>
                <div>
                  <label className="block text-xs text-ink-400 mb-1">API key</label>
                  <input
                    type="password"
                    value={settings.post_process.llm_provider.api_key}
                    onChange={(e) =>
                      save({
                        post_process: {
                          ...settings.post_process,
                          llm_provider: {
                            ...settings.post_process.llm_provider!,
                            api_key: e.target.value,
                          } as LlmProvider,
                        },
                      })
                    }
                    placeholder="sk-ant-..."
                    disabled={saving}
                    className="w-full bg-ink-800 border border-ink-700 rounded px-2 py-1 text-sm font-mono"
                  />
                </div>
                <div>
                  <label className="block text-xs text-ink-400 mb-1">Model</label>
                  <input
                    type="text"
                    value={settings.post_process.llm_provider.model}
                    onChange={(e) =>
                      save({
                        post_process: {
                          ...settings.post_process,
                          llm_provider: {
                            ...settings.post_process.llm_provider!,
                            model: e.target.value,
                          } as LlmProvider,
                        },
                      })
                    }
                    disabled={saving}
                    className="w-full bg-ink-800 border border-ink-700 rounded px-2 py-1 text-sm font-mono"
                  />
                </div>
              </>
            )}
          </div>
        )}
      </Section>

      {/* Custom dictionary */}
      <Section title="Słownik własny">
        <textarea
          value={dictDraft}
          onChange={(e) => setDictDraft(e.target.value)}
          onBlur={() =>
            save({
              custom_dictionary: dictDraft
                .split(/\r?\n/)
                .map((s) => s.trim())
                .filter(Boolean),
            })
          }
          disabled={saving}
          rows={5}
          placeholder="Po jednym terminie w linii: nazwy firm, branżowe akronimy, imiona&#10;np.&#10;HyperX&#10;Tauri&#10;sikorafranek"
          className="w-full bg-ink-800 border border-ink-700 rounded px-3 py-2 text-sm font-mono"
        />
        <p className="text-xs text-ink-400 mt-2">
          Słowa wstrzykiwane do prompta Whispera — pomaga z nietypowymi nazwami które inaczej są
          błędnie transkrybowane. Aktywne od kolejnego dyktowania.
        </p>
      </Section>

      <div className="flex items-center justify-between text-xs text-ink-500 pt-2">
        <span>{saving ? "Zapisuję…" : fmtSaved ? `Zapisano o ${fmtSaved}` : "Auto-save"}</span>
        {error && <span className="text-rec">{error}</span>}
      </div>
    </div>
  );
}

function Section({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <section className="bg-ink-900 border border-ink-700 rounded-lg p-4">
      <h2 className="font-semibold text-ink-100 mb-3">{title}</h2>
      {children}
    </section>
  );
}
