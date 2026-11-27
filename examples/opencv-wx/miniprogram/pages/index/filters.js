import init, { grayscale, gaussian_blur, canny } from '../../pkg/opencv_wx.js'

export const MODES = [
  { key: 'original', label: '原图' },
  { key: 'gray', label: '灰度' },
  { key: 'blur', label: '模糊' },
  { key: 'canny', label: 'Canny' },
]

export function loadWasm() {
  // WXWebAssembly.instantiate takes a path inside the code package.
  return init({ module_or_path: '/pkg/opencv_wx_bg.wasm' })
}

// `rgba` is the Uint8ClampedArray from getImageData. Returns RGBA bytes of the same size.
export function applyFilter(mode, rgba, width, height, { passes, low, high }) {
  // View the same bytes as a Uint8Array instead of copying them.
  const src = new Uint8Array(rgba.buffer, rgba.byteOffset, rgba.byteLength)
  switch (mode) {
    case 'gray':
      return grayscale(src, width, height)
    case 'blur':
      return gaussian_blur(src, width, height, passes)
    case 'canny':
      return canny(src, width, height, low, high)
    default:
      return src
  }
}
