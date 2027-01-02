use super::*;
use crate::{
    files::{self, Result},
    ui::*,
    workspace::{Mode, Ui},
};
use nsh_base::{EditorEdit, EditorPosition, EditorRange, input};
use nsh_core::prelude::*;
use std::rc::Rc;
use uuid::Uuid;

#[derive(Clone, PartialEq)]
pub struct Request {
    file: Uuid,
    span: Range<usize>,
    original: String,
    selection: bool,
    repair: Option<(String, Status)>,
}

#[derive(Clone, PartialEq)]
struct Choice {
    path: String,
    title: String,
    section: Option<String>,
    expandable: bool,
    create: bool,
}

fn candidates(lib: &Library, query: &str) -> Vec<Choice> {
    let (name, section) = query
        .split_once('#')
        .map_or((query, None), |(a, b)| (a, Some(b.trim().to_lowercase())));
    let filter = name.trim().to_lowercase();
    let exact = section.is_some() && lib.references.articles.contains_key(name);
    let mut rows = Vec::new();
    for (path, a) in &lib.references.articles {
        if *path == lib.active
            || (exact && path != name)
            || !(path.to_lowercase().contains(&filter) || a.title.to_lowercase().contains(&filter))
        {
            continue;
        }
        if let Some(part) = &section {
            for h in &a.headings {
                if h.title != a.title && h.title.to_lowercase().contains(part) {
                    rows.push(Choice {
                        path: path.clone(),
                        title: format!("{} › {}", a.title, h.title),
                        section: Some(h.anchor.clone()),
                        expandable: false,
                        create: false,
                    });
                }
            }
        } else {
            rows.push(Choice {
                path: path.clone(),
                title: a.title.clone(),
                section: None,
                expandable: a.headings.iter().any(|h| h.title != a.title),
                create: false,
            });
        }
    }
    if rows.is_empty() && section.is_none() && files::component(name.trim()) {
        let mut file = name.trim().to_owned();
        if model::ext(&file) != "md" {
            file.push_str(".md");
        }
        let dir = parent(&lib.active);
        let path = if dir.is_empty() {
            file
        } else {
            format!("{dir}/{file}")
        };
        if !lib.docs.contains_key(&path) {
            rows.push(Choice {
                title: model::filename(&path).rsplit_once('.').unwrap().0.into(),
                path,
                section: None,
                expandable: false,
                create: true,
            });
        }
    }
    rows
}

pub(super) fn position(text: &str, offset: usize) -> EditorPosition {
    let prefix = &text[..offset];
    let line = prefix.bytes().filter(|b| *b == b'\n').count();
    let column = prefix.rsplit('\n').next().unwrap().encode_utf16().count();
    EditorPosition::new(line as u32, column as u32)
}
fn byte_at(s: &str, mut units: u32) -> Option<usize> {
    for (i, c) in s.char_indices() {
        if units == 0 {
            return Some(i);
        }
        units = units.checked_sub(c.len_utf16() as u32)?;
    }
    (units == 0).then_some(s.len())
}

fn link_text(choice: &Choice, from: &str, req: &Request) -> String {
    let mut url = super::relative(from, &choice.path);
    if let Some(anchor) = &choice.section {
        url.push('#');
        url.push_str(&encode(anchor));
    }
    if req.repair.is_some() {
        return url;
    }
    let label = if req.selection {
        &req.original
    } else {
        &choice.title
    };
    let label = label
        .replace('\\', "\\\\")
        .replace('[', "\\[")
        .replace(']', "\\]");
    format!("[{label}]({url})")
}

impl Ui {
    pub fn choose_article(self, typed: Option<&str>) {
        if self.prose.node().is_some() {
            self.prose
                .command("chooseArticle", serde_json::json!(typed));
        } else if let Some(api) = self.editor.api::<nsh_base::EditorApi>()
            && let Some(s) = api.selections().last()
        {
            let (a, b) = (
                api.position_to_offset(s.anchor),
                api.position_to_offset(s.head),
            );
            self.article_request(a.min(b), a.abs_diff(b), a != b);
        }
    }
    pub fn article_request(self, at: u32, len: u32, selection: bool) {
        if self.mode.get_untracked() == Mode::Read {
            return;
        }
        let req = self.data.with(|m| {
            let d = m.doc()?;
            if !markdown(m.path()) {
                return None;
            }
            let span = byte_at(&d.text, at)?..byte_at(&d.text, at.checked_add(len)?)?;
            Some(Request {
                file: d.id,
                original: d.text[span.clone()].into(),
                span,
                selection,
                repair: None,
            })
        });
        if let Some(req) = req {
            self.sheet.set(Sheet::Articles(req));
        }
    }

