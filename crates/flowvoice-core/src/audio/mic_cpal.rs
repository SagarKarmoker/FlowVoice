//! Microphone via CPAL: macOS and Windows, and Linux when built with `--features cpal`.
//!
//! CPAL gives the device's own sample rate and channel count; this module downmixes to mono and resamples to 16 kHz
//! in 20 ms blocks, so the rest of FlowVoice only ever sees 16 kHz mono f32.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use super::{FRAME, SAMPLE_RATE};

struct Shared {
    queue: Mutex<VecDeque<f32>>,
    ready: Condvar,
    rate: u32,
}

impl Shared {
    fn push(&self, samples: impl Iterator<Item = f32>) {
        let mut queue = self.queue.lock().unwrap();
        queue.extend(samples);
        self.ready.notify_all();
    }

    fn drain(&self, n: usize) -> Vec<f32> {
        let mut queue = self.queue.lock().unwrap();
        while queue.len() < n {
            queue = self.ready.wait(queue).unwrap();
        }
        queue.drain(..n).collect()
    }
}

/// Live microphone capture, f32 mono at 16 kHz.
pub struct Mic {
    // Held to keep the stream alive; dropping it stops the capture.
    _stream: cpal::Stream,
    shared: Arc<Shared>,
    /// Samples the device gives us per 20 ms output frame (`device_rate / 50`).
    per_frame: usize,
    /// Last sample of the previous block, for a continuous resample.
    carry: f32,
}

impl Mic {
    pub fn start() -> Result<Mic, String> {
        let host = cpal::default_host();
        let device = host.default_input_device().ok_or("no microphone found")?;
        let supported = device.default_input_config().map_err(|e| format!("no input format: {e}"))?;
        let rate = supported.sample_rate().0;
        let channels = supported.channels() as usize;
        let shared = Arc::new(Shared { queue: Mutex::new(VecDeque::new()), ready: Condvar::new(), rate });

        let config: cpal::StreamConfig = supported.clone().into();
        let err_fn = |e| eprintln!("flowvoice: audio stream error: {e}");

        let stream = match supported.sample_format() {
            cpal::SampleFormat::F32 => build::<f32>(&device, &config, channels, shared.clone(), err_fn),
            cpal::SampleFormat::I16 => build::<i16>(&device, &config, channels, shared.clone(), err_fn),
            cpal::SampleFormat::U16 => build::<u16>(&device, &config, channels, shared.clone(), err_fn),
            other => Err(format!("unsupported microphone sample format: {other:?}")),
        }?;
        stream.play().map_err(|e| format!("cannot start capture: {e}"))?;

        Ok(Mic { _stream: stream, shared, per_frame: ((rate as f64) / 50.0).round().max(1.0) as usize, carry: 0.0 })
    }

    /// Blocks until the next 20 ms frame is ready. Returns the number of samples (0 at end of stream).
    pub fn read_frame(&mut self, dst: &mut Vec<f32>) -> Result<usize, String> {
        // One extra input sample: the interpolation needs the neighbour on both sides of the block.
        let input = self.shared.drain(self.per_frame + 1);
        let left = self.carry;
        let ratio = input.len() as f32 / FRAME as f32;
        for i in 0..FRAME {
            let at = i as f32 * ratio;
            let j = at.floor() as usize;
            let f = at - j as f32;
            let a = if j == 0 { left } else { input[j.min(input.len() - 1)] };
            let b = input[(j + 1).min(input.len() - 1)];
            dst.push(a + (b - a) * f);
        }
        self.carry = *input.last().unwrap_or(&0.0);
        Ok(FRAME)
    }
}

impl Drop for Mic {
    fn drop(&mut self) {
        let _ = &self.shared.rate; // keep the field used
    }
}

fn build<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    channels: usize,
    shared: Arc<Shared>,
    err_fn: fn(cpal::StreamError),
) -> Result<cpal::Stream, String>
where
    T: cpal::Sample + cpal::SizedSample + cpal::FromSample<f32>,
{
    device
        .build_input_stream(
            config,
            move |data: &[T], _| {
                let mono: Vec<f32> = data
                    .chunks(channels)
                    .map(|frame| {
                        let sum: f32 = frame.iter().map(|s| f32::from_sample(*s)).sum();
                        sum / channels as f32
                    })
                    .collect();
                shared.push(mono.into_iter());
            },
            err_fn,
            None,
        )
        .map_err(|e| format!("cannot open microphone: {e}"))
}

const _: () = assert!(SAMPLE_RATE == 16_000);