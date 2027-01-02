use crate::{
    assistant, editor,
    model::{self, ext, filename, parent},
    reader,
    workspace::{Mode, Panel, Ui},
};
use nsh_base::{h_resizable, input, resizable_panel};
use nsh_core::element::ImageSrc;
use nsh_core::{
    desktop::MenuRole,
    element::desktop::{MenuItem as Item, popup_menu, set_application_menu},
    prelude::*,
};
use std::{collections::HashMap, sync::OnceLock};

pub const PAPER: AdaptiveColor = AdaptiveColor::rgb(0xffffff, 0x22232a);
pub const SIDEBAR: AdaptiveColor = AdaptiveColor::rgb(0xf8f8fb, 0x1c1d23);
pub const ASIDE: AdaptiveColor = AdaptiveColor::rgb(0xfdfdfe, 0x1f2027);
pub const INK: AdaptiveColor = AdaptiveColor::rgb(0x22232b, 0xeff0f7);
pub const BODY: AdaptiveColor = AdaptiveColor::rgb(0x393b45, 0xdcdde7);
pub const TEXT: AdaptiveColor = AdaptiveColor::rgb(0x494c57, 0xd2d2de);
pub const MUTED: AdaptiveColor = AdaptiveColor::rgb(0x797d8a, 0xa2a4b2);
pub const ICON: AdaptiveColor = AdaptiveColor::rgb(0x696d7b, 0xb4b6c1);
pub const DIM: AdaptiveColor = AdaptiveColor::rgb(0x9599a6, 0x9495a3);
pub const EDGE: AdaptiveColor = AdaptiveColor::rgb(0xe9e9ef, 0x33343e);
pub const RULE: AdaptiveColor = AdaptiveColor::rgb(0xe3e3eb, 0x393b49);
pub const HOVER: AdaptiveColor = AdaptiveColor::rgb(0xededf3, 0x2e3039);
pub const SOFT: AdaptiveColor = AdaptiveColor::rgb(0xf5f5f9, 0x292a33);
pub const WASH: AdaptiveColor = AdaptiveColor::rgb(0xedeaff, 0x373153);
pub const TINT: AdaptiveColor = AdaptiveColor::rgb(0xf5f3ff, 0x302d42);
pub const ACCENT: AdaptiveColor = AdaptiveColor::rgb(0x735ce5, 0xb0a1ff);
pub const PURPLE: AdaptiveColor = AdaptiveColor::rgb(0x6551d7, 0xb9adff);
pub const WARN: AdaptiveColor = AdaptiveColor::rgb(0xa14d27, 0xf1aa7f);

#[derive(Clone, PartialEq)]
pub enum Sheet {
    None,
    More,
    Search,
    Layout,
    Create(bool, String),
    Reading,
    Annotation(crate::reader::notes::Popup),
    Picture(String),
    Reference(String),
    Commands(bool),
    Editor(u32, u32),
    Extension(crate::extensions::panel::Panel),
    Appearance(crate::preferences::picker::Picker, f32, f32),
    Suggest(u32, u32, crate::shortcuts::Kind, String, u32),
}

pub fn icon(name: &'static str, sz: f32, tint: AdaptiveColor) -> View {
    static ICONS: OnceLock<HashMap<String, String>> = OnceLock::new();
    let markup = &ICONS
        .get_or_init(|| serde_json::from_str(include_str!("../art.json")).expect("图标资源无效"))
        [name];
    let height = if name == "Plane" {
        sz * 118. / 206.
    } else {
        sz
    };
    view()
        .flex_none()
        .w(px(sz))
        .h(px(height))
        .pointer_events(PointerEvents::None)
        .child(
            image(move || {
                ImageSrc::svg_markup(&markup.replace("currentColor", &color(tint).to_hex()))
            })
            .size_full()
            .object_fit(ResizeMode::Contain),
        )
}
pub fn btn(run: impl Fn() + 'static) -> View {
    view()
        .flex_row()
        .items_center()
        .justify_center()
        .role(AccessibilityRole::Button)
        .cursor_pointer()
        .rounded(px(7.))
        .hover(|v| v.bg(HOVER))
        .on_press(run)
}
pub fn tool(name: &'static str, title: &'static str, run: impl Fn() + 'static) -> View {
    btn(run)
        .size(px(30.))
        .flex_none()
        .label(title)
        .tooltip(
            label(title, 12., PAPER)
                .bg(INK)
                .px(px(7.))
                .py(px(4.))
                .rounded(px(5.)),
        )
        .child(icon(name, 17., ICON))
}
pub fn glyph(path: &str, active: bool) -> (&'static str, AdaptiveColor) {
    let (name, tint) = match ext(path).as_str() {
        "pdf" => ("FileType", AdaptiveColor::rgb(0xd76a56, 0xeb836d)),
        "txt" => ("FileText", AdaptiveColor::rgb(0x549582, 0x64b29b)),
        "xml" => ("FileCode2", AdaptiveColor::rgb(0x4878c4, 0x78adf6)),
        "yaml" | "yml" => ("FileSliders", AdaptiveColor::rgb(0xba792e, 0xe9b467)),
        _ if model::markdown(path) => ("FileText", MUTED),
        _ => ("Image", MUTED),
    };
    (name, if active { ACCENT } else { tint })
}
pub fn format_name(path: &str) -> &'static str {
    match ext(path).as_str() {
        "pdf" => "PDF",
        "txt" => "TXT",
        "xml" => "XML",
        "yaml" | "yml" => "YAML",
        _ => "Markdown",
    }
}

