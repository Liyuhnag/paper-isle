// Compiled only for the isolated integration test. Drive the real NSH refs,
// PDFKit, project watcher, and CLI with files owned by this process.
use crate::{agent::Permission, model, workspace::Ui};
use nsh_base::{EditorCommand, EditorPosition, EditorSelection};
use nsh_core::{element::desktop, prelude::*};
use nsh_platform_macos::objc2_foundation::NSString;
use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf, sync::OnceLock, time::Duration};
use tempfile::TempDir;

const INLINE: &str = include_str!("../examples/inline.md");
static PANICKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static DIR: OnceLock<PathBuf> = OnceLock::new();
static OUTCOME: OnceLock<Result<(), String>> = OnceLock::new();

unsafe extern "C" {
    fn paper_fill(text: &NSString) -> bool;
    fn paper_click(id: &NSString) -> bool;
    fn paper_park_mouse();
    fn paper_resize_fixture(width: f64, height: f64);
    fn paper_select_excerpt(token: &NSString) -> bool;
    fn paper_dialog(name: &NSString, choice: &NSString) -> bool;
    fn paper_key(key: &NSString, code: u16, command: bool) -> bool;
    fn paper_inspect(path: &NSString) -> bool;
    fn paper_editor_end() -> bool;
    fn paper_click_book_link(token: &NSString) -> bool;
}
pub fn dir() -> PathBuf {
    DIR.get().unwrap().clone()
}
fn root() -> PathBuf {
    dir().join("文稿").join("桌面端测试")
}

pub fn prepare() -> TempDir {
    // NSH can recover from a failing event handler. Such a run must still fail CI.
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        PANICKED.store(true, std::sync::atomic::Ordering::SeqCst);
        previous(info);
    }));
    let temp = tempfile::Builder::new()
        .prefix("paper-isle-")
        .tempdir_in("/tmp")
        .unwrap();
    DIR.set(temp.path().canonicalize().unwrap()).unwrap();
    fs::create_dir_all(root()).unwrap();
    fs::write(
        root().join("README.md"),
        format!("\u{feff}{}", INLINE.replace('\n', "\r\n")),
    )
    .unwrap();
    fs::write(
        root().join("本地.png"),
        include_bytes!("../icons/128x128.png"),
    )
    .unwrap();
    fs::write(root().join("文档.txt"), "**纯文本**").unwrap();
    fs::write(
        root().join("阅读.PDF"),
        include_bytes!("../examples/reading.pdf"),
    )
    .unwrap();
    fs::write(root().join("config.yaml"), "paper: isle").unwrap();
    fs::write(root().join("book.xml"), "<book/>").unwrap();
    let cli = dir().join("paper-isle-smoke-cli.ts");
    fs::write(&cli, include_bytes!("../examples/claude-smoke.ts")).unwrap();
    fs::set_permissions(&cli, fs::Permissions::from_mode(0o700)).unwrap();
    // Never let a change in the default selection reach a user's real CLI.
    for name in ["claude.path", "codex.path"] {
        fs::write(dir().join(name), cli.to_str().unwrap()).unwrap();
    }
    model::persist(&dir().join("recent.json"), &vec![root()]).unwrap();
    let prefs = model::Preferences {
        provider: "codex".into(),
        ..Default::default()
    };
    model::persist(&dir().join("native.json"), &prefs).unwrap();
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(135));
        if !matches!(OUTCOME.get(), Some(Ok(()))) {
            eprintln!("NSH smoke test timeout");
            std::process::exit(1)
        }
    });
    temp
}

