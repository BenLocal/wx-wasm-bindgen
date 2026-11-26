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

### 真机运行

#### iOS 只支持 WebAssembly MVP

iOS 上的 `WXWebAssembly` 只能编译 WebAssembly MVP（外加 mutable-globals）的模块。`wasm32-unknown-unknown` 默认会开启 reference-types、multivalue、bulk-memory 等特性，wasm-bindgen 还会据此生成 externref 表，这样的 wasm 在 iOS 上会报 `CompileError: invalid wasm file`，而在开发者工具的模拟器上正常。

需要改用 `wasm32v1-none` target 编译，它只使用 MVP 加 mutable-globals：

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

输入的 wasm 用到 MVP 之外的特性时，wx-wasm-bindgen 会打印警告并列出这些特性。

#### 关闭「过滤无依赖文件」

微信开发者工具默认开启「过滤无依赖文件」。生成的 `.wasm` 只通过字符串路径传给 `WXWebAssembly.instantiate`，会被当成无依赖文件从代码包里去掉，表现为模拟器正常、真机报「没有发现wasm文件」。需要在 `project.config.json` 里关掉过滤：

```json
{
  "setting": {
    "ignoreUploadUnusedFiles": false,
    "ignoreDevUnusedFiles": false
  }
}
```

`project.private.config.json` 里的同名设置会覆盖上面的配置，也可以直接在开发者工具「详情 → 本地设置」里取消「过滤无依赖文件」（英文界面：Details → Local Settings → Ignore Dev Unused Files）。

### 示例

[examples/hello-wx](examples/hello-wx) 是一个完整的微信小程序示例。
