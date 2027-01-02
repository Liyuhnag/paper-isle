use crate::shortcuts::Kind;
// TextKit is the NSH native component for live Markdown. Its attributed
// storage contains the actual Markdown, never a generated document format.
use crate::{
    editor, reader, table,
    ui::Sheet,
    workspace::{Mode, Ui},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use nsh_base::editor::*;
use nsh_core::prelude::*;
use pulldown_cmark::{Event as Md, Options, Parser, Tag};
use serde_json::{Value, json};
use std::rc::Rc;
use uuid::Uuid;

pub const NAME: &str = "paper.markdown";
// Map byte offsets to TextKit's UTF-16 ranges. In particular an emoji is two
// UTF-16 units but a four-byte UTF-8 sequence.
fn parse(body: &str) -> Value {
    parse_document(body, None)
}
fn parse_document(body: &str, lib: Option<&crate::model::Library>) -> Value {
    let mut styles = vec![];
    let mut cols = vec![0u32; body.len() + 1];
    let mut offset = 0;
    for (i, c) in body.char_indices() {
        cols[i] = offset;
        offset += c.len_utf16() as u32
    }
    cols[body.len()] = offset;
    for (event, range) in Parser::new_ext(
        body,
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS,
    )
    .into_offset_iter()
    {
        let raw = body[range.clone()].trim_end_matches('\n');
        let mut extra = Value::Null;
        let tag = match event {
            Md::Start(Tag::Strong) => "bold",
            Md::Start(Tag::Emphasis) => "italic",
            Md::Start(Tag::Strikethrough) => "strike",
            Md::Code(_) => {
                // Keep the Markdown in TextKit. Hide the whole backtick run
                // and, where applicable, one CommonMark padding space per side.
                let ticks = raw.bytes().take_while(|&b| b == b'`').count();
                let inner = &raw[ticks..raw.len() - ticks];
                let padded = inner.starts_with(' ')
                    && inner.ends_with(' ')
                    && inner.bytes().any(|b| b != b' ');
                extra = json!(ticks + usize::from(padded));
                "inline"
            }
            Md::Start(Tag::Heading { level, .. }) => {
                extra = json!(level as usize);
                "h"
            }
            Md::Start(Tag::Link { dest_url, .. }) => {
                extra = if let Some(state) =
                    lib.and_then(|l| l.references.status(&l.active, &dest_url))
                {
                    json!({"url":dest_url.as_ref(),"at":range.start,"broken":state!=crate::references::Status::Valid})
                } else {
                    json!(dest_url.as_ref())
                };
                "link"
            }
            Md::Start(Tag::Image { dest_url, .. }) => {
                extra = json!([
                    dest_url.as_ref(),
                    raw.strip_prefix("![")
                        .and_then(|s| s.split_once(']'))
                        .map(|v| v.0)
                        .unwrap_or("")
                ]);
                "image"
            }
            Md::Start(Tag::CodeBlock(_)) => "code",
            Md::Start(Tag::Table(_)) if table::block(0, raw).is_some() => {
                extra = json!(raw.lines().map(table::split).collect::<Vec<_>>());
                "grid"
            }
            Md::Rule => "rule",
            _ => continue,
        };
        let start = cols[range.start];
        styles.push(json!([
            tag,
            start,
            cols[range.start + raw.len()] - start,
            extra
        ]));
    }
    json!({"body":body,"spans":styles})
}

pub fn article(ui: Ui, id: Uuid, initial: String) -> View {
    let style = computed(move || {
        ui.body.get();
        ui.tree.get();
        ui.data.with(|m| {
            parse_document(
                m.doc().filter(|d| d.id == id).map_or("", |d| &d.text),
                m.library(),
            )
        })
    });
    let images = computed(move || {
        style.with(|spec| {
            spec["spans"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|v| v[0] == "image")
                .filter_map(|v| v[3][0].as_str().map(str::to_owned))
                .collect::<Vec<_>>()
        })
    });
    let identity = Uuid::new_v4().to_string();
    let options = move || {
        let mode = ui.mode.get();
        let width = ui.center_width.get() * if mode == Mode::Split { 0.5 } else { 1.0 };
        json!({
            "size":ui.size.get(),
            "theme":ui.theme.get(),
            "custom":ui.custom.get(),
            "dark":ui.night.get(),
            "font":ui.font.get(),
            "viewport":window().width.0,
            "width":width,
            "source":ui.source.get(),
            "markdown":ui.trigger(Kind::Markdown),"ai":ui.trigger(Kind::Ai),
            "read":mode==Mode::Read,
            "focus":ui.focus.get(),
        })
    };
    let host = native(NAME)
        .element_ref(&ui.prose)
        .focusable(true)
        .test_id("paper-editor")
        .size_full()
        .prop("initial", json!([identity, initial]))
        .prop("document", style)
        .prop("references", move || {
            if ui.mode.get() == Mode::Write && !ui.source.get() {
                crate::references::footer(ui)
            } else {
                Value::Null
            }
        })
        .prop("assets", move || {
            let mut assets = json!({});
            for url in images.get() {
                if let Some((src, _)) = reader::picture_source(ui, &url)
                    && let Some((_, encoded)) = src.split_once(',')
                {
                    assets[&url] = json!(encoded);
                }
            }
            assets
        })
        .prop("appearance", options)
        .on_native_event(move |event: &NativeEvent| dispatch(ui, id, &identity, event));
    view()
        .flex_1()
        .min_w(px(0.))
        .style_when(move || ui.mode.get() == Mode::Read, |s| s.hidden())
        .child(host)
}

// NSH can reuse an AppKit view on navigation. Ignore late selection and
// change callbacks from its previous document, even for equal text.
fn dispatch(ui: Ui, id: Uuid, identity: &str, e: &NativeEvent) {
    if ui.file.get_untracked().map(|v| v.0) != Some(id) {
        return;
    }
    if e.data[0].as_str() != Some(identity) {
        return;
    }
    let v = &e.data[1];
    let n = |index: &str| v[index].as_u64().unwrap_or(0) as u32;
    match e.name.as_ref() {
        "changed" => {
            if let Some(text) = v["text"].as_str() {
                editor::changed(ui, id, text)
            }
        }
        "cursor" => {
            ui.cursor.set((n("line"), n("column")));
            ui.prose_state.replace((
                v["selection"].as_str().unwrap_or_default().into(),
                v["undo"] == true,
            ));
        }
        "image" => {
            if let Some(Ok(data)) = v.as_str().map(|s| STANDARD.decode(s)) {
                ui.insert_image("image.png".into(), data)
            }
        }
        "zoom" => {
            if let Some(url) = v.as_str() {
                ui.sheet.set(Sheet::Picture(url.into()))
            }
        }
        "jump" => ui.reference_jump(v),
        "link" => {
            if let Some(url) = v.as_str() {
                ui.follow(url.to_string())
            }
        }
        "article" => ui.article_request(n("at"), n("length"), v["selection"] == true),
        "grid" => table::activate(ui, v),
        "notice" => ui.message(v.as_str().unwrap_or_default()),
        "language" => {
            use nsh_core::element::desktop::{MenuItem, popup_menu};
            let line = n("line");
            let fence = v["fence"].as_str().unwrap_or_default();
            if !(fence.starts_with("```") || fence.starts_with("~~~")) {
                return;
            }
            let prefix = fence[..3].to_owned();
            let len = fence.encode_utf16().count();
            let options = [
                "",
                "javascript",
                "typescript",
                "python",
                "json",
                "bash",
                "sql",
                "html",
                "css",
                "yaml",
                "xml",
                "java",
                "go",
                "rust",
                "c",
                "cpp",
            ];
            drop(popup_menu(
                options
                    .into_iter()
                    .map(|lang| {
                        let next = format!("{prefix}{lang}");
                        MenuItem::new(if lang.is_empty() { "纯文本" } else { lang }).on_select(
                            move || {
                                ui.prose.command("edit", json!([line, 0, line, len, next]));
                            },
                        )
                    })
                    .collect(),
            ));
        }
        "menu" => ui.sheet.set(Sheet::Editor(n("x"), n("y"))),
        "prepare" => {
            if let Some(title) = v.as_str() {
                ui.prepare_prompt(title)
            }
        }
        "manual" => ui.sheet.set(Sheet::Commands(v["ai"] == true)),
        "cancel" => {
            if matches!(
                ui.sheet.get_untracked(),
                Sheet::Suggest(..) | Sheet::Commands(_)
            ) {
                ui.sheet.set(Sheet::None)
            }
        }
        "command" | "complete" => {
            let kind = if v["ai"] == true {
                Kind::Ai
            } else {
                Kind::Markdown
            };
            let query = v["query"].as_str().unwrap_or_default();
            let choices = ui.commands(kind, query);
            let index = n("index") as usize % choices.len().max(1);
            let instant = v["typing"] == true
                && ui
                    .data
                    .with(|m| m.prefs.commands.immediate(kind, query, &choices));
            if e.name.as_ref() == "complete" || instant {
                ui.sheet.set(Sheet::None);
                if let Some(cmd) = choices.get(index) {
                    editor::apply_command(ui, cmd, Some(query));
                } else {
                    ui.prose.command("cancel", Value::Null);
                }
            } else {
                ui.prose.command("matches", json!([query, choices.len()]));
                ui.sheet.set(Sheet::Suggest(
                    n("x"),
                    n("y"),
                    kind,
                    query.to_owned(),
                    n("index"),
                ));
            }
        }
        _ => (),
    }
}
// Common operations on NSH's source editor and the live Markdown component.
pub enum Handle {
    Source(Rc<EditorApi>),
    Rich(Box<Ui>),
}
impl Handle {
    pub fn value(&self) -> String {
        match self {
            Self::Source(a) => a.value(),
            Self::Rich(ui) => ui
                .data
                .with(|m| m.doc().map(|d| d.text.clone()).unwrap_or_default()),
        }
    }
    pub fn focus(&self) {
        match self {
            Self::Source(a) => a.focus(),
            Self::Rich(ui) => ui.prose.command("focus", Value::Null),
        }
    }
    pub fn selected_text(&self) -> String {
        match self {
            Self::Source(a) => a.selected_text(),
            Self::Rich(ui) => ui.prose_state.get().0,
        }
    }
    pub fn insert(&self, text: String) {
        match self {
            Self::Source(a) => a.insert(text),
            Self::Rich(ui) => ui.prose.command("insert", json!(text)),
        }
    }
    pub fn go_to_line(&self, n: u32) {
        match self {
            Self::Source(a) => a.go_to_line(n),
            Self::Rich(ui) => ui.prose.command("line", json!(n)),
        }
    }
    pub fn edit(&self, edits: Vec<EditorEdit>) {
        match self {
            Self::Source(a) => a.edit(edits),
            Self::Rich(ui) => {
                for edit in edits {
                    let r = edit.range;
                    ui.prose.command(
                        "edit",
                        json!([
                            r.start.line,
                            r.start.column,
                            r.end.line,
                            r.end.column,
                            edit.text.as_str()
                        ]),
                    )
                }
            }
        }
    }
    pub fn run(&self, command: EditorCommand) {
        match self {
            Self::Source(a) => a.run(command),
            Self::Rich(ui) => ui
                .prose
                .command(&format!("{command:?}"), json!(ui.find.get_untracked())),
        }
    }
    pub fn replace(&self, text: String) {
        match self {
            Self::Source(a) => a.replace(text),
            Self::Rich(ui) => ui
                .prose
                .command("replace", json!([ui.find.get_untracked(), text])),
        }
    }
    pub fn replace_all(&self, text: String) {
        match self {
            Self::Source(a) => {
                a.replace_all(text);
            }
            Self::Rich(ui) => ui
                .prose
                .command("replaceAll", json!([ui.find.get_untracked(), text])),
        }
    }
    #[cfg(feature = "smoke")]
    pub fn set_value(&self, text: String) {
        match self {
            Self::Source(a) => a.set_value(text),
            Self::Rich(ui) => ui.prose.command("replaceDocument", json!(text)),
        }
    }
    #[cfg(feature = "smoke")]
    pub fn can_undo(&self) -> bool {
        match self {
            Self::Source(a) => a.can_undo(),
            Self::Rich(ui) => ui.prose_state.get().1,
        }
    }
    #[cfg(feature = "smoke")]
    pub fn set_selections(&self, s: Vec<EditorSelection>) {
        match self {
            Self::Source(a) => a.set_selections(s),
            Self::Rich(ui) => {
                let r = s[0];
                ui.prose.command(
                    "select",
                    json!([r.anchor.line, r.anchor.column, r.head.line, r.head.column]),
                )
            }
        }
    }
}

pub fn specimen(ui: Ui) -> View {
    let body = "# 山野徒步手记\n## 环湖路线\n**六月的第一场雨**刚停，*湖面还浮着一层薄雾*。我们 ~~07:30~~ 08:00 出发，沿着 `lake.gpx` 行进。\n\n> 把周末交给山野，去听风穿过松林的声音。";
    view().w_full().h(px(324.)).mt(px(8.)).pointer_events(PointerEvents::None)
        .child(native(NAME).size_full().prop("initial",json!(["specimen",body])).prop("document",parse(body))
            .prop("appearance",move||json!({"size":ui.size.get(),"theme":ui.theme.get(),"font":ui.font.get(),"preview":true,"dark":ui.night.get(),"custom":ui.custom.get(),"read":true})))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn positions_match_utf16_without_changing_source() {
        let raw = "🌊山**文字**";
        let attrs = parse(raw);
        assert_eq!(attrs["body"], raw);
        assert_eq!(attrs["spans"][0], json!(["bold", 3, 6, null]));
    }

    #[test]
    fn inline_code_preserves_literal_ticks_and_spaces() {
        for (source, visible, edge) in [
            ("`requests`", "requests", 1),
            ("``a`b``", "a`b", 2),
            ("`` `示例` ``", "`示例`", 3),
            ("`  🦀  `", " 🦀 ", 2),
            ("`   `", "   ", 1),
            ("` x`", " x", 1),
        ] {
            let body = format!("🌊在{source}中");
            let attrs = parse(&body);
            assert_eq!(attrs["body"], body);
            assert_eq!(
                attrs["spans"],
                json!([["inline", 3, visible.encode_utf16().count() + 2 * edge, edge]])
            );
        }
    }
}
