pub mod llm;
pub mod modes;
pub mod rules;

pub use modes::Mode;

use crate::store::Settings;

/// Pipeline: surowy whisper output → rules → optional LLM → final.
/// Każdy krok jest opcjonalny — settings decydują.
pub fn run(raw: &str, settings: &Settings) -> String {
    let mut text = raw.trim().to_string();
    if text.is_empty() {
        return text;
    }

    // 1. Rules (deterministyczne, zero-network). Domyślnie ON.
    if settings.post_process.rules_enabled {
        text = rules::apply(&text, &settings.text_replacements);
    }

    // 2. LLM (optional). Tylko gdy włączony i mamy providera + mode != Plain.
    if settings.post_process.llm_enabled {
        let mode = settings.post_process.mode;
        if !mode.skips_llm() {
            if let Some(provider) = &settings.post_process.llm_provider {
                let started = std::time::Instant::now();
                match llm::run(provider, mode.system_prompt(), &text) {
                    Ok(processed) => {
                        tracing::info!(
                            "LLM {:?} {:?} ok ({:.2}s, {} → {} chars)",
                            provider_kind(provider),
                            mode,
                            started.elapsed().as_secs_f32(),
                            text.chars().count(),
                            processed.chars().count(),
                        );
                        text = processed;
                    }
                    Err(e) => {
                        tracing::warn!(
                            "LLM post-process failed ({e}) — używam surowego tekstu po regułach"
                        );
                    }
                }
            }
        }
    }

    text
}

fn provider_kind(p: &crate::store::settings::LlmProvider) -> &'static str {
    match p {
        crate::store::settings::LlmProvider::Ollama { .. } => "ollama",
        crate::store::settings::LlmProvider::Anthropic { .. } => "anthropic",
    }
}
