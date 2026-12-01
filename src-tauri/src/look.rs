//! How the window should look on this machine: whether Windows 11's Mica backdrop is available, and the
//! user's accent colour (web views don't expose the system accent on Windows).
use serde::Serialize;

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowLook {
    /// Mica is drawn behind the window (Windows 11). When false the page paints its own background.
    mica: bool,
    /// Accent for light surfaces, as `#rrggbb`.
    accent: Option<String>,
    /// The lighter accent Windows uses on dark surfaces.
    accent_dark: Option<String>,
}

#[cfg(windows)]
fn read() -> WindowLook {
    use windows::UI::ViewManagement::{UIColorType, UISettings};
    // Windows 11 is build 22000 and later; Mica does not exist before it.
    const WIN11: u32 = 22000;
    let ui = UISettings::new().ok();
    let color = |kind: UIColorType| {
        let c = ui.as_ref()?.GetColorValue(kind).ok()?;
        Some(format!("#{:02x}{:02x}{:02x}", c.R, c.G, c.B))
    };
    WindowLook {
        mica: windows_version::OsVersion::current().build >= WIN11,
        accent: color(UIColorType::Accent),
        accent_dark: color(UIColorType::AccentLight2),
    }
}

#[cfg(not(windows))]
fn read() -> WindowLook {
    WindowLook::default()
}

#[tauri::command]
pub fn window_look() -> WindowLook {
    read()
}
