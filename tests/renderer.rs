use nsh_base::button;
use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use openui_nsh::{RenderSession, Renderer, render};

fn start<C: Component<Props = ()>>() -> Headless {
    let mut config = EngineConfig::new(Root::of::<C>().tokens(nsh_base::tokens_of(None).unwrap()));
    config.viewport = size(px(540.), px(720.));
    let mut app = Headless::start(config).unwrap();
    app.first_render().unwrap();
    app
}

fn from_source(source: &str) -> Renderer {
    let mut session = RenderSession::new();
    session.replace(source);
    Renderer::new(session)
}

#[component]
fn Signup() -> impl IntoElement {
    let r = from_source(include_str!("../examples/signup.oui"));
    let receipt = signal(String::new());
    effect(move || {
        for event in r.drain_events() {
            let form = &event.form_state["signup"];
            receipt.update(|v| {
                v.push_str(&format!(
                    "{}: {} {}",
                    event.human_friendly_message, form["name"]["value"], form["email"]["value"]
                ))
            });
        }
    });
    view().child(render(r)).child(text(move || receipt.get()))
}

#[test]
fn validates_on_press_then_submits_once_from_keyboard() {
    let mut app = start::<Signup>();
    app.press("role:button[Submit]").unwrap();
    app.wait_for("This field is required.").unwrap();
    assert_eq!(app.screen().count("This field is required.").unwrap(), 2);
    app.type_text("label:Name", "Ada").unwrap();
    app.type_text("label:Email", "ada@example.com").unwrap();
    app.submit("label:Email").unwrap();
    app.wait_for("Sign me up: \"Ada\" \"ada@example.com\"")
        .unwrap();
    assert!(!app.shows("This field is required."));
}

#[component]
fn Orders() -> impl IntoElement {
    render(from_source(include_str!("../examples/insights.oui")))
}

#[test]
fn select_changes_chart_and_table_and_preserves_tab() {
    let mut app = start::<Orders>();
    app.wait_for("Orders: 421").unwrap();
    app.wait_for("Day of week").unwrap();
    app.press("All stores").unwrap();
    app.wait_for("East coast").unwrap();
    app.press("East coast").unwrap();
    app.wait_for("Orders: 245").unwrap();
    app.press("role:tab[Table]").unwrap();
    app.wait_for("Mon").unwrap();
    app.wait_for("38").unwrap();
    assert!(!app.shows("Day of week"));
    app.press("East coast").unwrap();
    app.wait_for("All stores").unwrap();
    app.press("All stores").unwrap();
    app.wait_for("72").unwrap();
    assert!(app.shows("Mon"));
}

#[component]
fn Streaming() -> impl IntoElement {
    let mut s = RenderSession::new();
    let stream = s.begin();
    s.push(stream, "root = Stack([intro, q, q, action])\nq = Input(\"query\", \"Search\", null, null, $q)\naction = Button(\"Clear\", @Set($q, \"\"))\n");
    let r = Renderer::new(s);
    view()
        .child(render(r))
        .child(button().child("Finish").on_press(move || {
            r.update(|s| {
                s.push(stream, "intro = TextContent(\"Search for: \" + $q)\n");
                s.finish(stream);
            })
        }))
}

#[test]
fn late_sibling_keeps_both_editors_mounted_and_bound() {
    let mut app = start::<Streaming>();
    let first = "label:query >> nth=0";
    let second = "label:query >> nth=1";
    let left = app.screen().id(first).unwrap();
    let right = app.screen().id(second).unwrap();
    assert_ne!(left, right);
    assert!(!app.screen().enabled("role:button[Clear]").unwrap());
    app.type_text(second, "Ada").unwrap();
    app.press("Finish").unwrap();
    app.wait_for("Search for: Ada").unwrap();
    assert_eq!(app.screen().id(first).unwrap(), left);
    assert_eq!(app.screen().id(second).unwrap(), right);
    assert_eq!(app.screen().input_text(first).unwrap(), Some("Ada"));
    app.press("Clear").unwrap();
    assert_eq!(app.screen().input_text(second).unwrap(), Some(""));
}
