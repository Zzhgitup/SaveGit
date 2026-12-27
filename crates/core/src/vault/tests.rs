use super::*;
use std::fs;
use tempfile::TempDir;

pub(super) fn fixture() -> Result<(TempDir, Vault, Game)> {
    let base = tempfile::tempdir()?;
    let dir = base.path().join("Game");
    fs::create_dir(&dir)?;
    let game = Game {
        name: "游戏".into(),
        id: new_id()?,
        dir: dir.display().to_string(),
        ..Game::default()
    };
    let vault = Vault::open(&base.path().join("Library"))?;
    Ok((base, vault, game))
}

fn put(game: &Game, path: &str, data: &[u8]) {
    let name = Path::new(&game.dir).join(path);
    fs::create_dir_all(name.parent().unwrap()).unwrap();
    fs::write(name, data).unwrap();
}

#[test]
fn go_manifest_uses_identical_git_bytes() -> Result<()> {
    let bytes = include_bytes!("../../tests/fixtures/go-snapshot.json");
    let s = Snapshot::parse(bytes, "193cc01c3d82a6e4c5cd09b810890764")?;
    assert_eq!(s.bytes()?, bytes);
    let (_base, mut vault, game) = fixture()?;
    assert!(vault.import(&s).is_err());
    vault.put_object(&s.files[0], b"original\0\xff")?;
    vault.import(&s)?;
    vault.import(&s)?;
    assert_eq!(vault.list()?.len(), 1);
    let plan = vault.preview(&s, &game)?;
    vault.restore(&s, &game, &plan.revision)?;
    assert_eq!(
        fs::read(Path::new(&game.dir).join("游戏/slot1.sav"))?,
        b"original\0\xff"
    );
    assert_eq!(vault.list()?.len(), 1);
    Ok(())
}

#[test]
fn dedup_preview_restore_and_recover() -> Result<()> {
    let (_base, mut vault, game) = fixture()?;
    put(&game, "进度/slot1", b"one");
    put(&game, "进度/slot2", b"one");
    let dir = Path::new(&game.dir);
    let s = vault.backup(&game, "Chapter one")?;
    assert_eq!(s.size, 6);
    assert_eq!(s.files[0].hash, s.files[1].hash);
    assert_eq!(vault.inspect(dir)?, Summary { count: 2, size: 6 });
    put(&game, "进度/slot1", b"two");
    fs::remove_file(dir.join("进度/slot2"))?;
    put(&game, "extra", b"unrelated");
    let plan = vault.preview(&s, &game)?;
    assert_eq!(plan.replace, ["进度/slot1"]);
    assert_eq!(plan.add, ["进度/slot2"]);
    assert_eq!(plan.keep, ["extra"]);
    assert_eq!(vault.list()?.len(), 1);
    vault.restore(&s, &game, &plan.revision)?;
    assert_eq!(fs::read(dir.join("进度/slot1"))?, b"one");
    assert_eq!(fs::read(dir.join("进度/slot2"))?, b"one");
    assert_eq!(fs::read(dir.join("extra"))?, b"unrelated");
    let safety = vault.list()?.into_iter().find(|x| x.id != s.id).unwrap();
    assert_eq!(safety.note, "恢复前自动备份");
    let rollback = vault.preview(&safety, &game)?;
    vault.restore(&safety, &game, &rollback.revision)?;
    assert_eq!(fs::read(dir.join("进度/slot1"))?, b"two");
    Ok(())
}

#[test]
fn changed_after_preview_or_corrupt_object_never_overwrites_save() -> Result<()> {
    let (_base, mut vault, game) = fixture()?;
    put(&game, "save", b"one");
    let s = vault.backup(&game, "")?;
    let plan = vault.preview(&s, &game)?;
    let path = Path::new(&game.dir).join("save");
    let modified = fs::metadata(&path)?.modified()?;
    put(&game, "save", b"two");
    // Sync tools can preserve timestamps even though the bytes changed.
    fs::File::options()
        .write(true)
        .open(&path)?
        .set_modified(modified)?;
    assert!(vault.restore(&s, &game, &plan.revision).is_err());
    assert_eq!(
        vault.list()?.len(),
        1,
        "stale previews cannot create snapshots"
    );
    let changed = hex::encode(Sha256::digest(b"two"));
    assert!(
        !vault.object_exists(&changed)?,
        "stale previews cannot stage objects"
    );
    let plan = vault.preview(&s, &game)?;
    fs::write(vault.root.join(object_path(&s.files[0].hash)?), "bad")?;
    assert!(vault.verify(&s).is_err());
    assert!(vault.restore(&s, &game, &plan.revision).is_err());
    assert_eq!(fs::read(Path::new(&game.dir).join("save"))?, b"two");
    Ok(())
}

#[test]
fn empty_folder_links_oversized_scope_and_incomplete_restore() -> Result<()> {
    let (base, mut vault, game) = fixture()?;
    let dir = Path::new(&game.dir);
    assert!(vault.backup(&game, "").is_err());
    assert!(vault.inspect(base.path()).is_err());
    assert!(vault.inspect(&vault.root).is_err());
    put(&game, "bad.exe", b"bad");
    assert!(vault.inspect(dir).is_err());
    fs::remove_file(dir.join("bad.exe"))?;
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(base.path(), dir.join("link"))?;
        assert!(vault.inspect(dir).is_err());
        fs::remove_file(dir.join("link"))?;
    }
    put(&game, ".savegit-restore-incomplete/old/save", b"original");
    assert!(vault.backup(&game, "").is_err());
    assert!(vault.list()?.is_empty());
    Ok(())
}

#[test]
fn unsafe_or_ambiguous_manifests_are_rejected() -> Result<()> {
    let bytes = include_bytes!("../../tests/fixtures/go-snapshot.json");
    let mut s: Snapshot = serde_json::from_slice(bytes)?;
    for path in [
        "",
        ".",
        "..",
        "a/../b",
        "../escape",
        "/abs",
        "a//b",
        "a\\b",
        "D:/foo",
        "s:ads",
        "a/x.",
        "nul.sav",
        "aux",
        "COM2.txt",
        "lpt1",
        ".git/config",
        "test.exe",
        ".savegit-restore-bad/state",
        "path/.ssh/id",
        "COM¹.sav",
        "data\0",
    ] {
        s.files[0].path = path.to_owned();
        assert!(s.validate().is_err(), "{path}");
    }
    s.files[0].path = "slot/a".into();
    s.files.push(s.files[0].clone());
    s.size *= 2;
    for path in ["slot/a", "SLOT/A", "Slot/b", "slot", "slot/a/b"] {
        s.files[1].path = path.to_owned();
        assert!(s.validate().is_err(), "{path}");
    }
    s.files[1].path = "slot/b".into();
    s.validate()?;
    s.files[0].hash = "../".into();
    assert!(s.validate().is_err());
    assert!(object_path("a").is_err());
    Ok(())
}

#[test]
fn cloud_inventory_remains_strict_if_a_manifest_is_damaged() -> Result<()> {
    let (_base, mut vault, game) = fixture()?;
    put(&game, "slot", b"kept");
    vault.backup(&game, "")?;
    fs::write(
        vault
            .root
            .join("snapshots/00000000000000000000000000000000.json"),
        b"partial",
    )?;
    assert!(vault.list().is_err());
    Ok(())
}