pub fn label(s: impl Into<String>, size: f32, color: AdaptiveColor) -> Text {
    text(s.into())
        .text_size(px(size))
        .font_family("PingFang SC")
        .text_color(color)
}
pub fn row() -> View {
    view().flex_row().items_center().gap(px(6.))
}
pub fn action(s: impl Into<String>, run: impl Fn() + 'static) -> View {
    let s = s.into();
    view()
        .h(px(29.))
        .px(px(9.))
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .role(AccessibilityRole::Button)
        .cursor_pointer()
        .hover(|s| s.bg(WASH))
        .on_press(run)
        .child(
            label(s, 13., INK)
                .font_weight(FontWeight::MEDIUM)
                .number_of_lines(1),
        )
}
pub fn primary(s: &str, run: impl Fn() + 'static) -> View {
    view()
        .px(px(14.))
        .h(px(32.))
        .rounded(px(7.))
        .bg(rgb(0x7655a7))
        .hover(|s| s.bg(rgb(0x62428e)))
        .role(AccessibilityRole::Button)
        .cursor_pointer()
        .items_center()
        .justify_center()
        .on_press(run)
        .child(
            text(s.to_owned())
                .text_color(white())
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD),
        )
}
pub fn field(hint: &str) -> Input {
    input()
        .placeholder(hint.to_string())
        .h(px(32.))
        .px(px(9.))
        .text_size(px(13.))
        .text_color(INK)
        .rounded(px(7.))
        .bg(PAPER)
        .border_1()
        .border_color(RULE)
}
pub fn search(ui: Ui) {
    if ui.settings.get_untracked() {
        ui.search.focus();
        return;
    }
    if ui.data.with(|m| m.library().is_some()) {
        ui.query.set(String::new());
        ui.sheet.set(Sheet::Search)
    }
}
pub fn menu(ui: Ui) {
    let item = |s: &str, key: &str, f: fn(Ui)| {
        let key = key.to_string();
        let in_settings = matches!(key.as_str(), "mod+," | "mod+k");
        Item::new(s).shortcut(&key).on_select(move || {
            if ui.settings.get_untracked() {
                if in_settings {
                    f(ui)
                }
                return;
            }
            if ui.shelves.active.get_untracked() {
                match key.as_str() {
                    "mod+o" => ui.shelves.import_dialog(),
                    "mod+k" if ui.shelves.current.get_untracked().is_none() => {
                        ui.shelves.focus_search()
                    }
                    "mod+j" if ui.shelves.current.get_untracked().is_some() => {
                        ui.shelves.reader().ask_agent()
                    }
                    "mod+," => f(ui),
                    "mod+shift+w" => ui.shelves.back(),
                    _ => (),
                }
            } else {
                f(ui)
            }
        })
    };
    let standard = |role, label: &str| Item::role(role).label(label);
    set_application_menu(vec![
        Item::submenu(
            "纸屿",
            [
                standard(MenuRole::About, "关于纸屿"),
                Item::new("创意模式").on_select(move || {
                    ui.settings.set(false);
                    ui.switch_workspace(false)
                }),
                Item::new("阅读模式").on_select(move || {
                    ui.settings.set(false);
                    ui.switch_workspace(true)
                }),
                Item::separator(),
                item("设置…", "mod+,", |u| {
                    if u.settings.get_untracked() {
                        u.leave_preferences()
                    } else {
                        u.open_preferences(0)
                    }
                }),
                Item::separator(),
                standard(MenuRole::Hide, "隐藏纸屿"),
                standard(MenuRole::HideOthers, "隐藏其他"),
                standard(MenuRole::ShowAll, "显示全部"),
                Item::separator(),
                standard(MenuRole::Quit, "退出纸屿"),
            ],
        ),
        Item::submenu(
            "文件",
            [
                item("打开项目或导入书籍…", "mod+o", |u| u.open(None)),
                Item::new("导入书籍…").on_select(move || {
                    ui.settings.set(false);
                    ui.switch_workspace(true);
                    ui.shelves.import_dialog()
                }),
                item("新建笔记…", "mod+n", |u| {
                    u.create(false, String::new())
                }),
                item("新建文件夹…", "mod+shift+n", |u| {
                    u.create(true, String::new())
                }),
                item("重新读取项目", "mod+r", Ui::refresh_current),
                Item::separator(),
                item("保存", "mod+s", |u| {
                    u.save();
                }),
                item("另存副本…", "mod+shift+s", Ui::save_as),
                Item::separator(),
                item("关闭项目", "mod+shift+w", |u| u.close(false)),
                standard(MenuRole::Close, "关闭窗口"),
            ],
        ),
        Item::submenu(
            "编辑",
            [
                standard(MenuRole::Undo, "撤销"),
                standard(MenuRole::Redo, "重做"),
                Item::separator(),
                standard(MenuRole::Cut, "剪切"),
                standard(MenuRole::Copy, "复制"),
                standard(MenuRole::Paste, "粘贴"),
                standard(MenuRole::SelectAll, "全选"),
                Item::separator(),
                item("查找与替换", "mod+f", |u| u.finding.set(true)),
                item("搜索项目", "mod+k", search),
                item("询问助手", "mod+j", Ui::ask_agent),
            ],
        ),
        Item::submenu("格式", editor::formats(ui)),
        Item::submenu(
            "显示",
            [
                item("项目栏", "mod+1", |u| u.left.update(|v| *v = !*v)),
                item("文稿大纲", "mod+2", |u| {
                    u.left.set(true);
                    u.outline.update(|v| *v = !*v)
                }),
                item("切换阅读", "mod+shift+r", Ui::toggle_read),
                item("实时预览", "mod+shift+p", Ui::toggle_split),
                item("增大字号", "mod+=", |u| u.zoom(1.)),
                item("减小字号", "mod+-", |u| u.zoom(-1.)),
            ],
        ),
        Item::submenu(
            "窗口",
            [
                standard(MenuRole::Minimize, "最小化"),
                standard(MenuRole::Zoom, "缩放"),
                standard(MenuRole::ToggleFullScreen, "切换全屏"),
            ],
        ),
    ]);
}

