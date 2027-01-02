// The same three actions edit a new selection, a thought or a saved excerpt.
// The text view never receives the content of a private thought.
use crate::{
    model::{self, Mark, MarkStyle},
    sheets::{anchor, popup},
    ui::*,
    workspace::{Mode, Panel, Ui},
};
use nsh_base::input;
use nsh_core::prelude::*;
use serde_json::Value;
use std::rc::Rc;

const STYLES: [MarkStyle; 3] = [MarkStyle::Highlight, MarkStyle::Underline, MarkStyle::Wave];
impl MarkStyle {
    fn icon(self) -> &'static str {
        match self {
            Self::Highlight => "Highlighter",
            Self::Underline => "Underline",
            Self::Wave => "UnderlineWave",
        }
    }
    pub(super) fn tint(self) -> AdaptiveColor {
        match self {
            Self::Highlight => AdaptiveColor::rgb(0xb37508, 0xffca61),
            Self::Underline => AdaptiveColor::rgb(0x128473, 0x65d6bb),
            Self::Wave => PURPLE,
        }
    }
    fn id(self) -> &'static str {
        match self {
            Self::Highlight => "highlight",
            Self::Underline => "underline",
            Self::Wave => "wave",
        }
    }
}

fn style_tools(
    id: &str,
    current: impl Fn() -> Option<MarkStyle> + Copy + 'static,
    apply: impl Fn(MarkStyle) + 'static,
) -> View {
    let apply = Rc::new(apply);
    row().gap(px(2.)).children(STYLES.map(|style| {
        let apply = apply.clone();
        let tint = style.tint();
        btn(move || apply(style))
            .size(px(32.))
            .label(style.name())
            .test_id(&format!("{}-{id}", style.id()))
            .style_when(
                move || current() == Some(style),
                move |s| s.bg(tint.opacity(0.14)),
            )
            .hover(move |v| v.bg(tint.opacity(0.11)))
            .tooltip(
                label(style.name(), 12., PAPER)
                    .bg(INK)
                    .px(px(7.))
                    .py(px(4.))
                    .rounded(px(5.)),
            )
            .child(icon(style.icon(), 18., tint))
    }))
}

#[derive(Clone, PartialEq)]
struct Target {
    key: String,
    index: Option<usize>,
    mark: Mark,
}

impl Target {
    fn selection(ui: Ui) -> Option<Self> {
        let (quote, start) = ui.selected.get();
        if quote.trim().is_empty() {
            return None;
        }
        let key = ui.reading_key();
        let page = ui.page.get_untracked().0;
        let reading = ui.reading();
        let index = reading.excerpt(&quote, start, page).or_else(|| {
            // A unique passage may have moved since it was saved. Only
            // re-use it when the reader can locate the same occurrence.
            let candidate = reading
                .marks
                .iter()
                .position(|m| !m.bookmark && m.page == page && m.quote == quote)?;
            let old = &reading.marks[candidate];
            let found = if page == 0 {
                let plain = model::ext(&ui.volume_path()) == "txt";
                ui.with_text(|raw| super::locate(&crate::book::plain_text(raw, plain), old))
            } else {
                super::locate(&ui.page_text.get(), old)
            };
            found.filter(|r| r.start == start).map(|_| candidate)
        });
        let mark = index.map(|i| reading.marks[i].clone()).unwrap_or(Mark {
            start,
            quote,
            page,
            style: Some(MarkStyle::Highlight),
            ..Default::default()
        });
        Some(Self { key, index, mark })
    }

    fn save(&self, ui: Ui, next: Option<Mark>) {
        ui.sheet.set(Sheet::None);
        if ui.reading_key() != self.key || ui.mode.get_untracked() != Mode::Read {
            ui.message("文稿已切换，请重新选择摘录");
            return;
        }
        let mut changed = false;
        let deleted = next.is_none();
        ui.change_reading(|r| {
            if let Some(index) = self.index {
                changed = r.update_mark(index, &self.mark, next);
            } else if let Some(m) = next {
                if r.excerpt(&m.quote, m.start, m.page).is_none() {
                    r.marks.push(m);
                    changed = true;
                }
            }
        });
        if !changed {
            ui.message("笔记已变化，请重新选择");
            return;
        }
        ui.persist();
        ui.notes.update(|n| *n += 1);
        clear_selection(ui);
        if deleted {
            ui.message("已删除笔记");
        } else if self.index.is_none() && ui.panel.get_untracked() != Panel::Notes {
            ui.message("已加入阅读笔记");
        }
    }

