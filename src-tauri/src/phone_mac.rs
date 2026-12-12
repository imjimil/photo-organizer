//! iPhones, iPads and cameras over USB on the Mac, through ImageCaptureCore. Everything ImageCaptureCore is
//! touched on the main thread (its callbacks arrive there); the import thread asks for each step and waits.
use std::cell::RefCell;
use std::collections::HashSet;
use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{define_class, msg_send, AnyThread};
use objc2_foundation::{NSArray, NSDictionary, NSError, NSString, NSURL};
use objc2_image_capture_core::{
    ICCameraDevice, ICCameraDeviceDelegate, ICCameraFile, ICCameraItem, ICDevice, ICDeviceBrowser, ICDeviceBrowserDelegate, ICDeviceDelegate, ICDeviceLocationTypeMask, ICDeviceTypeMask, ICDownloadsDirectoryURL,
};
use opal_core::library::CancelToken;
use tauri::AppHandle;

use crate::phone::{Phone, Staged};

define_class!(
    /// Receives ImageCaptureCore's messages. Opal reads state when it needs it, so they're all no-ops; the ones
    /// the protocols require are here because the framework may send them without asking.
    #[unsafe(super(NSObject))]
    #[name = "OpalCameraDelegate"]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl ICDeviceBrowserDelegate for Delegate {
        #[unsafe(method(deviceBrowser:didAddDevice:moreComing:))]
        fn added(&self, _b: &ICDeviceBrowser, _d: &ICDevice, _more: bool) {}
        #[unsafe(method(deviceBrowser:didRemoveDevice:moreGoing:))]
        fn removed(&self, _b: &ICDeviceBrowser, _d: &ICDevice, _more: bool) {}
    }

    unsafe impl ICDeviceDelegate for Delegate {
        #[unsafe(method(device:didCloseSessionWithError:))]
        fn closed(&self, _d: &ICDevice, _e: Option<&NSError>) {}
        #[unsafe(method(didRemoveDevice:))]
        fn gone(&self, _d: &ICDevice) {}
        #[unsafe(method(device:didOpenSessionWithError:))]
        fn opened(&self, _d: &ICDevice, _e: Option<&NSError>) {}
    }

    unsafe impl ICCameraDeviceDelegate for Delegate {
        #[unsafe(method(cameraDevice:didAddItems:))]
        fn items_added(&self, _c: &ICCameraDevice, _i: &NSArray<ICCameraItem>) {}
        #[unsafe(method(cameraDevice:didRemoveItems:))]
        fn items_removed(&self, _c: &ICCameraDevice, _i: &NSArray<ICCameraItem>) {}
        #[unsafe(method(cameraDevice:didReceiveThumbnail:forItem:error:))]
        fn thumbnail(&self, _c: &ICCameraDevice, _t: *const AnyObject, _i: &ICCameraItem, _e: Option<&NSError>) {}
        #[unsafe(method(cameraDevice:didReceiveMetadata:forItem:error:))]
        fn metadata(&self, _c: &ICCameraDevice, _m: Option<&NSDictionary>, _i: &ICCameraItem, _e: Option<&NSError>) {}
        #[unsafe(method(cameraDevice:didRenameItems:))]
        fn renamed(&self, _c: &ICCameraDevice, _i: &NSArray<ICCameraItem>) {}
        #[unsafe(method(cameraDeviceDidChangeCapability:))]
        fn capability(&self, _c: &ICCameraDevice) {}
        #[unsafe(method(cameraDevice:didReceivePTPEvent:))]
        fn ptp(&self, _c: &ICCameraDevice, _d: *const AnyObject) {}
        #[unsafe(method(deviceDidBecomeReadyWithCompleteContentCatalog:))]
        fn ready(&self, _c: &ICCameraDevice) {}
        #[unsafe(method(cameraDeviceDidRemoveAccessRestriction:))]
        fn unlocked(&self, _d: &ICDevice) {}
        #[unsafe(method(cameraDeviceDidEnableAccessRestriction:))]
        fn locked(&self, _d: &ICDevice) {}
    }
);

impl Delegate {
    fn new() -> Retained<Self> {
        let this = Self::alloc().set_ivars(());
        // SAFETY: NSObject's init on a freshly allocated object.
        unsafe { msg_send![super(this), init] }
    }
}

/// What lives on the main thread: the browser (kept running once started, so devices stay listed), its
/// delegate (ImageCaptureCore holds delegates weakly), and the files of the device being imported.
struct Main {
    browser: Retained<ICDeviceBrowser>,
    delegate: Retained<Delegate>,
    files: Vec<Retained<ICCameraFile>>,
}

thread_local! {
    static MAIN: RefCell<Option<Main>> = const { RefCell::new(None) };
}

