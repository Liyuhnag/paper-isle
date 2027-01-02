use super::{Callout, Definition, Syntax};
use nsh_base::text_view::Alert;
use std::{collections::HashSet, ops::Range};

// One source replacement per operation, including inserting a reference and
// appending its definition. TextKit can therefore undo it in one step.
#[derive(Debug)]
pub struct Change {
    pub range: Range<usize>,
    pub text: String,
    // Absolute UTF-16 positions in the edited document.
    pub selection: (usize, usize),
}
impl Change {
    fn new(source: &str, range: Range<usize>, text: String, selected: Range<usize>) -> Self {
        let selection = (
            source[..range.start].encode_utf16().count()
                + text[..selected.start].encode_utf16().count(),
            text[selected].encode_utf16().count(),
        );
        Self {
            range,
            text,
            selection,
        }
    }
}

pub fn byte_range(source: &str, start: usize, length: usize) -> Option<Range<usize>> {
    let end = start.checked_add(length)?;
    let mut i = 0;
    let mut begin = None;
    for (byte, ch) in source.char_indices().chain([(source.len(), '\0')]) {
        if i == start {
            begin = Some(byte)
        }
        if i == end {
            return Some(begin?..byte);
        }
        i += ch.len_utf16();
    }
    None
}

impl Syntax {
    // Only rewrite the affected leaves. This keeps a link's destination,
    // escaped syntax, list prefixes, code, and intervening paragraph breaks
    // byte-for-byte intact, even for a selection crossing several blocks.
    pub fn highlight(&self, source: &str, selected: Range<usize>, typed: bool) -> Option<Change> {
        if selected.is_empty() || typed {
            let mut text = String::from("==文字==");
            let mut range = selected.clone();
            let mut start = 2;
            // Joining an existing highlight shouldn't leave four adjacent '='.
            if let Some(mark) = self.marks.iter().find(|r| r.end == selected.start) {
                range.start = mark.end - 2;
                text.drain(..2);
                start = 0;
            }
            if self.marks.iter().any(|r| r.start == selected.end) {
                range.end += 2;
                text.truncate(text.len() - 2);
            }
            return Some(Change::new(
                source,
                range,
                text,
                start..start + "文字".len(),
            ));
        }

        let mut affected = selected.clone();
        for m in &self.marks {
            if m.start <= selected.end && m.end >= selected.start {
                affected.start = affected.start.min(m.start);
                affected.end = affected.end.max(m.end);
            }
        }
        // Keep the state per run of visible characters, separating Markdown
        // delimiters from content. Coalesce adjacent marked and unmarked runs
        // before emitting new delimiters, including either side of the selection.
        let mut runs = Vec::new();
        let mut all_marked = true;
        let mut marks = self.marks.iter().peekable();
        for leaf in &self.leaves {
            let mut at = leaf.start.max(affected.start);
            let end = leaf.end.min(affected.end);
            while at < end {
                while marks.peek().is_some_and(|m| m.end <= at) {
                    marks.next();
                }
                let mut marked = false;
                let mut next = end;
                if let Some(m) = marks.peek() {
                    if m.start > at {
                        next = next.min(m.start);
                    } else if at < m.start + 2 || at >= m.end - 2 {
                        at += 2;
                        continue;
                    } else {
                        marked = true;
                        next = next.min(m.end - 2);
                    }
                }
                let chosen = selected.contains(&at);
                if at < selected.start {
                    next = next.min(selected.start);
                } else if chosen {
                    next = next.min(selected.end);
                }
                if chosen && !source[at..next].trim().is_empty() {
                    all_marked &= marked;
                }
                runs.push((at..next, marked, chosen));
                at = next;
            }
        }
        let mut out = String::new();
        let mut first = None;
        let mut last = 0;
        let mut prev = affected.start;
        let mut on = false;
        let mut edges = self
            .marks
            .iter()
            .flat_map(|r| [r.start, r.end - 2])
            .filter(|&i| affected.contains(&i))
            .peekable();
        for (r, was, chosen) in runs {
            let active = if chosen {
                !all_marked && !source[r.clone()].trim().is_empty()
            } else {
                was
            };
            let mut gap = String::new();
            while let Some(&i) = edges.peek().filter(|&&i| i < r.start) {
                gap.push_str(&source[prev..i]);
                prev = i + 2;
                edges.next();
            }
            gap.push_str(&source[prev..r.start]);
            if on && (!active || !gap.is_empty()) {
                out.push_str("==");
                on = false;
            }
            out.push_str(&gap);
            if active && !on {
                out.push_str("==");
                on = true;
            }
            if chosen {
                first.get_or_insert(out.len());
            }
            out.push_str(&source[r.clone()]);
            if chosen {
                last = out.len();
            }
            prev = r.end;
        }
        if on {
            out.push_str("==");
        }
        for i in edges {
            out.push_str(&source[prev..i]);
            prev = i + 2;
        }
        out.push_str(&source[prev..affected.end]);
        Some(Change::new(source, affected, out, first?..last))
    }
}

