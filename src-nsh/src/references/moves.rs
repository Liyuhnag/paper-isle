use super::*;
use crate::{
    files::{self, Edit, Projects, Result},
    workspace::Ui,
};
use nsh_base::alert_dialog;

struct Move<'a> {
    from: &'a str,
    to: &'a str,
    folder: bool,
}

impl Move<'_> {
    fn new_path(&self, path: &str) -> String {
        if path == self.from {
            return self.to.into();
        }
        if self.folder
            && let Some(tail) = path.strip_prefix(self.from).filter(|s| s.starts_with('/'))
        {
            return format!("{}{tail}", self.to);
        }
        path.into()
    }

    // Calculate both ends in the old coordinate system before touching disk.
    // Repeated uses of a reference-style definition share one edit.
    fn patches(&self, lib: &Library) -> BTreeMap<String, Option<String>> {
        let mut changes = BTreeMap::new();
        for (source, a) in &lib.references.articles {
            let new_source = self.new_path(source);
            let doc = &lib.docs[source];
            let mut edits = BTreeMap::new();
            let mut safe = doc.conflict.is_none() && !doc.missing;
            for link in &a.links {
                if !lib.references.articles.contains_key(&link.target) {
                    continue;
                }
                let target = self.new_path(&link.target);
                if model::relative_link(&new_source, &link.url).as_ref() == Some(&target) {
                    continue;
                }
                if let Some(r) = &link.destination {
                    let old = doc.text[r.clone()].split(['?', '#']).next().unwrap();
                    edits.insert(r.start, (old.len(), relative(&new_source, &target)));
                } else {
                    safe = false;
                    changes.insert(source.clone(), None);
                }
            }
            if !edits.is_empty() {
                let next = safe.then(|| {
                    let mut text = doc.text.clone();
                    for (start, (len, url)) in edits.into_iter().rev() {
                        text.replace_range(start..start + len, &url);
                    }
                    text
                });
                changes.insert(source.clone(), next);
            }
        }
        changes
    }

    fn apply(
        &self,
        lib: &mut Library,
        projects: &Projects,
        patches: BTreeMap<String, Option<String>>,
    ) -> Result<Vec<String>> {
        let op = if self.folder {
            Edit::RenameFolder { to: self.to.into() }
        } else {
            let doc = lib.docs.get(self.from).ok_or("文稿已移动")?;
            if doc.dirty() {
                return Err("请先保存文稿".into());
            }
            if lib.docs.contains_key(self.to)
                || matches!(model::ext(self.to).as_str(), "txt" | "pdf")
                    != matches!(model::ext(self.from).as_str(), "txt" | "pdf")
            {
                return Err("无效目标路径".into());
            }
            Edit::Move {
                version: doc.version.clone(),
                destination: lib.id.clone(),
                to: self.to.into(),
            }
        };
        let moved = lib
            .docs
            .keys()
            .map(|p| (p.clone(), self.new_path(p)))
            .filter(|(a, b)| a != b)
            .collect::<Vec<_>>();
        if moved.iter().any(|(_, to)| lib.docs.contains_key(to)) {
            return Err("目标位置已有文稿或草稿".into());
        }
        projects.edit(&lib.id, self.from, op)?;
        lib.writes += 1;
        // A subsequent atomic save changes the destination inode. Transfer
        // the open document first, rather than relying on the filesystem watcher.
        for (old, new) in moved {
            lib.relocate(old.clone(), new.clone());
            lib.index_article(&old);
            lib.index_article(&new);
        }
        if self.folder {
            lib.relocate(self.from.into(), self.to.into());
        }
        lib.select(lib.active.clone());
        let mut skipped = vec![];
        for (original, patch) in patches {
            let path = self.new_path(&original);
            let Some(text) = patch else {
                skipped.push(path);
                continue;
            };
            if lib.update_paths(projects, &path, text).is_err() {
                skipped.push(path);
            }
        }
        Ok(skipped)
    }
}

