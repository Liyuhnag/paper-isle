use super::*;
use crate::{
    book,
    workspace::{Mode, Ui},
};
use nsh_base::text_view::{Block, Inline};
use nsh_core::prelude::*;
use pulldown_cmark::Event;
use serde_json::{Value, json};

fn context(body: &str, link: &Link) -> String {
    let stop = |c: char| "。！？\n!?".contains(c);
    let left = &body[..link.span.start];
    let left = &left[left
        .char_indices()
        .rev()
        .take(32)
        .take_while(|(_, c)| !stop(*c))
        .last()
        .map_or(left.len(), |p| p.0)..];
    let right = body[link.span.end..]
        .chars()
        .take(48)
        .take_while(|c| !stop(*c))
        .collect::<String>();
    let text = format!(
        "{}「{}」{}",
        left.trim_start(),
        link.label.trim(),
        right.trim_end()
    );
    if text.contains('[') {
        // Neighboring links should read like the prose, without raw file paths.
        Parser::new(&text)
            .filter_map(|e| match e {
                Event::Text(t) | Event::Code(t) => Some(t.into_string()),
                _ => None,
            })
            .collect()
    } else {
        text
    }
}

impl Library {
    pub fn article_footer(&self) -> Value {
        let index = &self.references;
        let Some(active) = index.articles.get(&self.active) else {
            return Value::Null;
        };
        let mut incoming = vec![];
        let mut outgoing: Vec<Value> = vec![];
        if let Some(sources) = index.sources.get(&self.active) {
            let mut sources = sources.iter().collect::<Vec<_>>();
            sources.sort_by_key(|p| std::cmp::Reverse(self.docs[*p].modified));
            for path in sources {
                let a = &index.articles[path];
                let items = a
                    .links
                    .iter()
                    .filter(|l| l.target == self.active)
                    .map(|link| {
                        let text = context(&self.docs[path].text, link);
                        json!({"text":text,"path":path,"at":link.span.start})
                    })
                    .collect::<Vec<_>>();
                incoming.push(json!({"path":path,"title":a.title,"items":items}));
            }
        }
        let mut groups = HashMap::new();
        for link in &active.links {
            let Some(target) = index.articles.get(&link.target) else {
                continue;
            };
            let group = *groups.entry(&link.target).or_insert_with(|| {
                outgoing.push(json!({"path":link.target,"title":target.title,"items":[]}));
                outgoing.len() - 1
            });
            let section = fragment(&link.url).map(|f| {
                target
                    .heading(&f)
                    .map_or_else(|| format!("小节已失效 · {f}"), |h| h.title.clone())
            });
            let text = context(&self.docs[&self.active].text, link);
            outgoing[group]["items"]
                .as_array_mut()
                .unwrap()
                .push(json!({"text":text,"section":section,"url":link.url,"at":link.span.start}));
        }
        for groups in [&mut incoming, &mut outgoing] {
            let mut counts = HashMap::new();
            for group in groups.iter() {
                *counts
                    .entry(group["title"].as_str().unwrap().to_owned())
                    .or_insert(0) += 1;
            }
            for group in groups.iter_mut() {
                let title = group["title"].as_str().unwrap();
                if counts[title] > 1 {
                    group["title"] =
                        json!(format!("{title}  ·  {}", group["path"].as_str().unwrap()));
                }
            }
        }
        if incoming.is_empty() && outgoing.is_empty() {
            return Value::Null;
        }
        json!({"id":self.docs[&self.active].id.to_string(),"incoming":incoming,"outgoing":outgoing})
    }
}

// One component for the three surfaces. The editor and book place it at the
// end of TextKit's actual glyph layout; the split view uses the NSH scroll.
pub fn footer(ui: Ui) -> Value {
    if ui.in_book {
        return Value::Null;
    }
    ui.body.get();
    ui.tree.get();
    ui.data
        .with(|m| m.library().map_or(Value::Null, Library::article_footer))
}

pub fn preview(ui: Ui) -> View {
    let height = signal(0.);
    view()
        .w_full()
        .style_when(move || height.get() > 0., |v| v.mt(px(24.)))
        .child(
            native("paper.references")
                .w_full()
                .h(move || px(height.get()))
                .prop("references", move || footer(ui))
                .prop(
                    "appearance",
                    move || json!({"dark":ui.night.get(),"theme":ui.read_theme.get()}),
                )
                .on_native_event(move |e: &NativeEvent| match e.name.as_ref() {
                    "height" => height.set(e.data.as_f64().unwrap_or_default() as f32),
                    "jump" => ui.reference_jump(&e.data),
                    _ => (),
                }),
        )
}

