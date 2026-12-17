use nsh_core::{element::desktop, prelude::*};
#[cfg(target_os = "linux")]
use nsh_platform_linux as platform;
#[cfg(target_os = "macos")]
use nsh_platform_macos as platform;
#[cfg(target_os = "windows")]
use nsh_platform_windows as platform;

const TITLE: &str = "OpenUI · NSH";

#[component]
pub fn App() -> impl IntoElement {
    let (w, h) = super::WINDOW_SIZE;
    desktop::window()
        .id("main")
        .title(TITLE)
        .default_size(size(px(w), px(h)))
        .on_close_press(|_| desktop::quit())
        .content(super::content)
}

pub fn root() -> platform::Root {
    platform::Root::of::<App>().tokens(openui_nsh::theme::tokens())
}

pub fn run() -> impl std::process::Termination {
    let root = root();
    platform::run_app(
        platform::AppSource::Rust(root),
        platform::AppOptions {
            title: TITLE.to_owned(),
            app_id: "dev.openui.nsh.examples".to_owned(),
            ..Default::default()
        },
    )
}
