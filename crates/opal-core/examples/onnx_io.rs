//! Prints an ONNX model's inputs and outputs (names, types, shapes): `cargo run --example onnx_io -- model.onnx`.
//! Useful when wiring a new model or checking a bring-your-own one.
fn main() {
    let path = std::env::args().nth(1).expect("usage: onnx_io <model.onnx>");
    let env = ort::init().with_name("onnx_io").build().expect("onnx runtime");
    let session = ort::session::Session::builder(&env).and_then(|mut b| b.commit_from_file(&path)).expect("load model");
    for i in session.inputs() {
        println!("in  {} {:?}", i.name(), i.dtype());
    }
    for o in session.outputs() {
        println!("out {} {:?}", o.name(), o.dtype());
    }
}
