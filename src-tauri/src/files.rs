use crate::storage::Profile;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};
use tempfile::NamedTempFile;
use uuid::Uuid;

pub type Result<T> = std::result::Result<T, String>;

#[derive(Default)]
pub struct Projects(pub Mutex<HashMap<String, Project>>);

pub struct Project {
    pub root: PathBuf,
    pub profile: Profile,
    // Trash paths are chosen by the host. A restore only accepts a receipt issued here.
    pub trash: HashMap<String, PathBuf>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub id: String,
    name: String,
    preference_key: String,
    folders: Vec<String>,
    notes: Vec<Note>,
    images: Vec<String>,
    skipped: usize,
    storage: Option<crate::storage::Settings>,
}

#[derive(Serialize)]
struct Note {
    path: String,
    raw: String,
    version: String,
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

fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

fn document(path: &Path) -> bool {
    matches!(
        extension(path).as_str(),
        "md" | "markdown" | "mkd" | "mdown" | "yaml" | "yml" | "xml"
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
    if create {
        if let Err(e) = fs::create_dir(path) {
            if e.kind() != io::ErrorKind::AlreadyExists {
                return Err(error(e));
            }
        }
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
            let kind = item.file_type().map_err(error)?;
            if kind.is_dir() {
                self.folders.push(relative.clone());
                if self
                    .collect(&path, &format!("{relative}/"), budget)
                    .is_err()
                {
                    self.skipped += 1;
                }
            } else if kind.is_file() && image_mime(&path).is_some() {
                self.images.push(relative);
            } else if kind.is_file() && document(&path) {
                // Bound the initial IPC snapshot. Images are served lazily on a separate protocol.
                let length = item.metadata().map_err(error)?.len();
                if length > 16 * 1024 * 1024 || length > *budget {
                    self.skipped += 1;
                    continue;
                }
                match fs::read_to_string(&path) {
                    Ok(raw) => {
                        *budget -= length;
                        self.notes.push(Note {
                            version: digest(raw.as_bytes()),
                            path: relative,
                            raw,
                        });
                    }
                    Err(_) => self.skipped += 1,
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
    pub fn open(&self, root: PathBuf) -> Result<Snapshot> {
        let root = root.canonicalize().map_err(error)?;
        let key = digest(root.as_os_str().as_encoded_bytes());
        let name = root
            .file_name()
            .ok_or("请选择具体的项目目录")?
            .to_string_lossy()
            .into_owned();
        let profile = Profile::load(&key)?;
        let mut data = Snapshot {
            id: Uuid::new_v4().to_string(),
            name,
            preference_key: format!("desktop:{key}"),
            folders: vec![],
            notes: vec![],
            images: vec![],
            skipped: 0,
            storage: profile.settings.clone(),
        };
        data.collect(&root, "", &mut (64 * 1024 * 1024))?;
        let mut projects = self.lock()?;
        if projects.values().any(|p| p.root == root) {
            return Err("该项目已打开".into());
        }
        projects.insert(
            data.id.clone(),
            Project {
                root,
                profile,
                trash: HashMap::new(),
            },
        );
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
    if digest(&fs::read(path).map_err(error)?) != version {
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
        let project = projects.get(id).ok_or("项目已关闭")?;
        let path = resolve(&project.root, relative, false)?;
        match op {
            Edit::Folder => fs::create_dir(path).map_err(error)?,
            Edit::Create { text } => {
                if extension(&path) != "md" {
                    return Err("仅支持新建 Markdown 笔记".into());
                }
                atomic_write(&path, text.as_bytes(), false)?;
                return Ok(digest(text.as_bytes()));
            }
            Edit::Save { version, text } => {
                verify(&path, &version)?;
                atomic_write(&path, text.as_bytes(), true)?;
                return Ok(digest(text.as_bytes()));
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
                if !document(&target) {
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
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn project() -> (TempDir, Projects, PathBuf) {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let projects = Projects::default();
        projects.lock().unwrap().insert(
            "p".into(),
            Project {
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
        fs::write(&path, "另一程序").unwrap();
        assert!(projects
            .edit(
                "p",
                "笔记.md",
                Edit::Save {
                    version: version.clone(),
                    text: "本地".into()
                }
            )
            .is_err());
        assert!(projects
            .edit("p", "笔记.md", Edit::Trash { version })
            .is_err());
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
        assert!(projects
            .edit(
                "p",
                to,
                Edit::Restore {
                    receipt: receipt.clone()
                }
            )
            .is_err());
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
        assert!(projects
            .edit(
                "p",
                "a.md",
                Edit::Save {
                    version: digest(b"original"),
                    text: "no".into()
                }
            )
            .is_err());
        assert_eq!(fs::read_to_string(target).unwrap(), "original");
    }
}
