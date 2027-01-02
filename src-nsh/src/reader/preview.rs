// Split preview uses NSH spans. Its UTF-16 coordinates are those of
// Document::plain_text(), including paragraph, list and table separators.
// Only split text leaves in the preview copy, preserving the Markdown tree.
use super::locate;
use crate::model::{Mark, MarkStyle};
use nsh_base::text_view::{Block, CustomNode, Document, Inline, MarkdownPlugin, TextViewRange};
use nsh_core::prelude::*;

pub struct Lines;
impl MarkdownPlugin for Lines {
    fn name(&self) -> &str {
        "paper-reading-line"
    }
    fn render(&self, node: &CustomNode) -> Option<AnyElement> {
        if node.name != self.name() {
            return None;
        }
        let wave = node.data == true;
        let style = if wave {
            MarkStyle::Wave
        } else {
            MarkStyle::Underline
        };
        Some(
            text(node.text.clone())
                .underline()
                .text_decoration_color(style.tint())
                .text_decoration_thickness(px(1.35))
                .underline_offset(px(3.))
                .when(wave, |s| s.text_decoration_wavy())
                .into_element(),
        )
    }
}

pub fn annotate(doc: &mut Document, marks: &[Mark]) {
    if !marks.iter().any(|m| !m.bookmark) {
        return;
    }
    let plain = doc.plain_text();
    let mut ranges: Vec<_> = marks
        .iter()
        .filter(|m| !m.bookmark)
        .filter_map(|m| locate(&plain, m).map(|r| (r, m.appearance())))
        .collect();
    if ranges.is_empty() {
        return;
    }
    ranges.sort_by_key(|(r, _)| r.start);
    let mut spans = Spans {
        pos: 0,
        marks: &ranges,
    };
    let notes = doc.footnotes.iter_mut().flat_map(|f| f.children.iter_mut());
    for block in doc.blocks.iter_mut().chain(notes) {
        if spans.pos > 0 {
            spans.pos += 2;
        }
        spans.block(block);
    }
    debug_assert_eq!(doc.plain_text(), plain);
}

struct Spans<'a> {
    pos: u32,
    marks: &'a [(TextViewRange, MarkStyle)],
}
impl Spans<'_> {
    fn block(&mut self, block: &mut Block) {
        match block {
            Block::Heading { content, .. } | Block::Paragraph { content, .. } => {
                self.inline(content)
            }
            Block::Blockquote { children, .. } => self.blocks(children, 2),
            Block::List { items, .. } => {
                for (i, item) in items.iter_mut().enumerate() {
                    if i > 0 {
                        self.pos += 1;
                    }
                    self.blocks(&mut item.children, 1);
                }
            }
            Block::Table(t) => {
                let header = (!t.head.is_empty()).then_some(&mut t.head);
                for (i, row) in header.into_iter().chain(&mut t.rows).enumerate() {
                    if i > 0 {
                        self.pos += 1;
                    }
                    for (j, cell) in row.iter_mut().enumerate() {
                        if j > 0 {
                            self.pos += 1;
                        }
                        self.inline(&mut cell.content);
                    }
                }
            }
            _ => self.pos += block.plain_text().encode_utf16().count() as u32,
        }
    }
    fn blocks(&mut self, blocks: &mut [Block], gap: u32) {
        for (i, b) in blocks.iter_mut().enumerate() {
            if i > 0 {
                self.pos += gap;
            }
            self.block(b);
        }
    }
    fn inline(&mut self, items: &mut Vec<Inline>) {
        let mut out = Vec::with_capacity(items.len());
        for mut item in items.drain(..) {
            match &mut item {
                Inline::Text { text } => {
                    let start = self.pos;
                    let end = start + text.encode_utf16().count() as u32;
                    self.pos = end;
                    while self.marks.first().is_some_and(|(r, _)| r.end <= start) {
                        self.marks = &self.marks[1..];
                    }
                    let n = self.marks.partition_point(|(r, _)| r.start < end);
                    if n != 0 {
                        split(text, start, &self.marks[..n], &mut out);
                        continue;
                    }
                }
                Inline::Strong { content }
                | Inline::Emphasis { content }
                | Inline::Strikethrough { content }
                | Inline::Link { content, .. }
                | Inline::Underline { content }
                | Inline::Highlight { content, .. }
                | Inline::Small { content }
                | Inline::TextStyle { content, .. }
                | Inline::Superscript { content }
                | Inline::Subscript { content } => self.inline(content),
                _ => self.pos += item.plain_text().encode_utf16().count() as u32,
            }
            out.push(item);
        }
        *items = out;
    }
}

fn split(text: &str, start: u32, ranges: &[(TextViewRange, MarkStyle)], out: &mut Vec<Inline>) {
    let mut changes = Vec::new();
    for (r, _) in ranges {
        if r.start > start {
            changes.push(r.start);
        }
        if r.end > start {
            changes.push(r.end);
        }
    }
    changes.sort_unstable();
    changes.dedup();
    let mut changes = changes.into_iter().peekable();
    let (mut begin, mut at, mut pos) = (0, start, start);
    for (byte, ch) in text.char_indices().chain([(text.len(), '\0')]) {
        if byte == text.len() || changes.peek() == Some(&pos) {
            changes.next();
            if byte > begin {
                let part = &text[begin..byte];
                let mut fill = false;
                let mut line = None;
                for (r, style) in ranges {
                    if r.start <= at && at < r.end {
                        if *style == MarkStyle::Highlight {
                            fill = true;
                        } else {
                            line = Some(*style);
                        }
                    }
                }
                let mut item = match line {
                    None => Inline::text(part),
                    Some(style) => Inline::Custom(
                        CustomNode::new(Lines.name())
                            .with_text(part)
                            .with_data(serde_json::json!(style == MarkStyle::Wave)),
                    ),
                };
                if fill {
                    item = Inline::Highlight {
                        content: vec![item],
                        color: None,
                    };
                }
                out.push(item);
            }
            begin = byte;
            at = pos;
        }
        pos += ch.len_utf16() as u32;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserve_nested_content_and_emoji_when_adding_marks() {
        let mut doc = crate::reader::parse(
            "# 春\n\n🌙一 **二** [三](book.md)四\n\n> [!TIP]\n> 摘录\n\n- 尾声",
            false,
        );
        let raw = doc.plain_text();
        let marks = [
            ("一 二 三", MarkStyle::Highlight),
            ("三四", MarkStyle::Wave),
            ("摘录", MarkStyle::Underline),
            ("尾声", MarkStyle::Underline),
        ]
        .map(|(quote, style)| Mark {
            quote: quote.into(),
            style: Some(style),
            ..Default::default()
        });
        annotate(&mut doc, &marks);
        assert_eq!(doc.plain_text(), raw);
        let tree = format!("{doc:?}");
        assert!(
            tree.contains("book.md") && tree.contains("Strong") && tree.contains("Highlight"),
            "{tree}"
        );
        assert_eq!(tree.matches("paper-reading-line").count(), 4, "{tree}");
    }
}
