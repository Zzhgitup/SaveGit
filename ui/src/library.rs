use super::*;
use std::collections::HashSet;

impl Ui {
    pub(super) fn welcome(&self, ctx: &Ctx) -> Html {
        html! { <>
            <section class="welcome">
                {cover(0)}
                <div class="intro">
                    <h2>{"留住每一次冒险"}</h2>
                    <p>{"为游戏进度创建快照，随时回到喜欢的时刻。"}</p>
                    <button class="paper" onclick={click(ctx,Msg::Edit(None))}>{icon("plus")}{"添加游戏"}</button>
                </div>
            </section>
            <h2 class="section-title">{"快速开始"}</h2>
            <div class="rows">
                {Self::row(ctx,"cloud-download","从 GitHub 导入","连接自己的私有仓库，找回其他设备上的快照。",Msg::Go(Page::Cloud))}
                {Self::row(ctx,"folder-search","找到存档位置","查看常见存档路径和查找方法。",Msg::Show(Sheet::Guide))}
                {Self::row(ctx,"clock-3","了解自动备份","设置在退出游戏后自动创建快照。",Msg::Show(Sheet::Auto))}
            </div>
        </> }
    }

    pub(super) fn shelf(&self, ctx: &Ctx) -> Html {
        let favorites = self.page == Page::Favorites;
        let games = self.catalog.games(&self.filter, favorites);
        let visible: HashSet<_> = games.iter().map(|g| &g.id).collect();
        let recent = self
            .catalog
            .library
            .history
            .iter()
            .filter(|s| visible.contains(&s.game_id))
            .take(4)
            .collect::<Vec<_>>();
        let filtered = !self.filter.query.is_empty() || !self.filter.kind.is_empty();
        let game_types = [
            (
                "",
                if favorites {
                    "已收藏"
                } else {
                    "全部游戏"
                },
            ),
            ("auto", "自动备份"),
            ("manual", "手动备份"),
            ("empty", "尚未备份"),
            ("unlinked", "待关联"),
        ];
        html! { <>
            <div class="shelf-tools">
                <div class="section-select">
                    {select(ctx,"筛选游戏",&game_types,&self.filter.kind,Msg::Kind)}
                    <span class="number">{games.len()}</span>
                </div>
                <div class="sort">
                    {icon("arrow-up-down")}
                    {select(ctx,"游戏排序",&[("","最近备份"),("added","最近添加"),("name","游戏名称"),("count","快照数量")],&self.filter.sort,Msg::Sort)}
                </div>
                <div class="segments" role="group" aria-label="显示方式">
                    {for [(true,"网格视图","layout-grid"),(false,"列表视图","list")].into_iter().map(|(grid,label,pic)|html!{
                        <button title={label} aria-label={label} aria-pressed={(self.grid==grid).to_string()} onclick={click(ctx,Msg::Grid(grid))}>{icon(pic)}</button>
                    })}
                </div>
            </div>
            if games.is_empty() {
                if filtered {
                    {empty(ctx,"search","没有找到相关游戏","试试其他关键词，或清除筛选条件。",Some(("清除筛选",Msg::Reset)))}
                } else {
                    {empty(ctx,"star","还没有收藏","点击游戏封面上的星标，就能在这里快速访问。",Some(("浏览游戏库",Msg::Go(Page::Library))))}
                }
            } else {
                <div class={classes!(if self.grid {"grid"} else {"game-list"},(games.len()==1).then_some("single"))}>
                    {for games.into_iter().map(|g|self.tile(ctx,g))}
                </div>
                if !recent.is_empty() {
                    <div class="section-bar"><h2>{"最近快照"}</h2>
                        <button class="link" onclick={click(ctx,Msg::Go(Page::History))}>{"查看全部"}{icon("chevron-right")}</button>
                    </div>
                    <div class="timeline">{for recent.into_iter().map(|s| self.entry(ctx,s,false))}</div>
                }
            }
        </> }
    }

    fn tile(&self, ctx: &Ctx, g: &Game) -> Html {
        let latest = self.catalog.recent(&g.id);
        let starred = if g.star { "取消收藏" } else { "收藏" };
        let active = self.catalog.running(g);
        let unlinked = g.dir.is_empty();
        let subtitle = if active {
            "游戏运行中".into()
        } else if unlinked {
            "待关联目录".into()
        } else {
            latest
                .map(|s| time(&s.created_at, false))
                .unwrap_or_else(|| "尚未备份".into())
        };
        let count = self.catalog.count(&g.id);
        html! { <article key={g.id.clone()} class={classes!((count>1).then_some("stacked"))}>
            <button class="openGame" onclick={click(ctx,Msg::OpenGame(g.id.clone()))} title={g.name.clone()}>
                <span class="poster">{cover(g.cover)}</span>
                <span class="game-label">
                    <strong class="ellipsis">{&g.name}</strong>
                    <span class="game-time">{icon(if active {"gamepad-2"} else if unlinked {"link-2"} else {"clock-3"})}{subtitle}</span>
                </span>
            </button>
            if !unlinked {
                <button class="favorite round" aria-label={format!("{starred}{}",g.name)} title={starred} aria-pressed={g.star.to_string()}
                    onclick={click(ctx,Msg::Star(g.id.clone()))}>{icon("star")}</button>
            }
            <div class="game-foot">
                <span>{icon("layers")}{format!("{count} 个快照")}</span>
                if unlinked {
                    <button class="quick" onclick={click(ctx,Msg::Edit(Some(g.clone())))}>{icon("link-2")}{"关联目录"}</button>
                } else {
                    <button class="quick" disabled={active} title={if active {"请先退出游戏"} else {"创建快照"}} onclick={click(ctx,Msg::Backup(g.clone()))}>
                        {icon("camera")}{"备份"}
                    </button>
                }
            </div>
        </article> }
    }

