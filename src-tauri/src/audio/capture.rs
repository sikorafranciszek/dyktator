use anyhow::{anyhow, Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use parking_lot::Mutex;
use rubato::{
    Resampler, SincFixedIn, SincInterpolationParameters, SincInterpolationType, WindowFunction,
};
use std::path::PathBuf;
use std::sync::Arc;

/// Docelowy sample rate dla whisper.cpp.
pub const WHISPER_SAMPLE_RATE: u32 = 16_000;

/// Trzyma aktywny cpal Stream oraz bufor f32 (downmixed do mono, ale jeszcze w
/// natywnym sample rate urządzenia — resampling robi się dopiero przy `stop()`,
/// żeby capture callback był maksymalnie lekki).
pub struct AudioCapture {
    stream: Stream,
    buffer: Arc<Mutex<Vec<f32>>>,
    source_sample_rate: u32,
}

impl AudioCapture {
    /// Startuje capture z domyślnego urządzenia wejściowego (None lub "(system default)")
    /// lub o podanej nazwie. Sufiks " [default]" jest ignorowany.
    pub fn start(device_name: Option<&str>) -> Result<Self> {
        let host = cpal::default_host();
        let normalized = device_name
            .map(|s| s.trim_end_matches(" [default]").trim())
            .filter(|s| !s.is_empty() && *s != "(system default)");

        let device = match normalized {
            None => host
                .default_input_device()
                .ok_or_else(|| anyhow!("brak domyślnego urządzenia wejściowego"))?,
            Some(name) => host
                .input_devices()
                .context("nie udało się odczytać urządzeń wejściowych")?
                .find(|d| d.name().map(|n| n == name).unwrap_or(false))
                .ok_or_else(|| anyhow!("nie znaleziono mikrofonu: {name}"))?,
        };

        let supported = device
            .default_input_config()
            .context("nie udało się pobrać domyślnej konfiguracji wejścia")?;
        let source_sample_rate = supported.sample_rate().0;
        let channels = supported.channels();
        let sample_format = supported.sample_format();

        let config: StreamConfig = supported.into();

        let buffer = Arc::new(Mutex::new(Vec::<f32>::with_capacity(
            (source_sample_rate as usize) * 30, // pre-alloc ~30s
        )));

        let err_fn = |e| tracing::warn!("audio stream error: {e}");

        let buf_for_cb = Arc::clone(&buffer);
        let stream = match sample_format {
            SampleFormat::F32 => device.build_input_stream(
                &config,
                move |data: &[f32], _| append_downmixed_f32(data, channels, &buf_for_cb),
                err_fn,
                None,
            ),
            SampleFormat::I16 => device.build_input_stream(
                &config,
                move |data: &[i16], _| {
                    let mut buf = buf_for_cb.lock();
                    for frame in data.chunks(channels as usize) {
                        let sum: f32 = frame.iter().map(|&s| s as f32 / i16::MAX as f32).sum();
                        buf.push(sum / channels as f32);
                    }
                },
                err_fn,
                None,
            ),
            SampleFormat::U16 => device.build_input_stream(
                &config,
                move |data: &[u16], _| {
                    let mut buf = buf_for_cb.lock();
                    for frame in data.chunks(channels as usize) {
                        let sum: f32 = frame
                            .iter()
                            .map(|&s| (s as f32 - 32768.0) / 32768.0)
                            .sum();
                        buf.push(sum / channels as f32);
                    }
                },
                err_fn,
                None,
            ),
            other => return Err(anyhow!("nieobsługiwany SampleFormat: {other:?}")),
        }
        .context("build_input_stream failed")?;

        stream.play().context("nie udało się rozpocząć nagrywania")?;

        tracing::info!(
            "audio capture started: device={:?}, sr={}, ch={}, fmt={:?}",
            device.name().ok(),
            source_sample_rate,
            channels,
            sample_format
        );

        Ok(Self {
            stream,
            buffer,
            source_sample_rate,
        })
    }

    /// Zatrzymuje stream i zwraca PCM zresamplowane do 16 kHz mono f32.
    /// Jeśli `debug_dir` jest Some, zapisuje surowy capture i wersję 16 kHz jako WAV.
    pub fn stop(self, debug_dir: Option<&std::path::Path>) -> Result<CaptureResult> {
        drop(self.stream); // zatrzymuje capture
        let raw = std::mem::take(&mut *self.buffer.lock());
        let src_rate = self.source_sample_rate;

        // Statystyki PRZED resamplem — wykrywają "głuchy" mikrofon.
        let stats = audio_stats(&raw);
        tracing::info!(
            "captured {} samples ({:.2}s @ {} Hz) — min={:.4} max={:.4} rms={:.4} non_zero={:.1}%",
            raw.len(),
            raw.len() as f32 / src_rate as f32,
            src_rate,
            stats.min,
            stats.max,
            stats.rms,
            stats.non_zero_pct
        );

        if raw.is_empty() {
            return Err(anyhow!("brak nagranego audio (0 sampli)"));
        }

        let raw_wav_path = if let Some(dir) = debug_dir {
            let _ = std::fs::create_dir_all(dir);
            let p = dir.join(format!(
                "capture_raw_{}.wav",
                chrono::Local::now().format("%Y%m%d_%H%M%S")
            ));
            if let Err(e) = save_wav_mono_f32(&p, &raw, src_rate) {
                tracing::warn!("nie udało się zapisać raw WAV: {e}");
            }
            Some(p)
        } else {
            None
        };

        let resampled = resample_to_16khz(&raw, src_rate)?;

        let resampled_wav_path = if let Some(dir) = debug_dir {
            let p = dir.join(format!(
                "capture_16khz_{}.wav",
                chrono::Local::now().format("%Y%m%d_%H%M%S")
            ));
            if let Err(e) = save_wav_mono_f32(&p, &resampled, WHISPER_SAMPLE_RATE) {
                tracing::warn!("nie udało się zapisać 16kHz WAV: {e}");
            }
            Some(p)
        } else {
            None
        };

        Ok(CaptureResult {
            pcm_16khz: resampled,
            raw_wav_path,
            resampled_wav_path,
            source_sample_rate: src_rate,
            rms: stats.rms,
            peak: stats.max.abs().max(stats.min.abs()),
        })
    }

    /// Lista nazw urządzeń wejściowych (do UI selectora mikrofonu).
    /// Pierwszy element zawsze: `"(system default)"` — bezpieczne domyślne.
    pub fn list_input_devices() -> Result<Vec<String>> {
        let host = cpal::default_host();
        let default_name = host
            .default_input_device()
            .and_then(|d| d.name().ok());

        let mut out = vec!["(system default)".to_string()];
        let devices = host
            .input_devices()
            .context("nie udało się odczytać urządzeń wejściowych")?;
        for d in devices {
            if let Ok(name) = d.name() {
                let marker = if Some(&name) == default_name.as_ref() {
                    " [default]"
                } else {
                    ""
                };
                out.push(format!("{name}{marker}"));
            }
        }
        Ok(out)
    }
}

pub struct CaptureResult {
    pub pcm_16khz: Vec<f32>,
    pub raw_wav_path: Option<PathBuf>,
    pub resampled_wav_path: Option<PathBuf>,
    pub source_sample_rate: u32,
    pub rms: f32,
    pub peak: f32,
}

struct AudioStats {
    min: f32,
    max: f32,
    rms: f32,
    non_zero_pct: f32,
}

fn audio_stats(data: &[f32]) -> AudioStats {
    if data.is_empty() {
        return AudioStats {
            min: 0.0,
            max: 0.0,
            rms: 0.0,
            non_zero_pct: 0.0,
        };
    }
    let mut min = f32::MAX;
    let mut max = f32::MIN;
    let mut sumsq = 0.0f64;
    let mut nz = 0usize;
    for &s in data {
        if s < min {
            min = s;
        }
        if s > max {
            max = s;
        }
        sumsq += (s as f64) * (s as f64);
        if s.abs() > 1e-5 {
            nz += 1;
        }
    }
    AudioStats {
        min,
        max,
        rms: (sumsq / data.len() as f64).sqrt() as f32,
        non_zero_pct: (nz as f32 / data.len() as f32) * 100.0,
    }
}

fn save_wav_mono_f32(path: &std::path::Path, data: &[f32], sample_rate: u32) -> Result<()> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut w = hound::WavWriter::create(path, spec)
        .with_context(|| format!("WavWriter::create({})", path.display()))?;
    for &s in data {
        w.write_sample(s)?;
    }
    w.finalize()?;
    tracing::info!("debug WAV: {}", path.display());
    Ok(())
}

