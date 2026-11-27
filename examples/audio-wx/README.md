# audio-wx

在微信小程序里用 [symphonia](https://github.com/pdeljanov/Symphonia)（纯 Rust 的音频解码库）解码音频文件，再在 wasm 里处理 PCM 数据。

> **注意：这只是演示 std crate 能在小程序的 wasm 里运行，实际业务请用微信原生的解码能力。**
>
> iOS 上的 `WXWebAssembly` 没有 JIT，在 wasm 里解码 MP3、AAC 等格式比原生慢很多。微信提供了原生接口：
>
> - 解码音频文件：`wx.createWebAudioContext()` 的 `decodeAudioData(arrayBuffer, success, fail)`（基础库 2.19.0 起），得到 AudioBuffer
> - 录音拿 PCM：`wx.getRecorderManager()` 的 `start({ format: 'PCM', frameSize })`，配合 `onFrameRecorded` 逐帧回调
>
> 解码交给原生，wasm 只做 PCM 处理（波形、效果、编码等）才是推荐的用法。

- `crate/`：Rust 代码
  - `decode`：解码文件的第一条音轨，返回采样率、声道数、编码名和交错排列的 f32 采样
  - `peaks`：按区间取最大振幅，用来画波形
  - `normalize` / `toMono` / `fade`：归一化、转单声道、淡入淡出
  - `encodeWav`：把处理后的采样编码成 16 位 PCM WAV，交给 `InnerAudioContext` 播放
- `miniprogram/`：小程序工程。启动时解码内置的 `assets/sample.mp3` 并画出波形，可以从聊天记录选择音频文件，勾选效果后「处理并播放」
- `test/simulate.mjs`：在 Node 里模拟小程序环境，解码 `test/fixtures/` 里的各种格式并检查处理结果

## 支持的格式

`crate/Cargo.toml` 里打开了这些 symphonia feature：

| 容器 | 编码 |
| --- | --- |
| MP3、MP4/M4A、OGG、FLAC、WAV | MP3、AAC-LC、Vorbis、FLAC、PCM |

Opus 不在 symphonia 的支持范围内。需要别的格式时，在 `features` 里加上对应的项（见 symphonia 文档）。

## 构建

需要 `wasm32-unknown-unknown` target 和 binaryen 的 `wasm-opt`（在 PATH 里）：

```bash
rustup target add wasm32-unknown-unknown
./build.sh
```

和另外几个示例一样，`build.sh` 用 `-C target-cpu=mvp` 编译，再由 wx-wasm-bindgen 降级到 WebAssembly MVP，详见 [docs/ios.md](../../docs/ios.md) 的「办法二」。

symphonia 编出来的 wasm 比较大，这里做了三件事控制体积，最后大约 780KB：

- 关掉 symphonia 的默认 feature：默认的 `opt-simd` 只针对 SSE/AVX/Neon，wasm 用不上，SIMD 也没法降级到 MVP；同时只打开需要的格式
- `opt-level = "s"`、`codegen-units = 1`：比 `opt-level = 3` 小约 18%，`"z"` 只能再小一点，还会更慢
- `build.sh` 给 wx-wasm-bindgen 加了 `--remove-name-section`，去掉约 150KB 的函数名调试信息

## 在微信开发者工具中运行

1. 先执行 `./build.sh`
2. 用微信开发者工具导入 `miniprogram/` 目录，AppID 可以用测试号，自己的 AppID 写在 `miniprogram/project.private.config.json` 里（不会提交）
3. 页面显示「wasm 加载成功」后会自动解码 `sample.mp3`，显示编码信息、解码耗时和波形
4. 勾选效果，点「处理并播放」：wasm 处理采样并编码成 WAV，写到 `wx.env.USER_DATA_PATH` 后播放，波形也会更新

`sample.mp3` 只以字符串路径出现在代码里，和 wasm 一样会被「过滤无依赖文件」去掉，所以 `project.config.json` 的 `packOptions.include` 里加了 `assets/`，见 [docs/unused-files.md](../../docs/unused-files.md)。

注意：

- 解码结果全部放在内存里，一分钟 44.1kHz 立体声就有约 21MB 的 f32，所以 `audio.js` 最多解码 30 秒（`MAX_SECONDS`）
- iOS 上的 `WXWebAssembly` 没有 JIT，解码会比开发者工具和 Android 慢很多，页面上显示的耗时可以用来评估

## 测试

```bash
cd crate && cargo test          # 在主机上测试处理函数
cd .. && ./build.sh && node test/simulate.mjs
```

`test/fixtures/` 里是 0.5 秒的立体声测试音，左声道 440Hz、右声道 660Hz，分别编码成 WAV、MP3、AAC（M4A）、FLAC 和 Vorbis（OGG）。`simulate.mjs` 检查每种格式的编码名、采样率、声道数、帧数和两个声道的频率，再检查处理函数和 WAV 编码的往返结果，以及超过 30 秒时的截断。

测试音和 `sample.mp3` 都是用 ffmpeg 生成的，例如：

```bash
ffmpeg -f lavfi -i sine=frequency=440:sample_rate=44100:duration=0.5 \
       -f lavfi -i sine=frequency=660:sample_rate=44100:duration=0.5 \
       -filter_complex '[0:a][1:a]join=inputs=2:channel_layout=stereo' \
       -map_metadata -1 -c:a libmp3lame -b:a 96k tone.mp3
```
