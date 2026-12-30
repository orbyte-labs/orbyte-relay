fn main() {
    // GNU windres splits include paths at spaces. Permit a verified short alias.
    if let (Ok(target), Ok(alias), Ok(out)) = (
        std::env::var("CARGO_TARGET_DIR"),
        std::env::var("RELAY_TARGET_ALIAS"),
        std::env::var("OUT_DIR"),
    ) {
        if let Ok(suffix) = std::path::Path::new(&out).strip_prefix(target) {
            let short = std::path::Path::new(&alias).join(suffix);
            if short.canonicalize().unwrap() == std::fs::canonicalize(&out).unwrap() {
                std::env::set_var("OUT_DIR", short);
            }
        }
    }
    tauri_build::build()
}
