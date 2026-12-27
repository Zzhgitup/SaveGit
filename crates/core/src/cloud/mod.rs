//! Append-only replication. Neither the live save directory nor library.json
//! is part of the wire format. Import a manifest only after checking its files.
mod github;

use crate::vault::{Snapshot, Vault, is_hex};
use anyhow::{Result, ensure};
use github::Github;
use serde_json::json;
use sha1::{Digest, Sha1};
use std::collections::{BTreeSet, HashMap};

const MAX_FILE: u64 = 100 << 20;
const OBJECTS: &str = "savegit-v1/objects/";
const SNAPSHOTS: &str = "savegit-v1/snapshots/";
const INVALID: &str = "云端快照不完整或校验失败，已停止同步";

pub(crate) fn sync(vault: &mut Vault, repo: &str, token: &str) -> Result<Vec<String>> {
    merge(vault, &Github::new(repo, token)?)
}

// Git's blob identifier is independent of the SHA-256 used for save content.
fn blob_id(body: &[u8]) -> String {
    let mut hash = Sha1::new();
    hash.update(format!("blob {}\0", body.len()));
    hash.update(body);
    hex::encode(hash.finalize())
}

fn manifest_id(path: &str) -> Option<&str> {
    path.strip_prefix(SNAPSHOTS)?
        .strip_suffix(".json")
        .filter(|s| is_hex(s, 32))
}

fn merge(vault: &mut Vault, client: &Github) -> Result<Vec<String>> {
    let local = vault.list()?;
    ensure!(
        local
            .iter()
            .flat_map(|s| &s.files)
            .all(|f| f.size <= MAX_FILE),
        "存在超过 100 MiB 的单个存档文件，已保留本地备份，无法上传至 GitHub"
    );
    let remote = client.inspect(!local.is_empty())?;
    let mut pending = Vec::new();
    let mut ids = BTreeSet::new();
    let mut checked = HashMap::new();
    for snapshot in &local {
        ids.insert(snapshot.id.clone());
        let path = format!("{SNAPSHOTS}{}.json", snapshot.id);
        let bytes = snapshot.bytes()?;
        if let Some(item) = remote.files.get(&path) {
            ensure!(
                item.sha == blob_id(&bytes),
                "同名快照与云端内容不同，已停止同步"
            );
        } else {
            pending.push(json!({"type":"blob","mode":"100644","path":path,"content":String::from_utf8(bytes)?}));
        }
    }

    for (path, item) in &remote.files {
        let Some(id) = manifest_id(path) else {
            continue;
        };
        if ids.contains(id) {
            continue;
        }
        let bytes = client.download(item)?;
        let snapshot = Snapshot::parse(&bytes, id)?;
        ensure!(bytes == snapshot.bytes()?, INVALID);
        for file in &snapshot.files {
            let object = remote
                .files
                .get(&format!("{OBJECTS}{}", file.hash))
                .ok_or_else(|| anyhow::anyhow!(INVALID))?;
            ensure!(object.size == file.size && file.size <= MAX_FILE, INVALID);
            if let Some(size) = checked.get(&file.hash) {
                ensure!(*size == file.size, INVALID);
                continue;
            }
            match vault.object(file)? {
                Some(data) => ensure!(blob_id(&data) == object.sha, INVALID),
                None => vault.put_object(file, &client.download(object)?)?,
            }
            checked.insert(file.hash.clone(), file.size);
        }
        vault.import(&snapshot)?;
        ids.insert(snapshot.id);
    }

    for file in local.iter().flat_map(|s| &s.files) {
        if let Some(size) = checked.get(&file.hash) {
            ensure!(*size == file.size, INVALID);
            continue;
        }
        let path = format!("{OBJECTS}{}", file.hash);
        let item = remote.files.get(&path);
        if let Some(item) = item {
            ensure!(item.size == file.size, INVALID);
        }
        match (vault.object(file)?, item) {
            (Some(data), Some(item)) => ensure!(blob_id(&data) == item.sha, INVALID),
            (None, Some(item)) => vault.put_object(file, &client.download(item)?)?,
            (Some(data), None) => {
                let sha = client.upload(&data)?;
                pending.push(json!({"type":"blob","mode":"100644","path":path,"sha":sha}));
            }
            (None, None) => anyhow::bail!("找不到本地或云端备份对象，已停止同步"),
        }
        checked.insert(file.hash.clone(), file.size);
    }

    client.publish(remote, pending)?;
    Ok(ids.into_iter().collect())
}

#[cfg(test)]
mod tests;
