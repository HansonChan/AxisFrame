// The header, standalone process and macOS iconset share these exact source pixels.
// AppKit handles the system mask. A second inset here produces a tile inside a tile.
use image::{
    RgbaImage,
    imageops::{FilterType, resize},
};

pub fn logo(size: u32) -> RgbaImage {
    let art = image::load_from_memory(include_bytes!("../assets/axisframe-official-logo.png"))
        .expect("official AxisFrame PNG")
        .into_rgba8();
    resize(&art, size, size, FilterType::Lanczos3)
}
