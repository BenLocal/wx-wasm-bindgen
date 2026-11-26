// Opens the mini program in WeChat DevTools through miniprogram-automator and checks the
// index page after the wasm has loaded.
//
// Usage: WECHAT_DEVTOOLS_CLI=/path/to/cli node devtools.mjs
// DevTools must be logged in, with 设置 → 安全设置 → 服务端口 enabled.
import assert from 'node:assert/strict'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import automator from 'miniprogram-automator'

const cliPath = process.env.WECHAT_DEVTOOLS_CLI
assert.ok(cliPath, 'set WECHAT_DEVTOOLS_CLI to the DevTools cli path')
const projectPath = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../miniprogram')

async function waitForData(page, predicate, timeout = 15000) {
  const deadline = Date.now() + timeout
  let data = await page.data()
  while (!predicate(data) && Date.now() < deadline) {
    await page.waitFor(300)
    data = await page.data()
  }
  return data
}

const mp = await automator.launch({ cliPath, projectPath, timeout: 120000, trustProject: true })
try {
  const env = await mp.evaluate(() => ({
    hasWXWebAssembly: typeof WXWebAssembly !== 'undefined',
    hasInstance: typeof WXWebAssembly !== 'undefined' && typeof WXWebAssembly.Instance === 'function',
    hasModule: typeof WXWebAssembly !== 'undefined' && typeof WXWebAssembly.Module === 'function',
    nativeTextEncoding: typeof TextEncoder !== 'undefined' && typeof TextDecoder !== 'undefined',
    sdkVersion: wx.getSystemInfoSync().SDKVersion,
  }))
  console.log('environment:', env)

  const page = await mp.reLaunch('/pages/index/index')
  const data = await waitForData(page, (d) => d.status !== '加载中…')
  console.log('data after onLoad:', data)
  assert.equal(data.status, 'wasm 加载成功')
  assert.equal(data.greeting, '你好，微信小程序！来自 Rust 的问候')
  assert.equal(data.sum, 42)

  const input = await page.$('input')
  await input.input('Rust 🦀')
  const afterInput = await waitForData(page, (d) => d.name === 'Rust 🦀', 5000)
  assert.equal(afterInput.greeting, '你好，Rust 🦀！来自 Rust 的问候')

  const button = await page.$('button')
  await button.tap()
  await button.tap()
  const afterTap = await waitForData(page, (d) => d.count === 2, 5000)
  assert.equal(afterTap.count, 2)

  console.log('OK')
} finally {
  await mp.close()
}
