// Overlay window — Faza 4 pokaże waveform + statusy. Na razie stub żeby okno coś wyświetlało gdy
// zostanie odsłonięte ręcznie do testów.

export default function Overlay() {
  return (
    <div className="flex items-center justify-center h-full">
      <div className="bg-ink-900/80 backdrop-blur-md border border-ink-700 rounded-xl px-4 py-3 shadow-lg">
        <div className="flex items-center gap-3">
          <span className="w-2.5 h-2.5 rounded-full bg-rec animate-pulse" />
          <span className="text-sm text-ink-100">Dyktator overlay (stub)</span>
        </div>
      </div>
    </div>
  );
}
