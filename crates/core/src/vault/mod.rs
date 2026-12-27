mod disk;
mod manifest;
mod restore;

pub(crate) use disk::overlap;
use disk::{
    Inventory, atomic_write, copy_hash, ensure_dir, open_save, read_file, read_limited, scan,
    staged, stamp, stat,
};
pub(crate) use manifest::{MAX_MANIFEST, Snapshot, is_hex, new_id, now};

use anyhow::{Context, Result, ensure};
use cap_std::fs::Dir;
use chrono::DateTime;
use savegit_model::{Game, SaveFile, Summary};
use sha2::{Digest, Sha256};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub(crate) struct Vault {
    store: Dir,
    root: PathBuf,
}

fn object_path(hash: &str) -> Result<String> {
    ensure!(is_hex(hash, 64), "存档文件标识无效");
    Ok(format!("objects/{}/{hash}", &hash[..2]))
}

impl Vault {
    pub fn open(root: &Path) -> Result<Self> {
        ensure!(root.is_absolute(), "快照库必须使用绝对路径");
        std::fs::create_dir_all(root)?;
        let root = root.canonicalize()?;
        let store = Dir::open_ambient_dir(&root, cap_std::ambient_authority())?;
        for name in ["objects", "snapshots"] {
            if let Some(meta) = stat(&store, name)? {
                ensure!(meta.is_dir(), "快照库目录异常：{name}");
            }
        }
        Ok(Self { store, root })
    }

    pub fn load_config(&self) -> Result<Option<Vec<u8>>> {
        stat(&self.store, "library.json")?
            .map(|_| read_limited(&self.store, "library.json", 64 << 20))
            .transpose()
    }

    pub fn save_config(&mut self, data: &[u8]) -> Result<()> {
        ensure!(data.len() <= 64 << 20, "游戏库设置过大");
        atomic_write(&self.store, "library.json", data)
    }

    pub fn inspect(&self, path: &Path) -> Result<Summary> {
        let files = scan(&open_save(&self.root, path)?)?;
        let size = files
            .values()
            .try_fold(0_u64, |n, f| n.checked_add(f.size))
            .context("存档总大小超出限制")?;
        Ok(Summary {
            count: files.len(),
            size,
        })
    }

    // Keep one full manifest at a time when building the UI index. The cloud
    // protocol still requires every manifest to be valid and complete.
    pub fn map_snapshots<T>(
        &self,
        mut project: impl FnMut(Snapshot) -> Result<T>,
        mut on_invalid: impl FnMut(&str, anyhow::Error) -> Result<()>,
    ) -> Result<Vec<T>> {
        if stat(&self.store, "snapshots")?.is_none() {
            return Ok(Vec::new());
        }
        let mut rows = Vec::new();
        for entry in self.store.read_dir("snapshots")? {
            let name = entry?.file_name();
            let Some(id) = name.to_str().and_then(|n| n.strip_suffix(".json")) else {
                continue;
            };
            match self.get(id) {
                Ok(snapshot) => {
                    let time = DateTime::parse_from_rfc3339(&snapshot.created_at)?;
                    rows.push(((time, snapshot.id.clone()), project(snapshot)?));
                }
                Err(err) => on_invalid(id, err)?,
            }
        }
        rows.sort_unstable_by(|a, b| b.0.cmp(&a.0));
        Ok(rows.into_iter().map(|(_, row)| row).collect())
    }

    pub fn list(&self) -> Result<Vec<Snapshot>> {
        self.map_snapshots(Ok, |_, error| Err(error))
    }

    pub fn get(&self, id: &str) -> Result<Snapshot> {
        ensure!(is_hex(id, 32), "无效快照编号");
        let bytes = read_limited(&self.store, &format!("snapshots/{id}.json"), MAX_MANIFEST)?;
        Snapshot::parse(&bytes, id).with_context(|| format!("快照清单损坏：{id}"))
    }

    fn publish(&mut self, snapshot: &Snapshot) -> Result<()> {
        snapshot.validate()?;
        let data = snapshot.bytes()?;
        ensure_dir(&self.store, "snapshots")?;
        let name = format!("snapshots/{}.json", snapshot.id);
        if stat(&self.store, &name)?.is_some() {
            ensure!(
                &self.get(&snapshot.id)? == snapshot,
                "同名快照与已有内容不一致"
            );
            return Ok(());
        }
        atomic_write(&self.store, &name, &data)
    }

