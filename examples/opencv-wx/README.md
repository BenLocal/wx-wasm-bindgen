# opencv-wx

和 image-wx 一样的灰度、高斯模糊和 Canny 页面，但 Rust 部分改用 [opencv-no-c](https://github.com/eugenehp/opencv-no-c)（纯 Rust 移植的 OpenCV core / imgproc），不再自己实现算法。

- `crate/`：调用 `cvt_color`、`gaussian_blur`、`canny`，导出的函数和 image-wx 相同
- `miniprogram/`：小程序工程，和 image-wx 相同
- `test/simulate.mjs`：在 Node 里模拟小程序环境，检查三个滤镜的结果

## 怎么在 iOS 上跑起来

opencv-no-c 依赖 `std`，不能用 `wasm32v1-none` 编译。和另外两个示例一样，这个 crate 用 `wasm32-unknown-unknown` 编译。iOS 上的 `WXWebAssembly` 只支持 WebAssembly MVP，`build.sh` 这样处理：

1. `RUSTFLAGS="-C target-cpu=mvp -C target-feature=+mutable-globals"`：自己的代码、opencv-no-c 和 wasm-bindgen 都只用 MVP 特性编译
2. stable Rust 预编译的 `std` 仍然带有 bulk-memory、sign-ext、nontrapping-fptoint 指令，wx-wasm-bindgen 发现后自动调用 `wasm-opt` 降级，构建时会打印 `info: lowered ... to the WebAssembly MVP`

所以除了 Rust 工具链，还需要安装 binaryen，保证 `wasm-opt` 在 PATH 里。

| | image-wx | opencv-wx |
| --- | --- | --- |
| 算法 | 自己实现 | opencv-no-c |
| 依赖 | 只有 wasm-bindgen | opencv-no-c-core、opencv-no-c-imgproc |
| wasm 大小 | 约 30KB | 约 73KB |

## 构建

```bash
rustup target add wasm32-unknown-unknown
./build.sh
```

## 在微信开发者工具中运行

和 image-wx 相同：导入 `miniprogram/` 目录，AppID 可以用测试号。自己的 AppID 写在 `miniprogram/project.private.config.json` 里，这个文件不会提交。

## 测试

```bash
./build.sh && node test/simulate.mjs
```

模拟测试只验证胶水代码和滤镜结果，不能代替 iOS 真机：降级后的 wasm 通过了 wabt / binaryen 的 MVP 校验，能不能在真机上加载，需要实际运行确认。
