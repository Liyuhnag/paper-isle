// Convert the ordered XHTML spine to the existing native Markdown reader.
// Archive paths are only lookup keys. Only generated raster filenames are
// written to the private staging directory. No scripts or external resources.
use super::storage::{Entry, title};
use crate::files::{self, Result};
use roxmltree::{Document, Node};
use std::{
    collections::HashMap,
    fs,
    io::{Cursor, Read},
    path::Path,
};
use zip::ZipArchive;

const MIB: u64 = 1024 * 1024;
struct Package<'a> {
    zip: ZipArchive<Cursor<&'a [u8]>>,
    remaining: u64,
    folder: &'a Path,
    images: HashMap<String, String>,
}
fn resolve(base: &str, link: &str) -> Option<String> {
    let path = percent_encoding::percent_decode_str(link.split(['?', '#']).next()?)
        .decode_utf8()
        .ok()?;
    if path.is_empty() || path.starts_with('/') || path.contains([':', '\\', '\0']) {
        return None;
    }
    let mut parts: Vec<_> = base.split('/').collect();
    parts.pop();
    for piece in path.split('/') {
        match piece {
            "" | "." => (),
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(piece),
        }
    }
    Some(parts.join("/"))
}
fn xml(data: &str) -> Result<Document<'_>> {
    Document::parse_with_options(
        data,
        roxmltree::ParsingOptions {
            nodes_limit: 400_000,
            ..Default::default()
        },
    )
    .map_err(|_| "电子书的章节或目录格式不正确".to_string())
}
fn attr<'n, 's>(node: Node<'n, 's>, name: &str) -> Option<&'n str> {
    node.attributes()
        .find(|a| a.name() == name)
        .map(|a| a.value())
}
impl Package<'_> {
    fn read(&mut self, key: &str, limit: u64) -> Result<Vec<u8>> {
        let item = self
            .zip
            .by_name(key)
            .map_err(|_| "EPUB 缺少资源或不支持此加密格式")?;
        if item.encrypted()
            || !item.is_file()
            || item.is_symlink()
            || item.enclosed_name().is_none()
        {
            return Err("不支持加密或包含特殊文件的 EPUB".into());
        }
        let cap = self.remaining.min(limit);
        if item.size() > cap {
            return Err("EPUB 解压后超过大小限制".into());
        }
        let mut data = Vec::new();
        item.take(cap + 1)
            .read_to_end(&mut data)
            .map_err(|_| "无法读取 EPUB 内容")?;
        if data.len() as u64 > cap {
            return Err("EPUB 解压后超过大小限制".into());
        }
        self.remaining -= data.len() as u64;
        Ok(data)
    }
    fn text(&mut self, key: &str, limit: u64) -> Result<String> {
        let data = self.read(key, limit)?;
        let text = String::from_utf8(data).map_err(|_| "EPUB 章节需要使用 UTF-8 编码")?;
        Ok(text
            .replace("&nbsp;", "&#160;")
            .replace("&mdash;", "—")
            .replace("&hellip;", "…"))
    }
    fn image(&mut self, path: &str) -> Option<String> {
        if let Some(name) = self.images.get(path) {
            return Some(name.clone());
        }
        let ext = files::extension(Path::new(path));
        if self.images.len() >= 400
            || !matches!(ext.as_str(), "jpg" | "jpeg" | "gif" | "png" | "webp")
        {
            return None;
        }
        let bytes = self.read(path, 10 * MIB).ok()?;
        if !(bytes.starts_with(b"\xff\xd8\xff")
            || bytes.starts_with(b"\x89PNG\r\n\x1a\n")
            || bytes.starts_with(b"GIF8")
            || (bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP")))
        {
            return None;
        }
        let name = format!("illustration-{}.{}", self.images.len(), ext);
        fs::write(self.folder.join(&name), bytes).ok()?;
        self.images.insert(path.to_string(), name.clone());
        Some(name)
    }
    fn render(
        &mut self,
        node: Node<'_, '_>,
        path: &str,
        target: &mut String,
        level: usize,
    ) -> Result<()> {
        if level > 96 || target.len() > 16 * MIB as usize {
            return Err("EPUB 正文过长或嵌套过深".into());
        }
        if node.is_text() {
            if let Some(text) = node.text() {
                for c in text.chars() {
                    if c.is_whitespace() {
                        if !target.is_empty() && !target.ends_with([' ', '\n']) {
                            target.push(' ')
                        }
                    } else {
                        if matches!(
                            c,
                            '*' | '_' | '[' | ']' | '`' | '<' | '>' | '\\' | '#' | '~'
                        ) {
                            target.push('\\')
                        }
                        target.push(c)
                    }
                }
            }
            return Ok(());
        }
        if !node.is_element() || node.has_attribute("hidden") {
            return Ok(());
        }
        let tag = node.tag_name().name();
        if matches!(
            tag,
            "script"
                | "style"
                | "head"
                | "iframe"
                | "object"
                | "embed"
                | "audio"
                | "video"
                | "nav"
                | "noscript"
        ) {
            return Ok(());
        }
        if tag == "br" {
            target.push_str("  \n");
            return Ok(());
        }
        if matches!(tag, "img" | "image") {
            let alt = attr(node, "alt")
                .unwrap_or("")
                .replace(['[', ']', '\n'], " ");
            if let Some(name) = attr(node, "src")
                .or_else(|| attr(node, "href"))
                .and_then(|src| resolve(path, src))
                .and_then(|p| self.image(&p))
            {
                separate(target);
                target.push_str(&format!("![{alt}]({name})\n\n"));
            } else {
                target.push_str(&alt)
            }
            return Ok(());
        }
        let block = matches!(
            tag,
            "h1" | "h2"
                | "h3"
                | "h4"
                | "h5"
                | "h6"
                | "section"
                | "article"
                | "p"
                | "div"
                | "blockquote"
                | "li"
                | "tr"
                | "pre"
                | "figure"
                | "figcaption"
                | "hr"
        );
        if block {
            separate(target)
        }
        match tag {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                target.push_str(&"#".repeat((tag.as_bytes()[1] - b'0') as usize));
                target.push(' ')
            }
            "li" => target.push_str("- "),
            "td" | "th" if !target.ends_with('\n') => target.push_str(" · "),
            "hr" => target.push_str("---"),
            _ => (),
        }
        let marker = match tag {
            "b" | "strong" => "**",
            "i" | "em" => "*",
            "code" => "`",
            _ => "",
        };
        target.push_str(marker);
        for child in node.children() {
            self.render(child, path, target, level + 1)?
        }
        target.push_str(marker);
        if block {
            separate(target)
        }
        Ok(())
    }
}
fn separate(s: &mut String) {
    while s.ends_with(' ') {
        s.pop();
    }
    if !s.is_empty() && !s.ends_with('\n') {
        s.push('\n')
    }
    if !s.is_empty() && !s.ends_with("\n\n") {
        s.push('\n')
    }
}