    pub fn import(&mut self, snapshot: &Snapshot) -> Result<()> {
        self.verify(snapshot)?;
        self.publish(snapshot)
    }

    fn object_exists(&self, hash: &str) -> Result<bool> {
        let path = object_path(hash)?;
        for parent in ["objects", disk::parent(&path)] {
            let Some(meta) = stat(&self.store, parent)? else {
                return Ok(false);
            };
            ensure!(meta.is_dir(), "存档对象目录异常");
        }
        Ok(stat(&self.store, &path)?.is_some())
    }

    fn copy_checked(&self, file: &SaveFile, out: impl Write) -> Result<()> {
        ensure!(
            self.object_exists(&file.hash)?,
            "找不到备份文件：{}",
            file.path
        );
        let mut source = read_file(&self.store, &object_path(&file.hash)?)?;
        ensure!(
            copy_hash(&mut source, out, file.size)? == file.hash,
            "存档文件校验未通过：{}",
            file.path
        );
        Ok(())
    }

    pub fn verify(&self, snapshot: &Snapshot) -> Result<()> {
        snapshot.validate()?;
        for f in &snapshot.files {
            self.copy_checked(f, io::sink())?;
        }
        Ok(())
    }

    // The cloud client checks the transfer limit before using this in-memory API.
    pub fn object(&self, file: &SaveFile) -> Result<Option<Vec<u8>>> {
        if !self.object_exists(&file.hash)? {
            return Ok(None);
        }
        let mut data = Vec::new();
        self.copy_checked(file, &mut data)?;
        Ok(Some(data))
    }

    pub fn put_object(&mut self, file: &SaveFile, data: &[u8]) -> Result<()> {
        ensure!(
            file.size == data.len() as u64 && hex::encode(Sha256::digest(data)) == file.hash,
            "下载的存档校验失败"
        );
        if self.object_exists(&file.hash)? {
            return self.copy_checked(file, io::sink());
        }
        let path = object_path(&file.hash)?;
        ensure_dir(&self.store, "objects")?;
        ensure_dir(&self.store, disk::parent(&path))?;
        atomic_write(&self.store, &path, data)
    }

    fn capture(&self, source: &Dir, path: &str, before: &disk::Stamp) -> Result<SaveFile> {
        let mut input = read_file(source, path)?;
        ensure!(&stamp(&input)? == before, "存档已更改，请退出游戏后重试");
        staged(
            &self.store,
            |out| {
                let hash = copy_hash(&mut input, out, before.size)?;
                Ok(SaveFile {
                    path: path.to_owned(),
                    size: before.size,
                    hash,
                })
            },
            |tmp, file| {
                if self.object_exists(&file.hash)? {
                    return self.copy_checked(file, io::sink());
                }
                let name = object_path(&file.hash)?;
                ensure_dir(&self.store, disk::parent(&name))?;
                Ok(self.store.rename(tmp, &self.store, name)?)
            },
        )
    }

    fn capture_all(
        &mut self,
        source: &Dir,
        before: &Inventory,
        game: &Game,
        note: &str,
    ) -> Result<Snapshot> {
        ensure!(!before.is_empty(), "存档文件夹为空，已跳过备份");
        ensure!(note.len() <= 1024, "备注过长，请缩短后重试");
        ensure_dir(&self.store, "objects")?;
        let mut snapshot = Snapshot {
            id: new_id()?,
            game_id: game.id.clone(),
            name: game.name.clone(),
            created_at: now(),
            note: note.to_owned(),
            files: Vec::new(),
            size: 0,
        };
        for (name, initial) in before {
            let file = self.capture(source, name, initial)?;
            snapshot.size = snapshot
                .size
                .checked_add(file.size)
                .context("存档总大小超出限制")?;
            snapshot.files.push(file);
        }
        ensure!(
            scan(source)? == *before,
            "备份期间存档发生变化，请退出游戏后重试"
        );
        self.publish(&snapshot)?;
        Ok(snapshot)
    }

    pub fn backup(&mut self, game: &Game, note: &str) -> Result<Snapshot> {
        let source = open_save(&self.root, Path::new(&game.dir))?;
        self.capture_all(&source, &scan(&source)?, game, note.trim())
    }
}

#[cfg(test)]
mod tests;
