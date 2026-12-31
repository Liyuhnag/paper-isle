use super::{Draft, Session};
use crate::{
    model::{filename, markdown},
    preferences::{hint, section_title},
    runtime,
    ui::*,
    workspace::Ui,
};
use nsh_core::{element::ImageSrc, prelude::*};
use qrcode::{QrCode, render::svg};
use serde_json::Value;
use std::time::Duration;

#[derive(Clone, Copy)]
struct Panel {
    ui: Ui,
    status: Signal<Value>,
    seconds: Signal<u64>,
    error: Signal<String>,
}

impl Panel {
    fn refresh(self) {
        let mut status = self.ui.services().phone.current().lock().unwrap().status();
        // Keep the QR code and focused controls in place while the clock ticks.
        let seconds = status["seconds"].take().as_u64().unwrap_or_default();
        if seconds != self.seconds.get_untracked() {
            self.seconds.set(seconds);
        }
        if status != self.status.get_untracked() {
            self.status.set(status);
        }
    }

    fn change(self, op: impl FnOnce(&mut Session) -> Result<(), String>) {
        let session = self.ui.services().phone.current();
        let result = op(&mut session.lock().unwrap());
        self.error.set(result.err().unwrap_or_default());
        self.refresh();
    }

    fn stop(self) {
        self.ui.services().phone.stop();
        self.error.set(String::new());
        self.refresh();
    }

    fn start(self) {
        let services = self.ui.services();
        self.error.set(String::new());
        spawn(async move {
            let result = runtime()
                .spawn(async move { services.phone.start().await })
                .await;
            if let Err(error) = result.unwrap_or_else(|_| Err("无法启动 iPhone 配对。".into()))
            {
                self.error.set(error);
            }
            self.refresh();
        });
    }

    fn countdown(self) -> Text {
        text(move || {
            let s = self.seconds.get();
            format!("{}:{:02} 后失效", s / 60, s % 60)
        })
        .text_size(px(13.))
        .text_color(MUTED)
    }

    fn invitation(self, code: String) -> View {
        let mut invite = row().gap(px(18.));
        if let Ok(qr) = QrCode::new(code.as_bytes()) {
            let svg = qr.render::<svg::Color>().quiet_zone(true).build();
            let width = (qr.width() + 8) as f32;
            let side = width * (180. / width).floor();
            invite = invite.child(image(ImageSrc::svg_markup(&svg)).size(px(side)).flex_none());
        }
        invite.child(
            view()
                .flex_1()
                .gap(px(9.))
                .child(label("用 iPhone 上的纸屿扫码", 15., INK))
                .child(hint("也可以粘贴完整连接码"))
                .child(label(&code, 14., INK).font_family("Menlo").selectable(true))
                .child(self.countdown())
                .child(
                    row()
                        .child(action("复制连接码", move || {
                            let code = code.clone();
                            let ui = self.ui;
                            ui.task(async move {
                                if matches!(set_clipboard_text(code).await, ClipboardWrite::Failed)
                                {
                                    return Err("复制失败，请手动选择连接码。".into());
                                }
                                ui.message("已复制连接码");
                                Ok(())
                            });
                        }))
                        .child(action("取消连接", move || self.stop()).test_id("phone-cancel")),
                ),
        )
    }

    fn paired(self, status: &Value) -> View {
        let online = status["online"] == true;
        let mut pane = view().gap(px(10.)).child(
            row()
                .child(label(
                    if online {
                        "iPhone 已连接"
                    } else {
                        "已配对，等待 iPhone 上线"
                    },
                    15.,
                    INK,
                ))
                .child(action("撤销配对", move || self.stop()).test_id("phone-stop")),
        );
        if let Some(title) = status["title"].as_str() {
            pane = pane.child(
                row()
                    .child(
                        label(format!("已分享《{title}》"), 14., TEXT)
                            .flex_1()
                            .truncate(),
                    )
                    .child(
                        action("停止分享", move || self.change(|s| s.share(None)))
                            .test_id("phone-unshare"),
                    ),
            );
        }
        let ui = self.ui;
        ui.file.get();
        let doc = ui.data.with(|m| {
            let path = m.path();
            m.doc()
                .filter(|_| markdown(path))
                .map(|d| (d.id, filename(path).to_owned()))
        });
        if let Some((id, title)) = doc {
            pane = pane.child(hint(format!("只发送《{title}》当前的 Markdown 文本，包含未保存的修改。再次分享会替换上一份。")))
                .child(row().child(primary("分享当前文稿", move || {
                    self.change(|s| {
                        // Read the draft at click time. Never send another document after a watcher update.
                        let draft = ui.data.with(|m| {
                            let doc = m.doc()?;
                            (doc.id == id && filename(m.path()) == title).then(|| Draft {
                                title: title.clone(), text: doc.text.clone()
                            })
                        }).ok_or("当前文稿已变化，请重新选择。")?;
                        s.share(Some(draft))
                    })
                }).test_id("phone-share")));
        } else {
            pane = pane.child(hint("打开 Markdown 文稿后，回到这里分享只读副本。"));
        }
        pane.child(hint(
            "内容经 Cloudflare 转发。退出应用会断开连接，手机已下载的副本可离线阅读。",
        ))
    }

    fn controls(self) -> View {
        let status = self.status.get();
        match status["phase"].as_str() {
            Some("starting") => row()
                .child(hint("正在验证 Cloudflare 连接，可能需要一两分钟…"))
                .child(action("取消连接", move || self.stop())),
            Some("invite") => self.invitation(status["code"].as_str().unwrap_or_default().into()),
            Some("confirm") => {
                let check = status["check"].as_str().unwrap_or_default().to_owned();
                view().gap(px(10.))
                    .child(hint("请确认 iPhone 上的四位数字与下方一致。"))
                    .child(row()
                        .child(label(&check, 22., INK).font_family("Menlo"))
                        .child(primary("确认配对", move || self.change(|s| s.approve(&check))).test_id("phone-approve"))
                        .child(action("拒绝", move || self.stop()))
                        .child(self.countdown()))
            }
            Some("paired") => self.paired(&status),
            _ => view().gap(px(10.))
                .child(hint("通过 Cloudflare 临时隧道将选中的文稿发送到 iPhone。生成连接码后仍需在 Mac 上确认配对。"))
                .child(row().child(primary("生成连接码", move || self.start()).test_id("phone-start")))
                .when(status["message"] != "", |v| v.child(hint(status["message"].as_str().unwrap_or_default()))),
        }
    }
}

pub fn section(ui: Ui) -> View {
    let panel = Panel {
        ui,
        status: signal(Value::Null),
        seconds: signal(0),
        error: signal(String::new()),
    };
    panel.refresh();
    set_interval(Duration::from_secs(1), move || panel.refresh());
    view()
        .gap(px(12.))
        .child(section_title("连接 iPhone"))
        .child(dynamic(move || panel.controls()))
        .child(dynamic(move || {
            let message = panel.error.get();
            (!message.is_empty()).then(|| hint(message))
        }))
}