pub fn convert(data: &[u8], folder: &Path, book: &mut Entry) -> Result<String> {
    let zip = ZipArchive::new(Cursor::new(data)).map_err(|_| "无法读取 EPUB 压缩包")?;
    if zip.len() > 10_000 {
        return Err("EPUB 文件数量超过限制".into());
    }
    if zip.index_for_name("META-INF/encryption.xml").is_some() {
        return Err("暂不支持含加密资源的 EPUB".into());
    }
    let mut pkg = Package {
        zip,
        remaining: 80 * MIB,
        folder,
        images: HashMap::new(),
    };
    let container = pkg.text("META-INF/container.xml", MIB)?;
    let opf = xml(&container)?
        .descendants()
        .find(|n| n.has_tag_name("rootfile"))
        .and_then(|n| attr(n, "full-path"))
        .and_then(|p| resolve("", p))
        .ok_or("未找到 EPUB 目录")?;
    let content = pkg.text(&opf, 4 * MIB)?;
    let doc = xml(&content)?;
    let metadata = |tag: &str| {
        doc.descendants()
            .find(|n| n.tag_name().name() == tag)
            .and_then(|n| n.text())
            .map(title)
            .filter(|s| !s.is_empty())
    };
    if let Some(name) = metadata("title") {
        book.title = name;
    }
    book.author = metadata("creator").unwrap_or_default();
    let cover_id = doc
        .descendants()
        .find(|n| n.attribute("name") == Some("cover"))
        .and_then(|n| attr(n, "content"));
    let mut files = HashMap::new();
    for n in doc.descendants().filter(|n| n.has_tag_name("item")) {
        if let (Some(id), Some(p)) = (
            attr(n, "id"),
            attr(n, "href").and_then(|v| resolve(&opf, v)),
        ) {
            if Some(id) == cover_id
                || attr(n, "properties")
                    .is_some_and(|v| v.split_whitespace().any(|s| s == "cover-image"))
            {
                book.cover = pkg.image(&p)
            }
            files.insert(id, p);
        }
    }
    let mut md = String::new();
    for n in doc
        .descendants()
        .filter(|n| n.has_tag_name("itemref") && n.attribute("linear") != Some("no"))
    {
        let file = attr(n, "idref")
            .and_then(|v| files.get(v))
            .ok_or("EPUB 的章节缺失")?;
        let source = pkg.text(file, 10 * MIB)?;
        let chapter = xml(&source)?;
        let body = chapter
            .descendants()
            .find(|e| e.has_tag_name("body"))
            .ok_or("EPUB 缺少章节正文")?;
        separate(&mut md);
        pkg.render(body, file, &mut md, 0)?;
    }
    if md.trim().is_empty() {
        return Err("EPUB 没有可阅读的正文".into());
    }
    Ok(md.trim().to_owned())
}

