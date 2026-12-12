//! iPhones and cameras over USB on the Mac, through ImageCaptureCore.
use std::path::Path;

use opal_core::library::CancelToken;

use crate::phone::Phone;

pub fn list() -> Result<Vec<Phone>, String> {
    Ok(Vec::new())
}

pub fn download(_id: &str, _dir: &Path, _cancel: &CancelToken, _progress: &(dyn Fn(usize, usize) + Sync)) -> Result<(), String> {
    Err("not yet".into())
}
