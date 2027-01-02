//! Project-local article links. All ranges are UTF-8 byte offsets in the current
//! draft. No backlinks, document identifiers or cached text go into the file.
mod moves;
mod picker;
#[cfg(test)]
mod tests;
mod views;

use crate::model::{self, Library, markdown, parent};
pub use picker::{Request, picker};
use pulldown_cmark::{Event, HeadingLevel, LinkType, Options, Parser, Tag, TagEnd};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    ops::Range,
};
use unicode_normalization::UnicodeNormalization;
pub use views::{decorate_preview, footer, preview};

#[derive(Default)]
pub struct Index {
    articles: BTreeMap<String, Article>,
    sources: HashMap<String, BTreeSet<String>>,
}

struct Article {
    title: String,
    headings: Vec<Heading>,
    links: Vec<Link>,
}

struct Heading {
    title: String,
    anchor: String,
    start: usize,
}

struct Link {
    target: String,
    url: String,
    span: Range<usize>,
    destination: Option<Range<usize>>,
    label: String,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Status {
    Valid,
    MissingFile,
    MissingSection,
}

fn slug(title: &str) -> String {
    title
        .trim()
        .to_lowercase()
        .nfc()
        .collect::<String>()
        .replace(' ', "-")
}

fn encode(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_ascii_control() || " %?#()<>[]\"\\&".contains(c) {
            use std::fmt::Write;
            write!(out, "%{:02X}", c as u8).unwrap();
        } else {
            out.push(c);
        }
    }
    out
}

fn relative(from: &str, to: &str) -> String {
    let a: Vec<_> = parent(from).split('/').filter(|p| !p.is_empty()).collect();
    let b: Vec<_> = to.split('/').collect();
    let shared = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    format!(
        "{}{}",
        "../".repeat(a.len() - shared),
        encode(&b[shared..].join("/"))
    )
}

fn article_path(from: &str, url: &str) -> Option<String> {
    if url.starts_with(['#', '?']) {
        return None;
    }
    let path = model::relative_link(from, url)?;
    (path != from && markdown(&path)).then_some(path)
}

fn fragment(url: &str) -> Option<String> {
    let part = url.split_once('#')?.1;
    (!part.is_empty()).then(|| {
        percent_encoding::percent_decode_str(part)
            .decode_utf8_lossy()
            .into_owned()
    })
}

// Preserve brackets, a possible title, escapes and optional angle delimiters.
// Only rewrite a token whose boundaries we can verify against the parser.
fn destination(body: &str, range: Range<usize>, url: &str, inline: bool) -> Option<Range<usize>> {
    let raw = body.get(range.clone())?;
    // Pulldown usually borrows the exact destination, including for links
    // around images. Prefer its position over looking for delimiters in alt text.
    if let Some(at) = url.as_ptr().addr().checked_sub(body.as_ptr().addr())
        && at >= range.start
        && at + url.len() <= range.end
        && body.get(at..at + url.len()) == Some(url)
    {
        return Some(at..at + url.len());
    }
    for (offset, _) in raw.match_indices(if inline { "](" } else { "]:" }) {
        let tail = raw[offset + 2..].trim_start();
        let token = tail.strip_prefix('<').unwrap_or(tail);
        let start = range.end - token.len();
        if let Some(rest) = token.strip_prefix(url)
            && (rest.is_empty() || rest.starts_with(['>', ')', ' ', '\n', '\t']))
        {
            return Some(start..start + url.len());
        }
    }
    None
}

