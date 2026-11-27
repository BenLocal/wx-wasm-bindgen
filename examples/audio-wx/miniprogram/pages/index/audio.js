import init, { decode, peaks, normalize, toMono, fade, encodeWav } from '../../pkg/audio_wx.js'

// Longest stretch decoded from a file; see `decode` in crate/src/lib.rs for why it is bounded.
const MAX_SECONDS = 30

export function loadWasm() {
  // WXWebAssembly.instantiate takes a path inside the code package.
  return init({ module_or_path: '/pkg/audio_wx_bg.wasm' })
}

// `bytes` is the whole file (Uint8Array), `extension` a probing hint such as 'mp3'.
// Demo only: decoding in wasm is slow on iOS (no JIT). Real apps should decode natively with
// wx.createWebAudioContext().decodeAudioData and keep wasm for processing the PCM.
export function decodeAudio(bytes, extension) {
  const decoded = decode(bytes, extension, MAX_SECONDS)
  try {
    return {
      codec: decoded.codec,
      sampleRate: decoded.sampleRate,
      channels: decoded.channels,
      frames: decoded.frames,
      samples: decoded.samples(),
    }
  } finally {
    decoded.free()
  }
}

// Applies the selected effects in a fixed order and returns { samples, channels }.
export function processAudio(audio, { mono, normalized, faded }) {
  let { samples, channels } = audio
  if (mono && channels > 1) {
    samples = toMono(samples, channels)
    channels = 1
  }
  if (faded) {
    samples = fade(samples, channels, audio.sampleRate, 0.5, 0.5)
  }
  if (normalized) {
    // -1 dBFS
    samples = normalize(samples, 0.89)
  }
  return { samples, channels }
}

export function waveform(samples, channels, buckets) {
  return peaks(samples, channels, buckets)
}

export function toWav(samples, channels, sampleRate) {
  return encodeWav(samples, channels, sampleRate)
}