pub fn layout(ui: Ui) -> impl IntoElement {
    let (left, right) = ui.data.with(|m| (m.prefs.left, m.prefs.right));
    let sidebar = move || {
        ui.left.get()
            && (!matches!(ui.panel.get(), Panel::Chat | Panel::Notes) || window().width.0 >= 940.)
    };
    let prefs = move || ui.settings.get();
    effect(move || {
        set_color_scheme(if ui.night.get() {
            Appearance::Dark
        } else {
            Appearance::Light
        })
    });
    on_key("escape", move |_| {
        if ui.sheet.get_untracked() != Sheet::None {
            if matches!(ui.sheet.get_untracked(), Sheet::Suggest(..)) {
                ui.prose.command("cancel", serde_json::Value::Null)
            }
            ui.sheet.set(Sheet::None)
        } else if prefs() {
            if ui.query.get_untracked().is_empty() {
                ui.leave_preferences()
            } else {
                ui.query.set(String::new());
                ui.search.focus()
            }
        } else if ui.shelves.active.get_untracked() {
            let reader = ui.shelves.reader();
            if reader.quiet.get_untracked() {
                reader.quiet.set(false)
            } else if reader.left.get_untracked() {
                reader.left.set(false)
            } else if reader.panel.get_untracked() != Panel::None {
                reader.panel.set(Panel::None)
            } else {
                ui.shelves.back()
            }
        } else if ui.quiet.get_untracked() {
            ui.quiet.set(false)
        } else if ui.finding.get_untracked() {
            ui.finding.set(false);
            ui.find.set(String::new())
        }
    });
    let right_outline = move || ui.layout.get() == crate::preferences::Layout::Outline;
    let panels = h_resizable()
        .size_full()
        .handle_class("w-px bg-transparent group-hover:bg-primary")
        .handle_thumb_class(
            "w-[4px] h-[28px] rounded-full bg-[#9599a6]/30 group-hover:bg-[#735ce5]",
        )
        .child(
            resizable_panel()
                .size(move || {
                    Some(px(if left > 0. {
                        left
                    } else {
                        (window().width.0 * 0.186).round().clamp(211., 296.)
                    }))
                })
                .visible(move || sidebar() && !right_outline())
                .size_range(px(196.)..px(480.))
                .on_resize(move |v: &Points| {
                    ui.data.with(|m| m.prefs.left = v.0);
                    ui.persist()
                })
                .child(library(ui)),
        )
        .child(resizable_panel().min_size(px(400.)).child(center(ui)))
        .child(
            resizable_panel()
                .visible(move || sidebar() && right_outline())
                .size(move || {
                    Some(px(if left > 0. {
                        left
                    } else {
                        (window().width.0 * 0.21).round().clamp(220., 350.)
                    }))
                })
                .size_range(px(196.)..px(480.))
                .on_resize(move |v: &Points| {
                    ui.data.with(|m| m.prefs.left = v.0);
                    ui.persist()
                })
                .child(dynamic(move || right_outline().then(|| library(ui)))),
        )
        .child(
            resizable_panel()
                .size(move || {
                    Some(px(if right > 0. {
                        right
                    } else {
                        (window().width.0 * 0.28).round().clamp(288., 440.)
                    }))
                })
                .visible(move || {
                    matches!(ui.panel.get(), Panel::Chat | Panel::Notes) && ui.file.get().is_some()
                })
                .size_range(px(288.)..px(960.))
                .on_resize(move |v: &Points| {
                    ui.data.with(|m| m.prefs.right = v.0);
                    ui.persist()
                })
                .child(right_panel(ui)),
        );
    view()
        .size_full()
        .bg(PAPER)
        .text_color(INK)
        .child(
            view()
                .size_full()
                .style_when(move || prefs() || ui.shelves.active.get(), |s| s.hidden())
                .style_when(
                    move || {
                        matches!(
                            ui.sheet.get(),
                            Sheet::Search
                                | Sheet::Create(..)
                                | Sheet::Reference(_)
                                | Sheet::Picture(_)
                        )
                    },
                    |s| s.blur(px(1.8)),
                )
                .child(panels),
        )
        .child(dynamic(move || {
            ui.shelves
                .active
                .get()
                .then(|| crate::shelf::surface(ui).style_when(prefs, |v| v.hidden()))
        }))
        .child(dynamic(move || {
            prefs().then(|| crate::preferences::page(ui))
        }))
        .child(dynamic(move || {
            if ui.shelves.active.get() {
                None
            } else {
                crate::preferences::compare_bar(ui)
            }
        }))
        .child(dynamic(move || {
            if ui.shelves.active.get() && ui.shelves.current.get().is_none() {
                None
            } else {
                reader::selection(ui.shown())
            }
        }))
        .child(dynamic(move || {
            crate::sheets::show(if ui.sheet.get() == Sheet::Layout {
                ui
            } else {
                ui.shown()
            })
        }))
        .child(dynamic(move || {
            let msg = ui.status.get();
            (!msg.is_empty()).then(|| {
                view()
                    .absolute()
                    .bottom(px(110.))
                    .left(px(0.))
                    .w_full()
                    .items_center()
                    .pointer_events(PointerEvents::None)
                    .z_index(99)
                    .child(
                        view()
                            .bg(rgb(0x292935))
                            .rounded(px(20.))
                            .px(px(18.))
                            .py(px(9.))
                            .shadow_lg()
                            .child(
                                text(msg)
                                    .text_size(px(13.))
                                    .line_height(px(19.5))
                                    .text_color(white()),
                            ),
                    )
            })
        }))
}
impl Ui {
    pub fn change_dark(self, night: bool) {
        self.night.set(night);
        self.data.with(|m| m.prefs.dark = night);
        self.persist()
    }
    pub fn focus_mode(self) {
        use crate::preferences::Layout;
        self.apply_layout(if self.layout.get_untracked() == Layout::Focus {
            Layout::Desk
        } else {
            Layout::Focus
        });
    }
}

