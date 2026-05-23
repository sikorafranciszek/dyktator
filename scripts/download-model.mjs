#!/usr/bin/env node
// Pobiera model whisper.cpp z HuggingFace do %APPDATA%\Dyktator\models\.
// Używamy Node (nie cargo/curl) bo Node ma własny TLS i nie wpada na schannel revocation issue.
//
// Użycie:
//   node scripts/download-model.mjs [small|medium|large-v3]   (domyślnie: medium)
//
// Po Fazie 8 ten download będzie zrobiony przez backend Rusta z UI progress barem.

import { createWriteStream, existsSync, mkdirSync, statSync, renameSync } from "node:fs";
import { dirname, join } from "node:path";
import { get } from "node:https";

const MODEL = process.argv[2] || "medium";
const BASE_URL = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main";
const FILES = {
  small: "ggml-small.bin",
  medium: "ggml-medium.bin",
  "large-v3": "ggml-large-v3.bin",
};
const file = FILES[MODEL];
if (!file) {
  console.error(`Unknown model: ${MODEL}. Dostępne: ${Object.keys(FILES).join(", ")}`);
  process.exit(2);
}

const appdata = process.env.APPDATA || join(process.env.USERPROFILE, "AppData", "Roaming");
const dest = join(appdata, "Dyktator", "models", file);
const partial = `${dest}.part`;

mkdirSync(dirname(dest), { recursive: true });

if (existsSync(dest)) {
  const sz = statSync(dest).size;
  console.log(`Model już istnieje: ${dest} (${(sz / 1024 / 1024).toFixed(1)} MB) — pomijam`);
  process.exit(0);
}

const url = `${BASE_URL}/${file}`;
console.log(`Pobieranie ${file} z ${url}`);
console.log(`→ ${dest}`);

function download(reqUrl, redirectsLeft = 5) {
  const req = get(reqUrl, (res) => {
    if (res.statusCode >= 300 && res.statusCode < 400 && res.headers.location) {
      if (redirectsLeft <= 0) {
        console.error("Too many redirects");
        process.exit(1);
      }
      res.resume();
      return download(res.headers.location, redirectsLeft - 1);
    }
    if (res.statusCode !== 200) {
      console.error(`HTTP ${res.statusCode}`);
      process.exit(1);
    }

    const total = parseInt(res.headers["content-length"] || "0", 10);
    let received = 0;
    let lastReport = Date.now();
    const out = createWriteStream(partial);

    res.on("data", (chunk) => {
      received += chunk.length;
      const now = Date.now();
      if (now - lastReport > 2000) {
        const mb = (received / 1024 / 1024).toFixed(1);
        const tot = (total / 1024 / 1024).toFixed(0);
        const pct = total ? ((received / total) * 100).toFixed(1) : "?";
        console.log(`${mb} MB / ${tot} MB (${pct}%)`);
        lastReport = now;
      }
    });
    res.pipe(out);
    out.on("finish", () => {
      out.close(() => {
        renameSync(partial, dest);
        const finalSize = (statSync(dest).size / 1024 / 1024).toFixed(1);
        console.log(`✓ Done: ${dest} (${finalSize} MB)`);
      });
    });
    out.on("error", (e) => {
      console.error("write error:", e.message);
      process.exit(1);
    });
  });
  req.on("error", (e) => {
    console.error("network error:", e.message);
    process.exit(1);
  });
}

download(url);
