use super::{CALLOUTS, Definition, Syntax, edit};
use crate::{
    reader,
    sheets::{anchor, popup},
    ui::*,
    workspace::{Mode, Ui},
};
use nsh_base::{
    TextViewImageContext, TextViewLinkPressEvent, input, text_view,
    text_view::{Alert, Document, Footnote, Image},
};
use nsh_core::prelude::*;
use serde_json::{Value, json};
use std::{ops::Range, rc::Rc};
use uuid::Uuid;

#[derive(Clone, PartialEq)]
pub enum Panel {
    Callout(Target, Option<Alert>),
    Note(Target, Option<Definition>, String),
    Read(u32, u32, Rc<Footnote>),
}

// Native selection changes while a popup has focus. Bind the operation to
// the original selection and draft version, never to a newly opened file.
#[derive(Clone, PartialEq)]
pub struct Target {
    file: (Uuid, u64),
    revision: u64,
    range: Range<usize>,
    typed: bool,
    x: u32,
    y: u32,
}

impl Target {
    fn apply(&self, ui: Ui, make: impl FnOnce(&str) -> Option<edit::Change>) {
        if ui.file.get_untracked() != Some(self.file)
            || ui.mode.get_untracked() == Mode::Read
            || ui.body.get_untracked() != self.revision
        {
            ui.message("原稿已变化，请重新选择要编辑的位置");
            return;
        }
        let payload = ui.with_text(|raw| {
            let change = make(raw)?;
            Some(json!({
                "revision":self.revision,
                "start":raw[..change.range.start].encode_utf16().count(),
                "length":raw[change.range].encode_utf16().count(),
                "text":change.text,
                "selection":change.selection,
            }))
        });
        ui.sheet.set(Sheet::None);
        if let Some(payload) = payload {
            ui.prose.command("applyExtension", payload);
        } else {
            ui.message("请先选中要高亮的正文");
            ui.prose.command("focus", Value::Null);
        }
    }
}

pub fn activate(ui: Ui, v: &Value) {
    let Some(file) = ui.file.get_untracked() else {
        return;
    };
    let revision = ui.body.get_untracked();
    if v["revision"] != revision || ui.mode.get_untracked() == Mode::Read {
        return;
    }
    let n = |key: &str| v[key].as_u64().unwrap_or_default() as usize;
    let Some(range) = ui.with_text(|s| edit::byte_range(s, n("start"), n("length"))) else {
        return;
    };
    let target = Target {
        file,
        revision,
        range,
        typed: v["typed"] == true,
        x: n("x") as u32,
        y: n("y") as u32,
    };
    let panel = match v["action"].as_str() {
        Some("highlight") => {
            target.apply(ui, |s| {
                Syntax::parse(s).highlight(s, target.range.clone(), target.typed)
            });
            return;
        }
        Some("callout") => {
            let mut target = target;
            let mut current = None;
            if !target.typed
                && let Some((r, kind)) = ui.with_text(|raw| {
                    Syntax::parse(raw)
                        .alerts
                        .into_iter()
                        .find(|(r, _)| r.contains(&target.range.start) && target.range.end <= r.end)
                })
            {
                target.range = r;
                current = Some(kind);
            }
            Panel::Callout(target, current)
        }
        Some("footnote") => {
            let index = n("number");
            if index == 0 {
                Panel::Note(target, None, String::new())
            } else {
                let Some((definition, body)) = ui.with_text(|s| {
                    let syntax = Syntax::parse(s);
                    let d = syntax.definition(index)?;
                    Some((d.clone(), d.content(s)))
                }) else {
                    return;
                };
                Panel::Note(target, Some(definition), body)
            }
        }
        _ => return,
    };
    ui.sheet.set(Sheet::Extension(panel));
}

pub fn show_note(ui: Ui, note: &Footnote, x: u32, y: u32) {
    ui.sheet
        .set(Sheet::Extension(Panel::Read(x, y, Rc::new(note.clone()))));
}

fn cancel(ui: Ui) {
    ui.sheet.set(Sheet::None);
    ui.prose.command("focus", Value::Null);
}

