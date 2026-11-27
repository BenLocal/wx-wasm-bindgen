# wx-wasm-bindgen

基于[wasm-bindgen](https://github.com/wasm-bindgen/wasm-bindgen)做了微信小程序兼容性改造，主要修改点如下：

1. 禁用网络下载 wasm 文件功能

    - 避免生成依赖网络的代码（如 import.meta.url 和 fetch wasm）。

2. 将`WebAssembly`替换为`WXWebAssembly`

    - 在`replace_wasm_names`函数中，遍历输出目录下所有 .js 和 .ts 文件，将文件内容中的 WebAssembly 字符串替换为 WXWebAssembly，以适配微信小程序的自定义全局对象。

3. 内置`TextEncoder`/`TextDecoder`

    - 微信小程序没有`TextEncoder`/`TextDecoder`，而 wasm-bindgen 生成的代码在 Rust 和 JS 之间传字符串时要用到它们。生成的 .js 文件里的`TextEncoder`/`TextDecoder`会被替换为`WXTextEncoder`/`WXTextDecoder`，并在首次使用前注入它们的定义（见`src/text_encoding.js`）：运行环境有原生实现时直接使用原生的，没有时使用内置的 UTF-8 实现。小程序里不需要再自己引入 polyfill。

### 关联上游项目

[wasm-bindgen](https://github.com/wasm-bindgen/wasm-bindgen)

### install

```bash
cargo install --git https://github.com/BenLocal/wx-wasm-bindgen
```

### 版本对应

wx-wasm-bindgen 固定使用 `wasm-bindgen-cli-support = "=0.2.130"`。wasm-bindgen 要求命令行工具和项目里 `wasm-bindgen` 库的版本完全一致，所以你的 wasm 项目需要在 `Cargo.toml` 里锁定同一版本：

```toml
[dependencies]
wasm-bindgen = "=0.2.130"
```

版本不一致时，wx-wasm-bindgen 会报 schema 版本不匹配的错误。

### 文档

- [iOS 上运行](docs/ios.md)：iOS 只支持 WebAssembly MVP 的原因和解决办法
- [关闭「过滤无依赖文件」](docs/unused-files.md)：真机报「没有发现wasm文件」时的处理

### 示例

示例都用 `wasm32-unknown-unknown` 构建，再降级到 MVP（见 [docs/ios.md](docs/ios.md) 的「办法二」），需要安装 binaryen：

- [examples/hello-wx](examples/hello-wx)：最小的微信小程序示例，字符串、数字和结构体
- [examples/image-wx](examples/image-wx)：灰度、高斯模糊和 Canny 边缘检测，算法自己实现
- [examples/opencv-wx](examples/opencv-wx)：同样的页面，改用纯 Rust 移植的 OpenCV（opencv-no-c）
- [examples/audio-wx](examples/audio-wx)：用 symphonia 解码 MP3、AAC、FLAC、Vorbis、WAV，再做归一化、转单声道、淡入淡出并编码成 WAV 播放（仅作演示，实际业务请用微信原生解码）
