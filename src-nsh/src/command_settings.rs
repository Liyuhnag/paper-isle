use crate::{
    preferences::{Nav, hint, section_title, switch},
    shortcuts::{self, AI, Command, Kind},
    ui::*,
    workspace::Ui,
};
use Kind::*;
use nsh_base::input;
use nsh_core::prelude::*;
use std::rc::Rc;

// Keep the two unfinished forms alive while switching between command groups.
// Only an explicit save moves form contents into persisted settings.
#[derive(Clone, Copy)]
struct Draft {
    open: Signal<Option<String>>,
    title: Signal<String>,
    alias: Signal<String>,
    content: Signal<String>,
    error: Signal<String>,
}
impl Draft {
    fn new() -> Self {
        Self {
            open: signal(None),
            title: signal(String::new()),
            alias: signal(String::new()),
            content: signal(String::new()),
            error: signal(String::new()),
        }
    }
    fn begin(self, cmd: Option<&Command>) {
        let title = cmd.map_or("", |c| &c.name);
        self.title.set(title.to_owned());
        self.content
            .set(cmd.map_or_else(String::new, |c| c.content.clone()));
        self.alias
            .set(cmd.map_or_else(String::new, |c| c.alias.clone()));
        self.error.set(String::new());
        self.open.set(Some(title.to_owned()));
    }
}
fn alias_field(
    ui: Ui,
    kind: Kind,
    title: String,
    value: Signal<String>,
    draft: Option<Draft>,
) -> View {
    let input_ref = element_ref();
    let focused = signal(false);
    let initial = stored(value.get_untracked());
    let error = signal(String::new());
    let trigger = ui.trigger(kind);
    let name = title.clone();
    let commit = move || {
        if draft.is_some() {
            return;
        }
        let next = value.get_untracked();
        if !error.get_untracked().is_empty() {
            value.set(initial.get());
            error.set(String::new());
            return;
        }
        if next != initial.get() {
            ui.data
                .with(|m| m.prefs.commands.assign(kind, &name, &next));
            initial.replace(next);
            ui.persist();
        }
    };
    let caption = format!("{}简写", title);
    row()
        .w(px(83.))
        .h(px(30.))
        .bg(SOFT)
        .rounded(px(6.))
        .px(px(8.))
        .gap(px(4.))
        .style_when(focused, |s| s.bg(PAPER).border_1().border_color(ACCENT))
        .child(label(&trigger, 13., MUTED).font_family("Menlo"))
        .child(
            input()
                .test_id(&format!("alias-{}-{title}", kind.index()))
                .label(caption)
                .flex_1()
                .h_full()
                .element_ref(&input_ref)
                .select_text_on_focus(true)
                .value(value)
                .placeholder("简写")
                .placeholder_color(|| color(MUTED))
                .text_size(move || px(if value.get().is_empty() { 12. } else { 13. }))
                .font_family("Menlo")
                .text_color(PURPLE)
                .on_focus(move || focused.set(true))
                .on_change(move |text: &str| {
                    let normalized = shortcuts::normalize(text);
                    let v = normalized.strip_prefix(&trigger).unwrap_or(&normalized);
                    let issue = ui.data.with(|m| {
                        m.prefs
                            .commands
                            .check_alias(kind, &title, v)
                            .err()
                            .unwrap_or_default()
                    });
                    error.set(issue.clone());
                    if let Some(draft) = draft {
                        draft.error.set(issue);
                    }
                    value.set(v.to_string());
                })
                .on_blur(move || {
                    focused.set(false);
                    commit()
                })
                .on_submit(move |_: &str| {
                    if error.get_untracked().is_empty() {
                        input_ref.blur()
                    }
                }),
        )
        .child(dynamic(move || {
            let tip = error.get();
            (!tip.is_empty() && focused.get()).then(|| {
                label(tip, 12., WARN)
                    .absolute()
                    .top(px(31.))
                    .right(px(0.))
                    .p(px(6.))
                    .bg(PAPER)
                    .rounded(px(6.))
                    .shadow_sm()
                    .z_index(5)
            })
        }))
}
fn trigger(ui: Ui, kind: Kind) -> View {
    let value = signal(ui.trigger(kind));
    let target = element_ref();
    let invalid = signal(false);
    view()
        .w(px(42.))
        .h(px(32.))
        .child(
            input()
                .test_id(&format!("trigger-{}", kind.index()))
                .label(format!("{}触发符", kind.title()))
                .element_ref(&target)
                .size_full()
                .value(value)
                .text_size(px(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .font_family("Menlo")
                .text_center()
                .text_color(PURPLE)
                .rounded(px(7.))
                .bg(TINT)
                .border_1()
                .border_color(PURPLE.opacity(0.2))
                .select_text_on_focus(true)
                .on_change(move |s: &str| {
                    if s.is_empty() {
                        value.set(String::new());
                        return;
                    }
                    if let Some(key) = shortcuts::symbol(s) {
                        target.blur();
                        ui.edit_shortcuts(|cfg| {
                            cfg.set_trigger(kind, &key);
                        });
                    } else {
                        invalid.set(true);
                        target.set_selection(0, s.encode_utf16().count() as u32)
                    }
                })
                .on_blur(move || {
                    invalid.set(false);
                    value.set(ui.data.with(|m| m.prefs.commands.trigger(kind).to_string()))
                })
                .on_submit(move |_: &str| target.blur()),
        )
        .child(dynamic(move || {
            invalid.get().then(|| {
                label("请输入单个符号", 12., WARN)
                    .absolute()
                    .top(px(36.))
                    .right(px(0.))
                    .bg(PAPER)
                    .p(px(6.))
                    .z_index(2)
            })
        }))
}
fn form(ui: Ui, kind: Kind, d: Draft, base: Option<usize>) -> View {
    let custom = base.is_none();
    let existing = d.open.get_untracked().unwrap_or_default();
    let ai = kind == Ai;
    let valid = move || {
        !d.title.get().trim().is_empty()
            && (!d.content.get().trim().is_empty() || base == Some(0))
            && d.error.get().is_empty()
    };
    let submit = move || {
        let previous = d.open.get_untracked().filter(|s| !s.is_empty());
        let result = ui.data.with(|m| {
            m.prefs.commands.save(
                kind,
                previous.as_deref(),
                &d.title.get_untracked(),
                &d.content.get_untracked(),
                &d.alias.get_untracked(),
            )
        });
        match result {
            Ok(()) => {
                d.open.set(None);
                ui.prefs_version.update(|v| *v += 1);
                ui.persist()
            }
            Err(e) => d.error.set(e),
        }
    };
    let name_focus = signal(false);
    let content_focus = signal(false);
    let mut form = view()
        .gap(px(10.))
        .mt(px(11.))
        .mb(px(18.))
        .when(base.is_some() || !existing.is_empty() && ai, |v| {
            v.ml(px(25.)).mt(px(7.)).mb(px(3.))
        });
    if custom {
        form = form.child(
            row()
                .gap(px(12.))
                .child(
                    field(if ai {
                        "命令名称，如「翻译成英文」"
                    } else {
                        "命令名称，如「会议记录」"
                    })
                    .flex_1()
                    .h(px(39.))
                    .text_size(px(14.))
                    .px(px(10.))
                    .auto_focus(true)
                    .test_id("command-name")
                    .placeholder_color(|| color(DIM))
                    .on_focus(move || name_focus.set(true))
                    .on_blur(move || name_focus.set(false))
                    .style_when(name_focus, |v| {
                        v.outline(px(2.))
                            .outline_offset(px(1.))
                            .outline_color(ACCENT)
                    })
                    .label("命令名称")
                    .value(d.title)
                    .on_change(move |v: &str| {
                        d.title.set(v.chars().take(32).collect());
                        d.error.set(String::new())
                    }),
                )
                .when(ai, |v| {
                    v.child(alias_field(ui, kind, existing, d.alias, Some(d)).h(px(38.)))
                }),
        );
    }
    let height = signal(81f32);
    let original = stored(81f32);
    let grip = view()
        .absolute()
        .right(px(1.))
        .bottom(px(1.))
        .size(px(13.))
        .cursor(nsh_core::Cursor::RowResize)
        .label("调整输入框高度")
        .claim_touches(TouchClaim::on_start().ask(|r: &ClaimRequest| r.claim()))
        .keep_touches(true)
        .on_responder_grant(move |_: &ResponderEvent| {
            original.replace(height.get_untracked());
        })
        .on_responder_move(move |event: &ResponderEvent| {
            height.set((original.get() + event.gesture.delta.y.0).clamp(49., 640.))
        })
        .children([4., 7.].map(|len| {
            view()
                .absolute()
                .bottom(px(len / 2.))
                .right(px(1.))
                .w(px(len))
                .h(px(1.))
                .rotate(deg(-45.))
                .bg(MUTED)
        }));
    form.child(
        view()
            .h(move || px(height.get()))
            .child(
                input()
                    .multiline(true)
                    .value(d.content)
                    .size_full()
                    .p(px(10.))
                    .text_size(px(14.))
                    .text_color(BODY)
                    .border_1()
                    .border_color(RULE)
                    .rounded(px(8.))
                    .bg(PAPER)
                    .test_id("command-content")
                    .placeholder_color(|| color(DIM))
                    .on_focus(move || content_focus.set(true))
                    .on_blur(move || content_focus.set(false))
                    .style_when(content_focus, |v| {
                        v.outline(px(2.))
                            .outline_offset(px(1.))
                            .outline_color(ACCENT)
                    })
                    .label(if ai {
                        "AI 提示词"
                    } else {
                        "Markdown 片段"
                    })
                    .auto_focus(!custom)
                    .placeholder(if ai {
                        "输入提示词，调用时自动附上光标位置或选区"
                    } else {
                        "输入 Markdown，可用 {{选区}} 引用选中的文字"
                    })
                    .on_change(move |s: &str| {
                        d.content.set(s.to_string());
                        d.error.set(String::new())
                    }),
            )
            .child(grip),
    )
    .child(
        row()
            .gap(px(12.))
            .when_some(base, |v, n| {
                v.child(
                    action("恢复默认提示词", move || {
                        d.content.set(AI[n].3.to_string());
                        d.error.set(String::new());
                    })
                    .test_id("restore-prompt"),
                )
            })
            .child(
                text(move || d.error.get())
                    .flex_1()
                    .text_color(WARN)
                    .text_size(px(12.)),
            )
            .child(
                btn(move || d.open.set(None))
                    .h(px(32.))
                    .px(px(9.))
                    .child(label("取消", 13., BODY)),
            )
            .child(
                btn(move || {
                    if valid() {
                        submit()
                    }
                })
                .bg(PURPLE)
                .h(px(32.))
                .px(px(9.))
                .child(label(
                    "保存命令",
                    13.,
                    AdaptiveColor::rgb(0xffffff, 0xffffff),
                ))
                .test_id("save-command")
                .style_when(move || !valid(), |v| v.opacity(0.44)),
            ),
    )
}

fn command_row(ui: Ui, cmd: Command, d: Draft) -> View {
    let cmd = Rc::new(cmd);
    let kind = cmd.kind;
    let ai = kind == Ai;
    let key = kind.key(&cmd.name);
    let opened = d.open.get().as_ref() == Some(&cmd.name);
    let custom = cmd.index.is_none();
    let title = cmd.name.clone();
    let enabled = cmd.enabled;
    let checkbox = btn(move || {
        ui.edit_shortcuts(|c| {
            if !c.hidden.remove(&key) {
                c.hidden.insert(key.clone());
            }
        })
    })
    .test_id(&format!("visible-{}-{}", kind.index(), cmd.name))
    .label(title.clone())
    .gap(px(if ai { 10. } else { 8. }))
    .justify_start()
    .flex_1()
    .min_w(px(0.))
    .h(px(30.))
    .hover(|v| v.bg(TINT))
    .child(
        view()
            .size(px(15.))
            .rounded(px(4.))
            .border_1()
            .border_color(RULE)
            .when(enabled, |v| {
                v.bg(ACCENT).border_color(ACCENT).child(icon(
                    "CheckBold",
                    13.,
                    AdaptiveColor::rgb(0xffffff, 0xffffff),
                ))
            })
            .items_center()
            .justify_center(),
    )
    .child(
        label(&title, if ai { 14. } else { 13.5 }, BODY)
            .font_weight(if ai {
                FontWeight(550)
            } else {
                FontWeight::NORMAL
            })
            .truncate()
            .flex_1(),
    );
    let configure = {
        let cmd = cmd.clone();
        move || d.begin(Some(&cmd))
    };
    let mut head = row()
        .h(px(if ai { 34. } else { 39. }))
        .gap(px(3.))
        .child(checkbox)
        .when(cmd.source_only(), |v| {
            v.child(
                label("YAML / XML", 11., MUTED)
                    .font_family("Menlo")
                    .mr(px(10.)),
            )
        })
        .when((ai || custom) && !opened, |v| {
            v.child(
                tool("Pencil", "编辑命令", configure.clone())
                    .size(px(22.))
                    .test_id(&format!("edit-{title}")),
            )
        })
        .when(custom, |v| {
            v.child(
                tool("Trash2", "删除命令", move || {
                    if opened {
                        d.open.set(None);
                    }
                    ui.edit_shortcuts(|c| c.remove(kind, &title));
                })
                .size(px(22.))
                .test_id(&format!("remove-{}", cmd.name)),
            )
        });
    if !ai || !opened || !custom {
        let editing = opened && ai;
        let alias = if editing {
            d.alias
        } else {
            signal(cmd.alias.clone())
        };
        head = head.child(
            alias_field(ui, kind, cmd.name.clone(), alias, editing.then_some(d))
                .when(ai, |v| v.ml(px(5.))),
        );
    }
    if !ai {
        return head;
    }
    let mut item = view().pt(px(10.)).pb(px(12.)).child(head);
    if opened {
        item = item.child(form(ui, kind, d, cmd.index))
    } else {
        item = item.child(
            btn(configure)
                .pl(px(25.))
                .h(px(24.8))
                .justify_start()
                .hover(|v| v.bg(TINT))
                .test_id(&format!("prompt-{}", cmd.name))
                .child(
                    label(
                        if cmd.content.is_empty() {
                            "留空，自由提问"
                        } else {
                            &cmd.content
                        },
                        13.,
                        ICON,
                    )
                    .flex_1()
                    .truncate(),
                ),
        );
    }
    item
}
fn switch_row(
    title: &str,
    tip: &str,
    on: bool,
    highlight: impl Fn() -> bool + 'static,
    run: impl Fn() + 'static,
) -> View {
    row()
        .border_t_1()
        .border_color(EDGE)
        .min_h(px(74.))
        .py(px(13.))
        .child(
            view()
                .flex_1()
                .gap(px(3.))
                .child(
                    label(title, 15., BODY)
                        .text_color(move || if highlight() { PURPLE } else { BODY })
                        .line_height(px(22.5)),
                )
                .child(hint(tip)),
        )
        .child(switch(title, on, run))
}
fn expanded(ui: Ui, kind: Kind, mut entries: Vec<Command>, d: Draft) -> View {
    let md = kind == Markdown;
    let add = move || {
        btn(move || d.begin(None))
            .test_id(&format!("add-command-{}", kind.index()))
            .h(px(33.))
            .gap(px(8.))
            .hover(|v| v.bg(TINT))
            .child(icon("Plus", 15., PURPLE))
            .child(label(
                if md {
                    "添加 Markdown 片段"
                } else {
                    "添加 AI 提示词"
                },
                13.5,
                PURPLE,
            ))
    };
    let mut result = view().pt(px(if md { 3. } else { 0. }));
    if md {
        entries.sort_by_key(|cmd| !cmd.hint.starts_with('#'));
        result = result
            .child(hint("勾选要显示的命令。简写可填字母、汉字或数字，留空即可取消。").mb(px(10.)));
        let mut grid = view().gap(px(4.)).mb(px(14.));
        for pair in entries.chunks(2) {
            let mut r = row().gap(move || px(((window().width.0 * 0.79) * 0.05).clamp(22., 50.)));
            for c in pair {
                r = r.child(command_row(ui, c.clone(), d).flex_1().min_w(px(0.)))
            }
            if pair.len() == 1 {
                r = r.child(view().flex_1())
            }
            grid = grid.child(r)
        }
        result = result.child(grid);
    } else {
        let editing = d.open.get();
        result = result.child(
            row()
                .min_h(px(if editing.is_none() { 33. } else { 27.45 }))
                .mb(px(if editing.is_none() { 3. } else { 5. }))
                .child(hint("点击提示词即可编辑。调用时会附上光标位置或选区。").flex_1())
                .when(editing.is_none(), |v| v.child(add())),
        );
        if editing.as_deref() == Some("") {
            result = result.child(form(ui, Ai, d, None));
        }
        for (i, c) in entries.into_iter().enumerate() {
            result = result
                .child(command_row(ui, c, d).when(i > 0, |v| v.border_t_1().border_color(EDGE)));
        }
    }
    let instant = ui.data.with(|m| m.prefs.commands.instant[kind.index()]);
    let tip = match (kind, instant) {
        (Markdown, true) => "完整匹配后立即插入，无需确认",
        (Markdown, false) => "匹配简写后，按回车或 Tab 确认",
        (Ai, true) => "匹配后打开 AI 草稿，仍需手动发送",
        (Ai, false) => "匹配简写后，按回车或 Tab 打开 AI 草稿",
    };
    result = result.child(
        switch_row(
            "简写直接应用",
            tip,
            instant,
            || false,
            move || ui.edit_shortcuts(|c| c.instant[kind.index()] = !instant),
        )
        .test_id(&format!("instant-{}", kind.index())),
    );
    if md {
        result = result.child(if d.open.get().is_some() {
            form(ui, Markdown, d, None)
        } else {
            add().mt(px(6.)).mb(px(10.)).self_start()
        });
    }
    result
}
pub fn section(ui: Ui, nav: Nav) -> View {
    let drafts = [Draft::new(), Draft::new()];
    view()
        .child(section_title("快捷命令"))
        .child(
            hint("点击符号即可更换触发键。输入另一项的符号可以互换。")
                .mt(px(7.))
                .mb(px(8.)),
        )
        .child(dynamic(move || {
            ui.prefs_version.get();
            let mut list = view();
            for kind in [Markdown, Ai] {
                let entries = ui.data.with(|m| m.prefs.commands.entries(kind));
                let count = entries.iter().filter(|c| c.enabled).count();
                let open = nav.expanded.get() == Some(kind);
                let draft = drafts[kind.index()];
                let head = row()
                    .gap(px(8.))
                    .h(px(59.))
                    .child(icon(
                        if kind == Markdown {
                            "Code2"
                        } else {
                            "Sparkles"
                        },
                        17.,
                        PURPLE,
                    ))
                    .child(dynamic(move || {
                        label(
                            kind.title(),
                            15.,
                            if ui.preferences.get() == kind.section() && draft.open.get().is_none()
                            {
                                PURPLE
                            } else {
                                BODY
                            },
                        )
                    }))
                    .child(view().flex_1())
                    .child(
                        btn(move || nav.expanded.set(if open { None } else { Some(kind) }))
                            .test_id(&format!("manage-{}", kind.index()))
                            .h(px(34.))
                            .gap(px(8.))
                            .px(px(7.))
                            .mr(px(6.))
                            .when(open, |s| s.bg(TINT))
                            .child(label(
                                format!("管理 {count}"),
                                13.,
                                if open { PURPLE } else { ICON },
                            ))
                            .child(
                                icon("ChevronDown", 14., if open { PURPLE } else { ICON })
                                    .when(open, |s| s.rotate(deg(180.))),
                            ),
                    )
                    .child(trigger(ui, kind));
                list = list.child(
                    view()
                        .element_ref(&nav.targets[kind.section()])
                        .when(kind == Ai, |s| s.border_t_1().border_color(EDGE))
                        .child(head)
                        .when(open, |s| {
                            s.child(dynamic(move || expanded(ui, kind, entries.clone(), draft)))
                        }),
                );
            }
            let enabled = ui.data.with(|m| m.prefs.aliases);
            list.child(
                switch_row(
                    "拼音检索",
                    &format!(
                        "输入 {}bg 或 {}biaoge 查找表格",
                        ui.trigger(Markdown),
                        ui.trigger(Markdown)
                    ),
                    enabled,
                    move || ui.preferences.get() == 7,
                    move || {
                        ui.data.with(|m| m.prefs.aliases = !enabled);
                        ui.prefs_version.update(|v| *v += 1);
                        ui.persist();
                    },
                )
                .element_ref(&nav.targets[7]),
            )
        }))
}