    fn set_style(&self, ui: Ui, style: MarkStyle) {
        self.save(
            ui,
            Some(Mark {
                style: Some(style),
                ..self.mark.clone()
            }),
        );
    }
}

fn clear_selection(ui: Ui) {
    ui.selected.replace(Default::default());
    ui.selection_rect.set(None);
    if ui.page.get_untracked().0 > 0 {
        ui.pdf.command("clearSelection", Value::Null)
    } else {
        ui.book.command("clearSelection", Value::Null)
    }
}

#[cfg(feature = "smoke")]
impl Ui {
    pub fn mark_excerpt(self, style: MarkStyle) {
        if let Some(target) = Target::selection(self) {
            target.set_style(self, style);
        } else {
            self.message("请先选中一段文字");
        }
    }
}

fn copy(ui: Ui, text: String) {
    ui.task(async move {
        if matches!(set_clipboard_text(text).await, ClipboardWrite::Failed) {
            return Err("复制失败，请重新选择摘录".into());
        }
        ui.message("已复制摘录");
        Ok(())
    })
}

#[derive(Clone, Copy, PartialEq)]
enum Action {
    Menu,
    Edit,
    Delete,
}

#[derive(Clone, PartialEq)]
pub struct Popup {
    target: Rc<Target>,
    x: f32,
    y: f32,
    action: Action,
    from_selection: bool,
}
impl Popup {
    fn show(&self, ui: Ui, action: Action) {
        ui.sheet.set(Sheet::Annotation(Self {
            action,
            ..self.clone()
        }))
    }
}

pub fn selection(ui: Ui) -> Option<View> {
    let (x, top, bottom) = ui.selection_rect.get()?;
    if ui.settings.get() || ui.mode.get() != Mode::Read || ui.sheet.get() != Sheet::None {
        return None;
    }
    let target = Rc::new(Target::selection(ui)?);
    let active = target.index.map(|_| target.mark.appearance());
    let editing = !target.mark.thought.is_empty();
    let quote = target.mark.quote.clone();
    let apply = target.clone();
    let popup = Popup {
        target,
        x,
        y: bottom + 8.,
        action: Action::Edit,
        from_selection: true,
    };
    const WIDTH: f32 = 228.;
    const HEIGHT: f32 = 44.;
    let win = window();
    let above = top - HEIGHT - 8.;
    let below = bottom + 8.;
    let y = if above >= 8. || below + HEIGHT + 8. > win.height.0 {
        above.max(6.)
    } else {
        below
    };
    Some(
        row()
            .absolute()
            .test_id("excerpt-toolbar")
            .left(px(
                (x - WIDTH / 2.).clamp(8., (win.width.0 - WIDTH - 8.).max(8.))
            ))
            .top(px(y))
            .w(px(WIDTH))
            .h(px(HEIGHT))
            .p(px(5.))
            .gap(px(16.))
            .bg(PAPER)
            .border_1()
            .border_color(EDGE)
            .rounded(px(13.))
            .shadow_lg()
            .child(style_tools(
                "selection",
                move || active,
                move |style| apply.set_style(ui, style),
            ))
            .child(
                row()
                    .gap(px(2.))
                    .child(
                        tool(
                            "PenLine",
                            if editing { "编辑想法" } else { "写想法" },
                            move || {
                                popup.show(ui, Action::Edit);
                            },
                        )
                        .test_id("thought-selection")
                        .size(px(32.)),
                    )
                    .child(
                        tool("Copy", "复制摘录", move || {
                            copy(ui, quote.clone());
                            clear_selection(ui);
                        })
                        .test_id("copy-selection")
                        .size(px(32.)),
                    )
                    .child(
                        tool("Sparkles", "提问", move || {
                            ui.ask_agent();
                            ui.selection_rect.set(None);
                        })
                        .test_id("ask-selection")
                        .size(px(32.)),
                    ),
            ),
    )
}

