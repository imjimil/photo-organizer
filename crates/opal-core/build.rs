//! ONNX Runtime's CoreML provider uses `@available`, which needs `___isPlatformVersionAtLeast`
//! from clang's compiler-rt; rustc links with `-nodefaultlibs`, so link it explicitly on macOS.

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    let out = std::process::Command::new("clang").arg("--print-resource-dir").output().expect("clang is required on macOS");
    let dir = std::path::PathBuf::from(String::from_utf8_lossy(&out.stdout).trim()).join("lib/darwin");
    println!("cargo:rustc-link-search=native={}", dir.display());
    println!("cargo:rustc-link-lib=static=clang_rt.osx");
}
