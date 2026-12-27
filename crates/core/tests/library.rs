//! Exercise the same boundary as the desktop application. No real games,
//! credentials or remote repositories are needed to run these tests.
use anyhow::Result;
use savegit_core::App;
use savegit_model::{Command, Game, Reply};
use std::fs;
use std::path::Path;

fn register(dir: &Path, id: &str) -> Command {
    Command::SaveGame {
        game: Game {
            name: " 星海冒险 ".to_owned(),
            id: id.to_owned(),
            dir: dir.display().to_string(),
            cover: 5,
            ..Game::default()
        },
        first_backup: true,
    }
}

#[test]
fn register_reload_detach_relink_and_recover() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path().join("Library");
    let old = temp.path().join("旧目录");
    let new = temp.path().join("新目录");
    fs::create_dir_all(old.join("sub"))?;
    fs::create_dir(&new)?;
    fs::write(old.join("slot"), b"original")?;
    let mut app = App::open(&root)?;
    app.execute(register(&old, ""))?;
    let library = app.state()?;
    assert_eq!(library.games[0].name, "星海冒险");
    assert_eq!(library.history.len(), 1);
    assert_eq!(library.used, 8);
    let id = library.games[0].id.clone();
    let snapshot = library.history[0].id.clone();
    assert!(app.execute(register(&old, "")).is_err());
    assert!(app.execute(register(&old.join("sub"), "")).is_err());
    assert!(app.execute(register(temp.path(), "")).is_err());
    assert!(app.execute(register(&root, "")).is_err());
    assert!(app.execute(register(&new, "not-a-game")).is_err());
    app.execute(Command::Favorite { id: id.clone() })?;
    drop(app);

    let mut app = App::open(&root)?;
    let state = app.state()?;
    assert_eq!(state.games.len(), 1);
    assert!(state.games[0].star);
    assert_eq!(state.games[0].cover, 5);
    app.execute(Command::Verify {
        id: snapshot.clone(),
    })?;
    let preview = |dir: &Path| Command::PreviewRestore {
        id: snapshot.clone(),
        dir: dir.display().to_string(),
    };
    assert!(app.execute(preview(&new)).is_err());
    let Reply::Preview(old_plan) = app.execute(preview(&old))? else {
        panic!("missing preview")
    };
    app.execute(Command::Detach { id: id.clone() })?;
    assert!(app.execute(preview(&old)).is_err());
    let detached = app.state()?;
    assert!(detached.games[0].dir.is_empty());
    assert_eq!(detached.history.len(), 1);
    app.execute(register(&new, &id))?;
    assert_eq!(app.state()?.history.len(), 1);
    let restore = |dir: &Path, revision: String| Command::Restore {
        id: snapshot.clone(),
        dir: dir.display().to_string(),
        revision,
    };
    assert!(
        app.execute(restore(&old, old_plan.revision.clone()))
            .is_err()
    );
    assert!(app.execute(restore(&new, old_plan.revision)).is_err());
    assert!(!new.join("slot").exists());
    let Reply::Preview(plan) = app.execute(preview(&new))? else {
        panic!("missing preview")
    };
    assert_eq!(plan.add, ["slot"]);
    app.execute(restore(&new, plan.revision))?;
    assert_eq!(fs::read(new.join("slot"))?, b"original");
    assert_eq!(fs::read(old.join("slot"))?, b"original");
    Ok(())
}

#[test]
fn read_legacy_null_arrays_hide_credentials_and_disconnect() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let config = temp.path().join("library.json");
    fs::write(&config,br#"{"Games":null,"Uploaded":null,"AutoSync":true,"Repo":"player/saves","Protected":"test-data"}"#)?;
    let mut app = App::open(temp.path())?;
    let reply = serde_json::to_string(&app.execute(Command::State)?)?;
    assert!(reply.contains("player/saves"));
    assert!(!reply.contains("test-data") && !reply.contains("Protected"));
    let changed = app.execute(Command::Sync {
        repo: "player/other".into(),
        token: String::new(),
        auto: false,
    });
    assert!(changed.is_err());
    assert!(app.state()?.auto_sync);
    app.execute(Command::Disconnect)?;
    assert!(!fs::read_to_string(&config)?.contains("test-data"));
    let state = App::open(temp.path())?.state()?;
    assert!(!state.auto_sync && state.repo.is_empty() && state.games.is_empty());
    Ok(())
}

#[test]
fn incomplete_config_is_not_overwritten() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let file = temp.path().join("library.json");
    for broken in [r#"{"Games":["#, r#"{"Games":[{"ID":"invalid"}]}"#] {
        fs::write(&file, broken)?;
        assert!(App::open(temp.path()).is_err());
        assert_eq!(fs::read_to_string(&file)?, broken);
    }
    Ok(())
}

#[test]
fn empty_directory_can_be_registered_then_backed_up() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let dir = temp.path().join("Saves");
    fs::create_dir(&dir)?;
    let mut app = App::open(&temp.path().join("Library"))?;
    app.execute(register(&dir, ""))?;
    let state = app.state()?;
    assert_eq!(state.games.len(), 1);
    assert!(state.history.is_empty() && state.warning.contains("首次备份失败"));
    fs::write(dir.join("slot"), b"save")?;
    let backup = Command::Backup {
        id: state.games[0].id.clone(),
        note: " 第一章 ".into(),
    };
    app.execute(backup.clone())?;
    app.execute(backup)?;
    let state = app.state()?;
    assert!(state.warning.is_empty());
    assert_eq!(state.history.len(), 2);
    assert_eq!(state.history[0].note, "第一章");
    assert_eq!(state.used, 4);
    Ok(())
}
