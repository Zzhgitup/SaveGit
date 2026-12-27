//! SaveGit's local-first application service. The desktop shell serializes all
//! commands and watcher ticks through a single shared instance.
mod cloud;
mod finder;
mod platform;
mod vault;
mod watch;

use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use savegit_model::{COVERS, Command, Entry, Game, Library, Reply};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Instant;
use vault::{Snapshot, Vault};

// Go encodes an empty nil slice as JSON null, including for fields which
// become arrays on the next backup.
fn nullable_vec<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Vec<T>, D::Error> {
    Ok(Option::<Vec<T>>::deserialize(d)?.unwrap_or_default())
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct Config {
    #[serde(deserialize_with = "nullable_vec")]
    games: Vec<Game>,
    repo: String,
    auto_sync: bool,
    last_sync: String,
    #[serde(deserialize_with = "nullable_vec")]
    uploaded: Vec<String>,
    protected: Option<String>,
}

pub struct App {
    root: PathBuf,
    vault: Vault,
    config: Config,
    warning: String,
    tracker: watch::Tracker,
    previous: Vec<String>,
}

impl App {
    pub fn open(root: &Path) -> Result<Self> {
        let vault = Vault::open(root)?;
        let config: Config = vault
            .load_config()?
            .as_deref()
            .map(serde_json::from_slice)
            .transpose()
            .context("游戏库配置读取失败，原文件已保留")?
            .unwrap_or_default();
        let mut ids = HashSet::new();
        for game in &config.games {
            ensure!(
                vault::is_hex(&game.id, 32) && ids.insert(&game.id) && game.cover < COVERS.len(),
                "游戏库中的游戏编号或封面无效，原文件已保留"
            );
        }
        Ok(Self {
            root: root.to_owned(),
            vault,
            config,
            warning: String::new(),
            tracker: watch::Tracker::default(),
            previous: Vec::new(),
        })
    }

    fn persist(&mut self, next: Config) -> Result<()> {
        self.vault.save_config(&serde_json::to_vec_pretty(&next)?)?;
        self.config = next;
        Ok(())
    }

    fn process_status(&self) -> Result<Vec<String>> {
        let paths = self
            .config
            .games
            .iter()
            .map(|g| g.exe.as_str())
            .filter(|p| !p.is_empty())
            .collect::<Vec<_>>();
        platform::running(&paths)
    }

    pub fn state(&self) -> Result<Library> {
        let cfg = &self.config;
        let mut state = Library {
            games: cfg.games.clone(),
            repo: cfg.repo.clone(),
            last_sync: cfg.last_sync.clone(),
            auto_sync: cfg.auto_sync,
            root: self.root.display().to_string(),
            ..Library::default()
        };
        let mut warnings = Vec::new();
        if !self.warning.is_empty() {
            warnings.push(self.warning.clone());
        }
        match self.process_status() {
            Ok(running) => state.running = running,
            Err(err) => warnings.push(err.to_string()),
        }
        let uploaded: HashSet<_> = cfg.uploaded.iter().collect();
        let mut games: HashSet<_> = cfg.games.iter().map(|g| g.id.clone()).collect();
        let mut seen = HashSet::new();
        let mut invalid = Vec::new();
        let rows = self.vault.map_snapshots(
            |s| {
                let count = s.files.len();
                for file in s.files {
                    if seen.insert(file.hash) {
                        state.used = state
                            .used
                            .checked_add(file.size)
                            .context("快照库大小超出限制")?;
                    }
                }
                Ok((
                    s.name,
                    Entry {
                        uploaded: !cfg.repo.is_empty() && uploaded.contains(&s.id),
                        id: s.id,
                        game_id: s.game_id,
                        created_at: s.created_at,
                        note: s.note,
                        size: s.size,
                        count,
                    },
                ))
            },
            |id, _| {
                invalid.push(id.to_owned());
                Ok(())
            },
        )?;
        if let Some(id) = invalid.first() {
            warnings.push(format!(
                "有 {} 份快照清单无法读取，已保留原文件。请检查 snapshots/{}.json。修复前无法同步，其他快照仍可使用。",
                invalid.len(),id
            ));
        }
        state.warning = warnings.join("。");
        for (name, entry) in rows {
            if games.insert(entry.game_id.clone()) {
                state.games.push(Game {
                    id: entry.game_id.clone(),
                    name,
                    cover: state.games.len() % COVERS.len(),
                    ..Game::default()
                });
            }
            state.history.push(entry);
        }
        Ok(state)
    }

    fn save_game(&mut self, mut game: Game) -> Result<String> {
        game.name = game.name.trim().to_owned();
        game.dir = game.dir.trim().to_owned();
        game.exe = game.exe.trim().to_owned();
        ensure!(
            !game.name.is_empty() && game.name.len() <= 512 && game.cover < COVERS.len(),
            "请检查游戏名称和封面"
        );
        if game.exe.is_empty() {
            game.auto = false;
        } else {
            let path = Path::new(&game.exe);
            ensure!(
                path.is_absolute()
                    && path.is_file()
                    && path
                        .extension()
                        .is_some_and(|s| s.eq_ignore_ascii_case("exe")),
                "请选择有效的游戏 EXE 文件"
            );
        }
        finder::check_game(&game, &self.config.games)?;
        self.vault.inspect(Path::new(&game.dir))?;
        let mut next = self.config.clone();
        if game.id.is_empty() {
            game.id = vault::new_id()?;
        } else if !next.games.iter().any(|g| g.id == game.id) {
            ensure!(
                self.state()?.history.iter().any(|s| s.game_id == game.id),
                "未找到这款游戏的历史记录"
            );
        }
        let id = game.id.clone();
        match next.games.iter_mut().find(|g| g.id == id) {
            Some(original) => *original = game,
            None => next.games.push(game),
        }
        self.persist(next)?;
        Ok(id)
    }

    fn available(&self, id: &str) -> Result<Game> {
        let game = self
            .config
            .games
            .iter()
            .find(|g| g.id == id)
            .context("请先关联本机存档文件夹")?;
        finder::check_game(game, &self.config.games)?;
        if !game.exe.is_empty() {
            ensure!(
                platform::running(&[&game.exe])?.is_empty(),
                "游戏仍在运行或进程状态不明，请退出后再试"
            );
        }
        Ok(game.clone())
    }

    fn restore_target(&self, id: &str, dir: &str) -> Result<(Snapshot, Game)> {
        let snapshot = self.vault.get(id)?;
        let game = self.available(&snapshot.game_id)?;
        ensure!(game.dir == dir, "恢复目录已变更，请重新确认");
        Ok((snapshot, game))
    }

    fn backup(&mut self, id: &str, note: &str) -> Result<()> {
        let game = self.available(id)?;
        self.vault.backup(&game, note)?;
        self.warning.clear();
        if self.config.auto_sync
            && let Err(e) = self.sync(self.config.repo.clone(), "", true)
        {
            self.warning = format!("本地快照已保存，云同步失败：{e:#}");
        }
        Ok(())
    }

    fn sync(&mut self, repo: String, token: &str, auto: bool) -> Result<()> {
        self.sync_with(&repo, token, auto, cloud::sync)
    }

    fn sync_with(
        &mut self,
        repo: &str,
        token: &str,
        auto: bool,
        transfer: impl FnOnce(&mut Vault, &str, &str) -> Result<Vec<String>>,
    ) -> Result<()> {
        let mut next = self.config.clone();
        let repo = repo.trim();
        let token = token.trim();
        let key = if token.is_empty() {
            ensure!(
                !repo.is_empty() && repo == next.repo,
                "请为该仓库填写访问令牌"
            );
            let encrypted =
                STANDARD.decode(next.protected.as_ref().context("请填写 GitHub 令牌")?)?;
            String::from_utf8(platform::protect(&encrypted, true)?)
                .context("无法解密令牌，请重新输入")?
        } else {
            next.protected = Some(STANDARD.encode(platform::protect(token.as_bytes(), false)?));
            token.to_owned()
        };
        next.uploaded = transfer(&mut self.vault, repo, &key)?;
        next.repo = repo.into();
        next.auto_sync = auto;
        next.last_sync = vault::now();
        self.persist(next)?;
        self.warning.clear();
        Ok(())
    }

    pub fn execute(&mut self, command: Command) -> Result<Reply> {
        use Command::*;
        match command {
            State => {}
            PickFolder | PickExe | Help { .. } => bail!("请从桌面窗口使用此功能"),
            Candidates { name } => return Ok(Reply::Candidates(finder::candidates(&name))),
            Inspect { dir } => {
                let path = Path::new(&dir);
                finder::check_dir(path)?;
                return Ok(Reply::Inspected(self.vault.inspect(path)?));
            }
            SaveGame { game, first_backup } => {
                let new = game.id.is_empty();
                let id = self.save_game(game)?;
                if new
                    && first_backup
                    && let Err(error) = self.backup(&id, "首次备份")
                {
                    self.warning = format!("游戏已添加，首次备份失败：{error:#}");
                }
            }
            Favorite { id } => {
                let mut next = self.config.clone();
                let game = next
                    .games
                    .iter_mut()
                    .find(|g| g.id == id)
                    .context("请先关联游戏")?;
                game.star = !game.star;
                self.persist(next)?;
            }
            Detach { id } => {
                let mut next = self.config.clone();
                next.games.retain(|g| g.id != id);
                ensure!(next.games.len() < self.config.games.len(), "请先关联游戏");
                self.persist(next)?;
            }
            Backup { id, note } => self.backup(&id, &note)?,
            Files { id } => return Ok(Reply::Files(self.vault.get(&id)?.files)),
            Verify { id } => {
                self.vault.verify(&self.vault.get(&id)?)?;
                return Ok(Reply::Done);
            }
            PreviewRestore { id, dir } => {
                let (s, game) = self.restore_target(&id, &dir)?;
                return Ok(Reply::Preview(self.vault.preview(&s, &game)?));
            }
            Restore { id, dir, revision } => {
                let (s, game) = self.restore_target(&id, &dir)?;
                self.vault.restore(&s, &game, &revision)?;
            }
            Sync { repo, token, auto } => self.sync(repo, &token, auto)?,
            Disconnect => {
                self.persist(Config {
                    games: self.config.games.clone(),
                    ..Config::default()
                })?;
                self.warning.clear();
            }
        }
        Ok(Reply::State(self.state()?))
    }

    /// Returns the event to emit. Failed process queries never imply a game exit.
    pub fn tick(&mut self, now: Instant) -> Option<&'static str> {
        let running = self.process_status().ok()?;
        let watched = self
            .config
            .games
            .iter()
            .filter(|g| g.auto)
            .map(|g| g.exe.as_str())
            .collect::<Vec<_>>();
        let exited = self.tracker.update(now, &watched, &running);
        let changed = self.previous != running;
        self.previous = running;
        let games = self
            .config
            .games
            .iter()
            .filter(|g| g.auto && exited.contains(&g.exe))
            .cloned()
            .collect::<Vec<_>>();
        if games.is_empty() {
            return changed.then_some("status");
        }
        let mut warnings = Vec::new();
        for game in games {
            match self.backup(&game.id, "退出游戏时自动备份") {
                Err(error) => warnings.push(format!("{} 自动备份失败：{error:#}", game.name)),
                Ok(()) if !self.warning.is_empty() => warnings.push(self.warning.clone()),
                _ => {}
            }
        }
        self.warning = warnings.join("。");
        Some("changed")
    }
}

#[cfg(all(test, windows))]
#[test]
fn encrypted_credential_survives_restart_only_for_the_saved_repository() -> Result<()> {
    let base = tempfile::tempdir()?;
    let mut app = App::open(base.path())?;
    let fake = "not-a-real-credential";
    let transfer = |_: &mut Vault, repo: &str, value: &str| {
        assert_eq!(repo, "player/saves");
        assert_eq!(value, fake);
        Ok(Vec::new())
    };
    app.sync_with("player/saves", fake, true, transfer)?;
    assert!(!std::fs::read_to_string(base.path().join("library.json"))?.contains(fake));
    drop(app);
    let mut app = App::open(base.path())?;
    app.sync_with("player/saves", "", true, transfer)?;
    assert!(app.sync_with("player/other", "", true, transfer).is_err());
    app.execute(Command::Disconnect)?;
    assert!(app.sync_with("player/saves", "", true, transfer).is_err());
    Ok(())
}
