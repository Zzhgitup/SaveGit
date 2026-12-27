#![cfg_attr(
    all(windows, not(debug_assertions), not(feature = "smoke")),
    windows_subsystem = "windows"
)]

#[cfg(windows)]
mod windows;

#[cfg(windows)]
fn main() {
    if let Err(e) = windows::run() {
        #[cfg(feature = "smoke")]
        eprintln!("{e:#}");
        #[cfg(not(feature = "smoke"))]
        rfd::MessageDialog::new()
            .set_title("无法启动 SaveGit")
            .set_description(format!("{e:#}"))
            .set_level(rfd::MessageLevel::Error)
            .show();
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("SaveGit 桌面应用需要 Windows 10 或 11。");
}
