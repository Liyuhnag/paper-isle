use crate::{
    agent,
    assistant::Chat,
    files::{self, Edit, Projects, Result},
    model::{self, Document, Library, Preferences},
    runtime, ui,
};
use nsh_base::{AlertDialogInput, Editor, TextView, alert_dialog};
use nsh_core::{desktop::QuitRequestOptions, element::desktop, prelude::*};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::Arc,
    time::Duration,
};
use tokio::sync::mpsc;
use uuid::Uuid;

#[derive(Default)]
pub struct Services {
    pub projects: Projects,
    pub agents: agent::Agents,
    pub phone: crate::phone::Bridge,
}

pub struct Model {
    pub services: Arc<Services>,
    pub libraries: Vec<Library>,
    pub index: usize,
    pub recent: Vec<PathBuf>,
    pub prefs: Preferences,
    pub chats: HashMap<(Uuid, bool), Chat>,
    pub changes: mpsc::UnboundedSender<String>,
    pub uploads: HashSet<Uuid>,
}

impl Model {
    pub fn library(&self) -> Option<&Library> {
        self.libraries.get(self.index)
    }
    pub fn library_mut(&mut self) -> Option<&mut Library> {
        self.libraries.get_mut(self.index)
    }
    pub fn doc(&self) -> Option<&Document> {
        let l = self.library()?;
        l.docs.get(&l.active)
    }
    pub fn path(&self) -> &str {
        self.library().map_or("", |l| &l.active)
    }
    pub fn key(&self) -> String {
        self.library().map_or(String::new(), |l| {
            files::digest(l.root.join(&l.active).as_os_str().as_encoded_bytes())
        })
    }
    pub fn save_prefs(&self) -> Result<()> {
        model::persist(&crate::app_dir().join("native.json"), &self.prefs)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    None,
    Chat,
    Notes,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Write,
    Split,
    Read,
}

#[derive(Clone, Copy)]
pub struct Ui {
    pub shelves: crate::shelf::Shelves,
    pub in_book: bool,
    pub data: Stored<Model>,
    pub owner: Owner,
    // Independent invalidation keeps editing, undo and IME composition alive
    // when the tree, status line, or a streaming response changes.
    pub file: Signal<Option<(Uuid, u64)>>,
    pub tree: Signal<u64>,
    pub body: Signal<u64>,
    pub chat: Signal<u64>,
    pub notes: Signal<u64>,
    pub panel: Signal<Panel>,
    pub left: Signal<bool>,
    pub mode: Signal<Mode>,
    pub status: Signal<String>,
    pub query: Signal<String>,
    pub find: Signal<String>,
    pub finding: Signal<bool>,
    pub size: Signal<f32>,
    pub theme: Signal<usize>,
    pub night: Signal<bool>,
    pub outline: Signal<bool>,
    pub source: Signal<bool>,
    pub cursor: Signal<(u32, u32)>,
    pub focus: Signal<bool>,
    pub sheet: Signal<ui::Sheet>,
    pub center_width: Signal<f32>,
    pub chat_width: Signal<f32>,
    pub layout: Signal<crate::preferences::Layout>,
    pub pending_layout: Signal<crate::preferences::Layout>,
    pub settings: Signal<bool>,
    pub compare: Signal<bool>,
    pub preferences: Signal<usize>,
    pub custom: Signal<serde_json::Value>,
    pub prefs_version: Signal<u64>,
    pub agent_version: Signal<u64>,
    pub book: ElementRef,
    pub spread: Signal<crate::book::Spread>,
    pub read_columns: Signal<usize>,
    pub quiet: Signal<bool>,
    pub writing: Stored<Option<crate::reader::WritingState>>,
    pub selection_rect: Signal<Option<(f32, f32, f32)>>,
    pub read_size: Signal<f32>,
    pub read_width: Signal<f32>,
    pub read_leading: Signal<f32>,
    pub read_theme: Signal<usize>,
    pub generation: Stored<u64>,
    pub editor: ComponentRef<Editor>,
    pub prose: ElementRef,
    pub prose_state: Stored<(String, bool)>,
    pub edit_owner: Stored<Owner>,
    pub reader: ComponentRef<TextView>,
    pub pdf: ElementRef,
    pub page: Signal<(usize, usize)>,
    pub page_text: Stored<String>,
    pub selected: Stored<(String, u32)>,
    pub search: ElementRef,
    pub prompt: ElementRef,
    pub conversation: ElementRef,
    pub closing: Signal<bool>,
    pub save_generation: Stored<u64>,
    pub font: Signal<String>,
    pub wenkai_family: Stored<Option<String>>,
    pub imported_family: Stored<Option<String>>,
}

#[component]
pub fn Workspace() -> impl IntoElement {
    let dir = crate::app_dir();
    let (tx, mut rx) = mpsc::unbounded_channel();
    let mut prefs: Preferences = model::read(&dir.join("native.json"));
    prefs.migrate();
    let ui = Ui {
        shelves: crate::shelf::Shelves::new(),
        in_book: false,
        custom: signal(prefs.custom.clone()),
        prefs_version: signal(0),
        agent_version: signal(0),
        selection_rect: signal(None),
        read_size: signal(prefs.read_size),
        read_width: signal(prefs.read_width),
        read_leading: signal(prefs.read_leading),
        read_theme: signal(prefs.read_theme),
        size: signal(prefs.size.clamp(12., 32.)),
        theme: signal(prefs.theme.min(3)),
        night: signal(prefs.dark),
        outline: signal(false),
        source: signal(false),
        cursor: signal((1, 1)),
        focus: signal(false),
        sheet: signal(ui::Sheet::None),
        layout: signal(crate::preferences::Layout::Desk),
        pending_layout: signal(crate::preferences::Layout::Desk),
        settings: signal(false),
        compare: signal(false),
        preferences: signal(0),
        center_width: signal(1042.),
        chat_width: signal(358.),
        book: element_ref(),
        spread: signal(Default::default()),
        read_columns: signal(prefs.read_columns.min(2)),
        quiet: signal(false),
        writing: stored(None),
        generation: stored(0),
        data: stored(Model {
            services: Arc::default(),
            libraries: vec![],
            index: 0,
            recent: model::read(&dir.join("recent.json")),
            prefs,
            chats: HashMap::new(),
            changes: tx,
            uploads: HashSet::new(),
        }),
        owner: Owner::current(),
        file: signal(None),
        tree: signal(0),
        body: signal(0),
        chat: signal(0),
        notes: signal(0),
        left: signal(true),
        panel: signal(Panel::None),
        mode: signal(Mode::Write),
        status: signal(String::new()),
        query: signal(String::new()),
        find: signal(String::new()),
        finding: signal(false),
        editor: component_ref(),
        prose: element_ref(),
        prose_state: stored((String::new(), false)),
        edit_owner: stored(Owner::current()),
        reader: component_ref(),
        pdf: element_ref(),
        page: signal((0, 0)),
        page_text: stored(String::new()),
        selected: stored((String::new(), 0)),
        search: element_ref(),
        prompt: element_ref(),
        conversation: element_ref(),
        closing: signal(false),
        save_generation: stored(0),
        font: signal("PingFang SC".into()),
        wenkai_family: stored(None),
        imported_family: stored(None),
    };
    spawn(async move {
        while let Some(id) = rx.recv().await {
            ui.refresh(id, false);
        }
    });
    desktop::set_quit_request_options(
        QuitRequestOptions::default()
            .system(true)
            .main_window_close(true),
    );
    desktop::on_quit_request(move || ui.close(true));
    desktop::current_window().on_close_press(move |_| ui.close(true));
    let services = ui.services();
    desktop::on_app_quit(move || {
        let _ = ui.data.try_with(|m| m.save_prefs());
        let services = services.clone();
        async move {
            services.phone.stop();
            services.agents.close(None)
        }
    });
    ui.shelves.bind_reader(ui);
    ui::menu(ui);
    ui.set_font(ui.data.with(|m| m.prefs.wenkai));
    #[cfg(feature = "smoke")]
    crate::smoke::start(ui);
    ui::layout(ui)
}

impl Ui {
    pub fn services(self) -> Arc<Services> {
        self.data.with(|m| m.services.clone())
    }
    pub fn task(self, f: impl Future<Output = Result<()>> + 'static) {
        self.owner.run(|| {
            spawn(async move {
                if let Err(error) = f.await {
                    self.message(error)
                }
            });
        });
    }
    pub fn message(self, msg: impl Into<String>) {
        let msg = msg.into();
        let timed = !msg.is_empty();
        self.status.set(msg);
        let id = self.generation.with(|n| {
            *n += 1;
            *n
        });
        if timed {
            self.owner.run(|| {
                set_timeout(Duration::from_millis(2200), move || {
                    if self.generation.get() == id {
                        self.status.set(String::new())
                    }
                });
            });
        }
    }
    pub fn persist(self) {
        if let Err(e) = self.data.with(|m| m.save_prefs()) {
            self.message(e)
        }
    }
    pub fn persist_later(self) {
        let n = self.save_generation.with(|v| {
            *v += 1;
            *v
        });
        self.owner.run(|| {
            set_timeout(Duration::from_millis(500), move || {
                if self.save_generation.get() == n {
                    self.persist()
                }
            });
        });
    }
    pub fn redraw(self) {
        self.tree.update(|v| *v += 1);
        let next = self.data.with(|m| m.doc().map(|d| (d.id, d.revision)));
        if next != self.file.get_untracked() {
            self.selected.replace((String::new(), 0));
            self.finding.set(false);
            self.find.set(String::new());
            self.page.set((0, 0));
            self.page_text.replace(String::new());
            let (read_only, markdown) = self.data.with(|m| {
                (
                    matches!(model::ext(m.path()).as_str(), "pdf" | "txt"),
                    model::markdown(m.path()),
                )
            });
            // Following a chapter link to another Markdown document keeps
            // the reading tools, while an editable source file exits the book.
            let keep_reading = markdown && self.writing.get().is_some();
            if !keep_reading {
                self.quiet.set(false);
                if let Some(state) = self.writing.replace(None) {
                    self.left.set(state.left);
                    self.outline.set(state.outline);
                }
            }
            self.mode.set(if read_only || keep_reading {
                Mode::Read
            } else {
                Mode::Write
            });
            self.prose_state.replace((String::new(), false));
            self.cursor.set((1, 1));
            self.selection_rect.set(None);
            self.spread.set(Default::default());
            self.sheet.set(ui::Sheet::None);
            self.file.set(next);
            self.body.update(|v| *v += 1);
            if next.is_none() || self.panel.get_untracked() == Panel::Notes {
                self.panel.set(Panel::None);
            }
        }
    }
    pub fn toggle(self, panel: Panel) {
        self.panel
            .update(|active| *active = if *active == panel { Panel::None } else { panel });
    }
    pub fn select(self, id: &str, path: Option<&str>) {
        self.data.with(|m| {
            if let Some(index) = m.libraries.iter().position(|l| l.id == id) {
                m.index = index;
                let l = &mut m.libraries[index];
                l.collapsed = false;
                if let Some(path) = path.filter(|p| l.docs.contains_key(*p)) {
                    l.select(path.to_owned())
                }
            }
        });
        self.message("");
        self.redraw();
    }
    pub fn history(self, back: bool) {
        self.data.with(|m| {
            let Some(l) = m.library_mut() else { return };
            let mut n = l.position;
            while let Some(next) = n
                .checked_add_signed(if back { -1 } else { 1 })
                .filter(|n| *n < l.trail.len())
            {
                n = next;
                if let Some((path, _)) = l.docs.iter().find(|(_, d)| d.id == l.trail[n]) {
                    l.position = n;
                    l.select(path.clone());
                    break;
                }
            }
        });
        self.redraw();
    }
    pub fn open(self, recent: Option<PathBuf>) {
        self.task(async move {
            let path = match recent {
                Some(p) => {
                    if p.canonicalize().map_err(files::error)? != p {
                        return Err("项目目录已变化，请重新选择".into());
                    }
                    p
                }
                None => {
                    let Some(p) = file_dialog()
                        .title("选择项目文件夹")
                        .button_label("打开项目")
                        .open_folder()
                        .await?
                    else {
                        return Ok(());
                    };
                    p.canonicalize().map_err(files::error)?
                }
            };
            if let Some(id) = self.data.with(|m| {
                m.libraries
                    .iter()
                    .find(|l| l.root == path)
                    .map(|l| l.id.clone())
            }) {
                self.select(&id, None);
                return Ok(());
            }
            self.message("正在读取项目…");
            let services = self.services();
            let tx = self.data.with(|m| m.changes.clone());
            let root = path.clone();
            let lib = runtime()
                .spawn_blocking(move || {
                    let snapshot = services.projects.open(root.clone(), tx)?;
                    let notice = summary(snapshot.skipped, snapshot.watching);
                    Ok::<_, String>((Library::new(root, snapshot), notice))
                })
                .await
                .map_err(|_| "读取失败")??;
            let saved = self.data.with(|m| {
                m.recent.retain(|p| p != &path);
                m.recent.insert(0, path);
                m.recent.truncate(10);
                m.index = m.libraries.len();
                m.libraries.push(lib.0);
                model::persist(&crate::app_dir().join("recent.json"), &m.recent)
            });
            self.left.set(true);
            self.query.set(String::new());
            self.redraw();
            if lib.1.is_empty() {
                self.message(
                    self.data
                        .with(|m| format!("已打开 {} 个文件", m.library().unwrap().docs.len())),
                );
            } else {
                self.message(lib.1);
            }
            saved
        })
    }
    pub fn refresh_current(self) {
        if let Some(id) = self.data.with(|m| m.library().map(|l| l.id.clone())) {
            self.refresh(id, true)
        }
    }
    pub fn refresh(self, id: String, manual: bool) {
        let Some((versions, writes)) = self.data.with(|m| {
            let lib = m.libraries.iter_mut().find(|l| l.id == id)?;
            if lib.scanning {
                lib.rescan = true;
                return None;
            }
            lib.scanning = true;
            Some((lib.versions(), lib.writes))
        }) else {
            return;
        };
        self.task(async move {
            let services = self.services();
            let key = id.clone();
            let result = runtime()
                .spawn_blocking(move || services.projects.refresh(key, versions))
                .await
                .map_err(|_| String::from("读取项目变化失败"))
                .and_then(|result| result);
            let mut again = false;
            let mut msg = String::new();
            let out = self.data.with(|m| {
                let Some(lib) = m.libraries.iter_mut().find(|l| l.id == id) else {
                    return Ok(());
                };
                lib.scanning = false;
                again = std::mem::take(&mut lib.rescan) || lib.writes != writes;
                let snapshot = result?;
                if lib.writes != writes {
                    return Ok(());
                }
                msg = summary(snapshot.skipped, snapshot.watching);
                for (from, to) in &snapshot.moved {
                    let key =
                        |p: &str| files::digest(lib.root.join(p).as_os_str().as_encoded_bytes());
                    if let Some(reading) = m.prefs.reading.remove(&key(from)) {
                        m.prefs.reading.insert(key(to), reading);
                    }
                }
                lib.merge(snapshot);
                Ok(())
            });
            self.redraw();
            if manual || !msg.is_empty() {
                self.message(if msg.is_empty() {
                    "已重新读取项目".into()
                } else {
                    msg
                })
            }
            if again {
                self.refresh(id, false);
            }
            out
        });
    }
    pub fn save(self) -> bool {
        let result = self.data.with(|m| {
            let services = m.services.clone();
            let lib = m.library_mut().ok_or("请先打开项目")?;
            lib.save(&services.projects, &lib.active.clone())
        });
        match result {
            Ok(()) => {
                self.redraw();
                self.message("已保存");
                true
            }
            Err(e) => {
                self.message(e);
                false
            }
        }
    }
    pub fn export(self, name: String, bytes: Vec<u8>) {
        self.task(async move {
            if let Some(path) = file_dialog().file_name(name).save_file().await? {
                files::atomic_write(&path, &bytes, true)?;
                self.message("已另存副本");
            }
            Ok(())
        })
    }
    pub fn save_as(self) {
        if let Some((name, bytes)) = self.data.with(|m| {
            let doc = m.doc()?;
            (!doc.version.starts_with("pdf-")).then(|| {
                (
                    model::filename(m.path()).to_string(),
                    doc.raw().into_bytes(),
                )
            })
        }) {
            self.export(name, bytes)
        }
    }
    pub fn create(self, folder: bool, dir: String) {
        if self.data.with(|m| m.library().is_none()) {
            self.open(None);
            return;
        }
        self.sheet.set(ui::Sheet::Create(folder, dir));
    }
    pub fn create_named(self, folder: bool, name: String) -> Result<()> {
        let id = self
            .data
            .with(|m| m.library().map(|l| l.id.clone()))
            .ok_or("请先打开项目")?;
        let mut path = name.trim().to_string();
        if !folder && model::ext(&path) != "md" {
            path.push_str(".md");
        }
        self.data.with(|m| {
            let l = m
                .libraries
                .iter_mut()
                .find(|l| l.id == id)
                .ok_or("项目已关闭")?;
            if folder {
                m.services.projects.edit(&l.id, &path, Edit::Folder)?;
                l.writes += 1;
                l.expanded.insert(path.clone());
                l.folders.push(path);
            } else {
                l.create(&m.services.projects, path)?;
            }
            Ok::<_, String>(())
        })?;
        self.query.set(String::new());
        self.redraw();
        self.sheet.set(ui::Sheet::None);
        self.message("已创建");
        Ok(())
    }
    pub fn rename(self, id: String, path: String, folder: bool) {
        self.task(async move {
            let Some(to) = ask("重命名或移动", "输入项目内的新路径", &path).await?
            else {
                return Ok(());
            };
            if path == to {
                return Ok(());
            }
            self.data.with(|m| {
                let l = m
                    .libraries
                    .iter_mut()
                    .find(|l| l.id == id)
                    .ok_or("项目已关闭")?;
                let op = if folder {
                    Edit::RenameFolder { to }
                } else {
                    let d = l.docs.get(&path).ok_or("文稿已移动")?;
                    if d.dirty() {
                        return Err("请先保存文稿".into());
                    }
                    if l.docs.contains_key(&to)
                        || matches!(model::ext(&to).as_str(), "txt" | "pdf")
                            != matches!(model::ext(&path).as_str(), "txt" | "pdf")
                    {
                        return Err("无效目标路径".into());
                    }
                    Edit::Move {
                        version: d.version.clone(),
                        destination: id.clone(),
                        to,
                    }
                };
                m.services.projects.edit(&id, &path, op)?;
                l.writes += 1;
                Ok::<_, String>(())
            })?;
            self.refresh(id, true);
            Ok(())
        })
    }
    pub fn trash(self, id: String, path: String) {
        self.task(async move {
            let choice = alert_dialog()
                .title("移至项目废纸篓？")
                .description(path.clone())
                .cancel("cancel", "取消")
                .destructive("trash", "移入废纸篓")
                .show()
                .await?;
            if choice.action.as_deref() != Some("trash") {
                return Ok(());
            }
            self.data.with(|m| {
                let l = m
                    .libraries
                    .iter_mut()
                    .find(|l| l.id == id)
                    .ok_or("项目已关闭")?;
                let d = l.docs.get(&path).ok_or("文稿已移动")?;
                if d.dirty() {
                    return Err("请先保存文稿".into());
                }
                let receipt = m.services.projects.edit(
                    &id,
                    &path,
                    Edit::Trash {
                        version: d.version.clone(),
                    },
                )?;
                l.trash = Some((path, receipt));
                l.writes += 1;
                Ok::<_, String>(())
            })?;
            self.refresh(id, false);
            self.message("已移入废纸篓，可在项目栏撤销");
            Ok(())
        })
    }
    pub fn restore(self, id: String) {
        self.task(async move {
            self.data.with(|m| {
                let l = m
                    .libraries
                    .iter_mut()
                    .find(|l| l.id == id)
                    .ok_or("项目已关闭")?;
                if let Some((path, receipt)) = &l.trash {
                    m.services.projects.edit(
                        &id,
                        path,
                        Edit::Restore {
                            receipt: receipt.clone(),
                        },
                    )?;
                    l.trash = None;
                    l.writes += 1;
                }
                Ok::<_, String>(())
            })?;
            self.refresh(id, true);
            Ok(())
        })
    }
    pub fn close(self, quit: bool) {
        if self.closing.get_untracked() {
            return;
        }
        self.closing.set(true);
        self.task(async move {
            let result = self.confirm_close(quit).await;
            self.closing.set(false);
            if quit && result != Ok(true) {
                desktop::cancel_quit_request();
            }
            result.map(|_| ())
        })
    }
    async fn confirm_close(self, quit: bool) -> Result<bool> {
        let (id, dirty, uploading) = self.data.with(|m| {
            (
                m.library().map(|l| l.id.clone()),
                if quit {
                    m.libraries.iter().any(Library::dirty)
                } else {
                    m.library().is_some_and(Library::dirty)
                },
                !m.uploads.is_empty(),
            )
        });
        if uploading {
            return Err("请等待图片写入完成".into());
        }
        if dirty {
            let choice = alert_dialog()
                .title(if quit {
                    "退出纸屿？"
                } else {
                    "关闭项目？"
                })
                .description("还有未保存的文稿。放弃后将无法恢复草稿。")
                .cancel("cancel", "继续编辑")
                .destructive("discard", "放弃更改")
                .action("save", "全部保存")
                .show()
                .await?;
            match choice.action.as_deref() {
                Some("discard") => (),
                Some("save") => self.data.with(|m| {
                    for l in &mut m.libraries {
                        if !quit && Some(&l.id) != id.as_ref() {
                            continue;
                        }
                        for path in l.docs.keys().cloned().collect::<Vec<_>>() {
                            if l.docs[&path].dirty() {
                                l.save(&m.services.projects, &path)?
                            }
                        }
                    }
                    Ok::<_, String>(())
                })?,
                _ => return Ok(false),
            }
        }
        self.persist();
        if quit {
            self.services().agents.close(None);
            desktop::quit();
        } else if let Some(id) = id {
            self.data.with(|m| {
                if let Some(index) = m.libraries.iter().position(|l| l.id == id) {
                    let l = m.libraries.remove(index);
                    for doc in l.docs.values() {
                        for read in [true, false] {
                            m.chats.remove(&(doc.id, read));
                        }
                    }
                    // Prevent registration of a new CLI between cancellation and removal.
                    m.services.projects.lock()?.remove(&id);
                    m.services.agents.close(Some(&id));
                    m.index = index.min(m.libraries.len().saturating_sub(1));
                }
                Ok::<_, String>(())
            })?;
            self.redraw();
            self.message("");
        }
        Ok(true)
    }
}

fn summary(skipped: usize, watching: bool) -> String {
    if !watching {
        "文件监听不可用，可按 ⌘R 刷新".into()
    } else if skipped > 0 {
        format!("已跳过 {skipped} 项，部分文件过大或不可读")
    } else {
        String::new()
    }
}

pub async fn ask(title: &str, description: &str, initial: &str) -> Result<Option<String>> {
    let answer = alert_dialog()
        .title(title.to_owned())
        .description(description.to_owned())
        .input(
            AlertDialogInput::new()
                .default_value(initial.to_owned())
                .select_text_on_focus(true)
                .required(true),
        )
        .cancel("cancel", "取消")
        .action("ok", "确定")
        .show()
        .await?;
    Ok(answer
        .value
        .filter(|_| answer.action.as_deref() == Some("ok"))
        .map(|v| v.to_string())
        .filter(|s| !s.trim().is_empty()))
}
