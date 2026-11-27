// The same filters as image-wx, but on top of opencv-no-c, a pure-Rust port of OpenCV.
// It needs `std`, so unlike image-wx this crate is a normal `std` crate built for
// wasm32-unknown-unknown; see build.sh for how the result still loads on iOS.
use cv_core::{BorderType, Mat, Size};
use cv_imgproc::{
    canny as cv_canny, cvt_color, gaussian_blur as cv_gaussian_blur, ColorConversion,
};
use wasm_bindgen::prelude::*;

/// RGBA -> RGBA where every pixel holds its luma, so the result can go straight into
/// `putImageData`. Alpha is kept. `cvtColor(src, dst, COLOR_RGBA2GRAY)`.
#[wasm_bindgen]
pub fn grayscale(rgba: &[u8], width: u32, height: u32) -> Result<Vec<u8>, JsError> {
    let gray =
        cvt_color(&rgba_mat(rgba, width, height)?, ColorConversion::Rgba2Gray).map_err(cv_err)?;
    let gray: Vec<u8> = gray.to_vec().map_err(cv_err)?;
    Ok(gray
        .iter()
        .zip(rgba.as_chunks::<4>().0)
        .flat_map(|(&y, px)| [y, y, y, px[3]])
        .collect())
}

/// `GaussianBlur(src, dst, Size(5, 5), 0)` on every RGBA channel, applied `passes` times.
#[wasm_bindgen]
pub fn gaussian_blur(
    rgba: &[u8],
    width: u32,
    height: u32,
    passes: u32,
) -> Result<Vec<u8>, JsError> {
    let mut img = rgba_mat(rgba, width, height)?;
    for _ in 0..passes {
        img = cv_gaussian_blur(&img, Size::new(5, 5), 0.0, 0.0, BorderType::Reflect101)
            .map_err(cv_err)?;
    }
    img.to_vec().map_err(cv_err)
}

/// Grayscale, one 5x5 Gaussian pass, then `Canny(blurred, edges, low, high, 3, true)`.
/// Returns RGBA with white edges on black.
#[wasm_bindgen]
pub fn canny(
    rgba: &[u8],
    width: u32,
    height: u32,
    low: u32,
    high: u32,
) -> Result<Vec<u8>, JsError> {
    let gray =
        cvt_color(&rgba_mat(rgba, width, height)?, ColorConversion::Rgba2Gray).map_err(cv_err)?;
    let blurred = cv_gaussian_blur(&gray, Size::new(5, 5), 0.0, 0.0, BorderType::Reflect101)
        .map_err(cv_err)?;
    let edges = cv_canny(&blurred, low as f64, high as f64, 3, true).map_err(cv_err)?;
    let edges: Vec<u8> = edges.to_vec().map_err(cv_err)?;
    Ok(edges.iter().flat_map(|&e| [e, e, e, 255]).collect())
}

fn rgba_mat(rgba: &[u8], width: u32, height: u32) -> Result<Mat, JsError> {
    if (width as usize)
        .checked_mul(height as usize)
        .and_then(|n| n.checked_mul(4))
        != Some(rgba.len())
    {
        return Err(JsError::new("rgba length must be width * height * 4"));
    }
    Mat::from_vec(height as i32, width as i32, 4, rgba).map_err(cv_err)
}

fn cv_err(e: cv_core::Error) -> JsError {
    JsError::new(&e.to_string())
}
