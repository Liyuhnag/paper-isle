use crate::shortcuts::{self, Action, Command, Kind};
use crate::{
    files::{self, Result},
    model::{ext, markdown},
    reader, runtime,
    ui::*,
    workspace::{Mode, Ui},
};
use nsh_base::{alert_dialog, editor, editor::*};
use nsh_core::{
    element::desktop::{MenuItem as Item, popup_menu_at},
    prelude::*,
};
use pulldown_cmark::{Event as Md, Options, Parser, Tag};
use std::{path::Path, rc::Rc};
use uuid::Uuid;

fn complete(ui: Ui, request: &EditorCompletionRequest) {
    let Some(key) = request.character.as_deref().and_then(shortcuts::symbol) else {
        return;
    };
    let Some(api) = ui.editor.api::<EditorApi>() else {
        return;
    };
    if key == "[" && request.offset >= 2 {
        let start = request.offset - 2;
        let bracket = api
            .value()
            .encode_utf16()
            .skip(start as usize)
            .take(4)
            .collect::<Vec<_>>();
        if bracket.starts_with(&[91, 91]) {
            let length = if bracket.ends_with(&[93, 93]) { 4 } else { 2 };
            api.present_completions(request.id, vec![], None);
            ui.article_request(start, length, false);
            return;
        }
    }
    let kind = if key == ui.trigger(Kind::Ai) {
        Kind::Ai
    } else if key == ui.trigger(Kind::Markdown) {
        Kind::Markdown
    } else {
        return;
    };
    let mut begin = request.position;
    begin.column = begin.column.saturating_sub(1);
    let items = ui
        .commands(kind, "")
        .into_iter()
        .map(|cmd| {
            let mut item = EditorCompletionItem::new(cmd.name.clone());
            let ai = kind == Kind::Ai;
            if !ai && cmd.index.is_some() {
                item.kind = Some(EditorCompletionKind::Snippet);
            }
            item.detail = Some(format!("{key}{}", cmd.alias).into());
            item.filter_text = Some(format!("{} {}", cmd.alias, cmd.name).into());
            item.insert_text = Some(
                if ai {
                    String::new()
                } else {
                    cmd.content.replace("{{选区}}", "")
                }
                .into(),
            );
            item.range = Some(EditorRange::new(begin, request.position));
            item
        })
        .collect();
    api.present_completions(request.id, items, None);
}

#[derive(Default, PartialEq, Clone)]
struct Layout {
    decorations: Vec<EditorDecoration>,
    blocks: Vec<EditorBlock>,
}

// Markdown offsets are UTF-8 bytes, NSH uses UTF-16 line columns. Build one
// line index and keep the original buffer as the only editable representation.
fn layout_markdown(source: &str, size: f32) -> Layout {
    let mut out = Layout::default();
    if source.len() > 1024 * 1024 {
        return out;
    }
    let lines: Vec<_> = std::iter::once(0)
        .chain(source.match_indices('\n').map(|(i, _)| i + 1))
        .collect();
    let at = |byte: usize| {
        let line = lines.partition_point(|v| *v <= byte) - 1;
        EditorPosition::new(
            line as u32,
            source[lines[line]..byte].encode_utf16().count() as u32,
        )
    };
    let marker = |out: &mut Layout, start, end| {
        let mut d = EditorDecoration::default();
        d.range = EditorRange::new(at(start), at(end));
        d.label = Some("\u{200b}".into());
        out.decorations.push(d);
    };
    for (event, range) in Parser::new_ext(
        source,
        Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TABLES,
    )
    .into_offset_iter()
    {
        let (a, b) = (range.start, range.end);
        let raw = &source[range];
        let mut d = EditorDecoration::default();
        match event {
            Md::Start(Tag::Table(_)) => {
                let start = at(a);
                if start.column == 0
                    && let Some(block) = crate::table::block(start.line, raw)
                {
                    out.blocks.push(block)
                }
                continue;
            }
            Md::Start(Tag::Heading { level, .. }) => {
                d.font_size = Some(px(
                    size * [1.72, 1.42, 1.23, 1.12, 1.05, 1.][level as usize - 1]
                ));
                d.font_weight = Some(FontWeight::BOLD);
                let count = raw.bytes().take_while(|&ch| ch == b'#').count();
                if count > 0 && raw.as_bytes().get(count) == Some(&b' ') {
                    marker(&mut out, a, a + count + 1);
                }
            }
            Md::Start(Tag::Strong) => {
                d.font_weight = Some(FontWeight::BOLD);
                marker(&mut out, a, a + 2);
                marker(&mut out, b - 2, b);
            }
            Md::Start(Tag::Emphasis) => {
                d.class = Some("italic".into());
                marker(&mut out, a, a + 1);
                marker(&mut out, b - 1, b);
            }
            Md::Start(Tag::Strikethrough) => {
                d.class = Some("line-through".into());
            }
            Md::Start(Tag::Link { .. }) => d.class = Some("text-violet-600 underline".into()),
            Md::Start(Tag::Image { dest_url, .. }) => {
                if !dest_url.contains(':')
                    || (dest_url.starts_with("https://") && dest_url.contains("/paper-"))
                {
                    let line = at(a).line;
                    out.blocks.push(EditorBlock::new(
                        format!("{line}:{a}:{dest_url}"),
                        line,
                        px(184.),
                    ));
                }
                continue;
            }
            Md::Code(_) => {
                d.class = Some("bg-muted text-violet-600".into());
                d.font_family = Some("Menlo".into());
            }
            _ => continue,
        }
        d.range = EditorRange::new(at(a), at(a + raw.trim_end_matches('\n').len()));
        out.decorations.push(d);
    }
    out
}

