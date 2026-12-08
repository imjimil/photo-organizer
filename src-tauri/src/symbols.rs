//! The Mac's own icons: SF Symbols drawn by AppKit, so the app's glyphs are the ones Finder and Photos use. Each
//! comes back as a PNG data URL that the web view uses as a mask, so it still takes the text color.
use std::collections::HashMap;

/// `names` are SF Symbol names; a name this macOS does not have is left out (the app falls back to its own).
/// Empty on other systems.
#[tauri::command(async)]
pub fn symbols(names: Vec<String>) -> HashMap<String, String> {
    #[cfg(target_os = "macos")]
    return names.into_iter().filter_map(|n| mac::render(&n).map(|png| (n, png))).collect();
    #[cfg(not(target_os = "macos"))]
    {
        drop(names);
        HashMap::new()
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use objc2::AllocAnyThread;
    use objc2_app_kit::{
        NSBitmapImageFileType, NSBitmapImageRep, NSDeviceRGBColorSpace, NSFontWeightRegular, NSGraphicsContext, NSImage, NSImageSymbolConfiguration,
    };
    use objc2_foundation::{NSDataBase64EncodingOptions, NSDictionary, NSPoint, NSRect, NSSize, NSString};

    /// The square every icon is drawn on: the 16 px the app shows icons at.
    const BOX: f64 = 16.0;
    /// Pixels per point, so icons stay sharp on any display and at the larger sizes some buttons use.
    const SCALE: f64 = 3.0;
    /// The size macOS gives sidebar and toolbar symbols.
    const POINT_SIZE: f64 = 13.0;

    pub(super) fn render(name: &str) -> Option<String> {
        let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(&NSString::from_str(name), None)?;
        let config = NSImageSymbolConfiguration::configurationWithPointSize_weight(POINT_SIZE, unsafe { NSFontWeightRegular });
        let image = image.imageWithSymbolConfiguration(&config)?;
        // Every symbol on the same 16 pt square, centered at its natural size (shrunk only if it would not fit), so
        // the web view can scale them all alike and a plus stays smaller than a photo.
        let size = image.size();
        let fit = (BOX / size.width).min(BOX / size.height).min(1.0);
        let (w, h) = (size.width * fit, size.height * fit);
        let px = (BOX * SCALE) as isize;
        let rep = unsafe {
            NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
                NSBitmapImageRep::alloc(),
                std::ptr::null_mut(),
                px,
                px,
                8,
                4,
                true,
                false,
                NSDeviceRGBColorSpace,
                0,
                0,
            )
        }?;
        rep.setSize(NSSize::new(BOX, BOX)); // in points, so drawing in points fills the 3x pixels
        let ctx = NSGraphicsContext::graphicsContextWithBitmapImageRep(&rep)?;
        NSGraphicsContext::saveGraphicsState_class();
        NSGraphicsContext::setCurrentContext(Some(&ctx));
        image.drawInRect(NSRect::new(NSPoint::new((BOX - w) / 2.0, (BOX - h) / 2.0), NSSize::new(w, h)));
        ctx.flushGraphics();
        NSGraphicsContext::restoreGraphicsState_class();
        let png = unsafe { rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) }?;
        let b64 = png.base64EncodedStringWithOptions(NSDataBase64EncodingOptions::empty());
        Some(format!("data:image/png;base64,{b64}"))
    }

    #[cfg(test)]
    mod tests {
        #[test]
        fn draws_system_symbols_and_skips_unknown_names() {
            let png = super::render("gearshape").expect("a symbol every supported macOS has");
            assert!(png.starts_with("data:image/png;base64,") && png.len() > 200);
            assert_eq!(super::render("no.such.symbol"), None);
            if let Some(dir) = std::env::var_os("OPAL_SYMBOL_DUMP") {
                for n in ["gearshape", "heart", "plus", "photo.on.rectangle", "folder", "magnifyingglass"] {
                    let b64 = super::render(n).unwrap().split_once(',').unwrap().1.to_string();
                    std::fs::write(std::path::Path::new(&dir).join(format!("{n}.b64")), b64).unwrap();
                }
            }
        }
    }
}
