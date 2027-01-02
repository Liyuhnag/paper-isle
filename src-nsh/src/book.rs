// NSH owns navigation, document parsing and reading state. The
// text host measures actual glyphs, including attachments, in linked columns.
use crate::{
    extensions::{Callout, panel},
    model, reader,
    ui::*,
    workspace::{Mode, Ui},
};
use nsh_base::text_view::{Block, Document, Inline};
use nsh_core::prelude::*;
use serde_json::{Value, json};
use std::{collections::HashSet, rc::Rc};
use uuid::Uuid;

pub const NAME: &str = "paper.book";

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Spread {
    pub number: usize,
    pub inset: u32,
    pub columns: usize,
    // The reader's requested position can be in the middle of a new spread
    // after a resize. Its start is only the boundary used for paging.
    pub anchor: u32,
    pub start: u32,
    pub end: u32,
    pub length: u32,
}
impl Spread {
    pub fn progress(&self) -> f32 {
        if self.length == 0 {
            0.
        } else if self.end >= self.length {
            1.
        } else {
            self.anchor.min(self.length) as f32 / self.length as f32
        }
    }
    pub fn contains(&self, at: u32) -> bool {
        self.start <= at && (at < self.end || self.end == self.length && at == self.end)
    }
}

// Ranges in the Cocoa text system are UTF-16, independent of the byte
// offsets in the Markdown source. Never calculate a page from a word count.
#[derive(Default)]
struct Flow {
    text: String,
    units: u32,
    runs: Vec<Value>,
    headings: Vec<(u32, u8, String)>,
    images: HashSet<String>,
}
impl Flow {
    fn push(&mut self, s: &str) {
        self.text.push_str(s);
        self.units += s.encode_utf16().count() as u32;
    }
    fn style(&mut self, kind: &str, start: u32, value: impl serde::Serialize) {
        if self.units > start {
            self.runs
                .push(json!([kind, start, self.units - start, value]));
        }
    }
    fn inline(&mut self, items: &[Inline]) {
        for item in items {
            let start = self.units;
            match item {
                Inline::Text { text } => self.push(text),
                Inline::Break => self.push("\n"),
                Inline::Code { code: text } | Inline::Keyboard { text } => {
                    self.push(text);
                    self.style("code", start, ());
                }
                Inline::Strong { content }
                | Inline::Emphasis { content }
                | Inline::Strikethrough { content }
                | Inline::Highlight { content, .. }
                | Inline::Underline { content }
                | Inline::Link { content, .. } => {
                    self.inline(content);
                    match item {
                        Inline::Strong { .. } => self.style("strong", start, ()),
                        Inline::Emphasis { .. } => self.style("em", start, ()),
                        Inline::Strikethrough { .. } => self.style("strike", start, ()),
                        Inline::Highlight { .. } => self.style("highlight", start, ()),
                        Inline::Link { url, .. } => self.style("link", start, url),
                        _ => self.style("underline", start, ()),
                    }
                }
                Inline::FootnoteReference { index, .. } => {
                    self.push(&index.to_string());
                    self.style("reference", start, index);
                }
                Inline::Image(img) => {
                    self.images.insert(img.src.clone());
                    self.push("\u{fffc}");
                    self.style("image", start, &img.src);
                    if !img.alt.is_empty() {
                        let caption = self.units;
                        self.push(&img.alt);
                        self.style("caption", caption, ());
                    }
                }
                _ => self.push(&item.plain_text()),
            }
        }
    }
    fn blocks(&mut self, blocks: &[Block], sep: &str) {
        for (i, b) in blocks.iter().enumerate() {
            if i > 0 {
                self.push(sep)
            }
            let start = self.units;
            match b {
                Block::Paragraph { content, .. } => self.inline(content),
                Block::Heading { content, level, .. } => {
                    let title = b.plain_text();
                    self.headings.push((start, *level, title));
                    self.inline(content);
                    self.style("heading", start, level);
                }
                Block::Blockquote {
                    children,
                    alert: Some(kind),
                } => {
                    let c = Callout::get(*kind);
                    self.push(c.title);
                    self.style("calloutTitle", start, c.style());
                    if !children.is_empty() {
                        self.push("\u{2002}");
                        self.blocks(children, "\n\n");
                    }
                    self.style("callout", start, c.style());
                }
                Block::Blockquote { children, .. } => {
                    self.blocks(children, "\n\n");
                    self.style("quote", start, ());
                }
                Block::List {
                    ordered,
                    start: first,
                    items,
                    ..
                } => {
                    for (n, item) in items.iter().enumerate() {
                        if n > 0 {
                            self.push("\n")
                        }
                        match item.checked {
                            Some(true) => self.push("☑  "),
                            Some(false) => self.push("☐  "),
                            _ if *ordered => {
                                self.push(&format!("{}. ", u64::from(*first) + n as u64))
                            }
                            _ => self.push("•  "),
                        }
                        self.blocks(&item.children, "\n");
                    }
                    self.style("list", start, ());
                }
                Block::CodeBlock(code) => {
                    self.push(code.code.trim_end_matches('\n'));
                    self.style("pre", start, ());
                }
                Block::Table(t) => {
                    let cols = t.columns();
                    for (i, cells) in std::iter::once(&t.head)
                        .filter(|r| !r.is_empty())
                        .chain(t.rows.iter())
                        .enumerate()
                    {
                        if i > 0 {
                            self.push("\n")
                        }
                        let row = self.units;
                        for (j, cell) in cells.iter().enumerate() {
                            if j > 0 {
                                self.push("\t")
                            }
                            self.inline(&cell.content);
                        }
                        if i == 0 {
                            self.style("strong", row, ());
                        }
                    }
                    self.style("table", start, cols);
                }
                Block::Rule => {
                    self.push("·    ·    ·");
                    self.style("rule", start, ());
                }
                _ => self.push(&b.plain_text()),
            }
        }
    }
    fn new(doc: &Document) -> Self {
        let mut out = Self::default();
        out.blocks(&doc.blocks, "\n\n");
        for footnote in &doc.footnotes {
            out.push("\n\n");
            let start = out.units;
            out.push(&format!("{}.  ", footnote.index));
            out.style("noteLabel", start, ());
            out.blocks(&footnote.children, "\n\n");
        }
        out
    }
    fn title(&self, at: u32, fallback: &str) -> String {
        let depth = self.headings.iter().map(|x| x.1).min().unwrap_or(1);
        self.headings
            .iter()
            .rev()
            .find(|(start, level, _)| *start <= at && *level == depth)
            .map_or_else(|| fallback.to_owned(), |h| h.2.clone())
    }
    fn first(&self) -> u32 {
        // The opening chapter title is printed in the running head.
        if let Some((0, 1, title)) = self.headings.first()
            && let Some(rest) = self.text.strip_prefix(title)
            && !rest.trim().is_empty()
        {
            return title.encode_utf16().count() as u32;
        }
        0
    }
}

