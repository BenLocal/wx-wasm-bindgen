// A few OpenCV-style filters written from scratch with integer arithmetic, so they match
// OpenCV's fixed-point results exactly. opencv-wx does the same on top of opencv-no-c.
use wasm_bindgen::prelude::*;

/// RGBA -> RGBA where every pixel holds its luma, so the result can go straight into
/// `putImageData`. Alpha is kept.
#[wasm_bindgen]
pub fn grayscale(rgba: &[u8], width: u32, height: u32) -> Result<Vec<u8>, JsValue> {
    check_rgba(rgba, width, height)?;
    let mut out = Vec::with_capacity(rgba.len());
    for (px, y) in rgba.as_chunks::<4>().0.iter().zip(to_gray(rgba)) {
        out.extend_from_slice(&[y, y, y, px[3]]);
    }
    Ok(out)
}

/// 5x5 Gaussian blur on every RGBA channel, applied `passes` times. One pass matches
/// OpenCV's `GaussianBlur(src, dst, Size(5, 5), 0)` (sigma 1.1); n passes are roughly a
/// Gaussian with sigma 1.1 * sqrt(n).
#[wasm_bindgen]
pub fn gaussian_blur(
    rgba: &[u8],
    width: u32,
    height: u32,
    passes: u32,
) -> Result<Vec<u8>, JsValue> {
    check_rgba(rgba, width, height)?;
    let mut out = rgba.to_vec();
    for _ in 0..passes {
        out = gaussian5(&out, width as usize, height as usize, 4);
    }
    Ok(out)
}

/// Grayscale, one 5x5 Gaussian pass, then Canny with hysteresis thresholds on the L2
/// gradient magnitude (like `Canny(blurred, edges, low, high, 3, true)`). Returns RGBA with
/// white edges on black.
#[wasm_bindgen]
pub fn canny(
    rgba: &[u8],
    width: u32,
    height: u32,
    low: u32,
    high: u32,
) -> Result<Vec<u8>, JsValue> {
    check_rgba(rgba, width, height)?;
    let (w, h) = (width as usize, height as usize);
    let blurred = gaussian5(&to_gray(rgba), w, h, 1);
    let edges = canny_gray(&blurred, w, h, low.min(high), low.max(high));
    let mut out = Vec::with_capacity(rgba.len());
    for e in edges {
        out.extend_from_slice(&[e, e, e, 255]);
    }
    Ok(out)
}

fn check_rgba(rgba: &[u8], width: u32, height: u32) -> Result<(), JsValue> {
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|n| n.checked_mul(4));
    if expected != Some(rgba.len()) {
        return Err(JsValue::from_str("rgba length must be width * height * 4"));
    }
    Ok(())
}

/// BT.601 luma with OpenCV's fixed-point weights (`COLOR_RGBA2GRAY`).
fn to_gray(rgba: &[u8]) -> Vec<u8> {
    rgba.as_chunks::<4>()
        .0
        .iter()
        .map(|p| {
            ((p[0] as u32 * 4899 + p[1] as u32 * 9617 + p[2] as u32 * 1868 + 8192) >> 14) as u8
        })
        .collect()
}

/// OpenCV's default border, BORDER_REFLECT_101: `gfedcb|abcdefgh|gfedcba`.
fn reflect101(i: isize, n: usize) -> usize {
    if n == 1 {
        return 0;
    }
    let n = n as isize;
    let mut i = i;
    while i < 0 || i >= n {
        i = if i < 0 { -i } else { 2 * (n - 1) - i };
    }
    i as usize
}