fn welcome(ui: Ui) -> View {
    let (recent, project) = ui
        .data
        .with(|m| (m.recent.clone(), m.library().map(|l| l.name.clone())));
    let empty = project.is_some();
    let mut body = view()
        .gap(px(12.))
        .items_center()
        .max_w_full()
        .max_h_full()
        .child(if empty {
            icon("Folder", 35., MUTED)
        } else {
            icon("Logo", 54., INK)
        })
        .child(
            label(project.unwrap_or_else(|| "纸屿".into()), 24., INK)
                .font_weight(FontWeight::BOLD)
                .line_height(px(36.)),
        )
        .child(
            label(
                if empty {
                    "这个项目里还没有可编辑的文件"
                } else {
                    "选择一个本地文件夹，开始写作。"
                },
                14.,
                MUTED,
            )
            .line_height(px(21.))
            .mb(px(8.)),
        )
        .child(
            btn(move || {
                if empty {
                    ui.create(false, String::new())
                } else {
                    ui.open(None)
                }
            })
            .test_id("open-project")
            .bg(WASH)
            .rounded(px(8.))
            .h(px(37.))
            .px(px(14.))
            .gap(px(8.))
            .child(icon(
                if empty { "FilePlus2" } else { "FolderInput" },
                16.,
                PURPLE,
            ))
            .child(
                label(
                    if empty {
                        "新建第一篇笔记"
                    } else {
                        "选择文件夹"
                    },
                    14.,
                    PURPLE,
                )
                .font_weight(FontWeight::MEDIUM),
            )
            .when(!empty, |v| v.child(label("⌘ O", 12., PURPLE).ml(px(10.)))),
        );
    if !empty && !recent.is_empty() {
        let mut list = view().w(px(320.)).max_w_full().pt(px(20.)).child(
            label("最近打开", 12., MUTED)
                .font_weight(FontWeight::MEDIUM)
                .line_height(px(18.))
                .ml(px(10.))
                .mb(px(8.)),
        );
        for path in recent.into_iter().take(5) {
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let parent = path
                .parent()
                .and_then(std::path::Path::file_name)
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            list = list.child(
                btn(move || ui.open(Some(path.clone())))
                    .h(px(39.))
                    .gap(px(8.))
                    .px(px(10.))
                    .hover(|s| s.bg(WASH))
                    .child(icon("Folder", 16., PURPLE))
                    .child(label(name, 14., INK).truncate().flex_1())
                    .child(
                        label(parent, 11.67, MUTED)
                            .max_w(percentage(40.))
                            .truncate(),
                    ),
            );
        }
        body = body.child(list)
    }
    view()
        .flex_1()
        .items_center()
        .justify_center()
        .p(px(24.))
        .child(body)
}

pub fn brand(ui: Ui) -> View {
    btn(move || ui.sheet.set(Sheet::Layout))
        .test_id("mode-menu")
        .label("切换模式")
        .gap(px(6.))
        .h(px(36.))
        .pr(px(5.))
        .child(icon("Logo", 28., INK))
        .child(
            label("纸屿", 17., INK)
                .letter_spacing(px(0.4))
                .font_weight(FontWeight(680)),
        )
        .child(icon("ChevronDown", 14., MUTED))
}
fn library(ui: Ui) -> View {
    let opened = computed(move || {
        ui.tree.get();
        ui.data.with(|m| m.library().is_some())
    });
    let tab = move |title: &'static str, outline: bool| {
        let selected = move || ui.outline.get() == outline;
        btn(move || {
            if opened.get() || !outline {
                ui.outline.set(outline)
            }
        })
        .w(px(28.))
        .h(px(34.))
        .ml(px(3.))
        .mr(px(18.))
        .hover(|s| s.bg(SIDEBAR))
        .style_when(move || outline && !opened.get(), |s| s.opacity(0.44))
        .child(dynamic(move || {
            label(title, 13., if selected() { INK } else { MUTED }).font_weight(if selected() {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::MEDIUM
            })
        }))
        .child(dynamic(move || {
            selected().then(|| {
                view()
                    .absolute()
                    .bottom(px(0.))
                    .h(px(2.))
                    .w(px(24.))
                    .rounded(px(1.))
                    .bg(ACCENT)
            })
        }))
    };
    view()
        .size_full()
        .bg(SIDEBAR)
        .border_r_1()
        .border_color(RULE)
        .child(
            row()
                .h(px(65.))
                .pl(px(17.))
                .pr(px(13.))
                .child(dynamic(move || {
                    if ui.layout.get() == crate::preferences::Layout::Outline {
                        label("导航", 15., INK)
                            .font_weight(FontWeight::SEMIBOLD)
                            .into_element()
                    } else {
                        brand(ui).into_element()
                    }
                }))
                .child(view().flex_1())
                .child(
                    tool("PanelLeftClose", "收起侧栏", move || ui.left.set(false))
                        .test_id("sidebar-close"),
                ),
        )
        .child(
            btn(move || search(ui))
                .h(px(35.))
                .mx(px(15.))
                .mt(px(3.))
                .mb(px(15.))
                .px(px(10.))
                .gap(px(9.))
                .bg(PAPER)
                .border_1()
                .border_color(RULE)
                .rounded(px(8.))
                .style_when(move || !opened.get(), |s| s.opacity(0.44))
                .child(icon("Search", 16., MUTED))
                .child(label("搜索当前项目", 13., MUTED).flex_1())
                .child(label("⌘ K", 12., DIM)),
        )
        .child(
            row()
                .gap(px(0.))
                .h(px(34.))
                .pl(px(3.))
                .mx(px(13.))
                .mb(px(9.))
                .child(tab("项目", false))
                .child(tab("大纲", true))
                .child(view().flex_1())
                .child(dynamic(move || {
                    opened.get().then(|| {
                        tool("RefreshCw", "重新读取项目", move || {
                            ui.refresh_current()
                        })
                        .size(px(28.))
                    })
                }))
                .child(tool("FolderInput", "打开本地项目", move || ui.open(None)).size(px(28.))),
        )
        .child(dynamic(move || {
            if ui.outline.get() {
                editor::outline(ui)
            } else {
                view()
                    .flex_1()
                    .child(scroll().flex_1().child(dynamic(move || tree(ui))))
            }
        }))
        .child(
            row()
                .px(px(14.))
                .h(px(54.))
                .border_t_1()
                .border_color(EDGE)
                .child(
                    btn(move || ui.open_preferences(0))
                        .gap(px(9.))
                        .px(px(7.))
                        .h(px(32.))
                        .child(icon("Settings2", 17., ICON))
                        .child(label("设置", 13., TEXT)),
                )
                .child(view().flex_1())
                .child(dynamic(move || {
                    if ui.night.get() {
                        tool("Sun", "浅色模式", move || ui.change_dark(false))
                    } else {
                        tool("Moon", "深色模式", move || ui.change_dark(true))
                    }
                })),
        )
}

