// Decodes audio files with symphonia (pure Rust) and does some simple processing on the PCM.
// symphonia needs `std`, so like the other examples this is built for wasm32-unknown-unknown
// and lowered to the WebAssembly MVP, see build.sh.
//
// `decode` is a demo of running a std crate in a mini program: on iOS, WXWebAssembly has no
// JIT and decoding here is much slower than WeChat's native decodeAudioData. Real apps should
// decode natively and use only the PCM processing functions below.
//
// Samples are interleaved f32 in [-1, 1] everywhere, e.g. L R L R for stereo.
use std::io::Cursor;

use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};
use symphonia::core::meta::MetadataOptions;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct DecodedAudio {
    codec: String,
    sample_rate: u32,
    channels: u32,
    samples: Vec<f32>,
}

#[wasm_bindgen]
impl DecodedAudio {
    /// Short codec name, e.g. `mp3`, `aac`, `flac`.
    #[wasm_bindgen(getter)]
    pub fn codec(&self) -> String {
        self.codec.clone()
    }

    #[wasm_bindgen(getter, js_name = sampleRate)]
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    #[wasm_bindgen(getter)]
    pub fn channels(&self) -> u32 {
        self.channels
    }

    /// Number of decoded frames (samples per channel).
    #[wasm_bindgen(getter)]
    pub fn frames(&self) -> u32 {
        (self.samples.len() / self.channels.max(1) as usize) as u32
    }

    /// Interleaved samples as a Float32Array (a copy).
    pub fn samples(&self) -> Vec<f32> {
        self.samples.clone()
    }
}

/// Decodes the first audio track of a file. `extension` (`mp3`, `m4a`, ...) is only a hint for
/// probing and may be empty. Decoding stops after `max_seconds` (0 for no limit), which keeps
/// memory bounded: a minute of 44.1kHz stereo is already about 21MB of f32.
#[wasm_bindgen]
pub fn decode(bytes: Vec<u8>, extension: &str, max_seconds: f64) -> Result<DecodedAudio, JsError> {
    let mss = MediaSourceStream::new(
        Box::new(Cursor::new(bytes)),
        MediaSourceStreamOptions::default(),
    );
    let mut hint = Hint::new();
    if !extension.is_empty() {
        hint.with_extension(extension);
    }
    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            mss,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|e| JsError::new(&format!("unsupported or broken file: {e}")))?;

    let track = format
        .default_track(TrackType::Audio)
        .ok_or_else(|| JsError::new("no audio track"))?;
    let track_id = track.id;
    let params = track
        .codec_params
        .as_ref()
        .and_then(|p| p.audio())
        .ok_or_else(|| JsError::new("no audio codec parameters"))?
        .clone();
    let codecs = symphonia::default::get_codecs();
    let codec = codecs
        .get_audio_decoder(params.codec)
        .map_or("unknown", |d| d.codec.info.short_name)
        .to_string();
    let mut decoder = codecs
        .make_audio_decoder(&params, &AudioDecoderOptions::default())
        .map_err(|e| JsError::new(&format!("no decoder: {e}")))?;

    let mut samples = Vec::new();
    let mut packet_samples = Vec::new();
    let (mut sample_rate, mut channels) = (params.sample_rate.unwrap_or(0), 0u32);
    loop {
        let packet = match format.next_packet() {
            Ok(Some(packet)) => packet,
            Ok(None) | Err(SymphoniaError::ResetRequired) => break,
            Err(SymphoniaError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                break
            }
            Err(e) => return Err(JsError::new(&format!("demux failed: {e}"))),
        };
        if packet.track_id != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(decoded) => decoded,
            // A corrupt packet only loses that packet; keep going like symphonia-play does.
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(e) => return Err(JsError::new(&format!("decode failed: {e}"))),
        };
        sample_rate = decoded.spec().rate();
        channels = decoded.spec().channels().count() as u32;
        decoded.copy_to_vec_interleaved(&mut packet_samples);
        samples.extend_from_slice(&packet_samples);

        if max_seconds > 0.0
            && samples.len() as f64 >= max_seconds * sample_rate as f64 * channels as f64
        {
            samples.truncate((max_seconds * sample_rate as f64) as usize * channels as usize);
            break;
        }
    }
    if channels == 0 {
        return Err(JsError::new("no audio could be decoded"));
    }
    Ok(DecodedAudio {
        codec,
        sample_rate,
        channels,
        samples,
    })
}

/// The loudest sample (absolute value, over all channels) in each of `buckets` equal slices,
/// for drawing a waveform.
#[wasm_bindgen]
pub fn peaks(samples: &[f32], channels: u32, buckets: u32) -> Result<Vec<f32>, JsError> {
    let channels = check_layout(samples, channels)?;
    let frames = samples.len() / channels;
    let buckets = buckets as usize;
    let mut out = vec![0.0; buckets];
    if frames == 0 {
        return Ok(out);
    }
    for (i, peak) in out.iter_mut().enumerate() {
        let start = i * frames / buckets;
        let end = ((i + 1) * frames / buckets).max(start + 1).min(frames);
        *peak = samples[start * channels..end * channels]
            .iter()
            .fold(0.0f32, |m, s| m.max(s.abs()));
    }
    Ok(out)
}

