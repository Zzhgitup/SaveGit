//! Types shared by the native library and the WebAssembly interface.
//! The credential and the full on-disk configuration are never response types.

use serde::{Deserialize, Serialize};

pub const COVERS: [&str; 6] = [
    "暮色哨塔",
    "青山鸟居",
    "霓虹之夜",
    "流沙遗迹",
    "雪峰古堡",
    "星环之境",
];

#[derive(Clone, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Game {
    #[serde(rename = "ID")]
    pub id: String,
    pub name: String,
    pub dir: String,
    pub exe: String,
    pub cover: usize,
    pub star: bool,
    pub auto: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveFile {
    pub path: String,
    pub hash: String,
    pub size: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub game_id: String,
    pub created_at: String,
    pub note: String,
    pub size: u64,
    pub count: usize,
    pub uploaded: bool,
}

#[derive(Clone, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Library {
    pub games: Vec<Game>,
    pub history: Vec<Entry>,
    pub running: Vec<String>,
    pub root: String,
    pub used: u64,
    pub warning: String,
    pub repo: String,
    pub last_sync: String,
    pub auto_sync: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Summary {
    pub count: usize,
    pub size: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    pub add: Vec<String>,
    pub replace: Vec<String>,
    pub keep: Vec<String>,
    pub revision: String,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Help {
    Repository,
    Token,
    Source,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    State,
    PickFolder,
    PickExe,
    Help {
        topic: Help,
    },
    Candidates {
        name: String,
    },
    Inspect {
        dir: String,
    },
    SaveGame {
        game: Game,
        first_backup: bool,
    },
    Favorite {
        id: String,
    },
    Detach {
        id: String,
    },
    Backup {
        id: String,
        note: String,
    },
    Files {
        id: String,
    },
    Verify {
        id: String,
    },
    PreviewRestore {
        id: String,
        dir: String,
    },
    Restore {
        id: String,
        dir: String,
        revision: String,
    },
    Sync {
        repo: String,
        token: String,
        auto: bool,
    },
    Disconnect,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum Reply {
    State(Library),
    Picked(Option<String>),
    Candidates(Vec<String>),
    Inspected(Summary),
    Files(Vec<SaveFile>),
    Preview(Plan),
    Done,
}
