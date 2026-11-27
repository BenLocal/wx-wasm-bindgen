// Loads the page's filters.js in Node with a WeChat-like global environment (no
// WebAssembly/fetch/TextEncoder/TextDecoder, only WXWebAssembly whose instantiate() accepts a
// code package path) and checks the filters on synthetic images. Canvas drawing in index.js
// is not covered; run the page in DevTools for that.
//
// Usage: node test/simulate.mjs
import assert from 'node:assert/strict'
import fs from 'node:fs'
import path from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../miniprogram')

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

const { loadWasm, applyFilter } = await import(pathToFileURL(path.join(root, 'pages/index/filters.js')))
await loadWasm()
assert.deepEqual(instantiateCalls, ['/pkg/opencv_wx_bg.wasm'])

const params = { passes: 2, low: 50, high: 150 }

// Same shape as getImageData: a Uint8ClampedArray of RGBA bytes.
function square(size, lo, hi) {
  const img = new Uint8ClampedArray(size * size * 4)
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const v = x >= lo && x < hi && y >= lo && y < hi ? 255 : 0
      img.set([v, v, v, 255], (y * size + x) * 4)
    }
  }
  return img
}

// Grayscale with OpenCV's BT.601 weights, alpha kept.
const red = new Uint8ClampedArray([255, 0, 0, 200, 0, 255, 0, 255])
assert.deepEqual([...applyFilter('gray', red, 2, 1, params)], [76, 76, 76, 200, 150, 150, 150, 255])

// Blur keeps a flat image as is.
const flat = new Uint8ClampedArray(8 * 8 * 4).fill(123)
assert.ok(applyFilter('blur', flat, 8, 8, params).every((v) => v === 123))

// Canny finds the outline of a square and nothing in the flat areas.
const size = 64
const edges = applyFilter('canny', square(size, 16, 48), size, size, params)
const edge = (x, y) => edges[(y * size + x) * 4] === 255
for (let t = 20; t < 44; t++) {
  assert.ok(edge(15, t) || edge(16, t), `left side at y=${t}`)
  assert.ok(edge(t, 47) || edge(t, 48), `bottom side at x=${t}`)
}
assert.ok(!edge(32, 32) && !edge(4, 4), 'no edges in flat areas')

// A 1200x1200 image needs several MB of wasm memory, so memory.grow runs while the input
// is copied in and the output is produced. The results must still be read from the new
// buffer (see the cached-view fix in wx-wasm-bindgen).
const big = 1200
const bigImg = new Uint8ClampedArray(big * big * 4)
for (let i = 0; i < bigImg.length; i += 4) {
  bigImg.set([0, 0, 255, 255], i)
}
for (const mode of ['gray', 'blur', 'canny']) {
  const out = applyFilter(mode, bigImg, big, big, params)
  assert.equal(out.length, bigImg.length, `${mode} output length`)
}
const bigGray = applyFilter('gray', bigImg, big, big, params)
assert.ok(bigGray.every((v, i) => v === (i % 4 === 3 ? 255 : 29)), 'gray of blue after memory.grow')
const bigEdges = applyFilter('canny', bigImg, big, big, params)
assert.ok(bigEdges.every((v, i) => v === (i % 4 === 3 ? 255 : 0)), 'no edges in a flat image')

// A buffer whose size does not match width * height * 4 is rejected.
assert.throws(() => applyFilter('gray', red, 3, 1, params), /width \* height \* 4/)

console.log('OK')
