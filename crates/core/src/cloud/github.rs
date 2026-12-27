//! Restricted Git data transport. Only the dedicated v1 tree is accepted.
//! Credentials are sent in a header to the fixed endpoint, never to redirects.

use super::{MAX_FILE, OBJECTS, SNAPSHOTS, manifest_id};
use crate::vault::{MAX_MANIFEST, is_hex};
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::{
    Method,
    blocking::{Client, Response},
    redirect::Policy,
};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::Read;
use std::time::{Duration, Instant};

const DEDICATED: &str = "请使用专用私有存档仓库，首次使用时只能为空或仅含 README.md";
const CONFLICT: &str = "云端发生了变化，请重新同步。未强制覆盖任何版本";
const INVALID: &str = "GitHub 响应不完整，已停止同步";
const TIMEOUT: &str = "同步超时，请检查网络后重试";

pub(super) struct Github {
    client: Client,
    base_url: String,
    token: String,
    deadline: Instant,
}

pub(super) struct Remote {
    branch: String,
    head: String,
    tree: String,
    pub files: BTreeMap<String, Item>,
}

#[derive(Deserialize)]
pub(super) struct Item {
    pub sha: String,
    pub path: String,
    #[serde(default)]
    pub size: u64,
    mode: String,
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Deserialize)]
struct Index {
    tree: Vec<Item>,
    truncated: bool,
}

#[derive(Deserialize)]
struct Repo {
    private: bool,
    #[serde(default)]
    visibility: Option<String>,
    archived: bool,
    fork: bool,
    default_branch: String,
}

pub(super) fn valid_repo(repo: &str) -> bool {
    let Some((owner, name)) = repo.split_once('/') else {
        return false;
    };
    !owner.is_empty()
        && !matches!(name, "" | "." | "..")
        && owner
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
}

fn sha(value: &Value) -> Result<&str> {
    value["sha"]
        .as_str()
        .filter(|s| is_hex(s, 40))
        .context(INVALID)
}

impl Github {
    pub fn new(repo: &str, token: &str) -> Result<Self> {
        ensure!(valid_repo(repo), "仓库名称应为 用户名/仓库名");
        ensure!(!token.trim().is_empty(), "请填写 GitHub 令牌");
        let client = Client::builder()
            .redirect(Policy::none())
            .build()
            .context("无法初始化 GitHub 连接")?;
        Ok(Self {
            client,
            base_url: format!("https://api.github.com/repos/{repo}"),
            token: token.trim().into(),
            deadline: Instant::now() + Duration::from_secs(15 * 60),
        })
    }

    fn request(
        &self,
        method: Method,
        path: &str,
        data: Option<Value>,
        raw: bool,
    ) -> Result<Response> {
        let remaining = self
            .deadline
            .checked_duration_since(Instant::now())
            .context(TIMEOUT)?;
        let mut req = self
            .client
            .request(method, format!("{}{path}", self.base_url))
            .timeout(remaining.min(Duration::from_secs(180)))
            .header("User-Agent", "SaveGit")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .header(
                "Accept",
                if raw {
                    "application/vnd.github.raw+json"
                } else {
                    "application/vnd.github+json"
                },
            )
            .bearer_auth(&self.token);
        if let Some(body) = data {
            req = req.json(&body);
        }
        req.send().map_err(|e| {
            anyhow::anyhow!(if e.is_timeout() {
                TIMEOUT
            } else {
                "连接 GitHub 失败，请检查网络后重试"
            })
        })
    }

    fn success(response: Response) -> Result<Response> {
        match response.status().as_u16() {
            200..=299 => Ok(response),
            401 => bail!("GitHub 令牌无效或已过期"),
            403 | 429 => bail!("GitHub 拒绝访问，请检查令牌的 Contents 读写权限或稍后重试"),
            404 => bail!("找不到 GitHub 仓库或数据，请检查名称和令牌授权"),
            409 | 422 => bail!(CONFLICT),
            code => bail!("GitHub 请求失败（HTTP {code}）"),
        }
    }

    fn decode<T: DeserializeOwned>(response: Response) -> Result<T> {
        const LIMIT: u64 = 16 << 20;
        let mut body = Vec::new();
        Self::success(response)?
            .take(LIMIT + 1)
            .read_to_end(&mut body)
            .context(INVALID)?;
        ensure!(
            body.len() as u64 <= LIMIT,
            "GitHub 文件索引过大，已停止同步"
        );
        serde_json::from_slice(&body).map_err(|_| anyhow::anyhow!(INVALID))
    }

    fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        Self::decode(self.request(Method::GET, path, None, false)?)
    }

    fn post(&self, path: &str, data: Value) -> Result<String> {
        let reply = Self::decode(self.request(Method::POST, path, Some(data), false)?)?;
        Ok(sha(&reply)?.to_owned())
    }

    pub fn download(&self, item: &Item) -> Result<Vec<u8>> {
        let path = format!("/git/blobs/{}", item.sha);
        let response = Self::success(self.request(Method::GET, &path, None, true)?)?;
        let mut body = Vec::new();
        response
            .take(item.size + 1)
            .read_to_end(&mut body)
            .context(INVALID)?;
        ensure!(
            body.len() as u64 == item.size && super::blob_id(&body) == item.sha,
            "云端存档校验失败"
        );
        Ok(body)
    }

    pub fn upload(&self, body: &[u8]) -> Result<String> {
        let id = self.post(
            "/git/blobs",
            json!({"encoding": "base64", "content": STANDARD.encode(body)}),
        )?;
        ensure!(id == super::blob_id(body), "上传文件校验失败");
        Ok(id)
    }

    pub fn inspect(&self, uploading: bool) -> Result<Remote> {
        let info: Repo = self.get("")?;
        ensure!(
            info.private
                && !info.fork
                && !info.archived
                && info.visibility.as_deref().is_none_or(|v| v == "private"),
            DEDICATED
        );
        let branch = info.default_branch;
        ensure!(
            branch
                .split('/')
                .all(|p| !matches!(p, "" | "." | "..") && !p.contains(['?', '#', '%', '\\'])),
            "无法识别仓库默认分支"
        );
        let mut remote = Remote {
            branch,
            head: String::new(),
            tree: String::new(),
            files: BTreeMap::new(),
        };
        let path = format!("/git/ref/heads/{}", remote.branch);
        let mut response = self.request(Method::GET, &path, None, false)?;
        if matches!(response.status().as_u16(), 404 | 409 | 422) {
            // A missing ref alone does not prove the repository is empty.
            let branches: Vec<Value> = self.get("/branches?per_page=1")?;
            ensure!(branches.is_empty(), CONFLICT);
            if !uploading {
                return Ok(remote);
            }
            let seed = json!({"message":"Initialize SaveGit vault",
                "content": STANDARD.encode("# SaveGit\n\nPrivate game saves. Keep this repository private.\n")});
            Self::success(self.request(Method::PUT, "/contents/README.md", Some(seed), false)?)?;
            response = self.request(Method::GET, &path, None, false)?;
        }
        let reference: Value = Self::decode(response)?;
        remote.head = sha(&reference["object"])?.into();
        let commit: Value = self.get(&format!("/git/commits/{}", remote.head))?;
        remote.tree = sha(&commit["tree"])?.into();
        let index: Index = self.get(&format!("/git/trees/{}?recursive=1", remote.tree))?;
        ensure!(!index.truncated, "GitHub 文件索引不完整，已停止同步");
        for it in index.tree {
            if it.kind == "tree"
                && matches!(
                    it.path.as_str(),
                    "savegit-v1" | "savegit-v1/objects" | "savegit-v1/snapshots"
                )
            {
                continue;
            }
            ensure!(
                it.mode == "100644" && it.kind == "blob" && is_hex(&it.sha, 40),
                DEDICATED
            );
            if it.path == "README.md" {
                continue;
            }
            let object =
                it.path.strip_prefix(OBJECTS).is_some_and(|s| is_hex(s, 64)) && it.size <= MAX_FILE;
            let manifest = it.path.starts_with(SNAPSHOTS)
                && manifest_id(&it.path).is_some()
                && it.size <= MAX_MANIFEST;
            ensure!(object || manifest, DEDICATED);
            ensure!(remote.files.insert(it.path.clone(), it).is_none(), INVALID);
        }
        Ok(remote)
    }

    pub fn publish(&self, remote: Remote, items: Vec<Value>) -> Result<()> {
        if items.is_empty() {
            return Ok(());
        }
        let tree = self.post(
            "/git/trees",
            json!({"base_tree": remote.tree, "tree": items}),
        )?;
        let commit = self.post(
            "/git/commits",
            json!({"tree":tree, "parents":[remote.head],"message":"Back up SaveGit snapshots"}),
        )?;
        let path = format!("/git/refs/heads/{}", remote.branch);
        let reply: Value = Self::decode(self.request(
            Method::PATCH,
            &path,
            Some(json!({"sha":commit,"force":false})),
            false,
        )?)?;
        ensure!(sha(&reply["object"])? == commit, CONFLICT);
        Ok(())
    }

    #[cfg(test)]
    pub fn fixture(endpoint: &str) -> Result<Self> {
        let mut client = Self::new("user/saves", "fixture-secret")?;
        client.base_url = format!("{endpoint}/repos/user/saves");
        client.client = Client::builder()
            .no_proxy()
            .redirect(Policy::none())
            .build()?;
        Ok(client)
    }
}
