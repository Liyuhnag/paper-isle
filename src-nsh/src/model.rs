// Keep disk versions separate from drafts. A watcher can update any open project
// while the user is editing, including while a picker or CLI request is open.
use crate::files::{self, Edit, Note, Projects, Result, Snapshot};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};
use uuid::Uuid;

pub fn filename(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

pub fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

pub fn ext(path: &str) -> String {
    files::extension(Path::new(path))
}

pub fn markdown(path: &str) -> bool {
    matches!(ext(path).as_str(), "md" | "mkd" | "mdown" | "markdown")
}

pub fn relative_link(source: &str, url: &str) -> Option<String> {
    let decoded = percent_encoding::percent_decode_str(url.split(['?', '#']).next()?)
        .decode_utf8()
        .ok()?;
    if decoded.starts_with('/') || decoded.contains(['\\', ':']) {
        return None;
    }
    let mut parts: Vec<_> = parent(source)
        .split('/')
        .filter(|p| !p.is_empty())
        .collect();
    for part in decoded.split('/') {
        match part {
            "" | "." => (),
            ".." => {
                parts.pop()?;
            }
            name if files::component(name) => parts.push(name),
            _ => return None,
        }
    }
    Some(parts.join("/"))
}

pub struct Document {
    pub modified: std::time::SystemTime,
    pub id: Uuid,
    pub text: String,
    saved: String,
    bom: bool,
    newline: &'static str,
    pub version: String,
    pub conflict: Option<Note>,
    pub missing: bool,
    pub revision: u64,
}

impl Document {
    fn new(note: Note) -> Self {
        let raw = note.raw;
        let newline = match raw.find(['\r', '\n']).map(|i| &raw[i..]) {
            Some(s) if s.starts_with("\r\n") => "\r\n",
            Some(s) if s.starts_with('\r') => "\r",
            _ => "\n",
        };
        let bom = raw.starts_with('\u{feff}');
        let text = raw
            .strip_prefix('\u{feff}')
            .unwrap_or(&raw)
            .replace("\r\n", "\n")
            .replace('\r', "\n");
        Self {
            modified: note.modified,
            id: Uuid::new_v4(),
            saved: text.clone(),
            text,
            bom,
            newline,
            version: note.version,
            conflict: None,
            missing: false,
            revision: 0,
        }
    }

    pub fn dirty(&self) -> bool {
        self.missing || self.conflict.is_some() || self.text != self.saved
    }

    pub fn raw(&self) -> String {
        self.encode(&self.text)
    }

    fn encode(&self, text: &str) -> String {
        let mut out = if self.bom {
            String::from('\u{feff}')
        } else {
            String::new()
        };
        out.push_str(&text.replace('\n', self.newline));
        out
    }

    // A bulk path change must not normalize even a single unrelated newline.
    fn with_updated_paths(&self, root: &Path, path: &str, text: &str) -> Result<String> {
        if files::digest(self.raw().as_bytes()) == self.version {
            return Ok(self.encode(text));
        }
        let original =
            fs::read_to_string(files::resolve(root, path, false)?).map_err(files::error)?;
        if files::digest(original.as_bytes()) != self.version {
            return Err("磁盘上的文稿已变化".into());
        }
        let mut raw = String::new();
        if self.bom {
            raw.push('\u{feff}');
        }
        let mut lines = text.split('\n');
        for sep in regex::Regex::new(r"\r\n?|\n").unwrap().find_iter(&original) {
            raw.push_str(lines.next().ok_or("文稿换行已变化")?);
            raw.push_str(sep.as_str());
        }
        raw.push_str(lines.next().ok_or("文稿换行已变化")?);
        if lines.next().is_some() {
            return Err("文稿换行已变化".into());
        }
        Ok(raw)
    }

    fn replace(&mut self, note: Note) {
        let (id, revision) = (self.id, self.revision);
        *self = Self::new(note);
        self.id = id;
        self.revision = revision + 1;
    }

    pub fn reload(&mut self) {
        if let Some(note) = self.conflict.take() {
            self.replace(note)
        }
    }

    fn merge(&mut self, note: Note) {
        self.missing = false;
        if note.version == self.version {
            self.conflict = None;
        } else if self.text != self.saved && self.raw() != note.raw {
            self.conflict = Some(note);
        } else {
            self.replace(note);
        }
    }
}

pub struct Library {
    pub references: crate::references::Index,
    pub id: String,
    pub name: String,
    pub root: PathBuf,
    pub docs: BTreeMap<String, Document>,
    pub folders: Vec<String>,
    pub expanded: HashSet<String>,
    pub images: Vec<String>,
    pub collapsed: bool,
    pub trail: Vec<Uuid>,
    pub position: usize,
    pub active: String,
    pub scanning: bool,
    pub rescan: bool,
    pub trash: Option<(String, String)>,
    pub writes: u64,
}

impl Library {
    pub fn new(root: PathBuf, data: Snapshot) -> Self {
        let mut library = Self {
            references: Default::default(),
            id: data.id.clone(),
            root,
            name: data.name.clone(),
            folders: vec![],
            docs: BTreeMap::new(),
            expanded: HashSet::new(),
            images: vec![],
            collapsed: false,
            trail: vec![],
            position: 0,
            active: String::new(),
            scanning: false,
            rescan: false,
            trash: None,
            writes: 0,
        };
        library.merge(data);
        library
    }

    pub fn versions(&self) -> HashMap<String, String> {
        // A conflict can become a deletion or be resolved by an external revert.
        // Request a fresh copy whenever its version is ambiguous.
        self.docs
            .iter()
            .map(|(p, d)| {
                (
                    p.clone(),
                    if d.conflict.is_some() || d.missing {
                        String::new()
                    } else {
                        d.version.clone()
                    },
                )
            })
            .collect()
    }

    pub fn select(&mut self, file: String) {
        let mut dir = parent(&file);
        while !dir.is_empty() {
            self.expanded.insert(dir.into());
            dir = parent(dir);
        }
        if let Some(d) = self.docs.get(&file)
            && self.trail.get(self.position) != Some(&d.id)
        {
            self.trail.truncate(self.position + 1);
            self.trail.push(d.id);
            self.position = self.trail.len() - 1;
        }
        self.active = file;
    }

    pub fn relocate(&mut self, from: String, to: String) -> bool {
        let mut renamed = false;
        if self.expanded.remove(&from) {
            self.expanded.insert(to.clone());
        }
        if self.docs.contains_key(&to) {
            return false;
        }
        if let Some(mut doc) = self.docs.remove(&from) {
            if ext(&from) != ext(&to) {
                doc.revision += 1;
            }
            if self.active == from {
                self.active = to.clone();
                renamed = true;
            }
            self.docs.insert(to, doc);
        }
        renamed
    }

    pub fn merge(&mut self, data: Snapshot) {
        let mut changed = HashSet::new();
        let mut renamed = false;
        for (from, to) in data.moved {
            changed.insert(from.clone());
            changed.insert(to.clone());
            renamed |= self.relocate(from, to);
        }
        for path in data.removed {
            changed.insert(path.clone());
            if let Some(d) = self.docs.get_mut(&path) {
                if d.dirty() {
                    d.missing = true;
                    d.conflict = None;
                } else {
                    self.docs.remove(&path);
                }
            }
        }
        for note in data.notes {
            changed.insert(note.path.clone());
            if let Some(doc) = self.docs.get_mut(&note.path) {
                doc.merge(note);
            } else {
                self.docs.insert(note.path.clone(), Document::new(note));
            }
        }
        for path in changed {
            self.index_article(&path);
        }
        self.folders = data.folders;
        self.images = data.images;
        if !self.docs.contains_key(&self.active) {
            let first = self.docs.keys().min_by_key(|p| {
                let readme = markdown(p)
                    && filename(p)
                        .split('.')
                        .next()
                        .is_some_and(|s| s.eq_ignore_ascii_case("readme"));
                (p.contains('/'), !readme, !markdown(p))
            });
            self.select(first.cloned().unwrap_or_default());
        } else if renamed {
            self.select(self.active.clone());
        }
        self.scanning = false;
    }

    pub fn save(&mut self, projects: &Projects, path: &str) -> Result<()> {
        let doc = self.docs.get_mut(path).ok_or("请选择文稿")?;
        if doc.missing || doc.conflict.is_some() {
            return Err("原稿已变化，请先另存副本或载入磁盘版本".into());
        }
        if !doc.dirty() {
            return Ok(());
        }
        doc.version = projects.edit(
            &self.id,
            path,
            Edit::Save {
                version: doc.version.clone(),
                text: doc.raw(),
            },
        )?;
        doc.saved.clone_from(&doc.text);
        doc.modified = std::time::SystemTime::now();
        self.writes += 1;
        Ok(())
    }

    pub fn update_paths(&mut self, projects: &Projects, path: &str, text: String) -> Result<()> {
        let doc = self.docs.get_mut(path).ok_or("文稿已移动")?;
        if doc.missing || doc.conflict.is_some() {
            return Err("原稿已变化".into());
        }
        let version = doc.version.clone();
        if doc.dirty() {
            // Unrelated draft edits must remain unsaved.
            projects.edit(&self.id, path, Edit::Verify { version })?;
        } else {
            let raw = doc.with_updated_paths(&self.root, path, &text)?;
            doc.version = projects.edit(&self.id, path, Edit::Save { version, text: raw })?;
            doc.saved.clone_from(&text);
            self.writes += 1;
        }
        doc.revision += 1;
        self.edit_draft(path, text);
        Ok(())
    }

    pub fn create(&mut self, projects: &Projects, path: String) -> Result<()> {
        self.create_article(projects, &path)?;
        self.select(path);
        Ok(())
    }
    pub fn create_article(&mut self, projects: &Projects, path: &str) -> Result<()> {
        if self.docs.contains_key(path) {
            return Err("同名文稿或草稿已存在".into());
        }
        let version = projects.edit(
            &self.id,
            path,
            Edit::Create {
                text: String::new(),
            },
        )?;
        self.docs.insert(
            path.to_owned(),
            Document::new(Note {
                modified: std::time::SystemTime::now(),
                path: path.to_owned(),
                version,
                raw: String::new(),
            }),
        );
        self.index_article(path);
        self.writes += 1;
        Ok(())
    }

    pub fn dirty(&self) -> bool {
        self.docs.values().any(Document::dirty)
    }
}

#[derive(Default, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Mark {
    pub quote: String,
    pub thought: String,
    pub start: u32,
    pub page: usize,
    pub offset: f32,
    pub bookmark: bool,
}

