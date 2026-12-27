use super::*;
use web_sys::{HtmlInputElement, HtmlSelectElement};

pub(super) fn icon(name: &str) -> Html {
    html! { <svg class="icon" aria-hidden="true" focusable="false"><use href={format!("icons.svg#{name}")}/></svg> }
}

pub(super) fn cover(index: usize) -> Html {
    html! { <span aria-hidden="true" class={classes!("art",format!("art-{index}"))}></span> }
}

pub(super) fn click(ctx: &Ctx, msg: Msg) -> Callback<MouseEvent> {
    ctx.link().callback(move |_| msg.clone())
}

pub(super) fn submit(ctx: &Ctx, msg: Msg) -> Callback<SubmitEvent> {
    ctx.link().callback(move |e: SubmitEvent| {
        e.prevent_default();
        msg.clone()
    })
}

pub(super) fn input(ctx: &Ctx, msg: fn(String) -> Msg) -> Callback<InputEvent> {
    ctx.link()
        .callback(move |e: InputEvent| msg(e.target_unchecked_into::<HtmlInputElement>().value()))
}

pub(super) fn select(
    ctx: &Ctx,
    name: &'static str,
    options: &[(&str, &str)],
    current: &str,
    action: fn(String) -> Msg,
) -> Html {
    let onchange = ctx
        .link()
        .callback(move |e: Event| action(e.target_unchecked_into::<HtmlSelectElement>().value()));
    html! { <span class="select">
        <select aria-label={name} {onchange}>
            { for options.iter().map(|&(value,label)|html!{
                <option value={value.to_owned()} selected={value==current}>{label.to_owned()}</option>
            }) }
        </select>{icon("chevron-down")}
    </span> }
}

pub(super) fn search(ctx: &Ctx, text: &str, label: &'static str, files: bool) -> Html {
    let change = if files { Msg::FileFilter } else { Msg::Query };
    html! { <div class="search">
        {icon("search")}
        <input id={if files {"file-query"} else {"search"}} aria-label={label} placeholder={label}
            value={text.to_owned()} oninput={input(ctx,change)} autocomplete="off" />
        if !text.is_empty() {
            <button type="button" aria-label="清空搜索" class="round clear" onclick={click(ctx,change(String::new()))}>{icon("x")}</button>
        } else if !files {
            <kbd aria-hidden="true">{"Ctrl F"}</kbd>
        }
    </div> }
}

pub(super) fn alert(ctx: &Ctx, text: &str) -> Html {
    html! { <div class="alert" role="alert">
        {icon("triangle-alert")}<span>{text.to_owned()}</span>
        <button type="button" aria-label="关闭提示" class="round" onclick={click(ctx,Msg::ClearError)}>{icon("x")}</button>
    </div> }
}

pub(super) fn status(uploaded: bool, connected: bool) -> Html {
    let (name, text, cls) = if uploaded {
        ("cloud-check", "已同步", "success")
    } else if connected {
        ("cloud-upload", "待同步", "pending")
    } else {
        ("hard-drive", "仅本地", "")
    };
    html! { <span class={classes!("status",cls)} title={text}>{icon(name)}<span>{text}</span></span> }
}

pub(super) fn empty(
    ctx: &Ctx,
    pic: &str,
    title: &str,
    body: &str,
    action: Option<(&str, Msg)>,
) -> Html {
    html! { <div class="empty">
        {icon(pic)} <h2>{title.to_owned()}</h2><p>{body.to_owned()}</p>
        if let Some((label,msg)) = action {
            <button class="soft" onclick={click(ctx,msg)}>{label.to_owned()}</button>
        }
    </div> }
}