    pub fn repair_article(self, url: &str, at: Option<usize>) -> bool {
        if self.in_book {
            return false;
        }
        let request = self.data.with(|m| {
            let lib = m.library()?;
            let status = lib.references.status(&lib.active, url)?;
            if status == Status::Valid {
                return None;
            }
            let article = lib.references.articles.get(&lib.active)?;
            let link = article
                .links
                .iter()
                .find(|l| l.url == url && at.is_none_or(|pos| l.span.contains(&pos)))?;
            let span = link.destination.clone()?;
            let d = m.doc()?;
            Some(Request {
                file: d.id,
                original: d.text[span.clone()].into(),
                span,
                selection: false,
                repair: Some((link.target.clone(), status)),
            })
        });
        if let Some(req) = request {
            self.sheet.set(Sheet::Articles(req));
            return true;
        }
        false
    }

    fn insert_article(self, req: &Request, choice: &Choice) -> Result<()> {
        let (edit, create) = self.data.with(|m| {
            let services = m.services.clone();
            let lib = m.library_mut().ok_or("项目已关闭")?;
            let doc = lib
                .docs
                .get(&lib.active)
                .filter(|d| d.id == req.file && d.text.get(req.span.clone()) == Some(&req.original))
                .ok_or("正文已变化，请重新选择引用位置")?;
            let range = EditorRange::new(
                position(&doc.text, req.span.start),
                position(&doc.text, req.span.end),
            );
            if choice.create {
                lib.create_article(&services.projects, &choice.path)?;
            } else if !lib.references.articles.contains_key(&choice.path) {
                return Err("目标文稿已变化，请重新选择".into());
            }
            Ok::<_, String>((
                EditorEdit::new(range, link_text(choice, &lib.active, req)),
                choice.create,
            ))
        })?;
        self.sheet.set(Sheet::None);
        if self.mode.get_untracked() == Mode::Read {
            self.toggle_read();
        }
        if create {
            self.redraw();
        }
        self.with_editor(|api| {
            api.edit(vec![edit]);
            api.focus()
        });
        Ok(())
    }
}

