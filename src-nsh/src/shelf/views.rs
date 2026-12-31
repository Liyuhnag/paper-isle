use super::{Entry, Format, Input, Shelves, Tab, art, catalog};
use crate::{
    book, pdf, reader, shortcuts,
    ui::*,
    workspace::{Panel, Ui},
};
use nsh_core::{
    element::{
        FileDragEvent, FileDropEvent,
        desktop::{MenuItem, popup_menu},
    },
    prelude::*,
};

const WHITE: AdaptiveColor = AdaptiveColor::rgb(0xffffff, 0xffffff);

fn command(title: &str, symbol: &'static str, primary: bool, run: impl Fn() + 'static) -> View {
    let color = if primary { WHITE } else { BODY };
    btn(run)
        .label(title.to_owned())
        .h(px(35.))
        .px(px(14.))
        .gap(px(7.))
        .rounded(px(9.))
        .flex_none()
        .when(primary, |v| {
            v.bg(rgb(0x6551d7)).hover(|v| v.bg(rgb(0x735ce5)))
        })
        .when(!primary, |v| v.bg(PAPER).border_1().border_color(RULE))
        .child(icon(symbol, 16., color))
        .child(label(title, 13., color).font_weight(FontWeight::MEDIUM))
}
const SUBTITLE: AdaptiveColor = AdaptiveColor::rgb(0x646c79, 0xc1c5d0);
const ADD_TILE: AdaptiveColor = AdaptiveColor::rgb(0xedeef0, 0x303138);

// Keep the header, first cover and last column on the same margins.
fn content_width(window_width: f32) -> f32 {
    (window_width * 0.784)
        .clamp(784., 1120.)
        .min(window_width - 76.)
}
pub fn menu_origin() -> (f32, f32) {
    let w = window().width.0;
    let content = content_width(w);
    ((w - content) / 2., nav_height(content) - 5.)
}
fn nav_height(content: f32) -> f32 {
    (content * 0.065).clamp(51., 68.)
}

fn nav(ui: Ui) -> View {
    let s = ui.shelves;
    let tab = move |which: Tab, caption: &'static str, id| {
        btn(move || s.show(which))
            .test_id(id)
            .label(caption)
            .h(px(32.))
            .px(px(7.))
            .hover(|v| v.bg(PAPER))
            .child(dynamic(move || {
                let active = s.tab.get() == which;
                label(caption, 14., if active { INK } else { SUBTITLE }).font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
            }))
    };
    let focus = signal(false);
    let width = move || content_width(window().width.0);
    let search = row()
        .w(percentage(0.423))
        .h(move || px((width() * 0.032).clamp(29., 35.)))
        .px(px(13.))
        .gap(px(7.))
        .rounded(px(20.))
        .bg(AdaptiveColor::rgb(0xf6f7f8, 0x303139))
        .style_when(focus, |v| v.ring(px(1.)).ring_color(ACCENT.opacity(0.52)))
        .child(icon("Search", 15., DIM))
        .child(
            nsh_base::input()
                .element_ref(&s.search)
                .test_id("book-search")
                .label("搜索书名或作者")
                .placeholder("搜索")
                .h_full()
                .flex_1()
                .value(s.query)
                .text_size(px(13.))
                .text_color(INK)
                .placeholder_color(|| color(DIM))
                .select_text_on_focus(true)
                .on_focus(move || focus.set(true))
                .on_blur(move || focus.set(false))
                .on_change(move |q: &str| {
                    s.query.set(q.into());
                    s.jump_top()
                })
                .on_submit(move |_: &str| {
                    if let Some(entry) = matches(s).into_iter().next() {
                        s.search.blur();
                        activate(s, entry);
                    }
                }),
        )
        .child(dynamic(move || {
            (!s.query.get().is_empty()).then(|| {
                tool("X", "清空搜索", move || {
                    s.query.set(String::new());
                    s.search.focus()
                })
                .size(px(18.))
            })
        }));
    row()
        .h(move || px(nav_height(width())))
        .flex_none()
        .border_b_1()
        .border_color(EDGE)
        .justify_center()
        .bg(PAPER)
        .child(
            row()
                .w(move || px(width()))
                .justify_between()
                .gap(px(0.))
                .child(brand(ui))
                .child(search)
                .child(
                    row()
                        .gap(px(9.))
                        .child(tab(Tab::Shelf, "我的书架", "shelf-tab"))
                        .child(view().w(px(1.)).h(px(14.)).bg(DIM.opacity(0.65)))
                        .child(tab(Tab::Discover, "书城", "store-tab")),
                ),
        )
}

