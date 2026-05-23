import { useEffect, useRef, useState } from "react";

/**
 * Captures a key combo i zwraca string w formacie `tauri-plugin-global-shortcut`
 * (np. "CommandOrControl+Shift+Space"). Wymagany ≥1 modyfikator + 1 klawisz nie-mod.
 */
export function HotkeyPicker({
  value,
  onChange,
  disabled,
}: {
  value: string;
  onChange: (next: string) => void;
  disabled?: boolean;
}) {
  const [capturing, setCapturing] = useState(false);
  const [preview, setPreview] = useState<string>(value);
  const inputRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    setPreview(value);
  }, [value]);

  useEffect(() => {
    if (!capturing) return;
    const onKeyDown = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      const combo = comboFromEvent(e);
      if (combo) {
        setPreview(combo);
        if (!isModifierOnly(e)) {
          onChange(combo);
          setCapturing(false);
        }
      }
    };
    const onBlur = () => setCapturing(false);
    window.addEventListener("keydown", onKeyDown, true);
    inputRef.current?.addEventListener("blur", onBlur);
    return () => {
      window.removeEventListener("keydown", onKeyDown, true);
      inputRef.current?.removeEventListener("blur", onBlur);
    };
  }, [capturing, onChange]);

  return (
    <div className="flex items-center gap-2">
      <div
        ref={inputRef}
        tabIndex={0}
        onClick={() => !disabled && setCapturing(true)}
        className={`flex-1 px-3 py-2 rounded border text-sm font-mono cursor-pointer ${
          capturing
            ? "border-rec bg-ink-800 text-rec"
            : "border-ink-700 bg-ink-800 text-ink-100 hover:border-ink-500"
        } ${disabled ? "opacity-50 cursor-not-allowed" : ""}`}
      >
        {capturing ? (preview ? `${preview} …` : "Wciśnij kombinację…") : preview || "(brak)"}
      </div>
      {!capturing && (
        <button
          type="button"
          onClick={() => setCapturing(true)}
          disabled={disabled}
          className="px-3 py-2 bg-ink-700 hover:bg-ink-600 rounded text-xs"
        >
          Zmień
        </button>
      )}
    </div>
  );
}

function isModifierOnly(e: KeyboardEvent): boolean {
  return ["Control", "Shift", "Alt", "Meta", "OS"].includes(e.key);
}

function comboFromEvent(e: KeyboardEvent): string | null {
  const mods: string[] = [];
  if (e.ctrlKey) mods.push("CommandOrControl");
  if (e.altKey) mods.push("Alt");
  if (e.shiftKey) mods.push("Shift");
  if (e.metaKey) mods.push("Super");

  if (isModifierOnly(e)) {
    return mods.join("+");
  }

  const key = codeToTauriKey(e.code);
  if (!key) return null;
  if (mods.length === 0) return null; // nie zezwalamy na hotkey bez modyfikatora
  return [...mods, key].join("+");
}

function codeToTauriKey(code: string): string | null {
  // tauri-plugin-global-shortcut akceptuje nazwy zgodne z global-hotkey crate.
  // Najczęstsze: KeyA..Z → "KeyA", Digit0..9 → "Digit0", F1..F12 → "F1",
  // Space, Enter, Backspace, Tab, Escape, Arrow*, Comma, Period, Slash, itd.
  if (/^Key[A-Z]$/.test(code)) return code;
  if (/^Digit[0-9]$/.test(code)) return code;
  if (/^F([1-9]|1[0-2])$/.test(code)) return code;
  if (
    [
      "Space",
      "Enter",
      "Backspace",
      "Tab",
      "Escape",
      "ArrowUp",
      "ArrowDown",
      "ArrowLeft",
      "ArrowRight",
      "Home",
      "End",
      "PageUp",
      "PageDown",
      "Insert",
      "Delete",
      "Minus",
      "Equal",
      "BracketLeft",
      "BracketRight",
      "Backslash",
      "Semicolon",
      "Quote",
      "Comma",
      "Period",
      "Slash",
      "Backquote",
    ].includes(code)
  )
    return code;
  return null;
}
