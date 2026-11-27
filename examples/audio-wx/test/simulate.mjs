// Loads the page's audio.js in Node with a WeChat-like global environment (no
// WebAssembly/fetch/TextEncoder/TextDecoder, only WXWebAssembly whose instantiate() accepts a
// code package path), decodes the fixtures and checks the processing helpers. Canvas drawing
// and playback in index.js are not covered; run the page in DevTools for that.
//
// The fixtures are 0.5 s of stereo 44.1 kHz audio, 440 Hz on the left and 660 Hz on the right,
// made with ffmpeg (see README.md).
//
// Usage: node test/simulate.mjs
import assert from 'node:assert/strict'
import fs from 'node:fs'
import path from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'

const here = path.dirname(fileURLToPath(import.meta.url))
const root = path.resolve(here, '../miniprogram')

const RealWebAssembly = globalThis.WebAssembly
for (const name of ['WebAssembly', 'fetch', 'Response', 'Request', 'TextEncoder', 'TextDecoder']) {
  delete globalThis[name]
}

const instantiateCalls = []
globalThis.WXWebAssembly = {
  async instantiate(wasmPath, imports) {
    instantiateCalls.push(wasmPath)
    assert.equal(typeof wasmPath, 'string', 'WXWebAssembly.instantiate expects a package path')
    const bytes = fs.readFileSync(path.join(root, wasmPath))
    return RealWebAssembly.instantiate(bytes, imports)
  },
  Instance: RealWebAssembly.Instance,
  Module: RealWebAssembly.Module,
  Memory: RealWebAssembly.Memory,
  Table: RealWebAssembly.Table,
  Global: RealWebAssembly.Global,
  RuntimeError: RealWebAssembly.RuntimeError,
}

const { loadWasm, decodeAudio, processAudio, waveform, toWav } = await import(
  pathToFileURL(path.join(root, 'pages/index/audio.js'))
)
await loadWasm()
assert.deepEqual(instantiateCalls, ['/pkg/audio_wx_bg.wasm'])

// Estimates a channel's frequency from its sign changes between frames 5000 and 15000; the
// edges are skipped because lossy codecs leave near-silent delay and padding there.
const FROM = 5000
const TO = 15000
function frequency(samples, channels, channel, sampleRate) {
  let count = 0
  for (let f = FROM + 1; f < TO; f++) {
    const [a, b] = [samples[(f - 1) * channels + channel], samples[f * channels + channel]]
    if ((a < 0) !== (b < 0)) count++
  }
  return count / 2 / ((TO - FROM) / sampleRate)
}

const fixtures = { 'tone.wav': 'pcm_s16le', 'tone.mp3': 'mp3', 'tone.m4a': 'aac', 'tone.flac': 'flac', 'tone.ogg': 'vorbis' }
for (const [file, codec] of Object.entries(fixtures)) {
  const bytes = new Uint8Array(fs.readFileSync(path.join(here, 'fixtures', file)))
  const start = performance.now()
  const audio = decodeAudio(bytes, file.split('.').pop())
  const ms = (performance.now() - start).toFixed(1)
  console.log(`${file}: ${audio.codec}, ${audio.sampleRate} Hz, ${audio.channels} ch, ${audio.frames} frames, ${ms} ms`)
  assert.equal(audio.codec, codec, file)
  assert.equal(audio.sampleRate, 44100, file)
  assert.equal(audio.channels, 2, file)
  assert.equal(audio.samples.length, audio.frames * 2, file)
  // Lossy codecs add encoder delay and padding where the container can't describe it.
  assert.ok(audio.frames >= 22050 - 1024 && audio.frames <= 22050 + 3072, `${file} frames ${audio.frames}`)
  const left = frequency(audio.samples, 2, 0, audio.sampleRate)
  const right = frequency(audio.samples, 2, 1, audio.sampleRate)
  assert.ok(Math.abs(left - 440) <= 5, `${file} left ${left} Hz`)
  assert.ok(Math.abs(right - 660) <= 5, `${file} right ${right} Hz`)
}

// The sample the page loads on start: 4 s of stereo MP3.
const sample = decodeAudio(new Uint8Array(fs.readFileSync(path.join(root, 'assets/sample.mp3'))), 'mp3')
assert.equal(sample.codec, 'mp3')
assert.equal(sample.channels, 2)
assert.ok(Math.abs(sample.frames / sample.sampleRate - 4) < 0.05, `sample duration ${sample.frames}`)

// Processing on the decoded WAV, which is exact.
const wav = decodeAudio(new Uint8Array(fs.readFileSync(path.join(here, 'fixtures/tone.wav'))), 'wav')
const mono = processAudio(wav, { mono: true, normalized: true, faded: true })
assert.equal(mono.channels, 1)
assert.equal(mono.samples.length, wav.frames)
const peak = mono.samples.reduce((m, s) => Math.max(m, Math.abs(s)), 0)
assert.ok(Math.abs(peak - 0.89) < 1e-4, `peak after normalize ${peak}`)
assert.ok(mono.samples[0] === 0, 'fade-in starts silent')
assert.ok(mono.samples[mono.samples.length - 1] === 0, 'fade-out ends silent')

const bars = waveform(wav.samples, wav.channels, 300)
assert.equal(bars.length, 300)
assert.ok(bars.every((v) => v > 0 && v <= 1))

// encodeWav -> decode round trip keeps the layout and the samples (to 16-bit precision).
const roundTrip = decodeAudio(toWav(mono.samples, 1, wav.sampleRate), 'wav')
assert.equal(roundTrip.channels, 1)
assert.equal(roundTrip.frames, mono.samples.length)
assert.ok(roundTrip.samples.every((s, i) => Math.abs(s - mono.samples[i]) < 1 / 16384))

// A long input is cut at MAX_SECONDS (30 s) while memory grows for the decoded samples.
const long = new Float32Array(44100 * 2 * 40).map((_, i) => Math.sin(i / 20) * 0.5)
const cut = decodeAudio(toWav(long, 2, 44100), 'wav')
assert.equal(cut.frames, 44100 * 30)

assert.throws(() => decodeAudio(new Uint8Array([1, 2, 3, 4]), ''), /unsupported or broken file/)
assert.throws(() => waveform(new Float32Array(3), 2, 10), /multiple of channels/)

console.log('OK')