pub fn view_panel(ui: Ui, panel: Panel) -> View {
    match panel {
        Panel::Callout(target, current) => {
            let choose = |kind| {
                let t = target.clone();
                move || {
                    t.apply(ui, |raw| {
                        Some(edit::callout(
                            raw,
                            t.range.clone(),
                            t.typed,
                            current.is_some(),
                            kind,
                        ))
                    })
                }
            };
            let mut menu = popup(204.)
                .test_id("callout-menu")
                .child(label("提示块", 12., MUTED).p(px(8.)));
            for c in &CALLOUTS {
                let tint = AdaptiveColor::rgb(c.light, c.dark);
                menu = menu.child(
                    btn(choose(Some(c.kind)))
                        .test_id(&format!("callout-{}", c.name))
                        .h(px(35.))
                        .px(px(9.))
                        .gap(px(9.))
                        .w_full()
                        .child(icon(c.icon, 16., tint))
                        .child(
                            label(c.title, 14., INK)
                                .font_family(ui.font.get())
                                .font_weight(FontWeight::BOLD)
                                .flex_1(),
                        )
                        .child(label(c.name, 10.5, MUTED))
                        .when(current == Some(c.kind), |v| {
                            v.bg(SOFT).child(icon("Check", 14., tint))
                        }),
                );
            }
            if current.is_some() {
                menu = menu.child(action("还原为正文", choose(None)).test_id("callout-remove"));
            }
            anchor(menu, target.x as f32, target.y as f32, 204., 255.)
        }
        Panel::Note(target, definition, initial) => {
            let x = target.x as f32;
            let y = target.y as f32;
            let editing = definition.is_some();
            let draft = signal(initial);
            let empty = signal(false);
            let save = move || {
                let text = draft.get_untracked();
                if text.trim().is_empty() {
                    empty.set(true);
                    return;
                }
                target.apply(ui, |source| {
                    Some(match &definition {
                        Some(d) => edit::edit_note(source, d, &text, target.range.start),
                        None => {
                            edit::insert_note(source, target.range.clone(), target.typed, &text)
                        }
                    })
                });
            };
            let content = popup(344.)
                .p(px(14.))
                .gap(px(11.))
                .test_id("note-editor")
                .child(
                    row().child(icon("NotebookPen", 16., PURPLE)).child(
                        label(
                            if editing {
                                "编辑脚注"
                            } else {
                                "插入脚注"
                            },
                            14.,
                            INK,
                        )
                        .font_weight(FontWeight::SEMIBOLD),
                    ),
                )
                .child(
                    input()
                        .test_id("note-body")
                        .auto_focus(true)
                        .multiline(true)
                        .value(draft)
                        .on_change(move |s: &str| {
                            draft.set(s.to_owned());
                            empty.set(false);
                        })
                        .placeholder("输入注释，支持 Markdown…")
                        .h(px(110.))
                        .w_full()
                        .text_size(px(14.))
                        .line_height(px(22.))
                        .text_color(INK)
                        .p(px(9.))
                        .border_1()
                        .border_color(RULE)
                        .rounded(px(7.))
                        .bg(SOFT),
                )
                .child(
                    row()
                        .child(view().flex_1().child(dynamic(move || {
                            if empty.get() {
                                label("请填写注释", 12., WARN)
                            } else {
                                label(
                                    if editing {
                                        "同步修改所有引用"
                                    } else {
                                        "注释将写入文末"
                                    },
                                    12.,
                                    MUTED,
                                )
                            }
                        })))
                        .child(action("取消", move || cancel(ui)).test_id("note-cancel"))
                        .child(
                            primary(if editing { "保存" } else { "插入" }, save)
                                .test_id("note-save"),
                        ),
                );
            anchor(content, x, y, 344., 222.)
        }
        Panel::Read(x, y, note) => {
            use nsh_base::{TextViewPart as Part, TextViewParts};
            provide_context(
                TextViewParts::new()
                    .part(Part::Link, |v| v.text_color(PURPLE).underline())
                    .part(Part::Code, |v| v.text_color(PURPLE).bg(SOFT))
                    .part(Part::Paragraph, |v| {
                        v.text_color(BODY).text_size(px(14.)).line_height(px(23.))
                    }),
            );
            let doc = Document::new(note.children.clone());
            let body = text_view()
                .document(move || Some(doc.clone()))
                .selectable(true)
                .render_image(move |image: &InContext<Image, TextViewImageContext>| {
                    reader::picture(ui, &image.0.src, &image.0.alt)
                })
                .on_link_press(move |e: &TextViewLinkPressEvent| {
                    ui.sheet.set(Sheet::None);
                    ui.follow(e.url.to_string())
                });
            let content = popup(340.)
                .p(px(14.))
                .gap(px(8.))
                .test_id("note-reader")
                .child(
                    row()
                        .child(
                            label(format!("脚注 {}", note.index), 13., PURPLE)
                                .font_weight(FontWeight::SEMIBOLD)
                                .flex_1(),
                        )
                        .child(
                            tool("X", "关闭脚注", move || ui.sheet.set(Sheet::None))
                                .test_id("note-close"),
                        ),
                )
                .child(scroll().max_h(px(188.)).child(body));
            anchor(content, x as f32, y as f32, 340., 255.)
        }
    }
}
