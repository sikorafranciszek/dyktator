import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";

type HistoryEntry = {
  id: number;
  timestamp: string; // ISO-8601 UTC
  raw_text: string;
  processed_text: string;
  mode: string;
  model: string;
  audio_seconds: number;
  compute_seconds: number;
};

export function HistoryPage() {
  const [entries, setEntries] = useState<HistoryEntry[]>([]);
  const [query, setQuery] = useState("");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [copiedId, setCopiedId] = useState<number | null>(null);

  async function refresh(q: string = query) {
    setLoading(true);
    setError(null);
    try {
      const list = await invoke<HistoryEntry[]>("history_search", { query: q });
      setEntries(list);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    refresh("");
  }, []);

  useEffect(() => {
    const t = setTimeout(() => refresh(query), 200);
    return () => clearTimeout(t);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [query]);

  async function del(id: number) {
    try {
      await invoke("history_delete", { id });
      setEntries((prev) => prev.filter((e) => e.id !== id));
    } catch (e) {
      setError(String(e));
    }
  }

  async function copy(text: string, id: number) {
    await writeText(text);
    setCopiedId(id);
    setTimeout(() => setCopiedId((c) => (c === id ? null : c)), 1500);
  }

  async function pasteAgain(text: string) {
    try {
      await invoke("history_paste_again", { text });
    } catch (e) {
      setError(String(e));
    }
  }

  async function clearAll() {
    if (!confirm("Usunąć wszystkie wpisy historii?")) return;
    try {
      await invoke("history_clear");
      setEntries([]);
    } catch (e) {
      setError(String(e));
    }
  }

  return (
    <div className="space-y-3">
      <div className="flex items-center gap-2">
        <input
          type="text"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder="Szukaj w transkrypcjach…"
          className="flex-1 bg-ink-800 border border-ink-700 rounded px-3 py-2 text-sm"
        />
        <button
          onClick={clearAll}
          disabled={entries.length === 0}
          className="px-3 py-2 bg-ink-700 hover:bg-ink-600 rounded text-xs disabled:opacity-40"
          title="Usuń wszystkie wpisy"
        >
          Wyczyść
        </button>
      </div>

      {error && (
        <div className="bg-rec-dim/30 border border-rec rounded p-3 text-xs text-ink-200">
          {error}
        </div>
      )}

      {loading ? (
        <p className="text-sm text-ink-400">Ładowanie…</p>
      ) : entries.length === 0 ? (
        <p className="text-sm text-ink-400">
          {query ? "Brak wyników." : "Brak transkrypcji. Powiedz coś przez hotkey!"}
        </p>
      ) : (
        <ul className="space-y-2">
          {entries.map((e) => (
            <li
              key={e.id}
              className="bg-ink-900 border border-ink-700 rounded-lg p-3 group"
            >
              <div className="flex items-start justify-between gap-3 mb-2">
                <div className="text-xs text-ink-500">
                  {formatTimestamp(e.timestamp)} ·{" "}
                  <span className="font-mono">{e.mode}</span> ·{" "}
                  <span className="font-mono">{e.model}</span> ·{" "}
                  {e.audio_seconds.toFixed(1)}s audio →{" "}
                  {e.compute_seconds.toFixed(2)}s compute
                </div>
                <div className="flex gap-1 opacity-60 group-hover:opacity-100 transition">
                  <button
                    onClick={() => copy(e.processed_text, e.id)}
                    className="px-2 py-1 text-xs bg-ink-800 hover:bg-ink-700 rounded"
                    title="Kopiuj do schowka"
                  >
                    {copiedId === e.id ? "✓ Skopiowane" : "📋"}
                  </button>
                  <button
                    onClick={() => pasteAgain(e.processed_text)}
                    className="px-2 py-1 text-xs bg-ink-800 hover:bg-ink-700 rounded"
                    title="Wklej w aktywnym oknie"
                  >
                    ↩ Wklej
                  </button>
                  <button
                    onClick={() => del(e.id)}
                    className="px-2 py-1 text-xs bg-ink-800 hover:bg-rec/70 rounded"
                    title="Usuń"
                  >
                    🗑
                  </button>
                </div>
              </div>
              <p className="text-sm text-ink-100 break-words">{e.processed_text}</p>
              {e.processed_text !== e.raw_text && (
                <details className="mt-2">
                  <summary className="text-xs text-ink-500 cursor-pointer">
                    raw (surowy Whisper, przed post-procesem)
                  </summary>
                  <p className="text-xs text-ink-400 mt-1 italic">{e.raw_text}</p>
                </details>
              )}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

function formatTimestamp(iso: string): string {
  try {
    const d = new Date(iso);
    return d.toLocaleString("pl-PL", {
      year: "numeric",
      month: "2-digit",
      day: "2-digit",
      hour: "2-digit",
      minute: "2-digit",
      second: "2-digit",
    });
  } catch {
    return iso;
  }
}
