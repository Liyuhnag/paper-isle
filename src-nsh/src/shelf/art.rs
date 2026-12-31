use super::{Entry, Format, catalog};
use crate::{files, ui::*};
use nsh_core::{element::ImageSrc, prelude::*};
use std::fmt::Write;

pub fn cover_height(width: f32) -> f32 {
    (width * 1.445).round()
}

const PALETTE: [(u32, u32); 12] = [
    (0xf3dfd0, 0x573e33),
    (0xf3d099, 0x582c22),
    (0xd2e0cc, 0x233c35),
    (0xe9e1ce, 0x874937),
    (0x204457, 0xfdf2d9),
    (0x8c3427, 0xffefc7),
    (0xe5e1b5, 0x314d36),
    (0xe8ece4, 0x33433f),
    (0x252c49, 0xeee0bc),
    (0x23504a, 0xecead3),
    (0x3e4274, 0xfff6d8),
    (0xe1e9ee, 0x454d5b),
];

fn jacket(i: usize) -> String {
    let mut svg = String::from(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="174" viewBox="0 0 200 174" preserveAspectRatio="none">"##,
    );
    match i {
        1 | 8 => {
            let (walls, shade, window, door) = if i == 1 {
                ("#d87848", "#9d4632", "#593636", "#f5cd89")
            } else {
                ("#555e82", "#393853", "#292842", "#ffc16c")
            };
            let _ = write!(
                svg,
                r##"<circle fill="#fff0b1" cx="135" cy="51" r="32"/><path fill="{walls}" d="M-5 46L61 9l52 39v126H0zM131 77l54-33 30 15v115h-84z"/><path d="M61 9l52 39v126H61zM185 44l30 15v115h-30z" fill="{shade}"/>"##
            );
            for x in [7, 27, 47, 71, 91, 139, 159, 182] {
                for n in 0..4 {
                    let y = if x > 130 { 85 + n * 23 } else { 54 + n * 23 };
                    let fill = if (n + x) % 4 == 0 { door } else { window };
                    let _ = write!(
                        svg,
                        r#"<rect x="{x}" y="{y}" width="8" height="14" fill="{fill}"/>"#
                    );
                }
            }
            svg.push_str(r##"<path d="M0 147l98-21 104 12v38H0z" fill="#253939"/><path d="M105 127l18-2 72 50H16z" fill="#e2a669"/><path d="M75 174l34-46m14 0 24 46" stroke="#563531" fill="none"/>"##);
            if i == 8 {
                svg.push_str(r##"<g transform="translate(98 103)"><rect width="33" height="44" fill="#c54839" rx="5"/><path d="M3 8h27v16H3z" fill="#ffdea1"/><circle fill="#fff6d6" cx="17" cy="34" r="4"/></g>"##)
            }
        }
        3 | 7 => {
            if i == 3 {
                svg.push_str(r##"<g transform="rotate(-16 100 100)"><path fill="#fffcf1" d="M36 62h151v98H36z"/><path d="M36 63l77 64 74-64M36 160l56-50m96 50-55-50" fill="none" stroke="#c8b499"/><circle cx="112" cy="121" r="12" fill="#ab493c"/></g>"##)
            }
            svg.push_str(r##"<g fill="none" stroke="#43573b" stroke-width="1.6"><path d="M5 180Q19 62 130 27M25 116Q9 92 20 54m35 20 67-4M54 177Q86 122 181 63"/></g>"##);
            for (x, y, deg) in [
                (23, 144, -40),
                (34, 110, 60),
                (41, 87, -11),
                (58, 70, 74),
                (76, 54, 6),
                (94, 43, 65),
                (120, 31, 56),
                (118, 70, 80),
                (20, 73, -28),
                (76, 148, 9),
                (98, 124, 90),
                (121, 104, 16),
                (156, 80, 73),
                (175, 68, 32),
            ] {
                let _ = write!(
                    svg,
                    r##"<path transform="translate({x} {y}) rotate({deg})" d="M0 0Q-16-25 3-46Q16-15 0 0" fill="#375842" opacity=".84"/>"##
                );
            }
            svg.push_str(r##"<g fill="#c45e44"><circle cx="91" cy="80" r="5"/><circle cx="81" cy="87" r="4"/><circle cx="47" cy="42" r="6"/><circle cx="58" cy="38" r="4"/></g>"##);
        }
        4 | 10 => {
            svg.push_str(r##"<circle cx="119" cy="64" r="47" fill="#ffdda0"/><path d="M0 89Q36 81 93 88T200 84V180H0" fill="#498691"/><path d="M0 98h25m32 20h94m-83-17h89m-112 31h40m8 17h58m-52-9h73m-149 19h86" stroke="#e8f6db" opacity=".8" fill="none"/><path d="M0 103l38-39 14 25 19 11 8 18 32 8 35 51H0z" fill="#162f40"/>"##);
            if i == 4 {
                svg.push_str(r##"<path d="M31 88l7-62h12l7 62z" fill="#f1e2c4"/><path d="M40 46h14l2 12H36zM33 29l11-10 12 10z" fill="#d26045"/><path fill="#162f40" d="M35 34h18v5H35z"/>"##)
            } else {
                svg.push_str(r##"<path d="M153 96h40l-7 5h-26zM174 66v29h-17z" fill="#232945"/>"##)
            }
        }
        _ => {
            let palette = match i {
                0 => ["#eb947a", "#dcb0a0", "#b07a76", "#814858", "#573c45"],
                5 => ["#f7ba72", "#bf6247", "#87352c", "#61282e", "#291f2b"],
                9 => ["#d2d292", "#649486", "#3d8270", "#25564b", "#0d3733"],
                11 => ["#fffdf6", "#b9cad3", "#7f96a5", "#527182", "#304953"],
                _ => ["#d68e5e", "#92afa4", "#598579", "#30615d", "#163c3b"],
            };
            let _ = write!(
                svg,
                r#"<circle cx="{}" cy="51" r="32" fill="{}"/>"#,
                if i.is_multiple_of(2) { 137 } else { 60 },
                palette[0]
            );
            for (n, tone) in palette.iter().enumerate().skip(1) {
                let k = (i + n) * 17;
                let mut path = String::from("M0 180");
                for x in (0..=204).step_by(3) {
                    let u = (x + k) as f32;
                    let y = 54.
                        + n as f32 * 27.
                        + (u / 32.).sin() * 19.
                        + (u / 13.).cos() * 6.
                        + (u * 5.7).sin() * 2.;
                    let _ = write!(path, "L{x} {y:.1}");
                }
                let _ = write!(svg, r#"<path fill="{}" d="{path}V180Z"/>"#, tone);
            }
            if matches!(i, 2 | 6 | 9) {
                for x in (6..200).step_by(10) {
                    let y = 72 + (x * 37) % 61;
                    let _ = write!(
                        svg,
                        r#"<path fill="{}" d="M{x} {y}l-6 26 4-3-7 19 4-2-7 22h24l-8-23 5 3-7-19 4 4z"/>"#,
                        palette[4]
                    );
                }
            }
            svg.push_str(r##"<path stroke="#3d4940" d="M41 39q7-2 10 4 3-7 9-7m5-14q4-1 8 4 2-5 8-6m-5 22q4-1 7 3 3-5 8-5" stroke-width="1.4" fill="none"/>"##);
        }
    }
    svg.push_str("</svg>");
    svg
}

// Local text documents show a small first-page excerpt. Only read a bounded
// prefix of the shelf copy, and keep file access off the UI thread.
fn first_page(entry: &Entry, width: f32) -> View {
    let document = entry.clone();
    let title = signal(entry.title.clone());
    let body = signal(String::new());
    spawn(async move {
        let loaded = crate::runtime()
            .spawn_blocking(move || {
                use std::{io::Read, os::unix::fs::OpenOptionsExt};
                let folder = document.folder(&crate::app_dir()).ok()?;
                let path = files::resolve(&folder, document.format.filename(), false).ok()?;
                let input = std::fs::OpenOptions::new()
                    .read(true)
                    .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                    .open(path)
                    .ok()?;
                if !input.metadata().ok()?.is_file() {
                    return None;
                }
                let mut bytes = Vec::new();
                input.take(2048).read_to_end(&mut bytes).ok()?;
                let raw = String::from_utf8_lossy(&bytes);
                let mut text = raw.trim_start_matches('\u{feff}').trim();
                let mut heading = document.title;
                if document.format == Format::Markdown
                    && let Some((h, rest)) =
                        text.strip_prefix("# ").and_then(|t| t.split_once('\n'))
                {
                    heading = h.trim().to_string();
                    text = rest.trim_start();
                }
                Some((
                    heading,
                    crate::book::plain_text(text, document.format == Format::Text),
                ))
            })
            .await;
        if let Ok(Some((heading, excerpt))) = loaded {
            title.set(heading);
            body.set(excerpt)
        }
    });
    let print = AdaptiveColor::rgb(0x2c323b, 0x2c323b);
    view()
        .size_full()
        .bg(white())
        .px(px(width * 0.1))
        .pt(px(width * 0.14))
        .child(
            text(move || title.get())
                .text_color(print)
                .text_size(px(width * 0.058))
                .font_weight(FontWeight::SEMIBOLD)
                .line_height(px(width * 0.086))
                .number_of_lines(2)
                .mb(px(width * 0.065)),
        )
        .child(
            text(move || body.get())
                .text_color(print)
                .text_size(px(width * 0.037))
                .line_height(px(width * 0.063))
                .number_of_lines(16),
        )
}

pub fn cover(entry: &Entry, width: f32) -> View {
    let work = catalog::find(&entry.id);
    let design = work.map_or_else(
        || {
            let group = match entry.format {
                Format::Text => [2, 6, 9],
                Format::Markdown => [4, 10, 11],
                Format::Pdf => [1, 5, 8],
                Format::Epub => [3, 7, 0],
            };
            group[entry.id.bytes().take(6).map(usize::from).sum::<usize>() % 3]
        },
        |w| w.design,
    );
    let height = cover_height(width);
    let (bg, fg) = PALETTE[design];
    let ink = AdaptiveColor::rgb(fg, fg);
    let artwork = entry.cover.as_ref().and_then(|name| {
        if !name.starts_with("illustration-") || !files::component(name) {
            return None;
        }
        let path = files::resolve(&entry.folder(&crate::app_dir()).ok()?, name, false).ok()?;
        reqwest::Url::from_file_path(path)
            .ok()
            .map(|u| u.to_string())
    });
    let mut panel = view()
        .w(px(width))
        .h(px(height))
        .bg(rgb(bg))
        .overflow_hidden()
        .pointer_events(PointerEvents::None);
    if let Some(url) = artwork {
        panel = panel
            .bg(PAPER)
            .child(image(url).size_full().object_fit(ResizeMode::Cover));
    } else if work.is_none() && matches!(entry.format, Format::Text | Format::Markdown) {
        panel = panel.child(first_page(entry, width));
    } else {
        let size = width
            * match entry.title.chars().count() {
                0..=5 => 0.142,
                6 => 0.124,
                7 => 0.108,
                _ => 0.103,
            };
        let art = ImageSrc::svg_markup(&jacket(design));
        panel = panel
            .child(
                view()
                    .absolute()
                    .bottom(px(0.))
                    .w_full()
                    .h(px(width * 0.86))
                    .child(image(art).size_full().object_fit(ResizeMode::Stretch)),
            )
            .child(
                view()
                    .mt(px(width
                        * if entry.title.chars().count() > 7 {
                            0.12
                        } else {
                            0.17
                        }))
                    .mx(px(width * 0.075))
                    .gap(px(width * 0.051))
                    .child(
                        label(&entry.title, size, ink)
                            .font_family("Songti SC")
                            .font_weight(FontWeight::BOLD)
                            .text_center()
                            .number_of_lines(2)
                            .line_height(px(size * 1.23)),
                    )
                    .child(
                        label(
                            if let Some(work) = work {
                                work.entry.author.as_str()
                            } else {
                                entry.format.label()
                            },
                            (width * 0.066).max(10.),
                            ink.opacity(0.8),
                        )
                        .letter_spacing(px(width * 0.01))
                        .text_center()
                        .truncate(),
                    ),
            );
    }
    view().shadow_md().flex_none().child(
        panel
            .child(
                view()
                    .absolute()
                    .top(px(0.))
                    .bottom(px(0.))
                    .left(px(0.))
                    .w(px(width * 0.026))
                    .bg(rgb(0x100c20).opacity(0.065)),
            )
            .child(
                view()
                    .absolute()
                    .top(px(0.))
                    .bottom(px(0.))
                    .left(px(width * 0.031))
                    .w(px(1.))
                    .bg(white().opacity(0.34)),
            ),
    )
}
