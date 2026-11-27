# image-wx

在微信小程序里用 Rust 编译的 wasm 做图像处理：灰度、高斯模糊和 Canny 边缘检测。

- `crate/`：Rust 代码，导出 `grayscale`、`gaussian_blur`、`canny`，输入输出都是 RGBA 字节
- `miniprogram/`：小程序工程，用 Canvas 2D 读出像素，交给 wasm 处理后画回去
- `test/simulate.mjs`：在 Node 里模拟小程序环境，加载 wasm 并检查三个滤镜的结果

## 为什么不直接用 OpenCV

`opencv` crate 是 C++ OpenCV 的 FFI 绑定，需要链接 libopencv 和 C++ 运行时，编译不成 wasm。官方的 opencv.js 用 Emscripten 构建，有好几 MB，wasm-bindgen 也不支持 Emscripten target。

所以这里用纯 Rust 实现了需要的算法，并且和 OpenCV 的行为对齐。想直接用现成的 OpenCV 移植，见 [opencv-wx](../opencv-wx)，它用 opencv-no-c 实现了同样的页面。

| 函数 | 对应的 OpenCV 调用 |
| --- | --- |
| `grayscale` | `cvtColor(src, dst, COLOR_RGBA2GRAY)`，同样的定点权重 |
| `gaussian_blur(.., passes)` | 每次相当于 `GaussianBlur(src, dst, Size(5, 5), 0)`，重复 `passes` 次 |
| `canny(.., low, high)` | 先灰度、做一次 5×5 高斯，再 `Canny(src, dst, low, high, 3, true)`（L2 梯度） |

边界处理都用 OpenCV 默认的 `BORDER_REFLECT_101`。算法全部用整数运算，和 OpenCV 的定点实现结果一致：梯度幅值比较时用平方，方向量化用 tan(22.5°) 和 tan(67.5°) 的定点值。

## 构建

需要 `wasm32-unknown-unknown` target 和 binaryen 的 `wasm-opt`（在 PATH 里）：

```bash
rustup target add wasm32-unknown-unknown
./build.sh
```

iOS 上的 `WXWebAssembly` 只支持 WebAssembly MVP，直接用 `wasm32-unknown-unknown` 编出来的 wasm 在 iOS 上会报 `CompileError: invalid wasm file`。`build.sh` 用 `RUSTFLAGS="-C target-cpu=mvp -C target-feature=+mutable-globals"` 编译，预编译的 `std` 里剩下的新指令由 wx-wasm-bindgen 调用 `wasm-opt` 降级，构建时会打印 `info: lowered ... to the WebAssembly MVP`。详见 [docs/ios.md](../../docs/ios.md) 的「办法二」。

生成的绑定输出到 `miniprogram/pkg/`，release 构建的 wasm 约 30KB。

## 在微信开发者工具中运行

1. 先执行 `./build.sh`
2. 用微信开发者工具导入 `miniprogram/` 目录，AppID 可以用测试号
3. 页面显示「wasm 加载成功」后，点「灰度」「模糊」「Canny」切换效果，下方会显示 wasm 的处理耗时；模糊和 Canny 可以用滑块调整次数和阈值
4. 「选择图片」从相册或相机取图，长边超过 480 像素时会先缩小；「测试图」恢复内置的测试图案

「过滤无依赖文件」的问题见 [docs/unused-files.md](../../docs/unused-files.md)，`project.config.json` 里已经处理好了。

## 测试

```bash
cd crate && cargo test          # 在主机上测试算法
cd .. && ./build.sh && node test/simulate.mjs
```

`simulate.mjs` 还会处理一张 1200×1200 的图片，让 wasm 在传入和返回数据时执行 `memory.grow`，检查结果仍然正确。不过 Node 在 grow 之后总会把旧的 ArrayBuffer 置为 detached，复现不了真机上的乱色问题，那个问题还是要在真机上验证。模拟测试也不包含页面里的 Canvas 绘制部分。
