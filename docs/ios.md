# iOS 上运行

iOS 上的 `WXWebAssembly` 只能编译 WebAssembly MVP（外加 mutable-globals）的模块。`wasm32-unknown-unknown` 默认会开启 reference-types、multivalue、bulk-memory 等特性，wasm-bindgen 还会据此生成 externref 表，这样的 wasm 在 iOS 上会报 `CompileError: invalid wasm file`，而在开发者工具的模拟器上正常。

## 为什么只支持 MVP

微信官方文档没有说明原因，只在[使用 WXWebAssembly](https://developers.weixin.qq.com/minigame/dev/guide/performance/perf-webassembly.html)里提到「iOS 平台暂不支持 Global」导出。下面是根据已知限制做的推断：

1. iOS 不允许第三方 App 使用 JIT，只有 Safari 和 WKWebView 的 WebContent 进程能生成可执行的机器码
2. 小程序的逻辑层在 iOS 上跑在微信进程内的 JavaScriptCore 里，不在 WKWebView 里，没有 JIT，系统也不提供 `WebAssembly`，所以微信单独提供了 `WXWebAssembly`。Android 上的逻辑层是 V8，能用完整的 wasm
3. 微信在 iOS 上的实现只认 MVP 加 mutable-globals：开发者工具和 Android 上正常的模块，到 iOS 上报 `CompileError: invalid wasm file`（社区里也有 Rust / wasm-bindgen 用户[报过同样的错误](https://developers.weixin.qq.com/community/develop/doc/000888fe7c47882bfeb2f864e66c00)）

## 怎么解决

有两种办法：用 `wasm32v1-none` 写 `no_std` 代码，或者继续用 `std`，由 wx-wasm-bindgen 调用 `wasm-opt` 把 wasm 降级到 MVP。[examples](../examples) 里的示例都用办法二。

### 办法一：wasm32v1-none

`wasm32v1-none` target 只使用 MVP 加 mutable-globals：

```bash
rustup target add wasm32v1-none
cargo build --release --target wasm32v1-none
```

`wasm32v1-none` 没有 `std`，Rust 代码要写成 `no_std`：可以用 `alloc` 里的 `String`、`Vec`、`BTreeMap` 和 `format!`，但没有 `HashMap`、`println!` 等依赖 `std` 的内容，还要自己指定全局分配器和 panic handler。依赖里的 `wasm-bindgen` 要关掉默认的 `std` feature。下面只在 wasm32 上启用 `no_std`，这样在主机上 `cargo check` / `cargo test` 时仍然使用 std，不会和 std 的 panic handler 冲突：

```toml
[dependencies]
wasm-bindgen = { version = "=0.2.130", default-features = false }

[target.'cfg(target_arch = "wasm32")'.dependencies]
dlmalloc = { version = "0.2", features = ["global"] }

[profile.release]
panic = "abort"
```

```rust
#![cfg_attr(target_arch = "wasm32", no_std)]

extern crate alloc;

#[cfg(target_arch = "wasm32")]
#[global_allocator]
static ALLOC: dlmalloc::GlobalDlmalloc = dlmalloc::GlobalDlmalloc;

#[cfg(target_arch = "wasm32")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}
```

### 办法二：用 std，降级到 MVP

依赖了 `std` 的 crate（例如纯 Rust 移植的 OpenCV `opencv-no-c-imgproc`）没法在 `wasm32v1-none` 上编译。这时可以继续用 `wasm32-unknown-unknown`，并让自己的代码按 MVP 编译：

```bash
RUSTFLAGS="-C target-cpu=mvp -C target-feature=+mutable-globals" \
    cargo build --release --target wasm32-unknown-unknown
```

stable Rust 预编译的 `std` 仍然带有 `memory.copy`、`i32.extend8_s`、`i32.trunc_sat_f64_s` 等指令，wasm 的 `target_features` 段里也会标出 reference-types 等特性。wx-wasm-bindgen 发现输入用到 MVP 之外的特性时，会调用 binaryen 的 `wasm-opt` 处理：

1. 用 `--signext-lowering`、`--llvm-memory-copy-fill-lowering`、`--llvm-nontrapping-fptoint-lowering` 把这些指令改写成 MVP 指令
2. 去掉 `target_features` 段，让 wasm-bindgen 按 MVP 生成代码，不使用 externref
3. 校验结果只用了 MVP 加 mutable-globals，通过后再交给 wasm-bindgen

需要先安装 binaryen（`wasm-opt` 在 PATH 里，或者用 `--wasm-opt <PATH>` 指定），`--no-lower-mvp` 可以关掉这一步。

注意：

- `RUSTFLAGS` 里的 `-C target-cpu=mvp` 不能省。`wasm-bindgen` crate 按 reference-types 编译时，生成的绑定会重新带上 externref 表，这一步没法降级，wx-wasm-bindgen 会对生成的 wasm 打印警告
- 只能降级上面三类指令。用到 SIMD、线程、原子操作或 wasm 异常处理时降级会失败，wx-wasm-bindgen 打印警告后按原样生成
- 降级后 `memory.copy` / `memory.fill` 变成普通循环，大块内存拷贝会慢一些

输入或生成的 wasm 用到 MVP 之外的特性、又没能降级时，wx-wasm-bindgen 会打印警告并列出这些特性。
