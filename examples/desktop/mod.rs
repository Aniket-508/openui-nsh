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
    let theme = r##"{
        "cssVars": {
            "light": {
                "primary": "#115e59", "primary-foreground": "#ffffff",
                "sidebar": "#f5f8f8", "muted": "#edf2f2",
                "chart-1": "#0d9488", "chart-2": "#2563eb", "chart-3": "#c2410c",
                "chart-4": "#7c3aed", "chart-5": "#be185d"
            },
            "dark": {
                "primary": "#5eead4", "primary-foreground": "#102322",
                "background": "#10191d", "card": "#1c292e", "sidebar": "#142125",
                "chart-1": "#5eead4", "chart-2": "#93c5fd", "chart-3": "#fdba74",
                "chart-4": "#c4b5fd", "chart-5": "#f9a8d4"
            }
        }
    }"##;
    platform::Root::of::<App>().tokens(nsh_base::tokens_of(Some(theme)).unwrap())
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
