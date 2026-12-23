fn main() {
    println!("cargo:rustc-link-lib=framework=CoreAudio");
    println!("cargo:rustc-link-lib=framework=ApplicationServices");
    println!("cargo:rustc-link-lib=framework=CoreText");
    println!("cargo:rustc-link-lib=framework=AVFoundation");
    println!("cargo:rustc-link-lib=framework=ServiceManagement");
    println!("cargo:rustc-link-lib=framework=EventKit");
    println!("cargo:rustc-link-arg=-mmacosx-version-min=13.0");
    // ggml's Metal code uses @available, which needs clang's own runtime library.
    if let Ok(o) = std::process::Command::new("clang").arg("--print-runtime-dir").output() {
        println!("cargo:rustc-link-search=native={}", String::from_utf8_lossy(&o.stdout).trim());
        println!("cargo:rustc-link-lib=static=clang_rt.osx");
    }
    tauri_build::build()
}
