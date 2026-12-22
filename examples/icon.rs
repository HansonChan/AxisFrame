#[path = "../src/artwork.rs"]
mod artwork;
use image::{ImageFormat, RgbaImage};
use std::{fs, io::Cursor};

// Each pair is the standard and Retina representation of one logical size.
const SIZES: [(u32, [&[u8; 4]; 2]); 5] = [
    (16, [b"ic04", b"ic11"]),
    (32, [b"ic05", b"ic12"]),
    (128, [b"ic07", b"ic13"]),
    (256, [b"ic08", b"ic14"]),
    (512, [b"ic09", b"ic10"]),
];

fn chunk(tag: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let length = u32::try_from(data.len() + 8).unwrap().to_be_bytes();
    [tag.as_slice(), &length, data].concat()
}

fn small_icon(img: &RgbaImage) -> Vec<u8> {
    // ic04 and ic05 use planar ARGB with one literal RLE block per row.
    let mut data = b"ARGB".to_vec();
    for channel in [3, 0, 1, 2] {
        for row in img.rows() {
            data.push((img.width() - 1) as u8);
            data.extend(row.map(|pixel| pixel[channel]));
        }
    }
    // Leave a trailing pair so the macOS decoder consumes the last blue run.
    data.extend([0, 0]);
    data
}

fn app_icon() -> Vec<u8> {
    let mut body = Vec::new();
    for (base, tags) in SIZES {
        for (tag, scale) in tags.into_iter().zip([1, 2]) {
            let img = artwork::logo(base * scale);
            let data = match tag {
                b"ic04" | b"ic05" => small_icon(&img),
                _ => {
                    let mut png = Cursor::new(Vec::new());
                    img.write_to(&mut png, ImageFormat::Png).unwrap();
                    png.into_inner()
                }
            };
            body.extend(chunk(tag, &data));
        }
    }
    chunk(b"icns", &body)
}

fn main() {
    fs::write("target/AxisFrame.icns", app_icon()).unwrap();
}

#[test]
#[cfg(target_os = "macos")]
fn macos_decodes_all_ten_icons_without_pixel_changes() {
    let dir = std::env::temp_dir().join(format!("axisframe-icns-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let source = dir.join("app.icns");
    fs::write(&source, app_icon()).unwrap();
    assert!(
        std::process::Command::new("iconutil")
            .args(["-c", "iconset"])
            .arg(&source)
            .status()
            .unwrap()
            .success()
    );
    for (base, _) in SIZES {
        for (scale, suffix) in [(1, ""), (2, "@2x")] {
            let path = dir.join(format!("app.iconset/icon_{base}x{base}{suffix}.png"));
            let decoded = image::open(&path).unwrap().into_rgba8();
            assert!(
                decoded == artwork::logo(base * scale),
                "pixel mismatch at {}",
                path.display()
            );
        }
    }
    fs::remove_dir_all(dir).unwrap();
}
