use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::{Ocr, OcrText};
use crate::error::{Error, Result};

/// Test double: returns the mapped text, or an error for paths mapped to `None`; unmapped paths read as empty.
#[derive(Default)]
pub struct FakeOcr(pub HashMap<PathBuf, Option<String>>);

impl Ocr for FakeOcr {
    fn engine_id(&self) -> &str {
        "fake"
    }
    fn recognize(&self, path: &Path) -> Result<OcrText> {
        match self.0.get(path) {
            Some(None) => Err(Error::Ocr(format!("fake failure: {}", path.display()))),
            Some(Some(t)) => Ok(OcrText { text: t.clone(), confidence: 1.0, ..Default::default() }),
            None => Ok(OcrText::default()),
        }
    }
}
