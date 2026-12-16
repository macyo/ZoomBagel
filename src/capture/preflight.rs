use super::audio::{empty_audio_levels, MicCapture};
use super::screen::{CaptureTarget, ScreenCapturer};
use anyhow::{ensure, Context, Result};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub struct Preflight {
    _active: Arc<()>,
    result: Receiver<Result<()>>,
    deadline: Instant,
}

impl Preflight {
    pub fn start(target: CaptureTarget, device: Option<String>) -> Result<Self> {
        let (tx, result) = mpsc::channel();
        let active = Arc::new(());
        let token = Arc::downgrade(&active);
        std::thread::Builder::new()
            .name("zoombagel-preflight".into())
            .spawn(move || {
                // Use the recording backends. Do not write the probe to disk.
                let check = check_screen(target).and_then(|_| {
                    // Skip opening the mic if the user cancelled during capture.
                    ensure!(token.upgrade().is_some(), "Check cancelled");
                    check_mic(device.as_deref()).context(
                        "Check the selected microphone and Windows Settings > Privacy & security > Microphone > Let desktop apps access your microphone",
                    )
                });
                let _ = tx.send(check);
            })?;
        Ok(Self {
            _active: active,
            result,
            deadline: Instant::now() + Duration::from_secs(6),
        })
    }

    pub fn poll(&self) -> Option<Result<()>> {
        match self.result.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Disconnected) => {
                Some(Err(anyhow::anyhow!("Device check interrupted. Try again.")))
            }
            Err(TryRecvError::Empty) if Instant::now() >= self.deadline => Some(Err(
                anyhow::anyhow!("Device check timed out. Refresh sources and try again."),
            )),
            Err(TryRecvError::Empty) => None,
        }
    }
}

fn check_screen(target: CaptureTarget) -> Result<()> {
    let (image, ..) = ScreenCapturer::new(target, 30)?.capture_frame().context(
        "Cannot capture this display or window. Restore it, refresh sources and select it again",
    )?;
    ensure!(
        image.width() >= 2 && image.height() >= 2,
        "The selected source returned an empty frame"
    );
    Ok(())
}

fn check_mic(device: Option<&str>) -> Result<()> {
    let mic = MicCapture::start(device, empty_audio_levels())?;
    let samples = mic
        .rx
        .recv_timeout(Duration::from_secs(2))
        .context("No microphone samples received")?;
    // Quiet rooms are valid. Only require a functioning stream.
    ensure!(
        !samples.is_empty() && !mic.failed(),
        "Microphone stream failed"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_success_allows_countdown() {
        let (tx, result) = mpsc::channel();
        let check = Preflight {
            _active: Arc::new(()),
            result,
            deadline: Instant::now() + Duration::from_secs(5),
        };
        assert!(check.poll().is_none());
        tx.send(Err(anyhow::anyhow!("denied"))).unwrap();
        assert!(check.poll().unwrap().is_err());
        tx.send(Ok(())).unwrap();
        assert!(check.poll().unwrap().is_ok());
        drop(tx);
        assert!(check.poll().unwrap().is_err());
    }

    #[test]
    fn stalled_probe_fails_closed() {
        let (_tx, result) = mpsc::channel();
        let check = Preflight {
            _active: Arc::new(()),
            result,
            deadline: Instant::now(),
        };
        assert!(check.poll().unwrap().is_err());
    }
}