fn matches(s: Shelves) -> Vec<Entry> {
    s.revision.get();
    let q = shortcuts::normalize(&s.query.get()).replace(' ', "");
    let find = |entry: &&Entry| {
        q.is_empty()
            || [&entry.title, &entry.author]
                .into_iter()
                .any(|v| shortcuts::matches_text(v, &q, true))
    };
    match s.tab.get() {
        Tab::Shelf => s
            .reader()
            .data
            .with(|m| m.prefs.books.iter().filter(find).cloned().collect()),
        Tab::Discover => catalog::WORKS
            .iter()
            .map(|w| &w.entry)
            .filter(find)
            .cloned()
            .collect(),
    }
}
fn activate(s: Shelves, entry: Entry) {
    match s.tab.get_untracked() {
        Tab::Shelf => s.open(entry),
        Tab::Discover => s.detail.set(Some(entry)),
    }
}
fn menu(s: Shelves, book: Entry) {
    let mut items = Vec::new();
    let open = book.clone();
    items.push(MenuItem::new("打开阅读").on_select(move || s.open(open.clone())));
    let details = book.clone();
    items.push(MenuItem::new("书籍详情").on_select(move || s.detail.set(Some(details.clone()))));
    if s.contains(&book.id) {
        items.push(MenuItem::new("移出书架…").on_select(move || s.remove(book.clone())));
    } else {
        items.push(MenuItem::new("加入书架").on_select(move || s.collect(book.clone())));
    }
    drop(popup_menu(items))
}
fn card(s: Shelves, book: &Entry, width: f32) -> View {
    let entry = book.clone();
    let context = book.clone();
    let hover = signal(false);
    let size = (width * 0.116).clamp(11., 14.5);
    btn(move || activate(s, entry.clone()))
        .test_id(&format!("book-card-{}", book.title))
        .label(book.title.clone())
        .flex_col()
        .items_start()
        .justify_start()
        .rounded_none()
        .w(px(width))
        .hover(|v| v.bg(PAPER))
        .on_mouse_enter(move |_: &MouseEvent| hover.set(true))
        .on_mouse_leave(move |_: &MouseEvent| hover.set(false))
        .on_context_menu(move |_: &ContextMenuEvent| menu(s, context.clone()))
        .child(art::cover(book, width))
        .child(
            label(&book.title, size, SUBTITLE)
                .text_color(move || if hover.get() { INK } else { SUBTITLE })
                .line_height(px(size * 1.24))
                .w_full()
                .mt(px(width * 0.11))
                .number_of_lines(2),
        )
}

