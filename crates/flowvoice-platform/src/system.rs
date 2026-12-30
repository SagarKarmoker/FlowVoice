//! The real machine: clipboard via `arboard`, programs via `std::process`.
//!
//! Every line here is an effect on the OS, so it is excluded from the coverage gate (see `docs/testing.md`); the
//! decisions that use it live in the parent module and are fully tested there.

use crate::Command;

/// Runs things for real.
pub struct System;

impl crate::Effects for System {
    fn found(&self, program: &str) -> bool {
        which(program).is_some()
    }

    fn clipboard_write(&self, text: &str) -> Result<(), String> {
        let mut board = arboard::Clipboard::new().map_err(|e| format!("clipboard unavailable: {e}"))?;
        board.set_text(text.to_string()).map_err(|e| format!("clipboard write failed: {e}"))
    }

    fn clipboard_read(&self) -> Option<String> {
        arboard::Clipboard::new().ok()?.get_text().ok()
    }

    fn run(&self, command: &Command) -> Result<(), String> {
        run(command.program, &command.args)
    }

    fn output(&self, command: &Command) -> Option<String> {
        let out = std::process::Command::new(command.program).args(&command.args).output().ok()?;
        if !out.status.success() {
            return None;
        }
        Some(String::from_utf8_lossy(&out.stdout).to_string())
    }

    fn sleep(&self, millis: u64) {
        std::thread::sleep(std::time::Duration::from_millis(millis));
    }
}

/// `which`, without a dependency: look through `PATH` (plus the usual Windows extensions).
fn which(program: &str) -> Option<String> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join(program);
        if candidate.is_file() {
            return Some(program.to_string());
        }
        #[cfg(windows)]
        for ext in ["exe", "cmd", "bat"] {
            if dir.join(format!("{program}.{ext}")).is_file() {
                return Some(program.to_string());
            }
        }
    }
    None
}

fn run(program: &str, args: &[String]) -> Result<(), String> {
    let status = std::process::Command::new(program)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map_err(|e| format!("cannot run {program}: {e}"))?;
    if status.success() { Ok(()) } else { Err(format!("{program} exited with {:?}", status.code())) }
}