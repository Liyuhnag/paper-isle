use crate::storage::Profile;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{self, Read, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    sync::Mutex,
};
use tempfile::NamedTempFile;
use uuid::Uuid;

pub type Result<T> = std::result::Result<T, String>;

#[derive(Default)]
pub struct Projects(pub Mutex<HashMap<String, Project>>);

// Use file identity only for unambiguous moves within this open project.
// Equal contents alone do not mean two files share a draft or conversation.
#[derive(Clone, Copy, Eq, PartialEq, Hash)]
struct Identity(u64, u64, Option<std::time::SystemTime>, bool);

fn identity(meta: &fs::Metadata) -> Identity {
    Identity(meta.dev(), meta.ino(), meta.created().ok(), meta.is_dir())
}

pub struct Project {
    watcher: Option<notify::RecommendedWatcher>,
    identities: HashMap<String, Identity>,
    pub root: PathBuf,
    pub profile: Profile,
    // Trash paths are chosen by the host. A restore only accepts a receipt issued here.
    pub trash: HashMap<String, PathBuf>,
}

impl Project {
    // Atomic saves replace the inode even when the path stays the same.
    fn written(&mut self, relative: &str, path: &Path, text: &str) -> String {
        if let Ok(meta) = path.symlink_metadata() {
            self.identities.insert(relative.into(), identity(&meta));
        }
        digest(text.as_bytes())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub id: String,
    pub name: String,
    pub preference_key: String,
    pub folders: Vec<String>,
    pub notes: Vec<Note>,
    pub images: Vec<String>,
    pub skipped: usize,
    pub removed: Vec<String>,
    pub moved: HashMap<String, String>,
    pub image_versions: HashMap<String, String>,
    pub unavailable: HashSet<String>,
    pub watching: bool,
    #[serde(skip)]
    identities: HashMap<String, Identity>,
    pub storage: Option<crate::storage::Settings>,
}

#[derive(Serialize)]
pub struct Note {
    #[serde(skip)]
    pub modified: std::time::SystemTime,
    pub path: String,
    pub raw: String,
    pub version: String,
}

pub fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub fn error(e: io::Error) -> String {
    match e.kind() {
        io::ErrorKind::AlreadyExists => "目标位置已有同名文件或文件夹".into(),
        io::ErrorKind::NotFound => "文件或目录已移动，请重新打开项目".into(),
        io::ErrorKind::PermissionDenied => "没有权限访问该文件或目录".into(),
        _ => format!("文件操作失败（{}）", e),
    }
}

pub fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

pub(crate) fn document(path: &Path) -> bool {
    matches!(
        extension(path).as_str(),
        "md" | "markdown" | "mkd" | "mdown" | "yaml" | "yml" | "xml" | "txt" | "pdf"
    )
}

const PDF_LIMIT: u64 = 128 * 1024 * 1024;

// A project snapshot contains only PDF metadata. Load the bytes only
// when the user actually opens that document.
fn pdf_version(meta: &fs::Metadata) -> String {
    format!(
        "pdf-{}-{}-{}-{}",
        meta.ino(),
        meta.len(),
        meta.mtime(),
        meta.mtime_nsec()
    )
}

pub fn image_mime(path: &Path) -> Option<&'static str> {
    Some(match extension(path).as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "svg" => "image/svg+xml",
        "avif" => "image/avif",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "webp" => "image/webp",
        _ => return None,
    })
}

pub fn component(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && name != "node_modules"
        && !name.contains(['/', '\\', ':', '\0'])
}

fn ensure_dir(path: &Path, create: bool) -> Result<()> {
    if create
        && let Err(e) = fs::create_dir(path)
        && e.kind() != io::ErrorKind::AlreadyExists
    {
        return Err(error(e));
    }
    if !fs::symlink_metadata(path).map_err(error)?.is_dir() {
        return Err("无法访问符号链接或非目录路径".into());
    }
    Ok(())
}

