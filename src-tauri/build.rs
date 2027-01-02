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
    // Some MinGW distributions add a second RT_MANIFEST through GCC's
    // endfile spec. Remove just that object for this binary, keeping the
    // toolchain's other startup and teardown objects intact.
    if std::env::var("TARGET").is_ok_and(|s| s.ends_with("windows-gnu")) {
        let linker = std::env::var_os("RUSTC_LINKER").unwrap_or_else(|| "gcc".into());
        if let Ok(output) = std::process::Command::new(linker)
            .arg("-dumpspecs")
            .output()
        {
            let specs = String::from_utf8_lossy(&output.stdout);
            let mut lines = specs.lines();
            let injection = "%{!shared:%:if-exists(default-manifest.o%s)}";
            if lines.any(|s| s == "*endfile:") {
                if let Some(rule) = lines.next().filter(|s| s.contains(injection)) {
                    let path = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap())
                        .join("relay.specs");
                    std::fs::write(
                        &path,
                        format!("*endfile:\n{}\n\n", rule.replace(injection, "")),
                    )
                    .unwrap();
                    println!("cargo:rustc-link-arg=-specs={}", path.display());
                }
            }
        }
    }
    let windows =
        tauri_build::WindowsAttributes::new().app_manifest(include_str!("windows.manifest"));
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows))
        .expect("Tauri resources");
}
