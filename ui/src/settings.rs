use super::*;

impl Ui {
    pub(super) fn row(ctx: &Ctx, pic: &str, title: &str, copy: &str, action: Msg) -> Html {
        html! { <button class="row" onclick={click(ctx,action)}>
            <span class="tile">{icon(pic)}</span>
            <span><b>{title.to_owned()}</b>
                if !copy.is_empty() {<span class="explanation">{copy.to_owned()}</span>}
            </span>
            {icon("chevron-right")}
        </button> }
    }

    pub(super) fn cloud(&self, ctx: &Ctx) -> Html {
        let db = &self.catalog.library;
        let connected = !db.repo.is_empty();
        let same = connected && self.repo.trim() == db.repo;
        html! { <div class="preferences">
            <section class="summary">
                <span class="tile">{icon(if connected {"cloud-check"} else {"cloud"})}</span>
                <div>
                    <h2>{if connected {&db.repo} else {"连接 GitHub 私有仓库"}}</h2>
                    if db.last_sync.is_empty() {
                        <p>{"在另一台电脑上同步快照，选择进度后再恢复到游戏目录。"}</p>
                    } else {
                        <p>{format!("上次同步 {} · {} 个待同步",time(&db.last_sync,false),self.catalog.pending())}</p>
                    }
                </div>
            </section>
            <form class="settings-form" onsubmit={submit(ctx,Msg::Show(Sheet::Sync))}>
                <div class="field">
                    <div class="field-title"><label for="repo">{"专用私有仓库"}</label>
                        {Self::help(ctx,"创建仓库",Help::Repository)}
                    </div>
                    <input id="repo" value={self.repo.clone()} oninput={input(ctx,Msg::Repo)} required=true
                        placeholder="用户名/仓库名，例如 player/my-saves" autocomplete="off" spellcheck="false"/>
                    <p>{"首次使用请选择空仓库或仅含 README.md 的仓库。请勿使用 Fork 或已归档的仓库。"}</p>
                </div>
                <div class="field">
                    <div class="field-title"><label for="token">{"访问令牌"}</label>
                        {Self::help(ctx,"申请令牌",Help::Token)}
                    </div>
                    <input id="token" type="password" value={self.token.clone()} oninput={input(ctx,Msg::Token)} autocomplete="new-password"
                        required={!same} placeholder={if same {"留空沿用本机已加密保存的令牌"} else {"GitHub 细粒度访问令牌"}}/>
                    <p>{"只为这个仓库授予 Contents 读写权限。令牌使用 Windows DPAPI 加密后保存在本机。"}</p>
                </div>
                {Self::toggle(ctx,"创建快照后自动同步整个快照库", self.auto_sync,Msg::AutoSync)}
                <div class="actions">
                    if connected {
                        <button type="button" class="danger" onclick={click(ctx,Msg::Show(Sheet::Disconnect))}>{"断开连接"}</button>
                    }
                    <button class="primary" type="submit">{icon("refresh-cw")}{if connected {"保存并同步"} else {"连接并同步"}}</button>
                </div>
            </form>
        </div> }
    }

    fn help(ctx: &Ctx, label: &'static str, topic: Help) -> Html {
        html! { <button class="link" type="button" onclick={click(ctx,Msg::Run(Task::Help,Command::Help{topic}))}>{label}{icon("arrow-up-right")}</button> }
    }

    pub(super) fn settings(&self, ctx: &Ctx) -> Html {
        let db = &self.catalog.library;
        html! { <div class="preferences">
            <div class="summary">
                <img src="icon.svg" alt="" width="52" height="52"/>
                <div><h2>{"SaveGit"}</h2><p>{concat!("版本 ",env!("CARGO_PKG_VERSION")," · Windows x64 · MIT")}</p></div>
                {Self::help(ctx,"查看源码",Help::Source)}
            </div>
            <h2 class="section-title">{"存储与备份"}</h2>
            <div class="rows">
                <div class="row">
                    <span class="tile">{icon("hard-drive")}</span>
                    <span><b>{format!("本地快照库 · {}",bytes(db.used))}</b><span class="path explanation">{&db.root}</span></span>
                </div>
                {Self::row(ctx,"cloud","云端同步",if db.repo.is_empty() {"尚未连接 GitHub"} else {&db.repo},Msg::Go(Page::Cloud))}
            </div>
            <p class="foot">{"存储用量按去重后的文件内容计算。版本不会自动清理，请定期检查磁盘空间。"}</p>
            <h2 class="section-title">{"使用帮助"}</h2>
            <div class="rows">
                {Self::row(ctx,"folder-search","如何找到存档文件夹？","",Msg::Show(Sheet::Guide))}
                {Self::row(ctx,"clock-3","如何自动备份？","",Msg::Show(Sheet::Auto))}
            </div>
            <h2 class="section-title">{"键盘快捷键"}</h2>
            <dl class="keys">
                {for [("添加游戏","Ctrl + N"),("搜索","Ctrl + F"),("切换侧栏","Ctrl + B"),("切换页面","Ctrl + 1 – 4"),("返回","Alt + ←"),("设置与帮助","Ctrl + ,")].into_iter().map(|(label,key)|html!{
                    <div><dt>{label}</dt><dd><kbd>{key}</kbd></dd></div>
                })}
            </dl>
        </div> }
    }
}
