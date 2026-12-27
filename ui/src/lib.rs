//! SaveGit's desktop interface, compiled to WebAssembly. Tauri owns all disk,
//! credential and network access. The UI only stores local view preferences.
mod bridge;
mod catalog;
mod controls;
mod library;
mod navigation;
mod settings;
mod sheets;

use bridge::{preference, remember};
use catalog::{Catalog, Filter, bytes, time};
use controls::*;
use gloo_events::EventListener;
use gloo_timers::callback::Timeout;
use savegit_model::{Command, Entry, Game, Help, Plan, Reply, SaveFile, Summary};
use wasm_bindgen::{JsCast, prelude::wasm_bindgen};
use web_sys::{CustomEvent, HtmlDialogElement, HtmlElement};
use yew::prelude::*;

#[wasm_bindgen(start)]
pub fn start() {
    yew::Renderer::<Ui>::new().render();
}

const PAGE_SIZE: usize = 40;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Page {
    #[default]
    Library,
    Favorites,
    History,
    Cloud,
    Settings,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Sheet {
    #[default]
    None,
    Edit,
    Backup,
    Details,
    Restore,
    Sync,
    Disconnect,
    Detach,
    Guide,
    Auto,
}

#[derive(Default)]
struct Editor {
    game: Game,
    first_backup: bool,
    scan: Option<Summary>,
    candidates: Option<Vec<String>>,
}

#[derive(Default)]
struct Inspector {
    entry: Option<Entry>,
    dir: String,
    files: Vec<SaveFile>,
    plan: Option<Plan>,
    filter: String,
    limit: usize,
    group: String,
    confirmed: bool,
    verified: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Task {
    Load,
    Refresh,
    Auto,
    Save,
    Star,
    Detach,
    Backup,
    Files,
    Verify,
    Preview,
    Restore,
    Connect,
    Disconnect,
    PickFolder,
    PickExe,
    Inspect,
    Candidates,
    Help,
}

impl Task {
    fn label(self) -> &'static str {
        match self {
            Self::Save => "正在保存游戏",
            Self::Star => "正在更新收藏",
            Self::Detach => "正在取消关联",
            Self::Backup => "正在创建快照",
            Self::Files => "正在读取文件清单",
            Self::Verify => "正在校验快照",
            Self::Preview => "正在比对本机文件",
            Self::Restore => "正在恢复存档",
            Self::Connect => "正在同步快照",
            Self::Disconnect => "正在断开连接",
            Self::PickFolder | Self::PickExe => "正在选择文件或目录",
            Self::Inspect => "正在检查文件夹",
            Self::Candidates => "正在查找存档位置",
            Self::Help => "正在打开浏览器",
            Self::Load | Self::Refresh | Self::Auto => "正在读取游戏库",
        }
    }
}

#[derive(Clone)]
enum Msg {
    Go(Page),
    OpenGame(String),
    Back,
    Collapse,
    Grid(bool),
    Query(String),
    Kind(String),
    Sort(String),
    Status(String),
    GameFilter(String),
    Reset,
    More,
    Edit(Option<Game>),
    Name(String),
    Dir(String),
    Exe(String),
    Cover(usize),
    ToggleAuto,
    ToggleFirst,
    Choose(String),
    Save,
    Star(String),
    Detach,
    Backup(Game),
    Note(String),
    Create,
    Details(Entry),
    Mark(String),
    FileFilter(String),
    Group(String),
    MoreFiles,
    Verify,
    Preview,
    Confirm,
    Restore,
    Repo(String),
    Token(String),
    AutoSync,
    Connect,
    Show(Sheet),
    Close,
    ClearError,
    EndNotice,
    Shortcut(String),
    Event(String),
    Run(Task, Command),
    Complete(Task, Box<Result<Reply, String>>),
}

#[derive(Default)]
struct Ui {
    catalog: Catalog,
    ready: bool,
    page: Page,
    selected: String,
    filter: Filter,
    previous_filter: Option<Filter>,
    limit: usize,
    grid: bool,
    collapsed: bool,
    sheet: Sheet,
    dialog: NodeRef,
    focus: Option<&'static str>,
    scroll_top: bool,
    editor: Editor,
    inspector: Inspector,
    note: String,
    repo: String,
    token: String,
    auto_sync: bool,
    task: Option<Task>,
    pending_refresh: Option<Task>,
    error: String,
    notice: String,
    timer: Option<Timeout>,
    _listeners: Vec<EventListener>,
}

type Ctx = Context<Ui>;

impl Component for Ui {
    type Message = Msg;
    type Properties = ();

    fn create(ctx: &Ctx) -> Self {
        let window = web_sys::window().unwrap();
        let link = ctx.link().clone();
        let keys = EventListener::new_with_options(
            &window,
            "keydown",
            gloo_events::EventListenerOptions::enable_prevent_default(),
            move |event| {
                let Some(key) = event.dyn_ref::<KeyboardEvent>() else {
                    return;
                };
                if key.is_composing() || key.repeat() {
                    return;
                }
                let ch = key.key().to_lowercase();
                if key.ctrl_key()
                    && !key.alt_key()
                    && matches!(ch.as_str(), "n" | "f" | "b" | "1" | "2" | "3" | "4" | ",")
                {
                    key.prevent_default();
                    link.send_message(Msg::Shortcut(ch));
                } else if (ch == "arrowleft" && key.alt_key()) || ch == "escape" {
                    link.send_message(Msg::Shortcut(ch));
                }
            },
        );
        let link = ctx.link().clone();
        let events = EventListener::new(&window, "savegit", move |event| {
            if let Some(detail) = event
                .dyn_ref::<CustomEvent>()
                .and_then(|e| e.detail().as_string())
            {
                link.send_message(Msg::Event(detail));
            }
        });
        ctx.link()
            .send_message(Msg::Run(Task::Load, Command::State));
        Self {
            grid: preference("layout") != "list",
            collapsed: preference("sidebar") == "compact",
            filter: Filter {
                sort: preference("sort"),
                pins: preference("bookmarks")
                    .split(',')
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .collect(),
                ..Filter::default()
            },
            limit: PAGE_SIZE,
            _listeners: vec![keys, events],
            ..Self::default()
        }
    }

    fn update(&mut self, ctx: &Ctx, msg: Msg) -> bool {
        // A refresh can wait behind a large background backup. Keep text edits
        // and navigation responsive, but serialize requests to the native service.
        let editing = matches!(self.task, Some(Task::Refresh | Task::Auto))
            && matches!(
                msg,
                Msg::Query(_)
                    | Msg::FileFilter(_)
                    | Msg::Name(_)
                    | Msg::Dir(_)
                    | Msg::Exe(_)
                    | Msg::Note(_)
                    | Msg::Repo(_)
                    | Msg::Token(_)
                    | Msg::Close
                    | Msg::Go(_)
                    | Msg::Back
                    | Msg::Grid(_)
                    | Msg::Collapse
                    | Msg::OpenGame(_)
                    | Msg::ToggleFirst
                    | Msg::ToggleAuto
                    | Msg::AutoSync
                    | Msg::Confirm
                    | Msg::Kind(_)
                    | Msg::Status(_)
                    | Msg::Sort(_)
                    | Msg::GameFilter(_)
            );
        if self.task.is_some()
            && !editing
            && !matches!(msg, Msg::Complete(..) | Msg::Event(_) | Msg::EndNotice)
        {
            return false;
        }
        match msg {
            Msg::Event(event) => {
                if event == "working" {
                    self.notify(ctx, "正在处理存档，请稍后关闭窗口");
                } else {
                    let task = if event == "changed" {
                        Task::Auto
                    } else {
                        Task::Refresh
                    };
                    if self.task.is_some() {
                        if self.pending_refresh != Some(Task::Auto) {
                            self.pending_refresh = Some(task);
                        }
                    } else {
                        self.run(ctx, task, Command::State);
                    }
                }
            }
            Msg::Run(task, cmd) => self.run(ctx, task, cmd),
            Msg::Complete(task, result) => {
                self.task = None;
                match *result {
                    Ok(reply) => self.complete(ctx, task, reply),
                    Err(error) => {
                        self.error = error;
                        // A failed sync may have pulled valid snapshots. A failed
                        // restore may have created a local safety copy.
                        if matches!(task, Task::Restore | Task::Connect) {
                            self.inspector.confirmed = false;
                            self.pending_refresh = Some(Task::Refresh);
                        }
                    }
                }
                if self.task.is_none()
                    && let Some(task) = self.pending_refresh.take()
                {
                    self.run(ctx, task, Command::State);
                }
            }
            Msg::Go(page) => self.go(page),
            Msg::OpenGame(id) => {
                self.token.clear();
                if self.selected.is_empty() {
                    self.previous_filter = Some(self.filter.clone());
                }
                self.selected = id.clone();
                self.reset_search();
                self.filter.game = id;
                self.scroll_top = true;
                self.focus = Some("page-title");
            }
            Msg::Back => {
                self.selected.clear();
                if let Some(mut old) = self.previous_filter.take() {
                    old.pins = self.filter.pins.clone();
                    self.filter = old;
                }
                self.scroll_top = true;
                self.focus = Some("page-title");
            }
            Msg::Collapse => {
                self.collapsed = !self.collapsed;
                remember(
                    "sidebar",
                    if self.collapsed {
                        "compact"
                    } else {
                        "expanded"
                    },
                );
                self.focus = Some("sidebar-toggle");
            }
            Msg::Grid(grid) => {
                self.grid = grid;
                remember("layout", if grid { "grid" } else { "list" });
            }
            Msg::Query(text) => {
                self.filter.query = text;
                self.limit = PAGE_SIZE;
            }
            Msg::Kind(value) => self.filter.kind = value,
            Msg::Sort(value) => {
                remember("sort", &value);
                self.filter.sort = value;
            }
            Msg::Status(value) => {
                self.filter.status = value;
                self.limit = PAGE_SIZE;
            }
            Msg::GameFilter(id) => {
                self.filter.game = id;
                self.limit = PAGE_SIZE;
            }
            Msg::Reset => {
                self.reset_search();
                self.filter.game = self.selected.clone();
            }
            Msg::More => self.limit += PAGE_SIZE,
            Msg::Show(sheet) => self.show(sheet),
            Msg::Close => self.dismiss(),
            Msg::EndNotice => self.notice.clear(),
            Msg::ClearError => self.error.clear(),
            Msg::Shortcut(ch) => self.shortcut(ctx, &ch),
            Msg::Edit(game) => {
                self.editor = Editor {
                    first_backup: game.is_none(),
                    game: game.unwrap_or_else(|| Game {
                        cover: self.catalog.library.games.len() % savegit_model::COVERS.len(),
                        ..Game::default()
                    }),
                    ..Editor::default()
                };
                self.show(Sheet::Edit);
            }
            Msg::Name(name) => {
                self.editor.game.name = name;
                self.editor.candidates = None;
            }
            Msg::Dir(dir) => {
                self.editor.game.dir = dir;
                self.editor.scan = None;
                self.editor.candidates = None;
            }
            Msg::Choose(dir) => self.choose(ctx, dir),
            Msg::Exe(exe) => {
                self.editor.game.exe = exe;
            }
            Msg::ToggleAuto => self.editor.game.auto = !self.editor.game.auto,
            Msg::ToggleFirst => self.editor.first_backup = !self.editor.first_backup,
            Msg::Cover(i) => self.editor.game.cover = i,
            Msg::Save => self.run(
                ctx,
                Task::Save,
                Command::SaveGame {
                    game: self.editor.game.clone(),
                    first_backup: self.editor.first_backup,
                },
            ),
            Msg::Star(id) => self.run(ctx, Task::Star, Command::Favorite { id }),
            Msg::Detach => self.run(
                ctx,
                Task::Detach,
                Command::Detach {
                    id: self.editor.game.id.clone(),
                },
            ),
            Msg::Backup(game) => {
                self.editor.game = game;
                self.note.clear();
                self.show(Sheet::Backup);
            }
            Msg::Note(note) => self.note = note,
            Msg::Create => self.run(
                ctx,
                Task::Backup,
                Command::Backup {
                    id: self.editor.game.id.clone(),
                    note: self.note.clone(),
                },
            ),
            Msg::Details(s) => {
                let id = s.id.clone();
                let dir = self
                    .catalog
                    .game(&s.game_id)
                    .map(|g| g.dir.clone())
                    .unwrap_or_default();
                self.inspector = Inspector {
                    entry: Some(s),
                    dir,
                    limit: PAGE_SIZE,
                    ..Inspector::default()
                };
                self.show(Sheet::Details);
                self.run(ctx, Task::Files, Command::Files { id });
            }
            Msg::Mark(id) => {
                if !self.filter.pins.remove(&id) {
                    self.filter.pins.insert(id);
                }
                let marks = self
                    .filter
                    .pins
                    .iter()
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(",");
                if !remember("bookmarks", &marks) {
                    self.error = "本机偏好设置不可写，书签仅本次有效。".into();
                }
            }
            Msg::FileFilter(value) => {
                self.inspector.filter = value;
                self.inspector.limit = PAGE_SIZE;
            }
            Msg::MoreFiles => self.inspector.limit += PAGE_SIZE,
            Msg::Group(group) => {
                self.inspector.group = group;
                self.inspector.limit = PAGE_SIZE;
                self.inspector.filter.clear();
            }
            Msg::Verify => self.run(
                ctx,
                Task::Verify,
                Command::Verify {
                    id: self.snapshot_id(),
                },
            ),
            Msg::Preview => self.run(
                ctx,
                Task::Preview,
                Command::PreviewRestore {
                    id: self.snapshot_id(),
                    dir: self.inspector.dir.clone(),
                },
            ),
            Msg::Confirm => self.inspector.confirmed = !self.inspector.confirmed,
            Msg::Restore => {
                if let Some(plan) = &self.inspector.plan
                    && self.inspector.confirmed
                {
                    self.run(
                        ctx,
                        Task::Restore,
                        Command::Restore {
                            id: self.snapshot_id(),
                            dir: self.inspector.dir.clone(),
                            revision: plan.revision.clone(),
                        },
                    );
                }
            }
            Msg::Repo(repo) => self.repo = repo,
            Msg::Token(token) => self.token = token,
            Msg::AutoSync => self.auto_sync = !self.auto_sync,
            Msg::Connect => {
                let token = std::mem::take(&mut self.token);
                self.run(
                    ctx,
                    Task::Connect,
                    Command::Sync {
                        repo: self.repo.trim().into(),
                        token,
                        auto: self.auto_sync,
                    },
                )
            }
        }
        true
    }

    fn rendered(&mut self, _ctx: &Ctx, _first: bool) {
        let document = web_sys::window().unwrap().document().unwrap();
        if let Some(dialog) = self.dialog.cast::<HtmlDialogElement>() {
            if self.sheet == Sheet::None && dialog.open() {
                dialog.close()
            }
            if self.sheet != Sheet::None && !dialog.open() {
                let _ = dialog.show_modal();
            }
        }
        if let Some(id) = self.focus.take()
            && let Some(el) = document.get_element_by_id(id)
            && let Ok(el) = el.dyn_into::<HtmlElement>()
        {
            let _ = el.focus();
        }
        if self.scroll_top {
            if let Some(main) = document.get_element_by_id("main") {
                main.set_scroll_top(0);
            }
            self.scroll_top = false;
        }
    }

    fn view(&self, ctx: &Ctx) -> Html {
        self.shell(ctx)
    }
}

impl Ui {
    fn run(&mut self, ctx: &Ctx, task: Task, command: Command) {
        if !matches!(task, Task::Auto | Task::Refresh) {
            self.error.clear();
            self.notice.clear();
        }
        if task == Task::Verify {
            self.inspector.verified = false;
        }
        self.task = Some(task);
        ctx.link().send_future(async move {
            Msg::Complete(task, Box::new(bridge::dispatch(command).await))
        });
    }

    fn complete(&mut self, ctx: &Ctx, task: Task, reply: Reply) {
        match reply {
            Reply::State(state) => {
                self.ready = true;
                self.catalog = Catalog::new(state);
                if matches!(task, Task::Load | Task::Connect | Task::Disconnect) {
                    self.reset_cloud();
                }
                if task == Task::Auto && self.catalog.library.warning.is_empty() {
                    self.notify(ctx, "已自动备份游戏存档");
                }
                if matches!(task, Task::Load | Task::Refresh | Task::Auto) {
                    return;
                }
                self.dismiss();
                match task {
                    Task::Save => {
                        let new = self.editor.game.id.is_empty();
                        if new {
                            self.go(Page::Library);
                        }
                        self.notify(
                            ctx,
                            if !new {
                                "游戏设置已保存"
                            } else if self.editor.first_backup
                                && self.catalog.library.warning.is_empty()
                            {
                                "游戏已添加，已创建首次快照"
                            } else {
                                "游戏已添加"
                            },
                        );
                    }
                    Task::Backup => self.notify(ctx, "已创建本地快照"),
                    Task::Restore => self.notify(ctx, "已恢复存档，请在游戏中检查进度"),
                    Task::Detach => {
                        self.go(Page::Library);
                        self.notify(ctx, "已取消关联，存档和快照均已保留");
                    }
                    Task::Connect => self.notify(ctx, "云端同步完成"),
                    Task::Disconnect => self.notify(ctx, "已移除本机的连接信息"),
                    _ => {}
                }
            }
            Reply::Picked(Some(path)) => {
                if self.editor.game.name.is_empty() {
                    let name = path.rsplit(['/', '\\']).next().unwrap_or_default();
                    self.editor.game.name = name.strip_suffix(".exe").unwrap_or(name).to_owned();
                }
                if task == Task::PickFolder {
                    self.choose(ctx, path);
                } else {
                    self.editor.game.exe = path;
                    self.editor.game.auto = true;
                }
            }
            Reply::Picked(None) => {}
            Reply::Inspected(summary) => {
                if summary.count == 0 {
                    self.editor.first_backup = false;
                }
                self.editor.scan = Some(summary);
            }
            Reply::Candidates(paths) => self.editor.candidates = Some(paths),
            Reply::Files(files) => self.inspector.files = files,
            Reply::Preview(plan) => {
                self.inspector.group = if !plan.replace.is_empty() {
                    "replace"
                } else {
                    "add"
                }
                .into();
                self.inspector.plan = Some(plan);
                self.inspector.confirmed = false;
                self.show(Sheet::Restore);
            }
            Reply::Done => {
                if task == Task::Verify {
                    self.inspector.verified = true;
                    self.notify(ctx, "完整性校验通过");
                }
            }
        }
    }

    fn snapshot_id(&self) -> String {
        self.inspector
            .entry
            .as_ref()
            .map(|s| s.id.clone())
            .unwrap_or_default()
    }

    fn choose(&mut self, ctx: &Ctx, dir: String) {
        self.editor.game.dir = dir.clone();
        self.editor.scan = None;
        self.editor.candidates = None;
        self.run(ctx, Task::Inspect, Command::Inspect { dir });
    }

    fn reset_cloud(&mut self) {
        self.repo = self.catalog.library.repo.clone();
        self.auto_sync = self.catalog.library.auto_sync;
        self.token.clear();
    }

    fn notify(&mut self, ctx: &Ctx, text: &str) {
        self.notice = text.into();
        let link = ctx.link().clone();
        self.timer = Some(Timeout::new(3500, move || {
            link.send_message(Msg::EndNotice)
        }));
    }

    fn show(&mut self, sheet: Sheet) {
        self.error.clear();
        self.notice.clear();
        self.sheet = sheet;
        self.inspector.filter.clear();
        self.inspector.limit = PAGE_SIZE;
        self.inspector.confirmed = false;
        self.focus = Some(match sheet {
            Sheet::Edit => "game-name",
            Sheet::Backup => "note",
            _ => "sheet-title",
        });
    }

    fn dismiss(&mut self) {
        self.sheet = Sheet::None;
        self.inspector = Inspector::default();
        self.error.clear();
    }

    fn reset_search(&mut self) {
        self.filter.query.clear();
        self.filter.game.clear();
        self.filter.status.clear();
        self.filter.kind.clear();
        self.limit = PAGE_SIZE;
    }

    fn go(&mut self, page: Page) {
        self.dismiss();
        self.selected.clear();
        self.page = page;
        self.previous_filter = None;
        self.reset_search();
        self.reset_cloud();
        self.scroll_top = true;
        self.focus = Some("page-title");
    }

    fn shortcut(&mut self, ctx: &Ctx, key: &str) {
        if self.sheet != Sheet::None {
            if key == "f" {
                self.focus = Some("file-query");
            }
            // Native dialog cancel handles Escape and returns focus to its opener.
            return;
        }
        match key {
            "n" => ctx.link().send_message(Msg::Edit(None)),
            "b" => ctx.link().send_message(Msg::Collapse),
            "1" => self.go(Page::Library),
            "2" => self.go(Page::Favorites),
            "3" => self.go(Page::History),
            "4" => self.go(Page::Cloud),
            "," => self.go(Page::Settings),
            "f" => self.focus = Some("search"),
            "escape" if !self.filter.query.is_empty() => self.filter.query.clear(),
            "escape" | "arrowleft" if !self.selected.is_empty() => {
                ctx.link().send_message(Msg::Back)
            }
            _ => {}
        }
    }
}