pub fn picker(ui: Ui, request: Request) -> View {
    use crate::sheets::{dialog, header, text_box};
    let query = signal(String::new());
    let active = signal(0usize);
    let list = computed(move || {
        ui.tree.get();
        let term = query.get();
        ui.data.with(|m| {
            m.library()
                .map(|lib| candidates(lib, &term))
                .unwrap_or_default()
        })
    });
    let results = element_ref();
    let field = element_ref();
    let expand = move |path: String| {
        query.set(format!("{path}#"));
        active.set(0);
        field.focus();
    };
    let navigation = || KeyOptions {
        when: nsh_core::keymap::When::Always,
        for_focus: true,
        repeat: true,
        ..Default::default()
    };
    on_key_with("right", navigation(), move |_| {
        if let Some(p) = list.with(|v| {
            v.get(active.get_untracked())
                .filter(|c| c.expandable)
                .map(|c| c.path.clone())
        }) {
            expand(p);
        }
    });
    for (key, delta) in [("up", -1), ("down", 1)] {
        on_key_with(key, navigation(), move |_| {
            let i = active
                .get_untracked()
                .saturating_add_signed(delta)
                .min(list.with(|v| v.len().saturating_sub(1)));
            active.set(i);
            results.scroll_to_offset(px(i.saturating_sub(4) as f32 * 48.), false);
        });
    }
    let title = match &request.repair {
        Some((_, Status::MissingSection)) => "小节已失效，重新选择引用",
        Some(_) => "文稿已失效，重新选择引用",
        None => "引用文章",
    };
    let existing = request.repair.clone();
    let error = signal(String::new());
    let commit = Rc::new(move |choice: &Choice| {
        if let Err(e) = ui.insert_article(&request, choice) {
            error.set(e);
        }
    });
    let enter = commit.clone();
    let mut panel = dialog()
        .w(px(492.))
        .max_w_full()
        .child(header(ui, "FileText", title));
    if let Some((target, status)) = existing {
        panel = panel.child(
            row()
                .mb(px(10.))
                .child(label(target.clone(), 12., WARN).truncate().flex_1())
                .when(status == Status::MissingSection, |r| {
                    r.child(action("打开原文章", move || {
                        if let Some(id) = ui.data.with(|m| m.library().map(|l| l.id.clone())) {
                            ui.sheet.set(Sheet::None);
                            ui.select(&id, Some(&target));
                        }
                    }))
                }),
        );
    }
    panel
        .child(
            text_box().child(icon("Search", 16., MUTED)).child(
                input()
                    .test_id("article-query")
                    .auto_focus(true)
                    .element_ref(&field)
                    .value(query)
                    .placeholder("搜索文章标题、文件名或路径，输入 # 筛选小节")
                    .h_full()
                    .flex_1()
                    .text_size(px(14.))
                    .text_color(INK)
                    .on_change(move |v: &str| {
                        query.set(v.into());
                        active.set(0);
                        error.set(String::new());
                        results.scroll_to_offset(px(0.), false);
                    })
                    .on_submit(move |_: &str| {
                        if let Some(c) = list.with(|l| l.get(active.get()).cloned()) {
                            enter(&c);
                        }
                    }),
            ),
        )
        .child(
            scroll()
                .element_ref(&results)
                .mt(px(10.))
                .max_h(px(240.))
                .child(dynamic(move || {
                    let mut rows = view().w_full();
                    let choices = list.get();
                    if choices.is_empty() {
                        return rows.child(label("没有匹配的文章或小节", 13., MUTED).p(px(16.)));
                    }
                    for (i, c) in choices.into_iter().enumerate() {
                        let path = c.path.clone();
                        let name = if c.create {
                            format!("新建并引用「{}」", c.title)
                        } else {
                            c.title.clone()
                        };
                        let choose = commit.clone();
                        let arrow = c.expandable;
                        let pic = if c.create {
                            "Plus"
                        } else if c.section.is_some() {
                            "TextQuote"
                        } else {
                            "FileText"
                        };
                        rows = rows.child(
                            row()
                                .h(px(48.))
                                .gap(px(2.))
                                .px(px(6.))
                                .rounded(px(8.))
                                .style_when(move || active.get() == i, |v| v.bg(TINT))
                                .child(
                                    btn(move || choose(&c))
                                        .test_id(&format!("article-choice-{i}"))
                                        .h_full()
                                        .flex_1()
                                        .min_w(px(0.))
                                        .gap(px(10.))
                                        .px(px(6.))
                                        .child(icon(pic, 16., ACCENT))
                                        .child(
                                            view()
                                                .min_w(px(0.))
                                                .flex_1()
                                                .child(label(name, 13.5, INK).truncate())
                                                .child(label(path.clone(), 11., MUTED).truncate()),
                                        ),
                                )
                                .when(arrow, |v| {
                                    v.child(
                                        tool("ChevronRight", "选择小节", move || {
                                            expand(path.clone())
                                        })
                                        .test_id(&format!("article-sections-{i}")),
                                    )
                                }),
                        );
                    }
                    rows
                })),
        )
        .child(dynamic(move || {
            (!error.get().is_empty()).then(|| label(error.get(), 12., WARN).py(px(4.)))
        }))
        .child(
            label(
                "↑ ↓  选择      ↵  引用      →  展开小节      esc  取消",
                11.5,
                MUTED,
            )
            .mt(px(14.)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::references::tests::fixture;

    #[test]
    fn searches_both_names_disambiguates_paths_and_filters_headings() {
        let (_t, _p, l) = fixture(&[
            ("README.md", "主页"),
            ("A/01.md", "# 读书卡\n\n## 拆分\n\n## 另一节"),
            ("B/02.md", "# 读书卡\n\n## 整理"),
            ("C/01.md", "没有标题"),
        ]);
        let matches = candidates(&l, "读书");
        assert_eq!(matches.len(), 2);
        assert_eq!(matches[0].path, "A/01.md");
        assert_eq!(matches[1].path, "B/02.md");
        assert_eq!(candidates(&l, "01")[1].title, "01");
        assert_eq!(candidates(&l, "读书卡#整理")[0].path, "B/02.md");
        assert_eq!(candidates(&l, "A/01.md#").len(), 2);
        assert!(candidates(&l, "读书#不存在").is_empty());
    }

    #[test]
    fn choose_local_file_or_explicit_creation_without_modifying_source() {
        let (_t, _p, mut l) = fixture(&[
            ("草稿/本周.md", "我喜欢🌊"),
            ("笔记/旧.md", "# 理论\n\n## 适用 条件"),
        ]);
        l.select("草稿/本周.md".into());
        let mut req = Request {
            file: l.docs[&l.active].id,
            span: 0..0,
            original: String::new(),
            selection: false,
            repair: None,
        };
        let section = &candidates(&l, "理论#适用")[0];
        assert_eq!(
            link_text(section, &l.active, &req),
            "[理论 › 适用 条件](../笔记/旧.md#适用-条件)"
        );
        let new = &candidates(&l, "费曼学习法")[0];
        assert!(new.create);
        assert_eq!(new.path, "草稿/费曼学习法.md");
        assert!(!l.root.join(&new.path).exists());
        assert!(candidates(&l, "../跳出").is_empty());
        req.original = "喜欢🌊".into();
        req.selection = true;
        assert_eq!(link_text(new, &l.active, &req), "[喜欢🌊](费曼学习法.md)");
        assert_eq!(byte_at("我喜欢🌊", 5), Some("我喜欢🌊".len()));
        assert_eq!(byte_at("我喜欢🌊", 4), None);
    }
}
