//! A preview is read-only. A restore rechecks the destination, captures a safety
//! snapshot, stages on the destination volume, then installs by reversible moves.

use super::disk::{Inventory, copy_hash, open_save, parent, read_file, scan, stamp, stat};
use super::manifest::STAGE;
use super::{Snapshot, Vault, new_id};
use anyhow::{Context, Result, bail, ensure};
use cap_fs_ext::MetadataExt;
use cap_std::fs::{Dir, OpenOptions};
use savegit_model::{Game, Plan, SaveFile};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::io;
use std::path::Path;

fn revision(dir: &Dir, snapshot: &Snapshot, files: &[SaveFile]) -> Result<String> {
    let meta = dir.dir_metadata()?;
    let mut hash = Sha256::new();
    hash.update(meta.dev().to_le_bytes());
    hash.update(meta.ino().to_le_bytes());
    hash.update(snapshot.bytes()?);
    hash.update(serde_json::to_vec(files)?);
    Ok(hex::encode(hash.finalize()))
}

// Check file contents before storing any backup objects. Using file sizes
// and timestamps alone would miss same-length edits and preserved mtimes.
fn current_files(dest: &Dir, inventory: &Inventory) -> Result<Vec<SaveFile>> {
    inventory
        .iter()
        .map(|(path, entry)| {
            let hash = copy_hash(&mut read_file(dest, path)?, io::sink(), entry.size)?;
            Ok(SaveFile {
                path: path.clone(),
                hash,
                size: entry.size,
            })
        })
        .collect()
}

fn check_layout(dest: &Dir, snapshot: &Snapshot, before: &Inventory) -> Result<()> {
    for file in &snapshot.files {
        let path = file.path.as_str();
        for (end, _) in path.match_indices('/') {
            if let Some(m) = stat(dest, &path[..end])? {
                ensure!(m.is_dir(), "存档子目录被同名文件占用：{}", &path[..end]);
            } else {
                break;
            }
        }
        if stat(dest, path)?.is_some() {
            ensure!(
                before.contains_key(path),
                "目标位置有同名目录或大小写冲突：{path}"
            );
        }
    }
    Ok(())
}

impl Vault {
    pub fn preview(&self, snapshot: &Snapshot, game: &Game) -> Result<Plan> {
        snapshot.validate()?;
        let dest = open_save(&self.root, Path::new(&game.dir))?;
        let before = scan(&dest)?;
        check_layout(&dest, snapshot, &before)?;
        let names: HashSet<_> = snapshot.files.iter().map(|f| &f.path).collect();
        let keep = before
            .keys()
            .filter(|path| !names.contains(*path))
            .cloned()
            .collect();
        let files = current_files(&dest, &before)?;
        ensure!(before == scan(&dest)?, "存档已变更，请重新预览");
        let (replace, add) = snapshot
            .files
            .iter()
            .map(|f| f.path.clone())
            .partition(|path| before.contains_key(path));
        Ok(Plan {
            add,
            replace,
            keep,
            revision: revision(&dest, snapshot, &files)?,
        })
    }

    pub fn restore(&mut self, snapshot: &Snapshot, game: &Game, expected: &str) -> Result<()> {
        snapshot.validate()?;
        let dest = open_save(&self.root, Path::new(&game.dir))?;
        let before = scan(&dest)?;
        check_layout(&dest, snapshot, &before)?;
        let files = current_files(&dest, &before)?;
        ensure!(
            expected == revision(&dest, snapshot, &files)?,
            "预览后存档已变更，未覆盖任何文件。请返回并重新预览"
        );
        self.verify(snapshot)?;
        if !before.is_empty() {
            let safety = self
                .capture_all(&dest, &before, game, "恢复前自动备份")
                .context("无法保存恢复前版本，已取消恢复")?;
            ensure!(
                safety.files == files,
                "备份期间存档已变更，未覆盖任何文件。请返回并重新预览"
            );
        }

        let stage = format!("{STAGE}{}", new_id()?);
        dest.create_dir(&stage)?;
        let mut tx = Transaction::new(&dest, &stage);
        if let Err(error) = self
            .prepare(&dest, &stage, snapshot)
            .and_then(|_| tx.install(snapshot, &before))
        {
            if let Err(revert) = tx.rollback() {
                bail!(
                    "恢复失败（{error:#}），回滚不完整，请保留 {stage}/old 并检查恢复前快照：{revert:#}"
                );
            }
            dest.remove_dir_all(&stage)
                .with_context(|| format!("恢复已撤销，请手动清理 {stage}"))?;
            return Err(error.context("恢复已撤销"));
        }
        dest.remove_dir_all(&stage)
            .with_context(|| format!("已恢复，请手动清理暂存目录 {stage}"))?;
        Ok(())
    }

