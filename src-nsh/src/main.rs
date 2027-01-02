mod agent;
mod assistant;
mod book;
mod command_settings;
mod editor;
mod extensions;
mod files;
mod image_settings;
mod model;
mod pdf;
mod phone;
mod preferences;
mod prose;
mod reader;
mod sheets;
mod shelf;
mod shortcuts;
#[cfg(feature = "smoke")]
mod smoke;
mod storage;
mod table;
mod text_host;
mod ui;
mod watch;
mod workspace;

use nsh_core::{desktop::WindowAttributes, element::desktop, prelude::*};
use nsh_platform_macos as platform;
use std::{path::PathBuf, sync::OnceLock};
use tokio::runtime::Runtime;

const ID: &str = "app.paperisle.editor";

fn runtime() -> &'static Runtime {
    static RUNTIME: OnceLock<Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| Runtime::new().expect("无法启动后台任务"))
}

#[component]
fn App() -> impl IntoElement {
    let mut attrs = WindowAttributes::default();
    attrs.min_size = Some(Some(size(px(760.), px(490.))));
    attrs.close_on_press = Some(false);
    desktop::window()
        .id("main")
        .title("纸屿")
        .default_size(size(px(1280.), px(800.)))
        .attributes(attrs)
        .content(workspace::workspace)
}

#[cfg(not(feature = "smoke"))]
fn app_dir() -> PathBuf {
    // Keep the previous bundle's recent projects and trusted CLI selections.
    PathBuf::from(std::env::var_os("HOME").expect("无法读取用户目录"))
        .join("Library/Application Support")
        .join(ID)
}

#[cfg(feature = "smoke")]
fn app_dir() -> PathBuf {
    smoke::dir()
}

fn main() -> std::process::ExitCode {
    let options = platform::AppOptions {
        title: "纸屿".into(),
        app_id: if cfg!(feature = "smoke") {
            "app.paperisle.smoke"
        } else {
            ID
        }
        .into(),
        size: (1280, 800),
        headless: cfg!(feature = "smoke"),
        keep_size: cfg!(feature = "smoke"),
        ..Default::default()
    };
    pdf::register(&options.components);
    text_host::register(&options.components);
    #[cfg(feature = "smoke")]
    let _temp = smoke::prepare();
    let status = platform::run_app(
        platform::AppSource::Rust(platform::Root::of::<App>()),
        options,
    );
    #[cfg(feature = "smoke")]
    smoke::check();
    status
}