pub fn document(ui: Ui, id: Uuid) -> View {
    let (path, initial) = ui
        .data
        .with(|m| (m.path().to_string(), m.doc().unwrap().text.clone()));
    let kind = ext(&path);
    if kind == "pdf" {
        return crate::pdf::view_pdf(ui, id);
    }
    if kind == "txt" {
        return reader::reading(ui, true);
    }
    ui.edit_owner.replace(Owner::current());
    let md = markdown(&path);
    if md && initial.len() <= 1024 * 1024 {
        return view()
            .flex_1()
            .min_h(px(0.))
            .child(dynamic(move || ui.finding.get().then(|| find_bar(ui))))
            .child(
                view()
                    .flex_1()
                    .flex_row()
                    .min_h(px(0.))
                    .child(crate::prose::article(ui, id, initial))
                    .child(dynamic(move || {
                        (ui.mode.get() != Mode::Write).then(|| reader::reading(ui, false))
                    })),
            );
    }
    let source = if md { ui.source } else { signal(true) };
    let layout = computed(move || {
        ui.body.get();
        if source.get() {
            return Rc::new(Layout::default());
        }
        let size = ui.size.get();
        Rc::new(ui.data.with(|m| {
            m.doc()
                .filter(|d| d.id == id)
                .map(|d| layout_markdown(&d.text, size))
                .unwrap_or_default()
        }))
    });
    let mut classes = EditorClasses::default();
    classes.content = Some("px-4 py-5".into());
    let editor = editor()
        .test_id("paper-editor")
        .component_ref(&ui.editor)
        .flex_1()
        .classes(classes)
        .default_value(initial)
        .language(kind)
        .auto_focus(true)
        .active_line(false)
        .soft_wrap(true)
        .read_only(move || ui.mode.get() == Mode::Read)
        .line_numbers(move || {
            if source.get() {
                EditorLineNumbers::Lines
            } else {
                EditorLineNumbers::None
            }
        })
        .indent_guides(source)
        .auto_close(source)
        .folding(source)
        .highlighting(source)
        .font_size(move || px(ui.size.get()))
        .line_height(move || px(ui.size.get() * 1.85))
        .font_family(move || {
            Some(SharedString::from(if source.get() {
                "Menlo".to_string()
            } else {
                ui.font.get()
            }))
        })
        .placeholder(move || {
            Some(SharedString::from(if md {
                format!(
                    "开始写作，输入 {} 插入 Markdown…",
                    ui.trigger(Kind::Markdown)
                )
            } else {
                format!("输入 {} 唤起 AI 助手", ui.trigger(Kind::Ai))
            }))
        })
        .decorations(move || layout.get().decorations.clone())
        .blocks(move || layout.get().blocks.clone())
        .render_block(move |b: &EditorBlock| {
            if let Some(raw) = b.id.strip_prefix("grid:") {
                return crate::table::render(ui, raw);
            }
            let url = b.id.splitn(3, ':').nth(2).unwrap_or_default();
            reader::picture(ui, url, "图片")
        })
        .search(move || EditorSearch::new(ui.find.get()))
        .completion(true)
        .completion_trigger_characters(move || {
            let mut keys = vec![SharedString::from(ui.trigger(Kind::Ai))];
            if md {
                keys.push(ui.trigger(Kind::Markdown).into());
                keys.push("[".into());
            }
            keys
        })
        .on_completion_accept(move |e: &EditorCompletionAcceptEvent| {
            if e.item.label.as_str() == "引用文章" && e.item.insert_text.as_deref() == Some("")
            {
                ui.choose_article(None);
            } else if e.item.insert_text.as_deref() == Some("")
                && ui
                    .commands(Kind::Ai, "")
                    .iter()
                    .any(|c| c.name == e.item.label.as_str())
            {
                ui.prepare_prompt(e.item.label.as_str())
            }
        })
        .on_completion_request(move |request: &EditorCompletionRequest| complete(ui, request))
        .on_paste(move |event: &PasteEvent| {
            if let Some(f) = event.files.first().filter(|_| md && event.text.is_empty()) {
                ui.insert_image(f.name.clone(), f.data.clone());
            }
        })
        .on_context_menu(move |e: &EditorContextMenuEvent| {
            let mut items = vec![
                Item::new("询问助手").on_select(move || ui.ask_agent()),
                Item::separator(),
            ];
            for (title, cmd) in [
                ("剪切", EditorCommand::Cut),
                ("复制", EditorCommand::Copy),
                ("粘贴", EditorCommand::Paste),
            ] {
                items.push(Item::new(title).on_select(move || ui.command(cmd)));
            }
            if md {
                items.push(Item::submenu("格式", formats(ui)))
            }
            items.push(
                Item::new("重复当前行")
                    .on_select(move || ui.command(EditorCommand::DuplicateLinesDown)),
            );
            drop(popup_menu_at(items, point(e.x, e.y)));
        })
        .on_selection_change(move |sels: &Vec<EditorSelection>| {
            if let Some(sel) = sels.last() {
                ui.cursor.set((sel.head.line + 1, sel.head.column + 1))
            }
        })
        .on_change(move |event: &EditorChange| changed(ui, id, &event.value));
    view()
        .flex_1()
        .min_h(px(0.))
        .child(dynamic(move || ui.finding.get().then(|| find_bar(ui))))
        .child(
            view()
                .flex_row()
                .flex_1()
                .min_h(px(0.))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.))
                        .style_when(move || ui.mode.get() == Mode::Read, |s| s.hidden())
                        .child(editor),
                )
                .child(dynamic(move || {
                    (ui.mode.get() != Mode::Write).then(|| reader::reading(ui, false))
                })),
        )
}

