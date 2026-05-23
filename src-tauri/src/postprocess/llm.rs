use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use std::time::Duration;

use crate::store::settings::LlmProvider;

/// Latest Claude model id (Sonnet 4.6, dobry balans szybkość/jakość/cena dla post-procesu).
pub const ANTHROPIC_DEFAULT_MODEL: &str = "claude-sonnet-4-6";
pub const ANTHROPIC_API_VERSION: &str = "2023-06-01";

/// Wywołuje LLM żeby przekształcił `raw_text` zgodnie z `system_prompt`.
/// Synchroniczne (blocking) — uruchamiamy z dictation task thread, nie z runtime.
pub fn run(provider: &LlmProvider, system_prompt: &str, raw_text: &str) -> Result<String> {
    match provider {
        LlmProvider::Ollama { endpoint, model } => call_ollama(endpoint, model, system_prompt, raw_text),
        LlmProvider::Anthropic { api_key, model } => call_anthropic(api_key, model, system_prompt, raw_text),
    }
}

// ---------- Ollama ----------

#[derive(Serialize)]
struct OllamaRequest<'a> {
    model: &'a str,
    system: &'a str,
    prompt: &'a str,
    stream: bool,
    /// Niska temperatura — chcemy deterministycznego post-procesu, nie kreatywności.
    options: OllamaOptions,
}

#[derive(Serialize)]
struct OllamaOptions {
    temperature: f32,
    num_predict: i32,
}

#[derive(Deserialize)]
struct OllamaResponse {
    response: String,
}

fn call_ollama(endpoint: &str, model: &str, system: &str, prompt: &str) -> Result<String> {
    let url = if endpoint.ends_with("/api/generate") {
        endpoint.to_string()
    } else {
        format!("{}/api/generate", endpoint.trim_end_matches('/'))
    };

    let req = OllamaRequest {
        model,
        system,
        prompt,
        stream: false,
        options: OllamaOptions {
            temperature: 0.2,
            // Output zwykle podobny do inputu długością; max 2x z headroomem.
            num_predict: ((prompt.len() as f32 * 1.5) as i32).max(200),
        },
    };

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(60))
        .build()
        .context("reqwest client build")?;

    let resp: OllamaResponse = client
        .post(&url)
        .json(&req)
        .send()
        .with_context(|| format!("POST {url} (Ollama działa? `ollama serve`)"))?
        .error_for_status()
        .context("Ollama returned HTTP error")?
        .json()
        .context("Ollama response parse")?;

    Ok(resp.response.trim().to_string())
}

// ---------- Anthropic ----------

#[derive(Serialize)]
struct AnthropicRequest<'a> {
    model: &'a str,
    max_tokens: i32,
    temperature: f32,
    system: &'a str,
    messages: Vec<AnthropicMessage<'a>>,
}

#[derive(Serialize)]
struct AnthropicMessage<'a> {
    role: &'a str,
    content: &'a str,
}

#[derive(Deserialize)]
struct AnthropicResponse {
    content: Vec<AnthropicContent>,
}

#[derive(Deserialize)]
struct AnthropicContent {
    #[serde(rename = "type")]
    kind: String,
    text: Option<String>,
}

fn call_anthropic(api_key: &str, model: &str, system: &str, prompt: &str) -> Result<String> {
    if api_key.is_empty() {
        return Err(anyhow!("brak Anthropic API key w settings"));
    }

    let model = if model.is_empty() {
        ANTHROPIC_DEFAULT_MODEL
    } else {
        model
    };

    let req = AnthropicRequest {
        model,
        max_tokens: ((prompt.len() as f32 * 1.5) as i32).max(400),
        temperature: 0.2,
        system,
        messages: vec![AnthropicMessage {
            role: "user",
            content: prompt,
        }],
    };

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(60))
        .build()
        .context("reqwest client build")?;

    let resp: AnthropicResponse = client
        .post("https://api.anthropic.com/v1/messages")
        .header("x-api-key", api_key)
        .header("anthropic-version", ANTHROPIC_API_VERSION)
        .header("content-type", "application/json")
        .json(&req)
        .send()
        .context("POST api.anthropic.com")?
        .error_for_status()
        .context("Anthropic returned HTTP error (sprawdź API key)")?
        .json()
        .context("Anthropic response parse")?;

    let text = resp
        .content
        .into_iter()
        .filter(|c| c.kind == "text")
        .filter_map(|c| c.text)
        .collect::<Vec<_>>()
        .join("\n");

    Ok(text.trim().to_string())
}