impl Ui {
    pub fn reference_jump(self, event: &Value) {
        let at = event["at"].as_u64().map(|v| v as usize);
        if let Some(url) = event["url"].as_str() {
            if !self.repair_article(url, at) {
                self.follow(url.into());
            }
            return;
        }
        let Some(path) = event["path"].as_str() else {
            return;
        };
        let Some((id, spot)) =
            self.data.with(|m| {
                let l = m.library()?;
                let doc = l.docs.get(path)?;
                let spot =
                    at.and_then(|offset| {
                        let link =
                            l.references.articles.get(path)?.links.iter().find(|link| {
                                link.span.start == offset && link.target == l.active
                            })?;
                        let start = picker::position(&doc.text, offset);
                        let end = picker::position(&doc.text, link.span.end);
                        let reader = (self.mode.get_untracked() == Mode::Read)
                            .then(|| book::link_position(&doc.text, offset, &link.url));
                        Some((start, end, reader))
                    });
                Some((l.id.clone(), spot))
            })
        else {
            return;
        };
        self.select(&id, Some(path));
        if let Some((start, end, reader)) = spot {
            let expected = self.file.get_untracked();
            self.task(async move {
                next_frame().await;
                if self.file.get_untracked() != expected {
                    return Ok(());
                }
                if let Some(at) = reader {
                    self.reveal_text(at)
                } else if self.prose.node().is_some() {
                    self.prose.command(
                        "reveal",
                        json!([start.line, start.column, end.line, end.column]),
                    );
                } else if let Some(api) = self.editor.api::<nsh_base::EditorApi>() {
                    api.set_selections(vec![nsh_base::EditorSelection::new(start, end)]);
                    api.focus()
                }
                Ok(())
            });
        }
    }
}

// NSH's link callback only supplies the rendered URL. Pair each broken
// occurrence with its own source position so fixing the third identical
// link never changes the first one. Tokens exist only in the display tree.
const REPAIR_PREFIX: &str = "paper-repair:";
impl Library {
    pub fn display_links(&self) -> impl FnMut(&mut String) -> Option<Status> + '_ {
        let mut positions: HashMap<&str, Vec<usize>> = HashMap::new();
        if let Some(article) = self.references.articles.get(&self.active) {
            for link in article.links.iter().rev() {
                positions
                    .entry(&link.url)
                    .or_default()
                    .push(link.span.start);
            }
        }
        move |url| {
            let status = self.references.status(&self.active, url)?;
            if status != Status::Valid
                && let Some(at) = positions.get_mut(url.as_str()).and_then(Vec::pop)
            {
                *url = format!("{REPAIR_PREFIX}{at}");
            }
            Some(status)
        }
    }
}

impl Ui {
    pub fn follow_rendered(self, url: &str) {
        if !self.in_book
            && let Some(at) = url
                .strip_prefix(REPAIR_PREFIX)
                .and_then(|s| s.parse::<usize>().ok())
        {
            let original = self.data.with(|m| {
                let lib = m.library()?;
                let links = &lib.references.articles.get(&lib.active)?.links;
                links
                    .iter()
                    .find(|l| l.span.start == at)
                    .map(|l| l.url.clone())
            });
            if let Some(url) = original
                && !self.repair_article(&url, Some(at))
            {
                self.follow(url);
            }
        } else {
            self.follow(url.into());
        }
    }
}

pub fn decorate_preview(lib: &Library, blocks: &mut [Block]) {
    decorate_blocks(blocks, &mut lib.display_links())
}

fn decorate_blocks(blocks: &mut [Block], decorate: &mut dyn FnMut(&mut String) -> Option<Status>) {
    fn inline(items: &mut [Inline], decorate: &mut dyn FnMut(&mut String) -> Option<Status>) {
        for item in items {
            match item {
                Inline::Link { content, url, .. } => {
                    if let Some(state) = decorate(url) {
                        let symbol = if state == Status::Valid {
                            "📄︎ "
                        } else {
                            "⚠︎ "
                        };
                        content.insert(0, Inline::text(symbol));
                    }
                }
                Inline::Strong { content }
                | Inline::Emphasis { content }
                | Inline::Strikethrough { content }
                | Inline::Highlight { content, .. }
                | Inline::Underline { content }
                | Inline::TextStyle { content, .. } => inline(content, decorate),
                _ => (),
            }
        }
    }
    for b in blocks {
        match b {
            Block::Paragraph { content, .. } | Block::Heading { content, .. } => {
                inline(content, decorate)
            }
            Block::Blockquote { children, .. } | Block::Details { children, .. } => {
                decorate_blocks(children, decorate)
            }
            Block::List { items, .. } => {
                for item in items {
                    decorate_blocks(&mut item.children, decorate)
                }
            }
            Block::Table(t) => {
                for cell in t.head.iter_mut().chain(t.rows.iter_mut().flatten()) {
                    inline(&mut cell.content, decorate)
                }
            }
            _ => (),
        }
    }
}