/// Scales the samples so the loudest one reaches `target_peak` (e.g. 0.89 for -1 dBFS).
/// Silence is returned unchanged.
#[wasm_bindgen]
pub fn normalize(samples: &[f32], target_peak: f32) -> Vec<f32> {
    let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    if peak == 0.0 {
        return samples.to_vec();
    }
    let gain = target_peak / peak;
    samples.iter().map(|s| s * gain).collect()
}

/// Averages all channels into one.
#[wasm_bindgen(js_name = toMono)]
pub fn to_mono(samples: &[f32], channels: u32) -> Result<Vec<f32>, JsError> {
    let channels = check_layout(samples, channels)?;
    Ok(samples
        .chunks_exact(channels)
        .map(|frame| frame.iter().sum::<f32>() / channels as f32)
        .collect())
}

/// Linear fade-in over the first `fade_in` seconds and fade-out over the last `fade_out`.
#[wasm_bindgen]
pub fn fade(
    samples: &[f32],
    channels: u32,
    sample_rate: u32,
    fade_in: f32,
    fade_out: f32,
) -> Result<Vec<f32>, JsError> {
    let channels = check_layout(samples, channels)?;
    let frames = samples.len() / channels;
    let fade_in = ((fade_in.max(0.0) * sample_rate as f32) as usize).min(frames);
    let fade_out = ((fade_out.max(0.0) * sample_rate as f32) as usize).min(frames);
    let mut out = samples.to_vec();
    for (i, frame) in out.chunks_exact_mut(channels).enumerate() {
        let mut gain = 1.0f32;
        if i < fade_in {
            gain *= i as f32 / fade_in as f32;
        }
        let from_end = frames - 1 - i;
        if from_end < fade_out {
            gain *= from_end as f32 / fade_out as f32;
        }
        for s in frame {
            *s *= gain;
        }
    }
    Ok(out)
}

/// Encodes the samples as a 16-bit PCM WAV file, which `InnerAudioContext` can play.
#[wasm_bindgen(js_name = encodeWav)]
pub fn encode_wav(samples: &[f32], channels: u32, sample_rate: u32) -> Result<Vec<u8>, JsError> {
    let channels = check_layout(samples, channels)?;
    let data_len = samples.len() * 2;
    let data_len_u32 =
        u32::try_from(data_len).map_err(|_| JsError::new("too long for a WAV file"))?;
    let block_align = channels as u16 * 2;
    let mut out = Vec::with_capacity(44 + data_len);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len_u32).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&(channels as u16).to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * block_align as u32).to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len_u32.to_le_bytes());
    for s in samples {
        out.extend_from_slice(
            &((s.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16).to_le_bytes(),
        );
    }
    Ok(out)
}

fn check_layout(samples: &[f32], channels: u32) -> Result<usize, JsError> {
    let channels = channels as usize;
    if channels == 0 || !samples.len().is_multiple_of(channels) {
        return Err(JsError::new(
            "samples length must be a multiple of channels",
        ));
    }
    Ok(channels)
}

#[cfg(test)]
mod tests {
    use super::*;

    // JsError can only be built on wasm, so the tests stick to valid input.

    #[test]
    fn peaks_take_the_loudest_sample_per_bucket() {
        let samples = [0.1, -0.5, 0.2, 0.3, -0.9, 0.0, 0.4, 0.1];
        assert_eq!(peaks(&samples, 2, 2).unwrap(), [0.5, 0.9]);
        assert_eq!(peaks(&samples, 2, 4).unwrap(), [0.5, 0.3, 0.9, 0.4]);
        // More buckets than frames still yields one value per bucket.
        assert_eq!(peaks(&samples[..2], 2, 3).unwrap().len(), 3);
        assert_eq!(peaks(&[], 1, 2).unwrap(), [0.0, 0.0]);
    }

    #[test]
    fn normalize_scales_to_the_target_peak() {
        assert_eq!(normalize(&[0.25, -0.5], 1.0), [0.5, -1.0]);
        assert_eq!(normalize(&[0.0, 0.0], 1.0), [0.0, 0.0]);
    }

    #[test]
    fn to_mono_averages_channels() {
        assert_eq!(to_mono(&[1.0, 0.0, 0.5, 0.5], 2).unwrap(), [0.5, 0.5]);
    }

    #[test]
    fn fade_ramps_both_ends() {
        let out = fade(&[1.0; 10], 1, 10, 0.5, 0.5).unwrap();
        assert_eq!(out, [0.0, 0.2, 0.4, 0.6, 0.8, 0.8, 0.6, 0.4, 0.2, 0.0]);
        // Gains apply to every channel of a frame.
        let out = fade(&[1.0, 1.0, 1.0, 1.0], 2, 2, 0.5, 0.0).unwrap();
        assert_eq!(out, [0.0, 0.0, 1.0, 1.0]);
    }

    #[test]
    fn wav_header_and_samples() {
        let wav = encode_wav(&[0.0, 1.0, -1.0, 0.5], 2, 8000).unwrap();
        assert_eq!(&wav[..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(wav[4..8].try_into().unwrap()), 36 + 8);
        assert_eq!(u16::from_le_bytes(wav[22..24].try_into().unwrap()), 2);
        assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 8000);
        assert_eq!(
            u32::from_le_bytes(wav[28..32].try_into().unwrap()),
            8000 * 4
        );
        let pcm: Vec<i16> = wav[44..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&b| i16::from_le_bytes(b))
            .collect();
        assert_eq!(pcm, [0, 32767, -32767, 16384]);
    }
}
