use super::*;

impl Ui {
    pub(super) fn sheet_content(&self, ctx: &Ctx) -> Html {
        let new_game = self.editor.game.id.is_empty();
        let (title,body) = match self.sheet {
            Sheet::None => return Html::default(),
            Sheet::Edit => (if new_game {"添加游戏"} else {"游戏设置"}, self.edit(ctx)),
            Sheet::Backup => ("创建快照", self.backup(ctx)),
            Sheet::Details|Sheet::Restore => (if self.sheet==Sheet::Restore {"恢复预览"} else {"快照详情"},self.details(ctx)),
            Sheet::Sync => ("同步整个快照库",self.sync(ctx)),
            Sheet::Disconnect => ("断开 GitHub 连接？",self.confirm_action(ctx,"这会清除本机保存的仓库地址和令牌。本地与云端快照都会保留。","断开连接",Msg::Run(Task::Disconnect,Command::Disconnect))),
            Sheet::Detach => ("取消关联这款游戏？",self.confirm_action(ctx,"停止自动备份并移除本机路径。游戏存档和快照都会保留，有快照的游戏可以重新关联。","取消关联",Msg::Detach)),
            Sheet::Guide => ("找到游戏存档",self.guide(ctx)),
            Sheet::Auto => ("退出游戏后自动备份",self.guide(ctx)),
        };
        html! { <div class={classes!("sheet",matches!(self.sheet,Sheet::Details|Sheet::Restore).then_some("wide"))}>
            <div class="sheet-head">
                <h2 id="sheet-title" tabindex="-1">{title}</h2>
                <button class="round" type="button" aria-label="关闭" onclick={click(ctx,Msg::Close)}>{icon("x")}</button>
            </div>
            if !self.error.is_empty() { {alert(ctx,&self.error)} }
            {body}
        </div> }
    }

    fn cancel(ctx: &Ctx) -> Html {
        html! { <button class="soft" type="button" onclick={click(ctx,Msg::Close)}>{"取消"}</button> }
    }

    pub(super) fn toggle(ctx: &Ctx, label: &'static str, checked: bool, action: Msg) -> Html {
        html! { <label class="toggle">
            <span>{label}</span>
            <input type="checkbox" role="switch" aria-checked={checked.to_string()} {checked} onchange={ctx.link().callback(move |_| action.clone())}/>
        </label> }
    }

    fn edit(&self, ctx: &Ctx) -> Html {
        let g = &self.editor.game;
        let new_game = g.id.is_empty();
        let scan = self.editor.scan.as_ref();
        let detached = !new_game
            && self
                .catalog
                .game(&g.id)
                .is_some_and(|item| item.dir.is_empty());
        html! { <form class="edit" onsubmit={submit(ctx,Msg::Save)}>
            <div class="field">
                <label for="game-name">{"游戏名称"}</label>
                <input id="game-name" placeholder="输入游戏名称" value={g.name.clone()} maxlength="90" required=true oninput={input(ctx,Msg::Name)}/>
            </div>
            <div class="field">
                <div class="field-title">
                    <label for="dir">{"存档文件夹"}</label>
                    if g.name.trim().chars().count()>=2 {
                        <button class="link" type="button" onclick={click(ctx,Msg::Run(Task::Candidates,Command::Candidates{name:g.name.clone()}))}>
                            {icon("folder-search")}{"按名称查找"}
                        </button>
                    }
                </div>
                <div class="pick">
                    <input id="dir" placeholder="只选择这款游戏的存档子目录" value={g.dir.clone()} required=true spellcheck="false" oninput={input(ctx,Msg::Dir)}/>
                    <button type="button" class="soft" onclick={click(ctx,Msg::Run(Task::PickFolder,Command::PickFolder))}>{icon("folder-open")}{"浏览"}</button>
                </div>
                if let Some(matches) = &self.editor.candidates {
                    <div class="candidates">
                        if matches.is_empty() {
                            <p>{"常见位置中没有同名文件夹，请尝试英文名或手动浏览。"}</p>
                        } else {
                            <p>{"选择前请核对候选目录。"}</p>
                            { for matches.iter().map(|path|html!{
                                <button type="button" onclick={click(ctx,Msg::Choose(path.clone()))}>{icon("folder")}{path}</button>
                            })}
                        }
                    </div>
                }
                <p class="scan">
                    if let Some(summary) = scan {
                        <strong>{format!("{} 个文件 · {}。",summary.count,bytes(summary.size))}</strong>
                        if summary.count==0 { {"空目录可以用于恢复，已关闭首次备份。"} } else { {"将包含子目录，请确认没有私人资料。"} }
                    } else {
                        {"将包含所有子目录，请确认没有私人资料。"}
                        if !g.dir.trim().is_empty() {
                            <button class="link" type="button" onclick={click(ctx,Msg::Choose(g.dir.trim().to_owned()))}>{"检查目录"}</button>
                        }
                    }
                </p>
            </div>
            <div class="field">
                <label for="exe">{"游戏程序"}<small>{"选填"}</small></label>
                <div class="pick">
                    <input id="exe" value={g.exe.clone()} placeholder="选择实际运行的 .exe，启用进程检测" spellcheck="false" oninput={input(ctx,Msg::Exe)}/>
                    <button type="button" class="soft" onclick={click(ctx,Msg::Run(Task::PickExe,Command::PickExe))}>{icon("folder-open")}{"浏览"}</button>
                </div>
            </div>
            if !g.exe.trim().is_empty() {
                {Self::toggle(ctx,"退出游戏后自动备份（需保持 SaveGit 运行）",g.auto,Msg::ToggleAuto)}
            }
            <fieldset class="field">
                <legend>{"游戏封面"}</legend>
                <div class="choices">
                    {for savegit_model::COVERS.into_iter().enumerate().map(|(i,name)|html!{
                        <button type="button" aria-label={name} title={name} aria-pressed={(g.cover==i).to_string()} onclick={click(ctx,Msg::Cover(i))}>
                            {cover(i)}
                            if g.cover==i {<span class="chosen">{icon("check")}</span>}
                        </button>
                    })}
                </div>
            </fieldset>
            if new_game && !scan.is_some_and(|s|s.count==0) {
                {Self::toggle(ctx,"立即创建首次备份（请先退出游戏）",self.editor.first_backup,Msg::ToggleFirst)}
            }
            if self.catalog.library.auto_sync {
                <p class="explain">{format!("自动同步已启用，新快照将上传至 {}。",self.catalog.library.repo)}</p>
            }
            <div class="actions">
                if !new_game && !detached {
                    <button type="button" class="danger" onclick={click(ctx,Msg::Show(Sheet::Detach))}>{"取消关联"}</button>
                }
                {Self::cancel(ctx)}
                <button type="submit" class="primary" disabled={g.name.trim().is_empty()||g.dir.trim().is_empty()}>
                    {if new_game {"添加游戏"} else if detached {"关联目录"} else {"保存更改"}}
                </button>
            </div>
        </form> }
    }

