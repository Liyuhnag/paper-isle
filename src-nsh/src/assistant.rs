use crate::{
    agent::{self, Options, Permission, Provider, Request},
    files::Result,
    model::{Mark, ext},
    runtime,
    ui::*,
    workspace::{Mode, Panel, Ui},
};
use nsh_base::{TextViewImageContext, alert_dialog, input, text_view, text_view::Image};
use nsh_core::{
    element::desktop::{MenuItem as Item, popup_menu},
    prelude::*,
};
use serde_json::Value;
use tokio::sync::mpsc;
use uuid::Uuid;

type Key = (Uuid, bool);
const PERMISSIONS: [(Permission, &str); 5] = [
    (Permission::Review, "只读建议"),
    (Permission::Supervised, "监督"),
    (Permission::Edits, "自动接受编辑"),
    (Permission::Auto, "自动审核"),
    (Permission::Full, "完全访问"),
];
const PROVIDERS: [(Provider, &str); 2] = [
    (Provider::Codex, "Codex"),
    (Provider::Claude, "Claude Code"),
];

#[derive(Default, Clone)]
struct Turn {
    question: String,
    answer: String,
    error: String,
    excerpt: Option<Mark>,
}

struct Previous {
    provider: Provider,
    options: Options,
    conversation: String,
    turns: Vec<Turn>,
}
pub struct Chat {
    pub provider: Provider,
    pub options: Options,
    conversation: String,
    turns: Vec<Turn>,
    pub job: Option<String>,
    pub approval: Option<Value>,
    pub draft: String,
    excerpt: Option<Mark>,
    stopping: bool,
    detached: bool,
    mode: &'static str,
    reference: Option<String>,
    history: Vec<Previous>,
}
impl Chat {
    fn new(prefs: &crate::model::Preferences, reading: bool) -> Self {
        let provider = prefs.primary().unwrap_or(Provider::Codex);
        Self {
            provider,
            options: prefs.new_options(provider, reading),
            conversation: Uuid::new_v4().to_string(),
            turns: vec![],
            job: None,
            approval: None,
            draft: String::new(),
            excerpt: None,
            stopping: false,
            detached: false,
            mode: "提问",
            reference: None,
            history: vec![],
        }
    }
    fn reset(&mut self) {
        if !self.turns.is_empty() {
            self.history.push(Previous {
                provider: self.provider,
                options: self.options.clone(),
                conversation: self.conversation.clone(),
                turns: std::mem::take(&mut self.turns),
            });
        }
        self.conversation = Uuid::new_v4().to_string();
        self.mode = "提问";
        self.reference = None;
        self.detached = false;
    }
    #[cfg(feature = "smoke")]
    pub fn response(&self) -> &str {
        self.turns.last().map_or("", |t| {
            if t.error.is_empty() {
                &t.answer
            } else {
                &t.error
            }
        })
    }
}
impl Ui {
    pub fn chat_key(self) -> Option<Key> {
        Some((
            self.file.get_untracked()?.0,
            self.mode.get_untracked() == Mode::Read,
        ))
    }
    pub fn thread<R>(self, key: Key, run: impl FnOnce(&mut Chat) -> R) -> R {
        self.data.with(|m| {
            run(m
                .chats
                .entry(key)
                .or_insert_with(|| Chat::new(&m.prefs, key.1)))
        })
    }
    fn updated(self) {
        self.chat.update(|v| *v += 1)
    }
    pub fn ask_agent(self) {
        let Some(key) = self.chat_key() else { return };
        let (quote, start) = if key.1 {
            self.selected.get()
        } else {
            (
                self.edit()
                    .map(|api| api.selected_text())
                    .unwrap_or_default(),
                0,
            )
        };
        let offset = self.reading().offset;
        let page = self.page.get_untracked().0;
        self.thread(key, |c| {
            c.detached = false;
            c.reference = None;
            c.excerpt = (!quote.is_empty()).then_some(Mark {
                quote,
                start,
                page,
                offset,
                ..Default::default()
            })
        });
        self.panel.set(Panel::Chat);
        self.updated();
        // The input is mounted by the panel update. Focusing the previous
        // tree would leave the next keystrokes in the document.
        self.task(async move {
            next_frame().await;
            if self.panel.get_untracked() == Panel::Chat && self.chat_key() == Some(key) {
                self.prompt.focus();
            }
            Ok(())
        });
    }
    fn prompt_for(self, key: Key) -> Result<String> {
        if Some(key) != self.chat_key() {
            return Err("请重新选择文稿".into());
        }
        let (question, excerpt, direct, mode, reference, detached) = self.thread(key, |c| {
            (
                c.draft.clone(),
                c.excerpt.clone(),
                !key.1 && c.options.permission.direct(),
                c.mode,
                c.reference.clone(),
                c.detached,
            )
        });
        let path = self.volume_path();
        let dirty = !self.in_book && self.data.with(|m| m.doc().is_some_and(|d| d.dirty()));
        if direct && dirty {
            return Err("请先保存文稿，再让助手操作项目。".into());
        }
        let subject = if key.1 {
            "阅读问答。仅解释下方材料，不要读写文件。"
        } else if direct {
            "根据请求处理当前项目。"
        } else {
            "只读建议。请直接回答，不要读写文件。"
        };
        let quote = if detached {
            String::new()
        } else if let Some(name) = reference {
            self.with_volume(|l| {
                l?.docs
                    .get(&name)
                    .map(|d| format!("引用文件：{name}\n{}", d.text))
            })
            .ok_or("引用文稿已移动")?
        } else {
            match excerpt {
                Some(mark) => mark.quote,
                None if direct => String::new(),
                None if ext(&path) == "pdf" => self.page_text.get(),
                None => self.with_text(str::to_owned),
            }
        };
        let subject = if !direct && !key.1 && mode != "提问" {
            format!("{subject} 请{mode}，只输出可直接插入的 Markdown 正文。")
        } else {
            subject.to_owned()
        };
        if key.1 && quote.chars().count() > 32000 {
            return Err("阅读材料超过 32,000 字，请先选中一段".into());
        }
        if key.1 && quote.trim().is_empty() {
            return Err("此页没有可提取的文字".into());
        }
        Ok(format!(
            "{subject}\n文稿：{path}\n<document>\n{quote}\n</document>\n\n用户问题：{question}"
        ))
    }
    pub fn send(self, key: Key) {
        if self.thread(key, |c| c.job.is_some() || c.draft.trim().is_empty()) {
            return;
        }
        let provider = self.thread(key, |c| c.provider);
        if !self.data.with(|m| m.prefs.enabled(provider)) {
            self.message("请在设置中启用助手");
            return;
        }
        let prompt = match self.prompt_for(key) {
            Ok(v) => v,
            Err(e) => {
                self.message(e);
                return;
            }
        };
        let Some(project) = self.with_volume(|l| l.map(|l| l.id.clone())) else {
            return;
        };
        let job = Uuid::new_v4().to_string();
        let request = self.thread(key, |c| {
            let mut options = c.options.clone();
            if key.1 {
                options.permission = Permission::Review;
            }
            c.job = Some(job.clone());
            c.stopping = false;
            c.turns.push(Turn {
                question: std::mem::take(&mut c.draft),
                excerpt: c.excerpt.clone(),
                ..Default::default()
            });
            Request {
                project: project.clone(),
                provider: c.provider,
                conversation: c.conversation.clone(),
                job: job.clone(),
                prompt,
                options,
            }
        });
        let direct = request.options.permission.direct();
        self.updated();
        let services = self.services();
        let (tx, mut rx) = mpsc::unbounded_channel();
        let work = runtime().spawn(async move {
            agent::run_agent(
                &crate::app_dir(),
                &services.projects,
                &services.agents,
                request,
                tx,
            )
            .await
        });
        self.task(async move {
            while let Some(event) = rx.recv().await {
                let stop = self.data.with(|m| {
                    let Some(c) = m
                        .chats
                        .get_mut(&key)
                        .filter(|c| c.job.as_ref() == Some(&job))
                    else {
                        return true;
                    };
                    let pending = std::iter::from_fn(|| rx.try_recv().ok()).take(255);
                    for event in std::iter::once(event).chain(pending) {
                        if let Some(delta) = event.as_str() {
                            c.turns.last_mut().unwrap().answer.push_str(delta)
                        }
                        if let Some(approval) = event.get("approval") {
                            c.approval = Some(approval.clone());
                        }
                    }
                    c.stopping
                });
                if stop {
                    agent::stop_agent(&self.services().agents, job.clone())
                }
                if self.chat_key() == Some(key) {
                    self.updated();
                    self.conversation.scroll_to_end(false);
                    timer(std::time::Duration::from_millis(16)).await;
                }
            }
            let reply = work.await.unwrap_or_else(|_| Err("助手运行失败".into()));
            self.data.with(|m| {
                if let Some(c) = m
                    .chats
                    .get_mut(&key)
                    .filter(|c| c.job.as_ref() == Some(&job))
                {
                    c.job = None;
                    c.approval = None;
                    let turn = c.turns.last_mut().unwrap();
                    match reply {
                        Ok(text) => turn.answer = text,
                        Err(e) => turn.error = e,
                    }
                    if !m.prefs.enabled(c.provider)
                        && let Some(p) = m.prefs.primary()
                    {
                        c.reset();
                        c.provider = p;
                        c.options = m.prefs.new_options(p, key.1);
                    }
                }
            });
            if direct {
                self.refresh(project, false)
            }
            self.updated();
            self.conversation.scroll_to_end(false);
            Ok(())
        })
    }
    pub fn stop(self, key: Key) {
        if let Some(job) = self.thread(key, |c| {
            c.stopping = true;
            c.job.clone()
        }) {
            agent::stop_agent(&self.services().agents, job)
        }
    }
    pub fn approve(self, key: Key, allow: bool) {
        if let Some((job, approval)) = self.thread(key, |c| {
            Some((
                c.job.clone()?,
                c.approval.take()?["id"].as_str()?.to_owned(),
            ))
        }) {
            if let Err(e) = agent::answer_agent(&self.services().agents, job, approval, allow) {
                self.message(e)
            }
            self.updated();
        }
    }
    pub fn permission(self, key: Key, value: Permission) {
        if key.1 {
            return;
        }
        self.thread(key, |c| {
            if c.job.is_none() && c.options.permission != value {
                c.reset();
                c.options.permission = value;
            }
        });
        self.updated()
    }
    fn models(self, key: Key) {
        let provider = self.thread(key, |c| c.provider);
        self.message("正在读取模型列表…");
        self.task(async move {
            let models = runtime()
                .spawn(async move { agent::agent_models(&crate::app_dir(), provider).await })
                .await
                .map_err(|_| "模型读取失败")??;
            self.message("");
            if self.chat_key() != Some(key) || self.thread(key, |c| c.provider != provider) {
                return Ok(());
            }
            let choose = move |id: Option<String>, effort: Option<String>| {
                if self.chat_key() != Some(key)
                    || self.thread(key, |c| c.provider != provider || c.job.is_some())
                {
                    return;
                }
                self.data.with(|m| {
                    m.prefs
                        .agents
                        .choices
                        .insert(provider.name().into(), (id.clone(), effort.clone()));
                });
                self.thread(key, |c| {
                    c.reset();
                    c.options.model = id;
                    c.options.effort = effort;
                });
                self.persist();
                self.updated();
            };
            let mut items = vec![Item::new("默认模型").on_select(move || choose(None, None))];
            for m in models.as_array().into_iter().flatten() {
                let Some(id) = m["id"].as_str() else { continue };
                let name = m["name"].as_str().unwrap_or(id);
                let mut choices = vec![];
                for effort in std::iter::once(None).chain(
                    m["efforts"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .map(Some),
                ) {
                    let model = id.to_string();
                    let selected = effort.map(String::from);
                    choices.push(
                        Item::new(effort.unwrap_or("默认思考强度"))
                            .on_select(move || choose(Some(model.clone()), selected.clone())),
                    );
                }
                items.push(Item::submenu(name, choices));
            }
            popup_menu(items).await;
            Ok(())
        });
    }
}

fn mark(provider: Provider) -> View {
    let (name, tint) = if provider == Provider::Claude {
        ("Asterisk", AdaptiveColor::rgb(0xce663f, 0xf09162))
    } else {
        ("Codex", PURPLE)
    };
    view()
        .size(px(22.))
        .items_center()
        .justify_center()
        .rounded(px(7.))
        .bg(tint.opacity(0.1))
        .child(icon(name, 16., tint))
}
fn title(provider: Provider) -> &'static str {
    if provider == Provider::Claude {
        "Claude Code"
    } else {
        "Codex"
    }
}
fn options(ui: Ui, key: Key) -> View {
    ui.chat.get();
    let (provider, permission, busy) =
        ui.thread(key, |c| (c.provider, c.options.permission, c.job.is_some()));
    let compact = ui.chat_width.get() < 365.;
    let providers = btn(move || {
        if busy {
            return;
        }
        let mut items: Vec<_> = PROVIDERS
            .into_iter()
            .filter(|(p, _)| ui.data.with(|m| m.prefs.enabled(*p)))
            .map(|(p, name)| {
                Item::new(name).checked(p == provider).on_select(move || {
                    if p == provider {
                        return;
                    }
                    let next = ui.data.with(|m| m.prefs.new_options(p, key.1));
                    ui.thread(key, |c| {
                        c.reset();
                        c.provider = p;
                        c.options = next;
                    });
                    ui.updated()
                })
            })
            .collect();
        items.push(Item::separator());
        items.push(Item::new("Agent 接入…").on_select(move || ui.open_preferences(8)));
        drop(popup_menu(items))
    })
    .h(px(33.))
    .px(px(5.))
    .gap(px(if compact { 4. } else { 6. }))
    .flex_shrink_1()
    .child(mark(provider))
    .child(
        label(title(provider), 13.5, INK)
            .font_weight(FontWeight(610))
            .truncate()
            .flex_shrink_1(),
    )
    .child(icon("ChevronDown", 13., MUTED));
    let perms = if key.1 {
        "只读问答"
    } else {
        PERMISSIONS
            .into_iter()
            .find(|(p, _)| *p == permission)
            .unwrap()
            .1
    };
    let permissions =
        btn(move || {
            if key.1 || busy {
                return;
            }
            let items =
                PERMISSIONS
                    .into_iter()
                    .map(|(p, name)| {
                        Item::new(name).checked(p == permission).on_select(move || {
                            if p == Permission::Review {
                                ui.permission(key, p);
                                return;
                            }
                            ui.task(async move{
                    let info=if p==Permission::Full {
                        "允许助手读写项目外的文件和执行命令，不再逐次确认。仅用于可信项目。"
                    }else{
                        "助手会在项目内运行，按所选权限读写文件。将开启新对话。"
                    };
                    let choice=alert_dialog().title(format!("切换到{name}？"))
                        .description(info)
                        .cancel("cancel","取消").action("ok","切换权限").show().await?;
                    if choice.action.as_deref()==Some("ok"){ui.permission(key,p)}
                    Ok(())
                })
                        })
                    })
                    .collect();

            drop(popup_menu(items))
        })
        .h(px(22.))
        .gap(px(4.))
        .px(px(5.))
        .bg(SOFT)
        .rounded(px(7.))
        .child(icon("ShieldCheck", 13., TEXT))
        .child(label(perms, 11.5, TEXT).font_weight(FontWeight::MEDIUM))
        .when(!key.1, |v| v.child(icon("ChevronDown", 12., ICON)));
    let history = move || {
        if busy {
            return;
        }
        let threads = ui.thread(key, |c| {
            c.history
                .iter()
                .enumerate()
                .rev()
                .map(|(i, h)| {
                    (
                        i,
                        h.provider,
                        h.turns[0].question.chars().take(34).collect::<String>(),
                    )
                })
                .collect::<Vec<_>>()
        });
        if threads.is_empty() {
            ui.message("暂无历史对话");
            return;
        }
        let items = threads
            .into_iter()
            .map(|(i, p, name)| {
                Item::new(name)
                    .disabled(!ui.data.with(|m| m.prefs.enabled(p)))
                    .on_select(move || {
                        ui.thread(key, |c| {
                            let previous = c.history.remove(i);
                            c.reset();
                            c.conversation = previous.conversation;
                            c.turns = previous.turns;
                            c.provider = previous.provider;
                            c.options = previous.options;
                            if c.options.permission == Permission::Full {
                                c.options.permission = Permission::Supervised
                            }
                        });
                        ui.updated()
                    })
            })
            .collect();
        drop(popup_menu(items))
    };
    row()
        .h(px(57.))
        .border_b_1()
        .border_color(EDGE)
        .gap(px(if compact { 1. } else { 2. }))
        .px(px(if compact { 8. } else { 13. }))
        .flex_none()
        .child(providers)
        .child(permissions)
        .child(view().flex_1())
        .child(
            tool("Plus", "新对话", move || {
                if !busy {
                    let next = ui.data.with(|m| {
                        m.prefs
                            .primary()
                            .map(|p| (p, m.prefs.new_options(p, key.1)))
                    });
                    if let Some((provider, options)) = next {
                        ui.thread(key, |c| {
                            c.reset();
                            c.provider = provider;
                            c.options = options;
                            c.excerpt = None;
                            c.draft.clear();
                        });
                    }
                    ui.updated()
                }
            })
            .w(px(26.)),
        )
        .child(tool("History", "对话历史", history).w(px(26.)))
        .when(!compact, |v| {
            v.child(view().w(px(1.)).h(px(13.)).bg(RULE).mx(px(4.)))
        })
        .child(
            tool("PanelRightClose", "收起 Agent", move || {
                ui.panel.set(Panel::None)
            })
            .w(px(26.)),
        )
}
fn intro(ui: Ui, key: Key) -> View {
    let selected = ui.thread(key, |c| c.excerpt.is_some());
    let structured = !crate::model::markdown(&ui.volume_path());
    let prompts = if key.1 {
        ["用通俗的话解释", "总结关键观点", "举一个具体例子"]
    } else if structured {
        ["解释文件结构", "检查格式", "询问 Agent"]
    } else if selected {
        ["总结所选内容", "润色所选文字", "继续写作"]
    } else {
        ["总结这篇笔记", "润色文字", "继续写作"]
    };
    let mut cards = view()
        .w_full()
        .border_1()
        .border_color(EDGE)
        .rounded(px(13.))
        .bg(PAPER)
        .py(px(3.))
        .px(px(7.))
        .shadow_2xs();
    for (i, name) in prompts.into_iter().enumerate() {
        cards = cards.child(
            btn(move || {
                let title = if structured {
                    name
                } else {
                    ["总结笔记", "润色文字", "继续写作"][i]
                };
                let prompt = if key.1 {
                    format!("请{name}。")
                } else {
                    ui.data.with(|m| m.prefs.commands.prompt(title, selected))
                };
                ui.thread(key, |c| {
                    c.draft = prompt;
                    if !key.1 && !c.options.permission.direct() {
                        c.mode = if structured {
                            "提问"
                        } else {
                            ["提问", "改写", "续写"][i]
                        }
                    }
                });
                ui.updated();
                ui.prompt.focus()
            })
            .w_full()
            .h(px(42.))
            .px(px(9.))
            .gap(px(11.))
            .hover(|v| v.bg(TINT))
            .child(icon(
                ["ListFilter", "WandSparkles", "PenLine"][i],
                17.,
                ACCENT,
            ))
            .child(label(name, 13., TEXT).flex_1())
            .child(icon("ArrowUpRight", 15., DIM))
            .when(i > 0, |v| {
                v.child(
                    view()
                        .absolute()
                        .top(px(0.))
                        .left(px(37.))
                        .right(px(8.))
                        .h(px(1.))
                        .bg(EDGE),
                )
            }),
        );
    }
    view()
        .flex_1()
        .items_center()
        .justify_center()
        .pb(px(14.))
        .px(px(16.))
        .child(
            view()
                .items_center()
                .max_w(px(264.))
                .w_full()
                .child(icon("Plane", 146., PURPLE))
                .child(
                    label(
                        if key.1 {
                            if selected {
                                "想了解哪一点？"
                            } else {
                                "选中原文，点「提问」"
                            }
                        } else {
                            "有什么可以帮你？"
                        },
                        17.,
                        INK,
                    )
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(px(25.5))
                    .mt(px(8.))
                    .mb(px(21.)),
                )
                .child(cards),
        )
}
fn messages(ui: Ui, key: Key) -> View {
    ui.chat.get();
    let (turns, busy, approval, provider) = ui.thread(key, |c| {
        (
            c.turns.clone(),
            c.job.is_some(),
            c.approval.clone(),
            c.provider,
        )
    });
    if turns.is_empty() {
        return intro(ui, key);
    }
    let mut list = view().gap(px(8.)).pt(px(21.)).pb(px(16.)).px(px(19.));
    let count = turns.len();
    for (i, turn) in turns.into_iter().enumerate() {
        let done = !busy || i + 1 < count;
        let reply = turn.answer.clone();
        let copy = reply.clone();
        let name = crate::model::filename(&ui.volume_path()).to_string();
        list = list
            .child(
                view()
                    .items_end()
                    .gap(px(5.))
                    .when(i > 0, |v| v.mt(px(20.)))
                    .child(
                        label(turn.question, 14., INK)
                            .line_height(px(23.))
                            .max_w(percentage(90.))
                            .px(px(14.))
                            .py(px(10.))
                            .bg(WASH)
                            .rounded(px(14.))
                            .selectable(true),
                    )
                    .child(label(name, 11.5, MUTED).line_height(px(20.))),
            )
            .child(
                row()
                    .mt(px(10.))
                    .h(px(25.))
                    .child(mark(provider))
                    .child(label(title(provider), 13., INK).font_weight(FontWeight::SEMIBOLD))
                    .child(view().flex_1())
                    .child(
                        tool("Copy", "复制回复", move || {
                            let copy = copy.clone();
                            ui.task(async move {
                                if matches!(set_clipboard_text(copy).await, ClipboardWrite::Failed)
                                {
                                    return Err("无法写入剪贴板".into());
                                }
                                ui.message("已复制回复");
                                Ok(())
                            })
                        })
                        .size(px(25.)),
                    ),
            )
            .child(
                text_view()
                    .markdown(turn.answer)
                    .selectable(true)
                    .text_size(px(14.))
                    .line_height(px(25.2))
                    .text_color(BODY)
                    .render_image(|img: &InContext<Image, TextViewImageContext>| {
                        label(format!("〔{}〕", img.0.alt), 12., MUTED)
                    }),
            );
        if !done {
            list = list.child(label("正在回复…", 12., ACCENT))
        }
        if !turn.error.is_empty() {
            list = list.child(label(turn.error, 13., WARN))
        } else if done && !reply.is_empty() {
            if key.1
                && let Some(quote) = turn.excerpt
            {
                list = list.child(action("存为想法", move || {
                    ui.add_mark(Mark {
                        thought: reply.clone(),
                        ..quote.clone()
                    })
                }));
            } else if !key.1
                && ui.thread(key, |c| c.mode != "提问" && !c.options.permission.direct())
            {
                list = list.child(action("插入光标处", move || {
                    ui.with_editor(|api| {
                        api.insert(reply.clone());
                        api.focus()
                    })
                }));
            }
        }
    }
    if let Some(a) = approval {
        list = list.child(
            view()
                .p(px(10.))
                .gap(px(6.))
                .bg(PAPER)
                .rounded(px(8.))
                .child(label(a["title"].as_str().unwrap_or("请求授权"), 14., WARN))
                .child(label(a["detail"].as_str().unwrap_or_default(), 12., INK).selectable(true))
                .child(
                    row()
                        .child(action("拒绝", move || ui.approve(key, false)))
                        .child(primary("允许一次", move || ui.approve(key, true))),
                ),
        );
    }
    view()
        .flex_1()
        .child(scroll().flex_1().element_ref(&ui.conversation).child(list))
}
fn context(ui: Ui, key: Key) -> View {
    ui.chat.get();
    ui.tree.get();
    let (quote, reference, detached) = ui.thread(key, |c| {
        (c.excerpt.clone(), c.reference.clone(), c.detached)
    });
    let path = reference.unwrap_or_else(|| ui.volume_path());
    let info = if let Some(q) = quote {
        (
            "TextQuote",
            "所选文字".to_string(),
            format!("{} 字", q.quote.chars().count()),
        )
    } else {
        (
            "FileText",
            crate::model::filename(&path).to_string(),
            "全文".to_string(),
        )
    };
    let attach = move || {
        let docs = ui.with_volume(|l| {
            l.map(|l| {
                l.docs
                    .keys()
                    .filter(|p| ext(p) != "pdf")
                    .cloned()
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
        });
        let items = docs
            .into_iter()
            .map(|p| {
                Item::new(&p).on_select(move || {
                    ui.thread(key, |c| {
                        c.detached = false;
                        c.excerpt = None;
                        c.reference = Some(p.clone())
                    });
                    ui.updated()
                })
            })
            .collect();
        drop(popup_menu(items))
    };
    row()
        .h(px(26.))
        .px(px(2.))
        .when(!detached, |v| {
            v.child(
                row()
                    .gap(px(2.))
                    .pl(px(7.))
                    .pr(px(2.))
                    .h(px(26.))
                    .rounded(px(7.))
                    .bg(SOFT)
                    .border_1()
                    .border_color(EDGE)
                    .flex_shrink_1()
                    .child(
                        btn(move || {
                            if let Ok(prompt) = ui.prompt_for(key) {
                                ui.sheet.set(Sheet::Reference(prompt))
                            }
                        })
                        .gap(px(6.))
                        .flex_shrink_1()
                        .child(icon(info.0, 13., ACCENT))
                        .child(label(info.1, 12., TEXT).truncate().flex_shrink_1())
                        .child(view().w(px(1.)).h(px(15.)).bg(RULE))
                        .child(label(info.2, 11.5, MUTED)),
                    )
                    .child(
                        btn(move || {
                            ui.thread(key, |c| {
                                c.excerpt = None;
                                c.reference = None;
                                c.detached = true
                            });
                            ui.updated()
                        })
                        .size(px(19.))
                        .child(icon("X", 12., DIM)),
                    ),
            )
        })
        .child(view().flex_1())
        .child(tool("AtSign", "引用文件", attach).size(px(25.)))
}
fn tuning(ui: Ui, key: Key, draft: Signal<String>) -> View {
    ui.chat.get();
    let (busy, mode, options) = ui.thread(key, |c| (c.job.is_some(), c.mode, c.options.clone()));
    let direct = options.permission.direct();
    let model = options.model.unwrap_or_else(|| "默认模型".into());
    let effort = options.effort.unwrap_or_else(|| "默认".into());
    let narrow = ui.chat_width.get() < 335.;
    let send = btn(move || if busy { ui.stop(key) } else { ui.send(key) })
        .size(px(30.))
        .flex_none()
        .rounded_full()
        .bg(ACCENT)
        .style_when(
            move || !busy && draft.get().trim().is_empty(),
            |s| s.opacity(0.2),
        )
        .child(icon(
            if busy { "Square" } else { "ArrowUp" },
            18.,
            AdaptiveColor::rgb(0xffffff, 0x22232a),
        ));
    row()
        .gap(px(2.))
        .h(px(30.))
        .when(!key.1 && !direct, |v| {
            v.child(
                btn(move || {
                    drop(popup_menu(
                        ["提问", "改写", "续写"]
                            .into_iter()
                            .map(|s| {
                                Item::new(s).checked(mode == s).on_select(move || {
                                    ui.thread(key, |c| c.mode = s);
                                    ui.updated()
                                })
                            })
                            .collect(),
                    ))
                })
                .h(px(27.))
                .px(px(7.))
                .gap(px(3.))
                .bg(SOFT)
                .child(label(mode, 12., TEXT))
                .child(icon("ChevronDown", 12., MUTED)),
            )
        })
        .child(
            btn(move || {
                if !busy {
                    ui.models(key)
                }
            })
            .gap(px(4.))
            .h(px(27.))
            .px(px(5.))
            .flex_shrink_1()
            .child(label(model, 12., TEXT).truncate().flex_shrink_1())
            .child(icon("ChevronDown", 12., DIM)),
        )
        .child(
            btn(move || {
                if !busy {
                    ui.models(key)
                }
            })
            .gap(px(4.))
            .h(px(27.))
            .px(px(5.))
            .child(icon("Brain", 14., ICON))
            .child(label(
                if narrow {
                    effort
                } else {
                    format!("思考 · {effort}")
                },
                12.,
                TEXT,
            ))
            .child(icon("ChevronDown", 12., DIM)),
        )
        .child(view().flex_1())
        .child(send)
}
pub fn panel(ui: Ui) -> View {
    let Some(key) = ui.chat_key() else {
        return view();
    };
    if ui.data.with(|m| m.prefs.primary().is_none()) && !ui.thread(key, |c| c.job.is_some()) {
        return view()
            .flex_1()
            .child(
                row()
                    .h(px(57.))
                    .px(px(14.))
                    .border_b_1()
                    .border_color(EDGE)
                    .child(
                        label("Agent", 14., INK)
                            .font_weight(FontWeight::SEMIBOLD)
                            .flex_1(),
                    )
                    .child(tool("PanelRightClose", "收起 Agent", move || {
                        ui.panel.set(Panel::None)
                    })),
            )
            .child(
                view()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .gap(px(15.))
                    .child(icon("Plane", 146., PURPLE))
                    .child(label("还没有启用助手", 17., INK).font_weight(FontWeight::SEMIBOLD))
                    .child(action("前往设置选择 Agent", move || ui.open_preferences(8)).bg(TINT)),
            );
    }
    let draft = signal(ui.thread(key, |c| c.draft.clone()));
    effect(move || {
        ui.chat.get();
        draft.set(ui.thread(key, |c| c.draft.clone()))
    });
    let input = input()
        .value(draft)
        .element_ref(&ui.prompt)
        .on_change(move |s: &str| {
            ui.thread(key, |c| c.draft = s.to_string());
            draft.set(s.into());
        })
        .on_submit(move |_: &str| ui.send(key))
        .multiline(true)
        .submit_behavior(SubmitBehavior::Submit)
        .placeholder("输入消息，@ 引用文件…")
        .h(px(45.))
        .px(px(3.))
        .py(px(1.))
        .text_size(px(14.))
        .line_height(px(22.))
        .text_color(INK);
    let dock = view()
        .mx(move || px((ui.chat_width.get() * 0.054 - 5.).max(10.)))
        .pt(px(6.))
        .pb(px(12.))
        .child(
            view()
                .gap(px(10.))
                .bg(PAPER)
                .rounded(px(16.))
                .px(px(10.))
                .pt(px(10.))
                .pb(px(9.))
                .border_1()
                .border_color(AdaptiveColor::rgb(0xdad9e8, 0x434455))
                .shadow_sm()
                .child(dynamic(move || context(ui, key)))
                .child(input)
                .child(dynamic(move || tuning(ui, key, draft))),
        )
        .child(
            row()
                .h(px(17.))
                .mt(px(9.))
                .mx(px(4.))
                .gap(px(5.))
                .child(icon("Cloud", 13., MUTED))
                .child(label("可能调用云端模型", 11., MUTED))
                .child(view().flex_1())
                .child(
                    btn(move || match ui.prompt_for(key) {
                        Ok(s) => ui.sheet.set(Sheet::Reference(s)),
                        Err(e) => ui.message(e),
                    })
                    .gap(px(5.))
                    .child(icon("Eye", 13., MUTED))
                    .child(label("预览发送内容", 11., MUTED)),
                ),
        );
    view()
        .size_full()
        .child(dynamic(move || options(ui, key)))
        .child(dynamic(move || messages(ui, key)))
        .child(dock)
}

#[derive(Default, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct AgentPrefs {
    disabled: std::collections::HashSet<String>,
    permission: String,
    choices: std::collections::HashMap<String, (Option<String>, Option<String>)>,
}
const MODES: [(&str, &str); 4] = [
    ("review", "仅发送引用和问题，采纳后才更新草稿。"),
    (
        "supervised",
        "在项目中工作，按 CLI 要求确认文件改动和命令。",
    ),
    ("edits", "直接修改项目文件。其他操作可能需要确认。"),
    ("auto", "由助手审核操作，必要时再向你询问。"),
];
impl crate::model::Preferences {
    pub fn agents_default(&self) -> bool {
        self.provider == "codex"
            && self.agents.disabled.is_empty()
            && self.agents.choices.is_empty()
            && self.permission_index() == 0
    }
    fn permission_index(&self) -> usize {
        MODES
            .iter()
            .position(|(key, _)| *key == self.agents.permission)
            .unwrap_or(0)
    }
    fn enabled(&self, p: Provider) -> bool {
        !self.agents.disabled.contains(p.name())
    }
    fn primary(&self) -> Option<Provider> {
        let enabled = || {
            PROVIDERS
                .into_iter()
                .map(|(p, _)| p)
                .filter(|p| self.enabled(*p))
        };
        enabled()
            .find(|p| p.name() == self.provider)
            .or_else(|| enabled().next())
    }
    fn new_options(&self, p: Provider, reading: bool) -> Options {
        let (model, effort) = self
            .agents
            .choices
            .get(p.name())
            .cloned()
            .unwrap_or_default();
        let permission = if reading {
            Permission::Review
        } else {
            PERMISSIONS[self.permission_index()].0
        };
        Options {
            model,
            effort,
            permission,
        }
    }
}

impl Ui {
    fn change_agents(self, update: impl FnOnce(&mut crate::model::Preferences)) {
        self.data.with(|m| {
            update(&mut m.prefs);
            let primary = m.prefs.primary();
            m.prefs.provider = primary.map_or("", |p| p.name()).to_string();
            for ((_, reading), chat) in &mut m.chats {
                // A running CLI keeps its stop button, recipient and permissions.
                if chat.job.is_some() {
                    continue;
                }
                if let Some(p) = primary
                    && (!m.prefs.enabled(chat.provider) || chat.turns.is_empty())
                {
                    let next = if chat.draft.is_empty() || !m.prefs.enabled(chat.provider) {
                        p
                    } else {
                        chat.provider
                    };
                    let changed = next != chat.provider;
                    if changed {
                        chat.reset();
                        chat.provider = next;
                    }
                    let defaults = m.prefs.new_options(next, *reading);
                    if changed || chat.draft.is_empty() {
                        chat.options = defaults
                    } else if *reading {
                        chat.options.permission = Permission::Review;
                    }
                }
            }
        });
        self.agent_version.update(|v| *v += 1);
        self.updated();
        self.persist();
    }
    pub fn reset_agents(self) {
        self.change_agents(|p| {
            p.agents = AgentPrefs::default();
            p.provider = "codex".into()
        });
    }
    pub fn toggle_agent(self, provider: Provider) {
        self.change_agents(|prefs| {
            if !prefs.agents.disabled.remove(provider.name()) {
                prefs.agents.disabled.insert(provider.name().into());
            }
        })
    }
    pub fn set_default_agent(self, provider: Provider) {
        self.change_agents(|prefs| {
            if prefs.enabled(provider) {
                prefs.provider = provider.name().into()
            }
        })
    }
    pub fn set_default_permission(self, index: usize) {
        let Some((key, _)) = MODES.get(index) else {
            return;
        };
        self.change_agents(|prefs| prefs.agents.permission = key.to_string())
    }
    fn choose_program(self, p: Provider, reset: bool) {
        self.task(async move {
            let path = if reset {
                None
            } else {
                let Some(path) = file_dialog()
                    .title("选择可信的可执行文件")
                    .button_label("信任并使用")
                    .open_file()
                    .await?
                else {
                    return Ok(());
                };
                Some(path)
            };
            let before = agent::local_agents(&crate::app_dir())?;
            let after = agent::choose_agent(&crate::app_dir(), path, p, reset)?;
            if before[p.name()]["path"] != after[p.name()]["path"] {
                self.change_agents(|prefs| {
                    prefs.agents.choices.remove(p.name());
                });
                self.data.with(|m| {
                    for chat in m
                        .chats
                        .values_mut()
                        .filter(|c| c.provider == p && c.job.is_none())
                    {
                        chat.options.model = None;
                        chat.options.effort = None;
                    }
                });
            } else {
                self.agent_version.update(|v| *v += 1);
            }
            self.updated();
            Ok(())
        })
    }
}
fn settings_link(name: &str, pic: Option<&'static str>, run: impl Fn() + 'static) -> View {
    btn(run)
        .h(px(26.))
        .gap(px(6.))
        .when_some(pic, |v, i| v.child(icon(i, 14., PURPLE)))
        .child(label(name, 12., PURPLE))
}
fn provider_row(ui: Ui, p: Provider, title: &'static str, info: &Value) -> View {
    let (enabled, default) = ui
        .data
        .with(|m| (m.prefs.enabled(p), m.prefs.primary() == Some(p)));
    let ready = info["available"] == true;
    let custom = info["custom"] == true;
    let path = info["path"].as_str().unwrap_or("选择本机可执行文件");
    let name = p.name();
    let (symbol, tint) = if p == Provider::Claude {
        ("Asterisk", AdaptiveColor::rgb(0xce663f, 0xf09162))
    } else {
        ("Codex", BODY)
    };
    let head = row()
        .h(px(30.))
        .gap(px(9.))
        .child(icon(symbol, 19., tint))
        .child(label(title, 15., BODY).font_weight(FontWeight::SEMIBOLD))
        .child(label(
            if ready { "已安装" } else { "未找到" },
            12.,
            if ready {
                AdaptiveColor::rgb(0x29947b, 0x79d9bc)
            } else {
                MUTED
            },
        ))
        .child(view().flex_1())
        .when(enabled, |v| {
            v.child(
                settings_link(
                    if default {
                        "默认助手"
                    } else {
                        "设为默认"
                    },
                    default.then_some("Check"),
                    move || {
                        if !default {
                            ui.set_default_agent(p)
                        }
                    },
                )
                .test_id(&format!("primary-{name}"))
                .px(px(10.))
                .h(px(30.))
                .when(default, |s| s.bg(TINT)),
            )
        })
        .child(
            crate::preferences::switch(&format!("启用 {title}"), enabled, move || {
                ui.toggle_agent(p)
            })
            .w(px(38.))
            .h(px(22.)),
        );
    view()
        .pt(px(14.))
        .pb(px(9.))
        .border_b_1()
        .border_color(EDGE)
        .child(head)
        .when(enabled, |v| {
            v.child(
                row()
                    .h(px(26.))
                    .mt(px(3.5))
                    .pl(px(28.))
                    .gap(px(10.))
                    .child(
                        label(path, 12., MUTED)
                            .font_family("Menlo")
                            .flex_1()
                            .truncate(),
                    )
                    .when(custom, |s| {
                        s.child(
                            settings_link("自动检测", None, move || ui.choose_program(p, true))
                                .test_id(&format!("auto-{name}")),
                        )
                    })
                    .child(
                        settings_link("选择程序", Some("FolderOpen"), move || {
                            ui.choose_program(p, false)
                        })
                        .test_id(&format!("program-{name}")),
                    ),
            )
        })
}
fn permission_picker(ui: Ui, index: usize) -> View {
    btn(move || {
        let choices = MODES
            .iter()
            .enumerate()
            .map(|(i, _)| {
                Item::new(PERMISSIONS[i].1)
                    .checked(i == index)
                    .on_select(move || ui.set_default_permission(i))
            })
            .collect();
        drop(popup_menu(choices))
    })
    .test_id("default-permission")
    .label("新对话权限")
    .w(px(118.))
    .h(px(32.))
    .rounded(px(7.))
    .bg(SOFT)
    .pl(px(14.))
    .pr(px(2.))
    .child(label(PERMISSIONS[index].1, 13., TEXT).flex_1())
    .child(icon("ChevronDown", 14., TEXT))
}
pub fn settings(ui: Ui) -> View {
    use crate::preferences::{hint, section_title};
    let detect = signal(0u32);
    let programs = computed(move || {
        detect.get();
        ui.agent_version.get();
        agent::local_agents(&crate::app_dir())
    });
    let heading = row()
        .h(px(30.8))
        .child(section_title("Agent 接入").flex_1())
        .child(
            settings_link("重新检测", Some("RefreshCw"), move || {
                detect.update(|v| *v += 1)
            })
            .test_id("agent-detect"),
        );
    view()
        .child(heading)
        .child(
            hint("选择在侧栏中可用的本机助手。登录和计费由各自的 CLI 管理。")
                .text_color(MUTED)
                .mt(px(7.))
                .mb(px(6.)),
        )
        .child(dynamic(move || {
            ui.agent_version.get();
            let result = programs.get();
            let programs = result.as_ref().unwrap_or(&Value::Null);
            let index = ui.data.with(|m| m.prefs.permission_index());
            let description = format!(
                "{} 模型和思考强度在对话框中选择，按助手记住上次选择。完全访问仅在当前对话中开启。",
                MODES[index].1
            );
            view()
                .children(PROVIDERS.map(|(p, name)| provider_row(ui, p, name, &programs[p.name()])))
                .when_some(result.err(), |v, error| {
                    v.child(hint(error).text_color(WARN))
                })
                .child(
                    row()
                        .h(px(59.))
                        .child(label("新对话权限", 15., BODY).flex_1())
                        .child(permission_picker(ui, index)),
                )
                .child(hint(description).text_color(MUTED).mt(px(1.6)))
        }))
}

impl Ui {
    pub fn prepare_prompt(self, name: &str) {
        self.ask_agent();
        if let Some(key) = self.chat_key() {
            let selected = self.thread(key, |c| c.excerpt.is_some());
            let prompt = self.data.with(|m| m.prefs.commands.prompt(name, selected));
            self.thread(key, |c| {
                c.draft = prompt;
                c.mode = if key.1 || c.options.permission.direct() {
                    "提问"
                } else {
                    match name {
                        "润色文字" => "改写",
                        "继续写作" => "续写",
                        _ => "提问",
                    }
                };
            });
            self.updated()
        }
    }
}

#[cfg(test)]
mod preference_tests {
    use super::*;
    use crate::model::Preferences;
    #[test]
    fn assistant_selection_and_permissions_survive_restart() {
        let mut prefs = Preferences {
            provider: "claude".into(),
            ..Default::default()
        };
        prefs.agents.permission = "supervised".into();
        prefs
            .agents
            .choices
            .insert("claude".into(), (Some("model".into()), Some("high".into())));
        let mut prefs: Preferences =
            serde_json::from_slice(&serde_json::to_vec(&prefs).unwrap()).unwrap();
        let normal = Chat::new(&prefs, false);
        assert!(normal.provider == Provider::Claude);
        assert_eq!(normal.options.model.as_deref(), Some("model"));
        assert_eq!(normal.options.effort.as_deref(), Some("high"));
        assert!(normal.options.permission == Permission::Supervised);
        assert!(Chat::new(&prefs, true).options.permission == Permission::Review);
        prefs.agents.disabled.insert("claude".into());
        let other = Chat::new(&prefs, false);
        assert!(other.provider == Provider::Codex);
        assert!(other.options.model.is_none() && other.options.effort.is_none());
        prefs.agents.disabled.insert("codex".into());
        assert!(prefs.primary().is_none());
        prefs.agents.permission = "full".into();
        assert!(Chat::new(&prefs, false).options.permission == Permission::Review);
    }
}