#[derive(Clone, Copy, PartialEq)]
enum Filter {
    All,
    Excerpts,
    Thoughts,
    Bookmarks,
}
impl Filter {
    fn matches(self, m: &Mark) -> bool {
        match self {
            Self::All => true,
            Self::Excerpts => !m.bookmark,
            Self::Thoughts => !m.thought.is_empty(),
            Self::Bookmarks => m.bookmark,
        }
    }
    fn empty(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::All => (
                "NotebookPen",
                "还没有阅读笔记",
                "选中书页上的文字，标记喜欢的句子或写下想法。",
            ),
            Self::Excerpts => (
                "Highlighter",
                "还没有摘录",
                "选中文字，用荧光笔、下划线或波浪线标记。",
            ),
            Self::Thoughts => (
                "PenLine",
                "还没有想法",
                "选中文字后点笔形图标，记下此刻的想法。",
            ),
            Self::Bookmarks => (
                "Bookmark",
                "还没有书签",
                "点阅读工具栏中的书签，记住读到的位置。",
            ),
        }
    }
}

fn note_row(ui: Ui, key: &str, index: usize, mark: Mark) -> View {
    let (pic, caption, tint) = if mark.bookmark {
        ("Bookmark", "书签", PURPLE)
    } else {
        let style = mark.appearance();
        (style.icon(), style.name(), style.tint())
    };
    let target = Rc::new(Target {
        key: key.to_owned(),
        index: Some(index),
        mark,
    });
    let mark = &target.mark;
    let location = if mark.bookmark {
        String::new()
    } else if mark.page > 0 {
        format!("第 {} 页", mark.page)
    } else {
        let len = ui.spread.get_untracked().length;
        if len > 0 {
            format!("{:.0}%", 100. * (mark.start.min(len) as f64) / (len as f64))
        } else {
            String::new()
        }
    };
    let more = target.clone();
    let jump = target.clone();
    let mut content = view().gap(px(8.)).w_full().child(
        label(&mark.quote, 16., INK)
            .font_family(ui.font.get())
            .line_height(px(25.))
            .number_of_lines(5),
    );
    if !mark.thought.is_empty() {
        content = content.child(
            row()
                .gap(px(7.))
                .items_start()
                .child(icon("PenLine", 14., MUTED).mt(px(3.)))
                .child(
                    label(&mark.thought, 13., TEXT)
                        .line_height(px(21.))
                        .flex_1(),
                ),
        );
    }
    view()
        .px(px(10.))
        .py(px(10.))
        .rounded(px(10.))
        .hover(|v| v.bg(SOFT))
        .child(
            row()
                .gap(px(6.))
                .h(px(26.))
                .child(icon(pic, 15., tint))
                .child(label(caption, 12., tint).font_weight(FontWeight::MEDIUM))
                .when(!location.is_empty(), |v| {
                    v.child(label("·", 12., DIM))
                        .child(label(location, 12., MUTED))
                })
                .child(view().flex_1())
                .child(
                    view()
                        .size(px(28.))
                        .rounded(px(7.))
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .label("更多操作")
                        .role(AccessibilityRole::Button)
                        .test_id(&format!("note-more-{index}"))
                        .hover(|v| v.bg(HOVER))
                        .on_press(move |event: &PressEvent| {
                            let p = event.page_position;
                            ui.sheet.set(Sheet::Annotation(Popup {
                                target: more.clone(),
                                action: Action::Menu,
                                from_selection: false,
                                x: p.x.0,
                                y: p.y.0 + 12.,
                            }));
                        })
                        .child(icon("Ellipsis", 17., ICON)),
                ),
        )
        .child(
            view()
                .pt(px(4.))
                .pb(px(3.))
                .cursor_pointer()
                .role(AccessibilityRole::Button)
                .test_id(&format!("note-jump-{index}"))
                .label("定位原文")
                .on_press(move || ui.jump(&jump.mark))
                .child(content),
        )
}

