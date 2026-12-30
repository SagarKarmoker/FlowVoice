//! Audio in: 16 kHz mono f32, which is what tinyasr takes.
//!
//! Microphone capture goes through `pw-record` (PipeWire), so no ALSA headers are needed to build. WAV reading
//! handles what recorders produce: PCM 16/24/32-bit and float 32/64, mono or multi-channel, any sample rate.

#[cfg(all(target_os = "linux", not(feature = "cpal")))]
mod mic_pw;

#[cfg(all(target_os = "linux", not(feature = "cpal")))]
pub use mic_pw::Mic;

#[cfg(any(target_os = "macos", target_os = "windows", all(target_os = "linux", feature = "cpal")))]
mod mic_cpal;

#[cfg(any(target_os = "macos", target_os = "windows", all(target_os = "linux", feature = "cpal")))]
pub use mic_cpal::Mic;

pub const SAMPLE_RATE: u32 = 16_000;

/// Samples in one 20 ms frame: the granularity tinyasr streams at.
pub const FRAME: usize = (SAMPLE_RATE as usize) / 50;

/// Decode a WAV file into 16 kHz mono f32.
pub fn read_wav(path: impl AsRef<std::path::Path>) -> Result<Vec<f32>, String> {
    let path = path.as_ref();
    let bytes = std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    parse_wav(&bytes).map_err(|e| format!("{}: {e}", path.display()))
}

fn parse_wav(b: &[u8]) -> Result<Vec<f32>, String> {
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return Err("not a RIFF/WAVE file".into());
    }
    let mut pos = 12;
    let mut fmt: Option<Fmt> = None;
    let mut data: Option<&[u8]> = None;
    while pos + 8 <= b.len() {
        let id = &b[pos..pos + 4];
        let len = u32::from_le_bytes([b[pos + 4], b[pos + 5], b[pos + 6], b[pos + 7]]) as usize;
        let body = b.get(pos + 8..pos + 8 + len).unwrap_or(&[]);
        match id {
            b"fmt " => fmt = Some(Fmt::parse(body)?),
            b"data" => data = Some(body),
            _ => {}
        }
        pos += 8 + len + (len & 1);
    }
    let fmt = fmt.ok_or("no fmt chunk")?;
    let data = data.ok_or("no data chunk")?;
    let samples = fmt.decode(data);
    Ok(match fmt.rate {
        SAMPLE_RATE => samples,
        _ => resample(&samples, fmt.rate, SAMPLE_RATE),
    })
}

struct Fmt {
    channels: usize,
    rate: u32,
    bits: u16,
    float: bool,
}

impl Fmt {
    fn parse(b: &[u8]) -> Result<Fmt, String> {
        if b.len() < 16 {
            return Err("short fmt chunk".into());
        }
        let tag = u16::from_le_bytes([b[0], b[1]]);
        // WAVE_FORMAT_EXTENSIBLE carries the real format in the sub-format GUID.
        let tag = if tag == 0xFFFE && b.len() >= 26 {
            u16::from_le_bytes([b[24], b[25]])
        } else {
            tag
        };
        Ok(Fmt {
            channels: u16::from_le_bytes([b[2], b[3]]).max(1) as usize,
            rate: u32::from_le_bytes([b[4], b[5], b[6], b[7]]).max(1),
            bits: u16::from_le_bytes([b[14], b[15]]),
            float: tag == 3,
        })
    }

    /// Interleaved samples -> mono f32 in [-1, 1].
    fn decode(&self, data: &[u8]) -> Vec<f32> {
        // `bits` and `channels` are both clamped to at least 1 by Fmt::parse, so a frame is never empty.
        let width = (self.bits / 8).max(1) as usize;
        let frame = width * self.channels;
        let mut out = Vec::with_capacity(data.len() / frame);
        for chunk in data.chunks_exact(frame) {
            let mut sum = 0.0f32;
            for c in 0..self.channels {
                let s = &chunk[c * width..][..width];
                sum += match (self.float, width) {
                    (true, 4) => f32::from_le_bytes([s[0], s[1], s[2], s[3]]),
                    (true, 8) => f64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]) as f32,
                    (false, 1) => (s[0] as f32 - 128.0) / 128.0,
                    (false, 2) => i16::from_le_bytes([s[0], s[1]]) as f32 / 32768.0,
                    (false, 3) => {
                        // 24-bit PCM: three bytes, little endian, sign-extended from bit 23.
                        let raw = s[0] as i32 | (s[1] as i32) << 8 | (s[2] as i32) << 16;
                        (raw << 8 >> 8) as f32 / 8_388_608.0
                    }
                    (false, 4) => i32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f32 / 2_147_483_648.0,
                    _ => 0.0,
                };
            }
            out.push(sum / self.channels as f32);
        }
        out
    }
}

