//! Share: the system's share picker (AirDrop, Mail, Messages… on the Mac; Nearby Sharing, Mail… on Windows) for
//! copies of photos staged in the cache. Staged folders are named by the second they were made and swept after
//! a day.
use std::path::{Path, PathBuf};

/// How long staged copies are kept: long enough for a slow AirDrop or a Mail draft to read them.
const KEEP_SECS: u64 = 24 * 3600;

/// Unix seconds now.
pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Where to stage copies for one share made at `now` (Unix seconds).
pub fn stage_dir(cache: &Path, now: u64) -> PathBuf {
    cache.join("share").join(now.to_string())
}

/// Removes staged folders older than a day. Anything else in the folder is left alone.
pub fn sweep(cache: &Path, now: u64) {
    let Ok(entries) = std::fs::read_dir(cache.join("share")) else { return };
    for e in entries.flatten() {
        let made = e.file_name().to_str().and_then(|n| n.parse::<u64>().ok());
        if made.is_some_and(|t| t + KEEP_SECS < now) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_staged_folders_go_and_todays_stay() {
        let dir = tempfile::tempdir().unwrap();
        let now = 1_800_000_000;
        for at in [now - 2 * KEEP_SECS, now - 3600, now] {
            std::fs::create_dir_all(stage_dir(dir.path(), at)).unwrap();
            std::fs::write(stage_dir(dir.path(), at).join("IMG_1.jpg"), b"x").unwrap();
        }
        std::fs::create_dir_all(dir.path().join("share/notes")).unwrap();
        sweep(dir.path(), now);
        let mut left: Vec<String> = std::fs::read_dir(dir.path().join("share")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        left.sort();
        assert_eq!(left, [(now - 3600).to_string(), now.to_string(), "notes".to_string()]);
    }
}

/// Where the share button is, in the web view's CSS pixels: the picker points at it.
#[derive(Clone, Copy, serde::Deserialize)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // Windows places its share sheet itself
pub struct Anchor {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// Opens the Mac share picker for `files`, pointing at `anchor`.
#[cfg(target_os = "macos")]
pub fn show(window: &tauri::WebviewWindow, files: Vec<PathBuf>, anchor: Anchor) -> Result<(), String> {
    let view = window.ns_view().map_err(|e| e.to_string())? as usize;
    window.run_on_main_thread(move || {
        use objc2::rc::Retained;
        use objc2::runtime::AnyObject;
        use objc2::{AnyThread as _, MainThreadMarker};
        use objc2_app_kit::{NSSharingServicePicker, NSView};
        use objc2_foundation::{NSArray, NSPoint, NSRect, NSRectEdge, NSSize, NSString, NSURL};
        if MainThreadMarker::new().is_none() {
            return; // AppKit UI only on the main thread
        }
        // SAFETY: Tauri gives the window's content view, alive while the window is.
        let view: &NSView = unsafe { &*(view as *const NSView) };
        let items: Vec<Retained<AnyObject>> = files.iter().map(|p| Retained::into_super(Retained::into_super(NSURL::fileURLWithPath(&NSString::from_str(&p.to_string_lossy()))))).collect();
        let items = NSArray::from_retained_slice(&items);
        // SAFETY: the items are file URLs, which the picker takes.
        let picker = unsafe { NSSharingServicePicker::initWithItems(NSSharingServicePicker::alloc(), &items) };
        let height = view.bounds().size.height;
        let y = if view.isFlipped() { anchor.y } else { height - anchor.y - anchor.h };
        let rect = NSRect::new(NSPoint::new(anchor.x, y), NSSize::new(anchor.w, anchor.h));
        picker.showRelativeToRect_ofView_preferredEdge(rect, view, NSRectEdge::MinY);
        // Kept until the next share, so it outlives its menu.
        PICKER.with(|p| *p.borrow_mut() = Some(picker));
    })
    .map_err(|e| e.to_string())
}

#[cfg(target_os = "macos")]
thread_local! {
    static PICKER: std::cell::RefCell<Option<objc2::rc::Retained<objc2_app_kit::NSSharingServicePicker>>> = const { std::cell::RefCell::new(None) };
}

/// Opens the Windows share sheet for `files`. Windows places it itself, so `anchor` isn't needed.
#[cfg(windows)]
pub fn show(window: &tauri::WebviewWindow, files: Vec<PathBuf>, _anchor: Anchor) -> Result<(), String> {
    use windows::core::{AgileReference, Interface, HSTRING};
    use windows::Storage::{IStorageItem, StorageFile};
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
    // The files are looked up on a COM thread of their own, so the window's thread never waits on them; agile
    // references carry them back.
    let items: Vec<AgileReference<IStorageItem>> = std::thread::spawn(move || -> windows::core::Result<Vec<AgileReference<IStorageItem>>> {
        // SAFETY: this thread is ours; MTA is what WinRT's async file calls want.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        files.iter().map(|p| AgileReference::new(&StorageFile::GetFileFromPathAsync(&HSTRING::from(p.as_os_str()))?.get()?.cast::<IStorageItem>()?)).collect()
    })
    .join()
    .map_err(|_| "Opal couldn’t prepare the photos to share".to_string())?
    .map_err(|e| e.message())?;
    let hwnd = window.hwnd().map_err(|e| e.to_string())?.0 as usize;
    window.run_on_main_thread(move || {
        if let Err(e) = open_windows_share(hwnd, items) {
            tracing::warn!("share: {e}");
        }
    })
    .map_err(|e| e.to_string())
}

#[cfg(windows)]
fn open_windows_share(hwnd: usize, items: Vec<windows::core::AgileReference<windows::Storage::IStorageItem>>) -> windows::core::Result<()> {
    use windows::ApplicationModel::DataTransfer::{DataRequestedEventArgs, DataTransferManager};
    use windows::core::HSTRING;
    use windows_collections::IIterable;
    use windows::Foundation::TypedEventHandler;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Shell::IDataTransferManagerInterop;
    let hwnd = HWND(hwnd as _);
    let interop = windows::core::factory::<DataTransferManager, IDataTransferManagerInterop>()?;
    // SAFETY: `hwnd` is this app's live window, and this runs on its thread.
    let manager: DataTransferManager = unsafe { interop.GetForWindow(hwnd)? };
    // One handler at a time: the last share's is replaced.
    if let Some(token) = TOKEN.with(|t| t.take()) {
        let _ = manager.RemoveDataRequested(token);
    }
    let count = items.len();
    let token = manager.DataRequested(&TypedEventHandler::<DataTransferManager, DataRequestedEventArgs>::new(move |_, args| {
        let Some(args) = args.as_ref() else { return Ok(()) };
        let data = args.Request()?.Data()?;
        data.Properties()?.SetTitle(&HSTRING::from(if count == 1 { "1 photo".to_string() } else { format!("{count} photos") }))?;
        let files: IIterable<windows::Storage::IStorageItem> = items.iter().map(|r| r.resolve().map(Some)).collect::<windows::core::Result<Vec<_>>>()?.into();
        data.SetStorageItemsReadOnly(&files)
    }))?;
    TOKEN.with(|t| t.set(Some(token)));
    // SAFETY: as above.
    unsafe { interop.ShowShareUIForWindow(hwnd) }
}

#[cfg(windows)]
thread_local! {
    static TOKEN: std::cell::Cell<Option<i64>> = const { std::cell::Cell::new(None) };
}

/// Linux has no system share sheet to hand files to.
#[cfg(not(any(target_os = "macos", windows)))]
pub fn show(_window: &tauri::WebviewWindow, _files: Vec<PathBuf>, _anchor: Anchor) -> Result<(), String> {
    Err("Sharing isn't available on Linux. Export the photos instead.".into())
}