    pub(super) fn game_detail(&self, ctx: &Ctx, g: &Game) -> Html {
        let active = self.catalog.running(g);
        let count = self.catalog.count(&g.id);
        html! { <>
            <section class="banner">
                {cover(g.cover)}
                <div>
                    <h2>{icon("layers")}{format!("{count} 个快照")}</h2>
                    <p class="path">{icon("folder")}
                        if g.dir.is_empty() { {"关联本机目录后即可恢复。"} } else { {&g.dir} }
                    </p>
                    <p>{icon("monitor")}
                        {if active {"游戏运行中，请退出后再备份或恢复"} else if g.auto {"退出游戏时自动备份"} else if g.dir.is_empty() {"仅浏览快照"} else {"手动备份"}}
                    </p>
                </div>
            </section>
            {self.history(ctx,Some(g))}
        </> }
    }

    pub(super) fn history(&self, ctx: &Ctx, game: Option<&Game>) -> Html {
        let entries = self.catalog.history(&self.filter);
        let games = &self.catalog.library.games;
        let is_filtered = !self.filter.query.is_empty()
            || !self.filter.status.is_empty()
            || (game.is_none() && !self.filter.game.is_empty());
        let current = game.is_some();
        let mut options = vec![("", "全部游戏")];
        options.extend(games.iter().map(|g| (g.id.as_str(), g.name.as_str())));
        let mut statuses = vec![("", "全部快照"), ("pinned", "已加书签")];
        if !self.catalog.library.repo.is_empty() {
            statuses.extend([("pending", "待同步"), ("uploaded", "已同步")]);
        }
        html! { <>
            if current {
                <div class="section-bar">
                    <h2>{"快照历史"}</h2>
                    {search(ctx,&self.filter.query,"搜索快照备注",false)}
                </div>
            }
            <div class="history-tools">
                if !current {
                    {select(ctx,"按游戏筛选",&options,&self.filter.game,Msg::GameFilter)}
                }
                {select(ctx,"快照筛选",&statuses,&self.filter.status,Msg::Status)}
                if is_filtered {<button class="link" onclick={click(ctx,Msg::Reset)}>{"重置"}</button>}
                <span>{format!("共 {} 个快照",entries.len())}</span>
            </div>
            if entries.is_empty() {
                if is_filtered {
                    {empty(ctx,"search","没有匹配的快照","更换关键词或清除筛选。",Some(("清除筛选",Msg::Reset)))}
                } else {
                    {empty(ctx,"history","暂无快照","创建第一份备份后，就能在这里查看或恢复。",None)}
                }
            } else {
                <div class="timeline">{for entries.iter().take(self.limit).map(|s|self.entry(ctx,s,current))}</div>
                if entries.len()>self.limit {
                    <button class="more" onclick={click(ctx,Msg::More)}>{"显示更多快照"}{icon("chevron-down")}</button>
                }
            }
        </> }
    }

    fn entry(&self, ctx: &Ctx, s: &Entry, single: bool) -> Html {
        let Some(game) = self.catalog.game(&s.game_id) else {
            return Html::default();
        };
        let note = if s.note.is_empty() {
            "手动备份"
        } else {
            s.note.as_str()
        };
        let pinned = self.filter.pins.contains(&s.id);
        let mark = if pinned {
            "移除书签"
        } else {
            "添加书签"
        };
        html! { <div class="snapshot" key={s.id.clone()}>
            <button class="hist" onclick={click(ctx,Msg::Details(s.clone()))} title={format!("{} · {note}",game.name)}>
                if single {
                    <span class="node">{icon(if s.note=="恢复前自动备份" {"shield-check"} else {"camera"})}</span>
                } else {
                    <span class="thumb">{cover(game.cover)}</span>
                }
                <span class="entry-copy">
                    <strong class="ellipsis">{if single {note.to_owned()} else {game.name.clone()}}</strong>
                    <span class="ellipsis">{if single { format!("{} 个文件",s.count) } else {note.to_owned()}}</span>
                </span>
                <time title={time(&s.created_at,true)} datetime={s.created_at.clone()}>{time(&s.created_at,false)}</time>
                <span class="size">{bytes(s.size)}</span>
                {status(s.uploaded,!self.catalog.library.repo.is_empty())}
                {icon("chevron-right")}
            </button>
            <button class="round mark" title={mark} aria-label={format!("{mark}，{}，{note}",game.name)}
                aria-pressed={pinned.to_string()} onclick={click(ctx,Msg::Mark(s.id.clone()))}>{icon("bookmark")}</button>
        </div> }
    }
}