/// Runs `f` on the main thread and waits for its answer.
fn on_main<R: Send + 'static>(app: &AppHandle, f: impl FnOnce(&mut Main) -> R + Send + 'static) -> Result<R, String> {
    let (tx, rx) = mpsc::channel();
    app.run_on_main_thread(move || {
        // A panic here would abort the app (the main thread can't unwind into the event loop): it's an error instead.
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            MAIN.with(|m| {
                let mut m = m.borrow_mut();
                let main = m.get_or_insert_with(|| {
                    let delegate = Delegate::new();
                    // SAFETY: plain ImageCaptureCore calls on the main thread; the delegate is kept alive in MAIN.
                    let browser = unsafe {
                        let b = ICDeviceBrowser::new();
                        b.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
                        b.setBrowsedDeviceTypeMask(ICDeviceTypeMask(ICDeviceTypeMask::Camera.0 | ICDeviceLocationTypeMask::Local.0));
                        b.start();
                        b
                    };
                    Main { browser, delegate, files: Vec::new() }
                });
                f(main)
            })
        }));
        let _ = tx.send(r.map_err(|_| "Opal couldn't talk to the phone. Try again.".to_string()));
    })
    .map_err(|e| e.to_string())?;
    rx.recv_timeout(Duration::from_secs(30)).map_err(|_| "The Mac didn't answer in time. Try again.".to_string())?
}

fn camera(m: &Main, id: &str) -> Option<Retained<ICCameraDevice>> {
    // SAFETY: reading the browser's device list on the main thread.
    let devices = unsafe { m.browser.devices() }?;
    devices.iter().find(|d| unsafe { d.UUIDString() }.is_some_and(|u| u.to_string() == id)).and_then(|d| d.downcast::<ICCameraDevice>().ok())
}

pub fn list(app: &AppHandle) -> Result<Vec<Phone>, String> {
    let fresh = on_main(app, |m| m.files.is_empty() && unsafe { m.browser.devices() }.is_none_or(|d| d.is_empty()))?;
    if fresh {
        // A browser just started finds what's plugged in within a moment.
        std::thread::sleep(Duration::from_millis(1200));
    }
    on_main(app, |m| {
        let devices = unsafe { m.browser.devices() }.map(|d| d.to_vec()).unwrap_or_default();
        devices
            .iter()
            .filter(|d| d.downcast_ref::<ICCameraDevice>().is_some())
            .filter_map(|d| unsafe { Some(Phone { id: d.UUIDString()?.to_string(), name: d.name()?.to_string() }) })
            .collect()
    })
}

/// A phone file's identity across imports: its name, size and date, so a second import skips it before copying.
fn key(f: &ICCameraFile) -> String {
    // SAFETY: property reads on the main thread.
    unsafe {
        let name = f.name().map(|n| n.to_string()).unwrap_or_default();
        let when = f.creationDate().map_or(0.0, |d| d.timeIntervalSince1970());
        format!("phone:{name}:{}:{when:.0}", f.fileSize())
    }
}

/// Opens a session on the camera and waits until it has listed its photos (a locked iPhone, or one that hasn't
/// trusted this Mac, keeps them hidden until it's unlocked).
fn open(app: &AppHandle, id: &str, cancel: &CancelToken) -> Result<(), String> {
    let gone = || "The phone was disconnected. Connect it, unlock it, and try again.".to_string();
    // Open a session; the answer comes to the completion block.
    let (tx, rx) = mpsc::channel::<Option<String>>();
    let id_ = id.to_string();
    let opened = on_main(app, move |m| {
        let Some(cam) = camera(m, &id_) else { return false };
        let tx = std::sync::Mutex::new(tx);
        let done = RcBlock::new(move |err: *mut NSError| {
            // SAFETY: the framework passes a valid error or null.
            let why = unsafe { err.as_ref() }.map(|e| e.localizedDescription().to_string());
            let _ = tx.lock().map(|t| t.send(why));
        });
        // SAFETY: main thread; the delegate outlives the session (kept in MAIN).
        unsafe {
            cam.setDelegate(Some(ProtocolObject::from_ref(&*m.delegate)));
            if cam.hasOpenSession() {
                done.call((std::ptr::null_mut(),));
            } else {
                cam.requestOpenSessionWithOptions_completion(None, &done);
            }
        }
        true
    })?;
    if !opened {
        return Err(gone());
    }
    if let Ok(Some(why)) = rx.recv_timeout(Duration::from_secs(60)) {
        return Err(format!("Couldn't open the phone: {why}"));
    }
    // Wait for the list of photos. A locked iPhone, or one that hasn't trusted this Mac, keeps it hidden.
    let started = Instant::now();
    loop {
        if cancel.is_cancelled() {
            return Err("stopped".into());
        }
        let id_ = id.to_string();
        let state = on_main(app, move |m| camera(m, &id_).map(|c| unsafe { (c.contentCatalogPercentCompleted(), c.isAccessRestrictedAppleDevice()) }))?;
        match state {
            None => return Err(gone()),
            Some((100, false)) => break,
            Some((_, true)) if started.elapsed() > Duration::from_secs(90) => return Err("Unlock the iPhone and tap Trust, then import again.".into()),
            Some(_) if started.elapsed() > Duration::from_secs(600) => return Err("The phone took too long to list its photos.".into()),
            _ => std::thread::sleep(Duration::from_millis(300)),
        }
    }
    Ok(())
}

