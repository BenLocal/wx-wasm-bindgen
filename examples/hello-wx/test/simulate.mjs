// Runs the mini program's app.js and index page in Node with a WeChat-like global
// environment: no WebAssembly/fetch/TextEncoder/TextDecoder, only WXWebAssembly whose
// instantiate() accepts a code package path.
//
// Usage: node test/simulate.mjs [full|minimal]
//   full     WXWebAssembly also exposes Instance and Module
//   minimal  WXWebAssembly only exposes instantiate/Memory/Table/Global/RuntimeError
import assert from 'node:assert/strict'
import fs from 'node:fs'
import path from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'

const variant = process.argv[2] || 'full'
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../miniprogram')

const RealWebAssembly = globalThis.WebAssembly
for (const name of ['WebAssembly', 'fetch', 'Response', 'Request', 'TextEncoder', 'TextDecoder']) {
  delete globalThis[name]
}

const instantiateCalls = []
const WXWebAssembly = {
  async instantiate(wasmPath, imports) {
    instantiateCalls.push(wasmPath)
    if (typeof wasmPath !== 'string') {
      throw new TypeError(`WXWebAssembly.instantiate expects a package path, got ${typeof wasmPath}`)
    }
    if (!wasmPath.startsWith('/') || !/\.wasm(\.br)?$/.test(wasmPath)) {
      throw new Error(`invalid wasm path: ${wasmPath}`)
    }
    const bytes = fs.readFileSync(path.join(root, wasmPath))
    return RealWebAssembly.instantiate(bytes, imports)
  },
  Memory: RealWebAssembly.Memory,
  Table: RealWebAssembly.Table,
  Global: RealWebAssembly.Global,
  RuntimeError: RealWebAssembly.RuntimeError,
}
if (variant === 'full') {
  WXWebAssembly.Instance = RealWebAssembly.Instance
  WXWebAssembly.Module = RealWebAssembly.Module
}
globalThis.WXWebAssembly = WXWebAssembly

let pageConfig = null
globalThis.App = () => {}
globalThis.Page = (config) => {
  pageConfig = config
}

await import(pathToFileURL(path.join(root, 'app.js')))
await import(pathToFileURL(path.join(root, 'pages/index/index.js')))
assert.ok(pageConfig, 'Page() was not called')

const page = {
  ...pageConfig,
  data: { ...pageConfig.data },
  setData(patch) {
    Object.assign(this.data, patch)
  },
}

await page.onLoad()
console.log(`[${variant}] data after onLoad:`, page.data)
assert.equal(page.data.status, 'wasm 加载成功')
assert.equal(page.data.greeting, '你好，微信小程序！来自 Rust 的问候')
assert.equal(page.data.sum, 42)
assert.deepEqual(instantiateCalls, ['/pkg/hello_wx_bg.wasm'])

for (const name of ['Rust 🦀', '']) {
  page.onNameInput({ detail: { value: name } })
  assert.equal(page.data.name, name)
  assert.equal(page.data.greeting, `你好，${name}！来自 Rust 的问候`)
}

page.onIncrement()
page.onIncrement()
assert.equal(page.data.count, 2)
page.onUnload()

console.log(`[${variant}] OK`)
