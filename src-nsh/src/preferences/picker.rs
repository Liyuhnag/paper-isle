// Appearance options are part of the settings surface so that we can render
// the actual typefaces and palette colors, including in dark mode.
use super::{FONTS, THEMES, apply_theme, export_theme, font_options};
use crate::{ui::*, workspace::Ui};
use nsh_core::prelude::*;
use serde_json::Value;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq)]
pub enum Picker {
    Font,
    Theme,
}

impl Picker {
    fn id(self) -> &'static str {
        match self {
            Self::Font => "font",
            Self::Theme => "theme",
        }
    }

    fn open(self, ui: Ui, anchor: ElementRef) {
        ui.task(async move {
            if self == Self::Font {
                // Register for the samples without changing the current document.
                ui.wenkai().await?;
                if crate::app_dir().join("imported.font").is_file() {
                    let _ = ui.imported_font().await;
                }
            }
            if let Some(bounds) = anchor.measure().await
                && ui.settings.get_untracked()
                && ui.sheet.get_untracked() == Sheet::None
            {
                ui.sheet.set(Sheet::Appearance(
                    self,
                    bounds.page.x.0 + bounds.frame.size.width.0,
                    bounds.page.y.0,
                ));
            }
            Ok(())
        });
    }

    pub fn trigger(self, ui: Ui, name: &str) -> View {
        let anchor = element_ref();
        let active = move || matches!(ui.sheet.get(), Sheet::Appearance(kind, ..) if kind == self);
        btn(move || self.open(ui, anchor))
            .element_ref(&anchor)
            .test_id(&format!("{}-picker", self.id()))
            .label(format!(
                "{}，{}",
                if self == Self::Font {
                    "正文字体"
                } else {
                    "排版主题"
                },
                name
            ))
            .w(px(198.))
            .h(px(36.))
            .rounded(px(9.))
            .gap(px(9.))
            .px(px(12.))
            .border_1()
            .border_color(EDGE)
            .bg(SOFT)
            .hover(|s| s.bg(HOVER).border_color(RULE))
            .style_when(active, |s| s.bg(PAPER).border_color(ACCENT))
            .child(
                label(name, 14., if self == Self::Font { PURPLE } else { INK })
                    .flex_1()
                    .truncate()
                    .when(self == Self::Font, |v| {
                        v.font_family(ui.font.get()).text_size(px(16.))
                    }),
            )
            .child(icon("ChevronDown", 15., ICON).style_when(active, |v| v.rotate(deg(180.))))
    }
}

#[derive(Clone)]
enum Choice {
    Font(String, String),
    Theme(usize),
    CustomTheme(String),
    Export,
}

impl Choice {
    fn name(&self) -> &str {
        match self {
            Self::Font(name, _) | Self::CustomTheme(name) => name,
            Self::Theme(i) => THEMES[*i],
            Self::Export => "导出当前主题…",
        }
    }

    fn apply(&self, ui: Ui) {
        ui.sheet.set(Sheet::None);
        match self {
            Self::Font(_, family) => {
                ui.data.with(|m| m.prefs.family = family.clone());
                ui.set_font(family.is_empty());
            }
            Self::Theme(i) => apply_theme(ui, *i, Value::Null),
            Self::CustomTheme(_) => {}
            Self::Export => export_theme(ui),
        }
    }

