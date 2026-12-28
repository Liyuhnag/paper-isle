mod options;
mod protocol;

use options::{Options, Permission};
use tokio::sync::oneshot;
use uuid::Uuid;

use crate::files::{atomic_write, error, Projects, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    env, fs,
    os::unix::{fs::PermissionsExt, process::CommandExt},
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Arc, Mutex},
    time::Duration,
};
use tauri::{ipc::Channel, AppHandle, Manager, State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;
use tempfile::TempDir;
use tokio::{
    io::{AsyncReadExt, BufReader},
    process::{Child, Command},
    time::timeout,
};

#[derive(Clone, Copy, Deserialize, Hash, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Codex,
    Claude,
}

impl Provider {
    fn name(self) -> &'static str {
        match self {
            Self::Codex => "codex",
            Self::Claude => "claude",
        }
    }
}

fn search_path() -> Vec<PathBuf> {
    // Finder-launched apps typically have a minimal PATH. Also pass the
    // expanded PATH to npm launchers whose shebang uses /usr/bin/env node.
    let mut dirs: Vec<_> = env::split_paths(&env::var_os("PATH").unwrap_or_default())
        .filter(|p| p.is_absolute())
        .collect();
    if let Some(home) = env::var_os("HOME").map(PathBuf::from) {
        dirs.extend(
            [".local/bin", ".npm-global/bin", ".volta/bin", ".bun/bin"].map(|dir| home.join(dir)),
        );
        if let Ok(versions) = fs::read_dir(home.join(".nvm/versions/node")) {
            let mut paths: Vec<_> = versions.flatten().map(|v| v.path().join("bin")).collect();
            paths.sort();
            dirs.extend(paths.into_iter().rev());
        }
    }
    dirs.extend(["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"].map(PathBuf::from));
    dirs
}