pub fn notes(ui: Ui) -> View {
    let filter = signal(Filter::All);
    let list = element_ref();
    let title = row()
        .h(px(57.))
        .px(px(16.))
        .gap(px(6.))
        .child(icon("NotebookPen", 17., PURPLE))
        .child(label("阅读笔记", 15., INK).font_weight(FontWeight::SEMIBOLD))
        .child(
            text(move || {
                ui.notes.get();
                ui.reading().marks.len().to_string()
            })
            .text_size(px(12.5))
            .text_color(MUTED),
        )
        .child(view().flex_1())
        .child(
            tool("Download", "导出 Markdown", move || {
                let path = ui.volume_path();
                ui.export(
                    format!("{}-阅读笔记.md", model::filename(&path)),
                    ui.reading().export(&path).into_bytes(),
                );
            })
            .test_id("notes-export"),
        )
        .child(tool("X", "收起笔记", move || ui.panel.set(Panel::None)).test_id("notes-close"));
    let filters = row()
        .mx(px(14.))
        .gap(px(2.))
        .p(px(3.))
        .rounded(px(9.))
        .bg(SOFT)
        .children(
            [
                (Filter::All, "全部", "all"),
                (Filter::Excerpts, "摘录", "excerpts"),
                (Filter::Thoughts, "想法", "thoughts"),
                (Filter::Bookmarks, "书签", "bookmarks"),
            ]
            .map(|(f, name, id)| {
                let active = move || filter.get() == f;
                btn(move || {
                    filter.set(f);
                    list.scroll_to_offset(px(0.), false);
                })
                .test_id(&format!("notes-{id}"))
                .label(name)
                .h(px(29.))
                .flex_1()
                .rounded(px(7.))
                .style_when(active, |v| v.bg(PAPER).shadow_sm())
                .child(
                    label(name, 13., TEXT)
                        .text_color(move || if active() { PURPLE } else { ICON })
                        .font_weight(FontWeight::MEDIUM),
                )
            }),
        );
    view()
        .size_full()
        .bg(PAPER)
        .child(title)
        .child(filters)
        .child(
            scroll()
                .element_ref(&list)
                .mt(px(10.))
                .flex_1()
                .child(dynamic(move || {
                    ui.notes.get();
                    let key = ui.reading_key();
                    let filter = filter.get();
                    let mut result = view().px(px(8.)).pb(px(16.)).gap(px(3.));
                    let mut empty = true;
                    for (i, m) in ui
                        .reading()
                        .marks
                        .into_iter()
                        .enumerate()
                        .filter(|(_, m)| filter.matches(m))
                    {
                        if !empty {
                            result = result.child(view().mx(px(11.)).h(px(1.)).bg(EDGE));
                        }
                        result = result.child(note_row(ui, &key, i, m));
                        empty = false;
                    }
                    if empty {
                        let (pic, title, tip) = filter.empty();
                        result = result.child(
                            view()
                                .items_center()
                                .pt(px(70.))
                                .px(px(24.))
                                .gap(px(10.))
                                .child(
                                    view()
                                        .size(px(44.))
                                        .rounded(px(15.))
                                        .items_center()
                                        .justify_center()
                                        .bg(TINT)
                                        .child(icon(pic, 22., PURPLE)),
                                )
                                .child(label(title, 15., INK).font_weight(FontWeight::MEDIUM))
                                .child(
                                    label(tip, 13., MUTED)
                                        .text_center()
                                        .line_height(px(21.))
                                        .max_w(px(210.)),
                                ),
                        );
                    }
                    result
                })),
        )
}

fn item(
    icon_name: &'static str,
    title: &str,
    id: &str,
    tint: AdaptiveColor,
    action: impl Fn() + 'static,
) -> View {
    btn(action)
        .test_id(id)
        .label(title.to_owned())
        .justify_start()
        .px(px(11.))
        .gap(px(10.))
        .h(px(34.))
        .w_full()
        .child(icon(icon_name, 16., tint))
        .child(label(title, 13.5, tint))
}

