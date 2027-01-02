use crate::shortcuts::{self, Kind};
use crate::{
    editor,
    model::{filename, parent},
    reader,
    ui::*,
    workspace::{Mode, Panel, Ui},
};
use nsh_base::{EditorCommand, input};
use nsh_core::{
    element::desktop::{MenuItem, popup_menu},
    prelude::*,
};
use std::rc::Rc;

fn close(ui: Ui) {
    ui.sheet.set(Sheet::None)
}
fn rule() -> View {
    view().h(px(1.)).bg(EDGE).my(px(4.))
}
fn entry(ui: Ui, pic: &'static str, title: &str, hint: &str, run: impl Fn() + 'static) -> View {
    btn(move || {
        close(ui);
        run()
    })
    .w_full()
    .h(px(34.))
    .px(px(10.))
    .gap(px(10.))
    .hover(|s| s.bg(TINT))
    .child(icon(pic, 16., ICON))
    .child(label(title, 13., TEXT).flex_1())
    .child(label(hint, 11.5, MUTED))
}
fn popup(w: f32) -> View {
    view()
        .bg(PAPER)
        .w(px(w))
        .rounded(px(12.))
        .border_1()
        .border_color(RULE)
        .p(px(5.))
        .shadow_xl()
}
fn anchor(content: View, x: f32, y: f32, w: f32, h: f32) -> View {
    let bounds = window();
    content
        .absolute()
        .top(px(if y + h <= bounds.height.0 - 8. {
            y
        } else {
            (y - h - 12.).max(7.)
        }))
        .left(px(x.clamp(6., (bounds.width.0 - w - 6.).max(6.))))
}
pub(crate) fn header(ui: Ui, pic: &'static str, title: &str) -> View {
    row()
        .h(px(34.))
        .gap(px(11.))
        .mb(px(20.))
        .child(
            view()
                .size(px(34.))
                .rounded(px(10.))
                .bg(WASH)
                .justify_center()
                .items_center()
                .child(icon(pic, 18., PURPLE)),
        )
        .child(
            label(title, 17., INK)
                .font_weight(FontWeight::SEMIBOLD)
                .truncate()
                .flex_1(),
        )
        .child(tool("X", "关闭", move || close(ui)).mr(px(-6.)))
}
pub(crate) fn dialog() -> View {
    view()
        .p(px(25.))
        .pt(px(23.))
        .pb(px(22.))
        .bg(PAPER)
        .shadow_2xl()
        .border_1()
        .border_color(EDGE)
        .rounded(px(18.))
}
pub(crate) fn text_box() -> View {
    row()
        .px(px(12.))
        .h(px(42.))
        .bg(PAPER)
        .border_1()
        .border_color(ACCENT)
        .rounded(px(9.))
        .shadow_sm()
        .shadow_color(WASH)
}
fn search(ui: Ui) -> View {
    let (id, name) = ui.data.with(|m| {
        m.library()
            .map(|l| (l.id.clone(), l.name.clone()))
            .unwrap_or_default()
    });
    let matches = computed(move || {
        ui.tree.get();
        let query = ui.query.get().to_lowercase();
        let mut paths = ui.data.with(|m| {
            m.library()
                .map(|lib| {
                    lib.docs
                        .iter()
                        .filter(|(p, d)| {
                            query.is_empty()
                                || p.to_lowercase().contains(&query)
                                || d.text.to_lowercase().contains(&query)
                        })
                        .map(|(p, _)| p.clone())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        });
        paths.sort_by_cached_key(|p| {
            (
                !filename(p).eq_ignore_ascii_case("README.md"),
                filename(p).starts_with(|c: char| c.is_ascii()),
                p.to_lowercase(),
            )
        });
        paths
    });
    let selected = signal(0usize);
    for (key, delta) in [("down", 1), ("up", -1)] {
        on_key(key, move |_| {
            selected.update(|i| {
                *i = i
                    .saturating_add_signed(delta)
                    .min(matches.with(|p| p.len().saturating_sub(1)))
            })
        });
    }
    let select = Rc::new(move |path: &str| {
        close(ui);
        ui.select(&id, Some(path));
    });
    let commit = select.clone();
    dialog()
        .w(px(495.))
        .max_w_full()
        .pb(px(17.))
        .child(header(ui, "Search", &format!("搜索 · {name}")))
        .child(
            text_box().child(
                input()
                    .auto_focus(true)
                    .element_ref(&ui.search)
                    .value(ui.query)
                    .placeholder("查找文件名、路径或正文")
                    .flex_1()
                    .h_full()
                    .text_size(px(14.))
                    .text_color(INK)
                    .on_change(move |s: &str| {
                        ui.query.set(s.into());
                        selected.set(0)
                    })
                    .on_submit(move |_: &str| {
                        if let Some(p) = matches.with(|v| v.get(selected.get()).cloned()) {
                            commit(&p)
                        }
                    }),
            ),
        )
        .child(dynamic(move || {
            let paths = matches.get();
            let mut rows = view();
            if paths.is_empty() {
                rows = rows.child(label("没有找到文件", 13., MUTED).text_center().p(px(22.)))
            }
            for (i, p) in paths.into_iter().enumerate() {
                let (glyph, tint) = glyph(&p, false);
                let file = p.clone();
                let visit = select.clone();
                rows = rows.child(
                    btn(move || visit(&file))
                        .h(px(40.))
                        .gap(px(9.))
                        .px(px(10.))
                        .style_when(move || selected.get() == i, |v| v.bg(TINT))
                        .on_mouse_enter(move |_: &MouseEvent| selected.set(i))
                        .child(dynamic(move || {
                            icon(glyph, 16., if selected.get() == i { ACCENT } else { tint })
                        }))
                        .child(
                            text(filename(&p).to_string())
                                .text_size(px(14.))
                                .text_color(move || if selected.get() == i { PURPLE } else { TEXT })
                                .truncate()
                                .flex_1(),
                        )
                        .child(
                            label(
                                if parent(&p).is_empty() {
                                    "根目录"
                                } else {
                                    parent(&p)
                                },
                                12.,
                                MUTED,
                            )
                            .truncate()
                            .max_w(percentage(42.)),
                        ),
                );
            }
            scroll().mx(px(-4.)).mt(px(12.)).max_h(px(320.)).child(rows)
        }))
}
fn create(ui: Ui, folder: bool, dir: String) -> View {
    let (name, folders) = ui.data.with(|m| {
        m.library()
            .map(|l| (l.name.clone(), l.folders.clone()))
            .unwrap_or_default()
    });
    let value = signal(String::new());
    let err = signal(String::new());
    let directory = signal(dir.trim_end_matches('/').to_string());
    let submit = move || {
        let name = value.get_untracked().trim().to_string();
        if name.is_empty() {
            return;
        }
        let dir = directory.get_untracked();
        let path = if dir.is_empty() {
            name
        } else {
            format!("{dir}/{name}")
        };
        if let Err(e) = ui.create_named(folder, path) {
            err.set(e)
        }
    };
    dialog()
        .w(px(432.))
        .child(header(
            ui,
            if folder { "FolderPlus" } else { "FilePlus2" },
            if folder {
                "新建文件夹"
            } else {
                "新建笔记"
            },
        ))
        .child(
            label(
                if folder {
                    "文件夹名称"
                } else {
                    "笔记名称"
                },
                13.,
                TEXT,
            )
            .line_height(px(19.5))
            .mb(px(7.)),
        )
        .child(
            text_box()
                .child(
                    input()
                        .flex_1()
                        .h_full()
                        .value(value)
                        .element_ref(&ui.search)
                        .auto_focus(true)
                        .text_color(INK)
                        .text_size(px(14.))
                        .placeholder(if folder {
                            "输入文件夹名称"
                        } else {
                            "输入笔记名称"
                        })
                        .on_change(move |v: &str| {
                            value.set(v.into());
                            err.set(String::new())
                        })
                        .on_submit(move |_: &str| submit()),
                )
                .when(!folder, |v| {
                    v.child(label(".md", 13., MUTED).font_family("Menlo"))
                }),
        )
        .child(
            label("所在目录", 13., TEXT)
                .mt(px(17.))
                .line_height(px(19.5))
                .mb(px(7.)),
        )
        .child(
            btn(move || {
                let mut items =
                    vec![MenuItem::new("根目录").on_select(move || directory.set(String::new()))];
                for folder in folders.clone() {
                    items.push(
                        MenuItem::new(&folder).on_select(move || directory.set(folder.clone())),
                    )
                }
                drop(popup_menu(items))
            })
            .h(px(42.))
            .border_1()
            .border_color(RULE)
            .px(px(10.))
            .gap(px(8.))
            .child(
                view()
                    .size(px(22.))
                    .bg(rgb(0xffebcc))
                    .rounded(px(6.))
                    .items_center()
                    .justify_center()
                    .child(icon("Folder", 15., AdaptiveColor::rgb(0xba792e, 0xba792e))),
            )
            .child(label(name, 13.5, TEXT).truncate().max_w(px(146.)))
            .child(icon("ChevronRight", 12., DIM))
            .child(
                text(move || {
                    if directory.get().is_empty() {
                        "根目录".into()
                    } else {
                        directory.get()
                    }
                })
                .flex_1()
                .truncate()
                .text_size(px(13.5))
                .text_color(BODY),
            )
            .child(icon("ChevronDown", 15., ICON)),
        )
        .child(dynamic(move || {
            (!err.get().is_empty()).then(|| label(err.get(), 12., WARN).mt(px(7.)))
        }))
        .child(
            row()
                .mt(px(26.))
                .gap(px(9.))
                .justify_end()
                .child(
                    btn(move || close(ui))
                        .w(px(74.))
                        .h(px(35.))
                        .border_1()
                        .border_color(RULE)
                        .child(label("取消", 13., BODY)),
                )
                .child(
                    btn(submit)
                        .test_id("confirm-create")
                        .bg(ACCENT)
                        .hover(|v| v.bg(PURPLE))
                        .w(px(74.))
                        .h(px(35.))
                        .style_when(move || value.get().trim().is_empty(), |s| s.opacity(0.44))
                        .child(
                            text("创建")
                                .text_color(white())
                                .text_size(px(13.))
                                .font_weight(FontWeight::SEMIBOLD),
                        ),
                ),
        )
}
fn command_list(ui: Ui, kind: Kind, query: &str, index: usize, typed: bool) -> View {
    let trigger = ui.trigger(kind);
    let matches = ui.commands(kind, query);
    let active = index % matches.len().max(1);
    let mut rows = view();
    let scroll_ref = element_ref();
    if active >= 7 {
        request_animation_frame(move |_| {
            scroll_ref.scroll_to_offset(px((active - 6) as f32 * 38.), false)
        });
    }
    if matches.is_empty() {
        rows = rows.child(label("没有匹配的命令", 13., MUTED).p(px(14.)))
    }
    for (position, cmd) in matches.into_iter().enumerate() {
        let name = cmd.name.clone();
        let pic = cmd.icon;
        let hint = cmd.hint;
        let alias = if cmd.alias.is_empty() {
            String::new()
        } else {
            format!("{trigger}{}", cmd.alias)
        };
        let token = typed.then(|| query.to_owned());
        let current = active == position;
        let color = if current { PURPLE } else { TEXT };
        rows = rows.child(
            btn(move || {
                close(ui);
                editor::apply_command(ui, &cmd, token.as_deref())
            })
            .h(px(38.))
            .px(px(12.))
            .gap(px(12.))
            .w_full()
            .hover(|v| v.bg(TINT))
            .when(current, |s| s.bg(TINT))
            .child(icon(pic, 16., if current { PURPLE } else { ICON }))
            .child(label(name, 13., color))
            .when(!alias.is_empty(), |s| {
                s.child(
                    label(alias, 11., if current { PURPLE } else { MUTED })
                        .bg(if current { WASH } else { SOFT })
                        .rounded(px(4.))
                        .px(px(5.))
                        .py(px(2.)),
                )
            })
            .child(view().flex_1())
            .child(
                label(
                    if current { "↵" } else { hint },
                    12.,
                    if current { ACCENT } else { MUTED },
                )
                .font_family("Menlo"),
            ),
        );
    }
    popup(295.)
        .rounded(px(14.))
        .p(px(6.))
        .child(
            row()
                .h(px(37.))
                .px(px(9.))
                .gap(px(8.))
                .child(
                    label(trigger, 13., PURPLE)
                        .bg(TINT)
                        .w(px(22.))
                        .h(px(22.))
                        .line_height(px(22.))
                        .rounded(px(6.))
                        .text_center(),
                )
                .child(
                    label(kind.title(), 13., INK)
                        .font_weight(FontWeight::SEMIBOLD)
                        .flex_1(),
                )
                .when(
                    typed && query.is_empty() && ui.data.with(|m| m.prefs.aliases),
                    |s| s.child(label("支持拼音检索", 11.5, MUTED)),
                )
                .child(
                    tool("Settings2", "快捷命令设置", move || {
                        ui.open_preferences(kind.section())
                    })
                    .size(px(21.)),
                ),
        )
        .child(
            scroll()
                .element_ref(&scroll_ref)
                .max_h(px(278.))
                .child(rows),
        )
        .child(
            row()
                .h(px(29.))
                .pt(px(4.))
                .px(px(10.))
                .border_t_1()
                .border_color(EDGE)
                .child(label("↑ ↓  选择     ↵  确认", 11.5, MUTED).flex_1())
                .child(label("esc  退出", 11.5, MUTED)),
        )
}
fn actions(ui: Ui) -> View {
    let selected = ui.edit().is_some_and(|a| !a.selected_text().is_empty());
    let mut items = popup(224.)
        .child(
            row()
                .h(px(30.))
                .px(px(10.))
                .child(icon("TextQuote", 15., MUTED))
                .child(label(
                    if selected {
                        "所选文字"
                    } else {
                        "当前段落"
                    },
                    12.5,
                    MUTED,
                )),
        )
        .child(rule())
        .child(entry(ui, "Sparkles", "询问 Agent", "⌘ J", move || {
            ui.ask_agent()
        }));
    for (pic, caption) in [
        ("WandSparkles", "润色文字"),
        ("BookOpen", "解释所选内容"),
        ("CheckCheck", "检查逻辑与事实"),
        ("Languages", "翻译"),
    ] {
        items = items.child(entry(ui, pic, caption, "›", move || {
            ui.prepare_prompt(caption)
        }))
    }
    items = items.child(rule());
    for (pic, title, hint, op) in [
        ("Scissors", "剪切", "⌘ X", EditorCommand::Cut),
        ("Copy", "复制", "⌘ C", EditorCommand::Copy),
        ("Clipboard", "粘贴", "⌘ V", EditorCommand::Paste),
    ] {
        items = items.child(entry(ui, pic, title, hint, move || ui.command(op)))
    }
    items
        .child(rule())
        .child(entry(ui, "Bold", "格式", "›", move || {
            ui.sheet.set(Sheet::Commands(false))
        }))
        .child(
            entry(ui, "FileText", "引用文章", "[[", move || {
                ui.choose_article(None)
            })
            .test_id("article-menu"),
        )
        .child(entry(ui, "Link", "添加链接", "", move || {
            if let Some(link) = ui.data.with(|m| {
                m.prefs
                    .commands
                    .entries(Kind::Markdown)
                    .into_iter()
                    .find(|c| c.action() == shortcuts::Action::Link)
            }) {
                editor::apply_command(ui, &link, None)
            }
        }))
        .child(entry(ui, "Image", "插入图片", "", move || {
            ui.pick_image()
        }))
        .child(rule())
        .child(entry(ui, "Search", "在项目中搜索", "", move || {
            let q = ui.edit().map(|a| a.selected_text()).unwrap_or_default();
            crate::ui::search(ui);
            ui.query.set(q)
        }))
}
pub fn show(ui: Ui) -> Option<View> {
    let sheet = ui.sheet.get();
    if sheet == Sheet::None {
        return None;
    }
    let modal = matches!(
        sheet,
        Sheet::Search
            | Sheet::Articles(_)
            | Sheet::Create(..)
            | Sheet::Reference(_)
            | Sheet::Picture(_)
    );
    let width = window().width.0;
    let right = width
        - if matches!(ui.panel.get(), Panel::Chat | Panel::Notes) {
            ui.chat_width.get()
        } else {
            0.
        };
    let content = match sheet {
        Sheet::None => return None,
        Sheet::Search => search(ui),
        Sheet::Articles(request) => crate::references::picker(ui, request),
        Sheet::Create(folder, dir) => create(ui, folder, dir),
        Sheet::Reference(value) => dialog()
            .w(px(560.))
            .child(header(ui, "Eye", "发送内容与权限"))
            .child(
                scroll().max_h(px(420.)).child(
                    label(value, 14., TEXT)
                        .line_height(px(24.))
                        .selectable(true),
                ),
            ),
        Sheet::Picture(url) => {
            let mut content =
                dialog()
                    .max_w(percentage(94.))
                    .child(header(ui, "Image", filename(&url)));
            if let Some((src, _)) = reader::picture_source(ui, &url) {
                content = content.child(
                    image(src)
                        .object_fit(ResizeMode::Contain)
                        .w(px(width * 0.7))
                        .h(px(window().height.0 * 0.67)),
                );
            } else {
                content = content.child(label("找不到图片", 14., MUTED))
            }
            content
        }
        Sheet::Layout => {
            let reading = ui.shelves.active.get();
            let mode = |caption, pic, select| {
                let active = select == reading;
                let color = if active { PURPLE } else { TEXT };
                btn(move || ui.switch_workspace(select))
                    .test_id(if select {
                        "mode-reading"
                    } else {
                        "mode-creative"
                    })
                    .label(caption)
                    .h(px(37.))
                    .w_full()
                    .px(px(10.))
                    .gap(px(10.))
                    .when(active, |v| v.bg(TINT))
                    .child(icon(pic, 17., color))
                    .child(label(caption, 14., color).flex_1().font_weight(if active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    }))
                    .when(active, |v| v.child(icon("Check", 16., PURPLE)))
            };
            let mut menu = popup(228.)
                .child(label("切换模式", 12., MUTED).p(px(9.)))
                .child(mode("创意模式", "PencilLine", false))
                .child(mode("阅读模式", "BookOpen", true))
                .child(rule());
            if reading {
                menu = menu
                    .child(entry(ui, "Compass", "书城", "", move || {
                        ui.shelves.show(crate::shelf::Tab::Discover)
                    }))
                    .child(entry(ui, "LibraryBig", "我的书架", "", move || {
                        ui.shelves.show(crate::shelf::Tab::Shelf)
                    }))
                    .child(entry(ui, "Import", "导入书籍", "⌘ O", move || {
                        ui.shelves.import_dialog()
                    }));
            } else {
                menu = menu
                    .child(label("创意布局", 12., MUTED).p(px(9.)))
                    .child(entry(ui, "Columns3", "三栏工作台", "", move || {
                        ui.apply_layout(crate::preferences::Layout::Desk)
                    }))
                    .child(entry(ui, "Maximize", "专注写作", "", move || {
                        ui.apply_layout(crate::preferences::Layout::Focus)
                    }))
                    .child(entry(ui, "List", "大纲视图", "", move || {
                        ui.apply_layout(crate::preferences::Layout::Outline)
                    }))
                    .child(rule())
                    .child(entry(
                        ui,
                        "ArrowRight",
                        "开启布局对比栏",
                        "",
                        move || ui.compare_layouts(),
                    ));
            }
            let (x, y) = if reading && ui.shelves.current.get().is_none() {
                crate::shelf::menu_origin()
            } else {
                (14., 51.)
            };
            anchor(menu, x, y, 228., 324.)
        }
        Sheet::More => {
            let mut menu = popup(200.);
            let doc = ui.file.get().is_some();
            if ui.data.with(|m| m.library().is_some()) {
                menu = menu.child(entry(ui, "FilePlus2", "新建笔记", "", move || {
                    ui.create(false, String::new())
                }));
            }
            if doc && ui.mode.get() != Mode::Read {
                menu = menu
                    .child(entry(ui, "Save", "保存", "⌘ S", move || {
                        ui.save();
                    }))
                    .child(entry(
                        ui,
                        "Download",
                        "另存副本",
                        "⇧ ⌘ S",
                        move || ui.save_as(),
                    ));
            }
            if ui.data.with(|m| crate::model::markdown(m.path())) {
                menu = menu.child(
                    entry(ui, "LibraryBig", "加入书架", "", move || {
                        ui.collect_draft()
                    })
                    .test_id("collect-draft"),
                );
            }
            menu = menu
                .child(rule())
                .child(entry(ui, "Columns3", "切换布局", "", move || {
                    ui.sheet.set(Sheet::Layout)
                }))
                .child(entry(ui, "Settings2", "设置", "⌘ ,", move || {
                    ui.open_preferences(0)
                }));
            anchor(
                menu,
                right
                    - 217.
                    - if doc && ui.panel.get() != Panel::Chat {
                        86.
                    } else {
                        0.
                    },
                49.,
                200.,
                220.,
            )
        }
        Sheet::Suggest(x, y, kind, q, n) => anchor(
            command_list(ui, kind, &q, n as usize, true),
            x as f32 - 7.,
            y as f32 + 4.,
            295.,
            358.,
        ),
        Sheet::Editor(x, y) => anchor(actions(ui), x as f32, y as f32, 224., 515.),
        Sheet::Commands(ai) => {
            let kind = if ai { Kind::Ai } else { Kind::Markdown };
            let filter = signal(String::new());
            let selected = signal(0usize);
            for (key, delta) in [("down", 1), ("up", -1)] {
                on_key(key, move |_| {
                    selected.update(|v| *v = v.saturating_add_signed(delta))
                });
            }
            view()
                .w(px(295.))
                .bg(PAPER)
                .rounded(px(14.))
                .shadow_lg()
                .child(
                    row()
                        .px(px(16.))
                        .h(px(42.))
                        .child(icon("Search", 15., DIM))
                        .child(
                            input()
                                .auto_focus(true)
                                .h_full()
                                .flex_1()
                                .text_size(px(13.))
                                .text_color(INK)
                                .placeholder(if ui.data.with(|m| m.prefs.aliases) {
                                    "搜索名称、拼音或首字母"
                                } else {
                                    "搜索快捷命令"
                                })
                                .on_change(move |s: &str| {
                                    let normalized = shortcuts::normalize(s);
                                    filter.set(
                                        normalized
                                            .trim_start_matches(ui.trigger(kind).as_str())
                                            .to_owned(),
                                    );
                                    selected.set(0)
                                })
                                .on_submit(move |_: &str| {
                                    let list = ui.commands(kind, &filter.get());
                                    if let Some(cmd) = list.get(selected.get() % list.len().max(1))
                                    {
                                        close(ui);
                                        editor::apply_command(ui, cmd, None)
                                    }
                                }),
                        ),
                )
                .child(dynamic(move || {
                    command_list(ui, kind, &filter.get(), selected.get(), false)
                }))
                .absolute()
                .right(px((width - right + 48.).min(width - 280.)))
                .bottom(px(40.))
        }
        Sheet::Reading => reader::styles(ui),
    };
    Some(
        view()
            .absolute()
            .top(px(0.))
            .left(px(0.))
            .size_full()
            .items_center()
            .justify_center()
            .z_index(100)
            .child(
                view()
                    .absolute()
                    .size_full()
                    .on_press(move || {
                        if matches!(ui.sheet.get_untracked(), Sheet::Suggest(..)) {
                            ui.prose.command("cancel", serde_json::Value::Null)
                        }
                        close(ui)
                    })
                    .when(modal, |v| {
                        v.bg(
                            AdaptiveColor::rgb(0x202039, 0x050511).opacity(if ui.night.get() {
                                0.4
                            } else {
                                0.23
                            }),
                        )
                    }),
            )
            .child(content),
    )
}