/// Linear-interpolation resample, enough for speech and dependency-free.
pub fn resample(x: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || x.is_empty() {
        return x.to_vec();
    }
    let ratio = from as f64 / to as f64;
    let n = ((x.len() as f64) / ratio).floor() as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f64 * ratio;
        let j = t.floor() as usize;
        let f = (t - j as f64) as f32;
        let a = x[j.min(x.len() - 1)];
        let b = x[(j + 1).min(x.len() - 1)];
        out.push(a + (b - a) * f);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a WAV in memory: PCM 16-bit, little endian.
    fn wav(samples: &[i16], channels: u16, rate: u32) -> Vec<u8> {
        let data_len = samples.len() * 2;
        let mut out = Vec::new();
        out.extend(b"RIFF");
        out.extend(&(36 + data_len as u32).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend(&16u32.to_le_bytes()); // fmt chunk size
        out.extend(&1u16.to_le_bytes()); // PCM
        out.extend(&channels.to_le_bytes());
        out.extend(&rate.to_le_bytes());
        out.extend(&(rate * channels as u32 * 2).to_le_bytes()); // byte rate
        out.extend(&(channels * 2).to_le_bytes()); // block align
        out.extend(&16u16.to_le_bytes()); // bits
        out.extend(b"data");
        out.extend(&(data_len as u32).to_le_bytes());
        for sample in samples {
            out.extend(&sample.to_le_bytes());
        }
        out
    }

    #[test]
    fn parses_mono_16k() {
        let bytes = wav(&[0, 16384, -32768], 1, SAMPLE_RATE);
        let pcm = parse_wav(&bytes).unwrap();
        assert_eq!(pcm.len(), 3);
        assert_eq!(pcm[0], 0.0);
        assert!((pcm[1] - 0.5).abs() < 1e-4);
        assert!((pcm[2] + 1.0).abs() < 1e-6);
    }

    #[test]
    fn mixes_stereo_down() {
        let bytes = wav(&[1000, 3000, -2000, 2000], 2, SAMPLE_RATE);
        let pcm = parse_wav(&bytes).unwrap();
        assert_eq!(pcm.len(), 2);
        assert!((pcm[0] - 2000.0 / 32768.0).abs() < 1e-5);
        assert_eq!(pcm[1], 0.0);
    }

    #[test]
    fn resamples_to_16k() {
        let bytes = wav(&vec![0; 8000], 1, 8000);
        let pcm = parse_wav(&bytes).unwrap();
        assert_eq!(pcm.len(), 16000);
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_wav(b"not a wav file at all").is_err());
        assert!(parse_wav(b"RIFF").is_err());
    }

    /// A WAV with an arbitrary format tag, sample width and payload.
    fn wav_custom(tag: u16, channels: u16, rate: u32, bits: u16, data: &[u8], extensible: bool) -> Vec<u8> {
        let mut fmt = Vec::new();
        fmt.extend(&(if extensible { 0xFFFEu16 } else { tag }).to_le_bytes());
        fmt.extend(&channels.to_le_bytes());
        fmt.extend(&rate.to_le_bytes());
        fmt.extend(&(rate * channels as u32 * (bits as u32 / 8)).to_le_bytes());
        fmt.extend(&(channels * bits / 8).to_le_bytes());
        fmt.extend(&bits.to_le_bytes());
        if extensible {
            fmt.extend(&22u16.to_le_bytes()); // cbSize
            fmt.extend(&bits.to_le_bytes()); // valid bits
            fmt.extend(&0u32.to_le_bytes()); // channel mask
            fmt.extend(&tag.to_le_bytes()); // real format in the sub-format GUID
            fmt.extend(&[0u8; 14]);
        }
        let mut out = Vec::new();
        out.extend(b"RIFF");
        out.extend(&(36 + data.len() as u32).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend(&(fmt.len() as u32).to_le_bytes());
        out.extend(&fmt);
        out.extend(b"data");
        out.extend(&(data.len() as u32).to_le_bytes());
        out.extend(data);
        out
    }

    #[test]
    fn skips_unknown_chunks() {
        let mut bytes = wav(&[1000], 1, SAMPLE_RATE);
        // Insert a LIST chunk between fmt and data, the way recorders write metadata.
        let at = bytes.windows(4).position(|w| w == b"data").unwrap();
        let mut extra = Vec::new();
        extra.extend(b"LIST");
        extra.extend(&4u32.to_le_bytes());
        extra.extend(b"INFO");
        bytes.splice(at..at, extra);
        let pcm = parse_wav(&bytes).unwrap();
        assert_eq!(pcm.len(), 1);
    }

    #[test]
    fn parses_float32() {
        let samples: [f32; 3] = [0.0, 0.25, -0.5];
        let data: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        let pcm = parse_wav(&wav_custom(3, 1, SAMPLE_RATE, 32, &data, false)).unwrap();
        assert_eq!(pcm, samples.to_vec());
    }

    #[test]
    fn parses_float64() {
        let samples: [f64; 2] = [0.5, -0.25];
        let data: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        let pcm = parse_wav(&wav_custom(3, 1, SAMPLE_RATE, 64, &data, false)).unwrap();
        assert_eq!(pcm.len(), 2);
        assert!((pcm[0] - 0.5).abs() < 1e-7 && (pcm[1] + 0.25).abs() < 1e-7);
    }

    #[test]
    fn parses_24_bit() {
        // 0x800000 = -8388608 -> -1.0, 0x400000 = 4194304 -> 0.5
        let data = [0x00, 0x00, 0x80, 0x00, 0x00, 0x40];
        let pcm = parse_wav(&wav_custom(1, 1, SAMPLE_RATE, 24, &data, false)).unwrap();
        assert!((pcm[0] + 1.0).abs() < 1e-6);
        assert!((pcm[1] - 0.5).abs() < 1e-6);
    }

    #[test]
    fn parses_8_bit() {
        let pcm = parse_wav(&wav_custom(1, 1, SAMPLE_RATE, 8, &[128, 255, 0], false)).unwrap();
        assert_eq!(pcm[0], 0.0);
        assert!((pcm[1] - (127.0 / 128.0)).abs() < 1e-6);
        assert_eq!(pcm[2], -1.0);
    }

    #[test]
    fn parses_32_bit_pcm() {
        let data = 0x4000_0000i32.to_le_bytes().to_vec();
        let pcm = parse_wav(&wav_custom(1, 1, SAMPLE_RATE, 32, &data, false)).unwrap();
        assert!((pcm[0] - 0.5).abs() < 1e-6);
    }

    #[test]
    fn unsupported_width_reads_as_silence() {
        // 64-bit integer PCM is not a thing in practice: no crash, just zeros.
        let pcm = parse_wav(&wav_custom(1, 1, SAMPLE_RATE, 64, &[0u8; 16], false)).unwrap();
        assert_eq!(pcm, vec![0.0, 0.0]);
    }

    #[test]
    fn parses_format_extensible() {
        let pcm = parse_wav(&wav_custom(1, 1, SAMPLE_RATE, 16, &[0x00, 0x40], true)).unwrap();
        assert!((pcm[0] - 0.5).abs() < 1e-4);
    }

    #[test]
    fn rejects_missing_chunks() {
        // RIFF/WAVE, no chunks at all
        let mut empty = Vec::new();
        empty.extend(b"RIFF");
        empty.extend(&0u32.to_le_bytes());
        empty.extend(b"WAVE");
        assert_eq!(parse_wav(&empty).unwrap_err(), "no fmt chunk");

        // fmt but no data
        let mut no_data = Vec::new();
        no_data.extend(b"RIFF");
        no_data.extend(&0u32.to_le_bytes());
        no_data.extend(b"WAVEfmt ");
        no_data.extend(&16u32.to_le_bytes());
        no_data.extend(&[0u8; 16]);
        assert_eq!(parse_wav(&no_data).unwrap_err(), "no data chunk");
    }

    #[test]
    fn rejects_short_fmt() {
        let mut bytes = Vec::new();
        bytes.extend(b"RIFF");
        bytes.extend(&0u32.to_le_bytes());
        bytes.extend(b"WAVEfmt ");
        bytes.extend(&4u32.to_le_bytes());
        bytes.extend(&[0u8; 4]);
        assert_eq!(parse_wav(&bytes).unwrap_err(), "short fmt chunk");
    }

    #[test]
    fn read_wav_reads_a_file_and_reports_the_path() {
        let path = std::env::temp_dir().join(format!("flowvoice-wav-{}.wav", std::process::id()));
        std::fs::write(&path, wav(&[1000, -1000], 1, SAMPLE_RATE)).unwrap();
        let pcm = read_wav(&path).unwrap();
        assert_eq!(pcm.len(), 2);

        std::fs::write(&path, b"garbage").unwrap();
        let error = read_wav(&path).unwrap_err();
        assert!(error.starts_with(&path.display().to_string()), "{error}");

        std::fs::remove_file(&path).unwrap();
        let error = read_wav(&path).unwrap_err();
        assert!(error.starts_with("cannot read"), "{error}");
    }

    #[test]
    fn resample_keeps_length_proportional() {
        let input: Vec<f32> = (0..4800).map(|i| (i as f32 / 4800.0) * 2.0 - 1.0).collect();
        let out = resample(&input, 48_000, 16_000);
        assert_eq!(out.len(), 1600);
        assert!(resample(&input, 16_000, 16_000).len() == input.len());
    }
}
