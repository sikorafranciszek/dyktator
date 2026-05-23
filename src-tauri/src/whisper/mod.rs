pub mod engine;
pub mod model_downloader;

use anyhow::{anyhow, Result};
use std::path::PathBuf;

/// Lokalizacja modeli: `%APPDATA%\Dyktator\models\`.
pub fn models_dir() -> Result<PathBuf> {
    let appdata = dirs::data_dir().ok_or_else(|| anyhow!("dirs::data_dir() zwrócił None"))?;
    Ok(appdata.join("Dyktator").join("models"))
}

pub fn default_model_path() -> Result<PathBuf> {
    Ok(models_dir()?.join("ggml-medium.bin"))
}