impl Ui {
    pub async fn move_article(self, id: &str, from: &str, to: &str, folder: bool) -> Result<()> {
        let operation = Move { from, to, folder };
        let affected = self.data.with(|m| {
            let lib = m
                .libraries
                .iter()
                .find(|l| l.id == id)
                .ok_or("项目已关闭")?;
            Ok::<_, String>(operation.patches(lib).into_keys().collect::<Vec<_>>())
        })?;
        let update = if affected.is_empty() {
            false
        } else {
            let reply = alert_dialog()
                .title(format!("更新 {} 篇文稿的引用路径？", affected.len()))
                .description(format!(
                    "只修改链接路径。未保存的文稿只更新草稿，有冲突的文稿将跳过。\n\n{}",
                    affected.join("\n")
                ))
                .cancel("cancel", "取消")
                .action("move", "仅移动")
                .action("update", "移动并更新")
                .show()
                .await?;
            match reply.action.as_deref() {
                Some("move") => false,
                Some("update") => true,
                _ => return Ok(()),
            }
        };
        let skipped = self.data.with(|m| {
            let lib = m
                .libraries
                .iter_mut()
                .find(|l| l.id == id)
                .ok_or("项目已关闭")?;
            let patches = if update {
                let patches = operation.patches(lib);
                if patches.keys().ne(affected.iter()) {
                    return Err("受影响的文稿已变化，请重新确认".into());
                }
                patches
            } else {
                BTreeMap::new()
            };
            let key = |p: &str| files::digest(lib.root.join(p).as_os_str().as_encoded_bytes());
            let keys = lib
                .docs
                .keys()
                .filter_map(|p| {
                    let new = operation.new_path(p);
                    (new != *p).then(|| (key(p), key(&new)))
                })
                .collect::<Vec<_>>();
            let skipped = operation.apply(lib, &m.services.projects, patches)?;
            for (old, new) in keys {
                if let Some(value) = m.prefs.reading.remove(&old) {
                    m.prefs.reading.insert(new, value);
                }
            }
            Ok::<_, String>(skipped)
        })?;
        self.redraw();
        self.refresh(id.into(), false);
        if skipped.is_empty() {
            self.message(if update {
                "已移动并更新引用路径"
            } else {
                "已移动"
            });
        } else {
            alert_dialog()
                .title("部分引用没有更新")
                .description(format!(
                    "文稿存在冲突或无法安全修改，请检查以下文件。\n\n{}",
                    skipped.join("\n")
                ))
                .action("ok", "知道了")
                .show()
                .await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::references::tests::fixture;
    use std::fs;

    #[test]
    fn updates_both_ends_and_definitions_but_never_writes_unrelated_draft_text() {
        let (_tmp, p, mut l) = fixture(&[
            (
                "README.md",
                "\u{feff}# 首页\r\n\n[别名](old.md?x=1#小节 \"标题\")\r\n\r\n[甲][a] [乙][a]\r\r\n[a]: <old.md#小节>\r\n",
            ),
            (
                "old.md",
                "## 小节\n\n[首页](README.md)\n\n[邻居](新/笔记.md)",
            ),
            ("草稿.md", "原稿"),
            ("新/笔记.md", "`[例子](../old.md)`"),
        ]);
        l.edit_draft("草稿.md", "没保存的[链接](old.md)".into());
        let id = l.docs["old.md"].id;
        l.select("old.md".into());
        let op = Move {
            from: "old.md",
            to: "新/文稿 1.md",
            folder: false,
        };
        let plan = op.patches(&l);
        assert_eq!(plan.len(), 3);
        assert!(op.apply(&mut l, &p, plan).unwrap().is_empty());
        assert_eq!(l.active, "新/文稿 1.md");
        assert_eq!(l.docs[&l.active].id, id);
        assert_eq!(
            fs::read_to_string(l.root.join("README.md")).unwrap(),
            "\u{feff}# 首页\r\n\n[别名](新/文稿%201.md?x=1#小节 \"标题\")\r\n\r\n[甲][a] [乙][a]\r\r\n[a]: <新/文稿%201.md#小节>\r\n"
        );
        assert_eq!(
            fs::read_to_string(l.root.join(&l.active)).unwrap(),
            "## 小节\n\n[首页](../README.md)\n\n[邻居](笔记.md)"
        );
        assert_eq!(l.docs["草稿.md"].text, "没保存的[链接](新/文稿%201.md)");
        assert_eq!(fs::read_to_string(l.root.join("草稿.md")).unwrap(), "原稿");
        l.merge(p.refresh(l.id.clone(), l.versions()).unwrap());
        assert_eq!(l.docs[&l.active].id, id);
        assert_eq!(l.article_footer()["incoming"].as_array().unwrap().len(), 2);
    }
    #[test]
    fn conflict_at_write_time_skips_only_the_conflicting_source() {
        let (_tmp, p, mut l) = fixture(&[
            ("README.md", "[旧](旧.md)"),
            ("目录.md", "[旧](旧.md)"),
            ("旧.md", "旧文"),
        ]);
        let op = Move {
            from: "旧.md",
            to: "新.md",
            folder: false,
        };
        let plan = op.patches(&l);
        fs::write(l.root.join("README.md"), "外部编辑").unwrap();
        assert_eq!(op.apply(&mut l, &p, plan).unwrap(), vec!["README.md"]);
        assert_eq!(
            fs::read_to_string(l.root.join("README.md")).unwrap(),
            "外部编辑"
        );
        assert_eq!(
            fs::read_to_string(l.root.join("目录.md")).unwrap(),
            "[旧](新.md)"
        );
    }
    #[test]
    fn declining_updates_leaves_the_source_intact_and_marks_old_target_missing() {
        let (_t, projects, mut lib) =
            fixture(&[("README.md", "[别名](源.md#片段)"), ("源.md", "## 片段")]);
        let op = Move {
            from: "源.md",
            to: "改名.md",
            folder: false,
        };
        op.apply(&mut lib, &projects, BTreeMap::new()).unwrap();
        assert_eq!(
            fs::read_to_string(lib.root.join("README.md")).unwrap(),
            "[别名](源.md#片段)"
        );
        assert!(lib.article_footer().is_null());
        assert_eq!(
            lib.references.status("README.md", "源.md#片段"),
            Some(Status::MissingFile)
        );
    }

    #[test]
    fn rename_directory_only_changes_links_crossing_its_boundary() {
        let (_tmp, p, mut l) = fixture(&[
            ("README.md", "[甲](旧/甲.md)"),
            ("旧/甲.md", "[乙](乙.md)"),
            ("旧/乙.md", ""),
        ]);
        let op = Move {
            from: "旧",
            to: "新",
            folder: true,
        };
        let plan = op.patches(&l);
        assert_eq!(plan.len(), 1);
        op.apply(&mut l, &p, plan).unwrap();
        assert_eq!(l.docs["README.md"].text, "[甲](新/甲.md)");
        assert_eq!(l.docs["新/甲.md"].text, "[乙](乙.md)");
        assert!(l.references.sources.contains_key("新/乙.md"));
        assert!(!l.references.sources.contains_key("旧/乙.md"));
    }
}