fn tree(ui: Ui) -> View {
    ui.tree.get();
    ui.data.with(|m| {
        let mut list = view().px(px(11.)).pb(px(16.));
        if m.libraries.is_empty() {
            return list.child(label("暂无项目", 13., MUTED).mt(px(22.)).text_center());
        }
        for (index, l) in m.libraries.iter().enumerate() {
            let id = l.id.clone();
            let active = index == m.index;
            let collapsed = l.collapsed;
            let owner = id.clone();
            let menu_id = id.clone();
            let hover = signal(false);
            list = list.child(
                row()
                    .h(px(38.))
                    .gap(px(1.))
                    .rounded(px(7.))
                    .hover(|s| s.bg(HOVER))
                    .when(index > 0, |s| s.mt(px(6.)))
                    .on_mouse_enter(move |_: &MouseEvent| hover.set(true))
                    .on_mouse_leave(move |_: &MouseEvent| hover.set(false))
                    .on_context_menu(move |_: &ContextMenuEvent| project_menu(ui, &menu_id))
                    .child(
                        btn(move || ui.select(&id, None))
                            .h_full()
                            .flex_1()
                            .pl(px(9.))
                            .pr(px(7.))
                            .gap(px(9.))
                            .child(
                                view()
                                    .size(px(22.))
                                    .rounded(px(6.))
                                    .bg(AdaptiveColor::rgb(0xffebcc, 0x473933))
                                    .items_center()
                                    .justify_center()
                                    .child(icon(
                                        "Folder",
                                        15.,
                                        AdaptiveColor::rgb(0xba792e, 0xdbb988),
                                    )),
                            )
                            .child(
                                label(&l.name, 14., if active { INK } else { TEXT })
                                    .font_weight(FontWeight(600))
                                    .flex_1()
                                    .truncate(),
                            )
                            .child(
                                label(l.docs.len().to_string(), 11.5, DIM)
                                    .w(px(15.))
                                    .text_center()
                                    .style_when(hover, |s| s.hidden()),
                            ),
                    )
                    .child(
                        btn(move || {
                            ui.data.with(|m| {
                                if let Some(item) = m.libraries.iter_mut().find(|l| l.id == owner) {
                                    item.collapsed = !collapsed
                                }
                            });
                            ui.redraw()
                        })
                        .w(px(24.))
                        .h_full()
                        .mr(px(2.))
                        .child(icon(
                            if collapsed {
                                "ChevronRight"
                            } else {
                                "ChevronDown"
                            },
                            14.,
                            MUTED,
                        )),
                    )
                    .child(dynamic({
                        let id = l.id.clone();
                        move || {
                            let id = id.clone();
                            hover.get().then(|| {
                                tool("Ellipsis", "项目操作", move || project_menu(ui, &id))
                                    .size(px(24.))
                                    .absolute()
                                    .right(px(26.))
                            })
                        }
                    })),
            );
            if collapsed {
                continue;
            }
            let mut entries: Vec<_> = l
                .folders
                .iter()
                .map(|p| (p, 0, false))
                .chain(l.images.iter().map(|p| (p, 1, false)))
                .chain(l.docs.iter().map(|(p, d)| (p, 2, d.dirty())))
                .collect();
            entries.sort_by_cached_key(|(path, kind, _)| {
                let mut parts: Vec<_> = path
                    .split('/')
                    .map(|p| (0, false, p.to_lowercase()))
                    .collect();
                if let Some(last) = parts.last_mut() {
                    last.0 = if filename(path).eq_ignore_ascii_case("readme.md") {
                        1
                    } else {
                        *kind
                    };
                    last.1 = last.2.starts_with(|c: char| c.is_ascii());
                }
                parts
            });
            for (p, kind, dirty) in entries {
                let mut dir = parent(p);
                while !dir.is_empty() && l.expanded.contains(dir) {
                    dir = parent(dir)
                }
                if !dir.is_empty() {
                    continue;
                }
                let (id, path) = (l.id.clone(), p.clone());
                let (menu_id, menu_path) = (id.clone(), path.clone());
                let (more_id, more_path) = (id.clone(), path.clone());
                let selected = active && *p == l.active && kind == 2;
                let expanded = l.expanded.contains(p);
                let indent = p.matches('/').count().min(7) as f32 * 17.;
                let (file_icon, tint) = glyph(p, selected);
                let hover = signal(false);
                list = list.child(
                    row()
                        .h(px(35.))
                        .mt(px(1.))
                        .pl(px(indent + if kind == 0 { 16. } else { 36. }))
                        .pr(px(10.))
                        .gap(px(8.))
                        .rounded(px(7.))
                        .cursor_pointer()
                        .hover(|s| s.bg(HOVER))
                        .when(selected, |v| v.bg(WASH).hover(|s| s.bg(WASH)))
                        .on_mouse_enter(move |_: &MouseEvent| hover.set(true))
                        .on_mouse_leave(move |_: &MouseEvent| hover.set(false))
                        .on_context_menu(move |_: &ContextMenuEvent| {
                            if kind != 1 {
                                file_menu(ui, menu_id.clone(), menu_path.clone(), kind == 0)
                            }
                        })
                        .when(kind == 0, |v| {
                            v.child(icon(
                                if expanded {
                                    "ChevronDown"
                                } else {
                                    "ChevronRight"
                                },
                                14.,
                                MUTED,
                            ))
                            .child(
                                icon(if expanded { "FolderOpen" } else { "Folder" }, 17., ICON)
                                    .ml(px(-3.)),
                            )
                        })
                        .when(kind != 0, |v| v.child(icon(file_icon, 15.5, tint)))
                        .child(
                            label(filename(p), 13., if selected { PURPLE } else { TEXT })
                                .font_weight(if selected {
                                    FontWeight(540)
                                } else {
                                    FontWeight::NORMAL
                                })
                                .truncate()
                                .flex_1(),
                        )
                        .when(dirty, |v| v.child(label("●", 8., ACCENT)))
                        .when(kind != 1, |v| {
                            v.child(dynamic(move || {
                                let (id, p) = (more_id.clone(), more_path.clone());
                                hover.get().then(|| {
                                    tool("Ellipsis", "文稿操作", move || {
                                        file_menu(ui, id.clone(), p.clone(), kind == 0)
                                    })
                                    .size(px(24.))
                                    .absolute()
                                    .right(px(6.))
                                    .bg(SIDEBAR)
                                })
                            }))
                        })
                        .on_press(move || match kind {
                            0 => {
                                ui.data.with(|m| {
                                    if let Some(l) = m.libraries.iter_mut().find(|l| l.id == id)
                                        && !l.expanded.remove(&path)
                                    {
                                        l.expanded.insert(path.clone());
                                    }
                                });
                                ui.redraw()
                            }
                            1 => {
                                ui.select(&id, None);
                                let url = ui.data.with(|m| {
                                    format!(
                                        "{}{}",
                                        "../".repeat(m.path().matches('/').count()),
                                        path
                                    )
                                });
                                ui.sheet.set(Sheet::Picture(url))
                            }
                            _ => ui.select(&id, Some(&path)),
                        }),
                );
            }
            if l.trash.is_some() {
                let id = l.id.clone();
                list = list.child(action("撤销上次删除", move || ui.restore(id.clone())))
            }
        }
        list
    })
}
fn project_menu(ui: Ui, id: &str) {
    ui.select(id, None);
    drop(popup_menu(vec![
        Item::new("新建笔记").on_select(move || ui.create(false, String::new())),
        Item::new("新建文件夹").on_select(move || ui.create(true, String::new())),
        Item::new("重新读取项目").on_select(move || ui.refresh_current()),
        Item::new("关闭项目").on_select(move || ui.close(false)),
    ]))
}
fn file_menu(ui: Ui, id: String, path: String, folder: bool) {
    let (i, p) = (id.clone(), path.clone());
    let mut items =
        vec![Item::new("重命名或移动…").on_select(move || ui.rename(i.clone(), p.clone(), folder))];
    if folder {
        let dir = format!("{path}/");
        items.push(Item::new("在此新建笔记…").on_select(move || ui.create(false, dir.clone())));
        items.push(
            Item::new("新建子文件夹…").on_select(move || ui.create(true, format!("{path}/"))),
        );
    } else {
        items.push(
            Item::new("移至项目废纸篓…")
                .destructive(true)
                .on_select(move || ui.trash(id.clone(), path.clone())),
        )
    }
    drop(popup_menu(items));
}