fn executable(path: &Path) -> bool {
    path.is_absolute()
        && path
            .metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

fn preference(app: &AppHandle, provider: Provider) -> Result<PathBuf> {
    Ok(app
        .path()
        .app_data_dir()
        .map_err(|_| "无法读取应用目录")?
        .join(format!("{}.path", provider.name())))
}

fn find(app: &AppHandle, provider: Provider) -> Result<Option<PathBuf>> {
    if let Ok(saved) = fs::read_to_string(preference(app, provider)?) {
        return Ok(Some(PathBuf::from(saved)));
    }
    Ok(search_path()
        .into_iter()
        .map(|dir| dir.join(provider.name()))
        .find(|p| executable(p)))
}

#[tauri::command]
pub fn local_agents(app: AppHandle) -> Result<Value> {
    let mut list = json!({});
    for provider in [Provider::Codex, Provider::Claude] {
        let path = find(&app, provider)?;
        list[provider.name()] = json!({
            "available":path.as_deref().is_some_and(executable),
            "path":path, "custom":preference(&app, provider)?.is_file()
        });
    }
    Ok(list)
}

// The webview may request a native picker, never supply a path or argv.
#[tauri::command]
pub async fn choose_agent(
    app: AppHandle,
    window: WebviewWindow,
    provider: Provider,
    reset: bool,
) -> Result<Value> {
    let file = preference(&app, provider)?;
    if reset {
        if file.is_file() {
            fs::remove_file(file).map_err(error)?;
        }
    } else if let Some(picked) = app
        .dialog()
        .file()
        .set_parent(&window)
        .set_title(format!("选择可信的 {} 可执行文件", provider.name()))
        .blocking_pick_file()
    {
        let path = picked.into_path().map_err(|_| "无效的程序路径")?;
        if !executable(&path) {
            return Err("请选择可执行文件。".into());
        }
        fs::create_dir_all(file.parent().unwrap()).map_err(error)?;
        atomic_write(
            &file,
            path.to_str().ok_or("无效的程序路径")?.as_bytes(),
            true,
        )?;
    }
    local_agents(app)
}

fn launch(
    provider: Provider,
    program: &Path,
    root: &Path,
    dir: &Path,
    session: Option<&str>,
    options: &Options,
) -> Result<Child> {
    if !executable(program) {
        return Err(format!(
            "找不到 {}，请安装或在 Agent 菜单选择程序。",
            provider.name()
        ));
    }
    if root.canonicalize().map_err(error)? != root {
        return Err("项目目录已变化，请重新打开。".into());
    }
    let mut paths = search_path();
    paths.insert(0, program.parent().unwrap().to_owned());
    // Review stays isolated. For project turns the CLI enforces the selected native mode.
    const POLICY: &str = r#"(version 1)(allow default)
        (deny file-write* file-read-data (subpath (param "PROJECT")))"#;
    options.validate()?;
    let mut cmd = if options.permission.direct() {
        let mut command = Command::new(program);
        command.current_dir(root);
        command
    } else {
        let mut command = Command::new("/usr/bin/sandbox-exec");
        command
            .arg("-D")
            .arg(format!("PROJECT={}", root.to_str().ok_or("项目路径无效")?))
            .args(["-p", POLICY])
            .arg(program)
            .current_dir(dir);
        command
    };
    cmd.args(provider.args(session, options))
        .env(
            "PATH",
            env::join_paths(paths).map_err(|_| "Agent 搜索路径无效")?,
        )
        .env_remove("CLAUDECODE")
        .env_remove("CODEX_THREAD_ID")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    cmd.as_std_mut().process_group(0);
    cmd.spawn()
        .map_err(|_| "无法启动 Agent，请检查程序路径和权限。".into())
}

#[tauri::command]
pub async fn agent_models(app: AppHandle, provider: Provider) -> Result<Value> {
    let program = find(&app, provider)?.ok_or("尚未找到程序")?;
    read_catalog(program, provider).await
}

async fn read_catalog(program: PathBuf, provider: Provider) -> Result<Value> {
    let dir = tempfile::tempdir().map_err(error)?;
    let mut command = Command::new(&program);
    let mut paths = search_path();
    paths.insert(0, program.parent().unwrap().to_owned());
    command
        .current_dir(dir.path())
        .env(
            "PATH",
            env::join_paths(paths).map_err(|_| "Agent 搜索路径无效")?,
        )
        .env_remove("CLAUDECODE")
        .env_remove("CODEX_THREAD_ID")
        .args(provider.args(None, &Options::default()))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    if matches!(provider, Provider::Claude) {
        command.args(["--input-format", "stream-json"]);
    }
    command.as_std_mut().process_group(0);
    let mut child = command.spawn().map_err(|_| "无法启动 CLI 读取模型")?;
    let result = timeout(
        Duration::from_secs(15),
        protocol::models(
            provider,
            child.stdin.take().unwrap(),
            BufReader::new(child.stdout.take().unwrap()),
        ),
    )
    .await;
    kill_group(child.id().unwrap());
    let _ = child.wait().await;
    result.map_err(|_| "读取模型超时，请重试")?
}

// An approval can be answered once, for one action in one running turn.
// Dropping its sender on cancellation also unblocks a CLI waiting for input.
#[derive(Default)]
struct Gate {
    stream: Option<Channel<Value>>,
    pending: Mutex<Option<(String, oneshot::Sender<bool>)>>,
    stopped: std::sync::atomic::AtomicBool,
}
impl Gate {
    async fn ask(&self, title: &str, detail: &str) -> Result<bool> {
        let Some(stream) = &self.stream else {
            return Ok(false);
        };
        if detail.trim().is_empty() || detail.len() > 128 * 1024 {
            return Err("操作内容为空或过长，未授权。".into());
        }
        let id = Uuid::new_v4().to_string();
        let (tx, rx) = oneshot::channel();
        {
            let mut pending = self.pending.lock().unwrap();
            if self.stopped.load(std::sync::atomic::Ordering::SeqCst) {
                return Err("已停止".into());
            }
            *pending = Some((id.clone(), tx));
        }
        stream
            .send(json!({"approval":{"id":id,"title":title,"detail":detail}}))
            .map_err(|_| "对话已关闭")?;
        rx.await.map_err(|_| "已停止".into())
    }
}

#[tauri::command]
pub fn answer_agent(
    agents: State<'_, Agents>,
    job: String,
    approval: String,
    allow: bool,
) -> Result<()> {
    for thread in agents.0.lock().unwrap().values() {
        if !thread.running.as_ref().is_some_and(|(key, _)| *key == job) {
            continue;
        }
        let mut pending = thread.gate.pending.lock().unwrap();
        if pending.as_ref().is_some_and(|(id, _)| id == &approval) {
            let (_, tx) = pending.take().unwrap();
            return tx.send(allow).map_err(|_| "操作已结束".into());
        }
    }
    Err("授权请求已失效".into())
}

async fn exchange(
    provider: Provider,
    child: &mut Child,
    session: Option<&str>,
    prompt: &str,
    options: &Options,
    gate: &Gate,
    emit: impl Fn(&str) -> Result<()>,
) -> Result<(String, String)> {
    let stdin = child.stdin.take().unwrap();
    let stdout = BufReader::new(child.stdout.take().unwrap());
    let mut stderr = child.stderr.take().unwrap();
    let diagnostics = tokio::spawn(async move {
        let mut bytes = Vec::new();
        let _ = (&mut stderr).take(16384).read_to_end(&mut bytes).await;
        let _ = tokio::io::copy(&mut stderr, &mut tokio::io::sink()).await;
        String::from_utf8_lossy(&bytes).into_owned()
    });
    let result = match provider {
        Provider::Codex => {
            protocol::codex(stdin, stdout, session, prompt, options, gate, emit).await
        }
        Provider::Claude => protocol::claude(stdin, stdout, prompt, options, gate, emit).await,
    };
    if result.is_err() {
        if let Ok(Ok(message)) = timeout(Duration::from_millis(100), diagnostics).await {
            let reason = protocol::failure(provider, &message);
            if !message.is_empty() && reason != protocol::failure(provider, "") {
                return Err(reason);
            }
        }
    }
    result
}

struct Conversation {
    dir: Arc<TempDir>,
    session: Option<String>,
    running: Option<(String, u32)>,
    gate: Arc<Gate>,
}

fn kill_group(pid: u32) {
    // SAFETY: each child is a process-group leader. No child is reaped until
    // the corresponding pid is removed from the registry under the lock.
    unsafe {
        libc::killpg(pid as i32, libc::SIGKILL);
    }
}

impl Conversation {
    fn stop(&mut self) {
        if let Some((_, pid)) = self.running.take() {
            self.gate
                .stopped
                .store(true, std::sync::atomic::Ordering::SeqCst);
            self.gate.pending.lock().unwrap().take();
            kill_group(pid);
        }
    }
}

type Key = (String, Provider, String, bool);
#[derive(Default)]
pub struct Agents(Mutex<HashMap<Key, Conversation>>);

impl Agents {
    pub fn close(&self, project: Option<&str>) {
        self.0.lock().unwrap().retain(|(id, _, _, _), entry| {
            if project.is_some_and(|p| p != id) {
                return true;
            }
            entry.stop();
            false
        });
    }
}

#[tauri::command]
pub fn stop_agent(agents: State<'_, Agents>, job: String) {
    for thread in agents.0.lock().unwrap().values_mut() {
        if thread.running.as_ref().is_some_and(|(key, _)| *key == job) {
            thread.stop();
        }
    }
}

#[derive(Deserialize)]
pub struct Request {
    project: String,
    provider: Provider,
    conversation: String,
    job: String,
    prompt: String,
    #[serde(default)]
    options: Options,
}

#[tauri::command]
pub async fn run_agent(
    app: AppHandle,
    projects: State<'_, Projects>,
    agents: State<'_, Agents>,
    request: Request,
    stream: Channel<Value>,
) -> Result<String> {
    let Request {
        project,
        provider,
        conversation,
        job,
        prompt,
        options,
    } = request;
    if prompt.trim().is_empty() || prompt.len() > 512 * 1024 {
        return Err("请填写问题，并将发送内容限制在 512 KiB 内。".into());
    }
    let program = find(&app, provider)?.ok_or_else(|| {
        format!(
            "未找到 {}，请安装或在 Agent 菜单选择程序。",
            provider.name()
        )
    })?;
    let key = (project, provider, conversation, options.permission.direct());
    let gate = Arc::new(Gate {
        stream: Some(stream.clone()),
        ..Gate::default()
    });
    let (mut child, session, _dir) = {
        let projects = projects.lock()?;
        let root = &projects.get(&key.0).ok_or("项目已关闭")?.root;
        let mut threads = agents.0.lock().unwrap();
        if threads
            .values()
            .filter(|entry| entry.running.is_some())
            .count()
            >= 4
        {
            return Err("已有四个请求运行中，请稍后重试。".into());
        }
        if !threads.contains_key(&key) {
            threads.insert(
                key.clone(),
                Conversation {
                    dir: Arc::new(tempfile::tempdir().map_err(error)?),
                    session: None,
                    running: None,
                    gate: gate.clone(),
                },
            );
        }
        let entry = threads.get_mut(&key).unwrap();
        if entry.running.is_some() {
            return Err("正在回复，请稍候。".into());
        }
        let child = launch(
            provider,
            &program,
            root,
            entry.dir.path(),
            entry.session.as_deref(),
            &options,
        )?;
        entry.gate = gate.clone();
        entry.running = Some((job.clone(), child.id().unwrap()));
        (child, entry.session.clone(), entry.dir.clone())
    };
    let result = timeout(Duration::from_secs(300), async {
        // The renderer may have requested cancellation before registration.
        stream.send(Value::Null).map_err(|_| "对话已关闭")?;
        exchange(
            provider,
            &mut child,
            session.as_deref(),
            &prompt,
            &options,
            &gate,
            |delta| stream.send(json!(delta)).map_err(|_| "对话已关闭".into()),
        )
        .await
    })
    .await
    .unwrap_or_else(|_| Err("等待 Agent 超时，请重试。".into()));
    let reply = {
        let mut threads = agents.0.lock().unwrap();
        match threads.get_mut(&key) {
            Some(entry) if entry.running.as_ref().is_some_and(|(id, _)| *id == job) => {
                entry.running = None;
                entry.gate = Arc::default();
                result.map(|(session, text)| {
                    entry.session = Some(session);
                    text
                })
            }
            _ => Err("已停止".into()),
        }
    };
    drop(gate);
    // Let a successful CLI flush its native session after stdin closes.
    // On failure or timeout the whole process group must be released.
    if reply.is_err() || timeout(Duration::from_secs(1), child.wait()).await.is_err() {
        if let Some(pid) = child.id() {
            kill_group(pid);
        }
        let _ = child.wait().await;
    }
    reply
}

#[cfg(test)]
mod tests;
