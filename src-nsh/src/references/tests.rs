use super::*;
use crate::files::{Projects, tests::project};
use std::{
    fs,
    time::{Duration, UNIX_EPOCH},
};
use tempfile::TempDir;

pub(super) fn fixture(notes: &[(&str, &str)]) -> (TempDir, Projects, Library) {
    let (temp, projects, root) = project();
    for (p, s) in notes {
        let file = root.join(p);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, s).unwrap();
    }
    let snapshot = projects.refresh("p".into(), HashMap::new()).unwrap();
    (temp, projects, Library::new(root, snapshot))
}

#[test]
fn counts_occurrences_by_file_not_label_or_section() {
    let body = "🪴[别名](笔记/卡片.md)\n\n路径[一](笔记/卡片.md#拆分)。\n\n串联[二](笔记/卡片.md#旧标题)。\n\n[页面](#概述) [自己](README.md) [网站](https://example.org/link.md) [越界](../失效.md) ![图片](图.md) [其他](file.pdf) `[例子](图.md)`\n\n```md\n[示例](图.md)\n```";
    let (_t, _, mut l) = fixture(&[
        ("README.md", body),
        ("图.md", ""),
        (
            "笔记/卡片.md",
            "# **卡片**笔记\n\n## 拆分\n\n[回去](../README.md)",
        ),
    ]);
    let f = l.article_footer();
    assert_eq!(f["outgoing"].as_array().unwrap().len(), 1);
    assert_eq!(f["outgoing"][0]["title"], "卡片笔记");
    assert_eq!(f["outgoing"][0]["items"].as_array().unwrap().len(), 3);
    assert_eq!(f["outgoing"][0]["items"][1]["section"], "拆分");
    assert_eq!(f["incoming"][0]["items"][0]["text"], "「回去」");
    l.select("笔记/卡片.md".into());
    let f = l.article_footer();
    assert_eq!(f["incoming"][0]["items"][1]["text"], "路径「一」");
    assert_eq!(
        f["incoming"][0]["items"][1]["at"],
        body.find("[一]").unwrap()
    );
    l.select("图.md".into());
    assert!(l.article_footer().is_null());
}

#[test]
fn live_drafts_reorder_sources_and_forgetting_last_link_removes_group() {
    let (_t, _, mut l) = fixture(&[
        ("README.md", "[乙](b.md)[甲](a.md)[又见](b.md)"),
        ("b.md", "[回链](README.md)"),
        ("a.md", "[回链](README.md)"),
    ]);
    l.docs.get_mut("a.md").unwrap().modified = UNIX_EPOCH;
    l.docs.get_mut("b.md").unwrap().modified = UNIX_EPOCH + Duration::from_secs(1);
    let f = l.article_footer();
    assert_eq!(f["incoming"][0]["path"], "b.md");
    assert_eq!(f["outgoing"][0]["path"], "b.md");
    assert_eq!(f["outgoing"][1]["path"], "a.md");
    l.edit_draft("a.md", "# 新标题\n[又回链](README.md)".into());
    assert_eq!(l.article_footer()["incoming"][0]["title"], "新标题");
    l.edit_draft("README.md", "[甲](a.md)".into());
    l.select("b.md".into());
    assert!(
        l.article_footer()["incoming"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        fs::read_to_string(l.root.join("a.md")).unwrap(),
        "[回链](README.md)"
    );
}

#[test]
fn broken_section_keeps_relation_but_a_missing_document_does_not() {
    let (_t, p, mut l) = fixture(&[
        ("README.md", "[标题](标题.md#分节)"),
        ("标题.md", "## 分节"),
    ]);
    let status = |l: &Library| l.references.status("README.md", "标题.md#分节");
    assert_eq!(status(&l), Some(Status::Valid));
    fs::write(l.root.join("标题.md"), "## 改名").unwrap();
    l.merge(p.refresh(l.id.clone(), l.versions()).unwrap());
    assert_eq!(status(&l), Some(Status::MissingSection));
    assert!(!l.article_footer().is_null());
    fs::remove_file(l.root.join("标题.md")).unwrap();
    l.merge(p.refresh(l.id.clone(), l.versions()).unwrap());
    assert_eq!(status(&l), Some(Status::MissingFile));
    assert!(l.article_footer().is_null());
    fs::write(l.root.join("标题.md"), "## 分节").unwrap();
    l.merge(p.refresh(l.id.clone(), l.versions()).unwrap());
    assert_eq!(status(&l), Some(Status::Valid));
}

#[test]
fn repeated_headings_paths_and_unicode_roundtrip() {
    let source = "草稿/材料/想法.md";
    let target = "草稿/含 (问)#?%&/文章.markdown";
    let url = relative(source, target);
    assert_eq!(url, "../含%20%28问%29%23%3F%25%26/文章.markdown");
    let text = format!("🌊[链接]({url}#a-章节-1)");
    let a = Article::parse(source, &text);
    assert_eq!(a.links[0].target, target);
    let h = Article::parse(target, "# A 章节\n\n## A 章节\n\n```\n# 不是标题\n```");
    assert_eq!(h.headings.len(), 2);
    assert_eq!(h.heading("a-章节-1").unwrap().start, "# A 章节\n\n".len());
    assert_eq!(picker::position(&text, 4).column, 2);
    assert_eq!(
        crate::book::link_position("🌊[甲](b.md) 再[乙](b.md)", "🌊[甲](b.md) 再".len(), "b.md"),
        5
    );
}

#[test]
fn preview_routes_repeated_broken_links_to_individual_source_ranges() {
    let raw = "🌊 [早期](旧.md) 和 [下一处](旧.md)";
    let (_t, _p, l) = fixture(&[("README.md", raw)]);
    let mut render = l.display_links();
    for at in [raw.find('[').unwrap(), raw.rfind('[').unwrap()] {
        let mut url = "旧.md".to_owned();
        assert_eq!(render(&mut url), Some(Status::MissingFile));
        assert_eq!(url, format!("paper-repair:{at}"));
    }
    assert_eq!(l.docs["README.md"].text, raw);
}

#[test]
fn same_title_uses_relative_paths_and_survives_copying_the_project() {
    let notes = [
        ("README.md", "[任意文字](甲/1.md) 与 [另一个](乙/2.md)"),
        ("甲/1.md", "# 同名"),
        ("乙/2.md", "# 同名"),
    ];
    let (_tmp, _p, lib) = fixture(&notes);
    let original = lib.article_footer();
    let rows = &original["outgoing"];
    assert!(rows[0]["title"].as_str().unwrap().contains("甲/1.md"));
    assert!(rows[1]["title"].as_str().unwrap().contains("乙/2.md"));
    let (_new, projects, root) = project();
    for (path, _) in notes {
        let to = root.join(path);
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::copy(lib.root.join(path), to).unwrap();
    }
    let moved = Library::new(root, projects.refresh("p".into(), HashMap::new()).unwrap());
    assert_eq!(&moved.article_footer()["outgoing"], rows);
}

#[test]
fn identical_path_in_another_project_does_not_resolve_a_missing_target() {
    let (_first, _p1, source) = fixture(&[("README.md", "[目标](目录/同名.md)")]);
    let (_second, _p2, other) = fixture(&[("目录/同名.md", "# 同名")]);
    assert!(source.article_footer().is_null());
    assert!(other.article_footer().is_null());
    assert_eq!(
        source.references.status("README.md", "目录/同名.md"),
        Some(Status::MissingFile)
    );
}
