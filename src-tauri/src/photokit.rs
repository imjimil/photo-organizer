//! Apple Photos (Mac): originals out of the Photos library through PhotoKit, downloaded from iCloud as needed.
//! The caller imports them like a camera card. Favorites and albums come along; keywords and people's names have no
//! API to read them, so they stay in Photos.
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, UNIX_EPOCH};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2_foundation::{NSError, NSString, NSURL};
use objc2_photos::{
    PHAccessLevel, PHAsset, PHAssetCollection, PHAssetCollectionSubtype, PHAssetCollectionType, PHAssetResource, PHAssetResourceManager, PHAssetResourceRequestOptions,
    PHAssetResourceType, PHAuthorizationStatus, PHFetchResult, PHPhotoLibrary,
};

/// Asks for access to the Photos library (the system asks the user the first time).
pub fn authorize() -> Result<(), String> {
    let level = PHAccessLevel::ReadWrite;
    let mut status = unsafe { PHPhotoLibrary::authorizationStatusForAccessLevel(level) };
    if status == PHAuthorizationStatus::NotDetermined {
        let (tx, rx) = mpsc::channel();
        let answer = RcBlock::new(move |s: PHAuthorizationStatus| {
            let _ = tx.send(s);
        });
        unsafe { PHPhotoLibrary::requestAuthorizationForAccessLevel_handler(level, &answer) };
        status = rx.recv().map_err(|_| "Photos didn't answer")?;
    }
    match status {
        PHAuthorizationStatus::Authorized | PHAuthorizationStatus::Limited => Ok(()),
        _ => Err("Opal isn't allowed to see your Photos library. Turn it on in System Settings ▸ Privacy & Security ▸ Photos.".into()),
    }
}

/// Every photo and video in the library.
pub fn assets() -> Retained<PHFetchResult<PHAsset>> {
    unsafe { PHAsset::fetchAssetsWithOptions(None) }
}

/// One asset written out: its original (and a Live Photo's video beside it, same name), its Photos id, a favorite?
pub struct Exported {
    pub id: String,
    pub files: Vec<PathBuf>,
    pub favorite: bool,
}

/// Writes `asset`'s original into a new folder `dir`, downloading it from iCloud if it isn't on this Mac. The files
/// get the photo's date in Photos as their modification time (a fallback for photos with none of their own).
pub fn export(asset: &PHAsset, dir: &Path, stop: &dyn Fn() -> bool) -> Result<Exported, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let resources = unsafe { PHAssetResource::assetResourcesForAsset(asset) };
    let kinds = |t: PHAssetResourceType| resources.iter().find(|r| unsafe { r.r#type() } == t);
    let main = kinds(PHAssetResourceType::Photo).or_else(|| kinds(PHAssetResourceType::Video)).ok_or("no original in Photos")?;
    let name = unsafe { main.originalFilename() }.to_string();
    let mut files = vec![dir.join(&name)];
    write(&main, &files[0], stop)?;
    // A Live Photo's motion: named like the still, so the library pairs them.
    if let Some(motion) = kinds(PHAssetResourceType::PairedVideo) {
        let stem = Path::new(&name).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or(name.clone());
        let path = dir.join(format!("{stem}.MOV"));
        write(&motion, &path, stop)?;
        files.push(path);
    }
    if let Some(date) = unsafe { asset.creationDate() } {
        let t = UNIX_EPOCH + Duration::from_secs_f64(date.timeIntervalSince1970().max(0.0));
        for f in &files {
            let _ = std::fs::File::options().write(true).open(f).and_then(|f| f.set_modified(t));
        }
    }
    Ok(Exported { id: id(asset), files, favorite: unsafe { asset.isFavorite() } })
}

/// Photos' own id for an item, the same across runs.
pub fn id(asset: &PHAsset) -> String {
    unsafe { asset.localIdentifier() }.to_string()
}

/// Waits for Photos to finish (an iCloud download can take long), giving up when `stop` says so.
fn write(resource: &PHAssetResource, to: &Path, stop: &dyn Fn() -> bool) -> Result<(), String> {
    let options = unsafe { PHAssetResourceRequestOptions::new() };
    unsafe { options.setNetworkAccessAllowed(true) };
    let url = NSURL::fileURLWithPath(&NSString::from_str(&to.to_string_lossy()));
    let (tx, rx) = mpsc::channel();
    let done = RcBlock::new(move |err: *mut NSError| {
        let why = unsafe { err.as_ref() }.map(|e| e.localizedDescription().to_string());
        let _ = tx.send(why);
    });
    unsafe { PHAssetResourceManager::defaultManager().writeDataForAssetResource_toFile_options_completionHandler(resource, &url, Some(&options), &done) };
    loop {
        match rx.recv_timeout(std::time::Duration::from_millis(300)) {
            Ok(None) => return Ok(()),
            Ok(Some(why)) => return Err(why),
            Err(mpsc::RecvTimeoutError::Timeout) if !stop() => {}
            Err(mpsc::RecvTimeoutError::Timeout) => return Err("stopped".into()),
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err("Photos stopped sending it".into()),
        }
    }
}

/// The user's albums: title and the Photos ids of what's in each.
pub fn albums() -> Vec<(String, Vec<String>)> {
    let found = unsafe { PHAssetCollection::fetchAssetCollectionsWithType_subtype_options(PHAssetCollectionType::Album, PHAssetCollectionSubtype::AlbumRegular, None) };
    let mut out = Vec::new();
    for i in 0..unsafe { found.count() } {
        let album = unsafe { found.objectAtIndex(i) };
        let Some(title) = (unsafe { album.localizedTitle() }).map(|t| t.to_string()).filter(|t| !t.trim().is_empty()) else { continue };
        let inside = unsafe { PHAsset::fetchAssetsInAssetCollection_options(&album, None) };
        let ids = (0..unsafe { inside.count() }).map(|j| unsafe { inside.objectAtIndex(j).localIdentifier() }.to_string()).collect();
        out.push((title, ids));
    }
    out
}
