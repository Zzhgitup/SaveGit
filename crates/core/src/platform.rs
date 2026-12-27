//! The production app is Windows-only. The vault and sync protocol are also
//! tested on other hosts without falling back to plaintext credentials.

#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub(crate) use windows::{protect, running};

#[cfg(not(windows))]
pub(crate) fn protect(_: &[u8], _: bool) -> anyhow::Result<Vec<u8>> {
    anyhow::bail!("仅 Windows 支持本机凭据保护")
}

#[cfg(not(windows))]
pub(crate) fn running(exes: &[&str]) -> anyhow::Result<Vec<String>> {
    anyhow::ensure!(exes.is_empty(), "仅 Windows 支持游戏进程检测");
    Ok(Vec::new())
}