    fn backup(&self, ctx: &Ctx) -> Html {
        let g = &self.editor.game;
        html! { <form onsubmit={submit(ctx,Msg::Create)}>
            <div class="identity"><span class="thumb">{cover(g.cover)}</span>
                <div><h3>{&g.name}</h3><p class="path">{&g.dir}</p></div>
            </div>
            <div class="field">
                <label for="note">{"快照备注"}<small>{"选填"}</small></label>
                <input id="note" value={self.note.clone()} oninput={input(ctx,Msg::Note)} maxlength="200" placeholder="例如，进入最终章之前"/>
                <p>{"请确认已退出游戏。"} if self.catalog.library.auto_sync { {"备份完成后，会自动同步整个快照库。"} }</p>
            </div>
            <div class="actions">
                {Self::cancel(ctx)}
                <button type="submit" class="primary">{icon("camera")}{"立即备份"}</button>
            </div>
        </form> }
    }

    fn details(&self, ctx: &Ctx) -> Html {
        let detail = &self.inspector;
        let Some(s) = detail.entry.as_ref() else {
            return Html::default();
        };
        let Some(game) = self.catalog.game(&s.game_id) else {
            return Html::default();
        };
        let running = self.catalog.running(game);
        let preview = self.sheet == Sheet::Restore;
        let note = if s.note.is_empty() {
            "手动备份"
        } else {
            &s.note
        };
        html! { <>
            <div class="identity">
                <span class="thumb">{cover(game.cover)}</span>
                <div><h3>{&game.name}{" · "}{note}</h3>
                    <p>{format!("{} · {} 个文件 · {}",time(&s.created_at,true),s.count,bytes(s.size))}</p>
                </div>
                {status(s.uploaded,!self.catalog.library.repo.is_empty())}
            </div>
            if preview {
                <div class="caution">
                    <strong>{"将恢复到 "}<span class="path">{&detail.dir}</span></strong>
                    <p>{"非空目录会先自动备份，再覆盖同名文件。其他文件保持原样。"}</p>
                </div>
            }
            {self.file_list(ctx,preview)}
            if running {
                <div class="alert warning">{icon("gamepad-2")}{"游戏仍在运行，请退出后再恢复。"}</div>
            }
            if preview {
                <label class="confirm">
                    <input type="checkbox" checked={detail.confirmed} onchange={ctx.link().callback(|_| Msg::Confirm)}/>
                    {"我已退出游戏并确认恢复目录"}
                </label>
                <div class="actions">
                    <button class="soft" onclick={click(ctx,Msg::Show(Sheet::Details))}>{"返回"}</button>
                    <button class="primary" disabled={!detail.confirmed || running} onclick={click(ctx,Msg::Restore)}>
                        {icon("rotate-ccw")}{"确认恢复"}
                    </button>
                </div>
            } else {
                <div class="actions">
                    <button class="soft" disabled={detail.files.is_empty()} onclick={click(ctx,Msg::Verify)}>
                        {icon(if detail.verified {"circle-check"} else {"file-check"})}{if detail.verified {"再次校验"} else {"校验快照"}}
                    </button>
                    if game.dir.is_empty() {
                        <button class="primary" onclick={click(ctx,Msg::Edit(Some(game.clone())))}>{icon("link-2")}{"关联本机目录"}</button>
                    } else {
                        <button class="primary" disabled={detail.files.is_empty()||running} onclick={click(ctx,Msg::Preview)}>
                            {icon("rotate-ccw")}{"恢复此快照"}
                        </button>
                    }
                </div>
            }
        </> }
    }

