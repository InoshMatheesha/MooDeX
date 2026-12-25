// build.rs - Exe icon, version details, manifest, and the build hash shown in Settings.

fn main() {
    let hash = std::process::Command::new("git")
        .args(["rev-parse", "--short=10", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "dev".to_string());
    println!("cargo:rustc-env=MOODEX_BUILD_HASH={hash}");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../src-tauri/icons/icon.ico");
    println!("cargo:rerun-if-changed=../src-tauri/moodex.manifest");
    #[cfg(windows)]
    {
        // Lets RivaTuner find the opt-out in main.rs, which it looks up by name in the exe.
        let def = format!("{}/exports.def", env!("CARGO_MANIFEST_DIR"));
        let msvc = std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|e| e == "msvc");
        println!("cargo:rustc-link-arg-bins={}{def}", if msvc { "/DEF:" } else { "" });
        println!("cargo:rerun-if-changed=exports.def");
        let mut r = winresource::WindowsResource::new();
        r.set_icon("../src-tauri/icons/icon.ico")
            .set_manifest_file("../src-tauri/moodex.manifest")
            .set("ProductName", "MooDeX")
            .set("FileDescription", "MooDeX - Your game library")
            .set("CompanyName", "MoOdY69")
            .set("LegalCopyright", "MIT License");
        if let Err(e) = r.compile() {
            println!("cargo:warning=resources: {e}");
        }
    }
}