/// How many photos and videos the phone holds, their size, and how many an earlier import already brought in.
pub fn survey(app: &AppHandle, id: &str, known: &HashSet<String>, cancel: &CancelToken) -> Result<(usize, u64, usize), String> {
    open(app, id, cancel)?;
    let (known, id_) = (known.clone(), id.to_string());
    on_main(app, move |m| {
        let files: Vec<Retained<ICCameraFile>> = camera(m, &id_)
            .and_then(|c| unsafe { c.mediaFiles() })
            .map(|a| a.to_vec().into_iter().filter_map(|i| i.downcast::<ICCameraFile>().ok()).collect())
            .unwrap_or_default();
        // SAFETY: property reads on the main thread.
        let bytes = files.iter().map(|f| unsafe { f.fileSize() }.max(0) as u64).sum();
        (files.len(), bytes, files.iter().filter(|f| known.contains(&key(f))).count())
    })
}

pub fn download(
    app: &AppHandle,
    id: &str,
    dir: &Path,
    cancel: &CancelToken,
    progress: &(dyn Fn(usize, usize) + Sync),
    known: &HashSet<String>,
    batch: &mut dyn FnMut(Vec<Staged>) -> Result<(), String>,
) -> Result<usize, String> {
    open(app, id, cancel)?;
    let gone = || "The phone was disconnected. Connect it, unlock it, and try again.".to_string();
    // Its photos and videos, minus those an earlier import already brought in.
    let known = known.clone();
    let id_ = id.to_string();
    let (keys, skipped) = on_main(app, move |m| {
        let files: Vec<Retained<ICCameraFile>> = camera(m, &id_)
            .and_then(|c| unsafe { c.mediaFiles() })
            .map(|a| a.to_vec().into_iter().filter_map(|i| i.downcast::<ICCameraFile>().ok()).collect())
            .unwrap_or_default();
        let all = files.len();
        m.files = files.into_iter().filter(|f| !known.contains(&key(f))).collect();
        (m.files.iter().map(|f| key(f)).collect::<Vec<_>>(), all - m.files.len())
    })?;
    let total = keys.len();
    let url = NSString::from_str(&dir.to_string_lossy()).to_string();
    let mut staged: Vec<Staged> = Vec::new();
    let mut bytes = 0u64;
    for (i, k) in keys.into_iter().enumerate() {
        if cancel.is_cancelled() {
            break;
        }
        progress(i, total);
        let (tx, rx) = mpsc::channel::<Result<String, String>>();
        let url = url.clone();
        on_main(app, move |m| {
            let Some(file) = m.files.get(i).cloned() else { return };
            let tx = std::sync::Mutex::new(tx);
            let done = RcBlock::new(move |name: *mut NSString, err: *mut NSError| {
                // SAFETY: the framework passes a valid name and error, or null.
                let r = match unsafe { (name.as_ref(), err.as_ref()) } {
                    (_, Some(e)) => Err(e.localizedDescription().to_string()),
                    (Some(n), None) => Ok(n.to_string()),
                    (None, None) => Err("no file came back".into()),
                };
                let _ = tx.lock().map(|t| t.send(r));
            });
            let folder = NSURL::fileURLWithPath_isDirectory(&NSString::from_str(&url), true);
            // SAFETY: the options are the documented key with an NSURL; main thread.
            unsafe {
                let options = NSDictionary::from_retained_objects(&[ICDownloadsDirectoryURL], &[Retained::into_super(Retained::into_super(folder))]);
                let _ = file.requestDownloadWithOptions_completion(Some(&options), &done);
            }
        })?;
        match rx.recv_timeout(Duration::from_secs(600)) {
            Ok(Ok(name)) => {
                let path = dir.join(&name);
                bytes += path.metadata().map(|m| m.len()).unwrap_or(0);
                staged.push(Staged { key: Some(k), path });
            }
            Ok(Err(why)) => tracing::warn!("a phone file didn't copy: {why}"),
            Err(_) => return Err(gone()),
        }
        // Filed in batches, so the staging folder never holds the whole phone.
        if staged.len() >= 100 || bytes >= 2 << 30 {
            batch(std::mem::take(&mut staged))?;
            bytes = 0;
        }
    }
    batch(staged)?;
    progress(total, total);
    let _ = on_main(app, |m| m.files.clear());
    Ok(skipped)
}
