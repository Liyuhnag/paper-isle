mod agent;
mod clipboard;
mod files;
mod menu;
mod phone;
mod storage;
mod watch;

use base64::{engine::general_purpose::STANDARD, Engine};
use files::{
    atomic_write, component, digest, error, image_mime, resolve, Edit, Projects, Result, Snapshot,
};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};
use storage::{Keys, Settings};
use tauri::{AppHandle, Manager, RunEvent, State, WebviewWindow, WindowEvent};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

#[derive(Default)]
struct Session {
    dirty: AtomicBool,
    confirming: AtomicBool,
}

fn history_path(app: &AppHandle) -> Result<PathBuf> {
    Ok(app
        .path()
        .app_data_dir()
        .map_err(|_| "无法读取应用目录")?
        .join("recent.json"))
}

fn history(app: &AppHandle) -> Vec<PathBuf> {
    history_path(app)
        .ok()
        .and_then(|path| fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn remember(app: &AppHandle, root: PathBuf) -> Result<()> {
    let mut list = history(app);
    list.retain(|path| *path != root);
    list.insert(0, root);
    list.truncate(10);
    let path = history_path(app)?;
    fs::create_dir_all(path.parent().unwrap()).map_err(error)?;
    atomic_write(
        &path,
        &serde_json::to_vec(&list).map_err(|_| "无法保存记录")?,
        true,
    )
}

fn key(path: &Path) -> String {
    digest(path.as_os_str().as_encoded_bytes())
}

#[tauri::command]
fn recent_projects(app: AppHandle) -> Vec<Value> {
    history(&app).iter().map(|root| json!({
        "id": key(root), "name": root.file_name().unwrap_or_default().to_string_lossy(),
        "parent": root.parent().and_then(Path::file_name).unwrap_or_default().to_string_lossy()
    })).collect()
}

#[tauri::command]
async fn open_project(
    app: AppHandle,
    window: WebviewWindow,
    projects: State<'_, Projects>,
    recent: Option<String>,
    changes: tauri::ipc::Channel<String>,
) -> Result<Option<Snapshot>> {
    let root = if let Some(id) = recent {
        let path = history(&app)
            .into_iter()
            .find(|path| key(path) == id)
            .ok_or("请重新选择项目文件夹")?;
        if path.canonicalize().map_err(error)? != path {
            return Err("项目目录已改变，请重新选择".into());
        }
        path
    } else {
        let Some(path) = app
            .dialog()
            .file()
            .set_parent(&window)
            .set_title("选择项目文件夹")
            .blocking_pick_folder()
        else {
            return Ok(None);
        };
        path.into_path()
            .map_err(|_| "项目路径无效")?
            .canonicalize()
            .map_err(error)?
    };
    let data = projects.open(root.clone(), changes)?;
    let _ = remember(&app, root);
    Ok(Some(data))
}

#[tauri::command]
fn close_project(
    projects: State<'_, Projects>,
    agents: State<'_, agent::Agents>,
    id: String,
) -> Result<()> {
    projects.lock()?.remove(&id);
    agents.close(Some(&id));
    Ok(())
}

#[tauri::command]
async fn refresh_project(
    app: AppHandle,
    id: String,
    versions: std::collections::HashMap<String, String>,
) -> Result<Snapshot> {
    tauri::async_runtime::spawn_blocking(move || app.state::<Projects>().refresh(id, versions))
        .await
        .map_err(|_| "读取项目变化失败")?
}

#[tauri::command]
async fn edit_project(
    projects: State<'_, Projects>,
    id: String,
    path: String,
    op: Edit,
) -> Result<String> {
    projects.edit(&id, &path, op)
}

#[tauri::command]
async fn write_image(
    projects: State<'_, Projects>,
    id: String,
    name: String,
    folder: String,
    bytes: String,
) -> Result<Value> {
    let data = STANDARD.decode(bytes).map_err(|_| "图片内容无效")?;
    let mime = image_mime(Path::new(&name)).ok_or("不支持的图片格式")?;
    if !component(&name) || data.is_empty() {
        return Err("图片无效".into());
    }
    let profile = {
        let handles = projects.lock()?;
        let project = handles.get(&id).ok_or("项目已关闭")?;
        if folder != project.profile.folder() {
            return Err("图片目录已变化，请重新插入".into());
        }
        let target = resolve(&project.root, &format!("{folder}/{name}"), true)?;
        atomic_write(&target, &data, false)?;
        project.profile.clone()
    };
    Ok(profile.upload(&name, mime, data).await)
}

#[tauri::command]
async fn save_storage(
    projects: State<'_, Projects>,
    id: String,
    config: Settings,
    keys: Option<Keys>,
) -> Result<()> {
    let mut handles = projects.lock()?;
    let project = handles.get_mut(&id).ok_or("项目已关闭")?;
    let profile = project.profile.configure(config, keys, false)?;
    profile.save(&key(&project.root))?;
    project.profile = profile;
    Ok(())
}

#[tauri::command]
async fn test_storage(
    projects: State<'_, Projects>,
    id: String,
    config: Settings,
    keys: Option<Keys>,
) -> Result<Value> {
    let profile = projects
        .lock()?
        .get(&id)
        .ok_or("项目已关闭")?
        .profile
        .configure(config, keys, true);
    match profile {
        Ok(profile) => Ok(profile.probe().await),
        Err(code) => Ok(json!({"ok":false, "code":code})),
    }
}

#[tauri::command]
async fn export_file(window: WebviewWindow, name: String, bytes: String) -> Result<bool> {
    if !component(&name) {
        return Err("文件名无效".into());
    }
    let data = STANDARD.decode(bytes).map_err(|_| "无效的文件内容")?;
    let Some(file) = window
        .dialog()
        .file()
        .set_parent(&window)
        .set_file_name(name)
        .blocking_save_file()
    else {
        return Ok(false);
    };
    let path = file.into_path().map_err(|_| "无效的保存路径")?;
    atomic_write(&path, &data, true)?;
    Ok(true)
}

#[tauri::command]
fn reveal_image(projects: State<'_, Projects>, id: String, path: String) -> Result<()> {
    let root = projects.lock()?.get(&id).ok_or("项目已关闭")?.root.clone();
    let file = resolve(&root, &path, false)?;
    if !file.is_file() || image_mime(&file).is_none() {
        return Err("找不到项目内的图片".into());
    }
    tauri_plugin_opener::reveal_item_in_dir(file).map_err(|_| "无法在 Finder 中显示图片".into())
}

#[tauri::command]
fn open_external(url: String) -> Result<()> {
    let uri = tauri::Url::parse(&url).map_err(|_| "无效的链接")?;
    if !matches!(uri.scheme(), "http" | "https" | "mailto") {
        return Err("不支持该链接".into());
    }
    tauri_plugin_opener::open_url(uri.as_str(), None::<&str>).map_err(|_| "无法打开链接".into())
}

#[tauri::command]
fn set_dirty(session: State<'_, Session>, dirty: bool) {
    session.dirty.store(dirty, Ordering::SeqCst);
}

fn confirm_quit(app: &AppHandle) {
    let session = app.state::<Session>();
    if session.confirming.swap(true, Ordering::SeqCst) {
        return;
    }
    let handle = app.clone();
    app.dialog()
        .message("仍有未保存的更改或正在写入的图片。现在退出可能会丢失这些内容。")
        .title("退出纸屿？")
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(
            "放弃并退出".into(),
            "继续编辑".into(),
        ))
        .show(move |discard| {
            handle
                .state::<Session>()
                .confirming
                .store(false, Ordering::SeqCst);
            if discard {
                handle.exit(0);
            }
        });
}

fn serve_image(app: &AppHandle, path: &str) -> Result<(&'static str, Vec<u8>)> {
    let (id, encoded) = path
        .trim_start_matches('/')
        .split_once('/')
        .ok_or("无效请求")?;
    let relative = percent_encoding::percent_decode_str(encoded)
        .decode_utf8()
        .map_err(|_| "无效路径")?;
    app.state::<Projects>().image(id, &relative)
}

pub fn builder() -> tauri::Builder<tauri::Wry> {
    tauri::Builder::default()
        .menu(menu::build)
        .on_menu_event(menu::dispatch)
        .manage(Projects::default())
        .manage(agent::Agents::default())
        .manage(Session::default())
        .manage(phone::Bridge::default())
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri::plugin::Builder::<tauri::Wry>::new("local-navigation")
                .on_navigation(|_, url| {
                    url.scheme() == "tauri" && url.host_str() == Some("localhost")
                })
                .build(),
        )
        .register_asynchronous_uri_scheme_protocol("isleimg", |ctx, req, responder| {
            let app = ctx.app_handle().clone();
            tauri::async_runtime::spawn_blocking(move || {
                let response = tauri::http::Response::builder()
                    .header("Cache-Control", "no-store")
                    .header(
                        "Content-Security-Policy",
                        "default-src 'none'; style-src 'unsafe-inline'; sandbox",
                    )
                    .header("X-Content-Type-Options", "nosniff")
                    .header("Access-Control-Allow-Origin", "tauri://localhost");
                let response = match serve_image(&app, req.uri().path()) {
                    Ok((mime, data)) => response.header("Content-Type", mime).body(data),
                    Err(_) => response.status(404).body(Vec::new()),
                };
                responder.respond(response.unwrap());
            });
        })
        .invoke_handler(tauri::generate_handler![
            phone::phone,
            clipboard::copy_content,
            clipboard::paste_content,
            agent::local_agents,
            agent::agent_models,
            agent::answer_agent,
            agent::choose_agent,
            agent::run_agent,
            agent::stop_agent,
            recent_projects,
            open_project,
            close_project,
            edit_project,
            refresh_project,
            write_image,
            save_storage,
            test_storage,
            export_file,
            open_external,
            reveal_image,
            set_dirty
        ])
}

pub fn run(context: tauri::Context<tauri::Wry>) {
    builder()
        .build(context)
        .expect("无法启动纸屿")
        .run(|app, event| match event {
            RunEvent::Exit => {
                app.state::<phone::Bridge>().stop();
                app.state::<agent::Agents>().close(None);
            }
            RunEvent::WindowEvent {
                event: WindowEvent::CloseRequested { api, .. },
                ..
            } => {
                api.prevent_close();
                if app.state::<Session>().dirty.load(Ordering::SeqCst) {
                    confirm_quit(app)
                } else {
                    app.exit(0);
                }
            }
            RunEvent::ExitRequested {
                api, code: None, ..
            } if app.state::<Session>().dirty.load(Ordering::SeqCst) => {
                api.prevent_exit();
                confirm_quit(app);
            }
            _ => (),
        });
}
