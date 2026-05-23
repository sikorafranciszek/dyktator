import { useState } from "react";
import { getVersion } from "@tauri-apps/api/app";

export default function App() {
  const [version, setVersion] = useState<string>("?");

  return (
    <div className="min-h-full p-8">
      <header className="mb-8">
        <h1 className="text-3xl font-bold">Dyktator</h1>
        <p className="text-ink-300 text-sm mt-1">
          Voice-to-text PL na Windows — szkielet (Faza 1)
        </p>
      </header>

      <main className="space-y-4">
        <section className="bg-ink-900 border border-ink-700 rounded-lg p-4">
          <h2 className="font-semibold text-ink-100 mb-2">Status</h2>
          <ul className="text-sm text-ink-300 space-y-1">
            <li>✓ Tauri 2 + React 19 + TS + Tailwind</li>
            <li>✓ Tray/overlay window skonfigurowane</li>
            <li>✓ Pluginy: global-shortcut, autostart, clipboard, dialog, fs</li>
            <li>○ Audio capture (Faza 2)</li>
            <li>○ Whisper (Faza 2)</li>
            <li>○ Hotkey + injection (Faza 3)</li>
          </ul>
        </section>

        <button
          type="button"
          onClick={async () => {
            try {
              const v = await getVersion();
              setVersion(v);
            } catch (e) {
              setVersion(`error: ${e}`);
            }
          }}
          className="px-4 py-2 bg-ink-700 hover:bg-ink-600 rounded text-sm"
        >
          Pobierz wersję z Tauri API
        </button>
        <p className="text-xs text-ink-400">Wersja: {version}</p>
      </main>
    </div>
  );
}