// The import target occupies the next ordinary book slot, including when
// adding a book starts a new row or the shelf is empty.
fn import_tile(s: Shelves, width: f32) -> View {
    let length = width * 0.26;
    let stroke = AdaptiveColor::rgb(0xb0b4b9, 0x858995);
    btn(move || s.import_dialog())
        .test_id("shelf-add")
        .label("导入书籍")
        .tooltip(
            label("导入书籍  ⌘O", 12., PAPER)
                .bg(INK)
                .px(px(8.))
                .py(px(4.))
                .rounded(px(5.)),
        )
        .rounded_none()
        .w(px(width))
        .h(px(art::cover_height(width)))
        .bg(ADD_TILE)
        .hover(|v| v.bg(AdaptiveColor::rgb(0xe4e6ea, 0x3c3e48)))
        .child(view().w(px(length)).h(px(1.6)).bg(stroke))
        .child(view().absolute().h(px(length)).w(px(1.6)).bg(stroke))
}
fn grid(s: Shelves) -> View {
    let shop = s.tab.get() == Tab::Discover;
    let searching = !s.query.get().trim().is_empty();
    let total = content_width(window().width.0);
    let columns = ((total + 26.) / 115.).floor().clamp(4., 7.) as usize;
    let width = (total / (columns as f32 + (columns - 1) as f32 * 0.29)).floor();
    let gap = (total - width * columns as f32) / (columns - 1) as f32;
    let books = matches(s);
    let slots = books.len() + usize::from(!shop && !searching);
    let mut content = view().w(px(total)).pt(px(total * 0.048)).pb(px(48.)).child(
        row()
            .mb(px(total * 0.035))
            .justify_between()
            .child(
                label(
                    if shop { "书城" } else { "我的书架" },
                    (total * 0.018).clamp(16., 20.),
                    INK,
                )
                .font_family("Songti SC")
                .font_weight(FontWeight::BOLD),
            )
            .child(
                btn(move || s.import_dialog())
                    .test_id("import-books")
                    .label("导入书籍")
                    .h(px((total * 0.032).clamp(25., 35.)))
                    .rounded(px(20.))
                    .px(px(19.))
                    .bg(ADD_TILE)
                    .hover(|v| v.bg(RULE))
                    .child(
                        text(move || {
                            if s.importing.get() {
                                "导入中…"
                            } else {
                                "导入书籍"
                            }
                        })
                        .font_family("PingFang SC")
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(BODY),
                    ),
            ),
    );
    if slots == 0 {
        return content.child(
            label("没有找到匹配的书籍", 14., MUTED)
                .text_center()
                .mt(px(40.)),
        );
    }
    for first in (0..slots).step_by(columns) {
        let indices = first..(first + columns).min(slots);
        content = content.child(
            row()
                .w_full()
                .items_start()
                .gap(px(gap))
                .min_h(px(art::cover_height(width) + width * 0.74))
                .children(indices.map(|i| match books.get(i) {
                    Some(book) => card(s, book, width),
                    None => import_tile(s, width),
                })),
        );
    }
    content
}
fn details(s: Shelves, b: Entry) -> View {
    let work = catalog::find(&b.id);
    let saved = s.contains(&b.id);
    let read = b.clone();
    let add = b.clone();
    let del = b.clone();
    let info = work.map_or(b.format.label(), |w| w.genre);
    let description = work.map_or(
        "这本书保存在本机，可离线阅读、划线并记录想法。",
        |w| w.intro,
    );
    let title = if s
        .reader()
        .data
        .with(|m| m.prefs.reading.contains_key(&b.key()))
    {
        "继续阅读"
    } else {
        "开始阅读"
    };
    view()
        .absolute()
        .size_full()
        .bg(AdaptiveColor::rgb(0x242435, 0x080811).opacity(0.25))
        .items_center()
        .justify_center()
        .child(
            view()
                .absolute()
                .size_full()
                .on_press(move || s.detail.set(None)),
        )
        .child(
            view()
                .w(px(622.))
                .bg(PAPER)
                .rounded(px(17.))
                .shadow_xl()
                .p(px(32.))
                .gap(px(20.))
                .child(
                    row()
                        .gap(px(30.))
                        .items_start()
                        .child(art::cover(&b, 161.))
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.))
                                .gap(px(12.))
                                .pt(px(4.))
                                .child(label(info, 12., PURPLE))
                                .child(
                                    label(&b.title, 26., INK)
                                        .font_weight(FontWeight(650))
                                        .number_of_lines(2),
                                )
                                .when(!b.author.is_empty(), |v| {
                                    v.child(label(b.author, 14., MUTED))
                                })
                                .child(label(description, 14., BODY).line_height(px(23.)))
                                .child(view().flex_1())
                                .child(
                                    row()
                                        .gap(px(10.))
                                        .mt(px(7.))
                                        .child(
                                            command(title, "BookOpen", true, move || {
                                                s.open(read.clone())
                                            })
                                            .test_id("detail-read"),
                                        )
                                        .child(
                                            if saved {
                                                command("移出书架", "Minus", false, move || {
                                                    s.remove(del.clone())
                                                })
                                            } else {
                                                command("加入书架", "Plus", false, move || {
                                                    s.collect(add.clone())
                                                })
                                            }
                                            .test_id("detail-add"),
                                        ),
                                ),
                        ),
                )
                .child(
                    tool("X", "关闭", move || s.detail.set(None))
                        .test_id("close-detail")
                        .absolute()
                        .right(px(12.))
                        .top(px(12.)),
                ),
        )
}
fn browse(ui: Ui) -> View {
    let s = ui.shelves;
    let drag = signal(false);
    view()
        .size_full()
        .bg(PAPER)
        .on_file_drag_enter(move |_: &FileDragEvent| drag.set(true))
        .on_file_drag_leave(move || drag.set(false))
        .on_file_drop(move |e: &FileDropEvent| {
            drag.set(false);
            let mut inputs = e
                .uris
                .iter()
                .filter_map(|url| {
                    reqwest::Url::parse(url)
                        .ok()?
                        .to_file_path()
                        .ok()
                        .map(Input::Path)
                })
                .collect::<Vec<_>>();
            inputs.extend(
                e.files
                    .iter()
                    .map(|f| Input::Memory(f.name.clone(), f.data.to_vec())),
            );
            if inputs.is_empty() {
                ui.message("请拖入本机文件")
            } else {
                s.import(inputs)
            }
        })
        .child(nav(ui))
        .child(dynamic(move || {
            let msg = s.report.get();
            (!msg.is_empty()).then(|| {
                row()
                    .bg(TINT)
                    .px(px(22.))
                    .py(px(9.))
                    .child(icon("CircleAlert", 16., WARN))
                    .child(label(msg, 13., BODY).flex_1().number_of_lines(3))
                    .child(tool("X", "关闭通知", move || {
                        s.report.set(String::new())
                    }))
            })
        }))
        .child(
            scroll().element_ref(&s.scroll).flex_1().child(
                view()
                    .items_center()
                    .w_full()
                    .child(dynamic(move || grid(s))),
            ),
        )
        .child(dynamic(move || {
            s.detail.get().map(|entry| details(s, entry))
        }))
        .child(dynamic(move || {
            drag.get().then(|| {
                view()
                    .absolute()
                    .size_full()
                    .p(px(15.))
                    .pointer_events(PointerEvents::None)
                    .child(
                        view()
                            .flex_1()
                            .rounded(px(16.))
                            .border_2()
                            .border_color(PURPLE)
                            .bg(PAPER.opacity(0.94))
                            .items_center()
                            .justify_center()
                            .gap(px(14.))
                            .child(icon("Import", 36., PURPLE))
                            .child(label("松开以导入书架", 18., PURPLE)),
                    )
            })
        }))
}