pub fn plain_text(raw: &str, plain: bool) -> String {
    if plain {
        raw.into()
    } else {
        Flow::new(&reader::parse(raw, false)).text
    }
}
pub fn heading_position(raw: &str, line: usize) -> u32 {
    let prefix = raw.lines().take(line).collect::<Vec<_>>().join("\n");
    let flow = Flow::new(&reader::parse(&prefix, false));
    if flow.units == 0 { 0 } else { flow.units + 2 }
}
pub fn paper(theme: usize) -> AdaptiveColor {
    [
        PAPER,
        AdaptiveColor::rgb(0xfcf6e9, 0xfcf6e9),
        AdaptiveColor::rgb(0xe9f2eb, 0xe9f2eb),
        AdaptiveColor::rgb(0x22252b, 0x22252b),
    ][theme.min(3)]
}
fn secondary(theme: usize) -> AdaptiveColor {
    [
        AdaptiveColor::rgb(0x8c95a2, 0x999eab),
        AdaptiveColor::rgb(0x938571, 0x938571),
        AdaptiveColor::rgb(0x738c7d, 0x738c7d),
        AdaptiveColor::rgb(0x9ba3af, 0x9ba3af),
    ][theme.min(3)]
}

impl Ui {
    pub fn turn(self, next: bool) {
        if self.in_book != self.shelves.active.get_untracked()
            || self.settings.get_untracked()
            || self.mode.get_untracked() != Mode::Read
            || self.sheet.get_untracked() != Sheet::None
        {
            return;
        }
        let target = if model::ext(&self.volume_path()) == "pdf" {
            self.pdf
        } else {
            self.book
        };
        target.command(if next { "next" } else { "prev" }, Value::Null)
    }
    pub fn reveal_text(self, at: u32) {
        self.book.command("seek", json!(at));
    }
}
fn events(ui: Ui, id: &str, evt: &NativeEvent) {
    let d = &evt.data;
    if d[0] != id || ui.mode.get_untracked() != Mode::Read {
        return;
    }
    let v = &d[1];
    let n = |k: &str| v[k].as_u64().unwrap_or_default() as u32;
    match &*evt.name {
        "spread" => {
            let anchor = n("anchor");
            let spread = Spread {
                anchor,
                inset: n("inset"),
                start: n("start"),
                end: n("end"),
                length: n("length"),
                number: n("number") as usize,
                columns: n("columns") as usize,
            };
            let progress = spread.progress();
            ui.spread.set(spread);
            ui.selected.replace(Default::default());
            ui.selection_rect.set(None);
            let state = ui.reading();
            if state.anchor != Some(anchor) || state.progress != progress {
                ui.change_reading(|r| {
                    r.anchor = Some(anchor);
                    r.progress = progress;
                })
            }
        }
        "selection" => {
            let text = v["text"].as_str().unwrap_or_default();
            ui.selected.replace((text.to_string(), n("start")));
            ui.selection_rect.set(
                (!text.is_empty()).then(|| (n("x") as f32, n("y") as f32, n("bottom") as f32)),
            );
        }
        "link" => {
            if let Some(url) = v.as_str() {
                ui.follow(url.to_string())
            }
        }
        "image" => {
            if let Some(url) = v.as_str() {
                ui.sheet.set(Sheet::Picture(url.into()))
            }
        }
        "tools" => ui.quiet.set(false),
        _ => (),
    }
}
fn page_button(ui: Ui, next: bool) -> View {
    let caption = if next { "下一页" } else { "上一页" };
    let disabled = move || {
        ui.spread.with(|s| {
            if next {
                s.end >= s.length
            } else {
                s.number <= 1
            }
        })
    };
    let tint = move || {
        let t = ui.read_theme.get();
        if disabled() {
            secondary(t).opacity(0.48)
        } else {
            match t {
                1 => AdaptiveColor::rgb(0x746452, 0x746452),
                2 => AdaptiveColor::rgb(0x526f61, 0x526f61),
                3 => AdaptiveColor::rgb(0xb9bfc9, 0xb9bfc9),
                _ => ICON,
            }
        }
    };
    btn(move || {
        if !disabled() {
            ui.turn(next)
        }
    })
    .label(caption)
    .test_id(if next { "page-next" } else { "page-prev" })
    .h(px(29.))
    .min_w(px(65.))
    .px(px(7.))
    .gap(px(0.))
    .rounded(px(16.))
    .border_1()
    .border_color(move || secondary(ui.read_theme.get()).opacity(0.24))
    .hover(|v| v.bg(move || secondary(ui.read_theme.get()).opacity(0.09)))
    .when(!next, |v| {
        v.child(dynamic(move || icon("ChevronLeft", 14., tint())))
    })
    .child(
        label(caption, 12., ICON)
            .font_weight(FontWeight::MEDIUM)
            .text_color(tint),
    )
    .when(next, |v| {
        v.child(dynamic(move || icon("ChevronRight", 14., tint())))
    })
}

