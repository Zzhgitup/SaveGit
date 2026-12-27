//! Exercise the actual HTTP client against a disposable Git database, with
//! explicit publication of staged files on a non-forced ref update only.
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use savegit_model::Game;
use serde_json::Value;
use std::sync::{Arc, Mutex};
use std::thread;
use tiny_http::{Header, Request, Response, Server};

#[derive(Default)]
struct Data {
    files: Option<Vec<Value>>,
    pending: Vec<Value>,
    blobs: HashMap<String, Vec<u8>>,
    updates: usize,
    uploads: usize,
    writes: usize,
    public: bool,
    truncated: bool,
    conflict: bool,
    redirect: bool,
}

impl Data {
    fn serve(&mut self, mut req: Request) {
        let header = |name: &'static str| {
            req.headers()
                .iter()
                .find(|h| h.field.equiv(name))
                .map(|h| h.value.as_str())
        };
        assert_eq!(header("Authorization"), Some("Bearer fixture-secret"));
        let method = req.method().as_str().to_owned();
        let path = req
            .url()
            .strip_prefix("/repos/user/saves")
            .unwrap()
            .to_owned();
        if self.redirect {
            assert_eq!(path, "");
            let target = Header::from_bytes("Location", "/elsewhere").unwrap();
            req.respond(
                Response::from_string("fixture-secret")
                    .with_status_code(307)
                    .with_header(target),
            )
            .unwrap();
            return;
        }
        if let Some(sha) = path.strip_prefix("/git/blobs/") {
            assert_eq!(header("Accept"), Some("application/vnd.github.raw+json"));
            req.respond(Response::from_data(self.blobs[sha].clone()))
                .unwrap();
            return;
        }
        let data: Value = if method == "GET" {
            Value::Null
        } else {
            self.writes += 1;
            serde_json::from_reader(req.as_reader()).unwrap()
        };
        let head = "a".repeat(40);
        let tree = "b".repeat(40);
        let commit = "c".repeat(40);
        let reply = match (method.as_str(), path.as_str()) {
            ("GET", "") => {
                json!({"private":!self.public, "archived":false, "fork":false, "default_branch":"main"})
            }
            ("GET", "/branches?per_page=1") => json!([]),
            ("GET", "/git/ref/heads/main") if self.files.is_none() => {
                req.respond(Response::empty(409)).unwrap();
                return;
            }
            ("GET", "/git/ref/heads/main") => json!({"object":{"sha":head}}),
            ("PUT", "/contents/README.md") => {
                assert!(self.files.is_none());
                self.files = Some(vec![
                    json!({"path":"README.md","mode":"100644","type":"blob","sha":tree}),
                ]);
                json!({})
            }
            ("GET", p) if p == format!("/git/commits/{head}") => json!({"tree":{"sha":tree}}),
            ("GET", p) if p == format!("/git/trees/{tree}?recursive=1") => {
                json!({"tree":self.files,"truncated":self.truncated})
            }
            ("POST", "/git/blobs") => {
                assert_eq!(data["encoding"], "base64");
                let bytes = STANDARD.decode(data["content"].as_str().unwrap()).unwrap();
                let id = blob_id(&bytes);
                self.blobs.insert(id.clone(), bytes);
                self.uploads += 1;
                json!({"sha":id})
            }
            ("POST", "/git/trees") => {
                assert_eq!(data["base_tree"], tree);
                self.pending = data["tree"].as_array().unwrap().clone();
                json!({"sha":tree})
            }
            ("POST", "/git/commits") => {
                assert_eq!(data["parents"], json!([head]));
                assert_eq!(data["tree"], tree);
                json!({"sha":commit})
            }
            ("PATCH", "/git/refs/heads/main") => {
                assert_eq!(data["force"], false);
                assert_eq!(data["sha"], commit);
                if self.conflict {
                    req.respond(Response::empty(422)).unwrap();
                    return;
                }
                for mut file in self.pending.drain(..) {
                    if let Some(content) = file.as_object_mut().unwrap().remove("content") {
                        let body = content.as_str().unwrap().as_bytes().to_vec();
                        let id = blob_id(&body);
                        self.blobs.insert(id.clone(), body);
                        file["sha"] = id.into();
                    }
                    file["size"] = self.blobs[file["sha"].as_str().unwrap()].len().into();
                    self.files.as_mut().unwrap().push(file);
                }
                self.updates += 1;
                json!({"object":{"sha":commit}})
            }
            _ => panic!("unexpected request {method} {path}"),
        };
        req.respond(Response::from_string(reply.to_string()))
            .unwrap();
    }
}

