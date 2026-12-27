use super::*;

const NAV: [(Page, &str, &str); 4] = [
    (Page::Library, "游戏库", "gamepad-2"),
    (Page::Favorites, "我的收藏", "star"),
    (Page::History, "快照历史", "history"),
    (Page::Cloud, "云端同步", "cloud"),
];

impl Ui {
    pub(super) fn shell(&self, ctx: &Ctx) -> Html {
        let current = self.catalog.game(&self.selected);
        let library = &self.catalog.library;
        let working = self
            .task
            .filter(|t| !matches!(t, Task::Auto | Task::Refresh | Task::Load));
        html! { <div class={classes!("shell", self.collapsed.then_some("compact-sidebar"))}>
            {self.sidebar(ctx)}
            <main id="main">
                {self.toolbar(ctx,current)}
                <div class="content">
                    if self.sheet==Sheet::None && !self.error.is_empty() { {alert(ctx,&self.error)} }
                    if !library.warning.is_empty() {
                        <div class="alert warning" role="status">{icon("triangle-alert")}{&library.warning}</div>
                    }
                    if !self.ready {
                        if self.task.is_some() {
                            <div class="startup" role="status">{icon("loader-circle")}{"正在打开游戏库…"}</div>
                        } else {
                            {empty(ctx,"database","无法打开游戏库","请确认桌面服务已启动，再试一次。",Some(("重新加载",Msg::Run(Task::Load,Command::State))))}
                        }
                    } else if let Some(g)=current {
                        {self.game_detail(ctx,g)}
                    } else {
                        {match self.page {
                            Page::Library if library.games.is_empty()=>self.welcome(ctx),
                            Page::Library|Page::Favorites=>self.shelf(ctx),
                            Page::History=>self.history(ctx,None),
                            Page::Cloud=>self.cloud(ctx),
                            Page::Settings=>self.settings(ctx),
                        }}
                    }
                </div>
            </main>
            <dialog ref={self.dialog.clone()} aria-labelledby="sheet-title"
                oncancel={ctx.link().callback(|e:Event| {e.prevent_default(); Msg::Close})}>
                if self.sheet != Sheet::None {
                    {self.sheet_content(ctx)}
                    {self.feedback(working)}
                }
            </dialog>
            if self.sheet == Sheet::None { {self.feedback(working)} }
        </div> }
    }

    fn feedback(&self, working: Option<Task>) -> Html {
        html! { <>
            if let Some(task) = working {
                <div class="working" role="status"><div>{icon("loader-circle")}{task.label()}</div></div>
            }
            if !self.notice.is_empty() {
                <div class="notice" role="status">{icon("circle-check")}{&self.notice}</div>
            }
        </> }
    }

    fn sidebar(&self, ctx: &Ctx) -> Html {
        let db = &self.catalog.library;
        let pending = self.catalog.pending();
        let mut recent = self.catalog.games(&Filter::default(), false);
        recent.retain(|g| self.catalog.count(&g.id) > 0);
        let toggle = if self.collapsed {
            "展开侧栏"
        } else {
            "收起侧栏"
        };
        let nav = |(page, label, symbol): (Page, &'static str, &'static str)| {
            let current = self.page == page && self.selected.is_empty();
            let badge = match page {
                Page::Library => Some(db.games.len()),
                Page::Favorites => Some(db.games.iter().filter(|g| g.star).count()),
                Page::Cloud if !db.repo.is_empty() && pending > 0 => Some(pending),
                _ => None,
            };
            let accessible = match badge {
                Some(count) if page == Page::Cloud => format!("{label} {count} 个待同步快照"),
                Some(count) => format!("{label} {count} 款游戏"),
                None => label.to_owned(),
            };
            html! {
                <button class={classes!("nav-item",current.then_some("active"))} title={label} aria-label={accessible}
                    aria-current={current.then_some("page")} onclick={click(ctx,Msg::Go(page))}>
                    {icon(symbol)} <span class="nav-label">{label}</span>
                    if let Some(count) = badge { <span class="nav-count">{count}</span> }
                </button>
            }
        };
        html! { <aside>
            <div class="brand">
                <img src="icon.svg" alt="" width="36" height="36"/><strong>{"SaveGit"}</strong>
                <button id="sidebar-toggle" class="round" aria-label={toggle} title={format!("{toggle} (Ctrl+B)")}
                    aria-expanded={(!self.collapsed).to_string()} onclick={click(ctx,Msg::Collapse)}>{icon("panel-left")}</button>
            </div>
            <nav aria-label="主导航">{for NAV.into_iter().map(nav)}</nav>
            if !recent.is_empty() {
                <section class="recent">
                    <h2>{"最近备份"}</h2>
                    { for recent.into_iter().take(4).map(|g|html!{
                        <button title={g.name.clone()} aria-current={(self.selected==g.id).then_some("page")}
                            class={classes!("shortcut",(self.selected==g.id).then_some("active"))}
                            onclick={click(ctx, Msg::OpenGame(g.id.clone()))}>
                            <span class="mini">{cover(g.cover)}</span><span class="ellipsis">{&g.name}</span>
                        </button>
                    })}
                </section>
            }
            <div class="aside-bottom">
                <div class="storage">
                    <div>{icon("hard-drive")}{"本地快照库"}</div>
                    <strong>{bytes(db.used)}</strong>
                    <p>{format!("{} 个快照",db.history.len())}</p>
                </div>
                {nav((Page::Settings,"设置与帮助","settings"))}
            </div>
        </aside> }
    }

    fn toolbar(&self, ctx: &Ctx, current: Option<&Game>) -> Html {
        let title = current.map(|g| g.name.as_str()).unwrap_or_else(|| {
            NAV.iter()
                .find(|(p, _, _)| *p == self.page)
                .map_or("设置与帮助", |(_, name, _)| *name)
        });
        let has_games = !self.catalog.library.games.is_empty();
        html! { <header>
            <div class="toolbar">
                if current.is_some() {
                    <button class="round back" aria-label="返回" title="返回 (Alt+←)" onclick={click(ctx,Msg::Back)}>{icon("chevron-left")}</button>
                }
                <h1 class="ellipsis" title={title.to_owned()} id="page-title" tabindex="-1">{title.to_owned()}</h1>
                if let Some(g) = current {
                    <button class="soft" onclick={click(ctx,Msg::Edit(Some(g.clone())))}>{icon("settings-2")}{"游戏设置"}</button>
                    if g.dir.is_empty() {
                        <button class="primary" onclick={click(ctx,Msg::Edit(Some(g.clone())))}>{icon("link-2")}{"关联目录"}</button>
                    } else {
                        <button class="primary" onclick={click(ctx,Msg::Backup(g.clone()))} disabled={self.catalog.running(g)}>{icon("camera")}{"立即备份"}</button>
                    }
                } else if self.page == Page::History {
                    {search(ctx,&self.filter.query,"搜索游戏或备注",false)}
                } else if matches!(self.page,Page::Library|Page::Favorites) && has_games {
                    {search(ctx,&self.filter.query,"搜索游戏",false)}
                    <button class="primary" title="添加游戏 (Ctrl+N)" onclick={click(ctx,Msg::Edit(None))}>{icon("plus")}{"添加游戏"}</button>
                }
            </div>
        </header> }
    }
}
