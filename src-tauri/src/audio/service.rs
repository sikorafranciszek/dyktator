use anyhow::{anyhow, Result};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Sender};
use std::thread;

use super::capture::{AudioCapture, CaptureResult};

/// Dedicated-thread wrapper na `AudioCapture`. Konieczne bo `cpal::Stream`
/// jest `!Send` na Windows — Stream musi pozostać na tym samym wątku, na którym
/// został utworzony.
///
/// Komunikacja przez mpsc:
///   - main thread → audio thread: `Cmd` (Start/Stop/Shutdown)
///   - audio thread → caller: `Sender<Result<...>>` w każdym Cmd (oneshot via std mpsc)
pub struct RecorderService {
    tx: Sender<Cmd>,
}

enum Cmd {
    Start {
        device: Option<String>,
        reply: Sender<Result<()>>,
    },
    Stop {
        debug_dir: Option<PathBuf>,
        reply: Sender<Result<CaptureResult>>,
    },
    Shutdown,
}

impl RecorderService {
    pub fn spawn() -> Self {
        let (tx, rx) = channel::<Cmd>();

        thread::Builder::new()
            .name("dyktator-audio".into())
            .spawn(move || {
                let mut active: Option<AudioCapture> = None;
                for cmd in rx {
                    match cmd {
                        Cmd::Start { device, reply } => {
                            // Jeśli już nagrywa, najpierw stop (drop) — defensive.
                            if active.is_some() {
                                tracing::warn!(
                                    "Start otrzymany podczas aktywnego nagrywania — restart"
                                );
                                active = None;
                            }
                            let result = AudioCapture::start(device.as_deref()).map(|cap| {
                                active = Some(cap);
                            });
                            let _ = reply.send(result);
                        }
                        Cmd::Stop { debug_dir, reply } => {
                            let result = match active.take() {
                                Some(cap) => cap.stop(debug_dir.as_deref()),
                                None => Err(anyhow!("Stop wywołany ale capture nie był aktywny")),
                            };
                            let _ = reply.send(result);
                        }
                        Cmd::Shutdown => break,
                    }
                }
                tracing::info!("audio thread shutdown");
            })
            .expect("nie udało się uruchomić audio thread");

        Self { tx }
    }

    pub fn start(&self, device: Option<String>) -> Result<()> {
        let (reply_tx, reply_rx) = channel();
        self.tx
            .send(Cmd::Start {
                device,
                reply: reply_tx,
            })
            .map_err(|_| anyhow!("audio thread terminated"))?;
        reply_rx
            .recv()
            .map_err(|_| anyhow!("audio thread did not reply to Start"))?
    }

    pub fn stop(&self, debug_dir: Option<PathBuf>) -> Result<CaptureResult> {
        let (reply_tx, reply_rx) = channel();
        self.tx
            .send(Cmd::Stop {
                debug_dir,
                reply: reply_tx,
            })
            .map_err(|_| anyhow!("audio thread terminated"))?;
        reply_rx
            .recv()
            .map_err(|_| anyhow!("audio thread did not reply to Stop"))?
    }
}

impl Drop for RecorderService {
    fn drop(&mut self) {
        let _ = self.tx.send(Cmd::Shutdown);
    }
}
