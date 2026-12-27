//! The v1 Git tree compares *bytes*, including the field order and encoding/json
//! escapes used by SaveGit 0.1. Never reformat a manifest for transfer.

use anyhow::{Result, ensure};
use chrono::{DateTime, SecondsFormat, Utc};
use savegit_model::SaveFile;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub(crate) const MAX_FILES: usize = 20_000;
pub(crate) const MAX_MANIFEST: u64 = 8 << 20;
pub(super) const STAGE: &str = ".savegit-restore-";

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Snapshot {
    pub id: String,
    pub game_id: String,
    pub name: String,
    pub created_at: String,
    pub note: String,
    pub files: Vec<SaveFile>,
    pub size: u64,
}

pub(crate) fn new_id() -> Result<String> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|_| anyhow::anyhow!("无法生成快照编号"))?;
    Ok(hex::encode(bytes))
}

pub(crate) fn now() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::AutoSi, true)
}

pub(crate) fn is_hex(s: &str, len: usize) -> bool {
    s.len() == len
        && s.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

pub(super) fn valid_path(p: &str) -> bool {
    if p.len() > 4096
        || p.matches('/').count() > 64
        || p.contains(['\\', ':', '*', '?', '"', '<', '>', '|'])
        || p.chars().any(|c| c < ' ')
    {
        return false;
    }
    let lower = p.to_lowercase();
    for part in lower.split('/') {
        if part.is_empty()
            || part.ends_with(['.', ' '])
            || part.starts_with(STAGE)
            || matches!(
                part,
                ".git" | ".ssh" | ".aws" | ".gnupg" | ".env" | "id_rsa" | "id_ed25519"
            )
        {
            return false;
        }
        let stem = part.split('.').next().unwrap().trim_end_matches(' ');
        if matches!(
            stem,
            "con" | "prn" | "aux" | "nul" | "conin$" | "conout$" | "clock$"
        ) {
            return false;
        }
        if let Some(n) = stem
            .strip_prefix("com")
            .or_else(|| stem.strip_prefix("lpt"))
            && (matches!(n, "¹" | "²" | "³") || n.len() == 1 && n.as_bytes()[0].is_ascii_digit())
        {
            return false;
        }
    }
    !matches!(
        lower.rsplit('.').next().filter(|_| lower.contains('.')),
        Some(
            "exe"
                | "dll"
                | "bat"
                | "cmd"
                | "com"
                | "scr"
                | "msi"
                | "ps1"
                | "vbs"
                | "hta"
                | "lnk"
                | "url"
                | "pif"
                | "reg"
                | "pem"
                | "key"
        )
    )
}

impl Snapshot {
    pub fn bytes(&self) -> Result<Vec<u8>> {
        let text = serde_json::to_string(self)?
            .replace('&', "\\u0026")
            .replace('<', "\\u003c")
            .replace('>', "\\u003e")
            .replace('\u{2028}', "\\u2028")
            .replace('\u{2029}', "\\u2029");
        ensure!(text.len() as u64 <= MAX_MANIFEST, "快照清单超过 8 MiB");
        Ok(text.into_bytes())
    }

    pub fn parse(bytes: &[u8], id: &str) -> Result<Self> {
        ensure!(bytes.len() as u64 <= MAX_MANIFEST, "快照清单超过 8 MiB");
        let s: Self = serde_json::from_slice(bytes)?;
        ensure!(s.id == id, "快照编号与文件名不符");
        s.validate()?;
        Ok(s)
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            is_hex(&self.id, 32)
                && is_hex(&self.game_id, 32)
                && self.created_at.ends_with('Z')
                && DateTime::parse_from_rfc3339(&self.created_at).is_ok()
                && !self.name.trim().is_empty()
                && self.name.len() <= 512
                && self.note.len() <= 1024,
            "快照信息无效，请检查游戏名和备注"
        );
        ensure!(
            !self.files.is_empty() && self.files.len() <= MAX_FILES,
            "快照文件数量无效"
        );

        let mut total = 0_u64;
        // None marks a leaf. Directory names must agree even on a case-sensitive test host.
        let mut seen = HashMap::new();
        for file in &self.files {
            let p = file.path.as_str();
            ensure!(
                valid_path(p) && is_hex(&file.hash, 64) && file.size <= i64::MAX as u64 - total,
                "快照文件信息无效或路径不安全：{p}"
            );
            total += file.size;
            ensure!(
                seen.insert(p.to_lowercase(), None).is_none(),
                "快照路径冲突：{p}"
            );
            for (end, _) in p.match_indices('/') {
                let parent = &p[..end];
                if let Some(previous) = seen.insert(parent.to_lowercase(), Some(parent)) {
                    ensure!(previous == Some(parent), "快照路径冲突：{p}");
                }
            }
        }
        ensure!(total == self.size, "快照总大小不匹配");
        Ok(())
    }
}
