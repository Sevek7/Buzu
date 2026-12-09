fn main() {
    // The wake-word engine (sherpa-onnx + ONNX Runtime) is delay-loaded: Buzu
    // starts without those DLLs, and only the wake worker process loads them.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
    {
        println!("cargo:rustc-link-arg=/DELAYLOAD:sherpa-onnx-c-api.dll");
        println!("cargo:rustc-link-lib=delayimp");
    }
    tauri_build::build()
}
