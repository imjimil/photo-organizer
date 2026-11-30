use std::path::Path;
use std::sync::{Mutex, MutexGuard, OnceLock};

use ort::environment::Environment;
use ort::session::Session;

use crate::error::{Error, Result};

pub(crate) fn model_err(e: impl std::fmt::Display) -> Error {
    Error::Model(e.to_string())
}

fn environment() -> Result<&'static Environment> {
    static ENV: OnceLock<std::result::Result<Environment, String>> = OnceLock::new();
    ENV.get_or_init(|| ort::init().with_name("opal").build().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| Error::Model(e.clone()))
}

/// ONNX session on CPU (memory-safe default). `OPAL_EP=accel` opts into CoreML / DirectML.
/// Accelerators trade large RAM spikes for speed; enable only after measuring with `examples/load_model`.
pub(crate) struct OnnxSession(Mutex<Session>);

impl OnnxSession {
    pub fn load(path: &Path) -> Result<Self> {
        if !path.is_file() {
            return Err(Error::Model(format!("model file missing: {}", path.display())));
        }
        // ort defaults to AutoDevicePolicy::MaxEfficiency, which silently routes to the NPU via CoreML and
        // costs ~5x the model size in RAM (Gemma 1.2GB -> 6.6GB peak). Pin CPU; accelerators are opt-in below.
        let mut builder = Session::builder(environment()?)
            .map_err(model_err)?
            .with_auto_device(ort::session::builder::AutoDevicePolicy::PreferCPU)
            .map_err(model_err)?;
        if std::env::var("OPAL_EP").is_ok_and(|v| v == "accel") {
            #[cfg(target_os = "macos")]
            let ep = ort::ep::CoreML::default().build();
            #[cfg(windows)]
            let ep = ort::ep::DirectML::default().build();
            #[cfg(any(target_os = "macos", windows))]
            {
                builder = builder.with_execution_providers([ep]).map_err(model_err)?;
            }
        }
        let session = builder.commit_from_file(path).map_err(model_err)?;
        Ok(Self(Mutex::new(session)))
    }

    pub fn lock(&self) -> MutexGuard<'_, Session> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }
}

/// Picks the first output whose name is in `preferred`, else the first output.
pub(crate) fn output_index(session: &Session, preferred: &[&str]) -> usize {
    let names: Vec<&str> = session.outputs().iter().map(|o| o.name()).collect();
    preferred.iter().find_map(|p| names.iter().position(|n| n == p)).unwrap_or(0)
}

pub(crate) fn has_input(session: &Session, name: &str) -> bool {
    session.inputs().iter().any(|i| i.name() == name)
}