fn center(ui: Ui) -> View {
    view()
        .size_full()
        .on_layout(move |e: &Bounds<Points>| ui.center_width.set(e.size.width.0))
        .bg(move || {
            if ui.theme.get() == 3 {
                AdaptiveColor::rgb(0xfbf6e9, 0x282724)
            } else {
                PAPER
            }
        })
        .child(dynamic(move || (!ui.quiet.get()).then(|| toolbar(ui))))
        .child(dynamic(move || {
            ui.tree.get();
            let conflict = ui.data.with(|m| {
                m.doc().and_then(|d| {
                    if d.missing {
                        Some(true)
                    } else {
                        d.conflict.as_ref().map(|_| false)
                    }
                })
            });
            conflict.map(|missing| {
                row()
                    .px(px(12.))
                    .py(px(4.))
                    .bg(WASH)
                    .child(
                        label(
                            if missing {
                                "原文件已移除，草稿待另存"
                            } else {
                                "磁盘内容有变化，已保留草稿"
                            },
                            12.,
                            WARN,
                        )
                        .flex_1(),
                    )
                    .child(action("另存副本", move || ui.save_as()))
                    .when(!missing, |v| {
                        v.child(action("载入磁盘版本", move || ui.reload()))
                    })
            })
        }))
        .child(dynamic(move || {
            if let Some((id, _)) = ui.file.get() {
                editor::document(ui, id)
            } else {
                ui.tree.get();
                welcome(ui)
            }
        }))
        .child(dynamic(move || {
            ui.tree.get();
            ui.file.get()?;
            if ui.mode.get() == Mode::Read {
                ui.data
                    .with(|m| ext(m.path()) == "pdf")
                    .then(|| reader::pdf_bar(ui))
            } else {
                Some(status(ui))
            }
        }))
}

