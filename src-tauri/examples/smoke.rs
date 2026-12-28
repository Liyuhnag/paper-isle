// Runs the release webview and the real command handlers with an isolated test project.
// No test IPC, environment switch or hidden route is compiled into the app.
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
static PASSED: AtomicBool = AtomicBool::new(false);
use tauri::{webview::PageLoadEvent, Manager};

fn main() {
    let mut context = tauri::generate_context!();
    context.config_mut().identifier = "app.paperisle.smoke".into();
    context.config_mut().app.windows[0].title = "纸屿 · 临时项目测试".into();
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap().join("桌面端测试");
    fs::create_dir(&root).unwrap();
    fs::create_dir(root.join("空目录")).unwrap();
    fs::write(
        root.join("README.md"),
        "\u{feff}# 桌面测试\r\n\r\n![图片](本地.png)\r\n\r\n正文",
    )
    .unwrap();
    fs::write(root.join("本地.png"), include_bytes!("../icons/32x32.png")).unwrap();
    fs::write(root.join("config.yaml"), "hello: world\n").unwrap();
    fs::write(root.join("doc.xml"), "<ok/>").unwrap();
    let data = root.clone();
    let cli = temp.path().join("paper-isle-smoke-cli");
    fs::write(&cli, include_bytes!("claude-smoke.sh")).unwrap();
    fs::set_permissions(&cli, fs::Permissions::from_mode(0o700)).unwrap();
    paper_isle::builder()
        .setup(move |app| {
            let path = app.path().app_data_dir()?;
            assert!(path.ends_with("app.paperisle.smoke"));
            fs::create_dir_all(&path)?;
            fs::write(path.join("claude.path"), cli.to_str().unwrap())?;
            fs::write(path.join("recent.json"), serde_json::to_vec(&[data])?)?;
            Ok(())
        })
        .on_page_load(move |webview, payload| {
            if payload.event() != PageLoadEvent::Finished {
                return;
            }
            let webview = webview.clone();
            let root = root.clone();
            let script = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/smoke.js")).unwrap();
            webview.eval(script).unwrap();
            std::thread::spawn(move || {
                let (tx, rx) = std::sync::mpsc::channel();
                let mut last = String::new();
                let incoming = root.join("外部目录");
                let renamed = root.join("归档");
                for step in 0..180 {
                    std::thread::sleep(Duration::from_millis(150));
                    let send = tx.clone();
                    webview
                        .eval_with_callback(
                            "JSON.stringify([window.smokeResult,document.body.innerText.slice(0,380),document.querySelector('.file.active')?.textContent,document.querySelector('.notice')?.textContent,window.testError])",
                            move |s| {
                                let _ = send.send(s);
                            },
                        )
                        .unwrap();
                    last = rx.recv_timeout(Duration::from_secs(2)).unwrap_or_default();
                    // Simulate another app changing the open project without using editor IPC.
                    if last.contains("external-create") && !incoming.exists() {
                        fs::create_dir(&incoming).unwrap();
                        fs::write(incoming.join("新增.md"), "# 外部写入").unwrap();
                    }
                    if last.contains("external-rename") && incoming.exists() {
                        fs::rename(&incoming, &renamed).unwrap();
                    }
                    if last.contains("external-remove") && renamed.exists() {
                        fs::remove_file(renamed.join("新增.md")).unwrap();
                        fs::remove_dir(&renamed).unwrap();
                    }
                    if step % 20 == 5 { eprintln!("Smoke status: {last}"); }
                    if last.contains("SMOKE_OK") || last.contains("ERROR:") {
                        break;
                    }
                }
                let contents = fs::read_to_string(root.join("README.md")).unwrap();
                let note = fs::read_to_string(root.join("新笔记.md")).unwrap_or_default();
                let image = fs::read_dir(root.join("images")).ok().and_then(|mut list| list.next()?.ok());
                let passed = last.contains("SMOKE_OK")
                    && contents.contains("写入成功")
                    && contents.starts_with("\u{feff}# ")
                    && contents.contains("\r\n")
                    && image.is_some_and(|item| note.contains(&format!("images/{}",item.file_name().to_string_lossy())) && item.metadata().is_ok_and(|m|m.len()>0));
                PASSED.store(passed,Ordering::SeqCst);
                eprintln!("WebKit smoke test: {last}. Saved document: {contents:?}");
                let _ = fs::remove_file(
                    webview
                        .app_handle()
                        .path()
                        .app_data_dir()
                        .unwrap()
                        .join("recent.json"),
                );
                let _ = fs::remove_file(webview.app_handle().path().app_data_dir().unwrap().join("claude.path"));
                webview.app_handle().exit(if passed { 0 } else { 1 });
            });
        })
        .build(context)
        .unwrap()
        .run(move |_, event| {
            if let tauri::RunEvent::Exit = event {
                let _ = fs::remove_dir_all(temp.path());
                if !PASSED.load(Ordering::SeqCst) { std::process::exit(1); }
            }
        });
}