pub fn pages(ui: Ui, plain: bool) -> View {
    // A pointer press may move first responder from the text container to
    // an NSH control. Keep page keys bound to this reader's lifetime.
    for (key, next) in [
        ("left", false),
        ("right", true),
        ("pageup", false),
        ("pagedown", true),
        ("space", true),
    ] {
        on_key(key, move |_| ui.turn(next));
    }
    let token = Uuid::new_v4().to_string();
    let file = ui.file.get_untracked();
    let raw = ui.with_text(str::to_owned);
    let name = model::filename(&ui.volume_path()).to_owned();
    let fallback = name
        .rsplit_once('.')
        .map_or(name.as_str(), |a| a.0)
        .to_owned();
    let mut notes = vec![];
    let flow = Rc::new(if plain {
        Flow {
            units: raw.encode_utf16().count() as u32,
            text: raw,
            ..Default::default()
        }
    } else {
        let doc = reader::parse(&raw, false);
        let flow = Flow::new(&doc);
        notes = doc.footnotes;
        flow
    });
    let mut assets = json!({});
    for src in &flow.images {
        if let Some((url, _)) = reader::picture_source(ui, src)
            && let Some((_, base64)) = url.split_once(',')
        {
            assets[src] = json!(base64);
        }
    }
    let state = ui.reading();
    let doc = json!({"id":token,"text":flow.text,"spans":flow.runs,"images":assets,"first":flow.first(),
                   "anchor":state.anchor.unwrap_or_else(||ui.legacy_anchor(state.offset)),"plain":plain});
    let title = flow.clone();
    let header = text(move || title.title(ui.spread.with(|s| s.start), &fallback))
        .ml(move || px(ui.spread.with(|s| s.inset) as f32))
        .text_size(px(12.5))
        .font_family("PingFang SC")
        .text_color(move || secondary(ui.read_theme.get()))
        .truncate();
    let hover = signal(false);
    let body=native(NAME)
        .test_id("book-page").element_ref(&ui.book).focusable(true).flex_1().min_h(px(0.))
        .prop("document",doc)
        .prop("appearance",move||json!({"font":ui.font.get(),"size":ui.read_size.get(),"spacing":ui.read_leading.get(),"columns":ui.read_columns.get(),"width":ui.read_width.get(),"theme":ui.read_theme.get(),"dark":ui.night.get()}))
        .prop("marks",move||{
            ui.notes.get();
            let marks=ui.reading().marks.iter().filter(|m|!m.bookmark)
                .filter_map(|m|reader::locate(&flow.text,m).map(|r|json!([r.start,r.end-r.start,m.appearance()])))
                .collect::<Vec<_>>();
            json!(marks)
        })
        .on_native_event(move|e:&NativeEvent|{
            if ui.file.get_untracked()!=file {return;}
            if e.name.as_ref()=="footnote" && e.data[0]==token && ui.mode.get_untracked()==Mode::Read {
                let v=&e.data[1];
                if let Some(note)=notes.iter().find(|note|v["number"]==note.index) {
                    panel::show_note(ui,note,v["x"].as_u64().unwrap_or_default() as u32,
                        v["y"].as_u64().unwrap_or_default() as u32);
                }
            } else {
                events(ui,&token,e);
            }
        });
    let margin = move || px((ui.center_width.get() * 0.061).clamp(24., 96.));
    let vertical = move || px((window().height.0 * 0.055).clamp(20., 44.));
    view()
        .flex_1()
        .min_w(px(0.))
        .min_h(px(0.))
        .bg(AdaptiveColor::rgb(0xf2f3f5, 0x16171c))
        .p(px(4.))
        .child(
            view()
                .flex_1()
                .min_h(px(0.))
                .rounded(px(14.))
                .bg(move || paper(ui.read_theme.get()))
                .px(margin)
                .pt(vertical)
                .pb(move || px((window().height.0 * 0.035).clamp(14., 26.)))
                .child(
                    row()
                        .h(px(17.))
                        .mb(move || px((window().height.0 * 0.042).clamp(17., 34.)))
                        .child(header.flex_1()),
                )
                .child(body)
                .child(
                    row()
                        .mt(move || px((window().height.0 * 0.044).clamp(16., 34.)))
                        .mx(px(-4.))
                        .justify_between()
                        .child(page_button(ui, false))
                        .child(page_button(ui, true)),
                ),
        )
        .child(dynamic(move || {
            ui.quiet.get().then(|| {
                view()
                    .absolute()
                    .top(px(0.))
                    .w_full()
                    .h(px(64.))
                    .on_mouse_enter(move |_: &MouseEvent| hover.set(true))
                    .on_mouse_leave(move |_: &MouseEvent| hover.set(false))
                    .on_press(move || ui.quiet.set(false))
                    .child(dynamic(move || {
                        hover.get().then(|| {
                            row()
                                .self_end()
                                .mt(px(19.))
                                .mr(px(28.))
                                .px(px(10.))
                                .h(px(30.))
                                .rounded(px(15.))
                                .bg(SOFT)
                                .child(icon("Minimize", 14., ICON))
                                .child(label("退出专注   esc", 12., ICON))
                        })
                    }))
            })
        }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paging_preserves_repeated_notes_and_alerts() {
        let raw = "🌊==春天==[^春]和夏天[^春]。\n\n> [!TIP]\n> **赏花**\n\n[^春]: 看[日历](#日期)。\n\n    `花期`\n\n[^未用]: 隐藏";
        let f = Flow::new(&reader::parse(raw, false));
        assert_eq!(
            f.text,
            "🌊春天1和夏天1。\n\n技巧\u{2002}赏花\n\n1.  看日历。\n\n花期"
        );
        assert!(f.runs.contains(&json!(["highlight", 2, 2, null])));
        assert!(f.runs.contains(&json!(["reference", 4, 1, 1])));
        assert_eq!(f.runs.iter().filter(|s| s[0] == "reference").count(), 2);
        for tag in [
            "noteLabel",
            "calloutTitle",
            "callout",
            "strong",
            "link",
            "code",
        ] {
            assert!(f.runs.iter().any(|s| s[0] == tag), "{tag}");
        }
    }
    #[test]
    fn chapter_offsets_include_non_bmp_characters_and_preserve_literal_markup() {
        let raw = "# 第一章\n\n🌊这是 **正文** 和 `code`。\n\n## 下一节\n\n[链接](#标题)\n\n# 第二章\n\n结束";
        let f = Flow::new(&reader::parse(raw, false));
        assert_eq!(
            f.text,
            "第一章\n\n🌊这是 正文 和 code。\n\n下一节\n\n链接\n\n第二章\n\n结束"
        );
        assert_eq!(f.title(6, "测试"), "第一章");
        assert_eq!(f.title(f.units, "测试"), "第二章");
        assert_eq!(heading_position(raw, 4), f.headings[1].0);
        assert!(f.runs.contains(&json!(["strong", 10, 2, null])));
        assert_eq!(plain_text(raw, true), raw);
    }
}