fn toolbar(ui: Ui) -> View {
    ui.tree.get();
    let (path, name, dirty, back, forward) = ui.data.with(|m| {
        let Some(l) = m.library() else {
            return (String::new(), String::new(), false, false, false);
        };
        (
            l.active.clone(),
            l.name.clone(),
            m.doc().is_some_and(|d| d.dirty()),
            l.position > 0,
            l.position + 1 < l.trail.len(),
        )
    });
    let width = ui.center_width.get();
    let read = ui.mode.get() == Mode::Read;
    let md = model::markdown(&path);
    let book = read && ext(&path) != "pdf";
    let sidebar = ui.left.get() && (ui.panel.get() == Panel::None || window().width.0 >= 940.);
    let dock = !sidebar || ui.layout.get() == crate::preferences::Layout::Outline;
    let space = width - if dock { 113. } else { 0. };
    let short = space < 505.;
    let mut bar = row()
        .h(px(57.))
        .flex_none()
        .px(px(if dock { 12. } else { 10. }))
        .gap(px(4.))
        .border_b_1()
        .border_color(EDGE);
    if dock {
        bar = bar.child(brand(ui).mr(px(10.)))
    }
    if !sidebar {
        bar = bar.child(
            tool(
                if sidebar {
                    "PanelLeftClose"
                } else {
                    "PanelLeft"
                },
                if sidebar {
                    "收起侧栏"
                } else {
                    "打开笔记侧栏"
                },
                move || {
                    if !sidebar && window().width.0 < 940. {
                        ui.panel.set(Panel::None)
                    }
                    ui.left.set(!sidebar)
                },
            )
            .test_id("sidebar-toggle")
            .mr(px(4.)),
        )
    }
    if book {
        if md {
            bar = bar.child(
                btn(move || ui.toggle_read())
                    .test_id("write")
                    .label("返回编辑")
                    .gap(px(5.))
                    .px(px(8.))
                    .h(px(30.))
                    .bg(TINT)
                    .child(icon("PencilLine", 15., PURPLE))
                    .when(space > 366., |v| v.child(label("返回编辑", 13., PURPLE))),
            )
        }
        if space > 435. {
            bar = bar.child(
                label(filename(&path), 13., TEXT)
                    .flex_shrink_1()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM),
            )
        }
        bar = bar.child(view().flex_1());
        if space > 580. {
            bar = bar.child(dynamic(move || {
                let p = ui.spread.get();
                label(
                    if p.start == 0 && p.end == p.length {
                        "共 1 页".to_string()
                    } else {
                        format!(
                            "第 {} 页   ·   {:.0}%",
                            p.number.max(1),
                            p.progress() * 100.
                        )
                    },
                    12.,
                    MUTED,
                )
                .mr(px(14.))
            }));
        }
        return bar
            .child(reader::note_tools(ui))
            .child(
                tool("Type", "阅读样式", move || ui.sheet.set(Sheet::Reading))
                    .test_id("reading-style"),
            )
            .child(tool("Sparkles", "阅读问答", move || ui.ask_agent()))
            .child(
                tool("Maximize", "专注阅读", move || {
                    ui.left.set(false);
                    ui.panel.set(Panel::None);
                    ui.selection_rect.set(None);
                    ui.quiet.set(true);
                    ui.book.focus();
                })
                .test_id("reading-quiet"),
            );
    }
    if !name.is_empty() && space > 255. {
        if !short {
            bar = bar.child(
                row()
                    .gap(px(0.))
                    .mr(px(12.))
                    .child(
                        tool("ChevronLeft", "后退", move || ui.history(true))
                            .w(px(26.))
                            .when(!back, |v| v.opacity(0.44)),
                    )
                    .child(
                        tool("ChevronRight", "前进", move || ui.history(false))
                            .w(px(26.))
                            .when(!forward, |v| v.opacity(0.44)),
                    ),
            )
        }
        let mut trail = row().min_w(px(0.)).gap(px(10.)).flex_shrink_1();
        if !path.is_empty() && space > 405. {
            trail = trail
                .child(
                    label(&name, 13., MUTED)
                        .truncate()
                        .max_w(px(160.))
                        .flex_shrink(2.),
                )
                .child(icon("ChevronRight", 13., DIM));
            if !short && !parent(&path).is_empty() {
                trail = trail
                    .child(
                        label(parent(&path).replace('/', "  /  "), 13., MUTED)
                            .truncate()
                            .max_w(px(160.))
                            .flex_shrink(2.),
                    )
                    .child(icon("ChevronRight", 13., DIM));
            }
        }
        trail = trail.child(
            label(
                if path.is_empty() {
                    &name
                } else {
                    filename(&path)
                },
                13.,
                BODY,
            )
            .font_weight(FontWeight::MEDIUM)
            .truncate()
            .flex_shrink_1(),
        );
        if dirty {
            trail = trail.child(view().size(px(6.)).rounded_full().bg(ACCENT))
        }
        bar = bar.child(trail)
    }
    bar = bar.child(view().flex_1());
    if md {
        if !read {
            bar = bar.child(
                btn(move || ui.toggle_read())
                    .test_id("read")
                    .label("试读当前文稿")
                    .gap(px(5.))
                    .px(px(7.))
                    .h(px(30.))
                    .child(icon("BookOpen", 16., ICON))
                    .when(space > 345., |v| v.child(label("试读", 13., ICON))),
            );
            bar = bar.child(
                tool("FileCode2", "Markdown 源码", move || {
                    ui.source.update(|b| *b = !*b)
                })
                .style_when(ui.source, |s| s.bg(WASH)),
            )
        }
    } else if !path.is_empty() {
        let (glyph, tint) = glyph(&path, false);
        bar = bar.child(
            row()
                .child(icon(glyph, 15., tint))
                .child(label(format_name(&path), 12., tint))
                .px(px(6.))
                .h(px(25.))
                .rounded(px(6.))
                .bg(tint.opacity(0.08)),
        )
    }
    bar = bar.child(
        tool("Ellipsis", "更多操作", move || {
            ui.sheet.set(Sheet::More)
        })
        .test_id("more-document")
        .style_when(move || ui.sheet.get() == Sheet::More, |s| s.bg(WASH)),
    );
    if !path.is_empty() && ui.panel.get() != Panel::Chat && space > 238. {
        bar = bar.child(
            btn(move || ui.ask_agent())
                .bg(TINT)
                .ml(px(5.))
                .w(px(77.))
                .h(px(31.5))
                .gap(px(5.))
                .rounded(px(8.))
                .hover(|s| s.bg(WASH))
                .test_id("assistant")
                .child(icon("Sparkles", 16., PURPLE))
                .child(label("Agent", 13., PURPLE).font_weight(FontWeight(550))),
        )
    }
    bar
}