pub fn check() {
    if PANICKED.load(std::sync::atomic::Ordering::SeqCst) || !matches!(OUTCOME.get(), Some(Ok(())))
    {
        eprintln!("Smoke failure: {:?}", OUTCOME.get());
        std::process::exit(1)
    }
}
pub fn start(ui: Ui) {
    spawn(async move {
        let result = steps(ui).await;
        if result.is_ok() {
            eprintln!("NSH smoke test: SMOKE_OK")
        } else {
            eprintln!("NSH smoke test: {result:?}")
        }
        OUTCOME.set(result).unwrap();
        ui.services().agents.close(None);
        desktop::quit();
    });
}
async fn wait(ui: Ui, description: &str, test: impl Fn() -> bool) -> Result<(), String> {
    eprintln!("Checking {description}");
    for _ in 0..125 {
        timer(Duration::from_millis(40)).await;
        if test() {
            return Ok(());
        }
    }
    Err(format!("{description} · {}", ui.status.get()))
}
async fn inspect(name: &str) -> Result<(), String> {
    // Clear hover state before inspecting the native window.
    // SAFETY: local mouse-moved event only. Never move the system pointer.
    run_on_main_thread(|| unsafe { paper_park_mouse() })
        .await
        .map_err(|e| e.to_string())?;
    timer(Duration::from_millis(350)).await;
    let path = std::env::var_os("PAPER_ISLE_SMOKE_CAPTURES")
        .map(|d| {
            PathBuf::from(d)
                .join(format!("{name}.png"))
                .to_string_lossy()
                .to_string()
        })
        .unwrap_or_default();
    // SAFETY: runs on the main thread, reads the app's own window only.
    let native = run_on_main_thread(move || unsafe { paper_inspect(&NSString::from_str(&path)) })
        .await
        .map_err(|e| e.to_string())?;
    if !native {
        return Err("窗口没有显示或含有 WebView".into());
    }
    Ok(())
}
async fn press_key(value: &'static str, code: u16, command: bool) -> Result<(), String> {
    // SAFETY: the fixture sends events to its own NSApplication on the main thread.
    let ok =
        run_on_main_thread(move || unsafe { paper_key(&NSString::from_str(value), code, command) })
            .await
            .map_err(|e| e.to_string())?;
    if ok {
        Ok(())
    } else {
        Err(format!("无法输入 {value}"))
    }
}
async fn dialog(value: &'static str, choice: &'static str) -> Result<(), String> {
    for _ in 0..30 {
        timer(Duration::from_millis(100)).await;
        // SAFETY: the sheet is owned by the isolated test window.
        if run_on_main_thread(move || unsafe {
            paper_dialog(&NSString::from_str(value), &NSString::from_str(choice))
        })
        .await
        .map_err(|e| e.to_string())?
        {
            return Ok(());
        }
    }
    Err(format!("缺少对话框 {choice}"))
}
async fn click(id: &'static str) -> Result<(), String> {
    eprintln!("Clicking {id}");
    // SAFETY: the AppKit helper only posts local mouse events to our fixture.
    for _ in 0..25 {
        if run_on_main_thread(move || unsafe { paper_click(&NSString::from_str(id)) })
            .await
            .map_err(|e| e.to_string())?
        {
            timer(Duration::from_millis(120)).await;
            return Ok(());
        }
        // Wait until the view has actually scrolled on screen. Offscreen
        // targets never receive a mouse event and no press is replayed.
        timer(Duration::from_millis(40)).await;
    }
    Err(format!("未找到可见控件 {id}"))
}
async fn fill(id: &'static str, text: &'static str) -> Result<(), String> {
    click(id).await?;
    // SAFETY: the helper only acts on the test app's own field editor.
    let ok = run_on_main_thread(move || unsafe { paper_fill(&NSString::from_str(text)) })
        .await
        .map_err(|e| e.to_string())?;
    if !ok {
        return Err(format!("设置输入框没有获得焦点 {id}"));
    }
    timer(Duration::from_millis(130)).await;
    Ok(())
}
async fn settings_screens(ui: Ui) -> Result<(), String> {
    use crate::{preferences::Layout, shortcuts::Kind};
    for (id, n, name) in [
        ("settings-7", 7, "pinyin"),
        ("settings-8", 8, "agents"),
        ("settings-9", 9, "storage"),
        ("settings-10", 10, "layouts"),
        ("settings-5", 5, "markdown"),
        ("settings-6", 6, "ai"),
    ] {
        click(id).await?;
        inspect(name).await?;
        if ui.preferences.get() != n {
            return Err(format!(
                "设置定位失败：{name}，当前位置 {}",
                ui.preferences.get()
            ));
        }
        if n == 7 {
            click("拼音检索").await?;
            wait(ui, "pinyin off", || {
                ui.commands(Kind::Markdown, "bg").is_empty()
            })
            .await?;
            click("拼音检索").await?;
            wait(ui, "pinyin on", || {
                ui.commands(Kind::Markdown, "bg")
                    .first()
                    .is_some_and(|c| c.name == "表格")
            })
            .await?;
        }
        if n == 9 {
            click("storage-cloud").await?;
            inspect("cloud").await?;
            click("storage-local").await?;
        }
    }
    click("add-command-1").await?;
    inspect("add-ai").await?;
    fill("command-name", "对照翻译").await?;
    fill("command-content", "请逐段翻译，保留原文。").await?;
    click("save-command").await?;
    wait(ui, "saved AI command", || {
        ui.commands(Kind::Ai, "dzfy")
            .iter()
            .any(|c| c.name == "对照翻译")
    })
    .await?;
    click("settings-5").await?;
    fill("trigger-0", "＠").await?;
    wait(ui, "swapped trigger keys", || {
        ui.trigger(Kind::Markdown) == "@" && ui.trigger(Kind::Ai) == "/"
    })
    .await?;
    fill("trigger-0", "/").await?;
    wait(ui, "restored trigger keys", || {
        ui.trigger(Kind::Markdown) == "/" && ui.trigger(Kind::Ai) == "@"
    })
    .await?;
    fill("alias-0-表格", "grid").await?;
    press_key("\r", 36, false).await?;
    wait(ui, "alias committed", || {
        ui.commands(Kind::Markdown, "grid")
            .first()
            .is_some_and(|c| c.name == "表格")
    })
    .await?;
    click("visible-0-表格").await?;
    wait(ui, "hide command", || {
        ui.commands(Kind::Markdown, "grid").is_empty()
    })
    .await?;
    click("visible-0-表格").await?;
    click("简写直接应用").await?;
    wait(ui, "enable instant aliases", || {
        ui.data.with(|m| m.prefs.commands.instant[0])
    })
    .await?;
    fill("settings-search", "tupiancc").await?;
    press_key("\r", 36, false).await?;
    wait(ui, "find image settings by pinyin", || {
        ui.preferences.get() == 9
    })
    .await?;
    timer(Duration::from_millis(250)).await;
    fill("storage-folder", "../outside").await?;
    click("storage-save").await?;
    let project = ui.data.with(|m| m.library().unwrap().id.clone());
    let folder = || {
        ui.services()
            .projects
            .lock()
            .unwrap()
            .get(&project)
            .unwrap()
            .profile
            .folder()
            .to_string()
    };
    if folder() != "images" {
        return Err("非法图片目录已应用".into());
    }
    fill("storage-folder", "assets/images/").await?;
    click("storage-save").await?;
    wait(ui, "project image setting", || folder() == "assets/images").await?;
    click("settings-8").await?;
    inspect("agent-after-shortcuts").await?;
    click("primary-claude").await?;
    wait(ui, "default CLI", || {
        ui.data.with(|m| m.prefs.provider == "claude")
    })
    .await?;
    click("启用 Claude Code").await?;
    wait(ui, "disabled provider fallback", || {
        ui.data.with(|m| m.prefs.provider == "codex")
    })
    .await?;
    click("启用 Claude Code").await?;
    click("primary-claude").await?;
    wait(ui, "re-enabled CLI", || {
        ui.data.with(|m| m.prefs.provider == "claude")
    })
    .await?;
    ui.set_default_permission(1);
    let id = uuid::Uuid::new_v4();
    if !ui.thread((id, false), |c| {
        c.options.permission == Permission::Supervised
    }) || !ui.thread((id, true), |c| c.options.permission == Permission::Review)
    {
        return Err("新对话权限失效".into());
    }
    ui.set_default_permission(0);
    let services = ui.services();
    let phone = &services.phone;
    phone.mock_invitation();
    timer(Duration::from_millis(1100)).await;
    click("settings-11").await?;
    wait(ui, "native iPhone settings", || ui.preferences.get() == 11).await?;
    inspect("iphone-invite").await?;
    phone.mock_device();
    timer(Duration::from_millis(1100)).await;
    click("phone-approve").await?;
    wait(ui, "local approval", || phone.mock_status() == "paired").await?;
    click("phone-share").await?;
    let expected = ui.data.with(|m| {
        (
            crate::model::filename(m.path()).to_owned(),
            m.doc().unwrap().text.clone(),
        )
    });
    wait(ui, "share selected draft", || {
        phone.mock_shared().as_ref() == Some(&expected)
    })
    .await?;
    click("phone-unshare").await?;
    wait(ui, "unshare", || phone.mock_shared().is_none()).await?;
    click("phone-stop").await?;
    wait(ui, "revoke device", || phone.mock_status() == "off").await?;

    click("settings-10").await?;
    click("layout-C").await?;
    if ui.layout.get() != Layout::Desk || ui.pending_layout.get() != Layout::Outline {
        return Err("布局必须在返回文稿后应用".into());
    }
    click("settings-back").await?;
    wait(ui, "right outline", || {
        ui.layout.get() == Layout::Outline && ui.outline.get()
    })
    .await?;
    inspect("outline-mode").await?;
    ui.open_preferences(10);
    wait(ui, "layout compare", || ui.settings.get()).await?;
    timer(Duration::from_millis(250)).await;
    click("layout-compare").await?;
    wait(ui, "compare bar", || ui.compare.get() && !ui.settings.get()).await?;
    click("上个布局").await?;
    wait(ui, "focus layout", || {
        ui.layout.get() == Layout::Focus && !ui.left.get()
    })
    .await?;
    inspect("focus-mode").await?;
    click("下个布局").await?;
    click("下个布局").await?;
    wait(ui, "three columns", || {
        ui.layout.get() == Layout::Desk && ui.left.get()
    })
    .await?;
    click("关闭对比栏").await?;
    wait(ui, "close compare", || !ui.compare.get()).await?;
    ui.panel.set(crate::workspace::Panel::None);
    Ok(())
}
async fn inline_code(ui: Ui) -> Result<(), String> {
    // Load this sample from disk so test setup never joins the first undo group.
    wait(ui, "inline Markdown", || {
        ui.edit().is_some_and(|api| api.value() == INLINE)
    })
    .await?;
    ui.message("");
    inspect("inline").await?;
    ui.change_dark(true);
    inspect("inline-dark").await?;
    ui.change_dark(false);
    ui.source.set(true);
    inspect("inline-source").await?;
    ui.source.set(false);
    let token = "requests";
    let (prefix, _) = INLINE.split_once(token).unwrap();
    let mut lines = prefix.split('\n');
    let column = lines.next_back().unwrap().encode_utf16().count() as u32;
    let line = lines.count() as u32;
    ui.with_editor(|api| {
        api.set_selections(vec![EditorSelection::new(
            EditorPosition::new(line, column),
            EditorPosition::new(line, column + token.encode_utf16().count() as u32),
        )])
    });
    wait(ui, "inline selection excludes delimiters", || {
        ui.edit().is_some_and(|api| api.selected_text() == token)
    })
    .await?;
    press_key("x", 7, false).await?;
    let changed = INLINE.replacen(token, "x", 1);
    wait(ui, "edit inside backticks", || {
        ui.edit().is_some_and(|api| api.value() == changed)
    })
    .await?;
    if !ui.save() {
        return Err(ui.status.get());
    }
    press_key("z", 6, true).await?;
    wait(ui, "undo inline edit", || {
        ui.edit().is_some_and(|api| api.value() == INLINE)
    })
    .await?;
    if !ui.save() {
        return Err(ui.status.get());
    }
    let raw = fs::read_to_string(root().join("README.md")).map_err(|e| e.to_string())?;
    if raw != format!("\u{feff}{}", INLINE.replace('\n', "\r\n")) {
        return Err("行内代码保存后标记或换行符发生变化".into());
    }
    Ok(())
}
async fn resize(width: f64, height: f64) -> Result<(), String> {
    // SAFETY: NSApp is the isolated smoke process and runs on its main thread.
    run_on_main_thread(move || unsafe { paper_resize_fixture(width, height) })
        .await
        .map_err(|e| e.to_string())?;
    timer(Duration::from_millis(190)).await;
    Ok(())
}
async fn book_pages(ui: Ui) -> Result<(), String> {
    use crate::workspace::{Mode, Panel};
    const CHAPTER: &str = include_str!("../examples/chapter.md");
    let id = ui.data.with(|m| m.library().unwrap().id.clone());
    fs::write(root().join("城市与街道.md"), CHAPTER).map_err(|e| e.to_string())?;
    wait(ui, "open reading sample", || {
        ui.data
            .with(|m| m.library().unwrap().docs.contains_key("城市与街道.md"))
    })
    .await?;
    ui.panel.set(Panel::None);
    ui.left.set(true);
    ui.select(&id, Some("城市与街道.md"));
    wait(ui, "editable book source", || {
        ui.edit().is_some_and(|a| a.value() == CHAPTER)
    })
    .await?;
    ui.message("");
    click("read").await?;
    wait(ui, "two linked columns", || {
        ui.spread.get().columns == 2 && ui.edit().is_none()
    })
    .await?;
    inspect("book-tools").await?;
    click("reading-quiet").await?;
    wait(ui, "clean page", || ui.quiet.get()).await?;
    resize(1000., 598.).await?;
    wait(ui, "wide book", || {
        ui.spread.get().columns == 2 && (ui.center_width.get() - 1000.).abs() < 1.
    })
    .await?;
    inspect("book-clean").await?;
    for token in [
        "在同一座城市里生活的人，对这段距离常常有完全不同的印象",
        "巷子比大路多出两个转角",
        "一张普通地图能够告诉我们街道通往何处",
        "能够看清对面橱窗里的书名",
    ] {
        // SAFETY: only the currently displayed test spread can be selected.
        let selected =
            run_on_main_thread(move || unsafe { paper_select_excerpt(&NSString::from_str(token)) })
                .await
                .map_err(|e| e.to_string())?;
        if !selected {
            return Err(format!("未能选中书页摘录 {token}"));
        }
        wait(ui, "native range", || ui.selected.get().0 == token).await?;
        let count = ui.reading().marks.len();
        if count == 0 {
            click("underline-selection").await?;
        } else {
            ui.mark(false, false);
        }
        wait(ui, "persist underline", || ui.reading().marks.len() > count).await?;
    }
    ui.selection_rect.set(None);
    ui.message("");
    click("page-next").await?;
    wait(ui, "second page", || ui.spread.get().number == 2).await?;
    let second = ui.spread.get();
    inspect("book-next").await?;
    ui.turn(true);
    wait(ui, "third page", || ui.spread.get().number == 3).await?;
    let third = ui.spread.get();
    if third.start != second.end || third.end != third.length {
        return Err(format!("翻页未覆盖全文 {third:?}"));
    }
    inspect("book-last").await?;
    ui.turn(false);
    wait(ui, "previous page starts at the same word", || {
        ui.spread.get() == second
    })
    .await?;
    click("page-prev").await?;
    wait(ui, "first page", || ui.spread.get().number == 1).await?;
    let first = ui.spread.get();
    eprintln!("Book pages {first:?} {second:?}");
    if first.end != second.start || first.start != 0 || second.end <= second.start {
        return Err("书页没有连续排版".into());
    }
    inspect("book").await?;
    ui.change_dark(true);
    inspect("book-night").await?;
    ui.change_dark(false);
    press_key("\u{f703}", 124, false).await?;
    wait(ui, "page key", || ui.spread.get().start == second.start).await?;
    resize(780., 600.).await?;
    wait(ui, "one column, same anchor", || {
        ui.spread.get().columns == 1 && ui.spread.get().contains(second.start)
    })
    .await?;
    inspect("book-narrow").await?;
    resize(1000., 598.).await?;
    wait(ui, "wide retains anchor", || ui.spread.get() == second).await?;
    press_key("\u{1b}", 53, false).await?;
    wait(ui, "exit quiet", || !ui.quiet.get()).await?;
    click("reading-bookmark").await?;
    wait(ui, "spread bookmark", || {
        ui.reading().marks.iter().any(|m| m.bookmark)
    })
    .await?;
    ui.message("");
    click("reading-style").await?;
    inspect("book-style").await?;
    click("columns-1").await?;
    wait(ui, "explicit single", || {
        ui.read_columns.get() == 1 && ui.spread.get().columns == 1
    })
    .await?;
    click("columns-0").await?;
    ui.sheet.set(crate::ui::Sheet::None);
    wait(ui, "return to auto", || ui.spread.get().columns == 2).await?;
    click("write").await?;
    wait(ui, "restore writing sidebars", || {
        ui.left.get()
            && ui.mode.get() == Mode::Write
            && ui.edit().is_some_and(|a| a.value() == CHAPTER)
    })
    .await?;
    click("read").await?;
    wait(ui, "reopen at same paragraph", || {
        ui.spread.get().contains(second.start) && ui.spread.get().length > 0
    })
    .await?;
    ui.reveal_text(u32::MAX);
    wait(ui, "last page", || {
        ui.spread.get().end == ui.spread.get().length && ui.spread.get().start > 0
    })
    .await?;
    let last = ui.spread.get();
    ui.turn(true);
    timer(Duration::from_millis(100)).await;
    if ui.spread.get() != last {
        return Err("末页继续翻页".into());
    }
    let marks = ui.reading().marks;
    let bookmark = marks.iter().find(|m| m.bookmark).unwrap();
    ui.jump(bookmark);
    wait(ui, "return to bookmark", || {
        ui.spread.get().contains(bookmark.start)
    })
    .await?;
    ui.jump(&marks[0]);
    wait(ui, "return to underline", || {
        ui.spread.get().contains(marks[0].start)
    })
    .await?;
    let heading = CHAPTER
        .lines()
        .position(|s| s.starts_with("## 2.8"))
        .unwrap();
    ui.read_heading(heading);
    let position = crate::book::heading_position(CHAPTER, heading);
    wait(ui, "outline jump within reading mode", || {
        ui.spread.get().contains(position) && ui.mode.get() == Mode::Read
    })
    .await?;
    ui.read_size.set(25.);
    wait(ui, "larger text retains the chapter", || {
        ui.spread.get().contains(position) && ui.spread.get().number > 3
    })
    .await?;
    ui.read_size.set(20.);
    click("write").await?;
    ui.select(&id, Some("README.md"));
    resize(1280., 800.).await?;
    if fs::read_to_string(root().join("城市与街道.md")).map_err(|e| e.to_string())? != CHAPTER
    {
        return Err("阅读改变了磁盘文稿".into());
    }
    Ok(())
}

