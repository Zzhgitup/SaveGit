//! Tauri is the only runtime dependency of the bundled page.
use savegit_model::{Command, Reply};
use serde::Serialize;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(catch, js_namespace = ["window", "__TAURI__", "core"], js_name = invoke)]
    async fn invoke(command: &str, arguments: JsValue) -> Result<JsValue, JsValue>;
}

pub async fn dispatch(request: Command) -> Result<Reply, String> {
    #[derive(Serialize)]
    struct Args {
        request: Command,
    }
    let args = Args { request }
        .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
        .map_err(|_| "无法准备操作，请检查输入")?;
    let reply = invoke("dispatch", args).await.map_err(|error| {
        error
            .as_string()
            .unwrap_or_else(|| "桌面服务不可用，请从 Windows 启动 SaveGit.exe。".into())
    })?;
    serde_wasm_bindgen::from_value(reply)
        .map_err(|_| "无法读取桌面服务返回的数据，请重新启动 SaveGit。".to_owned())
}

pub fn preference(key: &str) -> String {
    web_sys::window()
        .and_then(|w| w.local_storage().ok().flatten())
        .and_then(|s| s.get_item(key).ok().flatten())
        .unwrap_or_default()
}

pub fn remember(key: &str, value: &str) -> bool {
    web_sys::window()
        .and_then(|w| w.local_storage().ok().flatten())
        .is_some_and(|s| s.set_item(key, value).is_ok())
}