    fn file_list(&self, ctx: &Ctx, preview: bool) -> Html {
        let detail = &self.inspector;
        let q = detail.filter.to_lowercase();
        let plan = detail.plan.as_ref().filter(|_| preview);
        let files: Vec<(&str, Option<u64>)> = if let Some(plan) = plan {
            let paths = match detail.group.as_str() {
                "replace" => &plan.replace,
                "keep" => &plan.keep,
                _ => &plan.add,
            };
            paths
                .iter()
                .filter(|path| path.to_lowercase().contains(&q))
                .map(|p| (p.as_str(), None))
                .collect()
        } else {
            detail
                .files
                .iter()
                .filter(|f| f.path.to_lowercase().contains(&q))
                .map(|f| (f.path.as_str(), Some(f.size)))
                .collect()
        };
        html! { <>
            <div class="file-tools">
                if let Some(plan) = plan {
                    <div class="segments" role="group" aria-label="恢复文件分类">
                        {for [("replace","覆盖",plan.replace.len()),("add","新增",plan.add.len()),("keep","保留",plan.keep.len())].into_iter().map(|(key,label,n)|html!{
                            <button aria-pressed={(detail.group==key).to_string()} onclick={click(ctx,Msg::Group(key.into()))} disabled={n==0}>
                                {format!("{label} {n}")}
                            </button>
                        })}
                    </div>
                } else {
                    <b>{"文件清单"}</b>
                }
                {search(ctx,&detail.filter,"搜索文件",true)}
            </div>
            <div class="files" key={format!("{}-{}",detail.group,preview)} tabindex="0" aria-label="文件清单" role="region">
                {for files.iter().take(detail.limit).map(|(path,size)|html!{
                    <div>{icon("file")}<span class="path">{path.to_string()}</span>
                        if let Some(n)=size {<small>{bytes(*n)}</small>}
                    </div>
                })}
                if files.is_empty() {<p>{if self.task==Some(Task::Files) {"正在读取…"} else {"没有匹配的文件"}}</p>}
                if files.len()>detail.limit {
                    <button class="more" onclick={click(ctx,Msg::MoreFiles)}>{"显示更多文件"}</button>
                }
            </div>
        </> }
    }

    fn sync(&self, ctx: &Ctx) -> Html {
        html! { <>
            <p class="explain">
                {format!("将把本机全部 {} 份快照（包括已取消关联的游戏）同步至 ", self.catalog.library.history.len())}
                <strong class="path">{self.repo.trim().to_owned()}</strong>{"，并导入其他设备的快照。同步不会写入游戏目录。"}
            </p>
            <div class="caution">{"远端存档、文件名和备注以明文保存。请使用自己的私有专用仓库，单个文件不能超过 100 MiB。"}</div>
            <div class="actions">{Self::cancel(ctx)}
                <button class="primary" onclick={click(ctx,Msg::Connect)}>{icon("refresh-cw")}{"开始同步"}</button>
            </div>
        </> }
    }

    fn confirm_action(
        &self,
        ctx: &Ctx,
        copy: &'static str,
        action: &'static str,
        msg: Msg,
    ) -> Html {
        html! { <>
            <p class="explain">{copy}</p>
            <div class="actions">{Self::cancel(ctx)}<button class="destructive" onclick={click(ctx,msg)}>{action}</button></div>
        </> }
    }

    fn guide(&self, ctx: &Ctx) -> Html {
        html! { <div class="instructions">
            if self.sheet==Sheet::Guide {
                <p>{"先在游戏里存一次档并退出。在「添加游戏」中输入游戏名称，点击「按名称查找」，核对目录后再添加。"}</p>
                <p>{"如果找不到，按 Win + R 逐个输入下面的位置，按修改时间寻找刚保存的文件。"}</p>
                <pre class="path">{r"%USERPROFILE%\Saved Games
%USERPROFILE%\Documents\My Games
%USERPROFILE%\Documents
%APPDATA%
%LOCALAPPDATA%
%USERPROFILE%\AppData\LocalLow
%PUBLIC%\Documents"}</pre>
                <p>{"也可以检查游戏安装目录下的 Save 或 Saves。只添加这款游戏的存档子目录。"}</p>
            } else {
                <p>{"在「游戏设置」中选择实际运行的游戏 EXE 文件，开启「退出游戏后自动备份」。启动器可能比游戏更早退出。"}</p>
                <p>{"保持 SaveGit 运行，可以最小化。检测到游戏连续退出至少 5 秒后，程序会创建一份本地快照。关闭窗口会停止监测。"}</p>
                <p>{"如需自动上传，请在「云端同步」中启用自动同步。网络中断时本地快照会保留。"}</p>
            }
            <div class="actions"><button class="primary" onclick={click(ctx,Msg::Close)}>{"知道了"}</button></div>
        </div> }
    }
}