// Never follow symlinks from user-supplied relative paths, including inside image directories.
pub fn resolve(root: &Path, relative: &str, create_parents: bool) -> Result<PathBuf> {
    let mut path = root.to_owned();
    if path.canonicalize().map_err(error)? != root {
        return Err("项目目录已改变".into());
    }
    let mut parts = relative.split('/').peekable();
    while let Some(part) = parts.next() {
        if !component(part) {
            return Err("请输入项目内有效的文件名或目录".into());
        }
        path.push(part);
        if parts.peek().is_some() {
            ensure_dir(&path, create_parents)?;
        }
    }
    match path.symlink_metadata() {
        Ok(meta) if !meta.is_file() && !meta.is_dir() => return Err("不支持链接或特殊文件".into()),
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(error(e)),
        _ => (),
    }
    Ok(path)
}

impl Snapshot {
    fn skip(&mut self, path: String) {
        self.skipped += 1;
        self.unavailable.insert(path);
    }
    fn unavailable(&self, path: &str) -> bool {
        Path::new(path)
            .ancestors()
            .any(|p| p.to_str().is_some_and(|p| self.unavailable.contains(p)))
    }
    fn record_moves(&mut self, previous: &mut HashMap<String, Identity>) {
        let mut known = HashMap::new();
        for (path, id) in previous.iter() {
            known
                .entry(id)
                .and_modify(|v| *v = None)
                .or_insert(Some(path));
        }
        let mut seen = HashSet::new();
        for (path, id) in &self.identities {
            if let Some(Some(old)) = known.get(id) {
                if !seen.insert(id) {
                    self.moved.remove(*old);
                } else if !previous.contains_key(path)
                    && !self.identities.contains_key(*old)
                    && !self.unavailable(old)
                {
                    self.moved.insert((*old).clone(), path.clone());
                }
            }
        }
        if self.skipped > 0 {
            for (path, id) in previous.iter() {
                if self.unavailable(path) {
                    self.identities.insert(path.clone(), *id);
                }
            }
        }
        *previous = std::mem::take(&mut self.identities);
    }

    fn collect(&mut self, dir: &Path, prefix: &str, budget: &mut u64) -> Result<()> {
        let mut items = fs::read_dir(dir)
            .map_err(error)?
            .collect::<io::Result<Vec<_>>>()
            .map_err(error)?;
        items.sort_by_key(|item| item.file_name());
        for item in items {
            let Ok(name) = item.file_name().into_string() else {
                continue;
            };
            if !component(&name) {
                continue;
            }
            let path = item.path();
            let relative = format!("{prefix}{name}");
            let Ok(kind) = item.file_type() else {
                self.skip(relative);
                continue;
            };
            if !kind.is_dir()
                && !(kind.is_file() && (document(&path) || image_mime(&path).is_some()))
            {
                continue;
            }
            let Ok(meta) = item.metadata() else {
                self.skip(relative);
                continue;
            };
            if kind.is_dir() {
                self.identities.insert(relative.clone(), identity(&meta));
                self.folders.push(relative.clone());
                if self
                    .collect(&path, &format!("{relative}/"), budget)
                    .is_err()
                {
                    self.skip(relative);
                }
            } else if extension(&path) == "pdf" {
                self.identities.insert(relative.clone(), identity(&meta));
                self.notes.push(Note {
                    modified: meta.modified().unwrap_or(std::time::UNIX_EPOCH),
                    path: relative,
                    raw: String::new(),
                    version: pdf_version(&meta),
                });
            } else if image_mime(&path).is_some() {
                self.image_versions.insert(
                    relative.clone(),
                    format!("{}-{}-{}", meta.ino(), meta.mtime(), meta.mtime_nsec()),
                );
                self.images.push(relative);
            } else {
                let length = meta.len();
                if length > 16 * 1024 * 1024 || length > *budget {
                    self.skip(relative);
                    continue;
                }
                match fs::read_to_string(&path) {
                    Ok(raw) => {
                        *budget -= length;
                        self.identities.insert(relative.clone(), identity(&meta));
                        self.notes.push(Note {
                            modified: meta.modified().unwrap_or(std::time::UNIX_EPOCH),
                            version: digest(raw.as_bytes()),
                            path: relative,
                            raw,
                        });
                    }
                    Err(_) => self.skip(relative),
                }
            }
        }
        Ok(())
    }
}

