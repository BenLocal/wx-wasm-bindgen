import init, { greet, add, Counter } from '../../pkg/hello_wx.js'

let counter = null
let ready = false

Page({
  data: {
    status: '加载中…',
    name: '微信小程序',
    greeting: '',
    sum: 0,
    count: 0,
  },

  async onLoad() {
    try {
      // WXWebAssembly.instantiate takes a path inside the code package.
      await init({ module_or_path: '/pkg/hello_wx_bg.wasm' })
      ready = true
      counter = new Counter()
      this.setData({
        status: 'wasm 加载成功',
        greeting: greet(this.data.name),
        sum: add(40, 2),
      })
    } catch (e) {
      console.error(e)
      this.setData({ status: `wasm 加载失败：${e && e.message}` })
    }
  },

  onNameInput(e) {
    const name = e.detail.value
    this.setData(ready ? { name, greeting: greet(name) } : { name })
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
