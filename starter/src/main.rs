//! A standalone NSH app: one OpenUI response with a custom `Badge` component.
use nsh_core::{element::desktop, prelude::*};
#[cfg(target_os = "linux")]
use nsh_platform_linux as platform;
#[cfg(target_os = "macos")]
use nsh_platform_macos as platform;
#[cfg(target_os = "windows")]
use nsh_platform_windows as platform;
use openui_nsh::{
    ComponentDef, Library, Param, Renderer, Type,
    nsh_base::{self, theme},
    render,
};

const TITLE: &str = "Build status";

/// What the model would send. `@Set` changes local state; `@ToAssistant` reaches the host.
const RESPONSE: &str = r#"root = Stack([status, start, notify])
$status = "Ready"
status = Badge($status)
start = Button("Start build", @Set($status, "Running"))
notify = Button("Report status", @ToAssistant($status))"#;

fn library() -> Library {
    let mut library = Library::default();
    library
        .register(
            ComponentDef::new("Badge", "Show the current build status")
                .param(Param::required("label", Type::String)),
            |props| {
                text(format!("Build: {}", props.string("label")))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(|| theme().foreground)
            },
        )
        .expect("valid Badge schema");
    library
}

fn content() -> impl IntoElement {
    let ui = Renderer::new(library());
    ui.set_source(RESPONSE);
    let last = signal(String::new());
    effect(move || {
        for event in ui.drain_events() {
            println!("{}: {}", event.kind, event.human_friendly_message);
            last.set(format!("{}: {}", event.kind, event.human_friendly_message));
        }
    });
    view()
        .flex_1()
        .gap_4()
        .p_5()
        .bg(|| theme().background)
        .child(render(ui))
        .child(
            text(move || last.get())
                .text_sm()
                .text_color(|| theme().muted_foreground),
        )
}

#[component]
fn App() -> impl IntoElement {
    desktop::window()
        .id("main")
        .title(TITLE)
        .default_size(size(px(400.), px(240.)))
        .on_close_press(|_| desktop::quit())
        .content(content)
}

fn root() -> platform::Root {
    platform::Root::of::<App>().tokens(nsh_base::tokens_of(None).expect("default theme"))
}

fn main() -> impl std::process::Termination {
    platform::run_app(
        platform::AppSource::Rust(root()),
        platform::AppOptions {
            title: TITLE.to_owned(),
            app_id: "dev.openui.nsh.starter".to_owned(),
            ..Default::default()
        },
    )
}

#[test]
fn status_reaches_the_host() {
    use nsh_engine::EngineConfig;
    use nsh_testing::Headless;

    let mut session = openui_nsh::RenderSession::new(library());
    assert!(session.replace(RESPONSE));
    assert!(session.diagnostics().is_empty(), "{:?}", session.diagnostics());

    let mut config = EngineConfig::new(root());
    config.viewport = size(px(400.), px(240.));
    let mut app = Headless::start(config).unwrap();
    app.wait_for("Build: Ready").unwrap();
    app.press("Start build").unwrap();
    app.wait_for("Build: Running").unwrap();
    app.press("Report status").unwrap();
    app.wait_for("continue_conversation: Running").unwrap();
}
