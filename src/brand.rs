// Opt-in QA readback of the actual running process image, after eframe's first update.
#[cfg(target_os = "macos")]
pub fn capture_app_icon() {
    use objc2_app_kit::NSApplication;
    use objc2_foundation::MainThreadMarker;
    let Some(path) = std::env::var_os("AXISFRAME_ICON_CAPTURE") else {
        return;
    };
    let Some(thread) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(thread);
    if let Some(tiff) = app
        .applicationIconImage()
        .and_then(|image| image.TIFFRepresentation())
    {
        if let Err(err) = std::fs::write(path, tiff.to_vec()) {
            eprintln!("Could not save application icon: {err}");
        }
    } else {
        eprintln!("No application image provided by AppKit");
    }
}

use eframe::egui::IconData;
use std::path::Path;

fn has_bundle_icon(exe: &Path) -> bool {
    let Some(contents) = exe.parent().and_then(Path::parent) else {
        return false;
    };
    cfg!(target_os = "macos")
        && contents.ends_with("Contents")
        && contents.join("Resources/AxisFrame.icns").is_file()
}

/// An absent viewport icon makes eframe overwrite the app icon with its own.
/// The empty IconData explicitly keeps the OS icon instead. A bare executable
/// has no bundle, so provide the same artwork directly for cargo run.
pub fn viewport_icon(exe: Option<&Path>) -> IconData {
    if exe.is_some_and(has_bundle_icon) {
        return IconData::default();
    }
    let img = crate::artwork::logo(512);
    IconData {
        width: img.width(),
        height: img.height(),
        rgba: img.into_raw(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_window_always_configures_an_icon() {
        let options = crate::native_options(None);
        let icon = options
            .viewport
            .icon
            .expect("must not use the eframe fallback");
        assert_eq!((icon.width, icon.height), (512, 512));
        assert_eq!(icon.rgba, crate::artwork::logo(512).into_raw());
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn packaged_window_keeps_the_system_icon() {
        let tmp = std::env::temp_dir().join(format!("axisframe-icon-test-{}", std::process::id()));
        let bundle = tmp.join("AxisFrame 2.0.app/Contents");
        let exe = bundle.join("MacOS/axisframe-studio");
        let dir = bundle.join("Resources");
        std::fs::create_dir_all(&dir).unwrap();
        assert!(!has_bundle_icon(&exe));
        std::fs::write(dir.join("AxisFrame.icns"), b"test").unwrap();
        let icon = crate::native_options(Some(&exe)).viewport.icon.unwrap();
        assert_eq!(*icon, IconData::default());
        std::fs::remove_dir_all(tmp).unwrap();
    }
}