impl Article {
    fn parse(path: &str, body: &str) -> Self {
        let mut title = None;
        let mut headings = Vec::new();
        let mut used = HashSet::new();
        let mut suffixes = HashMap::new();
        let mut links: Vec<Link> = Vec::new();
        let mut heading = None;
        let mut heading_text = String::new();
        let mut in_link = false;
        let mut image = 0;
        let mut events = Parser::new_ext(
            body,
            Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS,
        )
        .into_offset_iter();
        while let Some((event, span)) = events.next() {
            match event {
                Event::Start(Tag::Heading { level, .. }) => {
                    heading = Some((level, span.start));
                    heading_text.clear();
                }
                Event::End(TagEnd::Heading(_)) => {
                    let Some((level, start)) = heading.take() else {
                        continue;
                    };
                    let name = heading_text.trim();
                    if name.is_empty() {
                        continue;
                    }
                    if level == HeadingLevel::H1 && title.is_none() {
                        title = Some(name.to_owned());
                    }
                    let base = slug(name);
                    let mut anchor = base.clone();
                    while !used.insert(anchor.clone()) {
                        let n = suffixes.entry(base.clone()).or_insert(0);
                        *n += 1;
                        anchor = format!("{base}-{n}");
                    }
                    headings.push(Heading {
                        title: name.to_owned(),
                        anchor,
                        start,
                    });
                }
                Event::Start(Tag::Image { .. }) => image += 1,
                Event::End(TagEnd::Image) => image -= 1,
                Event::Start(Tag::Link {
                    dest_url,
                    link_type,
                    id,
                    ..
                }) if image == 0 => {
                    let Some(target) = article_path(path, &dest_url) else {
                        continue;
                    };
                    let inline = link_type == LinkType::Inline;
                    let definition = if inline {
                        Some(span.clone())
                    } else {
                        events
                            .reference_definitions()
                            .get(&id)
                            .map(|def| def.span.clone())
                    };
                    let destination =
                        definition.and_then(|r| destination(body, r, &dest_url, inline));
                    links.push(Link {
                        target,
                        url: dest_url.into_string(),
                        span,
                        destination,
                        label: String::new(),
                    });
                    in_link = true;
                }
                Event::End(TagEnd::Link) => in_link = false,
                Event::Text(s) | Event::Code(s) => {
                    if heading.is_some() {
                        heading_text.push_str(&s);
                    }
                    if in_link {
                        links.last_mut().unwrap().label.push_str(&s);
                    }
                }
                _ => (),
            }
        }
        Self {
            title: title.unwrap_or_else(|| {
                model::filename(path)
                    .rsplit_once('.')
                    .map_or(path, |x| x.0)
                    .to_owned()
            }),
            headings,
            links,
        }
    }

    fn heading(&self, name: &str) -> Option<&Heading> {
        let anchor = slug(name);
        self.headings.iter().find(|h| h.anchor == anchor)
    }
}

impl Index {
    fn update(&mut self, path: &str, body: Option<&str>) {
        if let Some(old) = self.articles.remove(path) {
            for link in old.links {
                if let Some(sources) = self.sources.get_mut(&link.target) {
                    sources.remove(path);
                    if sources.is_empty() {
                        self.sources.remove(&link.target);
                    }
                }
            }
        }
        if let Some(body) = body.filter(|_| markdown(path)) {
            let article = Article::parse(path, body);
            for link in &article.links {
                self.sources
                    .entry(link.target.clone())
                    .or_default()
                    .insert(path.into());
            }
            self.articles.insert(path.into(), article);
        }
    }

    pub fn status(&self, from: &str, url: &str) -> Option<Status> {
        let target = article_path(from, url)?;
        Some(match self.articles.get(&target) {
            None => Status::MissingFile,
            Some(a) if fragment(url).is_some_and(|f| a.heading(&f).is_none()) => {
                Status::MissingSection
            }
            _ => Status::Valid,
        })
    }

    pub fn heading_start(&self, target: &str, url: &str) -> Option<usize> {
        self.articles
            .get(target)?
            .heading(&fragment(url)?)
            .map(|h| h.start)
    }
}

impl Library {
    pub fn index_article(&mut self, path: &str) {
        let text = self
            .docs
            .get(path)
            .filter(|d| !d.missing)
            .map(|d| d.text.as_str());
        self.references.update(path, text);
    }

    pub fn edit_draft(&mut self, path: &str, text: String) {
        if let Some(d) = self.docs.get_mut(path) {
            d.text = text;
            d.modified = std::time::SystemTime::now();
            self.index_article(path);
        }
    }
}
