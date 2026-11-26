import init, { greet, add, Counter } from '../../pkg/hello_wx.js'

let counter = null

Page({
  data: {
    status: '加载中…',
    greeting: '',
    sum: 0,
    count: 0,
  },

  async onLoad() {
    try {
      // WXWebAssembly.instantiate takes a path inside the code package.
      await init({ module_or_path: '/pkg/hello_wx_bg.wasm' })
      counter = new Counter()
      this.setData({
        status: 'wasm 加载成功',
        greeting: greet('微信小程序'),
        sum: add(40, 2),
      })
    } catch (e) {
      console.error(e)
      this.setData({ status: `wasm 加载失败：${e && e.message}` })
    }
  },

  onIncrement() {
    if (counter) {
      this.setData({ count: counter.increment() })
    }
  },

  onUnload() {
    if (counter) {
      counter.free()
      counter = null
    }
  },
})
