# 关闭「过滤无依赖文件」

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