    fn prepare(&self, dest: &Dir, stage: &str, snapshot: &Snapshot) -> Result<()> {
        for file in &snapshot.files {
            let tmp = format!("{stage}/new/{}", file.path);
            dest.create_dir_all(parent(&tmp))?;
            let mut output =
                dest.open_with(tmp, OpenOptions::new().write(true).create_new(true))?;
            self.copy_checked(file, &mut output)?;
            output.sync_all()?;
        }
        Ok(())
    }
}

struct Transaction<'a> {
    dest: &'a Dir,
    stage: &'a str,
    dirs: Vec<String>,
    moved: Vec<String>,
    installed: Vec<String>,
}

impl<'a> Transaction<'a> {
    fn new(dest: &'a Dir, stage: &'a str) -> Self {
        Self {
            dest,
            stage,
            dirs: Vec::new(),
            moved: Vec::new(),
            installed: Vec::new(),
        }
    }

    fn install(&mut self, snapshot: &Snapshot, before: &Inventory) -> Result<()> {
        for file in &snapshot.files {
            let path = &file.path;
            for (end, _) in path.match_indices('/') {
                let p = &path[..end];
                if let Some(m) = stat(self.dest, p)? {
                    ensure!(m.is_dir(), "目标路径被占用：{p}");
                } else {
                    self.dest.create_dir(p)?;
                    self.dirs.push(p.to_owned());
                }
            }
            let exists = stat(self.dest, path)?.is_some();
            ensure!(
                exists == before.contains_key(path),
                "目标文件已变更：{path}"
            );
            if let Some(original) = before.get(path) {
                ensure!(
                    &stamp(&read_file(self.dest, path)?)? == original,
                    "目标文件已变更：{path}"
                );
                let old = format!("{}/old/{path}", self.stage);
                self.dest.create_dir_all(parent(&old))?;
                self.dest.rename(path, self.dest, old)?;
                self.moved.push(path.clone());
            }
            self.dest
                .rename(format!("{}/new/{path}", self.stage), self.dest, path)?;
            self.installed.push(path.clone());
        }
        Ok(())
    }

    fn rollback(&self) -> Result<()> {
        let mut errors = Vec::new();
        let mut record = |result: io::Result<()>| {
            if let Err(e) = result {
                errors.push(e.to_string());
            }
        };
        for path in self.installed.iter().rev() {
            record(self.dest.remove_file(path));
        }
        for path in self.moved.iter().rev() {
            record(
                self.dest
                    .rename(format!("{}/old/{path}", self.stage), self.dest, path),
            );
        }
        for path in self.dirs.iter().rev() {
            record(self.dest.remove_dir(path));
        }
        ensure!(errors.is_empty(), "{}", errors.join("，"));
        Ok(())
    }
}

#[test]
fn rollback_after_second_move_fails() -> Result<()> {
    let (_base, mut vault, game) = super::tests::fixture()?;
    let dir = Path::new(&game.dir);
    std::fs::write(dir.join("a"), "new-a")?;
    std::fs::write(dir.join("b"), "new-b")?;
    let s = vault.backup(&game, "")?;
    std::fs::write(dir.join("a"), "old-a")?;
    std::fs::write(dir.join("b"), "old-b")?;
    let dest = open_save(&vault.root, dir)?;
    let before = scan(&dest)?;
    let stage = ".savegit-restore-test";
    dest.create_dir(stage)?;
    vault.prepare(&dest, stage, &s)?;
    dest.remove_file(format!("{stage}/new/b"))?;
    let mut tx = Transaction::new(&dest, stage);
    assert!(tx.install(&s, &before).is_err());
    assert_eq!(tx.installed, ["a"]);
    assert_eq!(tx.moved, ["a", "b"]);
    tx.rollback()?;
    assert_eq!(dest.read("a")?, b"old-a");
    assert_eq!(dest.read("b")?, b"old-b");
    Ok(())
}