fn append_downmixed_f32(data: &[f32], channels: u16, buf: &Arc<Mutex<Vec<f32>>>) {
    let mut buf = buf.lock();
    if channels == 1 {
        buf.extend_from_slice(data);
    } else {
        let ch = channels as usize;
        for frame in data.chunks(ch) {
            let sum: f32 = frame.iter().sum();
            buf.push(sum / ch as f32);
        }
    }
}

/// Resampluje mono f32 PCM do 16 kHz.
fn resample_to_16khz(input: &[f32], src_rate: u32) -> Result<Vec<f32>> {
    if src_rate == WHISPER_SAMPLE_RATE {
        return Ok(input.to_vec());
    }

    let ratio = WHISPER_SAMPLE_RATE as f64 / src_rate as f64;
    let params = SincInterpolationParameters {
        sinc_len: 256,
        f_cutoff: 0.95,
        interpolation: SincInterpolationType::Linear,
        oversampling_factor: 256,
        window: WindowFunction::BlackmanHarris2,
    };

    // Chunk size 1024 — typical compromise; resampler will handle remainder via `process_partial`.
    const CHUNK: usize = 1024;
    let mut resampler = SincFixedIn::<f32>::new(ratio, 2.0, params, CHUNK, 1)
        .context("nie udało się zbudować resamplera rubato")?;

    let mut out = Vec::<f32>::with_capacity((input.len() as f64 * ratio) as usize + CHUNK);
    let mut idx = 0;
    let waves_in: Vec<&[f32]> = vec![&[]; 1];

    while idx + CHUNK <= input.len() {
        let slice = &input[idx..idx + CHUNK];
        let mut waves = waves_in.clone();
        waves[0] = slice;
        let processed = resampler
            .process(&waves, None)
            .context("rubato process failed")?;
        out.extend_from_slice(&processed[0]);
        idx += CHUNK;
    }

    // Resztę dobijamy process_partial (lub po prostu paddujemy zerami do CHUNK).
    if idx < input.len() {
        let mut last = vec![0.0f32; CHUNK];
        let remaining = &input[idx..];
        last[..remaining.len()].copy_from_slice(remaining);
        let processed = resampler
            .process(&[&last], None)
            .context("rubato process tail failed")?;
        // Nie wiemy dokładnie ile sampli było „prawdziwych" — wzięcie ratio * remaining.len() jest bezpieczne.
        let valid = ((remaining.len() as f64) * ratio).ceil() as usize;
        out.extend_from_slice(&processed[0][..valid.min(processed[0].len())]);
    }

    tracing::info!(
        "resampled {}→{} Hz: {} → {} sampli",
        src_rate,
        WHISPER_SAMPLE_RATE,
        input.len(),
        out.len()
    );

    Ok(out)
}
