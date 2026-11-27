# hello-wx

用 wx-wasm-bindgen 在微信小程序里调用 Rust 编译的 wasm 的最小例子。

- `crate/`：Rust 代码，导出 `greet`、`add` 和 `Counter`
- `miniprogram/`：小程序工程，页面里加载 wasm 并调用上面的函数
- `test/simulate.mjs`：在 Node 里模拟小程序环境跑一遍 `app.js` 和页面代码

## 构建

需要 `wasm32-unknown-unknown` target 和 binaryen 的 `wasm-opt`（在 PATH 里）：

```bash
rustup target add wasm32-unknown-unknown
./build.sh
```

iOS 上的 `WXWebAssembly` 只支持 WebAssembly MVP，直接用 `wasm32-unknown-unknown` 编出来的 wasm 在 iOS 上会报 `CompileError: invalid wasm file`。`build.sh` 用 `RUSTFLAGS="-C target-cpu=mvp -C target-feature=+mutable-globals"` 编译，预编译的 `std` 里剩下的新指令由 wx-wasm-bindgen 调用 `wasm-opt` 降级，构建时会打印 `info: lowered ... to the WebAssembly MVP`。详见 [docs/ios.md](../../docs/ios.md) 的「办法二」。

生成的绑定输出到 `miniprogram/pkg/`。

## 在微信开发者工具中运行

1. 先执行 `./build.sh`
2. 用微信开发者工具导入 `miniprogram/` 目录，AppID 可以用测试号
3. 页面显示「wasm 加载成功」以及 `greet`、`add` 的结果即为正常；在输入框里输入名字，`greet` 的结果会跟着更新

注意：

- 小程序没有 `TextEncoder` / `TextDecoder`，wx-wasm-bindgen 会在生成的 `pkg/hello_wx.js` 里注入内置实现，小程序代码不需要再引入 polyfill
- 开发者工具默认会「过滤无依赖文件」。`.wasm` 只以字符串路径出现在 JS 里，会被当成无依赖文件过滤掉，模拟器正常、真机报「没有发现wasm文件」。`project.config.json` 里已经关掉了 `ignoreUploadUnusedFiles` 和 `ignoreDevUnusedFiles`，并用 `packOptions.include` 包含了 `pkg/`。如果本地的 `project.private.config.json` 里 `ignoreDevUnusedFiles` 还是 `true`，它会覆盖前者，需要在开发者工具「详情 → 本地设置」里取消「过滤无依赖文件」（英文界面：Details → Local Settings → Ignore Dev Unused Files）
- `init` 的参数是代码包内的 wasm 路径，例如 `init({ module_or_path: '/pkg/hello_wx_bg.wasm' })`
- `crate/Cargo.toml` 里的 `wasm-bindgen` 版本必须和 wx-wasm-bindgen 使用的 `wasm-bindgen-cli-support` 版本一致（当前是 `=0.2.130`）

## 模拟测试

```bash
./build.sh
node test/simulate.mjs full     # WXWebAssembly 提供 Instance / Module
node test/simulate.mjs minimal  # WXWebAssembly 不提供 Instance / Module
```

`minimal` 会失败：生成的代码里有 `instance instanceof WXWebAssembly.Instance`，`Instance` 不存在时这句会直接抛错。在 iOS 26.6.1、微信 8.0.80、基础库 3.18.1 上实测，`WXWebAssembly` 提供了 `Instance` 和 `Module`，所以真机上不受影响。

模拟环境里删掉了 `WebAssembly`、`fetch`、`TextEncoder`、`TextDecoder` 等全局对象，只保留一个 `WXWebAssembly`，它的 `instantiate` 只接受代码包路径。这个测试只验证生成的胶水代码逻辑，不能代替在开发者工具或真机上运行。

## 开发者工具自动化测试

```bash
cd test && npm install
WECHAT_DEVTOOLS_CLI=/path/to/cli npm run devtools
```

需要先登录开发者工具，并在 设置 → 安全设置 里打开「服务端口」。
