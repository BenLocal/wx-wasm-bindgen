import { loadWasm, decodeAudio, processAudio, waveform, toWav } from './audio.js'

const SAMPLE = '/assets/sample.mp3'
const EXTENSIONS = ['mp3', 'm4a', 'aac', 'flac', 'ogg', 'wav']

let canvas = null
let ctx = null
let audio = null // decoded original: { codec, sampleRate, channels, frames, samples }
let player = null
let ready = false

Page({
  data: {
    status: '加载中…',
    fileName: '',
    info: null,
    decodeMs: 0,
    processMs: 0,
    effects: { mono: false, normalized: true, faded: false },
  },

  onReady() {
    player = wx.createInnerAudioContext()
    player.onError((err) => {
      console.error(err)
      wx.showToast({ title: '播放失败', icon: 'none' })
    })
    const loading = loadWasm()
    wx.createSelectorQuery()
      .select('#wave')
      .fields({ node: true, size: true })
      .exec(async (res) => {
        canvas = res[0].node
        const dpr = wx.getWindowInfo().pixelRatio
        canvas.width = res[0].width * dpr
        canvas.height = res[0].height * dpr
        ctx = canvas.getContext('2d')
        try {
          await loading
          ready = true
          this.setData({ status: 'wasm 加载成功' })
          // Code package files can be read with a path from the project root.
          this.load(SAMPLE, 'sample.mp3')
        } catch (e) {
          console.error(e)
          this.setData({ status: `wasm 加载失败：${e && e.message}` })
        }
      })
  },

  onUnload() {
    if (player) {
      player.destroy()
      player = null
    }
  },

  load(path, name) {
    if (!ready) {
      return
    }
    const ext = (name.split('.').pop() || '').toLowerCase()
    try {
      const bytes = new Uint8Array(wx.getFileSystemManager().readFileSync(path))
      const start = Date.now()
      audio = decodeAudio(bytes, ext)
      const decodeMs = Date.now() - start
      audio.path = path
      this.setData({
        fileName: name,
        decodeMs,
        processMs: 0,
        info: {
          codec: audio.codec,
          sampleRate: audio.sampleRate,
          channels: audio.channels,
          duration: (audio.frames / audio.sampleRate).toFixed(2),
        },
      })
      this.drawWave(audio.samples, audio.channels)
    } catch (e) {
      console.error(e)
      audio = null
      this.setData({ fileName: name, info: null })
      wx.showToast({ title: `解码失败：${e && e.message}`, icon: 'none' })
    }
  },

  drawWave(samples, channels) {
    const { width, height } = canvas
    ctx.clearRect(0, 0, width, height)
    ctx.fillStyle = '#1aad19'
    const values = waveform(samples, channels, width)
    for (let x = 0; x < values.length; x++) {
      const h = Math.max(1, values[x] * height)
      ctx.fillRect(x, (height - h) / 2, 1, h)
    }
  },

  onChooseFile() {
    wx.chooseMessageFile({
      count: 1,
      type: 'file',
      extension: EXTENSIONS,
      success: (res) => {
        const file = res.tempFiles[0]
        this.load(file.path, file.name)
      },
    })
  },

  onEffectsChange(e) {
    const picked = e.detail.value
    this.setData({
      effects: {
        mono: picked.includes('mono'),
        normalized: picked.includes('normalized'),
        faded: picked.includes('faded'),
      },
    })
  },

  onPlayOriginal() {
    if (audio) {
      player.src = audio.path
      player.play()
    }
  },

  onPlayProcessed() {
    if (!audio) {
      return
    }
    const start = Date.now()
    const { samples, channels } = processAudio(audio, this.data.effects)
    const wav = toWav(samples, channels, audio.sampleRate)
    const processMs = Date.now() - start
    this.setData({ processMs })
    this.drawWave(samples, channels)

    // InnerAudioContext plays files, so write the WAV under the user data directory first.
    const path = `${wx.env.USER_DATA_PATH}/processed.wav`
    wx.getFileSystemManager().writeFileSync(path, wav.buffer.slice(wav.byteOffset, wav.byteOffset + wav.byteLength))
    player.src = path
    player.play()
  },

  onStop() {
    player.stop()
  },
})
