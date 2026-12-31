// A shelf owns copies. Importing never registers the source folder as a project
// or grants access to other documents in it.
use super::{catalog, epub};
use crate::files::{self, Result};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Read,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

const TEXT_LIMIT: usize = 16 * 1024 * 1024;
const BOOK_LIMIT: usize = 128 * 1024 * 1024;

#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq, Eq)]
pub enum Format {
    Markdown,
    Text,
    Pdf,
    Epub,
}
impl Format {
    pub fn label(self) -> &'static str {
        match self {
            Self::Markdown => "Markdown",
            Self::Text => "TXT",
            Self::Pdf => "PDF",
            Self::Epub => "EPUB",
        }
    }
    pub fn filename(self) -> &'static str {
        match self {
            Self::Markdown | Self::Epub => "book.md",
            Self::Text => "book.txt",
            Self::Pdf => "book.pdf",
        }
    }
    fn of(path: &Path) -> Result<Self> {
        match files::extension(path).as_str() {
            "md" | "markdown" | "mdown" | "mkd" => Ok(Self::Markdown),
            "txt" => Ok(Self::Text),
            "pdf" => Ok(Self::Pdf),
            "epub" => Ok(Self::Epub),
            _ => Err("支持 EPUB、TXT、PDF 和 Markdown 文件".into()),
        }
    }
    fn limit(self) -> usize {
        if matches!(self, Self::Text | Self::Markdown) {
            TEXT_LIMIT
        } else {
            BOOK_LIMIT
        }
    }
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Entry {
    pub id: String,
    pub title: String,
    pub author: String,
    pub format: Format,
    pub cover: Option<String>,
}
impl Entry {
    pub fn key(&self) -> String {
        format!("book:{}", self.id)
    }
    pub fn folder(&self, app: &Path) -> Result<PathBuf> {
        if self.id.len() != 64 || !self.id.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err("书籍编号无效".into());
        }
        let root = app.canonicalize().map_err(files::error)?;
        files::resolve(
            &root,
            &format!("Books/{}/{}", self.id, self.format.filename()),
            false,
        )?
        .parent()
        .map(Path::to_owned)
        .ok_or("书籍目录不可用".into())
    }
}