#[derive(Default, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Reading {
    pub progress: f32,
    // Position in rendered UTF-16 text. Older scroll positions and PDF page
    // numbers remain separate so existing native.json files still load.
    pub anchor: Option<u32>,
    pub marks: Vec<Mark>,
    pub offset: f32,
    pub page: usize,
}

impl Reading {
    pub fn export(&self, path: &str) -> String {
        let mut out = format!("# {path} · 阅读笔记\n");
        for m in &self.marks {
            let title = if m.bookmark { "书签" } else { "摘录" };
            let page = if m.page > 0 {
                format!(" · 第 {} 页", m.page)
            } else {
                String::new()
            };
            out.push_str(&format!(
                "\n## {title}{page}\n\n> {}\n\n{}\n",
                m.quote.replace('\n', "\n> "),
                m.thought
            ));
        }
        out
    }
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub books: Vec<crate::shelf::Entry>,
    pub size: f32,
    pub read_size: f32,
    pub read_width: f32,
    pub read_leading: f32,
    pub read_theme: usize,
    pub read_columns: usize,
    pub left: f32,
    pub right: f32,
    pub theme: usize,
    pub wenkai: bool,
    pub dark: bool,
    pub family: String,
    pub custom: serde_json::Value,
    pub commands: crate::shortcuts::Config,
    #[serde(skip_serializing)]
    pub shortcuts: HashMap<String, String>,
    pub aliases: bool,
    pub provider: String,
    pub agents: crate::assistant::AgentPrefs,
    pub reading: HashMap<String, Reading>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            books: vec![],
            size: 17.,
            read_size: 20.,
            read_width: 700.,
            read_leading: 1.95,
            read_theme: 0,
            read_columns: 0,
            left: 0.,
            right: 0.,
            theme: 0,
            wenkai: true,
            dark: false,
            family: String::new(),
            custom: serde_json::Value::Null,
            commands: Default::default(),
            shortcuts: HashMap::new(),
            aliases: true,
            provider: "codex".into(),
            agents: Default::default(),
            reading: HashMap::new(),
        }
    }
}

