use anyhow::{Context, Result, ensure};
use savegit_core::App;
use savegit_model::{Command, Help, Reply};
use std::os::windows::io::{FromRawHandle, OwnedHandle};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{Emitter, Manager, WebviewWindow, WindowEvent};
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};

// Keep the mutex from 0.1 shared with the old executable and the installer.
fn single_instance() -> Result<OwnedHandle> {
    let name = wide("wails-app-daa74455-17e2-47b9-adab-a5cc41ba057asim");
    // SAFETY: name is NUL-terminated and the returned handle has exactly one owner.
    unsafe {
        let raw = CreateMutexW(null(), 0, name.as_ptr());
        ensure!(!raw.is_null(), "无法锁定游戏库");
        let exists = GetLastError() == ERROR_ALREADY_EXISTS;
        let handle = OwnedHandle::from_raw_handle(raw);
        ensure!(!exists, "SaveGit 已在运行，请切换到已打开的窗口。");
        Ok(handle)
    }
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain([0]).collect()
}

fn open_help(topic: Help) -> Result<Reply> {
    let url = wide(match topic {
        Help::Repository => "https://github.com/new?visibility=private",
        Help::Token => "https://github.com/settings/personal-access-tokens/new",
        Help::Source => "https://github.com/Zzhgitup/SaveGit",
    });
    // SAFETY: only fixed, NUL-terminated HTTPS URLs can be opened by this command.
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            null(),
            url.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    ensure!(result as isize > 32, "无法打开默认浏览器");
    Ok(Reply::Done)
}

// None marks a closing window. A queued worker cannot start a write after
// OnClose has agreed to release the single-instance mutex.
type Shared = Arc<Mutex<Option<App>>>;

fn run_command(window: &WebviewWindow, library: Shared, command: Command) -> Result<Reply> {
    match command {
        Command::PickFolder | Command::PickExe => {
            let picker = rfd::FileDialog::new().set_parent(window);
            let path = if matches!(command, Command::PickFolder) {
                picker.set_title("选择游戏的存档文件夹").pick_folder()
            } else {
                picker
                    .set_title("选择实际运行的游戏程序")
                    .add_filter("游戏程序", &["exe"])
                    .pick_file()
            };
            let text = path
                .map(|p| {
                    p.into_os_string()
                        .into_string()
                        .map_err(|_| anyhow::anyhow!("路径编码无效"))
                })
                .transpose()?;
            Ok(Reply::Picked(text))
        }
        Command::Help { topic } => open_help(topic),
        request => library
            .lock()
            .map_err(|_| anyhow::anyhow!("请重新启动 SaveGit"))?
            .as_mut()
            .context("窗口正在关闭")?
            .execute(request),
    }
}

#[tauri::command]
async fn dispatch(
    window: WebviewWindow,
    library: tauri::State<'_, Shared>,
    request: Command,
) -> Result<Reply, String> {
    let library = library.inner().clone();
    tauri::async_runtime::spawn_blocking(move || run_command(&window, library, request))
        .await
        .map_err(|_| "后台任务失败，请重新启动 SaveGit".to_owned())?
        .map_err(|err| format!("{err:#}"))
}

fn monitor(handle: tauri::AppHandle, library: Shared) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(2));
            let event = {
                let Ok(mut guard) = library.try_lock() else {
                    continue;
                };
                let Some(app) = guard.as_mut() else { break };
                app.tick(Instant::now())
            };
            if let Some(event) = event {
                let _ = handle.emit("savegit", event);
            }
        }
    });
}

pub fn run() -> Result<()> {
    let _instance = single_instance()?;
    #[cfg(feature = "smoke")]
    let temp = tempfile::tempdir()?;
    #[cfg(feature = "smoke")]
    let base = temp.path().to_owned();
    #[cfg(not(feature = "smoke"))]
    let base = PathBuf::from(std::env::var_os("LOCALAPPDATA").context("未找到本地应用数据目录")?);
    ensure!(base.is_absolute(), "未找到本地应用数据目录");
    let root = base.join("SaveGit").join("Library");
    let library: Shared = Arc::new(Mutex::new(Some(App::open(&root)?)));
    let builder = tauri::Builder::default()
        .manage(library.clone())
        .setup(move |app| {
            monitor(app.handle().clone(), library);
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let library = window.state::<Shared>();
                match library.try_lock() {
                    Ok(mut guard) => *guard = None,
                    Err(std::sync::TryLockError::WouldBlock) => {
                        api.prevent_close();
                        let _ = window.emit("savegit", "working");
                    }
                    Err(_) => {}
                }
            }
        });
    #[cfg(not(feature = "smoke"))]
    let builder = builder.invoke_handler(tauri::generate_handler![dispatch]);
    #[cfg(feature = "smoke")]
    let builder = smoke(builder, base)?;
    builder.run(tauri::generate_context!())?;
    Ok(())
}

#[cfg(feature = "smoke")]
struct TestSlot(PathBuf);

#[cfg(feature = "smoke")]
#[tauri::command]
fn smoke_edit(slot: tauri::State<'_, TestSlot>) -> Result<(), String> {
    std::fs::write(&slot.0, "second").map_err(|err| err.to_string())
}

#[cfg(feature = "smoke")]
#[tauri::command]
fn smoke_result(app: tauri::AppHandle, error: String, slot: tauri::State<'_, TestSlot>) {
    if error.is_empty() && std::fs::read(&slot.0).is_ok_and(|data| data == b"first") {
        println!("Rust/WebView2 backup, preview and restore passed");
        app.exit(0);
    } else {
        eprintln!("WebView2 smoke test failed or wrong bytes restored: {error}");
        app.exit(1);
    }
}

#[cfg(feature = "smoke")]
fn smoke(builder: tauri::Builder<tauri::Wry>, base: PathBuf) -> Result<tauri::Builder<tauri::Wry>> {
    let dir = base.join("test-game");
    std::fs::create_dir(&dir)?;
    let slot = TestSlot(dir.join("slot.sav"));
    std::fs::write(&slot.0, "first")?;
    let args = serde_json::to_string(&[dir, base.join("SaveGit").join("Library")])?;
    Ok(builder
        .manage(slot)
        .invoke_handler(tauri::generate_handler![dispatch, smoke_edit, smoke_result])
        .on_page_load(move |view, payload| {
            if payload.event() == tauri::webview::PageLoadEvent::Finished {
                let script = format!("{}\nrunSmoke({args});", include_str!("smoke.js"));
                view.eval(script).expect("run WebView2 test");
            }
        }))
}