fn indent_note(text: &str) -> String {
    text.trim()
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .split('\n')
        .enumerate()
        .map(|(i, line)| {
            if i == 0 || line.is_empty() {
                line.to_string()
            } else {
                format!("    {line}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn insert_note(source: &str, at: Range<usize>, typed: bool, content: &str) -> Change {
    // Reserve identifiers even for unresolved references. Inserting a new
    // footnote must never give an unrelated, broken reference a new meaning.
    let used: HashSet<_> = source
        .match_indices("[^")
        .filter_map(|(i, _)| {
            let tail = &source[i + 2..];
            let digits = tail.bytes().take_while(u8::is_ascii_digit).count();
            (tail.as_bytes().get(digits) == Some(&b']')).then(|| &tail[..digits])
        })
        .collect();
    let id = (1..)
        .find(|i| !used.contains(i.to_string().as_str()))
        .unwrap();
    let mut end = at.end;
    if !typed {
        // A visual selection ends before the hidden closing delimiter. Keep
        // the reference outside a surrounding link or inline format.
        let syntax = Syntax::parse(source);
        let mut ends = vec![];
        for (event, span) in
            pulldown_cmark::Parser::new_ext(source, super::OPTIONS).into_offset_iter()
        {
            use pulldown_cmark::{Event, TagEnd};
            if span.start >= at.end || span.end <= at.end {
                continue;
            }
            let close = match event {
                Event::End(TagEnd::Emphasis) => span.end - 1,
                Event::End(TagEnd::Strong | TagEnd::Strikethrough) => span.end - 2,
                Event::End(TagEnd::Link) => {
                    let Some((label, _)) = source[span.clone()].rsplit_once("](") else {
                        continue;
                    };
                    span.start + label.len()
                }
                _ => continue,
            };
            ends.push((close, span.end));
        }
        ends.extend(syntax.marks.iter().map(|r| (r.end - 2, r.end)));
        ends.sort_unstable();
        for (close, after) in ends {
            if close <= end && end < after {
                end = after;
            }
        }
    }
    let start = if typed { at.start } else { end };
    let mut text = format!("[^{id}]");
    let caret = text.len();
    text.push_str(&source[end..]);
    if !text.ends_with('\n') {
        text.push('\n');
    }
    if !text.ends_with("\n\n") {
        text.push('\n');
    }
    text.push_str(&format!("[^{id}]: {}", indent_note(content)));
    if source.ends_with('\n') {
        text.push('\n');
    }
    Change::new(source, start..source.len(), text, caret..caret)
}

pub fn edit_note(source: &str, definition: &Definition, content: &str, at: usize) -> Change {
    let range = definition.range.start + definition.prefix..definition.range.end;
    let text = indent_note(content);
    let caret = if at <= range.start {
        source[..at].encode_utf16().count()
    } else {
        source[..range.start].encode_utf16().count()
            + text.encode_utf16().count()
            + source[range.end..at.max(range.end)].encode_utf16().count()
    };
    Change {
        range,
        text,
        selection: (caret, 0),
    }
}

pub fn callout(
    source: &str,
    at: Range<usize>,
    typed: bool,
    current: bool,
    kind: Option<Alert>,
) -> Change {
    let start = source[..at.start].rfind('\n').map_or(0, |i| i + 1);
    let end = if at.start < at.end && source[..at.end].ends_with('\n') {
        at.end - 1
    } else {
        source[at.end..]
            .find('\n')
            .map_or(source.len(), |i| at.end + i)
    };
    let mut raw = source[start..end].to_owned();
    if typed {
        raw.replace_range(at.start - start..at.end - start, "");
    }
    let mut text = String::new();
    if !current && start > 0 && !source[..start].ends_with("\n\n") {
        text.push('\n');
    }
    if let Some(kind) = kind {
        text.push_str(&format!("> [!{}]\n", Callout::get(kind).name));
    }
    if current {
        let body = raw.split_once('\n').map_or("", |(_, body)| body);
        if kind.is_some() {
            text.push_str(body);
        } else {
            for (i, line) in body.split('\n').enumerate() {
                if i > 0 {
                    text.push('\n');
                }
                let rest = line.trim_start_matches(' ').strip_prefix('>');
                text.push_str(rest.map_or(line, |s| s.strip_prefix(' ').unwrap_or(s)));
            }
        }
    } else {
        for (i, line) in raw.split('\n').enumerate() {
            if i > 0 {
                text.push('\n');
            }
            text.push('>');
            if !line.is_empty() {
                text.push(' ');
                text.push_str(line);
            }
        }
        if raw.is_empty() {
            text.push(' ');
        }
    }
    let caret = text.len();
    if !current && end < source.len() && !source[end..].starts_with("\n\n") {
        text.push('\n');
    }
    Change::new(source, start..end, text, caret..caret)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn apply(raw: &str, edit: Change) -> String {
        let mut after = raw.to_owned();
        after.replace_range(edit.range, &edit.text);
        assert!(byte_range(&after, edit.selection.0, edit.selection.1).is_some());
        after
    }
    #[test]
    fn selection_toggles_only_visible_text() {
        for (raw, part, expected) in [
            ("🌊==春天==", "春", "🌊春==天=="),
            ("==第一二三==", "一二", "==第==一二==三=="),
            ("==春==天", "春==天", "==春天=="),
            ("春==天==", "春==天", "==春天=="),
            ("==春==天", "天", "==春天=="),
            ("==春天==", "春天", "春天"),
            ("==春天==", "==春天==", "春天"),
            (
                "**春**\n\n[天](link) `code`。",
                "**春**\n\n[天](link) `code`。",
                "**==春==**\n\n[==天==](link) `code`==。==",
            ),
            ("==春==\n\n> [!TIP]\n> 花", "春", "春\n\n> [!TIP]\n> 花"),
        ] {
            let start = raw.find(part).unwrap();
            let change = Syntax::parse(raw)
                .highlight(raw, start..start + part.len(), false)
                .unwrap();
            assert_eq!(apply(raw, change), expected, "{raw}");
        }
        assert!(Syntax::parse("`x`").highlight("`x`", 0..3, false).is_none());
        assert_eq!(byte_range("月🌊夜", 1, 2), Some(3..7));
        assert_eq!(byte_range("月🌊夜", 1, 1), None);
    }
    #[test]
    fn create_edit_and_share_a_note() {
        let raw = "🌊月色真美\n\n[^1]: 原先的\n\n未定义[^2]";
        let end = raw.find('\n').unwrap();
        let created = insert_note(raw, 4..end, false, "**一**\n\n二\n三");
        assert_eq!(created.selection, (10, 0));
        let raw = apply(raw, created);
        assert!(raw.starts_with("🌊月色真美[^3]"));
        let syntax = Syntax::parse(&raw);
        let note = syntax.definition(1).unwrap();
        assert_eq!(note.content(&raw), "**一**\n\n二\n三");
        let updated = apply(&raw, edit_note(&raw, note, "新的", end));
        assert!(updated.ends_with("[^3]: 新的"));
        assert!(updated.contains("[^1]: 原先的"));
    }
    #[test]
    fn callout_keeps_paragraphs_and_is_reversible() {
        let raw = "前\n\n一\n\n**二**\n\n后";
        let end = raw.find("\n\n后").unwrap();
        let add = apply(raw, callout(raw, 5..end, false, false, Some(Alert::Tip)));
        assert_eq!(add, "前\n\n> [!TIP]\n> 一\n>\n> **二**\n\n后");
        let (r, _) = Syntax::parse(&add).alerts.remove(0);
        let changed = apply(&add, callout(&add, r, false, true, Some(Alert::Note)));
        let (r, _) = Syntax::parse(&changed).alerts.remove(0);
        assert_eq!(
            apply(&changed, callout(&changed, r, false, true, None)),
            raw
        );
        assert_eq!(
            apply("/tip", callout("/tip", 0..4, true, false, Some(Alert::Tip))),
            "> [!TIP]\n> "
        );
    }
}