fn fixture(test: impl FnOnce(Github, &Mutex<Data>) -> Result<()>) -> Result<()> {
    let server = Arc::new(Server::http("127.0.0.1:0").unwrap());
    let client = Github::fixture(&format!("http://{}", server.server_addr()))?;
    let data = Arc::new(Mutex::new(Data::default()));
    let worker = {
        let server = server.clone();
        let db = data.clone();
        thread::spawn(move || {
            for req in server.incoming_requests() {
                db.lock().unwrap().serve(req);
            }
        })
    };
    let result = test(client, &data);
    server.unblock();
    worker.join().unwrap();
    result
}

fn backup(vault: &mut Vault, bytes: &[u8]) -> Result<Snapshot> {
    let dir = tempfile::tempdir()?;
    std::fs::write(dir.path().join("slot.sav"), bytes)?;
    let game = Game {
        id: "a".repeat(32),
        dir: dir.path().display().to_string(),
        name: "游戏".into(),
        ..Game::default()
    };
    vault.backup(&game, "章节 <一>")
}

#[test]
fn sync_deduplicates_then_pulls_to_fresh_library() -> Result<()> {
    fixture(|client, data| {
        let first = tempfile::tempdir()?;
        let second = tempfile::tempdir()?;
        let mut a = Vault::open(first.path())?;
        let mut b = Vault::open(second.path())?;
        let s = backup(&mut a, b"one\0\xff")?;
        backup(&mut a, b"one\0\xff")?;
        let ids = merge(&mut a, &client)?;
        assert_eq!(ids.len(), 2);
        assert_eq!(merge(&mut b, &client)?, ids);
        b.verify(&s)?;
        assert_eq!(b.object(&s.files[0])?.unwrap(), b"one\0\xff");
        {
            let db = data.lock().unwrap();
            assert_eq!((db.updates, db.uploads), (1, 1));
            for blob in db.blobs.values() {
                let text = String::from_utf8_lossy(blob);
                assert!(!text.contains("fixture-secret"));
                assert!(!text.contains(first.path().to_str().unwrap()));
            }
        }
        backup(&mut b, b"two")?;
        assert_eq!(merge(&mut b, &client)?.len(), 3);
        assert_eq!(merge(&mut a, &client)?.len(), 3);
        let db = data.lock().unwrap();
        assert_eq!((db.updates, db.uploads), (2, 2));
        Ok(())
    })
}

#[test]
fn rejects_wrong_targets_redirects_and_partial_indexes_without_writing() -> Result<()> {
    for name in ["a/../b", "a/%2f", "a/b?c", "a/..", "user/mine.git/test"] {
        assert!(!github::valid_repo(name));
    }
    fixture(|client, data| {
        let root = tempfile::tempdir()?;
        let mut vault = Vault::open(root.path())?;
        backup(&mut vault, b"content")?;
        for config in [
            Data {
                redirect: true,
                ..Default::default()
            },
            Data {
                public: true,
                ..Default::default()
            },
            Data {
                files: Some(Vec::new()),
                truncated: true,
                ..Default::default()
            },
            Data {
                files: Some(vec![
                    json!({"mode":"100644","path":"code.rs","type":"blob","sha":"0".repeat(40)}),
                ]),
                ..Default::default()
            },
        ] {
            *data.lock().unwrap() = config;
            let e = merge(&mut vault, &client).unwrap_err();
            assert!(!format!("{e:#}").contains("fixture-secret"));
            assert_eq!(data.lock().unwrap().writes, 0);
        }
        Ok(())
    })
}

#[test]
fn concurrent_write_and_corrupt_download_do_not_publish() -> Result<()> {
    fixture(|client, data| {
        let first = tempfile::tempdir()?;
        let second = tempfile::tempdir()?;
        let mut a = Vault::open(first.path())?;
        let mut b = Vault::open(second.path())?;
        let s = backup(&mut a, b"abc")?;
        data.lock().unwrap().conflict = true;
        assert!(merge(&mut a, &client).is_err());
        assert_eq!(data.lock().unwrap().updates, 0);
        data.lock().unwrap().conflict = false;
        merge(&mut a, &client)?;
        data.lock()
            .unwrap()
            .blobs
            .insert(blob_id(b"abc"), b"bad".to_vec());
        assert!(merge(&mut b, &client).is_err());
        assert!(b.list()?.is_empty());
        a.verify(&s)
    })
}