    fn row(
        &self,
        ui: Ui,
        kind: Picker,
        i: usize,
        selected: bool,
        focus: Signal<usize>,
        height: f32,
    ) -> View {
        let choice = self.clone();
        let mut item = btn(move || choice.apply(ui))
            .test_id(&format!("{}-option-{}", kind.id(), i))
            .label(self.name().to_owned())
            .justify_start()
            .w_full()
            .h(px(height))
            .px(px(12.))
            .gap(px(12.))
            .rounded(px(8.))
            .hover(|s| s.bg(SOFT))
            .on_mouse_enter(move |_: &MouseEvent| focus.set(i))
            .when(selected, |v| v.bg(TINT).hover(|s| s.bg(WASH)))
            .style_when(
                move || focus.get() == i,
                move |s| s.bg(if selected { WASH } else { HOVER }),
            );
        let ink = if selected { PURPLE } else { INK };
        match self {
            Self::Font(_, family) => {
                let preview = if family.is_empty() {
                    ui.wenkai_family
                        .get()
                        .unwrap_or_else(|| "LXGW WenKai".to_owned())
                } else {
                    family.clone()
                };
                item = item
                    .child(
                        label(self.name(), 13.5, ink)
                            .font_weight(FontWeight::MEDIUM)
                            .w(px(82.))
                            .truncate(),
                    )
                    .child(
                        label("明月松间照", 18., if selected { PURPLE } else { BODY })
                            .font_family(preview)
                            .line_height(px(27.))
                            .flex_1()
                            .truncate(),
                    );
            }
            Self::Theme(_) | Self::CustomTheme(_) => {
                let colors = match self {
                    Self::Theme(0) => {
                        [0x7553ca, 0xb8a9eb, 0xf0ebff].map(|hex| Hsla::from(rgb(hex)))
                    }
                    Self::Theme(1) => {
                        [0x393b45, 0x9295a3, 0xeeeef2].map(|hex| Hsla::from(rgb(hex)))
                    }
                    Self::Theme(2) => {
                        [0x6551d7, 0xbac2d4, 0xf5f6fa].map(|hex| Hsla::from(rgb(hex)))
                    }
                    Self::Theme(3) => {
                        [0x916041, 0xd2ad88, 0xf9efd9].map(|hex| Hsla::from(rgb(hex)))
                    }
                    _ => {
                        let custom = ui.custom.get();
                        let mode = if ui.night.get() { "dark" } else { "light" };
                        ["accent", "text", "paper"].map(|key| {
                            custom[mode][key]
                                .as_str()
                                .or_else(|| custom["light"][key].as_str())
                                .and_then(|hex| Hsla::parse_hex(hex).ok())
                                .unwrap_or_else(|| color(MUTED))
                        })
                    }
                };
                item =
                    item.child(label(self.name(), 14., ink).flex_1().truncate())
                        .child(row().gap(px(3.)).children(
                            colors.map(|tone| view().size(px(14.)).rounded_full().bg(tone)),
                        ));
            }
            Self::Export => {
                return item
                    .gap(px(9.))
                    .child(icon("Download", 15., ICON))
                    .child(label(self.name(), 13., TEXT));
            }
        }
        item.child(
            view()
                .size(px(18.))
                .items_center()
                .justify_center()
                .when(selected, |v| {
                    v.rounded_full().bg(ACCENT).child(icon(
                        "CheckBold",
                        12.,
                        AdaptiveColor::rgb(0xffffff, 0x282336),
                    ))
                }),
        )
    }
}

pub fn menu(ui: Ui, kind: Picker, right: f32, top: f32) -> View {
    let (choices, selected) = match kind {
        Picker::Font => {
            let mut choices = font_options(crate::text_host::installed_fonts())
                .into_iter()
                .map(|(name, family)| Choice::Font(name.into(), family.into()))
                .collect::<Vec<_>>();
            if let Some(family) = ui.imported_family.get()
                && !FONTS.iter().any(|(_, f)| *f == family)
            {
                choices.push(Choice::Font(family.clone(), family));
            }
            let current = ui.font.get();
            let selected = if ui.data.with(|m| m.prefs.wenkai) {
                0
            } else {
                choices
                    .iter()
                    .position(|c| matches!(c, Choice::Font(_, family) if current == *family))
                    .unwrap_or(1)
            };
            (choices, selected)
        }
        Picker::Theme => {
            let mut choices = (0..THEMES.len()).map(Choice::Theme).collect::<Vec<_>>();
            let selected = if let Some(name) = ui.custom.get()["name"].as_str() {
                choices.push(Choice::CustomTheme(name.to_owned()));
                choices.len() - 1
            } else {
                ui.theme.get()
            };
            choices.push(Choice::Export);
            (choices, selected)
        }
    };
    let count = choices.len();
    let focus = signal(selected);
    for (key, step) in [("up", count - 1), ("down", 1)] {
        on_key(key, move |_| focus.update(|i| *i = (*i + step) % count));
    }
    let choices = Rc::new(choices);
    let actions = choices.clone();
    on_key("enter", move |_| actions[focus.get_untracked()].apply(ui));

    // Align the menu with the whole trigger, including near a window edge.
    let width = if kind == Picker::Font { 278. } else { 214. };
    let win = window();
    let below = top + 36. + 6.;
    let above = top - 6.;
    let room = (win.height.0 - below).max(above) - 8.;
    let fixed = 14. + (count - 1) as f32 * 2. + if kind == Picker::Theme { 7. } else { 0. };
    let row_height =
        ((room - fixed) / count as f32).clamp(30., if kind == Picker::Font { 46. } else { 39. });
    let height = row_height * count as f32 + fixed;
    let y = if below + height <= win.height.0 - 8. {
        below
    } else {
        above - height
    };
    let mut menu = view()
        .absolute()
        .top(px(y.max(8.)))
        .left(px(
            (right - width).clamp(8., (win.width.0 - width - 8.).max(8.))
        ))
        .test_id(&format!("{}-menu", kind.id()))
        .w(px(width))
        .p(px(6.))
        .gap(px(2.))
        .rounded(px(14.))
        .bg(PAPER)
        .border_1()
        .border_color(RULE)
        .shadow_lg();
    for (i, choice) in choices.iter().enumerate() {
        if matches!(choice, Choice::Export) {
            menu = menu.child(view().h(px(1.)).bg(EDGE).mx(px(7.)).my(px(2.)));
        }
        menu = menu.child(choice.row(ui, kind, i, i == selected, focus, row_height));
    }
    menu
}