fn words(body: &str) -> usize {
    let (mut count, mut latin) = (0, false);
    let mut source = body;
    while !source.is_empty() {
        if source.starts_with("![")
            && let Some((_, url)) = source.split_once("](")
            && let Some((_, rest)) = url.split_once(')')
        {
            source = rest;
            continue;
        }
        let c = source.chars().next().unwrap();
        if matches!(c,'\u{3400}'..='\u{9fff}'|'\u{f900}'..='\u{faff}'|'\u{20000}'..='\u{323af}')
            || (!latin && c.is_ascii_alphanumeric())
        {
            count += 1
        }
        latin = c.is_ascii_alphanumeric();
        source = &source[c.len_utf8()..];
    }
    count
}
fn status(ui: Ui) -> View {
    let (path, dirty) = ui
        .data
        .with(|m| (m.path().to_owned(), m.doc().is_some_and(|d| d.dirty())));
    let md = model::markdown(&path);
    let width = ui.center_width.get();
    let launch = move |ai: bool| {
        btn(move || ui.sheet.set(Sheet::Commands(ai)))
            .gap(px(6.))
            .px(px(3.))
            .h(px(24.))
            .child(
                view()
                    .size(px(16.))
                    .bg(SOFT)
                    .border_1()
                    .border_color(RULE)
                    .rounded(px(4.))
                    .items_center()
                    .justify_center()
                    .child(
                        text(move || {
                            ui.trigger(if ai {
                                crate::shortcuts::Kind::Ai
                            } else {
                                crate::shortcuts::Kind::Markdown
                            })
                        })
                        .text_size(px(11.))
                        .text_color(MUTED),
                    ),
            )
            .child(label(if ai { "AI" } else { "语法" }, 12., MUTED))
    };
    row()
        .flex_none()
        .h(px(36.))
        .border_t_1()
        .border_color(EDGE)
        .gap(px(if width < 505. {
            7.
        } else if width < 620. {
            10.
        } else {
            17.
        }))
        .pl(px(if width < 620. { 12. } else { 26. }))
        .pr(px(if width < 620. { 10. } else { 20. }))
        .child(
            btn(move || {
                if md {
                    ui.source.update(|b| *b = !*b)
                }
            })
            .h(px(24.))
            .gap(px(6.))
            .px(px(3.))
            .child(icon("Code2", 15., PURPLE))
            .child(
                text(move || {
                    if md {
                        if ui.source.get() {
                            "源码模式".into()
                        } else {
                            "即时渲染".into()
                        }
                    } else {
                        format!("{} 源码", format_name(&path))
                    }
                })
                .text_size(px(12.))
                .text_color(PURPLE),
            ),
        )
        .child(view().h(px(12.)).w(px(1.)).bg(RULE).mx(px(-2.)))
        .child(
            text(move || {
                ui.body.get();
                if md {
                    format!(
                        "{} 字",
                        ui.data.with(|m| m.doc().map_or(0, |d| words(&d.text)))
                    )
                } else {
                    "缩进 2 空格".to_string()
                }
            })
            .text_size(px(11.5))
            .text_color(MUTED),
        )
        .when(width >= 505., |v| {
            v.child(
                text(move || {
                    let (line, col) = ui.cursor.get();
                    format!("第 {line} 行，第 {col} 列")
                })
                .text_size(px(11.5))
                .text_color(MUTED),
            )
        })
        .child(view().flex_1())
        .when(md, |v| v.child(launch(false)))
        .child(launch(true))
        .child(
            btn(move || {
                ui.save();
            })
            .px(px(3.))
            .h(px(24.))
            .test_id("save")
            .child(label(if dirty { "未保存" } else { "已保存" }, 12., MUTED)),
        )
        .when(width >= 620., |v| v.child(label("UTF-8", 11.5, MUTED)))
        .child(
            btn(move || ui.focus_mode())
                .w(px(24.))
                .h(px(25.))
                .child(icon(
                    if ui.focus.get() {
                        "Minimize"
                    } else {
                        "Maximize"
                    },
                    14.,
                    MUTED,
                )),
        )
}
impl Ui {
    pub async fn wenkai(self) -> Result<String, String> {
        if let Some(family) = self.wenkai_family.get() {
            return Ok(family);
        }
        let registered =
            register_font(include_bytes!("../fonts/LXGWWenKai-Regular.woff2").to_vec()).await?;
        let family = format!("LXGW WenKai, {registered}");
        self.wenkai_family.replace(Some(family.clone()));
        Ok(family)
    }

    pub async fn imported_font(self) -> Result<String, String> {
        if let Some(family) = self.imported_family.get() {
            return Ok(family);
        }
        let bytes =
            std::fs::read(crate::app_dir().join("imported.font")).map_err(crate::files::error)?;
        let family = register_font(bytes).await?;
        self.imported_family.replace(Some(family.clone()));
        Ok(family)
    }

    pub fn set_font(self, wenkai: bool) {
        let requested = self.data.with(|m| {
            m.prefs.wenkai = wenkai;
            m.prefs.family.clone()
        });
        self.task(async move {
            let family = if wenkai {
                self.wenkai().await?
            } else {
                match requested.as_str() {
                    "" | "PingFang SC" => "PingFang SC".to_string(),
                    "Songti SC" | "Kaiti SC" => {
                        // Preserve the preference if a system font was removed.
                        let installed = crate::text_host::installed_fonts();
                        if installed(&requested) {
                            requested.clone()
                        } else {
                            "PingFang SC".to_string()
                        }
                    }
                    _ => self.imported_font().await?,
                }
            };
            if self
                .data
                .with(|m| m.prefs.wenkai == wenkai && m.prefs.family == requested)
            {
                self.font.set(family);
                self.persist_later();
            }
            Ok(())
        });
    }

    pub fn zoom(self, delta: f32) {
        let size = (self.size.get_untracked() + delta).clamp(12., 32.);
        self.size.set(size);
        self.data.with(|m| m.prefs.size = size);
        self.persist_later();
    }
}

pub fn right_panel(ui: Ui) -> View {
    view()
        .size_full()
        .border_l_1()
        .border_color(RULE)
        .bg(ASIDE)
        .on_layout(move |e: &Bounds<Points>| ui.chat_width.set(e.size.width.0))
        .child(dynamic(move || {
            let panel = ui.panel.get();
            ui.file.get();
            ui.mode.get();
            match panel {
                Panel::Chat => {
                    ui.prefs_version.get();
                    assistant::panel(ui)
                }
                Panel::Notes => reader::notes(ui),
                _ => view(),
            }
        }))
}
