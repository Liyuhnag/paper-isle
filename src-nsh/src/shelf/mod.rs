// Reading mode is a second workspace. Its book source and reader controls
// have independent lifetimes from the editor, which remains mounted.
mod art;
mod catalog;
mod epub;
mod storage;
mod views;
#[cfg(feature = "smoke")]
pub use epub::sample as sample_epub;
pub use storage::Entry;
pub use views::{menu_origin, surface};

use crate::{
    files::Result,
    model::{self, Library},
    runtime,
    ui::Sheet,
    workspace::{Mode, Panel, Ui},
};
use nsh_core::prelude::*;
use std::path::PathBuf;
use storage::{Format, Input};

#[derive(Clone, Copy, PartialEq)]
pub enum Tab {
    Discover,
    Shelf,
}

#[derive(Clone, Copy)]
pub struct Shelves {
    pub active: Signal<bool>,
    pub current: Signal<Option<Entry>>,
    reader: Stored<Option<Ui>>,
    volume: Stored<Option<Library>>,
    tab: Signal<Tab>,
    detail: Signal<Option<Entry>>,
    query: Signal<String>,
    revision: Signal<u64>,
    operation: Stored<u64>,
    opening: Signal<bool>,
    importing: Signal<bool>,
    report: Signal<String>,
    search: ElementRef,
    scroll: ElementRef,
}
impl Shelves {
    pub fn new() -> Self {
        Self {
            active: signal(false),
            current: signal(None),
            reader: stored(None),
            volume: stored(None),
            tab: signal(Tab::Shelf),
            detail: signal(None),
            query: signal(String::new()),
            revision: signal(0),
            operation: stored(0),
            opening: signal(false),
            importing: signal(false),
            report: signal(String::new()),
            search: element_ref(),
            scroll: element_ref(),
        }
    }
    pub fn bind_reader(self, ui: Ui) {
        // Shared settings, note storage and agent service. No editor refs or
        // library selection are shared with a mounted book.
        let reading = Ui {
            in_book: true,
            mode: signal(Mode::Read),
            file: signal(None),
            left: signal(false),
            outline: signal(true),
            quiet: signal(false),
            panel: signal(Panel::None),
            center_width: signal(1042.),
            chat_width: signal(330.),
            spread: signal(Default::default()),
            book: element_ref(),
            pdf: element_ref(),
            page: signal((0, 0)),
            page_text: stored(String::new()),
            selected: stored((String::new(), 0)),
            selection_rect: signal(None),
            chat: signal(0),
            notes: signal(0),
            prompt: element_ref(),
            conversation: element_ref(),
            editor: component_ref(),
            prose: element_ref(),
            reader: component_ref(),
            ..ui
        };
        self.reader.replace(Some(reading));
    }
    pub fn reader(self) -> Ui {
        self.reader.get().expect("已挂载书架阅读器")
    }
    pub fn focus_search(self) {
        self.search.focus()
    }
    fn jump_top(self) {
        self.scroll.scroll_to_offset(px(0.), false);
    }
    fn reset(self) {
        self.query.set(String::new());
        self.report.set(String::new());
        self.detail.set(None);
        self.jump_top();
    }
    pub fn show(self, tab: Tab) {
        self.release();
        self.tab.set(tab);
        self.reset();
    }
    fn release(self) {
        self.operation.with(|id| *id += 1);
        self.opening.set(false);
        let ui = self.reader();
        ui.quiet.set(false);
        ui.selection_rect.set(None);
        ui.selected.replace(Default::default());
        ui.panel.set(Panel::None);
        ui.left.set(false);
        if let Some(lib) = self.volume.replace(None) {
            let services = ui.services();
            services.agents.close(Some(&lib.id));
            if let Ok(mut projects) = services.projects.lock() {
                projects.remove(&lib.id);
            }
            if let Some((id, _)) = ui.file.get_untracked() {
                ui.data.with(|m| {
                    m.chats.remove(&(id, true));
                });
            }
            ui.file.set(None);
            self.current.set(None);
            self.revision.update(|v| *v += 1);
            ui.persist();
        }
    }
    pub fn back(self) {
        if self.current.get_untracked().is_some() || self.opening.get_untracked() {
            self.release()
        } else if self.detail.get_untracked().is_some() {
            self.detail.set(None)
        } else if !self.query.get_untracked().is_empty() {
            self.query.set(String::new())
        }
    }
    pub fn import_dialog(self) {
        let ui = self.reader();
        if self.importing.get_untracked() {
            return;
        }
        ui.task(async move {
            let paths = file_dialog()
                .title("导入书籍")
                .button_label("加入书架")
                .filter(FileFilter::new(
                    "电子书与文稿",
                    ["epub", "txt", "pdf", "md", "markdown", "mkd", "mdown"],
                ))
                .open_files()
                .await?;
            self.import_paths(paths);
            Ok(())
        });
    }
    pub fn import_paths(self, paths: Vec<PathBuf>) {
        self.import(paths.into_iter().map(Input::Path).collect())
    }
    fn import(self, inputs: Vec<Input>) {
        if inputs.is_empty() || self.importing.get_untracked() {
            return;
        }
        let ui = self.reader();
        self.importing.set(true);
        self.report.set(String::new());
        let was_active = self.active.get_untracked();
        ui.task(async move {
            let result = runtime()
                .spawn_blocking(move || {
                    let mut added = vec![];
                    let mut errors = vec![];
                    for input in inputs {
                        let name = input.name();
                        match storage::install(&crate::app_dir(), input) {
                            Ok(book) => added.push(book),
                            Err(error) => errors.push(format!("{name} · {error}")),
                        }
                    }
                    (added, errors)
                })
                .await;
            self.importing.set(false);
            let (books, errors) = result.map_err(|_| "导入失败，请重试")?;
            let total = books.len();
            let mut fresh = 0;
            if !books.is_empty() {
                self.update(|items| {
                    for book in books.into_iter().rev() {
                        if !items.iter().any(|b| b.id == book.id) {
                            items.insert(0, book);
                            fresh += 1;
                        }
                    }
                })?;
            }
            let mut report = vec![];
            if fresh > 0 {
                report.push(format!("已加入 {fresh} 本"))
            }
            if total > fresh {
                report.push(format!("{} 本已在书架", total - fresh))
            }
            if !errors.is_empty() {
                report.push(format!("{} 本未导入", errors.len()))
            }
            let line = report.join("，");
            if total > 0
                && was_active
                && self.active.get_untracked()
                && self.current.get_untracked().is_none()
            {
                self.show(Tab::Shelf);
            }
            if !errors.is_empty() {
                self.report.set(format!("{line}。{}", errors.join("　")));
            }
            ui.message(line);
            Ok(())
        });
    }
    fn update(self, edit: impl FnOnce(&mut Vec<Entry>)) -> Result<()> {
        self.reader().data.with(|m| {
            let previous = m.prefs.books.clone();
            edit(&mut m.prefs.books);
            if let Err(error) = m.save_prefs() {
                m.prefs.books = previous;
                return Err(error);
            }
            Ok(())
        })?;
        self.revision.update(|n| *n += 1);
        Ok(())
    }
    fn contains(self, id: &str) -> bool {
        self.revision.get();
        self.reader()
            .data
            .with(|m| m.prefs.books.iter().any(|item| item.id == id))
    }
    fn collect(self, entry: Entry) {
        if self.contains(&entry.id) {
            self.show(Tab::Shelf);
            return;
        }
        let ui = self.reader();
        match self.update(|items| items.insert(0, entry)) {
            Ok(()) => ui.message("已加入我的书架"),
            Err(e) => ui.message(e),
        }
    }
    fn remove(self, entry: Entry) {
        let ui = self.reader();
        ui.task(async move {
            let choice = nsh_base::alert_dialog()
                .title(format!("移出《{}》？", entry.title))
                .description("原文件、本机阅读副本、笔记和进度都会保留。重新加入后可以继续阅读。")
                .cancel("cancel", "取消")
                .action("remove", "移出书架")
                .show()
                .await?;
            if choice.action.as_deref() == Some("remove") {
                self.update(|items| items.retain(|b| b.id != entry.id))?;
                self.detail.set(None);
                ui.message("已移出书架");
            }
            Ok(())
        });
    }
    pub fn open(self, entry: Entry) {
        if self.opening.get_untracked() || self.current.get_untracked().is_some() {
            return;
        }
        let ticket = self.operation.with(|v| {
            *v += 1;
            *v
        });
        self.opening.set(true);
        let ui = self.reader();
        let services = ui.services();
        ui.task(async move {
            let book = entry.clone();
            let job = runtime()
                .spawn_blocking(move || -> Result<_> {
                    let app = crate::app_dir();
                    if let Some(work) = catalog::find(&book.id) {
                        storage::install(&app, Input::Catalog(work))?;
                    }
                    let root = book.folder(&app)?;
                    let snapshot = services.projects.publication(
                        root.clone(),
                        book.title,
                        book.format.filename(),
                    )?;
                    Ok(Library::new(root, snapshot))
                })
                .await;
            if self.operation.get() != ticket || !self.active.get_untracked() {
                if let Ok(Ok(lib)) = job {
                    ui.services().projects.lock()?.remove(&lib.id);
                }
                return Ok(());
            }
            self.opening.set(false);
            let lib = job.map_err(|_| "书籍打开失败")??;
            let id = lib.docs.get(&lib.active).ok_or("找不到阅读副本")?.id;
            if self.contains(&entry.id)
                && let Err(e) = self.update(|items| {
                    if let Some(i) = items.iter().position(|b| b.id == entry.id) {
                        let book = items.remove(i);
                        items.insert(0, book);
                    }
                })
            {
                ui.message(e)
            }
            ui.page.set((0, 0));
            ui.page_text.replace(String::new());
            ui.spread.set(Default::default());
            ui.file.set(Some((id, 0)));
            self.volume.replace(Some(lib));
            self.detail.set(None);
            self.current.set(Some(entry));
            Ok(())
        });
    }
}
impl Ui {
    pub fn with_volume<R>(self, read: impl FnOnce(Option<&Library>) -> R) -> R {
        if self.in_book {
            self.shelves.volume.with(|v| read(v.as_ref()))
        } else {
            self.data.with(|m| read(m.library()))
        }
    }
    pub fn with_text<R>(self, read: impl FnOnce(&str) -> R) -> R {
        self.with_volume(|l| {
            read(
                l.and_then(|l| l.docs.get(&l.active))
                    .map_or("", |d| &d.text),
            )
        })
    }
    pub fn volume_path(self) -> String {
        if self.in_book {
            self.shelves
                .current
                .get_untracked()
                .map_or_else(String::new, |v| {
                    format!("{}.{}", v.title, model::ext(v.format.filename()))
                })
        } else {
            self.data.with(|m| m.path().to_string())
        }
    }
    pub fn reading_key(self) -> String {
        if self.in_book {
            self.shelves
                .current
                .get_untracked()
                .map_or_else(String::new, |v| v.key())
        } else {
            self.data.with(|m| m.key())
        }
    }
    pub fn shown(self) -> Ui {
        if self.shelves.active.get() && self.shelves.current.get().is_some() {
            self.shelves.reader()
        } else {
            self
        }
    }
    pub fn switch_workspace(self, reading: bool) {
        self.sheet.set(Sheet::None);
        self.selection_rect.set(None);
        if self.shelves.active.get_untracked() == reading {
            return;
        }
        if reading {
            self.shelves.show(Tab::Shelf);
        } else {
            self.shelves.release();
            self.shelves.detail.set(None)
        }
        self.shelves.active.set(reading);
        if !reading {
            self.task(async move {
                next_frame().await;
                if let Some(editor) = self.edit() {
                    editor.focus()
                };
                Ok(())
            });
        }
    }
    pub fn collect_draft(self) {
        let input = self.data.with(|m| {
            let path = m.path();
            if !model::markdown(path) {
                return None;
            }
            let root = m.library()?.root.clone();
            m.doc()
                .map(|d| Input::Draft(root, path.to_owned(), d.text.as_bytes().to_vec()))
        });
        if let Some(input) = input {
            self.shelves.import(vec![input])
        }
    }
}