pub enum Input {
    Path(PathBuf),
    Memory(String, Vec<u8>),
    Catalog(&'static catalog::Work),
    Draft(PathBuf, String, Vec<u8>),
}
impl Input {
    pub fn name(&self) -> String {
        match self {
            Self::Path(p) => p
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            Self::Memory(n, _) => n.clone(),
            Self::Catalog(work) => format!("{}.md", work.entry.title),
            Self::Draft(_, path, _) => crate::model::filename(path).to_owned(),
        }
    }
}

pub fn title(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(120)
        .collect()
}
fn decode(data: &[u8]) -> Result<String> {
    use encoding_rs::{GBK, UTF_16BE, UTF_16LE};
    let text = if let Ok(s) = std::str::from_utf8(data) {
        s.to_owned()
    } else {
        let charset = if data.starts_with(&[0xff, 0xfe]) {
            UTF_16LE
        } else if data.starts_with(&[0xfe, 0xff]) {
            UTF_16BE
        } else {
            GBK
        };
        let (s, _, bad) = charset.decode(data);
        if bad {
            return Err("请将文本另存为 UTF-8 再导入".into());
        }
        s.into_owned()
    };
    if text.contains('\0') {
        return Err("不是有效的文本文件".into());
    }
    if text.trim_start_matches('\u{feff}').trim().is_empty() {
        return Err("文件没有可阅读的内容".into());
    }
    Ok(text)
}

pub fn identifier(data: &[u8], format: Format) -> String {
    files::digest(format!("{}:{}", format.label(), files::digest(data)).as_bytes())
}

pub fn install(app: &Path, input: Input) -> Result<Entry> {
    let name = input.name();
    let kind = Format::of(Path::new(&name))?;
    let limit = kind.limit();
    let mut published = None;
    let mut source = None;
    let bytes = match input {
        Input::Catalog(work) => {
            published = Some(work);
            work.text.as_bytes().to_vec()
        }
        Input::Draft(root, path, data) => {
            source = Some((root, path));
            data
        }
        Input::Path(path) => {
            if let Some(base) = path.parent().and_then(|p| p.canonicalize().ok()) {
                source = Some((base, name.clone()))
            }
            let file = fs::OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                .open(path)
                .map_err(files::error)?;
            let meta = file.metadata().map_err(files::error)?;
            if !meta.is_file() {
                return Err("请选择普通文件".into());
            }
            if meta.len() > limit as u64 {
                return Err(format!("文件超过 {} MiB", limit / 1024 / 1024));
            }
            let mut bytes = Vec::with_capacity(meta.len() as usize);
            file.take(limit as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(files::error)?;
            bytes
        }
        Input::Memory(_, data) => data,
    };
    if bytes.len() > limit {
        return Err(format!("文件超过 {} MiB", limit / 1024 / 1024));
    }
    if bytes.is_empty() {
        return Err("文件为空".into());
    }
    let mut entry = Entry {
        id: identifier(&bytes, kind),
        title: title(
            &Path::new(&name)
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy(),
        ),
        author: String::new(),
        format: kind,
        cover: None,
    };
    if entry.title.is_empty() {
        entry.title = "未命名".into()
    }
    if let Some(work) = published {
        entry = work.entry.clone()
    }
    fs::create_dir_all(app).map_err(files::error)?;
    let app = app.canonicalize().map_err(files::error)?;
    let destination = files::resolve(&app, &format!("Books/{}", entry.id), true)?;
    if destination.exists() {
        let existing: Entry = serde_json::from_slice(
            &fs::read(files::resolve(&destination, "metadata.json", false)?)
                .map_err(files::error)?,
        )
        .map_err(|_| "书籍信息损坏")?;
        if existing.id == entry.id
            && existing.format == kind
            && files::resolve(&destination, kind.filename(), false)?.is_file()
        {
            return Ok(existing);
        }
        return Err("本地书籍副本不完整".into());
    }
    let temp = tempfile::Builder::new()
        .prefix(".import-")
        .tempdir_in(app.join("Books"))
        .map_err(files::error)?;
    let output = temp.path().join(kind.filename());
    match kind {
        Format::Epub => {
            let text = epub::convert(&bytes, temp.path(), &mut entry)?;
            if text.len() > TEXT_LIMIT {
                return Err("EPUB 正文超过 16 MiB".into());
            }
            fs::write(output, text).map_err(files::error)?;
        }
        Format::Pdf => {
            if !bytes.windows(5).take(1024).any(|part| part == b"%PDF-") {
                return Err("不是有效的 PDF 文件".into());
            }
            let thumbnail = crate::pdf::thumbnail(&bytes)
                .ok_or("无法打开此 PDF，请检查文件是否损坏或需要密码")?;
            if !thumbnail.is_empty() {
                fs::write(temp.path().join("illustration-cover.png"), thumbnail)
                    .map_err(files::error)?;
                entry.cover = Some("illustration-cover.png".into());
            }
            fs::write(output, &bytes).map_err(files::error)?;
        }
        Format::Markdown | Format::Text => {
            let mut text = decode(&bytes)?;
            if kind == Format::Markdown
                && let Some((root, path)) = source
            {
                copy_images(&root, &path, &mut text, temp.path())?;
            }
            if text.len() > TEXT_LIMIT {
                return Err("解码后的正文超过 16 MiB".into());
            }
            fs::write(output, text).map_err(files::error)?;
        }
    }
    crate::model::persist(&temp.path().join("metadata.json"), &entry)?;
    fs::rename(temp.path(), destination).map_err(files::error)?;
    Ok(entry)
}

// Resolve only local image links within the authorized directory. Never
// follow symlinks, fetch remote URLs, or use untrusted filenames as output.
fn copy_images(root: &Path, path: &str, text: &mut String, folder: &Path) -> Result<()> {
    use pulldown_cmark::{Event, Parser, Tag};
    let mut images = std::collections::HashMap::new();
    let mut edits = Vec::new();
    let mut budget = 48 * 1024 * 1024u64;
    for (event, range) in Parser::new(text).into_offset_iter() {
        let Event::Start(Tag::Image { dest_url, .. }) = event else {
            continue;
        };
        let Some(local) = crate::model::relative_link(path, &dest_url) else {
            continue;
        };
        let Ok(file) = files::resolve(root, &local, false) else {
            continue;
        };
        let ext = files::extension(&file);
        if files::image_mime(&file).is_none() || ext == "svg" {
            continue;
        }
        let raw = &text[range.clone()];
        let Some(stop) = raw.rfind("](").or_else(|| raw.find(']')) else {
            continue;
        };
        let name = if let Some(name) = images.get(&file) {
            name
        } else {
            let Ok(source) = fs::OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                .open(&file)
            else {
                continue;
            };
            let Ok(meta) = source.metadata() else {
                continue;
            };
            if !meta.is_file() || meta.len() > budget.min(10 * 1024 * 1024) || images.len() >= 400 {
                continue;
            }
            let mut bytes = Vec::new();
            source
                .take(meta.len() + 1)
                .read_to_end(&mut bytes)
                .map_err(files::error)?;
            if bytes.len() as u64 != meta.len() {
                continue;
            }
            let name = format!("illustration-{}.{}", images.len(), ext);
            fs::write(folder.join(&name), &bytes).map_err(files::error)?;
            budget -= meta.len();
            images.entry(file).or_insert(name)
        };
        edits.push((range, format!("{}({name})", &raw[..=stop])));
    }
    for (range, replacement) in edits.into_iter().rev() {
        text.replace_range(range, &replacement)
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_editions_keep_their_name_and_do_not_alias_catalog_keys() {
        let dir = tempfile::tempdir().unwrap();
        let work = &catalog::WORKS[0];
        let store = install(dir.path(), Input::Catalog(work)).unwrap();
        let personal = install(
            dir.path(),
            Input::Memory("我的读本.md".into(), work.text.as_bytes().to_vec()),
        )
        .unwrap();
        assert_eq!(store.title, work.entry.title);
        assert_eq!(personal.title, "我的读本");
        assert_ne!(store.key(), personal.key());
    }

    #[test]
    fn detached_copy_deduplicates_by_contents_and_not_title() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("海风.TXT");
        fs::write(&file, "港口").unwrap();
        let first = install(tmp.path(), Input::Path(file.clone())).unwrap();
        assert_eq!(first.title, "海风");
        let again = install(
            tmp.path(),
            Input::Memory("同一本.txt".into(), "港口".as_bytes().to_vec()),
        )
        .unwrap();
        assert_eq!(first, again);
        fs::write(&file, "夜航").unwrap();
        let next = install(tmp.path(), Input::Path(file)).unwrap();
        assert_ne!(first.id, next.id);
        assert_eq!(
            fs::read_to_string(first.folder(tmp.path()).unwrap().join("book.txt")).unwrap(),
            "港口"
        );
        assert_eq!(decode(&[0xff, 0xfe, 0x41, 0x00]).unwrap(), "A");
        assert_eq!(decode(&[0xc4, 0xe3, 0xba, 0xc3]).unwrap(), "你好");
    }
    #[test]
    fn keeps_only_explicit_images_inside_the_selected_directory() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("article");
        fs::create_dir(&root).unwrap();
        let picture = include_bytes!("../../icons/32x32.png");
        fs::write(root.join("picture.png"), picture).unwrap();
        fs::write(temp.path().join("outside.png"), picture).unwrap();
        std::os::unix::fs::symlink(temp.path().join("outside.png"), root.join("alias.png"))
            .unwrap();
        let source = root.join("讲义.md");
        let md = "![img](picture.png)\n![other](../outside.png)\n![link](alias.png)";
        fs::write(&source, md).unwrap();
        let entry = install(temp.path(), Input::Path(source.clone())).unwrap();
        let dest = entry.folder(temp.path()).unwrap();
        assert_eq!(fs::read_to_string(&source).unwrap(), md);
        assert_eq!(fs::read(dest.join("illustration-0.png")).unwrap(), picture);
        assert!(!dest.join("illustration-1.png").exists());
        assert!(
            fs::read_to_string(dest.join("book.md"))
                .unwrap()
                .starts_with("![img](illustration-0.png)")
        );
    }

    #[test]
    fn rejects_empty_disguised_and_unsupported_files() {
        let tmp = tempfile::tempdir().unwrap();
        for (name, s) in [
            ("test.txt", " "),
            ("a.md", "abc\0def"),
            ("a.pdf", "hello"),
            ("a.epub", "hello"),
            ("a.exe", "hello"),
        ] {
            assert!(
                install(
                    tmp.path(),
                    Input::Memory(name.into(), s.as_bytes().to_vec())
                )
                .is_err()
            );
        }
        let dir = tmp.path().join("Books");
        assert!(!dir.is_dir() || dir.read_dir().unwrap().next().is_none())
    }
}
