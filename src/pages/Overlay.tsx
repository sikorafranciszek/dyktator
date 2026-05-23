import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";

type State = "idle" | "recording" | "processing" | "injecting";

export default function Overlay() {
  const [state, setState] = useState<State>("recording");
  const [lastError, setLastError] = useState<string | null>(null);

  useEffect(() => {
    const unlistens = [
      listen<string>("dictation-state", (e) => {
        setState(e.payload as State);
        setLastError(null);
      }),
      listen<string>("dictation-error", (e) => setLastError(e.payload)),
    ];
    return () => {
      unlistens.forEach((p) => p.then((unl) => unl()));
    };
  }, []);

  // Layout: pastylka 240×80, treść w środku.
  return (
    <div className="flex items-center justify-center h-screen">
      <div className="bg-ink-950/85 backdrop-blur-md border border-ink-700 rounded-2xl px-4 py-3 shadow-2xl flex items-center gap-3 w-[220px]">
        <IndicatorDot state={state} />
        <div className="flex-1 min-w-0">
          <p className="text-xs text-ink-100 font-medium">{labelFor(state)}</p>
          {lastError ? (
            <p className="text-[10px] text-rec truncate" title={lastError}>
              {lastError}
            </p>
          ) : (
            <p className="text-[10px] text-ink-400">{subLabelFor(state)}</p>
          )}
        </div>
      </div>
    </div>
  );
}

function IndicatorDot({ state }: { state: State }) {
  switch (state) {
    case "recording":
      return (
        <div className="relative w-4 h-4">
          <span className="absolute inset-0 rounded-full bg-rec animate-ping opacity-75" />
          <span className="absolute inset-0 rounded-full bg-rec" />
        </div>
      );
    case "processing":
      return (
        <div className="w-4 h-4 border-2 border-yellow-400 border-t-transparent rounded-full animate-spin" />
      );
    case "injecting":
      return <div className="w-4 h-4 rounded-full bg-blue-400 animate-pulse" />;
    case "idle":
    default:
      return <div className="w-4 h-4 rounded-full bg-ink-500" />;
  }
}

function labelFor(s: State) {
  switch (s) {
    case "recording":
      return "Nagrywam";
    case "processing":
      return "Transkrybuję";
    case "injecting":
      return "Wklejam";
    case "idle":
    default:
      return "Gotowy";
  }
}

function subLabelFor(s: State) {
  switch (s) {
    case "recording":
      return "Mów po polsku — puść skrót gdy skończysz";
    case "processing":
      return "Whisper na GPU";
    case "injecting":
      return "Ctrl+V";
    case "idle":
    default:
      return "Ctrl+Shift+Space";
  }
}
