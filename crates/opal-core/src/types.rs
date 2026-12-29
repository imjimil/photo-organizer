use std::{fs::File, io::Read, path::Path};

use serde::{Deserialize, Serialize};

use crate::error::Result;

macro_rules! newtype {
    ($name:ident, $inner:ty) => {
        #[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        pub struct $name(pub $inner);
    };
}

newtype!(ContentHash, String);
newtype!(SourceId, String);
newtype!(ImageId, i64);

impl ContentHash {
    pub fn from_bytes(bytes: &[u8]) -> Self {
        Self(blake3::hash(bytes).to_hex().to_string())
    }

    pub fn from_file(path: &Path) -> Result<Self> {
        let mut file = File::open(path)?;
        let mut hasher = blake3::Hasher::new();
        let mut buf = vec![0u8; 1 << 20];
        loop {
            let n = file.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        Ok(Self(hasher.finalize().to_hex().to_string()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Ocr,
    TextEmbed,
    ImageEmbed,
    Faces,
    /// Image vectors of the model being switched to, made while the current one still searches (`Store::promote_next`).
    ImageNext,
}

impl Stage {
    /// The stages of the models in use (not `ImageNext`).
    pub const ALL: [Stage; 4] = [Stage::Ocr, Stage::TextEmbed, Stage::ImageEmbed, Stage::Faces];

    pub fn as_str(self) -> &'static str {
        match self {
            Stage::Ocr => "ocr",
            Stage::TextEmbed => "text_embed",
            Stage::ImageEmbed => "image_embed",
            Stage::Faces => "faces",
            Stage::ImageNext => "image_next",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VecKind {
    TextQuote,
    Image,
}

impl VecKind {
    pub fn as_str(self) -> &'static str {
        match self {
            VecKind::TextQuote => "text_quote",
            VecKind::Image => "image",
        }
    }
}
