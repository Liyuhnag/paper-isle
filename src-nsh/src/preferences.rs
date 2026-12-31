use crate::{
    assistant, files,
    shortcuts::{self, Kind, Kind::*},
    ui::*,
    workspace::{Panel, Ui},
};
use nsh_core::{
    element::desktop::{MenuItem, popup_menu},
    prelude::*,
};
use serde_json::{Value, json};

const SECTIONS: [(&str, &str, &str); 12] = [
    ("明暗模式", "SunMoon", "夜间 暗色 深色 light dark"),
    ("排版主题", "Palette", "导入主题 主题样式 theme"),
    ("配色生成器", "Blend", "颜色 调色板 palette color"),
    ("正文字体", "Type", "字体导入 霞鹜文楷 font"),
    ("文字大小", "CaseSensitive", "字号 缩放 size"),
    ("Markdown 简写", "Code2", "命令 快捷键 /"),
    ("AI 提示词", "Sparkles", "助手 @"),
    ("拼音检索", "Languages", "搜索 首字母 pinyin"),
    ("Agent 接入", "Bot", "本机 Codex Claude"),
    ("图片存储", "Images", "上传 对象存储"),
    ("工作区布局", "PanelsTopLeft", "专注写作 大纲视图"),
    ("连接 iPhone", "QrCode", "手机 配对 二维码 试读 Cloudflare"),
];
const THEMES: [&str; 4] = ["紫藤", "墨色", "极简", "书页"];
const FONTS: [(&str, &str); 4] = [
    ("霞鹜文楷", ""),
    ("系统默认", "PingFang SC"),
    ("宋体", "Songti SC"),
    ("楷体", "Kaiti SC"),
];