async fn shelf_steps(ui: Ui) -> Result<(), String> {
    use crate::{shelf, workspace::Mode};
    let s = ui.shelves;
    let reader = s.reader();
    let count = || ui.data.with(|m| m.prefs.books.len());
    let current = || s.current.get().map(|b| b.title);
    click("mode-menu").await?;
    inspect("mode-menu").await?;
    click("mode-reading").await?;
    wait(ui, "empty shelf without a project", || {
        s.active.get() && ui.file.get().is_none() && count() == 0
    })
    .await?;
    inspect("shelf-empty").await?;
    click("store-tab").await?;
    inspect("store").await?;
    resize(780., 590.).await?;
    inspect("store-small").await?;
    resize(1280., 800.).await?;
    ui.change_dark(true);
    inspect("store-night").await?;
    ui.change_dark(false);
    fill("book-search", "陶渊明").await?;
    inspect("search-author").await?;
    click("book-card-桃花源记").await?;
    inspect("store-detail").await?;
    click("detail-read").await?;
    wait(ui, "preview without collecting", || {
        current().as_deref() == Some("桃花源记") && reader.spread.get().number == 1 && count() == 0
    })
    .await?;
    inspect("preview").await?;
    click("reader-add").await?;
    wait(ui, "collect from reader", || count() == 1).await?;
    click("book-back").await?;
    wait(ui, "return directly to search results", || {
        current().is_none()
    })
    .await?;
    inspect("back-to-store").await?;
    click("shelf-tab").await?;
    let files = dir().join("单独导入");
    fs::create_dir_all(&files).map_err(|e| e.to_string())?;
    let mut paths = vec![];
    for (name, content) in [
        ("岛上.epub", shelf::sample_epub()),
        ("晴天.txt", "午后的阳光。".as_bytes().to_vec()),
        (
            "街道笔记.md",
            include_bytes!("../examples/chapter.md").to_vec(),
        ),
        (
            "画册.pdf",
            include_bytes!("../examples/reading.pdf").to_vec(),
        ),
        ("重复.txt", "午后的阳光。".as_bytes().to_vec()),
        ("坏书.epub", b"invalid".to_vec()),
    ] {
        let path = files.join(name);
        fs::write(&path, content).map_err(|e| e.to_string())?;
        paths.push(path)
    }
    s.import_paths(paths);
    wait(ui, "batch import and deduplication", || count() == 5).await?;
    ui.message("");
    inspect("mixed-import").await?;
    click("shelf-tab").await?;
    inspect("shelf").await?;
    let saved: model::Preferences = model::read(&dir().join("native.json"));
    if saved.books.len() != 5 || !ui.data.with(|m| m.libraries.is_empty()) {
        return Err("书架数据或项目隔离异常".into());
    }
    fs::remove_file(files.join("晴天.txt")).map_err(|e| e.to_string())?;
    click("book-card-晴天").await?;
    wait(ui, "read independent copy", || {
        reader.with_text(|s| s == "午后的阳光。") && reader.spread.get().number == 1
    })
    .await?;
    click("book-back").await?;
    click("book-card-岛上的两天").await?;
    wait(ui, "read EPUB", || {
        reader.with_text(|s| s.contains("回到岸上")) && reader.spread.get().number == 1
    })
    .await?;
    inspect("epub").await?;
    click("book-back").await?;
    click("book-card-画册").await?;
    wait(ui, "shelf PDFKit", || reader.page.get() == (1, 2)).await?;
    reader.pdf.command("next", serde_json::Value::Null);
    wait(ui, "shelf PDF next", || reader.page.get().0 == 2).await?;
    inspect("shelf-pdf").await?;
    click("book-back").await?;
    click("book-card-街道笔记").await?;
    wait(ui, "shelf Markdown", || reader.spread.get().number == 1).await?;
    click("page-next").await?;
    wait(ui, "shelf page turn", || reader.spread.get().number == 2).await?;
    let position = reader.reading().anchor;
    let progress = reader.reading().progress;
    click("reading-bookmark").await?;
    wait(ui, "independent reading notes", || {
        reader.reading().marks.len() == 1
    })
    .await?;
    ui.message("");
    click("book-back").await?;
    click("book-card-街道笔记").await?;
    wait(ui, "shelf restore", || {
        reader.spread.get().number == 2
            && reader.reading().anchor == position
            && reader.reading().marks.len() == 1
    })
    .await?;
    click("book-toc").await?;
    inspect("toc").await?;
    click("book-toc").await?;
    click("book-agent").await?;
    wait(ui, "isolated book question", || {
        reader.panel.get() == crate::workspace::Panel::Chat
            && reader
                .chat_key()
                .is_some_and(|key| key.1 && !reader.thread(key, |c| c.options.permission.direct()))
    })
    .await?;
    inspect("book-chat").await?;
    if reader.reading().anchor != position || reader.reading().progress != progress {
        return Err("打开问答后书架进度发生变化".into());
    }
    click("mode-menu").await?;
    click("mode-creative").await?;
    wait(ui, "creator from reading", || !s.active.get()).await?;
    ui.open(Some(root()));
    wait(ui, "open editable project", || {
        ui.edit().is_some_and(|a| a.value() == INLINE)
    })
    .await?;
    ui.message("");
    ui.with_editor(|api| api.insert("草稿".into()));
    wait(ui, "unsaved before switch", || {
        ui.edit().is_some_and(|a| a.value().starts_with("草稿"))
    })
    .await?;
    click("more-document").await?;
    click("collect-draft").await?;
    wait(ui, "add unsaved snapshot", || count() == 6).await?;
    ui.message("");
    click("mode-menu").await?;
    inspect("creative-mode-menu").await?;
    click("mode-reading").await?;
    click("shelf-tab").await?;
    inspect("shelf-read").await?;
    let long = files.join("从城市到海岸：街道、桥梁与人行尺度的观察手记.md");
    fs::write(&long, include_str!("../examples/letter.md")).map_err(|e| e.to_string())?;
    s.import_paths(vec![long]);
    wait(ui, "one full row", || count() == 7).await?;
    ui.message("");
    inspect("shelf-seven").await?;
    click("store-tab").await?;
    for title in [
        "book-card-山水唐诗八首",
        "book-card-城市与街道",
        "book-card-小石潭记",
    ] {
        click(title).await?;
        click("detail-add").await?;
        click("close-detail").await?;
    }
    click("shelf-tab").await?;
    wait(ui, "two rows on shelf", || count() == 10).await?;
    ui.message("");
    inspect("shelf-ten").await?;
    resize(1000., 570.).await?;
    inspect("shelf-compact").await?;
    resize(780., 590.).await?;
    inspect("shelf-narrow").await?;
    resize(1280., 800.).await?;
    ui.change_dark(true);
    inspect("shelf-dark").await?;
    ui.change_dark(false);
    click("book-card-README").await?;
    wait(ui, "read manuscript snapshot", || {
        reader.with_text(|s| s.starts_with("草稿"))
    })
    .await?;
    click("mode-menu").await?;
    click("mode-creative").await?;
    wait(ui, "editor kept alive", || {
        !s.active.get()
            && ui.mode.get() == Mode::Write
            && ui
                .edit()
                .is_some_and(|a| a.value().starts_with("草稿") && a.can_undo())
    })
    .await?;
    ui.command(EditorCommand::Undo);
    wait(ui, "undo after mode switch", || {
        ui.edit().is_some_and(|a| a.value() == INLINE)
    })
    .await?;
    if !ui.reading().marks.is_empty() {
        return Err("笔记串到了创意文稿".into());
    }
    ui.close(false);
    wait(ui, "done", || ui.file.get().is_none()).await?;
    Ok(())
}

