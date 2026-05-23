use anyhow::{anyhow, Context, Result};
use futures_util::StreamExt;
use serde::Serialize;
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, Runtime};
use tokio::fs::File;
use tokio::io::AsyncWriteExt;

use crate::store::WhisperModel;

const HF_BASE: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main";

#[derive(Serialize, Clone)]
pub struct DownloadProgress {
    pub model: WhisperModel,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub done: bool,
}

/// Pobiera model do `models_dir()/<filename>`. Idempotentne — jeśli plik istnieje, OK.
/// Emit `download-progress` event z `DownloadProgress` co ~200ms (lub na końcu).
pub async fn download<R: Runtime>(app: &AppHandle<R>, model: WhisperModel) -> Result<PathBuf> {
    let dir = super::models_dir()?;
    tokio::fs::create_dir_all(&dir).await?;
    let dest = dir.join(model.filename());
    if dest.exists() {
        tracing::info!("model {:?} już istnieje: {}", model, dest.display());
        let _ = app.emit(
            "download-progress",
            DownloadProgress {
                model,
                downloaded_bytes: dest.metadata().map(|m| m.len()).unwrap_or(0),
                total_bytes: dest.metadata().map(|m| m.len()).unwrap_or(0),
                done: true,
            },
        );
        return Ok(dest);
    }

    let url = format!("{}/{}", HF_BASE, model.filename());
    let partial = dest.with_extension("bin.part");
    tracing::info!("pobieranie {url} → {}", dest.display());

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(60 * 30))
        .build()?;
    let resp = client
        .get(&url)
        .send()
        .await
        .with_context(|| format!("GET {url}"))?
        .error_for_status()
        .with_context(|| format!("HTTP error for {url}"))?;

    let total_bytes = resp.content_length().unwrap_or(0);
    let mut downloaded: u64 = 0;
    let mut last_emit = std::time::Instant::now();

    let mut file = File::create(&partial)
        .await
        .with_context(|| format!("create {}", partial.display()))?;
    let mut stream = resp.bytes_stream();

    while let Some(chunk) = stream.next().await {
        let chunk = chunk.context("download chunk")?;
        file.write_all(&chunk).await.context("write chunk")?;
        downloaded += chunk.len() as u64;

        if last_emit.elapsed() > std::time::Duration::from_millis(200) {
            let _ = app.emit(
                "download-progress",
                DownloadProgress {
                    model,
                    downloaded_bytes: downloaded,
                    total_bytes,
                    done: false,
                },
            );
            last_emit = std::time::Instant::now();
        }
    }
    file.flush().await?;
    drop(file);

    tokio::fs::rename(&partial, &dest)
        .await
        .with_context(|| format!("rename {} → {}", partial.display(), dest.display()))?;

    let _ = app.emit(
        "download-progress",
        DownloadProgress {
            model,
            downloaded_bytes: downloaded,
            total_bytes: total_bytes.max(downloaded),
            done: true,
        },
    );

    tracing::info!(
        "model {:?} pobrany ({} MB)",
        model,
        downloaded / 1024 / 1024
    );
    Ok(dest)
}

/// Sprawdza czy podane modele można pobrać (HEAD request, bez tworzenia plików).
#[allow(dead_code)]
pub async fn check_availability(model: WhisperModel) -> Result<u64> {
    let url = format!("{}/{}", HF_BASE, model.filename());
    let resp = reqwest::Client::new()
        .head(&url)
        .send()
        .await?
        .error_for_status()?;
    resp.content_length()
        .ok_or_else(|| anyhow!("brak Content-Length w odpowiedzi HEAD"))
}