#[derive(Clone, Copy)]
pub struct Nav {
    pub expanded: Signal<Option<Kind>>,
    pub targets: [ElementRef; SECTIONS.len()],
    scroll: ElementRef,
    article: ElementRef,
    commands: ElementRef,
    owner: Owner,
    query: Signal<String>,
    waiting: Stored<u64>,
    pinned: Stored<Option<f32>>,
    offset: Stored<f32>,
    positions: Stored<[f32; SECTIONS.len()]>,
    palette: Signal<bool>,
}
impl Nav {
    fn new(query: Signal<String>) -> Self {
        Self {
            expanded: signal(None),
            targets: std::array::from_fn(|_| element_ref()),
            scroll: element_ref(),
            article: element_ref(),
            commands: element_ref(),
            owner: Owner::current(),
            query,
            waiting: stored(0),
            pinned: stored(Some(0.)),
            offset: stored(0.),
            positions: stored([0.; SECTIONS.len()]),
            palette: signal(false),
        }
    }
    fn jump(self, ui: Ui, n: usize) {
        self.query.set(String::new());
        ui.preferences.set(n);
        self.palette.set(n == 2);
        if matches!(n, 5 | 6) {
            self.expanded.set(Some(if n == 5 { Markdown } else { Ai }));
        }
        self.measure(ui, Some(n));
    }
    fn measure(self, ui: Ui, jump: Option<usize>) {
        let ticket = self.waiting.with(|w| {
            *w += 1;
            *w
        });
        self.owner.run(move || {
            spawn(async move {
                // The expanded forms change both the anchor and the scroll limit.
                next_frame().await;
                if self.waiting.get() != ticket {
                    return;
                }
                // Issue all queries before awaiting any. Their coordinates must
                // describe the same layout, including the same scroll offset.
                let article = self.article.measure();
                let pane = self.scroll.measure();
                let group = self.commands.measure();
                let targets = self.targets.map(|t| t.measure());
                let (Some(article), Some(pane)) = (article.await, pane.await) else {
                    if self.waiting.get() == ticket {
                        self.waiting.replace(0);
                    }
                    return;
                };
                let mut positions = [0.; SECTIONS.len()];
                for (i, reply) in targets.into_iter().enumerate() {
                    if let Some(b) = reply.await {
                        positions[i] = b.page.y.0 - article.page.y.0;
                    }
                }
                if self.waiting.get() != ticket {
                    return;
                }
                self.positions.replace(positions);
                let Some(n) = jump else {
                    self.waiting.replace(0);
                    return;
                };
                let mut destination = positions[n];
                if (5..=7).contains(&n)
                    && let Some(group) = group.await
                {
                    let y = group.page.y.0 - article.page.y.0;
                    if destination - y + 110. < pane.frame.size.height.0 {
                        destination = y
                    }
                }
                if n < 5 && positions[n] + 100. < pane.frame.size.height.0 {
                    destination = 0.
                }
                if self.waiting.get() != ticket {
                    return;
                }
                self.waiting.replace(0);
                if ui.preferences.get_untracked() != n {
                    return;
                }
                let target = (destination + if (5..=8).contains(&n) { 2. } else { 1. }).clamp(
                    0.,
                    (article.frame.size.height.0 + 109. - pane.frame.size.height.0).max(0.),
                );
                self.pinned.replace(Some(target));
                self.scroll
                    .scroll_to_offset(px(if destination == 0. { 0. } else { target }), false);
            });
        });
    }
    fn track(self, ui: Ui, e: &ScrollEvent) {
        let y = e.offset.y.0;
        let changed = (self.offset.replace(y) - y).abs() > 0.5;
        if !changed || self.waiting.get() != 0 || self.palette.get_untracked() {
            return;
        }
        if self.pinned.get().is_some_and(|p| (y - p).abs() <= 2.) {
            return;
        }
        self.pinned.replace(None);
        let mut active = 0;
        if y > 4. {
            let limit = y + 135f32.min(e.size.height.0 * 0.23) - 37.;
            for (n, position) in self.positions.get().iter().enumerate() {
                if *position > 0. && *position <= limit {
                    active = n
                }
            }
            if y + e.size.height.0 >= e.content_size.height.0 - 1. {
                active = SECTIONS.len() - 1
            }
        }
        ui.preferences.set(active);
    }
}
fn matches_item(ui: Ui, n: usize, group: &str, q: &str) -> bool {
    let (name, _, tags) = SECTIONS[n];
    if shortcuts::matches_text(group, q, true)
        || shortcuts::matches_text(name, q, true)
        || tags
            .split_whitespace()
            .any(|tag| shortcuts::matches_text(tag, q, true))
    {
        return true;
    }
    if !matches!(n, 5 | 6) {
        return false;
    }
    let kind = if n == 5 { Markdown } else { Ai };
    ui.data.with(|m| {
        let cfg = &m.prefs.commands;
        let term = q.strip_prefix(cfg.trigger(kind)).unwrap_or(q);
        cfg.entries(kind)
            .iter()
            .any(|c| c.matches(term, m.prefs.aliases))
    })
}
const GROUPS: [(&str, std::ops::Range<usize>); 3] = [
    ("外观与排版", 0..5),
    ("快捷命令", 5..8),
    ("工作区", 8..SECTIONS.len()),
];
fn directory(ui: Ui, nav: Nav) -> View {
    let query = nav.query;
    view()
        .w(move || px((window().width.0 * 0.21).clamp(220., 326.)))
        .bg(SIDEBAR)
        .border_r_1()
        .border_color(RULE)
        .child(
            row()
                .h(px(57.))
                .pl(px(19.))
                .gap(px(9.))
                .child(icon("Logo", 25., INK))
                .child(label("设置目录", 16., INK).font_weight(FontWeight(660))),
        )
        .child(
            row()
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
                .child(icon("Search", 15., MUTED))
                .child(
                    nsh_base::input()
                        .element_ref(&ui.search)
                        .test_id("settings-search")
                        .h_full()
                        .flex_1()
                        .placeholder("搜索设置")
                        .select_text_on_focus(true)
                        .text_size(px(13.))
                        .text_color(TEXT)
                        .value(query)
                        .on_change(move |s: &str| query.set(s.to_string()))
                        .on_submit(move |_: &str| {
                            let q = shortcuts::normalize(&query.get()).replace(' ', "");
                            for (group, mut indices) in GROUPS {
                                if let Some(n) = indices.find(|&i| matches_item(ui, i, group, &q)) {
                                    nav.jump(ui, n);
                                    break;
                                }
                            }
                        }),
                )
                .child(dynamic(move || {
                    if query.get().is_empty() {
                        label("⌘ K", 12., DIM).into_element()
                    } else {
                        tool("X", "清空搜索", move || {
                            query.set(String::new());
                            ui.search.focus()
                        })
                        .size(px(20.))
                        .into_element()
                    }
                })),
        )
        .child(scroll().flex_1().child(dynamic(move || {
            let q = shortcuts::normalize(&query.get()).replace(' ', "");
            ui.prefs_version.get();
            let mut list = view().pt(px(5.)).px(px(12.));
            let mut found = false;
            for (group, indices) in GROUPS {
                let entries = indices
                    .filter(|&n| matches_item(ui, n, group, &q))
                    .collect::<Vec<_>>();
                if entries.is_empty() {
                    continue;
                }
                found = true;
                let mut section = view().mb(px(24.)).child(
                    label(group, 12., MUTED)
                        .line_height(px(18.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .ml(px(12.))
                        .mb(px(7.)),
                );
                for n in entries {
                    let (caption, pic, _) = SECTIONS[n];
                    let active = move || ui.preferences.get() == n;
                    let kind = if n == 5 { Markdown } else { Ai };
                    section = section.child(
                        btn(move || nav.jump(ui, n))
                            .test_id(&format!("settings-{n}"))
                            .label(caption)
                            .w_full()
                            .h(px(38.))
                            .mb(px(2.))
                            .px(px(12.))
                            .gap(px(10.))
                            .style_when(active, |v| v.bg(WASH))
                            .child(dynamic(move || {
                                icon(pic, 16., if active() { PURPLE } else { ICON })
                            }))
                            .child(dynamic(move || {
                                label(caption, 14., if active() { PURPLE } else { TEXT })
                                    .flex_1()
                                    .font_weight(if active() {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::NORMAL
                                    })
                            }))
                            .when(n == 5 || n == 6, |v| {
                                v.child(
                                    view()
                                        .bg(PAPER)
                                        .border_1()
                                        .border_color(RULE)
                                        .size(px(20.))
                                        .rounded(px(5.))
                                        .justify_center()
                                        .items_center()
                                        .child(dynamic(move || {
                                            label(
                                                ui.trigger(kind),
                                                12.,
                                                if active() { PURPLE } else { MUTED },
                                            )
                                            .font_family("Menlo")
                                        })),
                                )
                            }),
                    );
                }
                list = list.child(section)
            }
            list.when(!found, |s| {
                s.child(hint("没有匹配的设置").text_center().mt(px(20.)))
            })
        })))
}
pub fn section_title(name: &str) -> Text {
    label(name, 21., INK)
        .line_height(px(29.4))
        .font_weight(FontWeight(650))
}
pub fn hint(s: impl Into<String>) -> Text {
    label(s, 13., ICON).line_height(px(21.45))
}
pub fn switch(title: &str, on: bool, run: impl Fn() + 'static) -> View {
    btn(run)
        .label(title.to_owned())
        .test_id(title)
        .w(px(36.))
        .h(px(21.))
        .rounded(px(11.))
        .p(px(3.))
        .flex_none()
        .bg(if on { ACCENT } else { DIM })
        .hover(|v| v.bg(if on { PURPLE } else { MUTED }))
        .when(on, |v| v.justify_end())
        .when(!on, |v| v.justify_start())
        .child(view().size(px(15.)).rounded(px(8.)).bg(white()).shadow_xs())
}
fn line(name: &str) -> View {
    row()
        .gap(px(14.))
        .h(px(59.))
        .border_b_1()
        .border_color(EDGE)
        .child(label(name, 15., BODY).flex_1())
}
pub fn segment(
    label_text: &str,
    pic: Option<&'static str>,
    selected: bool,
    run: impl Fn() + 'static,
) -> View {
    btn(run)
        .h(px(29.))
        .px(px(10.))
        .gap(px(6.))
        .rounded(px(6.))
        .when(selected, |v| v.bg(PAPER).shadow_sm().hover(|s| s.bg(PAPER)))
        .when_some(pic, |v, p| {
            v.child(icon(p, 15., if selected { PURPLE } else { ICON }))
        })
        .child(
            label(label_text, 13., if selected { PURPLE } else { ICON }).font_weight(if selected {
                FontWeight::MEDIUM
            } else {
                FontWeight::NORMAL
            }),
        )
}
pub fn segments() -> View {
    row().gap(px(1.)).p(px(3.)).bg(SOFT).rounded(px(9.))
}
fn picker(name: &str, font: Option<String>, open: impl Fn() + 'static) -> View {
    btn(open)
        .w(px(186.))
        .h(px(35.))
        .bg(SOFT)
        .px(px(13.))
        .rounded(px(8.))
        .child(
            label(name, 14., if font.is_some() { PURPLE } else { INK })
                .truncate()
                .flex_1()
                .when_some(font, |v, f| v.font_family(f).text_size(px(16.))),
        )
        .child(icon("ChevronDown", 15., ICON))
}
fn import_action(open: impl Fn() + 'static) -> View {
    btn(open)
        .gap(px(6.))
        .h(px(30.))
        .child(icon("Upload", 14., PURPLE))
        .child(label("导入", 13., PURPLE))
}
fn apply_theme(ui: Ui, index: usize, custom: Value) {
    ui.data.with(|m| {
        m.prefs.theme = index;
        m.prefs.custom = custom.clone()
    });
    ui.custom.set(custom);
    ui.theme.set(index);
    ui.persist()
}
fn choose_theme(ui: Ui) {
    let mut choices: Vec<_> = THEMES
        .into_iter()
        .enumerate()
        .map(|(i, name)| {
            MenuItem::new(name)
                .checked(ui.theme.get() == i && ui.custom.get().is_null())
                .on_select(move || apply_theme(ui, i, Value::Null))
        })
        .collect();
    choices.push(MenuItem::separator());
    choices.push(MenuItem::new("导出主题…").on_select(move||{
        let mut custom=ui.custom.get();
        if custom.is_null(){
            let (text,heading,accent,paper)=match ui.theme.get(){0=>("#503e68","#6540b8","#7553ca","#ffffff"),3=>("#443c35","#302b26","#916041","#fcfaf5"),_=>("#393b45","#22232b","#735ce5","#ffffff")};
            custom=json!({"version":1,"name":format!("{} 副本",THEMES[ui.theme.get()]),"decoration":(["paper","paper","minimal","book"][ui.theme.get()]),
                "align":if ui.theme.get()<2{"center"}else{"left"},"lineHeight":1.9,"sizes":[2.,1.7,1.41,1.18,1.03,0.94],"weights":[700,700,700,650,550,400],
                "light":{"text":text,"heading":heading,"accent":accent,"paper":paper},"dark":{}});
        }
        ui.export("纸屿主题.json".into(),serde_json::to_vec_pretty(&custom).unwrap())
    }));
    drop(popup_menu(choices))
}
fn import_theme(ui: Ui) {
    ui.task(async move {
        let Some(path) = file_dialog()
            .filter(FileFilter::new("纸屿主题", ["json"]))
            .open_file()
            .await?
        else {
            return Ok(());
        };
        if path.metadata().map_err(files::error)?.len() > 2 * 1024 * 1024 {
            return Err("主题文件过大".into());
        }
        let theme: Value = serde_json::from_slice(&std::fs::read(path).map_err(files::error)?)
            .map_err(|_| "主题格式无效")?;
        if theme["version"] != 1 || theme["name"].as_str().is_none() || !theme["light"].is_object()
        {
            return Err("请选择纸屿 JSON 主题".into());
        }
        let index = match theme["decoration"].as_str() {
            Some("book") => 3,
            Some("minimal") => 2,
            _ => 0,
        };
        apply_theme(ui, index, theme);
        Ok(())
    })
}
fn choose_font(ui: Ui) {
    drop(popup_menu(
        FONTS
            .into_iter()
            .map(|(name, family)| {
                MenuItem::new(name).on_select(move || {
                    ui.data.with(|m| m.prefs.family = family.into());
                    ui.set_font(family.is_empty());
                })
            })
            .collect(),
    ))
}
fn import_font(ui: Ui) {
    ui.task(async move {
        let Some(path) = file_dialog()
            .filter(FileFilter::new("本地字体", ["ttf", "otf", "woff2", "woff"]))
            .open_file()
            .await?
        else {
            return Ok(());
        };
        if path.metadata().map_err(files::error)?.len() > 64 * 1024 * 1024 {
            return Err("字体文件过大".into());
        }
        let bytes = std::fs::read(path).map_err(files::error)?;
        let name = register_font(bytes.clone()).await?;
        std::fs::create_dir_all(crate::app_dir()).map_err(files::error)?;
        files::atomic_write(&crate::app_dir().join("imported.font"), &bytes, true)?;
        ui.data.with(|m| {
            m.prefs.wenkai = false;
            m.prefs.family = name.clone()
        });
        ui.font.set(name);
        ui.persist();
        Ok(())
    })
}
fn appearance(ui: Ui, nav: Nav) -> View {
    let current = ui.font.get();
    let name = if ui.data.with(|m| m.prefs.wenkai) {
        "霞鹜文楷"
    } else {
        FONTS
            .iter()
            .find(|f| f.1 == current)
            .map_or(current.as_str(), |f| f.0)
    };
    let custom = ui.custom.get();
    let selected = custom["name"].as_str().unwrap_or(THEMES[ui.theme.get()]);
    let scale = ui.size.get() / 17.;
    view()
        .child(
            label("外观", 21., INK)
                .line_height(px(29.4))
                .font_weight(FontWeight(650))
                .mb(px(7.)),
        )
        .child(
            line("明暗模式").element_ref(&nav.targets[0]).child(
                segments()
                    .child(segment("浅色", Some("Sun"), !ui.night.get(), move || {
                        ui.change_dark(false)
                    }))
                    .child(segment("深色", Some("Moon"), ui.night.get(), move || {
                        ui.change_dark(true)
                    })),
            ),
        )
        .child(
            line("排版主题")
                .element_ref(&nav.targets[1])
                .child(import_action(move || import_theme(ui)))
                .child(picker(selected, None, move || choose_theme(ui))),
        )
        .child(
            line("配色生成器").element_ref(&nav.targets[2]).child(
                btn(move || nav.jump(ui, 2))
                    .h(px(32.))
                    .gap(px(12.))
                    .child(row().gap(px(-4.)).children(
                        [0x9d6cb0, 0xf6a3b1, 0xffcc73, 0x68babc].map(|hex| {
                            view()
                                .size(px(18.))
                                .bg(rgb(hex))
                                .border_1()
                                .border_color(PAPER)
                                .rounded(px(9.))
                        }),
                    ))
                    .child(icon("ArrowRight", 15., ICON)),
            ),
        )
        .child(
            line("正文字体")
                .element_ref(&nav.targets[3])
                .child(import_action(move || import_font(ui)))
                .child(picker(name, Some(current.clone()), move || choose_font(ui))),
        )
        .child(
            line("文字大小")
                .element_ref(&nav.targets[4])
                .border_b(px(0.))
                .child(segments().children([90u32, 100, 110, 120].map(|n| {
                    segment(
                        &format!("{n}%"),
                        None,
                        (scale * 100. - n as f32).abs() < 0.1,
                        move || ui.zoom(17. * n as f32 / 100. - ui.size.get()),
                    )
                    .w(px(53.))
                }))),
        )
        .child(crate::prose::specimen(ui))
}
fn palette(ui: Ui) -> View {
    let mut form = view()
        .gap(px(14.))
        .child(label("配色生成器", 21., INK).font_weight(FontWeight::SEMIBOLD));
    let a = signal("#7553ca".to_owned());
    let b = signal("#503e68".to_owned());
    let c = signal("#ffffff".to_owned());
    for (name, value) in [("主色", a), ("正文颜色", b), ("纸张颜色", c)] {
        form = form.child(
            line(name)
                .child(
                    view()
                        .size(px(26.))
                        .rounded(px(13.))
                        .border_1()
                        .border_color(RULE)
                        .bg(move || Hsla::parse_hex(&value.get()).unwrap_or_else(|_| white())),
                )
                .child(
                    field("#RRGGBB")
                        .value(value)
                        .on_change(move |s: &str| value.set(s.into()))
                        .w(px(125.)),
                ),
        )
    }
    form.child(primary("应用配色", move || {
        let colors = [a.get(), b.get(), c.get()];
        if colors
            .iter()
            .any(|s| s.len() != 7 || !s.starts_with('#') || Hsla::parse_hex(s).is_err())
        {
            ui.message("请输入六位十六进制色值");
            return;
        }
        let colors = json!({"accent":a.get(),"heading":a.get(),"text":b.get(),"paper":c.get()});
        let mut theme =
            json!({"name":"项目配色","version":1,"decoration":"paper","light":{},"dark":{}});
        theme[if ui.night.get() { "dark" } else { "light" }] = colors;
        apply_theme(ui, 0, theme)
    }))
    .child(crate::prose::specimen(ui))
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Layout {
    #[default]
    Desk,
    Focus,
    Outline,
}
impl Layout {
    const ALL: [Self; 3] = [Self::Desk, Self::Focus, Self::Outline];
    fn caption(self) -> &'static str {
        match self {
            Self::Desk => "三栏工作台",
            Self::Focus => "专注写作",
            Self::Outline => "大纲视图",
        }
    }
    fn letter(self) -> &'static str {
        match self {
            Self::Desk => "A",
            Self::Focus => "B",
            Self::Outline => "C",
        }
    }
    fn detail(self) -> &'static str {
        match self {
            Self::Desk => "同时查看项目、正文和 Agent",
            Self::Focus => "收起两侧面板，居中显示正文",
            Self::Outline => "在正文右侧查看文档大纲",
        }
    }
    fn diagram(self, selected: bool) -> View {
        let tint = if selected { PURPLE } else { MUTED };
        let side = || {
            view()
                .h_full()
                .w(px(6.))
                .bg(tint.opacity(0.52))
                .rounded(px(2.))
        };
        row()
            .w(px(35.))
            .h(px(24.))
            .p(px(2.))
            .gap(px(2.))
            .border_1()
            .border_color(tint.opacity(0.5))
            .rounded(px(5.))
            .when(self == Self::Desk, |v| v.child(side()))
            .child(
                view()
                    .h_full()
                    .flex_1()
                    .bg(tint.opacity(0.14))
                    .rounded(px(2.)),
            )
            .when(self != Self::Focus, |v| v.child(side()))
    }
}
impl Ui {
    pub fn open_preferences(self, n: usize) {
        if matches!(self.sheet.get_untracked(), Sheet::Suggest(..)) {
            self.prose.command("cancel", Value::Null)
        }
        self.sheet.set(Sheet::None);
        self.preferences.set(n);
        self.pending_layout.set(self.layout.get_untracked());
        self.settings.set(true);
    }
    pub fn leave_preferences(self) {
        self.settings.set(false);
        self.sheet.set(Sheet::None);
        let next = self.pending_layout.get_untracked();
        if next != self.layout.get_untracked() {
            self.apply_layout(next)
        } else if let Some(api) = self.edit() {
            api.focus()
        }
    }
    pub fn apply_layout(self, next: Layout) {
        self.layout.set(next);
        self.focus.set(next == Layout::Focus);
        self.left.set(next != Layout::Focus);
        self.outline.set(next == Layout::Outline);
        self.panel.set(
            if next == Layout::Desk
                && window().width.0 >= 940.
                && self.file.get_untracked().is_some()
            {
                Panel::Chat
            } else {
                Panel::None
            },
        );
    }
    fn cycle(self, step: usize) {
        let index = Layout::ALL
            .iter()
            .position(|v| *v == self.layout.get_untracked())
            .unwrap();
        self.apply_layout(Layout::ALL[(index + step) % 3]);
    }
    pub fn compare_layouts(self) {
        if self.settings.get_untracked() {
            self.leave_preferences()
        }
        self.compare.set(true);
    }
}
pub fn compare_bar(ui: Ui) -> Option<View> {
    if !ui.compare.get() || ui.settings.get() {
        return None;
    }
    let layout = ui.layout.get();
    let bright = AdaptiveColor::rgb(0xffffff, 0xffffff);
    let button = |pic, caption, run: fn(Ui)| {
        btn(move || run(ui))
            .label(caption)
            .test_id(caption)
            .size(px(30.))
            .rounded(px(15.))
            .hover(|v| v.bg(bright.opacity(0.17)))
            .child(icon(pic, 16., bright))
    };
    Some(
        view()
            .absolute()
            .bottom(px(50.))
            .left(px(0.))
            .w_full()
            .items_center()
            .pointer_events(PointerEvents::BoxNone)
            .child(
                row()
                    .gap(px(8.))
                    .py(px(5.))
                    .px(px(7.))
                    .rounded(px(22.))
                    .bg(rgb(0x222230))
                    .shadow_md()
                    .child(button("ArrowLeft", "上个布局", |u| u.cycle(2)))
                    .child(label(
                        format!("{} · {}", layout.letter(), layout.caption()),
                        13.,
                        bright,
                    ))
                    .child(button("ArrowRight", "下个布局", |u| u.cycle(1)))
                    .child(button("X", "关闭对比栏", |u| u.compare.set(false))),
            ),
    )
}
fn layout_settings(ui: Ui) -> View {
    view()
        .child(
            row()
                .h(px(30.))
                .mb(px(7.))
                .child(section_title("工作区布局").flex_1())
                .child(
                    btn(move || ui.compare_layouts())
                        .test_id("layout-compare")
                        .gap(px(5.))
                        .h(px(30.))
                        .child(label("对比布局", 13., PURPLE))
                        .child(icon("ArrowRight", 14., PURPLE)),
                ),
        )
        .children(Layout::ALL.into_iter().enumerate().map(|(n, layout)| {
            let active = ui.pending_layout.get() == layout;
            btn(move || ui.pending_layout.set(layout))
                .test_id(&format!("layout-{}", layout.letter()))
                .h(px(61.))
                .w_full()
                .gap(px(14.))
                .justify_start()
                .rounded_none()
                .when(n > 0, |v| v.border_t_1().border_color(EDGE))
                .hover(|v| v.bg(TINT))
                .pr(px(3.))
                .child(layout.diagram(active))
                .child(
                    label(layout.caption(), 15., if active { PURPLE } else { BODY })
                        .w(px(77.))
                        .font_weight(FontWeight::MEDIUM),
                )
                .child(label(layout.detail(), 13., MUTED).flex_1())
                .when(active, |v| v.child(icon("Check", 18., PURPLE)))
        }))
        .child(
            label("主题和字体保存在本机。返回文稿时应用布局。", 12., MUTED)
                .line_height(px(21.6))
                .mt(px(34.)),
        )
}
fn reset(ui: Ui) {
    ui.change_dark(false);
    apply_theme(ui, 0, Value::Null);
    ui.zoom(17. - ui.size.get());
    ui.set_font(true);
    ui.edit_shortcuts(|c| c.reset());
    ui.data.with(|m| m.prefs.aliases = true);
    ui.pending_layout.set(Layout::Desk);
    ui.reset_agents();
    ui.prefs_version.update(|v| *v += 1);
    ui.persist()
}

