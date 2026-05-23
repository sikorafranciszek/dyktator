use anyhow::{Context, Result};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::injection::InjectionMethod;
use crate::postprocess::Mode;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum WhisperModel {
    Small,
    Medium,
    LargeV3,
}

impl WhisperModel {
    pub fn filename(&self) -> &'static str {
        match self {
            WhisperModel::Small => "ggml-small.bin",
            WhisperModel::Medium => "ggml-medium.bin",
            WhisperModel::LargeV3 => "ggml-large-v3.bin",
        }
    }

    pub fn approx_size_mb(&self) -> u32 {
        match self {
            WhisperModel::Small => 466,
            WhisperModel::Medium => 1463,
            WhisperModel::LargeV3 => 2950,
        }
    }
}

impl Default for WhisperModel {
    fn default() -> Self {
        WhisperModel::Medium
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    /// Format zgodny z `tauri-plugin-global-shortcut` (np. "CommandOrControl+Shift+Space").
    pub hotkey: String,

    /// None = system default mic.
    #[serde(default)]
    pub microphone: Option<String>,

    #[serde(default)]
    pub model: WhisperModel,

    #[serde(default)]
    pub injection_method: InjectionMethod,

    #[serde(default)]
    pub auto_start: bool,

    /// Ile ms czekać po Ctrl+V zanim przywrócimy backup schowka (Electron apki paste async).
    #[serde(default = "default_clipboard_restore_delay")]
    pub clipboard_restore_delay_ms: u32,

    /// Słownik własny — Faza 7 wstrzykuje do `initial_prompt` Whispera.
    #[serde(default)]
    pub custom_dictionary: Vec<String>,

    /// Text replacements po transkrypcji (Faza 6).
    /// Każda pozycja: `[pattern, replacement]`. `pattern` traktowany jako literal substring.
    #[serde(default)]
    pub text_replacements: Vec<[String; 2]>,

    /// Post-processing config — Faza 6.
    #[serde(default)]
    pub post_process: PostProcessConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostProcessConfig {
    #[serde(default = "default_true")]
    pub rules_enabled: bool,
    #[serde(default)]
    pub llm_enabled: bool,
    #[serde(default)]
    pub llm_provider: Option<LlmProvider>,
    #[serde(default)]
    pub mode: Mode,
}

impl Default for PostProcessConfig {
    fn default() -> Self {
        Self {
            rules_enabled: true,
            llm_enabled: false,
            llm_provider: None,
            mode: Mode::default(),
        }
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LlmProvider {
    Ollama { endpoint: String, model: String },
    Anthropic { api_key: String, model: String },
}

fn default_clipboard_restore_delay() -> u32 {
    200
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            hotkey: crate::hotkey::DEFAULT_HOTKEY.to_string(),
            microphone: None,
            model: WhisperModel::Medium,
            injection_method: InjectionMethod::default(),
            auto_start: false,
            clipboard_restore_delay_ms: default_clipboard_restore_delay(),
            custom_dictionary: Vec::new(),
            text_replacements: Vec::new(),
            post_process: PostProcessConfig::default(),
        }
    }
}

/// `%APPDATA%\Dyktator\settings.json`
pub fn settings_path() -> Result<PathBuf> {
    let appdata = dirs::data_dir().context("dirs::data_dir() returned None")?;
    Ok(appdata.join("Dyktator").join("settings.json"))
}

/// Wątkowo bezpieczny store: RwLock + atomowy zapis do dysku.
pub struct SettingsStore {
    inner: RwLock<Settings>,
    path: PathBuf,
}

impl SettingsStore {
    pub fn load_or_default() -> Result<Self> {
        let path = settings_path()?;
        let settings = if path.exists() {
            read_settings(&path).unwrap_or_else(|e| {
                tracing::warn!(
                    "settings.json uszkodzony ({e}) — używam defaults; oryginał backup do .corrupt"
                );
                let _ = std::fs::rename(&path, path.with_extension("json.corrupt"));
                Settings::default()
            })
        } else {
            tracing::info!("settings.json nie istnieje — tworzę domyślne");
            Settings::default()
        };

        let store = Self {
            inner: RwLock::new(settings),
            path,
        };
        let _ = store.save(); // upewnij się że plik istnieje
        Ok(store)
    }

    pub fn get(&self) -> Settings {
        self.inner.read().clone()
    }

    pub fn update(&self, new: Settings) -> Result<()> {
        *self.inner.write() = new;
        self.save()
    }

    fn save(&self) -> Result<()> {
        let snapshot = self.inner.read().clone();
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("create_dir_all {}", parent.display()))?;
        }
        let json = serde_json::to_string_pretty(&snapshot).context("serde to_string_pretty")?;
        let tmp = self.path.with_extension("json.tmp");
        std::fs::write(&tmp, json).with_context(|| format!("write {}", tmp.display()))?;
        std::fs::rename(&tmp, &self.path)
            .with_context(|| format!("rename {} → {}", tmp.display(), self.path.display()))?;
        Ok(())
    }
}

fn read_settings(path: &Path) -> Result<Settings> {
    let txt = std::fs::read_to_string(path)
        .with_context(|| format!("read {}", path.display()))?;
    let s: Settings = serde_json::from_str(&txt).context("serde from_str")?;
    Ok(s)
}
