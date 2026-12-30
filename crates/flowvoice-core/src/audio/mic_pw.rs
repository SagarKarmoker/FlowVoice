//! Microphone via PipeWire's `pw-record`: every modern Linux desktop has it, and it needs no dev headers.

use std::io::Read;
use std::process::{Child, Command, Stdio};

use super::FRAME;

/// Live microphone capture, f32 mono at 16 kHz.
pub struct Mic {
    child: Child,
    out: Box<dyn Read>,
}

impl Mic {
    /// Record from the default PipeWire source.
    pub fn start() -> Result<Mic, String> {
        let mut child = Command::new("pw-record")
            .args(["--rate", "16000", "--channels", "1", "--format", "f32", "-"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| format!("cannot start pw-record (install pipewire): {e}"))?;
        let out = child.stdout.take().ok_or("pw-record: no stdout")?;
        Ok(Mic { child, out: Box::new(out) })
    }

    /// Blocks until the next 20 ms frame is read. Returns the number of samples (0 at end of stream).
    pub fn read_frame(&mut self, dst: &mut Vec<f32>) -> Result<usize, String> {
        let mut buf = [0u8; FRAME * 4];
        let mut filled = 0;
        while filled < buf.len() {
            match self.out.read(&mut buf[filled..]) {
                Ok(0) => return Ok(0),
                Ok(n) => filled += n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(format!("recording stopped: {e}")),
            }
        }
        dst.extend(buf.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])));
        Ok(FRAME)
    }
}

impl Drop for Mic {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}