fn article(ui: Ui, nav: Nav) -> View {
    view()
        .element_ref(&nav.article)
        .w_full()
        .max_w(px(776.))
        .on_layout(move |_: &Bounds<Points>| {
            // Expanding a group or changing storage alters every anchor below it.
            if nav.waiting.get() == 0 && !nav.palette.get_untracked() {
                nav.measure(ui, None)
            }
        })
        .child(
            label("设置", 32., INK)
                .line_height(px(44.8))
                .font_weight(FontWeight(650))
                .mb(px(31.)),
        )
        .child(dynamic(move || appearance(ui, nav)))
        .child(
            view()
                .mt(px(31.))
                .border_t_1()
                .border_color(EDGE)
                .pt(px(30.))
                .child(crate::command_settings::section(ui, nav).element_ref(&nav.commands)),
        )
        .child(
            view()
                .mt(px(31.))
                .element_ref(&nav.targets[8])
                .child(assistant::settings(ui)),
        )
        .child(
            view()
                .mt(px(31.))
                .element_ref(&nav.targets[9])
                .child(crate::image_settings::section(ui)),
        )
        .child(
            view()
                .mt(px(31.))
                .element_ref(&nav.targets[10])
                .child(dynamic(move || layout_settings(ui))),
        )
        .child(
            view()
                .mt(px(31.))
                .element_ref(&nav.targets[11])
                .child(crate::phone::section(ui)),
        )
}
pub fn page(ui: Ui) -> View {
    let nav = Nav::new(ui.query);
    nav.jump(ui, ui.preferences.get_untracked());
    let back = move || {
        if nav.palette.get_untracked() {
            nav.jump(ui, 0)
        } else {
            ui.leave_preferences()
        }
    };
    view()
        .size_full()
        .flex_row()
        .bg(PAPER)
        .child(directory(ui, nav))
        .child(
            view()
                .flex_1()
                .min_w(px(0.))
                .child(
                    row()
                        .px(px(17.))
                        .h(px(57.))
                        .border_b_1()
                        .border_color(EDGE)
                        .child(
                            btn(back)
                                .test_id("settings-back")
                                .h(px(32.))
                                .px(px(8.))
                                .gap(px(7.))
                                .child(icon("ArrowLeft", 14., ICON))
                                .child(
                                    text(move || {
                                        if nav.palette.get() {
                                            "返回设置"
                                        } else {
                                            "返回文稿"
                                        }
                                    })
                                    .text_size(px(13.))
                                    .text_color(ICON),
                                ),
                        )
                        .child(view().flex_1())
                        .child(
                            btn(move || reset(ui))
                                .test_id("settings-reset")
                                .px(px(8.))
                                .h(px(32.))
                                .gap(px(7.))
                                .style_when(
                                    move || {
                                        ui.prefs_version.get();
                                        ui.agent_version.get();
                                        !ui.night.get()
                                            && ui.theme.get() == 0
                                            && ui.size.get() == 17.
                                            && ui.custom.get().is_null()
                                            && ui.pending_layout.get() == Layout::Desk
                                            && ui.data.with(|m| {
                                                m.prefs.wenkai
                                                    && m.prefs.aliases
                                                    && m.prefs.commands.is_default()
                                                    && m.prefs.agents_default()
                                            })
                                    },
                                    |v| v.opacity(0.44),
                                )
                                .child(icon("RotateCcw", 14., ICON))
                                .child(label("恢复默认", 13., ICON)),
                        ),
                )
                .child(
                    scroll()
                        .flex_1()
                        .element_ref(&nav.scroll)
                        .on_scroll(move |e: &ScrollEvent| nav.track(ui, e))
                        .child(
                            view()
                                .w_full()
                                .items_center()
                                .px(move || px((window().width.0 * 0.041).clamp(32., 86.)))
                                .pt(px(37.))
                                .pb(px(72.))
                                .child(
                                    view()
                                        .w_full()
                                        .items_center()
                                        .style_when(nav.palette, |v| v.hidden())
                                        .child(article(ui, nav)),
                                )
                                .child(dynamic(move || {
                                    nav.palette
                                        .get()
                                        .then(|| palette(ui).w_full().max_w(px(776.)))
                                })),
                        ),
                ),
        )
}
