use crate::vault::overlap;
use anyhow::{Result, ensure};
use savegit_model::Game;
use std::env;
use std::path::{Path, PathBuf};

fn environment(name: &str) -> Option<PathBuf> {
    env::var_os(name)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

// Use native separators in displayed and persisted paths. Joining a string
// with embedded slashes preserves those separators verbatim on Windows.
fn join_relative(base: &Path, relative: &str) -> PathBuf {
    relative
        .split('/')
        .fold(base.to_owned(), |p, part| p.join(part))
}

fn search_roots() -> Vec<PathBuf> {
    let mut roots: Vec<_> = ["APPDATA", "LOCALAPPDATA"]
        .into_iter()
        .filter_map(environment)
        .collect();
    if let Some(home) = environment("USERPROFILE") {
        roots.extend(
            [
                "Saved Games",
                "Documents/My Games",
                "Documents",
                "AppData/LocalLow",
            ]
            .map(|s| join_relative(&home, s)),
        );
    }
    if let Some(public) = environment("PUBLIC") {
        roots.push(public.join("Documents"));
    }
    roots
}

pub(crate) fn candidates(name: &str) -> Vec<String> {
    find(name, search_roots())
}

fn find(name: &str, roots: Vec<PathBuf>) -> Vec<String> {
    fn key(s: &str) -> String {
        s.to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect()
    }
    let mut result = Vec::new();
    let query = key(name);
    if query.chars().count() < 2 {
        return result;
    }
    // Search only immediate children. Never select a match automatically.
    for root in roots {
        let Ok(children) = root.read_dir() else {
            continue;
        };
        for item in children.flatten() {
            if !item.file_type().is_ok_and(|t| t.is_dir())
                || !key(&item.file_name().to_string_lossy()).contains(&query)
            {
                continue;
            }
            let mut candidate = item.path();
            for part in ["Saved/SaveGames", "SaveGames", "Saves", "Save"] {
                let sub = join_relative(&candidate, part);
                if sub.symlink_metadata().is_ok_and(|m| m.is_dir()) {
                    candidate = sub;
                    break;
                }
            }
            if let Some(text) = candidate.to_str()
                && !result.iter().any(|x| x == text)
            {
                result.push(text.to_owned());
            }
            if result.len() >= 15 {
                return result;
            }
        }
    }
    result
}

pub(crate) fn check_dir(dir: &Path) -> Result<PathBuf> {
    ensure!(
        dir.is_absolute() && dir.parent().is_some(),
        "请选择本机的具体存档子目录"
    );
    #[cfg(windows)]
    ensure!(
        matches!(dir.components().next(), Some(std::path::Component::Prefix(prefix)) if matches!(prefix.kind(), std::path::Prefix::Disk(_))),
        "请选择本地磁盘上的游戏存档"
    );
    let real = dir
        .canonicalize()
        .map_err(|_| anyhow::anyhow!("找不到存档文件夹，请检查路径或重新关联"))?;
    let mut protected = search_roots();
    protected.extend(
        [
            "USERPROFILE",
            "PUBLIC",
            "SystemRoot",
            "ProgramFiles",
            "ProgramData",
        ]
        .into_iter()
        .filter_map(environment),
    );
    if let Some(home) = environment("USERPROFILE") {
        protected.extend(["Desktop", "Downloads", "AppData"].map(|s| home.join(s)));
    }
    for path in protected {
        let Ok(folder) = path.canonicalize() else {
            continue;
        };
        ensure!(
            !folder.starts_with(&real),
            "目录范围过大，请只选择单个游戏的存档子目录"
        );
    }
    Ok(real)
}

pub(crate) fn check_game(game: &Game, games: &[Game]) -> Result<()> {
    let path = Path::new(&game.dir);
    let real = check_dir(path)?;
    for other in games.iter().filter(|x| x.id != game.id) {
        let other_dir = Path::new(&other.dir);
        ensure!(
            !overlap(path, other_dir)
                && !other_dir.canonicalize().is_ok_and(|p| overlap(&real, &p)),
            "该目录与「{}」的存档重叠",
            other.name
        );
    }
    Ok(())
}

#[test]
fn find_only_named_child_and_prefer_save_subfolder() -> Result<()> {
    let root = tempfile::tempdir()?;
    let target = root
        .path()
        .join("Star Game")
        .join("Saved")
        .join("SaveGames");
    std::fs::create_dir_all(&target)?;
    std::fs::create_dir_all(root.path().join("Others/StarGame"))?;
    let roots = vec![root.path().to_owned()];
    assert_eq!(
        find("star-game", roots.clone()),
        [target.display().to_string()]
    );
    assert!(find("-", roots).is_empty());
    Ok(())
}
