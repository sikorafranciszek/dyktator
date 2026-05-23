use anyhow::{anyhow, Context, Result};
use parking_lot::Mutex;
use std::path::{Path, PathBuf};
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

/// Bazowy initial_prompt po polsku — kotwiczy Whispera w kontekście diakrytyków i interpunkcji PL.
pub const POLISH_INITIAL_PROMPT: &str =
    "Transkrypcja polskiej mowy. Zachowaj polskie znaki diakrytyczne: ą, ć, ę, ł, ń, ó, ś, ź, ż. Stosuj polską interpunkcję.";

/// Wrapper na `WhisperContext` — ładowany RAZ na starcie aplikacji.
/// State jest tworzony per-transkrypcja (nie współdzielimy między wątkami).
pub struct WhisperEngine {
    /// `WhisperContext` jest `Send + Sync` (kontekst tylko-do-odczytu po załadowaniu).
    /// Tworzenie `WhisperState` przez `create_state()` jest tanie.
    ctx: WhisperContext,
    model_path: PathBuf,
    /// Dodatkowy słownik (Faza 7) — sklejany z bazowym promptem.
    custom_dictionary: Mutex<Vec<String>>,
}

impl WhisperEngine {
    pub fn load(model_path: impl AsRef<Path>) -> Result<Self> {
        let p = model_path.as_ref().to_path_buf();
        if !p.exists() {
            return Err(anyhow!(
                "model whisper.cpp nie znaleziony: {}\n\
                 pobierz: `node scripts/download-model.mjs medium`",
                p.display()
            ));
        }

        let path_str = p
            .to_str()
            .ok_or_else(|| anyhow!("ścieżka modelu nie jest UTF-8: {}", p.display()))?;

        tracing::info!("ładowanie modelu Whisper: {}", path_str);
        let started = std::time::Instant::now();
        let ctx = WhisperContext::new_with_params(path_str, WhisperContextParameters::default())
            .with_context(|| format!("WhisperContext::new_with_params dla {}", p.display()))?;
        tracing::info!(
            "model załadowany w {:.2}s",
            started.elapsed().as_secs_f32()
        );

        Ok(Self {
            ctx,
            model_path: p,
            custom_dictionary: Mutex::new(Vec::new()),
        })
    }

    pub fn model_path(&self) -> &Path {
        &self.model_path
    }

    pub fn set_custom_dictionary(&self, words: Vec<String>) {
        *self.custom_dictionary.lock() = words;
    }

    /// Transkrybuje PCM 16 kHz mono f32 → string PL.
    pub fn transcribe(&self, pcm_16khz_mono: &[f32]) -> Result<TranscriptionResult> {
        if pcm_16khz_mono.is_empty() {
            return Err(anyhow!("brak danych audio do transkrypcji"));
        }

        let prompt = self.build_initial_prompt();

        let mut state = self.ctx.create_state().context("create_state failed")?;
        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        params.set_language(Some("pl"));
        params.set_initial_prompt(&prompt);
        params.set_translate(false);
        params.set_no_context(true);
        params.set_single_segment(false);
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);
        params.set_suppress_blank(true);
        // n_threads = 0 oznacza, że whisper.cpp wybierze sam (zwykle wszystkie rdzenie).
        // Wymuszamy tutaj liczbę logicznych CPU, żeby było przewidywalne.
        let cpus = std::thread::available_parallelism()
            .map(|n| n.get() as i32)
            .unwrap_or(4);
        params.set_n_threads(cpus);

        let started = std::time::Instant::now();
        state
            .full(params, pcm_16khz_mono)
            .map_err(|e| anyhow!("whisper full() failed: {e:?}"))?;
        let elapsed = started.elapsed();

        let n_segments = state.full_n_segments();
        let mut text = String::new();
        for i in 0..n_segments {
            let seg = state
                .get_segment(i)
                .ok_or_else(|| anyhow!("get_segment({i}) returned None"))?;
            let s = seg
                .to_str_lossy()
                .map_err(|e| anyhow!("segment({i}).to_str_lossy failed: {e:?}"))?;
            text.push_str(&s);
        }

        let trimmed = text.trim().to_string();
        tracing::info!(
            "transkrypcja {} sampli ({:.2}s audio) w {:.2}s CPU → {} znaków",
            pcm_16khz_mono.len(),
            pcm_16khz_mono.len() as f32 / super::super::audio::capture::WHISPER_SAMPLE_RATE as f32,
            elapsed.as_secs_f32(),
            trimmed.len()
        );

        Ok(TranscriptionResult {
            text: trimmed,
            audio_seconds: pcm_16khz_mono.len() as f32
                / super::super::audio::capture::WHISPER_SAMPLE_RATE as f32,
            compute_seconds: elapsed.as_secs_f32(),
        })
    }

    fn build_initial_prompt(&self) -> String {
        let dict = self.custom_dictionary.lock();
        if dict.is_empty() {
            POLISH_INITIAL_PROMPT.to_string()
        } else {
            format!("{POLISH_INITIAL_PROMPT} Terminologia: {}.", dict.join(", "))
        }
    }
}

pub struct TranscriptionResult {
    pub text: String,
    pub audio_seconds: f32,
    pub compute_seconds: f32,
}