async fn steps(ui: Ui) -> Result<(), String> {
    inspect("welcome").await?;
    if std::env::var_os("PAPER_ISLE_SHELF_ONLY").is_some() {
        return shelf_steps(ui).await;
    }
    if std::env::var_os("PAPER_ISLE_REFERENCES_ONLY").is_some() {
        return article_references(ui).await;
    }
    ui.open(Some(root()));
    if std::env::var_os("PAPER_ISLE_BOOK_ONLY").is_some() {
        wait(ui, "editor", || ui.edit().is_some()).await?;
        return book_pages(ui).await;
    }
    inline_code(ui).await?;
    ui.with_editor(|api| api.set_value(include_str!("../examples/sample.md").into()));
    wait(ui, "NSH editor", || {
        ui.edit().is_some_and(|e| e.value().contains("桌面测试"))
    })
    .await?;
    if !ui.save() {
        return Err(ui.status.get());
    }
    ui.with_editor(|api| {
        api.set_selections(vec![EditorSelection::caret(EditorPosition::new(0, 0))])
    });
    let id = ui.data.with(|m| m.library().unwrap().id.clone());
    ui.message("");
    inspect("editing").await?;
    ui.message("");
    crate::ui::search(ui);
    inspect("search").await?;
    ui.sheet.set(crate::ui::Sheet::None);
    ui.create(false, String::new());
    inspect("create").await?;
    ui.sheet.set(crate::ui::Sheet::None);
    ui.change_dark(true);
    inspect("dark").await?;
    ui.change_dark(false);
    ui.open_preferences(0);
    inspect("settings").await?;
    settings_screens(ui).await?;
    let starter = ui.edit().unwrap().value();
    ui.with_editor(|a| a.set_value(include_str!("../examples/letter.md").into()));
    wait(ui, "alternate text", || {
        ui.edit().is_some_and(|a| a.value().starts_with("# 初春"))
    })
    .await?;
    if !ui.save() {
        return Err("不能保存示例".into());
    }
    ui.message("");
    ui.with_editor(|api| {
        api.set_selections(vec![EditorSelection::caret(EditorPosition::new(0, 0))])
    });
    ui.ask_agent();
    let chat = ui.chat_key().unwrap();
    ui.thread(chat, |c| c.provider = crate::agent::Provider::Codex);
    ui.chat.update(|n| *n += 1);
    inspect("agent-letter").await?;
    ui.thread(chat, |c| c.provider = crate::agent::Provider::Claude);
    ui.toggle_read();
    inspect("reading-letter").await?;
    ui.toggle_read();
    ui.with_editor(|a| a.set_value(starter.clone()));
    wait(ui, "editor restored", || {
        ui.edit().is_some_and(|a| a.value() == starter)
    })
    .await?;
    if !ui.save() {
        return Err("不能还原示例".into());
    }
    ui.message("");
    ui.with_editor(|api| {
        api.set_selections(vec![EditorSelection::caret(EditorPosition::new(8, 3))]);
        api.insert("写入成功".into());
    });
    wait(ui, "draft", || ui.data.with(|m| m.doc().unwrap().dirty())).await?;
    ui.toggle_split();
    wait(ui, "live Markdown", || ui.reader.node().is_some()).await?;
    inspect("split").await?;
    ui.toggle_read();
    wait(ui, "reading", || {
        ui.book.node().is_some() && ui.spread.get().number == 1
    })
    .await?;
    inspect("book-image").await?;
    ui.selected.replace(("原生编辑".into(), 6));
    ui.mark(false, false);
    wait(ui, "annotation", || ui.reading().marks.len() == 1).await?;
    ui.toggle_read();
    wait(ui, "undo retained", || {
        ui.edit().is_some_and(|e| e.can_undo())
    })
    .await?;
    ui.command(EditorCommand::Undo);
    wait(ui, "undo", || !ui.data.with(|m| m.doc().unwrap().dirty())).await?;
    ui.command(EditorCommand::Redo);
    wait(ui, "redo", || ui.data.with(|m| m.doc().unwrap().dirty())).await?;
    ui.insert_image(
        "image.png".into(),
        include_bytes!("../icons/32x32.png").to_vec(),
    );
    wait(ui, "image insert", || {
        ui.data
            .with(|m| m.doc().unwrap().text.contains("assets/images/"))
    })
    .await?;
    if !ui.save() {
        return Err(ui.status.get());
    }
    let raw = fs::read_to_string(root().join("README.md")).unwrap();
    if !raw.starts_with("\u{feff}# 桌面测试\r\n")
        || !raw.contains("写入成功")
        || !raw.contains("assets/images/")
        || !root()
            .join("assets/images")
            .read_dir()
            .is_ok_and(|mut files| files.next().is_some())
    {
        return Err(format!("保存失败：{raw:?}"));
    }
    fs::create_dir(root().join("外部")).unwrap();
    fs::write(root().join("外部/新增.md"), "新内容").unwrap();
    let exists = |path: &str| {
        ui.data
            .with(|m| m.library().unwrap().docs.contains_key(path))
    };
    wait(ui, "file watcher", || exists("外部/新增.md")).await?;
    ui.select(&id, Some("外部/新增.md"));
    wait(ui, "new document", || {
        ui.edit().is_some_and(|e| e.value() == "新内容")
    })
    .await?;
    ui.with_editor(|api| api.insert("保留".into()));
    wait(ui, "unsaved external file", || {
        ui.data.with(|m| m.doc().unwrap().dirty())
    })
    .await?;
    fs::rename(root().join("外部"), root().join("归档")).unwrap();
    wait(ui, "rename keeps draft", || {
        ui.data
            .with(|m| m.path() == "归档/新增.md" && m.doc().unwrap().text.contains("保留"))
    })
    .await?;
    fs::write(root().join("归档/新增.md"), "外部更新").unwrap();
    wait(ui, "external conflict", || {
        ui.data.with(|m| m.doc().unwrap().conflict.is_some())
    })
    .await?;
    if ui.save() || fs::read_to_string(root().join("归档/新增.md")).unwrap() != "外部更新" {
        return Err("冲突保护失败".into());
    }
    ui.data.with(|m| {
        m.library_mut()
            .unwrap()
            .docs
            .get_mut("归档/新增.md")
            .unwrap()
            .reload()
    });
    ui.select(&id, Some("README.md"));
    timer(Duration::from_millis(220)).await;
    press_key("j", 38, true).await?;
    wait(ui, "assistant shortcut", || {
        ui.panel.get() == crate::workspace::Panel::Chat && ui.prompt.node().is_some()
    })
    .await?;
    let key = ui.chat_key().unwrap();
    timer(Duration::from_millis(200)).await;
    press_key("a", 0, false).await?;
    press_key("b", 11, false).await?;
    inspect("prompt").await?;
    wait(ui, "native assistant input", || {
        ui.thread(key, |c| c.draft == "ab")
    })
    .await?;
    let ask = || {
        ui.thread(key, |c| c.draft = "测试".into());
        ui.send(key)
    };
    press_key("\r", 36, false).await?;
    wait(ui, "offline CLI", || {
        ui.thread(key, |c| c.job.is_none() && !c.response().is_empty())
    })
    .await?;
    if !ui.thread(key, |c| c.response().contains("首段已完成")) {
        return Err(ui.thread(key, |c| c.response().into()));
    }
    inspect("agent").await?;
    ask();
    wait(ui, "resume stream", || {
        ui.thread(key, |c| c.response().contains("继续回复中"))
    })
    .await?;
    ui.stop(key);
    wait(ui, "interrupt", || ui.thread(key, |c| c.job.is_none())).await?;
    ui.permission(key, Permission::Supervised);
    ui.thread(key, |c| {
        c.options.model = Some("test-sonnet".into());
        c.options.effort = Some("high".into());
    });
    ask();
    wait(ui, "approval", || ui.thread(key, |c| c.approval.is_some())).await?;
    ui.approve(key, true);
    wait(ui, "CLI changes", || {
        exists("助手新建.md") && ui.data.with(|m| m.doc().unwrap().text.contains("助手写入"))
    })
    .await?;
    ui.toggle_read();
    ui.ask_agent();
    if ui.chat_key() == Some(key)
        || ui.thread(ui.chat_key().unwrap(), |c| c.options.permission.direct())
    {
        return Err("阅读权限串用".into());
    }
    ui.panel.set(crate::workspace::Panel::None);
    ui.select(&id, Some("阅读.PDF"));
    wait(ui, "PDFKit", || {
        ui.page.get() == (1, 2) && ui.page_text.get().contains("Reading Paper Isle")
    })
    .await?;
    inspect("pdf").await?;
    ui.pdf.command("next", serde_json::Value::Null);
    wait(ui, "PDF page", || ui.page.get() == (2, 2)).await?;
    ui.mark(true, false);
    wait(ui, "PDF bookmark", || ui.reading().marks.len() == 1).await?;
    ui.select(&id, Some("文档.txt"));
    wait(ui, "plain text", || {
        ui.book.node().is_some() && ui.edit().is_none()
    })
    .await?;
    ui.select(&id, Some("config.yaml"));
    wait(ui, "YAML", || {
        ui.edit().is_some_and(|a| a.value() == "paper: isle")
    })
    .await?;
    ui.select(&id, Some("book.xml"));
    wait(ui, "XML", || {
        ui.edit().is_some_and(|a| a.value() == "<book/>")
    })
    .await?;
    ui.close(false);
    wait(ui, "close", || ui.data.with(|m| m.libraries.is_empty())).await?;
    ui.open(Some(root()));
    wait(ui, "reopen", || {
        ui.edit().is_some_and(|a| a.value().contains("写入成功"))
    })
    .await?;
    if ui.reading().marks.is_empty() {
        return Err("未保留本机阅读笔记".into());
    }
    book_pages(ui).await?;
    eprintln!("Checking menu and native keyboard");
    timer(Duration::from_millis(260)).await;
    press_key("n", 45, true).await?;
    wait(ui, "new note sheet", || ui.search.node().is_some()).await?;
    inspect("create-keyboard").await?;
    ui.search.insert_text("按键测试");
    timer(Duration::from_millis(180)).await;
    press_key("\r", 36, false).await?;
    wait(ui, "create Markdown", || {
        ui.data.with(|m| m.path() == "按键测试.md") && ui.edit().is_some()
    })
    .await?;
    timer(Duration::from_millis(250)).await;
    for (key, code) in [("/", 44), ("g", 5), ("r", 15), ("i", 34), ("d", 2)] {
        press_key(key, code, false).await?
    }
    wait(ui, "instant custom alias", || {
        ui.edit()
            .is_some_and(|api| api.value().contains("| 标题一 | 标题二 |"))
    })
    .await?;
    ui.edit_shortcuts(|c| c.instant[0] = false);
    ui.with_editor(|api| api.set_value(String::new()));
    wait(ui, "clear alias sample", || {
        ui.edit().is_some_and(|api| api.value().is_empty())
    })
    .await?;
    for (key, code) in [("@", 19), ("d", 2), ("z", 6), ("f", 3), ("y", 16)] {
        press_key(key, code, false).await?
    }
    wait(ui,"custom AI candidate",||matches!(ui.sheet.get(),crate::ui::Sheet::Suggest(..,crate::shortcuts::Kind::Ai,ref q,_)if q=="dzfy")).await?;
    press_key("\r", 36, false).await?;
    let key = ui.chat_key().unwrap();
    wait(ui, "custom prompt stays unsent", || {
        ui.thread(key, |c| {
            c.draft == "请逐段翻译，保留原文。" && c.job.is_none()
        }) && ui.edit().is_some_and(|api| api.value().is_empty())
    })
    .await?;
    ui.panel.set(crate::workspace::Panel::None);
    timer(Duration::from_millis(150)).await;
    ui.with_editor(|api| api.focus());
    timer(Duration::from_millis(100)).await;
    press_key("/", 44, false).await?;
    inspect("commands").await?;
    press_key("2", 19, false).await?;
    timer(Duration::from_millis(150)).await;
    press_key("\r", 36, false).await?;
    timer(Duration::from_millis(150)).await;
    if !ui.edit().is_some_and(|api| api.value() == "## ") {
        return Err(format!("斜杠命令未生效 {:?}", ui.edit().map(|a| a.value())));
    }
    ui.with_editor(|api| api.set_value("## 天气\n- [ ] 路线".into()));
    wait(ui, "list fixture", || {
        ui.edit().is_some_and(|api| api.value().ends_with("路线"))
    })
    .await?;
    press_key("a", 0, true).await?;
    wait(ui, "multi-line selection", || {
        ui.edit()
            .is_some_and(|api| api.selected_text().contains("路线"))
    })
    .await?;
    let cmd = ui
        .commands(crate::shortcuts::Kind::Markdown, "ol")
        .remove(0);
    crate::editor::apply_command(ui, &cmd, None);
    wait(ui, "replace markers in existing lines", || {
        ui.edit()
            .is_some_and(|api| api.value() == "1. 天气\n2. 路线")
    })
    .await?;
    ui.with_editor(|api| {
        api.set_value(
            "## 代码示例\n\n```rust\nfn main() {\n    let name = \"纸屿\";\n}\n```\n".into(),
        )
    });
    inspect("code").await?;
    ui.with_editor(|api| api.set_value("| 章节 | 进度 |\n| --- | --- |\n| 习作 | 80% |".into()));
    wait(ui, "native table", || {
        ui.edit().is_some_and(|e| e.value().contains("习作"))
    })
    .await?;
    inspect("table").await?;
    // SAFETY: click only the test application's own tagged NSH control.
    let clicked = run_on_main_thread(|| unsafe { paper_click(&NSString::from_str("table-0-2-1")) })
        .await
        .map_err(|e| e.to_string())?;
    if !clicked {
        return Err("未找到单元格".into());
    }
    timer(Duration::from_millis(180)).await;
    press_key("a", 0, true).await?;
    timer(Duration::from_millis(100)).await;
    press_key("x", 7, false).await?;
    inspect("cell-edit").await?;
    press_key("\r", 36, false).await?;
    wait(ui, "table cell edit", || {
        ui.edit()
            .is_some_and(|e| e.value().contains("| 习作 | x |"))
    })
    .await?;
    ui.command(EditorCommand::Undo);
    wait(ui, "undo table cell", || {
        ui.edit()
            .is_some_and(|e| e.value().contains("| 习作 | 80% |"))
    })
    .await?;
    ui.set_font(true);
    wait(ui, "WenKai", || ui.font.get() != "PingFang SC").await?;
    ui.set_font(false);
    timer(Duration::from_millis(150)).await;
    press_key("a", 0, true).await?;
    wait(ui, "select all after table undo", || {
        ui.edit().is_some_and(|a| a.selected_text() == a.value())
    })
    .await?;
    press_key("a", 0, false).await?;
    wait(ui, "typed character", || {
        ui.edit().is_some_and(|e| e.value() == "a")
    })
    .await?;
    press_key("s", 1, true).await?;
    wait(ui, "save shortcut", || {
        fs::read_to_string(root().join("按键测试.md")).is_ok_and(|v| v == "a")
    })
    .await?;
    press_key("b", 11, false).await?;
    wait(ui, "unsaved key", || {
        ui.data.with(|m| m.doc().unwrap().dirty())
    })
    .await?;
    press_key("q", 12, true).await?;
    dialog("", "继续编辑").await?;
    wait(ui, "cancel close protects draft", || {
        !ui.closing.get() && ui.edit().is_some_and(|e| e.value() == "ab")
    })
    .await?;
    ui.close(false);
    dialog("", "全部保存").await?;
    wait(ui, "save all on close", || {
        ui.data.with(|m| m.libraries.is_empty())
            && fs::read_to_string(root().join("按键测试.md")).is_ok_and(|v| v == "ab")
    })
    .await?;
    Ok(())
}