impl Projects {
    pub fn lock(&self) -> Result<std::sync::MutexGuard<'_, HashMap<String, Project>>> {
        self.0.lock().map_err(|_| "项目暂时不可用".into())
    }
    pub fn open(
        &self,
        root: PathBuf,
        changes: tokio::sync::mpsc::UnboundedSender<String>,
    ) -> Result<Snapshot> {
        let root = root.canonicalize().map_err(error)?;
        let key = digest(root.as_os_str().as_encoded_bytes());
        let name = root
            .file_name()
            .ok_or("请选择具体的项目目录")?
            .to_string_lossy()
            .into_owned();
        let profile = Profile::load(&key)?;
        let id = Uuid::new_v4().to_string();
        let watcher = crate::watch::start(&root, id.clone(), changes).ok();
        let mut data = Self::scan(
            &root,
            id,
            name,
            format!("desktop:{key}"),
            profile.settings.clone(),
        )?;
        data.watching = watcher.is_some();
        let mut projects = self.lock()?;
        if projects.values().any(|p| p.root == root) {
            return Err("该项目已打开".into());
        }
        projects.insert(
            data.id.clone(),
            Project {
                watcher,
                identities: std::mem::take(&mut data.identities),
                root,
                profile,
                trash: HashMap::new(),
            },
        );
        Ok(data)
    }
    // A private publication is read-only, never added to recent projects,
    // watched for changes or associated with a storage account.
    pub fn publication(&self, root: PathBuf, title: String, file: &str) -> Result<Snapshot> {
        let id = Uuid::new_v4().to_string();
        let mut snap = Self::scan(&root, id.clone(), title, String::new(), None)?;
        snap.notes.retain(|note| note.path == file);
        if snap.notes.len() != 1 {
            return Err("书籍副本不可用，请重新导入".into());
        }
        self.lock()?.insert(
            id,
            Project {
                root,
                watcher: None,
                identities: HashMap::new(),
                profile: Profile::default(),
                trash: HashMap::new(),
            },
        );
        Ok(snap)
    }
    fn scan(
        root: &Path,
        id: String,
        name: String,
        preference_key: String,
        storage: Option<crate::storage::Settings>,
    ) -> Result<Snapshot> {
        let mut data = Snapshot {
            id,
            name,
            preference_key,
            folders: vec![],
            notes: vec![],
            images: vec![],
            skipped: 0,
            removed: vec![],
            moved: HashMap::new(),
            identities: HashMap::new(),
            unavailable: HashSet::new(),
            image_versions: HashMap::new(),
            watching: false,
            storage,
        };
        data.collect(root, "", &mut (64 * 1024 * 1024))?;
        Ok(data)
    }

    // Only send changed document bodies to the workspace. Missing and skipped
    // entries differ: unreadable/oversized documents must never look deleted.
    pub fn refresh(&self, id: String, mut versions: HashMap<String, String>) -> Result<Snapshot> {
        let root = self.lock()?.get(&id).ok_or("项目已关闭")?.root.clone();
        if root.canonicalize().map_err(error)? != root {
            return Err("项目目录已变化，请重新打开。".into());
        }
        let mut data = Self::scan(&root, id, String::new(), String::new(), None)?;
        data.notes
            .retain(|note| versions.remove(&note.path).as_ref() != Some(&note.version));
        for path in versions.into_keys() {
            if path.split('/').all(component) && !data.unavailable(&path) {
                data.removed.push(path);
            }
        }
        let mut projects = self.lock()?;
        let project = projects.get_mut(&data.id).ok_or("项目已关闭")?;
        data.watching = project.watcher.is_some();
        data.record_moves(&mut project.identities);
        Ok(data)
    }

    pub fn pdf(&self, id: &str, relative: &str, version: &str) -> Result<Vec<u8>> {
        let root = self.lock()?.get(id).ok_or("项目已关闭")?.root.clone();
        let path = resolve(&root, relative, false)?;
        if extension(&path) != "pdf" {
            return Err("请选择 PDF 文件".into());
        }
        let file = fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW)
            .open(&path)
            .map_err(error)?;
        let meta = file.metadata().map_err(error)?;
        if !meta.is_file() || pdf_version(&meta) != version {
            return Err("PDF 已变化，请重新读取项目".into());
        }
        if meta.len() > PDF_LIMIT {
            return Err("暂时只能阅读 128 MiB 以内的 PDF".into());
        }
        let mut data = Vec::with_capacity(meta.len() as usize);
        file.take(PDF_LIMIT + 1)
            .read_to_end(&mut data)
            .map_err(error)?;
        if data.len() as u64 != meta.len() {
            return Err("PDF 已变化，请重新读取项目".into());
        }
        Ok(data)
    }

    pub fn image(&self, id: &str, relative: &str) -> Result<(&'static str, Vec<u8>)> {
        let root = self.lock()?.get(id).ok_or("项目已关闭")?.root.clone();
        let path = resolve(&root, relative, false)?;
        let mime = image_mime(&path).ok_or("图片格式不受支持")?;
        Ok((mime, fs::read(path).map_err(error)?))
    }
}