/// Separable [1 4 6 4 1] / 16 kernel over interleaved `channels`.
fn gaussian5(src: &[u8], w: usize, h: usize, channels: usize) -> Vec<u8> {
    const K: [u32; 5] = [1, 4, 6, 4, 1];
    let mut tmp = vec![0u16; src.len()];
    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            for c in 0..channels {
                let mut sum = 0;
                for (k, weight) in K.iter().enumerate() {
                    let sx = reflect101(x as isize + k as isize - 2, w);
                    sum += weight * src[(row + sx) * channels + c] as u32;
                }
                tmp[(row + x) * channels + c] = sum as u16;
            }
        }
    }
    let mut out = vec![0u8; src.len()];
    for y in 0..h {
        for x in 0..w {
            for c in 0..channels {
                let mut sum = 0;
                for (k, weight) in K.iter().enumerate() {
                    let sy = reflect101(y as isize + k as isize - 2, h);
                    sum += weight * tmp[(sy * w + x) * channels + c] as u32;
                }
                out[(y * w + x) * channels + c] = ((sum + 128) >> 8) as u8;
            }
        }
    }
    out
}

/// Canny on a single-channel image: 3x3 Sobel, non-maximum suppression along the gradient
/// direction, then hysteresis. Magnitudes are compared squared, which keeps the order of
/// `sqrt(gx² + gy²)` without needing float `sqrt`.
fn canny_gray(gray: &[u8], w: usize, h: usize, low: u32, high: u32) -> Vec<u8> {
    let at = |x: isize, y: isize| gray[reflect101(y, h) * w + reflect101(x, w)] as i32;
    let mut gx = vec![0i32; w * h];
    let mut gy = vec![0i32; w * h];
    let mut mag = vec![0u32; w * h];
    for y in 0..h as isize {
        for x in 0..w as isize {
            let dx = at(x + 1, y - 1) + 2 * at(x + 1, y) + at(x + 1, y + 1)
                - at(x - 1, y - 1)
                - 2 * at(x - 1, y)
                - at(x - 1, y + 1);
            let dy = at(x - 1, y + 1) + 2 * at(x, y + 1) + at(x + 1, y + 1)
                - at(x - 1, y - 1)
                - 2 * at(x, y - 1)
                - at(x + 1, y - 1);
            let i = y as usize * w + x as usize;
            gx[i] = dx;
            gy[i] = dy;
            mag[i] = (dx * dx + dy * dy) as u32;
        }
    }

    // 0: not an edge, 1: weak (between low and high), 2: strong (above high).
    let (low2, high2) = (low.saturating_mul(low), high.saturating_mul(high));
    let mut class = vec![0u8; w * h];
    let mut stack = Vec::new();
    for y in 1..h.saturating_sub(1) {
        for x in 1..w - 1 {
            let i = y * w + x;
            let m = mag[i];
            if m <= low2 {
                continue;
            }
            // Quantize the gradient direction to 0°, 45°, 90° or 135° using
            // tan(22.5°) ≈ 0.4142 and tan(67.5°) ≈ 2.4142.
            let (ax, ay) = (gx[i].unsigned_abs(), gy[i].unsigned_abs());
            let (a, b) = if ay * 10000 <= ax * 4142 {
                (i - 1, i + 1)
            } else if ay * 10000 >= ax * 24142 {
                (i - w, i + w)
            } else if (gx[i] > 0) == (gy[i] > 0) {
                (i - w - 1, i + w + 1)
            } else {
                (i - w + 1, i + w - 1)
            };
            // `>` on one side and `>=` on the other, as OpenCV does, so a plateau two
            // pixels wide still yields a one-pixel edge.
            if m > mag[a] && m >= mag[b] {
                if m > high2 {
                    class[i] = 2;
                    stack.push(i);
                } else {
                    class[i] = 1;
                }
            }
        }
    }

    let mut out = vec![0u8; w * h];
    for &i in &stack {
        out[i] = 255;
    }
    while let Some(i) = stack.pop() {
        let (x, y) = (i % w, i / w);
        for ny in y.saturating_sub(1)..=(y + 1).min(h - 1) {
            for nx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                let j = ny * w + nx;
                if class[j] == 1 && out[j] == 0 {
                    out[j] = 255;
                    stack.push(j);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `size` x `size` black RGBA image with a white square covering [lo, hi).
    fn square(size: usize, lo: usize, hi: usize) -> Vec<u8> {
        let mut img = vec![0u8; size * size * 4];
        for y in 0..size {
            for x in 0..size {
                let v = if (lo..hi).contains(&x) && (lo..hi).contains(&y) {
                    255
                } else {
                    0
                };
                img[(y * size + x) * 4..][..4].copy_from_slice(&[v, v, v, 255]);
            }
        }
        img
    }

    #[test]
    fn gray_uses_bt601_weights() {
        assert_eq!(
            to_gray(&[255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 0]),
            [76, 150, 29, 255]
        );
    }

    #[test]
    fn grayscale_keeps_alpha() {
        assert_eq!(grayscale(&[255, 0, 0, 7], 1, 1).unwrap(), [76, 76, 76, 7]);
    }

    #[test]
    fn reflect101_mirrors_without_repeating_the_edge() {
        let got: Vec<usize> = (-3..8).map(|i| reflect101(i, 5)).collect();
        assert_eq!(got, [3, 2, 1, 0, 1, 2, 3, 4, 3, 2, 1]);
        assert_eq!(reflect101(-2, 1), 0);
    }

    #[test]
    fn blur_keeps_flat_images_and_spreads_an_impulse() {
        assert_eq!(gaussian5(&[90; 36], 6, 6, 1), [90; 36]);

        let mut impulse = vec![0u8; 81];
        impulse[40] = 255;
        let out = gaussian5(&impulse, 9, 9, 1);
        // Centre weight is 6 * 6 / 256.
        assert_eq!(out[40], ((255 * 36 + 128) >> 8) as u8);
        assert_eq!(out[40 - 1], out[40 + 1]);
        assert_eq!(out[40 - 9], out[40 + 9]);
        assert_eq!(out[0], 0);
    }

    #[test]
    fn blur_treats_channels_independently() {
        let img: Vec<u8> = (0..16).flat_map(|_| [10, 20, 30, 40]).collect();
        assert_eq!(gaussian_blur(&img, 4, 4, 3).unwrap(), img);
    }

    #[test]
    fn canny_traces_the_square_outline() {
        let (size, lo, hi) = (32, 8, 24);
        let out = canny(&square(size, lo, hi), size as u32, size as u32, 50, 150).unwrap();
        let edge = |x: usize, y: usize| out[(y * size + x) * 4] == 255;

        // Every side of the square has an edge within a pixel of its boundary.
        for t in lo + 2..hi - 2 {
            assert!(edge(lo - 1, t) || edge(lo, t), "left side at y={t}");
            assert!(edge(hi - 1, t) || edge(hi, t), "right side at y={t}");
            assert!(edge(t, lo - 1) || edge(t, lo), "top side at x={t}");
            assert!(edge(t, hi - 1) || edge(t, hi), "bottom side at x={t}");
        }
        // Edges are thin: never two pixels side by side across a straight side.
        for t in lo + 2..hi - 2 {
            assert!(!(edge(lo - 1, t) && edge(lo, t)));
        }
        // Flat areas stay empty.
        for (x, y) in [(2, 2), (16, 16), (29, 29), (16, 2)] {
            assert!(!edge(x, y), "unexpected edge at ({x}, {y})");
        }
    }

    #[test]
    fn canny_high_threshold_above_max_gradient_finds_nothing() {
        let out = canny(&square(16, 4, 12), 16, 16, 2000, 2000).unwrap();
        assert!(out.as_chunks::<4>().0.iter().all(|p| p[0] == 0));
    }

    #[test]
    fn canny_handles_tiny_images() {
        for (w, h) in [(1, 1), (1, 5), (5, 1), (2, 2)] {
            let out = canny(&vec![128; w * h * 4], w as u32, h as u32, 50, 150).unwrap();
            assert_eq!(out.len(), w * h * 4);
        }
    }
}