async fn article_references(ui: Ui) -> Result<(), String> {
    use crate::{ui::Sheet, workspace::Panel};
    const BODY: &str = "# 写作方法\n\n整理素材时，先读一遍[卡片笔记](笔记/2026-03.md)。\n\n用[这套方法](笔记/2026-03.md#拆分)把长段落拆成独立观点。\n\n调整结构时，再看[卡片笔记 › 串联](笔记/2026-03.md#串联)。\n\n另见[早期草稿](旧文.md)和[过期标题](笔记/2026-03.md#旧标题)。\n\n";
    const NOTE: &str = "笔记/2026-03.md";
    fs::create_dir(root().join("笔记")).unwrap();
    fs::write(root().join("README.md"), BODY).unwrap();
    fs::write(
        root().join(NOTE),
        "# 卡片笔记\n\n## 拆分\n\n一次只写一个想法。\n\n## 串联\n\n用自己的话把几张卡片连起来。",
    )
    .unwrap();
    fs::write(
        root().join("目录.md"),
        "# 写作目录\n\n学习[写作方法](README.md)，也要反复练习。",
    )
    .unwrap();
    ui.open(Some(root()));
    wait(ui, "reference source", || {
        ui.edit().is_some_and(|a| a.value() == BODY)
    })
    .await?;
    let id = ui.data.with(|m| m.library().unwrap().id.clone());
    ui.panel.set(Panel::None);
    ui.message("");
    inspect("refs-editor").await?;
    click("refs-out").await?;
    click("refs-count-0").await?;
    inspect("refs-expanded").await?;
    ui.change_dark(true);
    inspect("refs-editor-dark").await?;
    ui.change_dark(false);
    ui.source.set(true);
    inspect("refs-source").await?;
    ui.source.set(false);
    ui.toggle_split();
    inspect("refs-preview").await?;
    ui.change_dark(true);
    inspect("refs-preview-dark").await?;
    ui.change_dark(false);
    ui.toggle_split();
    ui.toggle_read();
    wait(ui, "article book", || ui.spread.get().number == 1).await?;
    inspect("refs-book").await?;
    ui.change_dark(true);
    inspect("refs-book-dark").await?;
    ui.change_dark(false);
    ui.toggle_read();
    ui.select(&id, Some(NOTE));
    wait(ui, "article target", || ui.data.with(|m| m.path() == NOTE)).await?;
    click("refs-count-0").await?;
    inspect("refs-incoming").await?;
    click("refs-context-0-1").await?;
    wait(ui, "backlink to exact source", || {
        ui.edit()
            .is_some_and(|a| a.selected_text() == "[这套方法](笔记/2026-03.md#拆分)")
    })
    .await?;
    ui.with_editor(|a| a.set_selections(vec![EditorSelection::caret(EditorPosition::new(10, 0))]));
    press_key("[", 33, false).await?;
    press_key("[", 33, false).await?;
    wait(ui, "open reference picker", || {
        matches!(ui.sheet.get(), Sheet::Articles(_))
    })
    .await?;
    inspect("refs-picker").await?;
    fill("article-query", "卡片").await?;
    press_key("\u{f703}", 124, false).await?;
    inspect("refs-headings").await?;
    press_key("\u{f701}", 125, false).await?;
    timer(Duration::from_millis(80)).await;
    press_key("\r", 36, false).await?;
    wait(ui, "choose heading", || {
        ui.edit().is_some_and(|a| {
            a.value()
                .ends_with("[卡片笔记 › 串联](笔记/2026-03.md#串联)")
        })
    })
    .await?;
    ui.command(EditorCommand::Undo);
    wait(ui, "undo inserted link", || {
        ui.edit().is_some_and(|a| a.value().ends_with("[["))
    })
    .await?;
    ui.with_editor(|a| a.set_value(BODY.to_owned()));
    wait(ui, "restore source", || {
        ui.edit().is_some_and(|a| a.value() == BODY)
    })
    .await?;
    ui.with_editor(|a| {
        a.set_selections(vec![EditorSelection::new(
            EditorPosition::new(2, 0),
            EditorPosition::new(2, 4),
        )])
    });
    wait(ui, "right click selected text", || {
        ui.edit().is_some_and(|e| e.selected_text() == "整理素材")
    })
    .await?;
    ui.sheet.set(Sheet::Editor(310, 80));
    click("article-menu").await?;
    fill("article-query", "费曼学习法").await?;
    inspect("refs-create").await?;
    click("article-choice-0").await?;
    inspect("refs-after-create").await?;
    wait(ui, "create and cite without leaving the draft", || {
        ui.edit()
            .is_some_and(|a| a.value().contains("[整理素材](费曼学习法.md)"))
            && root().join("费曼学习法.md").exists()
    })
    .await?;
    ui.follow("旧文.md".into());
    wait(ui, "repair picker", || {
        matches!(ui.sheet.get(), Sheet::Articles(_))
    })
    .await?;
    inspect("refs-repair").await?;
    fill("article-query", "费曼").await?;
    click("article-choice-0").await?;
    wait(ui, "repair preserves text", || {
        ui.edit()
            .is_some_and(|a| a.value().contains("[早期草稿](费曼学习法.md)"))
    })
    .await?;
    if fs::read_to_string(root().join("README.md")).unwrap() != BODY {
        return Err("文章引用不应自动保存来源文稿".into());
    }
    ui.with_editor(|a| a.set_selections(vec![EditorSelection::caret(EditorPosition::new(10, 0))]));
    press_key("/", 44, false).await?;
    press_key("a", 0, false).await?;
    press_key("r", 15, false).await?;
    press_key("t", 17, false).await?;
    wait(
        ui,
        "slash command",
        || matches!(ui.sheet.get(),Sheet::Suggest(_,_,_,ref q,_) if q=="art"),
    )
    .await?;
    press_key("\r", 36, false).await?;
    wait(ui, "slash reference picker", || {
        matches!(ui.sheet.get(), Sheet::Articles(_))
    })
    .await?;
    fill("article-query", "卡片").await?;
    press_key("\r", 36, false).await?;
    wait(ui, "slash inserts article", || {
        ui.edit()
            .is_some_and(|a| a.value().ends_with("[卡片笔记](笔记/2026-03.md)"))
    })
    .await?;
    ui.follow("笔记/2026-03.md#旧标题".into());
    wait(ui, "broken section", || {
        matches!(ui.sheet.get(), Sheet::Articles(_))
    })
    .await?;
    fill("article-query", "卡片#串联").await?;
    click("article-choice-0").await?;
    wait(ui, "new heading keeps label", || {
        ui.edit()
            .is_some_and(|a| a.value().contains("[过期标题](笔记/2026-03.md#串联)"))
    })
    .await?;
    if !ui.save() {
        return Err(ui.status.get());
    }
    ui.rename(id.clone(), NOTE.into(), false);
    dialog("取消移动.md", "确定").await?;
    dialog("", "取消").await?;
    if !root().join(NOTE).exists() || root().join("取消移动.md").exists() {
        return Err("取消确认后文稿仍被移动".into());
    }
    ui.rename(id.clone(), NOTE.into(), false);
    dialog("卡片.md", "确定").await?;
    dialog("", "移动并更新").await?;
    wait(ui, "confirmed path repair", || {
        ui.edit()
            .is_some_and(|a| a.value().contains("[这套方法](卡片.md#拆分)"))
            && root().join("卡片.md").exists()
    })
    .await?;
    ui.follow("卡片.md#串联".into());
    wait(ui, "renamed section location", || {
        ui.data.with(|m| m.path() == "卡片.md") && ui.cursor.get().0 == 7
    })
    .await?;
    let long = format!(
        "# 卡片笔记\n\n{}末尾引用[写作方法](README.md)。",
        "把同一主题的卡片放在一起，挑出可以串联的想法。\n\n".repeat(63)
    );
    ui.with_editor(|a| a.set_value(long.clone()));
    wait(ui, "long draft", || {
        ui.edit().is_some_and(|a| a.value() == long)
    })
    .await?;
    ui.with_editor(|a| a.go_to_line(128));
    timer(Duration::from_millis(120)).await;
    // SAFETY: only scroll the isolated fixture's active draft.
    if !run_on_main_thread(|| unsafe { paper_editor_end() })
        .await
        .map_err(|e| e.to_string())?
    {
        return Err("长文滚到底部后没有显示引用区域".into());
    }
    inspect("refs-long-editor").await?;
    ui.toggle_read();
    wait(ui, "long book opens", || ui.spread.get().length > 1000).await?;
    ui.reveal_text(ui.spread.get().length);
    wait(ui, "last spread", || {
        let s = ui.spread.get();
        s.end == s.length && s.number > 1
    })
    .await?;
    inspect("refs-long-last").await?;
    click("refs-out").await?;
    click("refs-count-0").await?;
    inspect("refs-last-expanded").await?;
    click("refs-title-0").await?;
    wait(ui, "jump on last spread", || {
        ui.data.with(|m| m.path() == "README.md") && ui.spread.get().number > 0
    })
    .await?;
    ui.toggle_read();
    ui.with_editor(|a| a.set_value("[第一处](失效.md) 和 [第二处](失效.md)".into()));
    wait(ui, "repeat broken link", || {
        ui.edit().is_some_and(|a| a.value().starts_with("[第一处]"))
    })
    .await?;
    ui.toggle_read();
    wait(ui, "reading with repeated broken links", || {
        ui.spread.get().number == 1
    })
    .await?;
    // SAFETY: invoke the fixture's own text delegate using the second link's attribute.
    if !run_on_main_thread(|| unsafe { paper_click_book_link(&NSString::from_str("第二处")) })
        .await
        .map_err(|e| e.to_string())?
    {
        return Err("分页试读未呈现第二条链接".into());
    }
    fill("article-query", "费曼").await?;
    click("article-choice-0").await?;
    wait(ui, "repair second occurrence from reader", || {
        ui.edit()
            .is_some_and(|a| a.value() == "[第一处](失效.md) 和 [第二处](费曼学习法.md)")
    })
    .await?;
    Ok(())
}