pub fn popup_view(ui: Ui, p: Popup) -> View {
    let from_selection = p.from_selection;
    let x = p.x;
    let y = p.y;
    let t = p.target.clone();
    let m = &t.mark;
    let edit_title = if m.thought.is_empty() {
        "写想法"
    } else {
        "编辑想法"
    };
    let close = move || ui.sheet.set(Sheet::None);
    let (panel, width, height) = match p.action {
        Action::Menu => {
            let mut menu = popup(202.).test_id("note-actions");
            if !m.bookmark {
                let style = m.appearance();
                let apply = t.clone();
                menu = menu
                    .child(
                        row()
                            .h(px(44.))
                            .px(px(10.))
                            .justify_between()
                            .child(label("标记", 12., MUTED))
                            .child(style_tools(
                                "note",
                                move || Some(style),
                                move |style| apply.set_style(ui, style),
                            )),
                    )
                    .child(view().h(px(1.)).mx(px(8.)).my(px(4.)).bg(EDGE));
            }
            let edit = p.clone();
            menu = menu.child(item("PenLine", edit_title, "note-edit", TEXT, move || {
                edit.show(ui, Action::Edit)
            }));
            if !m.bookmark {
                let quote = m.quote.clone();
                menu = menu.child(item("Copy", "复制摘录", "note-copy", TEXT, move || {
                    close();
                    copy(ui, quote.clone());
                }));
            }
            let jump = t.clone();
            let delete = if m.bookmark {
                "删除书签"
            } else {
                "删除摘录"
            };
            menu = menu
                .child(item(
                    "TextSearch",
                    "定位原文",
                    "note-locate",
                    TEXT,
                    move || {
                        close();
                        ui.jump(&jump.mark)
                    },
                ))
                .child(view().h(px(1.)).mx(px(8.)).my(px(4.)).bg(EDGE))
                .child(item(
                    "Trash2",
                    delete,
                    "note-delete",
                    AdaptiveColor::rgb(0xc34b53, 0xff929a),
                    move || p.show(ui, Action::Delete),
                ));
            (menu, 202., if m.bookmark { 124. } else { 210. })
        }
        Action::Edit => {
            let style = signal(m.appearance());
            let draft = signal(m.thought.clone());
            let empty = signal(false);
            let save = t.clone();
            let content = popup(336.)
                .p(px(14.))
                .gap(px(10.))
                .test_id("thought-editor")
                .child(
                    row()
                        .child(
                            label(edit_title, 15., INK)
                                .flex_1()
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                        .when(!m.bookmark, |v| {
                            v.child(style_tools(
                                "thought",
                                move || Some(style.get()),
                                move |s| style.set(s),
                            ))
                        }),
                )
                .child(
                    label(&m.quote, 14., ICON)
                        .font_family(ui.font.get())
                        .line_height(px(21.))
                        .number_of_lines(2),
                )
                .child(
                    input()
                        .test_id("thought-text")
                        .auto_focus(true)
                        .multiline(true)
                        .value(draft)
                        .on_change(move |s: &str| {
                            draft.set(s.to_owned());
                            empty.set(false)
                        })
                        .placeholder("写下此刻的想法…")
                        .h(px(102.))
                        .p(px(10.))
                        .text_size(px(14.))
                        .text_color(BODY)
                        .line_height(px(22.))
                        .bg(SOFT)
                        .border_1()
                        .border_color(EDGE)
                        .rounded(px(8.)),
                )
                .child(
                    row()
                        .child(
                            text(move || {
                                if empty.get() {
                                    "请填写想法"
                                } else {
                                    "仅保存在本机"
                                }
                            })
                            .text_size(px(12.))
                            .text_color(move || if empty.get() { WARN } else { MUTED })
                            .flex_1(),
                        )
                        .child(action("取消", close).test_id("thought-cancel"))
                        .child(
                            primary("保存", move || {
                                let text = draft.get_untracked();
                                if text.trim().is_empty() && save.mark.thought.is_empty() {
                                    empty.set(true);
                                    return;
                                }
                                let mut new = save.mark.clone();
                                new.thought = text.trim().to_owned();
                                if !new.bookmark {
                                    new.style = Some(style.get_untracked())
                                }
                                save.save(ui, Some(new));
                            })
                            .test_id("thought-save"),
                        ),
                );
            (content, 336., 278.)
        }
        Action::Delete => {
            let remove = t.clone();
            let title = if m.bookmark {
                "删除书签？"
            } else {
                "删除摘录？"
            };
            let content = popup(280.)
                .p(px(14.))
                .gap(px(10.))
                .child(label(title, 15., INK).font_weight(FontWeight::SEMIBOLD))
                .child(
                    label(&m.quote, 13.5, TEXT)
                        .line_height(px(20.))
                        .number_of_lines(2),
                )
                .when(!m.thought.is_empty(), |v| {
                    v.child(label("这条笔记的想法也会一起删除。", 12., WARN))
                })
                .child(
                    row()
                        .justify_end()
                        .child(action("取消", close).test_id("delete-note-cancel"))
                        .child(
                            btn(move || remove.save(ui, None))
                                .test_id("delete-note-confirm")
                                .h(px(30.))
                                .px(px(13.))
                                .bg(AdaptiveColor::rgb(0xc34b53, 0xb34350))
                                .child(label("删除", 13., AdaptiveColor::rgb(0xffffff, 0xffffff))),
                        ),
                );
            (content, 280., 177.)
        }
    };
    let left = if from_selection {
        x - width / 2.
    } else {
        x - width + 18.
    };
    anchor(panel, left, y, width, height)
}
