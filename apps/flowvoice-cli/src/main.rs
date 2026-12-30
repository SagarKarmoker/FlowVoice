//! `flowvoice`: fetch models, transcribe a file, dictate from the microphone.
//!
//! The logic lives in `flowvoice_cli` (a library, tested); this file is the process entry point and the microphone.

use std::io::Write;

use flowvoice_cli::Frames;

fn main() {
    let mut out = std::io::stdout();
    let mut err = std::io::stderr();
    let code = match flowvoice_cli::run(
        std::env::args().skip(1).collect(),
        &mut out,
        &mut err,
        &mut open_mic,
    ) {
        Ok(()) => 0,
        Err(message) => {
            let _ = writeln!(err, "flowvoice: {message}");
            1
        }
    };
    std::process::exit(code);
}

/// The microphone, as the CLI wants it: 16 kHz mono frames.
fn open_mic() -> Result<Box<dyn Frames>, String> {
    let mic = flowvoice_core::audio::Mic::start()?;
    Ok(Box::new(Microphone { mic }))
}

struct Microphone {
    mic: flowvoice_core::audio::Mic,
}

impl Frames for Microphone {
    fn next_frame(&mut self, dst: &mut Vec<f32>) -> Result<usize, String> {
        self.mic.read_frame(dst)
    }
}