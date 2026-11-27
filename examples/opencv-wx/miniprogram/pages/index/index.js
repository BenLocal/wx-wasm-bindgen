import { MODES, loadWasm, applyFilter } from './filters.js'

// Longest side of the image drawn on the canvas. Larger photos are scaled down so a filter
// pass stays well under a second on phones.
const MAX_SIDE = 480

let canvas = null
let ctx = null
let source = null // ImageData of the unfiltered image
let ready = false

Page({
  data: {
    status: '加载中…',
    modes: MODES,
    mode: 'original',
    passes: 3,
    low: 50,
    high: 150,
    elapsed: 0,
    cssWidth: 300,
    cssHeight: 200,
  },

  onReady() {
    const loading = loadWasm()
    wx.createSelectorQuery()
      .select('#canvas')
      .fields({ node: true })
      .exec(async (res) => {
        canvas = res[0].node
        ctx = canvas.getContext('2d')
        this.drawTestPattern(360, 240)
        try {
          await loading
          ready = true
          this.setData({ status: 'wasm 加载成功' })
        } catch (e) {
          console.error(e)
          this.setData({ status: `wasm 加载失败：${e && e.message}` })
        }
      })
  },

  // A built-in scene with straight, diagonal and curved edges, so the page works without
  // picking a photo.
  drawTestPattern(width, height) {
    this.resizeCanvas(width, height)
    const bg = ctx.createLinearGradient(0, 0, width, height)
    bg.addColorStop(0, '#3a7bd5')
    bg.addColorStop(1, '#f6d365')
    ctx.fillStyle = bg
    ctx.fillRect(0, 0, width, height)
    ctx.fillStyle = '#e74c3c'
    ctx.fillRect(30, 40, 110, 90)
    ctx.fillStyle = '#2ecc71'
    ctx.beginPath()
    ctx.arc(250, 100, 60, 0, Math.PI * 2)
    ctx.fill()
    ctx.fillStyle = '#8e44ad'
    ctx.beginPath()
    ctx.moveTo(60, 220)
    ctx.lineTo(150, 150)
    ctx.lineTo(200, 220)
    ctx.closePath()
    ctx.fill()
    ctx.fillStyle = '#ffffff'
    ctx.font = 'bold 40px sans-serif'
    ctx.fillText('wasm', 220, 215)
    this.captureSource()
  },

  resizeCanvas(width, height) {
    canvas.width = width
    canvas.height = height
    const { windowWidth } = wx.getWindowInfo()
    // 48rpx padding on each side of the container.
    const cssWidth = Math.min(windowWidth - (windowWidth / 750) * 96, width)
    this.setData({ cssWidth, cssHeight: (cssWidth * height) / width })
  },

  captureSource() {
    source = ctx.getImageData(0, 0, canvas.width, canvas.height)
    this.setData({ mode: 'original', elapsed: 0 })
  },

  render() {
    if (!ready || !source) {
      return
    }
    const { mode, passes, low, high } = this.data
    const { width, height } = source
    const start = Date.now()
    const out = applyFilter(mode, source.data, width, height, { passes, low, high })
    const elapsed = Date.now() - start
    const image = ctx.createImageData(width, height)
    image.data.set(out)
    ctx.putImageData(image, 0, 0)
    this.setData({ elapsed })
  },

  onModeTap(e) {
    this.setData({ mode: e.currentTarget.dataset.mode })
    this.render()
  },

  onPassesChange(e) {
    this.setData({ passes: e.detail.value })
    this.render()
  },

  onLowChange(e) {
    this.setData({ low: e.detail.value })
    this.render()
  },

  onHighChange(e) {
    this.setData({ high: e.detail.value })
    this.render()
  },

  onChooseImage() {
    wx.chooseMedia({
      count: 1,
      mediaType: ['image'],
      sizeType: ['compressed'],
      success: (res) => {
        const img = canvas.createImage()
        img.onload = () => {
          const scale = Math.min(1, MAX_SIDE / Math.max(img.width, img.height))
          const width = Math.max(1, Math.round(img.width * scale))
          const height = Math.max(1, Math.round(img.height * scale))
          this.resizeCanvas(width, height)
          ctx.drawImage(img, 0, 0, width, height)
          this.captureSource()
        }
        img.onerror = (err) => {
          console.error(err)
          wx.showToast({ title: '图片加载失败', icon: 'none' })
        }
        img.src = res.tempFiles[0].tempFilePath
      },
    })
  },

  onResetImage() {
    this.drawTestPattern(360, 240)
  },
})
