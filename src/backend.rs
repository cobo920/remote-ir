use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use crate::error::{Error, Result};
use crate::render::{TimingSignal, TransmissionPlan};

pub trait TransmissionBackend {
    fn transmit(&self, plan: &TransmissionPlan) -> Result<Vec<BackendOutput>>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendOutput {
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct BtoIrCliBackend {
    pub program: PathBuf,
    pub device: Option<PathBuf>,
    pub repeat: u16,
    pub dry_run: bool,
    pub verbose: u8,
}

impl Default for BtoIrCliBackend {
    fn default() -> Self {
        Self {
            program: PathBuf::from("bto-ir"),
            device: None,
            repeat: 1,
            dry_run: false,
            verbose: 0,
        }
    }
}

impl TransmissionBackend for BtoIrCliBackend {
    fn transmit(&self, plan: &TransmissionPlan) -> Result<Vec<BackendOutput>> {
        if self.repeat == 0 || self.repeat > 100 {
            return Err(Error::InvalidBackend(
                "repeatは1〜100の範囲にしてください".into(),
            ));
        }
        if plan.emissions.is_empty() {
            return Err(Error::InvalidBackend(
                "TransmissionPlanにemissionがありません".into(),
            ));
        }
        if self.device.as_ref().is_some_and(|path| !path.is_absolute()) {
            return Err(Error::InvalidBackend(
                "bto-ir deviceは絶対pathで指定してください".into(),
            ));
        }

        if plan.emissions.len() == 1 && plan.emissions[0].delay_after_us == 0 {
            return self
                .transmit_signal(&plan.emissions[0].signal, self.repeat)
                .map(|output| vec![output]);
        }

        let mut outputs = Vec::with_capacity(plan.emissions.len() * usize::from(self.repeat));
        for repetition in 0..self.repeat {
            for (index, emission) in plan.emissions.iter().enumerate() {
                outputs.push(self.transmit_signal(&emission.signal, 1)?);
                let has_next = index + 1 < plan.emissions.len() || repetition + 1 < self.repeat;
                if !self.dry_run && has_next && emission.delay_after_us > 0 {
                    thread::sleep(Duration::from_micros(u64::from(emission.delay_after_us)));
                }
            }
        }
        Ok(outputs)
    }
}

impl BtoIrCliBackend {
    fn transmit_signal(&self, signal: &TimingSignal, repeat: u16) -> Result<BackendOutput> {
        let document = serde_json::to_vec(&signal.to_document())?;
        let mut command = Command::new(&self.program);
        if let Some(device) = &self.device {
            command.arg("--device").arg(device);
        }
        for _ in 0..self.verbose {
            command.arg("--verbose");
        }
        command.args(["send", "timings", "--repeat", &repeat.to_string()]);
        if self.dry_run {
            command.arg("--dry-run");
        }
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let mut child = command.spawn().map_err(|source| Error::BackendSpawn {
            program: self.program.clone(),
            source,
        })?;
        let write_result = child
            .stdin
            .as_mut()
            .expect("stdin was configured as piped")
            .write_all(&document);
        if let Err(source) = write_result {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Error::BackendStdin {
                program: self.program.clone(),
                source,
            });
        }
        drop(child.stdin.take());
        let output = child
            .wait_with_output()
            .map_err(|source| Error::BackendWait {
                program: self.program.clone(),
                source,
            })?;
        if !output.status.success() {
            let diagnostic = if output.stderr.is_empty() {
                String::from_utf8_lossy(&output.stdout).trim().to_owned()
            } else {
                String::from_utf8_lossy(&output.stderr).trim().to_owned()
            };
            return Err(Error::BackendFailed {
                program: self.program.clone(),
                status: output
                    .status
                    .code()
                    .map_or_else(|| "signalで終了".into(), |code| format!("終了コード{code}")),
                diagnostic: if diagnostic.is_empty() {
                    "診断出力なし".into()
                } else {
                    diagnostic
                },
            });
        }
        Ok(BackendOutput {
            stdout: output.stdout,
            stderr: output.stderr,
        })
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::render::{Emission, TimingPulse};

    fn fixture_program(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name)
    }

    fn plan() -> TransmissionPlan {
        TransmissionPlan {
            emissions: vec![Emission {
                signal: TimingSignal {
                    frequency_hz: 36_700,
                    pulses: vec![TimingPulse {
                        mark_us: 1_010,
                        space_us: 520,
                    }],
                },
                delay_after_us: 0,
            }],
        }
    }

    #[test]
    fn sends_json_on_stdin_without_a_shell() {
        let program = fixture_program("fake-bto-ir-success.sh");
        let backend = BtoIrCliBackend {
            program: program.clone(),
            device: Some("/dev/example-ir".into()),
            repeat: 3,
            dry_run: true,
            verbose: 2,
        };
        let outputs = backend.transmit(&plan()).unwrap();
        assert_eq!(outputs.len(), 1);
        assert_eq!(
            String::from_utf8_lossy(&outputs[0].stdout),
            "args:--device /dev/example-ir --verbose --verbose send timings --repeat 3 --dry-run\n"
        );
    }

    #[test]
    fn rejects_relative_hidraw_path_before_spawning_backend() {
        let backend = BtoIrCliBackend {
            program: PathBuf::from("must-not-run"),
            device: Some("hidraw3".into()),
            dry_run: true,
            ..Default::default()
        };
        let error = backend.transmit(&plan()).unwrap_err();
        assert!(error.to_string().contains("絶対path"));
    }

    #[test]
    fn reports_backend_stderr_and_exit_code() {
        let program = fixture_program("fake-bto-ir-failure.sh");
        let backend = BtoIrCliBackend {
            program: program.clone(),
            dry_run: true,
            ..Default::default()
        };
        let error = backend.transmit(&plan()).unwrap_err();
        assert!(error.to_string().contains("終了コード7"));
        assert!(error.to_string().contains("rejected"));
    }
}