pub fn surface(ui: Ui) -> View {
    let s = ui.shelves;
    view()
        .size_full()
        .bg(PAPER)
        .child(browse(ui).style_when(move || s.current.get().is_some(), |v| v.hidden()))
        .child(dynamic(move || {
            s.current.get().map(|entry| opened(ui, entry))
        }))
        .child(dynamic(move || {
            s.opening.get().then(|| {
                view()
                    .absolute()
                    .size_full()
                    .items_center()
                    .justify_center()
                    .bg(PAPER.opacity(0.6))
                    .child(label("正在打开…", 15., MUTED))
            })
        }))
}

fn opened(root: Ui, entry: Entry) -> View {
    let s = root.shelves;
    let ui = s.reader();
    let pdf_file = entry.format == Format::Pdf;
    let text_file = entry.format == Format::Text;
    let add = entry.clone();
    let heading = entry.title.clone();
    let controls = move || {
        let width = ui.center_width.get();
        let mut bar = row()
            .px(px(14.))
            .h(px(57.))
            .border_b_1()
            .border_color(EDGE)
            .gap(px(7.))
            .child(brand(root))
            .child(
                btn(move || s.back())
                    .test_id("book-back")
                    .label("返回书目")
                    .gap(px(2.))
                    .h(px(31.))
                    .px(px(6.))
                    .child(icon("ChevronLeft", 15., ICON))
                    .when(width > 520., |v| {
                        v.child(label(
                            if s.tab.get() == Tab::Shelf {
                                "书架"
                            } else {
                                "书城"
                            },
                            13.,
                            TEXT,
                        ))
                    }),
            )
            .when(!pdf_file && !text_file, |v| {
                v.child(
                    tool("List", "目录", move || ui.left.update(|l| *l = !*l)).test_id("book-toc"),
                )
            })
            .child(view().w(px(1.)).h(px(16.)).bg(EDGE))
            .child(
                label(&heading, 13., BODY)
                    .font_weight(FontWeight::MEDIUM)
                    .truncate()
                    .min_w(px(0.))
                    .flex_1(),
            );
        if !s.contains(&add.id) {
            let add = add.clone();
            bar = bar.child(
                btn(move || s.collect(add.clone()))
                    .test_id("reader-add")
                    .label("加入书架")
                    .gap(px(5.))
                    .h(px(30.))
                    .px(px(7.))
                    .bg(TINT)
                    .child(icon("BookPlus", 15., PURPLE))
                    .when(width > 630., |v| v.child(label("加入书架", 13., PURPLE))),
            )
        }
        if !pdf_file {
            bar = bar
                .when(width > 780., |v| {
                    v.child(dynamic(move || {
                        label(
                            format!("{:.0}%", ui.spread.with(|p| p.progress()) * 100.),
                            12.,
                            MUTED,
                        )
                        .mx(px(8.))
                    }))
                })
                .child(reader::note_tools(ui))
                .child(
                    tool("Type", "阅读样式", move || ui.sheet.set(Sheet::Reading))
                        .test_id("shelf-style"),
                )
        }
        bar.child(tool("Sparkles", "阅读问答", move || ui.ask_agent()).test_id("book-agent"))
            .when(!pdf_file, |v| {
                v.child(
                    tool("Maximize", "专注阅读", move || {
                        ui.left.set(false);
                        ui.panel.set(Panel::None);
                        ui.quiet.set(true);
                        ui.book.focus();
                    })
                    .test_id("shelf-quiet"),
                )
            })
    };
    let page = if pdf_file {
        pdf::view_pdf(ui, ui.file.get_untracked().unwrap().0)
    } else {
        book::pages(ui, text_file)
    };
    row()
        .size_full()
        .items_stretch()
        .gap(px(0.))
        .child(
            view()
                .flex_1()
                .min_w(px(0.))
                .on_layout(move |e: &Bounds<Points>| ui.center_width.set(e.size.width.0))
                .child(dynamic(move || (!ui.quiet.get()).then(&controls)))
                .child(page)
                .when(pdf_file, |v| v.child(reader::pdf_bar(ui)))
                .child(dynamic(move || ui.left.get().then(|| toc(ui)))),
        )
        .child(dynamic(move || {
            (ui.panel.get() != Panel::None).then(|| {
                crate::ui::right_panel(ui)
                    .w(move || px((window().width.0 * 0.28).clamp(300., 430.)))
            })
        }))
}
fn toc(ui: Ui) -> View {
    let headings = ui.with_text(|text| {
        text.lines()
            .enumerate()
            .filter_map(|(n, line)| {
                let s = line.trim_start();
                let depth = s.bytes().take_while(|b| *b == b'#').count();
                (depth > 0 && depth <= 6 && s[depth..].starts_with(' '))
                    .then(|| (n, depth, s[depth..].trim().to_string()))
            })
            .collect::<Vec<_>>()
    });
    view()
        .absolute()
        .top(px(57.))
        .left(px(0.))
        .right(px(0.))
        .bottom(px(0.))
        .child(
            view()
                .absolute()
                .size_full()
                .on_press(move || ui.left.set(false)),
        )
        .child(
            view()
                .w(px(273.))
                .h_full()
                .bg(PAPER)
                .border_r_1()
                .border_color(EDGE)
                .p(px(14.))
                .gap(px(13.))
                .child(
                    row()
                        .child(
                            label("目录", 16., INK)
                                .font_weight(FontWeight::SEMIBOLD)
                                .flex_1(),
                        )
                        .child(tool("X", "关闭目录", move || ui.left.set(false))),
                )
                .child(
                    scroll().flex_1().child(
                        view()
                            .gap(px(5.))
                            .when(headings.is_empty(), |v| {
                                v.child(label("本书暂无章节标题", 13., MUTED))
                            })
                            .children(headings.into_iter().map(|(line, depth, name)| {
                                btn(move || {
                                    ui.left.set(false);
                                    ui.read_heading(line)
                                })
                                .h(px(35.))
                                .pl(px(8. + (depth - 1) as f32 * 12.))
                                .pr(px(6.))
                                .child(label(name, 14., BODY).flex_1().truncate())
                            })),
                    ),
                ),
        )
}