pub fn atomic_write(path: &Path, data: &[u8], replace: bool) -> Result<()> {
    let mut temp = NamedTempFile::new_in(path.parent().ok_or("无效路径")?).map_err(error)?;
    temp.write_all(data).map_err(error)?;
    if replace && path.exists() {
        let meta = path.symlink_metadata().map_err(error)?;
        if !meta.is_file() || meta.permissions().readonly() {
            return Err("文件不可写".into());
        }
        temp.as_file()
            .set_permissions(meta.permissions())
            .map_err(error)?;
    }
    temp.as_file().sync_all().map_err(error)?;
    if replace {
        temp.persist(path)
    } else {
        temp.persist_noclobber(path)
    }
    .map_err(|e| error(e.error))?;
    Ok(())
}

fn verify(path: &Path, version: &str) -> Result<()> {
    if !document(path) {
        return Err("不支持的文件类型".into());
    }
    let current = if extension(path) == "pdf" {
        pdf_version(&path.symlink_metadata().map_err(error)?)
    } else {
        digest(&fs::read(path).map_err(error)?)
    };
    if current != version {
        return Err("磁盘上的文件已被修改，未覆盖。请先另存为副本，再重新打开项目。".into());
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn move_exclusive(from: &Path, to: &Path) -> Result<()> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    let c_path = |p: &Path| CString::new(p.as_os_str().as_bytes()).map_err(|_| "无效路径");
    let (source, target) = (c_path(from)?, c_path(to)?);
    // SAFETY: both C strings remain valid through this synchronous system call.
    if unsafe { libc::renamex_np(source.as_ptr(), target.as_ptr(), libc::RENAME_EXCL) } != 0 {
        return Err(error(io::Error::last_os_error()));
    }
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn move_exclusive(from: &Path, to: &Path) -> Result<()> {
    if to.try_exists().map_err(error)? {
        return Err("目标已存在".into());
    }
    fs::rename(from, to).map_err(error)
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Edit {
    Verify {
        version: String,
    },
    Folder,
    Create {
        text: String,
    },
    Save {
        version: String,
        text: String,
    },
    RenameFolder {
        to: String,
    },
    Move {
        version: String,
        destination: String,
        to: String,
    },
    Trash {
        version: String,
    },
    Restore {
        receipt: String,
    },
}

impl Projects {
    pub fn edit(&self, id: &str, relative: &str, op: Edit) -> Result<String> {
        let mut projects = self.lock()?;
        let project = projects.get_mut(id).ok_or("项目已关闭")?;
        let path = resolve(&project.root, relative, false)?;
        match op {
            Edit::Verify { version } => verify(&path, &version)?,
            Edit::Folder => fs::create_dir(path).map_err(error)?,
            Edit::Create { text } => {
                if extension(&path) != "md" {
                    return Err("仅支持新建 Markdown 笔记".into());
                }
                atomic_write(&path, text.as_bytes(), false)?;
                return Ok(project.written(relative, &path, &text));
            }
            Edit::Save { version, text } => {
                if matches!(extension(&path).as_str(), "pdf" | "txt") {
                    return Err("阅读材料只读".into());
                }
                verify(&path, &version)?;
                atomic_write(&path, text.as_bytes(), true)?;
                return Ok(project.written(relative, &path, &text));
            }
            Edit::RenameFolder { to } => {
                let target = resolve(&project.root, &to, false)?;
                if !path.is_dir() || target.parent() != path.parent() {
                    return Err("无效的目录名称".into());
                }
                move_exclusive(&path, &target)?;
            }
            Edit::Move {
                version,
                destination,
                to,
            } => {
                let target = resolve(
                    &projects.get(&destination).ok_or("目标项目已关闭")?.root,
                    &to,
                    false,
                )?;
                if !document(&target)
                    || (extension(&target) == "pdf") != (extension(&path) == "pdf")
                {
                    return Err("不支持的文件类型".into());
                }
                verify(&path, &version)?;
                move_exclusive(&path, &target)?;
            }
            Edit::Trash { version } => {
                verify(&path, &version)?;
                let dir = project.root.join(".paper-isle-trash");
                ensure_dir(&dir, true)?;
                let receipt = Uuid::new_v4().to_string();
                let dest = dir.join(&receipt);
                fs::create_dir(&dest).map_err(error)?;
                let target = dest.join(path.file_name().ok_or("无效文件名")?);
                move_exclusive(&path, &target)?;
                projects
                    .get_mut(id)
                    .unwrap()
                    .trash
                    .insert(receipt.clone(), target);
                return Ok(receipt);
            }
            Edit::Restore { receipt } => {
                if !document(&path) {
                    return Err("无效的文件类型".into());
                }
                let source = project.trash.get(&receipt).ok_or("此文件无法撤销")?;
                ensure_dir(&project.root.join(".paper-isle-trash"), false)?;
                ensure_dir(source.parent().unwrap(), false)?;
                if !source.symlink_metadata().map_err(error)?.is_file() {
                    return Err("无法恢复此文件".into());
                }
                move_exclusive(source, &path)?;
                let _ = fs::remove_dir(source.parent().unwrap());
                projects.get_mut(id).unwrap().trash.remove(&receipt);
            }
        }
        Ok(String::new())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use tempfile::TempDir;

    pub(crate) fn project() -> (TempDir, Projects, PathBuf) {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let projects = Projects::default();
        projects.lock().unwrap().insert(
            "p".into(),
            Project {
                watcher: None,
                identities: HashMap::new(),
                root: root.clone(),
                profile: Profile::default(),
                trash: HashMap::new(),
            },
        );
        (temp, projects, root)
    }

    fn create(text: &str) -> Edit {
        Edit::Create { text: text.into() }
    }

    #[test]
    fn refresh_returns_new_changed_and_deleted_documents_only() {
        let (_dir, projects, root) = project();
        let mut versions = HashMap::new();
        for name in ["keep.md", "edit.md", "removed.md", "invalid.md"] {
            versions.insert(
                name.to_string(),
                projects.edit("p", name, create("old")).unwrap(),
            );
        }
        fs::write(root.join("edit.md"), "new").unwrap();
        fs::write(root.join("invalid.md"), [0xff]).unwrap();
        fs::remove_file(root.join("removed.md")).unwrap();
        fs::write(root.join("added.md"), "created").unwrap();
        let snapshot = projects.refresh("p".into(), versions).unwrap();
        assert_eq!(snapshot.removed, ["removed.md"]);
        assert_eq!(snapshot.skipped, 1);
        assert_eq!(snapshot.notes.len(), 2);
        assert_eq!(snapshot.notes[0].raw, "created");
        assert_eq!(snapshot.notes[1].raw, "new");
    }

    #[test]
    fn track_moved_folders_and_files_across_saves_but_not_identical_copies() {
        let (_temp, projects, root) = project();
        fs::create_dir(root.join("原目录")).unwrap();
        fs::write(root.join("原目录/手记.md"), "first").unwrap();
        fs::write(root.join("副本.md"), "same").unwrap();
        projects.refresh("p".into(), HashMap::new()).unwrap();
        let version = projects
            .edit(
                "p",
                "原目录/手记.md",
                Edit::Save {
                    version: digest(b"first"),
                    text: "same".into(),
                },
            )
            .unwrap();
        fs::rename(root.join("原目录"), root.join("归档")).unwrap();
        fs::rename(root.join("归档/手记.md"), root.join("归档/笔记.md")).unwrap();
        fs::copy(root.join("副本.md"), root.join("另一个副本.md")).unwrap();
        fs::remove_file(root.join("副本.md")).unwrap();
        let versions = HashMap::from([
            ("原目录/手记.md".into(), version.clone()),
            ("副本.md".into(), version),
        ]);
        let data = projects.refresh("p".into(), versions).unwrap();
        assert_eq!(data.moved.len(), 2);
        assert_eq!(data.moved["原目录"], "归档");
        assert_eq!(data.moved["原目录/手记.md"], "归档/笔记.md");
        assert_eq!(data.removed.len(), 2);
        assert_eq!(data.notes.len(), 2);
    }

    #[test]
    fn ambiguous_links_and_missing_roots_never_retarget_drafts() {
        let (_temp, projects, root) = project();
        fs::write(root.join("原文.md"), "first").unwrap();
        projects.refresh("p".into(), HashMap::new()).unwrap();
        fs::rename(root.join("原文.md"), root.join("新文.md")).unwrap();
        fs::hard_link(root.join("新文.md"), root.join("另一个.md")).unwrap();
        let data = projects
            .refresh(
                "p".into(),
                HashMap::from([("原文.md".into(), digest(b"first"))]),
            )
            .unwrap();
        assert!(data.moved.is_empty());
        projects.lock().unwrap().get_mut("p").unwrap().root = root.join("消失的目录");
        assert!(projects.refresh("p".into(), HashMap::new()).is_err());
    }

    #[test]
    fn pdf_is_lazy_versioned_and_read_only() {
        let (_dir, projects, root) = project();
        let path = root.join("论文.PDF");
        let data = b"%PDF-1.5\xff";
        fs::write(&path, data).unwrap();
        fs::write(root.join("书.txt"), "读到这里").unwrap();
        let snapshot = projects.refresh("p".into(), HashMap::new()).unwrap();
        assert_eq!(snapshot.notes.len(), 2);
        let pdf = snapshot
            .notes
            .iter()
            .find(|n| n.path == "论文.PDF")
            .unwrap();
        assert_eq!(pdf.raw, "");
        let read = || projects.pdf("p", &pdf.path, &pdf.version);
        assert_eq!(read().unwrap(), data);
        assert!(projects.pdf("p", "../论文.PDF", &pdf.version).is_err());
        assert!(projects.pdf("p", "书.txt", &pdf.version).is_err());
        for note in &snapshot.notes {
            assert!(
                projects
                    .edit(
                        "p",
                        &note.path,
                        Edit::Save {
                            version: note.version.clone(),
                            text: String::new()
                        }
                    )
                    .is_err()
            );
        }
        assert_eq!(fs::read(&path).unwrap(), data);
        fs::write(&path, b"%PDF changed").unwrap();
        assert!(read().is_err());
        fs::File::create(&path)
            .unwrap()
            .set_len(PDF_LIMIT + 1)
            .unwrap();
        assert!(
            projects
                .pdf("p", &pdf.path, &pdf_version(&path.metadata().unwrap()))
                .unwrap_err()
                .contains("128 MiB")
        );
    }

    #[test]
    fn creates_markdown_only_and_preserves_external_changes() {
        let (_dir, projects, root) = project();
        assert!(projects.edit("p", "x.yml", create("test")).is_err());
        let version = projects.edit("p", "笔记.md", create("# 初稿")).unwrap();
        assert!(projects.edit("p", "笔记.md", create("overwrite")).is_err());
        let raw = "\u{feff}# 新文档\r\n";
        let version = projects
            .edit(
                "p",
                "笔记.md",
                Edit::Save {
                    version,
                    text: raw.into(),
                },
            )
            .unwrap();
        let path = root.join("笔记.md");
        assert_eq!(fs::read_to_string(&path).unwrap(), raw);
        let verify = || {
            projects.edit(
                "p",
                "笔记.md",
                Edit::Verify {
                    version: version.clone(),
                },
            )
        };
        assert!(verify().is_ok());
        fs::write(&path, "另一程序").unwrap();
        assert!(verify().is_err());
        assert!(
            projects
                .edit(
                    "p",
                    "笔记.md",
                    Edit::Save {
                        version: version.clone(),
                        text: "本地".into()
                    }
                )
                .is_err()
        );
        assert!(
            projects
                .edit("p", "笔记.md", Edit::Trash { version })
                .is_err()
        );
        assert_eq!(fs::read_to_string(path).unwrap(), "另一程序");
    }

    #[test]
    fn directory_move_trash_and_restore_never_clobber() {
        let (_dir, projects, root) = project();
        projects.edit("p", "文件夹", Edit::Folder).unwrap();
        projects
            .edit(
                "p",
                "文件夹",
                Edit::RenameFolder {
                    to: "新目录".into(),
                },
            )
            .unwrap();
        let version = projects.edit("p", "a.md", create("a")).unwrap();
        let to = "新目录/b.md";
        projects
            .edit(
                "p",
                "a.md",
                Edit::Move {
                    version: version.clone(),
                    destination: "p".into(),
                    to: to.into(),
                },
            )
            .unwrap();
        assert_eq!(fs::read_to_string(root.join(to)).unwrap(), "a");
        let receipt = projects.edit("p", to, Edit::Trash { version }).unwrap();
        assert!(!root.join(to).exists());
        projects.edit("p", to, create("b")).unwrap();
        assert!(
            projects
                .edit(
                    "p",
                    to,
                    Edit::Restore {
                        receipt: receipt.clone()
                    }
                )
                .is_err()
        );
        assert_eq!(fs::read_to_string(root.join(to)).unwrap(), "b");
        projects
            .edit("p", "a.md", Edit::Restore { receipt })
            .unwrap();
        assert_eq!(fs::read_to_string(root.join("a.md")).unwrap(), "a");
    }

    #[test]
    fn project_boundaries_and_image_writes() {
        let (_dir, projects, root) = project();
        for path in [
            "../escape.md",
            "/tmp/escape.md",
            "dir//test.md",
            ".git/notes.md",
            "node_modules/test.md",
            "a\\b.md",
        ] {
            assert!(projects.edit("p", path, create("no")).is_err());
        }
        assert!(projects.edit("unknown", "a.md", create("no")).is_err());
        let path = resolve(&root, "assets/图片/雾.png", true).unwrap();
        atomic_write(&path, b"png", false).unwrap();
        assert!(atomic_write(&path, b"second", false).is_err());
        let (mime, data) = projects.image("p", "assets/图片/雾.png").unwrap();
        assert_eq!(mime, "image/png");
        assert_eq!(data, b"png");
        assert!(projects.image("p", "a.md").is_err());
    }

    #[test]
    #[cfg(unix)]
    fn rejects_links_at_any_depth() {
        use std::os::unix::fs::symlink;
        let (_dir, projects, root) = project();
        let outside = tempfile::tempdir().unwrap();
        symlink(outside.path(), root.join("linked")).unwrap();
        assert!(projects.edit("p", "linked/a.md", create("no")).is_err());
        assert!(resolve(&root, "linked/img/tmp.png", true).is_err());
        assert!(!outside.path().join("img").exists());
        let target = outside.path().join("a.md");
        fs::write(&target, "original").unwrap();
        symlink(&target, root.join("a.md")).unwrap();
        assert!(
            projects
                .edit(
                    "p",
                    "a.md",
                    Edit::Save {
                        version: digest(b"original"),
                        text: "no".into()
                    }
                )
                .is_err()
        );
        assert_eq!(fs::read_to_string(target).unwrap(), "original");
    }
}