pub fn changed(ui: Ui, id: Uuid, text: &str) {
    let changed = ui.data.with(|m| {
        let l = m.library_mut()?;
        let path = l.active.clone();
        let dirty = l.docs.get(&path).filter(|d| d.id == id)?.dirty();
        l.edit_draft(&path, text.to_owned());
        Some(dirty != l.docs[&path].dirty())
    });
    if let Some(refresh) = changed {
        ui.body.update(|n| *n += 1);
        if refresh {
            ui.tree.update(|n| *n += 1)
        }
        ui.message("");
    }
}
pub fn apply_command(ui: Ui, cmd: &Command, typed: Option<&str>) {
    let selected = ui.edit().map(|api| api.selected_text()).unwrap_or_default();
    if cmd.kind == Kind::Ai {
        if let Some(query) = typed {
            // Wait until TextKit removed the matched trigger before preparing
            // a draft. The user still explicitly sends the question.
            ui.prose.command(
                "snippet",
                serde_json::json!({"text":"","query":query,"prompt":cmd.name}),
            );
        } else {
            ui.prepare_prompt(&cmd.name)
        }
        return;
    }
    if cmd.action() == Action::Article {
        ui.choose_article(typed);
        return;
    }
    if cmd.action() == Action::Image {
        ui.choose_image(typed.map(str::to_owned));
        return;
    }
    let (text, selection) = if cmd.index.is_none() {
        (cmd.content.replace("{{选区}}", &selected), None)
    } else if cmd.action() == Action::Inline && !selected.is_empty() {
        inline_code(&selected)
    } else {
        expand(&cmd.content, &selected)
    };
    if ui.prose.node().is_some() {
        let operation = cmd.action();
        ui.prose.command("snippet",serde_json::json!({"text":text,"selection":selection,"query":typed,"operation":operation}));
    } else {
        ui.with_editor(|api| api.insert(text))
    }
}
fn inline_code(selected: &str) -> (String, Option<(usize, usize)>) {
    let tick = char::from(96);
    let run = selected
        .split(|c| c != tick)
        .map(str::len)
        .max()
        .unwrap_or(0);
    let ticks = tick.to_string().repeat(run + 1);
    let padding = selected.starts_with(tick)
        || selected.ends_with(tick)
        || (selected.starts_with(' ') && selected.ends_with(' ') && !selected.trim().is_empty());
    let pad = if padding { " " } else { "" };
    (
        format!("{ticks}{pad}{selected}{pad}{ticks}"),
        Some((ticks.len() + pad.len(), selected.encode_utf16().count())),
    )
}
fn expand(template: &str, selected: &str) -> (String, Option<(usize, usize)>) {
    let mut text = String::new();
    let mut rest = template;
    let mut selection = None;
    while let Some((pre, slot)) = rest.split_once("${") {
        let Some((token, end)) = slot.split_once('}') else {
            break;
        };
        text.push_str(pre);
        let mut value = token.split_once(':').map_or("", |x| x.1);
        if selection.is_none() {
            if !selected.is_empty() {
                value = selected
            }
            selection = Some((text.encode_utf16().count(), value.encode_utf16().count()));
        }
        text.push_str(value);
        rest = end;
    }
    text.push_str(rest);
    (text, selection)
}
fn find_bar(ui: Ui) -> View {
    let replacement = signal(String::new());
    row()
        .px(px(10.))
        .py(px(6.))
        .bg(SIDEBAR)
        .child(
            field("查找")
                .flex_1()
                .auto_focus(true)
                .value(ui.find)
                .on_change(move |q: &str| ui.find.set(q.into()))
                .on_submit(move |_: &str| ui.command(EditorCommand::FindNext)),
        )
        .child(action("↑", move || {
            ui.command(EditorCommand::FindPrevious)
        }))
        .child(action("↓", move || ui.command(EditorCommand::FindNext)))
        .child(
            field("替换为")
                .flex_1()
                .on_change(move |q: &str| replacement.set(q.into())),
        )
        .child(action("替换", move || {
            ui.with_editor(|api| api.replace(replacement.get()))
        }))
        .child(action("全部", move || {
            ui.with_editor(|api| {
                api.replace_all(replacement.get());
            })
        }))
        .child(action("×", move || {
            ui.finding.set(false);
            ui.find.set(String::new());
        }))
}
pub fn formats(ui: Ui) -> Vec<Item> {
    let mut items = vec![];
    for (name, key, left, right) in [
        ("加粗", "mod+b", "**", "**"),
        ("斜体", "mod+i", "*", "*"),
        ("删除线", "", "~~", "~~"),
        ("行内代码", "", "`", "`"),
        ("一级标题", "", "# ", ""),
        ("二级标题", "", "## ", ""),
        ("三级标题", "", "### ", ""),
        ("引用", "", "> ", ""),
        ("无序列表", "", "- ", ""),
        ("任务清单", "", "- [ ] ", ""),
        ("链接", "", "[", "](https://)"),
        ("代码块", "", "\n```\n", "\n```\n"),
        (
            "表格",
            "",
            "\n| 列一 | 列二 |\n| --- | --- |\n| ",
            " |  |\n",
        ),
    ] {
        let item = Item::new(name).on_select(move || {
            if ui.settings.get_untracked() || ui.shelves.active.get_untracked() {
                return;
            }
            ui.with_editor(|api| {
                api.insert(format!("{left}{}{right}", api.selected_text()));
                api.focus()
            })
        });
        items.push(if key.is_empty() {
            item
        } else {
            item.shortcut(key)
        });
    }
    items.push(Item::new("引用文章…").on_select(move || {
        if !ui.settings.get_untracked() && !ui.shelves.active.get_untracked() {
            ui.choose_article(None)
        }
    }));
    items.push(Item::new("插入图片…").on_select(move || {
        if !ui.settings.get_untracked() && !ui.shelves.active.get_untracked() {
            ui.pick_image()
        }
    }));
    items
}
pub fn outline(ui: Ui) -> View {
    view()
        .flex_1()
        .child(scroll().flex_1().child(dynamic(move || {
            ui.body.get();
            let mut list = view().p(px(12.)).gap(px(4.));
            let rows = ui.data.with(|m| {
                let path = ext(m.path());
                m.doc()
                    .map(|d| {
                        d.text
                            .lines()
                            .enumerate()
                            .filter_map(|(n, s)| {
                                let t = s.trim();
                                let depth = match path.as_str() {
                                    "yaml" | "yml" if t.contains(':') && !t.starts_with('#') => {
                                        (s.len() - s.trim_start().len()) / 2 + 1
                                    }
                                    "xml" if t.starts_with('<') && !t.starts_with("</") => {
                                        (s.len() - s.trim_start().len()) / 2 + 1
                                    }
                                    _ => {
                                        let level = t.bytes().take_while(|&c| c == b'#').count();
                                        if level == 0 || level > 6 || !t[level..].starts_with(' ') {
                                            return None;
                                        }
                                        level
                                    }
                                };
                                Some((
                                    n as u32,
                                    depth.min(6),
                                    t.trim_start_matches('#').trim().to_string(),
                                ))
                            })
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default()
            });
            if rows.is_empty() {
                list = list.child(label("暂无标题", 13., MUTED))
            }
            for (line, level, title) in rows {
                list = list.child(
                    action(title, move || {
                        if ui.mode.get_untracked() == Mode::Read {
                            ui.read_heading(line as usize);
                            return;
                        }
                        ui.with_editor(|api| {
                            api.go_to_line(line);
                            api.focus()
                        })
                    })
                    .items_start()
                    .ml(px(10. * (level - 1) as f32)),
                );
            }
            list
        })))
}
impl Ui {
    pub fn edit(self) -> Option<crate::prose::Handle> {
        if self.mode.get_untracked() == Mode::Read {
            return None;
        }
        if self.prose.node().is_some() {
            Some(crate::prose::Handle::Rich(Box::new(self)))
        } else {
            self.editor
                .api::<EditorApi>()
                .map(crate::prose::Handle::Source)
        }
    }
    // Editor commands create caret and completion timers. Bind them to the
    // document, even when invoked by a longer-lived menu or async result.
    pub fn with_editor(self, run: impl FnOnce(&crate::prose::Handle)) {
        if let Some(api) = self.edit() {
            self.edit_owner.get().run(|| run(&api))
        }
    }
    pub fn command(self, cmd: EditorCommand) {
        self.with_editor(|api| api.run(cmd))
    }
    pub fn toggle_split(self) {
        if self.mode.get_untracked() == Mode::Read {
            return;
        }
        if self.data.with(|m| markdown(m.path())) {
            self.mode.update(|v| {
                *v = if *v == Mode::Split {
                    Mode::Write
                } else {
                    Mode::Split
                }
            });
        }
    }
    pub fn reload(self) {
        let file = self.file.get_untracked();
        self.task(async move {
            let choice = alert_dialog()
                .title("载入磁盘版本？")
                .description("此操作会放弃当前草稿，请先另存需要的内容。")
                .cancel("cancel", "继续编辑")
                .destructive("reload", "载入")
                .show()
                .await?;
            if choice.action.as_deref() == Some("reload") && file == self.file.get_untracked() {
                self.data.with(|m| {
                    if let Some(l) = m.library_mut()
                        && let Some(d) = l.docs.get_mut(&l.active)
                    {
                        d.reload();
                        l.index_article(&l.active.clone());
                    }
                });
                self.redraw();
            }
            Ok(())
        })
    }
    pub fn pick_image(self) {
        self.choose_image(None)
    }
    fn choose_image(self, query: Option<String>) {
        let file = self.file.get_untracked();
        if self.edit().is_none() {
            return;
        }
        self.task(async move {
            if let Some(file_path) = file_dialog()
                .filter(FileFilter::new(
                    "图片",
                    ["png", "jpg", "jpeg", "gif", "webp", "avif", "bmp", "svg"],
                ))
                .open_file()
                .await?
            {
                if self.file.get_untracked() != file {
                    return Err("当前文稿已切换".into());
                }
                self.insert_picture(
                    file_path.to_string_lossy().to_string(),
                    std::fs::read(&file_path).map_err(files::error)?,
                    query,
                );
            } else if query.is_some() {
                self.prose.command("cancel", serde_json::Value::Null);
            }
            Ok(())
        })
    }
    pub fn insert_image(self, file: String, bytes: Vec<u8>) {
        self.insert_picture(file, bytes, None)
    }
    fn insert_picture(self, file: String, bytes: Vec<u8>, query: Option<String>) {
        let Some((doc_id, _)) = self.file.get_untracked() else {
            return;
        };
        let Some(api) = self.edit() else { return };
        let saved = self.data.with(|m| -> Result<_> {
            let l = m.library().ok_or("请打开项目")?;
            if !markdown(&l.active) || bytes.is_empty() {
                return Err("请在 Markdown 中插入图片".into());
            }
            let mime = files::image_mime(Path::new(&file)).ok_or("图片格式不支持")?;
            let name = format!("paper-{}.{}", Uuid::new_v4().simple(), ext(&file));
            let projects = m.services.projects.lock()?;
            let p = projects.get(&l.id).ok_or("项目已关闭")?;
            let path = format!("{}/{}", p.profile.folder(), name);
            let local = files::resolve(&p.root, &path, true)?;
            files::atomic_write(&local, &bytes, false)?;
            let relative = crate::image_settings::image_link(&l.active, p.profile.folder(), &name);
            Ok((name, relative, p.profile.clone(), mime))
        });
        let (name, relative, profile, mime) = match saved {
            Ok(v) => v,
            Err(e) => {
                self.message(e);
                return;
            }
        };
        let marker = format!("![图片]({relative})");
        if let Some(query) = query {
            self.prose
                .command("snippet", serde_json::json!({"text":marker,"query":query}));
        } else {
            self.edit_owner.get().run(|| api.insert(marker.clone()));
        }
        if !profile.settings.as_ref().is_some_and(|s| s.mode == "cloud") {
            return;
        }
        let upload = Uuid::new_v4();
        self.data.with(|m| {
            m.uploads.insert(upload);
        });
        self.message("正在上传图片…");
        self.task(async move {
            let result = runtime()
                .spawn(async move { profile.upload(&name, mime, bytes).await })
                .await;
            self.data.with(|m| {
                m.uploads.remove(&upload);
            });
            let value = result.map_err(|_| "上传失败，已保留本地图片")?;
            let url = value["url"].as_str().ok_or("上传失败，已保留本地图片")?;
            if self.file.get_untracked().map(|f| f.0) != Some(doc_id) {
                self.data.with(|m| {
                    for lib in &mut m.libraries {
                        if let Some((path, doc)) = lib.docs.iter().find(|(_, d)| d.id == doc_id) {
                            let text = doc.text.replacen(&marker, &format!("![图片]({url})"), 1);
                            lib.edit_draft(&path.clone(), text);
                            break;
                        }
                    }
                });
                self.redraw();
            } else if self.prose.node().is_some() {
                self.prose.command(
                    "upload",
                    serde_json::json!([marker, format!("![图片]({url})")]),
                );
            } else if let Some(api) = self.editor.api::<EditorApi>() {
                let text = api.value();
                if let Some(i) = text.find(&marker) {
                    let start = text[..i].encode_utf16().count() as u32;
                    let range = EditorRange::new(
                        api.offset_to_position(start),
                        api.offset_to_position(start + marker.encode_utf16().count() as u32),
                    );
                    self.edit_owner
                        .get()
                        .run(|| api.edit(vec![EditorEdit::new(range, format!("![图片]({url})"))]));
                    self.message("图片已上传，保存后更新链接");
                }
            }
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn utf16_decorations_and_local_images_keep_markdown_intact() {
        let source =
            "# 标题\n\n山🌊**粗体**\n\n![图](图片.png)\n\n![外部](https://example.org/image.png)";
        let layout = layout_markdown(source, 16.);
        let strong = layout
            .decorations
            .iter()
            .find(|d| d.range.start.line == 2 && d.font_weight.is_some())
            .unwrap();
        assert_eq!(strong.range.start.column, 3);
        assert_eq!(strong.range.end.column, 9);
        assert_eq!(layout.blocks.len(), 1);
        assert_eq!(layout.blocks[0].line, 4);
        assert!(layout.blocks[0].id.ends_with(":图片.png"));
    }
}
