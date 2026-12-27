//! All paths below an enrolled directory are relative to a directory handle.
//! Reject links, Windows reparse points, and partial restore transactions.

use super::manifest::{MAX_FILES, STAGE, new_id, valid_path};
use anyhow::{Context, Result, bail, ensure};
use cap_fs_ext::{FollowSymlinks, MetadataExt, OpenOptionsFollowExt};
use cap_std::fs::{Dir, File, Metadata, OpenOptions};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{ErrorKind, Read, Write};
use std::path::Path;
use std::time::SystemTime;

pub(super) fn regular(meta: &Metadata) -> bool {
    meta.is_file() && !link(meta)
}

fn link(meta: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use cap_std::fs::MetadataExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return true;
        }
    }
    meta.is_symlink()
}

pub(super) fn stat(dir: &Dir, path: &str) -> Result<Option<Metadata>> {
    match dir.symlink_metadata(path) {
        Ok(m) => {
            ensure!(!link(&m), "不能使用链接或重解析点：{path}");
            Ok(Some(m))
        }
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("无法检查 {path}")),
    }
}

pub(super) fn ensure_dir(dir: &Dir, name: &str) -> Result<()> {
    match stat(dir, name)? {
        Some(meta) => ensure!(meta.is_dir(), "目标目录被占用：{name}"),
        None => dir.create_dir(name)?,
    }
    Ok(())
}

pub(super) fn read_file(dir: &Dir, path: &str) -> Result<File> {
    ensure!(
        stat(dir, path)?.is_some_and(|m| regular(&m)),
        "文件不存在或类型异常：{path}"
    );
    let file = dir
        .open_with(
            path,
            OpenOptions::new().read(true).follow(FollowSymlinks::No),
        )
        .with_context(|| format!("读取失败：{path}"))?;
    ensure!(regular(&file.metadata()?), "文件类型异常：{path}");
    Ok(file)
}

pub(super) fn read_limited(dir: &Dir, name: &str, limit: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    read_file(dir, name)?
        .take(limit + 1)
        .read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= limit, "文件过大：{name}");
    Ok(bytes)
}

// The temporary file lives on the same volume as its destination. Never open an
// existing file for writing. Drop the handle before rename, including on Windows.
pub(super) fn staged<T>(
    dir: &Dir,
    write: impl FnOnce(&mut File) -> Result<T>,
    publish: impl FnOnce(&str, &T) -> Result<()>,
) -> Result<T> {
    let tmp = format!(".savegit-{}.part", new_id()?);
    let mut file = dir.open_with(&tmp, OpenOptions::new().write(true).create_new(true))?;
    let result = write(&mut file).and_then(|v| {
        file.sync_all()?;
        Ok(v)
    });
    drop(file);
    let result = result.and_then(|v| {
        publish(&tmp, &v)?;
        Ok(v)
    });
    // The file can remain here on failure or if a deduplicated object existed.
    let _ = dir.remove_file(&tmp);
    result
}

pub(super) fn atomic_write(dir: &Dir, name: &str, data: &[u8]) -> Result<()> {
    staged(
        dir,
        |out| Ok(out.write_all(data)?),
        |tmp, _| Ok(dir.rename(tmp, dir, name)?),
    )
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub(super) struct Stamp {
    pub size: u64,
    pub modified: SystemTime,
    pub dev: u64,
    pub ino: u64,
}

pub(super) fn stamp(file: &File) -> Result<Stamp> {
    // cap-fs-ext obtains file identity on Windows from the open handle.
    let m = file.metadata()?;
    ensure!(regular(&m), "文件类型已变更");
    Ok(Stamp {
        size: m.len(),
        modified: m.modified()?.into_std(),
        dev: m.dev(),
        ino: m.ino(),
    })
}

pub(super) type Inventory = BTreeMap<String, Stamp>;

pub(super) fn scan(dir: &Dir) -> Result<Inventory> {
    fn visit(root: &Dir, relative: &str, found: &mut Inventory) -> Result<()> {
        for entry in root.read_dir(if relative.is_empty() { "." } else { relative })? {
            let part = entry?
                .file_name()
                .into_string()
                .map_err(|_| anyhow::anyhow!("文件名编码无效"))?;
            let name = if relative.is_empty() {
                part
            } else {
                format!("{relative}/{part}")
            };
            if name.to_lowercase().starts_with(STAGE) {
                bail!("检测到未完成的恢复，请检查 {name} 中的原始文件");
            }
            ensure!(
                valid_path(&name),
                "路径不安全或包含程序文件，请仅选择存档子目录：{name}"
            );
            let meta = stat(root, &name)?.context("存档已变更，请退出游戏后重试")?;
            if meta.is_dir() {
                visit(root, &name, found)?;
            } else {
                ensure!(regular(&meta), "无法备份特殊文件：{name}");
                ensure!(
                    found.len() < MAX_FILES,
                    "文件超过 20,000 个，请缩小存档目录范围"
                );
                found.insert(name.clone(), stamp(&read_file(root, &name)?)?);
            }
        }
        Ok(())
    }
    let mut found = BTreeMap::new();
    visit(dir, "", &mut found)?;
    Ok(found)
}

pub(super) fn copy_hash(input: &mut File, mut out: impl Write, size: u64) -> Result<String> {
    ensure!(size <= i64::MAX as u64, "文件过大");
    let mut sum = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut total = 0;
    loop {
        let n = input.read(&mut buf)?;
        if n == 0 {
            break;
        }
        total += n as u64;
        ensure!(total <= size, "文件在读取期间增大，请重试");
        sum.update(&buf[..n]);
        out.write_all(&buf[..n])?;
    }
    ensure!(total == size, "文件在读取期间发生变化，请重试");
    Ok(hex::encode(sum.finalize()))
}

pub(super) fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(p, _)| p)
}

pub(crate) fn overlap(a: &Path, b: &Path) -> bool {
    let a = a.to_string_lossy().to_lowercase();
    let b = b.to_string_lossy().to_lowercase();
    Path::new(&a).starts_with(&b) || Path::new(&b).starts_with(&a)
}

pub(super) fn open_save(root: &Path, dir: &Path) -> Result<Dir> {
    ensure!(
        dir.is_absolute() && dir.parent().is_some() && !overlap(root, dir),
        "请选择具体存档文件夹，不能与快照库重叠"
    );
    let meta = Metadata::from_just_metadata(
        std::fs::symlink_metadata(dir).context("找不到存档目录，请检查路径")?,
    );
    ensure!(
        meta.is_dir() && !link(&meta),
        "请选择本地存档文件夹，不能使用链接"
    );
    let real = dir.canonicalize()?;
    ensure!(
        real.parent().is_some() && !overlap(root, &real),
        "存档目录和快照库不能重叠"
    );
    Ok(Dir::open_ambient_dir(real, cap_std::ambient_authority())?)
}