pub fn read<T: serde::de::DeserializeOwned + Default>(path: &Path) -> T {
    fs::read(path)
        .ok()
        .and_then(|data| serde_json::from_slice(&data).ok())
        .unwrap_or_default()
}

pub fn persist(path: &Path, data: &impl Serialize) -> Result<()> {
    fs::create_dir_all(path.parent().ok_or("无效目录")?).map_err(files::error)?;
    files::atomic_write(
        path,
        &serde_json::to_vec(data).map_err(|_| "本机记录保存失败")?,
        true,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn note(text: &str) -> Note {
        Note {
            modified: std::time::UNIX_EPOCH,
            path: "文档.md".into(),
            version: files::digest(text.as_bytes()),
            raw: text.into(),
        }
    }
    #[test]
    fn normalize_in_editor_and_restore_on_disk() {
        for (raw, normalized) in [
            ("\u{feff}甲\r\n乙", "甲\n乙"),
            ("甲\r乙", "甲\n乙"),
            ("甲\n乙", "甲\n乙"),
            ("", ""),
        ] {
            let doc = Document::new(note(raw));
            assert_eq!(doc.text, normalized);
            assert_eq!(doc.raw(), raw);
        }
    }
    #[test]
    fn conflicts_never_overwrite_a_draft_and_resolve_when_disk_matches() {
        let mut doc = Document::new(note("初稿"));
        let id = doc.id;
        doc.text = "修改".into();
        doc.merge(note("外部改动"));
        assert_eq!(doc.text, "修改");
        assert!(doc.dirty() && doc.conflict.is_some());
        doc.merge(note("初稿"));
        assert!(doc.conflict.is_none() && doc.dirty());
        doc.merge(note("修改"));
        assert!(!doc.dirty());
        doc.text = "草稿".into();
        doc.merge(note("外部版本"));
        doc.reload();
        assert_eq!(id, doc.id);
        assert_eq!(doc.text, "外部版本");
        assert!(!doc.dirty());
    }
    #[test]
    fn markdown_paths_never_escape_a_project() {
        assert_eq!(
            relative_link("甲/乙.md", "../图%20片.png#页").as_deref(),
            Some("图 片.png")
        );
        for path in [
            "/etc/hosts",
            "../../x.md",
            "%2e%2e/%2e%2e/x",
            "file:///tmp/x",
            "https://a.com/a",
            "../.git/config",
            "%5c%5cserver",
        ] {
            assert!(relative_link("甲/乙.md", path).is_none(), "{path}");
        }
    }
    #[test]
    fn reading_export_preserves_multiline_quotes_and_thoughts() {
        let mark = Mark {
            quote: "一\n二".into(),
            thought: "想法".into(),
            page: 3,
            ..Default::default()
        };
        let state = Reading {
            marks: vec![mark],
            ..Default::default()
        };
        let text = state.export("书.pdf");
        assert!(text.contains("> 一\n> 二") && text.contains("第 3 页") && text.contains("想法"));
    }
}