#[cfg(any(test, feature = "smoke"))]
pub fn sample() -> Vec<u8> {
    use std::io::Write;
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (path, data) in [
        (
            "META-INF/container.xml",
            r#"<container><rootfiles><rootfile full-path="OPS/item.opf"/></rootfiles></container>"#,
        ),
        (
            "OPS/item.opf",
            r#"<package xmlns="http://www.idpf.org/2007/opf" xmlns:dc="urn:dc"><metadata><dc:title>岛上的两天</dc:title><dc:creator>纸屿</dc:creator></metadata><manifest><item id="cover" properties="cover-image" href="cover.png"/><item id="b" href="b.xhtml"/><item id="a" href="a.xhtml"/></manifest><spine><itemref idref="a"/><itemref idref="b"/></spine></package>"#,
        ),
        (
            "OPS/b.xhtml",
            r#"<html><body><h2>第二天</h2><p>回到岸上。</p></body></html>"#,
        ),
        (
            "OPS/a.xhtml",
            r#"<html xmlns="http://www.w3.org/1999/xhtml"><body><script>unsafe()</script><h1>第一天</h1><p>从港口出发。</p><img src="cover.png" alt="小岛"/><img src="https://example.invalid/abc.png" alt="帆"/></body></html>"#,
        ),
    ] {
        out.start_file(path, zip::write::SimpleFileOptions::default())
            .unwrap();
        out.write_all(data.as_bytes()).unwrap();
    }
    out.start_file("OPS/cover.png", zip::write::SimpleFileOptions::default())
        .unwrap();
    out.write_all(include_bytes!("../../icons/128x128.png"))
        .unwrap();
    out.finish().unwrap().into_inner()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spine_order_title_and_non_executable_content() {
        let dir = tempfile::tempdir().unwrap();
        let entry = super::super::storage::install(
            dir.path(),
            super::super::storage::Input::Memory("本地.epub".into(), sample()),
        )
        .unwrap();
        assert_eq!(entry.title, "岛上的两天");
        assert_eq!(entry.author, "纸屿");
        let cover = entry.cover.as_ref().unwrap();
        assert_eq!(
            fs::read(entry.folder(dir.path()).unwrap().join(cover)).unwrap(),
            include_bytes!("../../icons/128x128.png")
        );
        let text = fs::read_to_string(entry.folder(dir.path()).unwrap().join("book.md")).unwrap();
        assert!(text.find("第一天").unwrap() < text.find("第二天").unwrap());
        assert!(!text.contains("unsafe()") && !text.contains("https:"));
        assert_eq!(
            resolve("OPS/data/ch.xhtml", "../image%20name.jpg").unwrap(),
            "OPS/image name.jpg"
        );
        assert!(resolve("OPS/data/ch.xhtml", "../../../data").is_none());
        assert!(resolve("OPS/pack.opf", "/etc/shadow").is_none());
    }
}
