use crate::{
    book, files,
    model::{self, Mark, Reading},
    ui::*,
    workspace::{Mode, Panel, Ui, ask},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use nsh_base::{
    TextView, TextViewCodeAction, TextViewImageContext, TextViewLinkPressEvent, TextViewRange,
    TextViewSelectionEvent, text_view,
    text_view::{Block, Document, Image, Inline},
};
use nsh_core::prelude::*;

pub fn picture_source(ui: Ui, url: &str) -> Option<(String, std::path::PathBuf)> {
    // Never let an arbitrary URL from Markdown become a native file or network
    // request. Both the live editor and the reader use the same project guard.
    let services = ui.services();
    ui.with_volume(|volume| {
        let lib = volume?;
        let path = if url.starts_with("https://") {
            // Uploaded images keep a local copy. Never fetch arbitrary remote Markdown images.
            let projects = services.projects.lock().ok()?;
            let profile = &projects.get(&lib.id)?.profile;
            let settings = profile.settings.as_ref()?;
            let name = url
                .strip_prefix(settings.base.trim_end_matches('/'))?
                .strip_prefix('/')?
                .rsplit('/')
                .next()?;
            if settings.mode != "cloud" || !name.starts_with("paper-") || !files::component(name) {
                return None;
            }
            format!("{}/{}", profile.folder(), name)
        } else {
            model::relative_link(&lib.active, url)?
        };
        let (mime, data) = services.projects.image(&lib.id, &path).ok()?;
        let file = files::resolve(&lib.root, &path, false).ok()?;
        Some((
            format!("data:{mime};base64,{}", STANDARD.encode(data)),
            file,
        ))
    })
}
pub fn picture(ui: Ui, url: &str, alt: &str) -> View {
    if let Some((src, file)) = picture_source(ui, url) {
        view()
            .w_full()
            .h(px(180.))
            .child(image(src).object_fit(ResizeMode::Contain).size_full())
            .on_context_menu(move |_: &ContextMenuEvent| {
                let file = file.clone();
                drop(nsh_core::element::desktop::popup_menu(vec![
                    nsh_core::element::desktop::MenuItem::new("在 Finder 中显示").on_select(
                        move || {
                            let file = file.clone();
                            ui.task(async move { reveal_path(file).await })
                        },
                    ),
                ]));
            })
    } else {
        view().child(label(format!("〔{alt}〕"), 13., MUTED))
    }
}

pub fn parse(value: &str, plain: bool) -> Document {
    if plain {
        Document::new(
            value
                .split("\n\n")
                .map(|s| Block::paragraph(vec![Inline::text(s)]))
                .collect(),
        )
    } else {
        TextView::parse(value.to_owned(), None, None)
    }
}
pub fn reading(ui: Ui, plain: bool) -> View {
    if ui.mode.get_untracked() == Mode::Read {
        return book::pages(ui, plain);
    }
    // Keep continuous scrolling in the side-by-side live preview.
    let content = computed(move || {
        ui.body.get();
        ui.tree.get();
        ui.data.with(|m| {
            let mut doc = parse(m.doc().map_or("", |d| d.text.as_str()), plain);
            if !plain && let Some(lib) = m.library() {
                crate::references::decorate_preview(lib, &mut doc.blocks);
            }
            doc
        })
    });
    use nsh_base::{TextViewPart as Part, TextViewParts};
    let sz = ui.read_size.get();
    let leading = ui.read_leading.get();
    let family = ui.font.get();
    let para = family.clone();
    let heading = family.clone();
    let theme = ui.read_theme.get();
    let paper = [
        PAPER,
        AdaptiveColor::rgb(0xf8f1e2, 0xf8f1e2),
        AdaptiveColor::rgb(0xe8f1eb, 0xe8f1eb),
        AdaptiveColor::rgb(0x23262b, 0x23262b),
    ][theme.min(3)];
    let ink = [
        BODY,
        AdaptiveColor::rgb(0x4b3f31, 0x4b3f31),
        AdaptiveColor::rgb(0x294639, 0x294639),
        AdaptiveColor::rgb(0xdcdde1, 0xdcdde1),
    ][theme.min(3)];
    let mut parts = TextViewParts::new()
        .part(Part::Root, move |v| {
            v.font_family(family.clone())
                .text_size(px(sz))
                .line_height(px(sz * leading))
                .text_color(ink)
                .letter_spacing(px(sz * 0.025))
                .gap(px(1.1 * sz))
        })
        .part(Part::Paragraph, move |v| {
            v.font_family(para.clone())
                .text_size(px(sz))
                .line_height(px(sz * leading))
                .text_color(ink)
                .letter_spacing(px(sz * 0.025))
        })
        .part(Part::Heading, move |v| {
            v.font_family(heading.clone())
                .text_color(ink)
                .font_weight(FontWeight(650))
                .letter_spacing(px(sz * 0.025))
        })
        .part(Part::Blockquote, move |v| {
            v.border_s(px(0.))
                .ps(px(sz))
                .text_color(ink.opacity(0.8))
                .mt(px(sz * 0.3))
        })
        .part(Part::List, move |v| v.gap(px(sz * 0.35)).pl(px(8.)));
    for (part, scale) in [
        (Part::Heading1, 1.8),
        (Part::Heading2, 1.35),
        (Part::Heading3, 1.17),
        (Part::Heading4, 1.),
    ] {
        parts = parts.part(part, move |v| {
            v.text_size(px(sz * scale))
                .line_height(px(sz * scale * 1.45))
                .mt(px(if scale == 1.8 {
                    0.
                } else {
                    sz * (scale * 1.8 - 1.1)
                }))
        });
    }
    provide_context(parts);
    let render = text_view()
        .component_ref(&ui.reader)
        .test_id("reader")
        .document(move || Some(content.get()))
        .selectable(true)
        .code_block_actions(vec![TextViewCodeAction::new("copy").with_label("复制")])
        .render_image(move |image: &InContext<Image, TextViewImageContext>| {
            picture(ui, &image.0.src, &image.0.alt)
        })
        .on_link_press(move |e: &TextViewLinkPressEvent| ui.follow_rendered(&e.url))
        .on_selection_change(move |e: &TextViewSelectionEvent| {
            if !e.dragging {
                ui.selected
                    .replace((e.text.to_string(), e.start.unwrap_or_default()));
                ui.selection_rect
                    .set(e.page_bounds.filter(|_| !e.text.is_empty()).map(|bounds| {
                        (
                            bounds.origin.x.0 + bounds.size.width.0 / 2.,
                            bounds.origin.y.0,
                        )
                    }));
            }
        })
        .search_matches(move || {
            ui.notes.get();
            let text = content.get().plain_text();
            ui.reading()
                .marks
                .iter()
                .filter(|m| !m.bookmark)
                .filter_map(|m| locate(&text, m))
                .collect::<Vec<_>>()
        });
    view()
        .flex_1()
        .min_w(px(0.))
        .bg(paper)
        .border_l_1()
        .border_color(RULE)
        .child(
            scroll().flex_1().child(
                view()
                    .w_full()
                    .items_center()
                    .px(move || px((ui.center_width.get() * 0.06).clamp(21., 57.)))
                    .pt(move || px((ui.center_width.get() * 0.05).clamp(22., 52.)))
                    .pb(move || px(window().height.0 * 0.2))
                    .child(
                        view()
                            .max_w(move || px(ui.read_width.get()))
                            .w_full()
                            .child(render)
                            .when(!plain && !ui.in_book, |v| {
                                v.child(crate::references::preview(ui))
                            }),
                    ),
            ),
        )
}

pub fn locate(text: &str, m: &Mark) -> Option<TextViewRange> {
    if m.quote.is_empty() {
        return None;
    }
    let mut found = text.match_indices(&m.quote);
    let first = found.next()?.0;
    let start = if found.next().is_none() {
        text[..first].encode_utf16().count() as u32
    } else {
        // Repeated quotes are safe to highlight only at the original offset.
        let mut pos = 0;
        let (byte, _) = text.char_indices().find(|(_, ch)| {
            if pos == m.start {
                return true;
            }
            pos += ch.len_utf16() as u32;
            false
        })?;
        if !text[byte..].starts_with(&m.quote) {
            return None;
        }
        m.start
    };
    Some(TextViewRange::new(
        start,
        start + m.quote.encode_utf16().count() as u32,
    ))
}

#[derive(Clone, Copy)]
pub struct WritingState {
    pub mode: Mode,
    pub panel: Panel,
    pub left: bool,
    pub outline: bool,
}

impl Ui {
    pub fn toggle_read(self) {
        if !self.data.with(|m| model::markdown(m.path())) {
            return;
        }
        self.selection_rect.set(None);
        self.selected.replace(Default::default());
        self.sheet.set(Sheet::None);
        self.finding.set(false);
        self.quiet.set(false);
        if self.mode.get_untracked() != Mode::Read {
            self.writing.replace(Some(WritingState {
                mode: self.mode.get_untracked(),
                panel: self.panel.get_untracked(),
                left: self.left.get_untracked(),
                outline: self.outline.get_untracked(),
            }));
            self.spread.set(Default::default());
            self.mode.set(Mode::Read);
            self.left.set(false);
            self.panel.set(Panel::None);
        } else {
            let state = self.writing.replace(None).unwrap_or(WritingState {
                mode: Mode::Write,
                panel: Panel::None,
                left: true,
                outline: false,
            });
            self.mode.set(state.mode);
            self.left.set(state.left);
            self.outline.set(state.outline);
            self.panel.set(state.panel);
            if let Some(api) = self.edit() {
                api.focus()
            }
        }
    }
    pub fn read_heading(self, line: usize) {
        let at = self.with_text(|s| book::heading_position(s, line));
        self.reveal_text(at);
    }
    pub fn follow(self, url: String) {
        if let Ok(uri) = reqwest::Url::parse(&url) {
            if matches!(uri.scheme(), "http" | "https" | "mailto") {
                self.task(async move {
                    if !open_url(url).await {
                        return Err("打开链接失败".into());
                    }
                    Ok(())
                });
            } else {
                self.message("不支持该链接")
            }
            return;
        }
        if self.repair_article(&url, None) {
            return;
        }
        let found = self.with_volume(|volume| {
            let l = volume?;
            let path = if url.starts_with('#') {
                l.active.clone()
            } else {
                model::relative_link(&l.active, &url)?
            };
            let doc = l.docs.get(&path)?;
            let line = l
                .references
                .heading_start(&path, &url)
                .map(|start| doc.text[..start].bytes().filter(|b| *b == b'\n').count())
                .or_else(|| {
                    url.split_once('#').and_then(|(_, fragment)| {
                        let heading = percent_encoding::percent_decode_str(fragment)
                            .decode_utf8()
                            .ok()?;
                        doc.text.lines().position(|s| {
                            s.starts_with('#')
                                && s.trim_start_matches('#')
                                    .trim()
                                    .to_lowercase()
                                    .replace(' ', "-")
                                    == heading.to_lowercase()
                        })
                    })
                });
            Some((l.id.clone(), path, line))
        });
        if let Some((id, path, line)) = found {
            if !self.in_book {
                self.select(&id, Some(&path));
            }
            if let Some(line) = line {
                // Following a link can mount a different document and text host.
                let destination = self.file.get_untracked();
                self.task(async move {
                    next_frame().await;
                    if destination == self.file.get_untracked() {
                        if self.mode.get_untracked() == Mode::Read {
                            self.read_heading(line)
                        } else {
                            self.with_editor(|api| api.go_to_line(line as u32))
                        }
                    }
                    Ok(())
                });
            }
        } else {
            self.message("未找到项目内的目标文稿")
        }
    }
    pub fn reading(self) -> Reading {
        let key = self.reading_key();
        self.data
            .with(|m| m.prefs.reading.get(&key).cloned().unwrap_or_default())
    }
    pub fn change_reading(self, change: impl FnOnce(&mut Reading)) {
        let key = self.reading_key();
        self.data
            .with(|m| change(m.prefs.reading.entry(key).or_default()));
        self.persist_later();
    }
    pub fn mark(self, bookmark: bool, thought: bool) {
        let (mut quote, mut start) = self.selected.get();
        if !bookmark && quote.trim().is_empty() {
            self.message("请先选中一段文字");
            return;
        }
        let file = self.file.get_untracked();
        let page = self.page.get_untracked().0;
        if bookmark {
            if page > 0 {
                quote = format!("第 {page} 页")
            } else {
                let position = self.spread.get_untracked();
                start = position.start;
                quote = format!(
                    "第 {} 页 · {:.0}%",
                    position.number,
                    position.progress() * 100.
                );
            }
        }
        self.task(async move {
            let note = if thought {
                let Some(text) = ask("写想法", "记录会保存在本机，不修改原文。", "").await?
                else {
                    return Ok(());
                };
                text
            } else {
                String::new()
            };
            if file != self.file.get_untracked() {
                return Err("文稿已切换".into());
            }
            self.add_mark(Mark {
                quote,
                start,
                page,
                offset: 0.,
                thought: note,
                bookmark,
            });
            Ok(())
        })
    }
    pub fn add_mark(self, mark: Mark) {
        self.change_reading(|r| r.marks.push(mark));
        self.persist();
        self.notes.update(|n| *n += 1);
        self.message("已加入阅读笔记");
    }
    pub fn jump(self, mark: &Mark) {
        if mark.page > 0 {
            self.pdf.command("page", serde_json::json!(mark.page))
        } else if mark.bookmark {
            self.reveal_text(if mark.offset > 0. && mark.start == 0 {
                self.legacy_anchor(mark.offset)
            } else {
                mark.start
            });
        } else {
            let txt = model::ext(&self.volume_path()) == "txt";
            let plain = self.with_text(|s| book::plain_text(s, txt));
            if let Some(range) = locate(&plain, mark) {
                self.reveal_text(range.start)
            } else {
                self.message("原文有变化，暂时无法定位")
            }
        }
    }
    // The old scroll reader only stored pixels. Estimate its first visible
    // word once, then use exact text positions for subsequent sessions.
    pub fn legacy_anchor(self, offset: f32) -> u32 {
        let size = self.read_size.get_untracked();
        (offset / (size * self.read_leading.get_untracked())
            * (self.read_width.get_untracked() / size)) as u32
    }
}
pub fn notes(ui: Ui) -> View {
    view()
        .flex_1()
        .p(px(12.))
        .gap(px(10.))
        .child(
            action("导出 Markdown…", move || {
                let path = ui.volume_path();
                ui.export(
                    format!("{}-阅读笔记.md", model::filename(&path)),
                    ui.reading().export(&path).into_bytes(),
                )
            })
            .bg(WASH),
        )
        .child(scroll().flex_1().child(dynamic(move || {
            ui.notes.get();
            let marks = ui.reading().marks;
            let mut list = view().gap(px(10.));
            if marks.is_empty() {
                list = list.child(label("选中文字后，可以划线或写下想法。", 13., MUTED))
            }
            for (i, m) in marks.into_iter().enumerate() {
                let mut card = view()
                    .bg(PAPER)
                    .p(px(12.))
                    .rounded(px(9.))
                    .gap(px(8.))
                    .child(label(if m.bookmark { "书签" } else { "摘录" }, 11., ACCENT))
                    .child(label(&m.quote, 14., INK).number_of_lines(5));
                if !m.thought.is_empty() {
                    card = card.child(label(&m.thought, 13., MUTED))
                }
                let thought = m.thought.clone();
                list = list.child(
                    card.child(
                        row()
                            .child(action("定位", move || ui.jump(&m)))
                            .child(action("编辑", move || {
                                let thought = thought.clone();
                                let file = ui.file.get_untracked();
                                ui.task(async move {
                                    if let Some(value) = ask("编辑想法", "", &thought).await?
                                        && file == ui.file.get_untracked()
                                    {
                                        ui.change_reading(|r| {
                                            if let Some(m) = r.marks.get_mut(i) {
                                                m.thought = value
                                            }
                                        });
                                        ui.notes.update(|n| *n += 1);
                                    }
                                    Ok(())
                                })
                            }))
                            .child(action("删除", move || {
                                ui.change_reading(|r| {
                                    if i < r.marks.len() {
                                        r.marks.remove(i);
                                    }
                                });
                                ui.notes.update(|n| *n += 1);
                            })),
                    ),
                );
            }
            list
        })))
}

fn slider(
    caption: &'static str,
    value: impl Fn() -> f32 + 'static,
    commit: impl Fn(f32) + 'static,
) -> View {
    use nsh_base::SliderValue;
    view().w(px(171.)).mx(px(5.)).child(
        nsh_base::slider()
            .accessibility_label(caption)
            .value(move || Some(SliderValue::Single((value().clamp(0., 1.) * 100.) as f64)))
            .track_class("h-6 justify-center")
            .indicator_class("h-1 bg-[#e1e2e9] rounded-full")
            .range_class("bg-[#735ce5] rounded-full")
            .thumb_class("size-3 rounded-full bg-[#6551d7] hover:bg-[#735ce5] focus-visible:ring-2")
            .on_change_end(move |v: &SliderValue| commit(v.start() as f32 / 100.)),
    )
}
pub fn selection(ui: Ui) -> Option<View> {
    let (x, y) = ui.selection_rect.get()?;
    if ui.settings.get() || ui.mode.get() != Mode::Read || ui.sheet.get() != Sheet::None {
        return None;
    }
    Some(
        row()
            .absolute()
            .left(px((x - 167.).clamp(8., (window().width.0 - 340.).max(8.))))
            .top(px((y - 52.).max(57.)))
            .h(px(42.))
            .p(px(6.))
            .bg(PAPER)
            .border_1()
            .border_color(EDGE)
            .rounded(px(11.))
            .shadow_lg()
            .child(
                btn(move || {
                    ui.mark(false, false);
                    ui.selection_rect.set(None)
                })
                .size(px(29.))
                .child(icon("Highlighter", 16., PURPLE))
                .label("划线")
                .test_id("underline-selection"),
            )
            .child(
                btn(move || {
                    ui.mark(false, true);
                    ui.selection_rect.set(None)
                })
                .gap(px(5.))
                .px(px(8.))
                .h_full()
                .child(icon("PenLine", 15., ICON))
                .child(label("写想法", 13., INK)),
            )
            .child(tool("Copy", "复制摘录", move || {
                drop(set_clipboard_text(ui.selected.get().0));
                ui.selection_rect.set(None)
            }))
            .child(
                tool("Sparkles", "提问", move || {
                    ui.ask_agent();
                    ui.selection_rect.set(None)
                })
                .w(px(30.)),
            ),
    )
}
pub fn note_tools(ui: Ui) -> View {
    row()
        .gap(px(2.))
        .child(
            btn(move || ui.toggle(Panel::Notes))
                .test_id("reading-notes")
                .label("阅读笔记")
                .h(px(30.))
                .px(px(9.))
                .gap(px(6.))
                .child(icon("BookMarked", 16., ICON))
                .child(
                    text(move || {
                        ui.notes.get();
                        if ui.center_width.get() < 520. {
                            return String::new();
                        }
                        let n = ui.reading().marks.len();
                        if n == 0 {
                            "笔记".into()
                        } else {
                            format!("笔记 {n}")
                        }
                    })
                    .text_size(px(13.))
                    .text_color(ICON),
                ),
        )
        .child(dynamic(move || {
            ui.notes.get();
            let page = ui.page.get().0;
            let spread = ui.spread.get();
            let bookmark = ui.reading().marks.iter().position(|m| {
                m.bookmark
                    && m.page == page
                    && (page > 0
                        || spread.contains(if m.offset > 0. && m.start == 0 {
                            ui.legacy_anchor(m.offset)
                        } else {
                            m.start
                        }))
            });
            tool(
                if bookmark.is_some() {
                    "BookmarkCheck"
                } else {
                    "Bookmark"
                },
                "书签",
                move || {
                    if let Some(i) = bookmark {
                        ui.change_reading(|r| {
                            if i < r.marks.len() {
                                r.marks.remove(i);
                            }
                        });
                        ui.notes.update(|v| *v += 1)
                    } else {
                        ui.mark(true, false)
                    }
                },
            )
            .test_id("reading-bookmark")
        }))
}
pub fn pdf_bar(ui: Ui) -> View {
    let step = move |name, title, cmd: &'static str| {
        tool(name, title, move || {
            ui.pdf.command(cmd, serde_json::Value::Null)
        })
    };
    let band = row()
        .h(px(48.))
        .px(px(14.))
        .gap(px(5.))
        .border_t_1()
        .border_color(EDGE)
        .child(note_tools(ui))
        .child(view().flex_1())
        .child(step("ChevronLeft", "上一页", "prev"))
        .child(
            nsh_base::input()
                .value(move || ui.page.get().0.to_string())
                .w(px(44.))
                .h(px(27.))
                .text_center()
                .rounded(px(6.))
                .border_1()
                .border_color(RULE)
                .on_submit(move |v: &str| {
                    if let Ok(n) = v.parse::<usize>() {
                        ui.pdf.command("page", serde_json::json!(n))
                    }
                }),
        )
        .child(
            text(move || format!("/ {}", ui.page.get().1))
                .text_size(px(12.))
                .text_color(MUTED),
        )
        .child(step("ChevronRight", "下一页", "next"))
        .child(view().flex_1())
        .child(step("Minus", "缩小", "out"))
        .child(
            btn(move || ui.pdf.command("fit", serde_json::Value::Null)).child(label(
                "适应窗口",
                12.,
                MUTED,
            )),
        )
        .child(step("Plus", "放大", "in"));
    band.child(tool("Maximize", "专注阅读", move || {
        ui.left.update(|l| *l = !*l);
        ui.panel.set(Panel::None)
    }))
}
fn persist_style(ui: Ui) {
    ui.data.with(|m| {
        m.prefs.read_size = ui.read_size.get_untracked();
        m.prefs.read_leading = ui.read_leading.get_untracked();
        m.prefs.read_width = ui.read_width.get_untracked();
        m.prefs.read_columns = ui.read_columns.get_untracked();
        m.prefs.read_theme = ui.read_theme.get_untracked()
    });
    ui.persist_later()
}
pub fn styles(ui: Ui) -> View {
    let mut panel = view()
        .absolute()
        .right(move || {
            px(14.
                + if ui.panel.get() != Panel::None {
                    ui.chat_width.get()
                } else {
                    0.
                })
        })
        .top(px(53.))
        .w(px(300.))
        .bg(PAPER)
        .rounded(px(14.))
        .shadow_lg()
        .border_1()
        .border_color(RULE)
        .p(px(16.))
        .gap(px(12.));
    panel = panel.child(
        row()
            .child(label("排版", 13., TEXT))
            .child(view().flex_1())
            .children(
                ["自动", "单栏", "双栏"]
                    .into_iter()
                    .enumerate()
                    .map(|(n, name)| {
                        action(name, move || {
                            ui.read_columns.set(n);
                            persist_style(ui)
                        })
                        .test_id(&format!("columns-{n}"))
                        .style_when(move || ui.read_columns.get() == n, |v| v.bg(WASH))
                    }),
            ),
    );
    for (caption, field, lo, hi) in [
        ("字号", ui.read_size, 14., 32.),
        ("行距", ui.read_leading, 1.3, 2.5),
        ("栏宽", ui.read_width, 430., 950.),
    ] {
        panel = panel.child(
            row()
                .child(label(caption, 13., TEXT))
                .child(slider(
                    caption,
                    move || (field.get() - lo) / (hi - lo),
                    move |v| {
                        let step = if hi < 3. { 0.05 } else { 1. };
                        field.set(((lo + v * (hi - lo)) / step).round() * step);
                        persist_style(ui)
                    },
                ))
                .child(
                    text(move || {
                        if hi < 3. {
                            format!("{:.2}", field.get())
                        } else {
                            format!("{:.0}", field.get())
                        }
                    })
                    .text_size(px(12.))
                    .text_color(MUTED),
                ),
        );
    }
    panel = panel.child(
        row()
            .child(label("进度", 13., TEXT))
            .child(slider(
                "进度",
                move || ui.spread.with(|s| s.progress()),
                move |v| ui.reveal_text((v * ui.spread.get_untracked().length as f32) as u32),
            ))
            .child(
                text(move || format!("{:.0}%", 100. * ui.spread.with(|s| s.progress())))
                    .text_size(px(12.))
                    .text_color(MUTED),
            ),
    );

    panel.child(
        row()
            .child(label("背景", 13., TEXT))
            .child(view().flex_1())
            .children(
                ["自动", "纸张", "护眼", "夜间"]
                    .into_iter()
                    .enumerate()
                    .map(|(i, s)| {
                        action(s, move || {
                            ui.read_theme.set(i);
                            persist_style(ui)
                        })
                        .style_when(move || ui.read_theme.get() == i, |s| s.bg(WASH))
                    }),
            ),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn highlights_follow_a_unique_excerpt_without_guessing_between_duplicates() {
        let mark = Mark {
            start: 4,
            quote: "纸屿".into(),
            ..Default::default()
        };
        assert_eq!(locate("☀纸屿 纸屿", &mark), Some(TextViewRange::new(4, 6)));
        assert_eq!(locate("🌊纸屿", &mark), Some(TextViewRange::new(2, 4)));
        assert_eq!(locate("🌊纸屿 纸屿", &mark), None);
        assert_eq!(locate("其他文字", &mark), None);
    }
}
