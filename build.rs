fn main() {
    #[cfg(windows)]
    {
        use std::path::PathBuf;
        use std::process::Command;

        println!("cargo:rerun-if-changed=assets/icons/icon.ico");
        let ico = PathBuf::from("assets/icons/icon.ico");
        if ico.exists() {
            if let Ok(out_dir) = std::env::var("OUT_DIR") {
                let out_path = PathBuf::from(&out_dir);
                let rc_file = out_path.join("nexus_icon.rc");
                let res_file = out_path.join("nexus_icon.res");
                let abs_ico = std::fs::canonicalize(&ico).unwrap_or(ico);
                let ico_str = abs_ico
                    .to_string_lossy()
                    .trim_start_matches(r"\\?\")
                    .replace('\\', "/");
                let rc_content = format!("1 ICON \"{}\"\n", ico_str);
                if std::fs::write(&rc_file, rc_content).is_ok() {
                    let rc_exe = std::env::var("RC").unwrap_or_else(|_| "llvm-rc.exe".to_string());
                    let status = Command::new(&rc_exe)
                        .arg("/fo")
                        .arg(&res_file)
                        .arg(&rc_file)
                        .status();
                    if matches!(status, Ok(s) if s.success()) && res_file.exists() {
                        println!("cargo:rustc-link-arg-bin=nexus-game-hub-rust={}", res_file.display());
                    }
                }
            }
        }
    }
}
