pub mod edit;
pub mod panel;
// Markdown extensions live in the source, never in the user's reading notes.
// All ranges here are byte offsets in the original document. Only the TextKit
// bridge converts them to UTF-16.
use nsh_base::text_view::Alert;
use pulldown_cmark::{BlockQuoteKind, Event, LinkType, Options, Parser, Tag};
use serde_json::{Value, json};
use std::{collections::HashMap, ops::Range};

pub const OPTIONS: Options = Options::ENABLE_TABLES
    .union(Options::ENABLE_STRIKETHROUGH)
    .union(Options::ENABLE_TASKLISTS)
    .union(Options::ENABLE_FOOTNOTES)
    .union(Options::ENABLE_GFM);

pub struct Callout {
    pub kind: Alert,
    pub name: &'static str,
    pub title: &'static str,
    pub icon: &'static str,
    pub symbol: &'static str,
    pub light: u32,
    pub dark: u32,
}

pub const CALLOUTS: [Callout; 5] = [
    Callout {
        kind: Alert::Note,
        name: "NOTE",
        title: "备注",
        icon: "Info",
        symbol: "info.circle",
        light: 0x2565ad,
        dark: 0x83bafa,
    },
    Callout {
        kind: Alert::Tip,
        name: "TIP",
        title: "技巧",
        icon: "Lightbulb",
        symbol: "lightbulb",
        light: 0x19734d,
        dark: 0x6ed3a5,
    },
    Callout {
        kind: Alert::Important,
        name: "IMPORTANT",
        title: "重要",
        icon: "Star",
        symbol: "star",
        light: 0x7051bc,
        dark: 0xc2a4ff,
    },
    Callout {
        kind: Alert::Warning,
        name: "WARNING",
        title: "警告",
        icon: "TriangleAlert",
        symbol: "exclamationmark.triangle",
        light: 0x996008,
        dark: 0xfac168,
    },
    Callout {
        kind: Alert::Caution,
        name: "CAUTION",
        title: "慎重",
        icon: "OctagonAlert",
        symbol: "exclamationmark.octagon",
        light: 0xba3942,
        dark: 0xff9095,
    },
];
impl Callout {
    pub fn get(kind: Alert) -> &'static Self {
        CALLOUTS.iter().find(|c| c.kind == kind).unwrap()
    }
    pub fn style(&self) -> Value {
        json!({"title":self.title,"symbol":self.symbol,"light":self.light,"dark":self.dark})
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Definition {
    pub label: String,
    pub range: Range<usize>,
    pub prefix: usize,
}
impl Definition {
    pub fn content(&self, source: &str) -> String {
        source[self.range.start + self.prefix..self.range.end]
            .split('\n')
            .enumerate()
            .map(|(i, line)| {
                if i == 0 {
                    line
                } else {
                    line.strip_prefix("    ")
                        .or_else(|| line.strip_prefix('\t'))
                        .unwrap_or(line)
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[derive(Default)]
pub struct Syntax {
    // Text leaves exclude fences, inline code, image alt text, link destinations
    // and the Markdown punctuation surrounding a formatted span.
    leaves: Vec<Range<usize>>,
    protected: Option<usize>,
    pub marks: Vec<Range<usize>>,
    pub definitions: Vec<Definition>,
    references: Vec<(Range<usize>, String)>,
    indices: HashMap<String, usize>,
    pub alerts: Vec<(Range<usize>, Alert)>,
}

impl Syntax {
    pub fn parse(source: &str) -> Self {
        let mut syntax = Self::default();
        for (event, range) in Parser::new_ext(source, OPTIONS).into_offset_iter() {
            syntax.observe(source, &event, range);
        }
        syntax.finish(source);
        syntax
    }

    pub fn observe(&mut self, source: &str, event: &Event<'_>, mut r: Range<usize>) {
        if self.protected.is_some_and(|end| r.start < end) {
            return;
        }
        match event {
            Event::Start(
                Tag::CodeBlock(_)
                | Tag::Image { .. }
                | Tag::Link {
                    link_type: LinkType::Autolink | LinkType::Email,
                    ..
                },
            ) => self.protected = Some(r.end),
            Event::Text(_) => {
                if let Some(prev) = self.leaves.last_mut()
                    && prev.end == r.start
                {
                    prev.end = r.end;
                } else {
                    self.leaves.push(r);
                }
            }
            Event::Start(Tag::BlockQuote(Some(kind))) => {
                r.end = r.start + source[r.clone()].trim_end_matches('\n').len();
                self.alerts.push((
                    r,
                    match kind {
                        BlockQuoteKind::Note => Alert::Note,
                        BlockQuoteKind::Tip => Alert::Tip,
                        BlockQuoteKind::Important => Alert::Important,
                        BlockQuoteKind::Warning => Alert::Warning,
                        BlockQuoteKind::Caution => Alert::Caution,
                    },
                ));
            }
            Event::Start(Tag::FootnoteDefinition(label)) => {
                let raw = source[r.clone()].trim_end_matches('\n');
                if let Some((_, rest)) = raw.split_once("]:") {
                    let prefix = raw.len() - rest.trim_start_matches([' ', '\t']).len();
                    r.end = r.start + raw.len();
                    self.definitions.push(Definition {
                        label: label.to_string(),
                        range: r,
                        prefix,
                    });
                }
            }
            Event::FootnoteReference(label) => self.references.push((r, label.to_lowercase())),
            _ => {}
        }
    }

    pub fn finish(&mut self, source: &str) {
        // Definitions can precede their references. Count references in the
        // article first, then any nested ones in the order notes are read.
        let mut nested = HashMap::<String, Vec<&str>>::new();
        let mut order = vec![];
        let mut definitions = self.definitions.iter().peekable();
        for (r, key) in &self.references {
            while definitions.peek().is_some_and(|d| d.range.end <= r.start) {
                definitions.next();
            }
            if let Some(d) = definitions.peek().filter(|d| d.range.contains(&r.start)) {
                nested.entry(d.label.to_lowercase()).or_default().push(key);
            } else {
                order.push(key.as_str());
            }
        }
        let mut i = 0;
        while i < order.len() {
            let key = order[i];
            if !self.indices.contains_key(key) {
                self.indices.insert(key.to_owned(), self.indices.len() + 1);
                if let Some(more) = nested.get(key) {
                    order.extend(more);
                }
            }
            i += 1;
        }

        if !source.contains("==") {
            return;
        }
        let mut open = None;
        let bytes = source.as_bytes();
        for leaf in &self.leaves {
            for (at, _) in source[leaf.clone()].match_indices("==") {
                let at = leaf.start + at;
                if bytes.get(at.wrapping_sub(1)) == Some(&b'=')
                    || bytes.get(at + 2) == Some(&b'=')
                    || bytes[..at]
                        .iter()
                        .rev()
                        .take_while(|c| **c == b'\\')
                        .count()
                        % 2
                        == 1
                {
                    continue;
                }
                if let Some(start) = open.take()
                    && !source[start + 2..at].contains('\n')
                    && !source[start + 2..at].trim().is_empty()
                {
                    self.marks.push(start..at + 2);
                } else {
                    open = Some(at);
                }
            }
        }
    }

    pub fn spans(&self, source: &str, cols: &[u32], styles: &mut Vec<Value>) {
        let mut push = |kind: &str, r: &Range<usize>, meta: Value| {
            styles.push(json!([
                kind,
                cols[r.start],
                cols[r.end] - cols[r.start],
                meta
            ]));
        };
        for mark in &self.marks {
            push("highlight", mark, Value::Null);
        }
        for (r, alert) in &self.alerts {
            push("callout", r, Callout::get(*alert).style());
        }
        for (r, key) in &self.references {
            if let Some(index) = self.indices.get(key) {
                push("reference", r, json!(index));
            }
        }
        for d in &self.definitions {
            let index = self.indices.get(&d.label.to_lowercase());
            let prefix = source[d.range.start..d.range.start + d.prefix]
                .encode_utf16()
                .count();
            push(
                "definition",
                &d.range,
                json!({"number":index,"prefix":prefix}),
            );
        }
    }

    pub fn definition(&self, index: usize) -> Option<&Definition> {
        self.definitions
            .iter()
            .find(|d| self.indices.get(&d.label.to_lowercase()) == Some(&index))
    }
}

// Only the reader's transient copy contains <mark>. Never replace an equals
// sign in code or in a link target, or pass unpaired markup to the HTML reader.
pub fn reading_source(source: &str) -> String {
    if !source.contains("==") {
        return source.to_owned();
    }
    let syntax = Syntax::parse(source);
    let mut out = String::with_capacity(source.len());
    let mut prev = 0;
    for r in syntax.marks {
        out.push_str(&source[prev..r.start]);
        out.push_str("<mark>");
        out.push_str(&source[r.start + 2..r.end - 2]);
        out.push_str("</mark>");
        prev = r.end;
    }
    out.push_str(&source[prev..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reader;
    use nsh_base::text_view::Block;
    #[test]
    fn marks_follow_markdown_text_and_skip_code_and_urls() {
        let sample = "🌿==春天== **==夏天==** [==秋天==](x==y) ==**冬天**==\n\n`==字面==`\n\n```md\n==字面==\n```\n\n\\==转义==\n\n==未完";
        let ext = Syntax::parse(sample);
        assert_eq!(
            ext.marks
                .iter()
                .map(|r| &sample[r.clone()])
                .collect::<Vec<_>>(),
            ["==春天==", "==夏天==", "==秋天==", "==**冬天**=="]
        );
        let doc = reader::parse(sample, false);
        assert!(
            doc.plain_text().starts_with("🌿春天 夏天 秋天 冬天"),
            "{doc:?}"
        );
        assert_eq!(
            format!("{doc:?}").matches("Highlight {").count(),
            4,
            "{doc:?}"
        );
        assert!(doc.plain_text().contains("==字面=="));
        assert!(doc.plain_text().ends_with("==未完"));
    }

    #[test]
    fn definitions_follow_first_reference_not_source_order() {
        let sample = "正文[^作者] 又见[^作者] 尾[^2] [^未知]\n\n[^2]: 第二条\n\n[^作者]: **原作**\n\n    [插图](book.md) 和 `符号`\n\n[^未用]: 不公开";
        let ext = Syntax::parse(sample);
        assert_eq!(
            ext.definition(1).unwrap().content(sample),
            "**原作**\n\n[插图](book.md) 和 `符号`"
        );
        assert_eq!(ext.definition(2).unwrap().label, "2");
        assert!(ext.definition(3).is_none());
        let doc = reader::parse(sample, false);
        assert_eq!(doc.footnotes.len(), 2, "{doc:?}");
        assert_eq!(doc.footnotes[0].label, "作者");
        assert_eq!(doc.footnotes[0].children.len(), 2);
        assert!(doc.plain_text().contains("[^未知]"));
        assert!(!doc.plain_text().contains("不公开"));
    }
    #[test]
    fn callouts_require_a_known_header() {
        for c in &CALLOUTS {
            let raw = format!("> [!{}]\n> 一\n>\n> 二", c.name);
            assert_eq!(Syntax::parse(&raw).alerts, [(0..raw.len(), c.kind)]);
            let doc = reader::parse(&raw, false);
            assert!(
                matches!(&doc.blocks[0],Block::Blockquote{alert:Some(k),children} if *k==c.kind && children.len()==2)
            );
        }
        for raw in ["> [!OTHER]\n> 正文", "> [!TIP] 还没写完"] {
            assert!(Syntax::parse(raw).alerts.is_empty());
            assert!(reader::parse(raw, false).plain_text().contains("[!"));
        }
    }
}
