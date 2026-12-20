//! Native interaction through NSH's headless engine.

use nsh_base::button;
use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use openui_nsh::{Library, Renderer, render};

fn start<C: Component<Props = ()>>() -> Headless {
    start_sized::<C>(900.)
}

fn start_sized<C: Component<Props = ()>>(height: f32) -> Headless {
    let mut config = EngineConfig::new(Root::of::<C>().tokens(nsh_base::tokens_of(None).unwrap()));
    config.viewport = size(px(540.), px(height));
    let mut app = Headless::start(config).unwrap();
    app.first_render().unwrap();
    app
}

fn from_source(source: &str) -> Renderer {
    let r = Renderer::new(Library::default());
    assert!(r.set_source(source));
    assert!(r.diagnostics().is_empty(), "{:?}", r.diagnostics());
    r
}

#[component]
fn Signup() -> impl IntoElement {
    let r = from_source(
        &include_str!("../examples/signup.oui")
            .replace("[submitBtn,", "[Button(\"Disabled\"), submitBtn,"),
    );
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
    app.wait_for("This field is required").unwrap();
    assert!(!app.shows("Sign me up"));
    app.type_text("label:Name", "Ada").unwrap();
    app.type_text("label:Email", "ada@example.com").unwrap();
    app.submit("label:Email").unwrap();
    app.wait_for("text:Sign me up: \"Ada\" \"ada@example.com\"")
        .unwrap();
    assert!(!app.shows("This field is required"));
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
    let r = Renderer::new(Library::default());
    r.begin();
    assert!(r.push(
        "root = Stack([intro, q, q, action])\nq = Input(\"query\", \"Search\", null, null, $q)\naction = Button(\"Clear\", @Set($q, \"\"))\n"
    ));
    view()
        .child(render(r))
        .child(button().child("Finish").on_press(move || {
            r.push("intro = TextContent(\"Search for: \" + $q)\n");
            r.finish();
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
    assert_eq!(app.screen().input_text(first).unwrap(), Some("Ada"));
    app.press("Finish").unwrap();
    app.wait_for("Search for: Ada").unwrap();
    assert_eq!(app.screen().id(first).unwrap(), left);
    assert_eq!(app.screen().id(second).unwrap(), right);
    app.press("Clear").unwrap();
    assert_eq!(app.screen().input_text(second).unwrap(), Some(""));
}

#[component]
fn Choices() -> impl IntoElement {
    render(from_source(
        r#"root = Stack([plan, prefs, alerts, summary])
$plan = "free"
$prefs = {news: false}
$alerts = {email: true}
plan = RadioGroup("plan", [RadioItem("Free", "No cost", "free"), RadioItem("Pro", "Billed monthly", "pro")], null, null, $plan)
prefs = CheckBoxGroup("prefs", [CheckBoxItem("Newsletter", "Once a week", "news")], null, $prefs)
alerts = SwitchGroup("alerts", [SwitchItem("Email alerts", "Only failures", "email")], "clear", $alerts)
summary = TextContent("Plan " + $plan + ", news " + $prefs.news + ", email " + $alerts.email)"#,
    ))
}

#[test]
fn radio_checkbox_and_switch_write_their_bindings() {
    let mut app = start::<Choices>();
    app.wait_for("Plan free, news false, email true").unwrap();
    app.press("Billed monthly").unwrap();
    app.wait_for("Plan pro, news false, email true").unwrap();
    app.press("Once a week").unwrap();
    app.wait_for("Plan pro, news true, email true").unwrap();
    app.press("Only failures").unwrap();
    app.wait_for("Plan pro, news true, email false").unwrap();
}

#[component]
fn Sections() -> impl IntoElement {
    render(from_source(
        r#"root = Stack([faq, note, Callout("info", "Hidden", "Body", false)])
$shown = true
faq = Accordion([AccordionItem("a", "First", [TextContent("Alpha body")]), AccordionItem("b", "Second", [TextContent("Beta body")])])
note = Callout("info", "Heads up", "Dismiss me when done", $shown)"#,
    ))
}

#[test]
fn accordion_opens_one_section_and_callout_dismisses() {
    let mut app = start::<Sections>();
    app.wait_for("Alpha body").unwrap();
    assert!(!app.shows("Beta body"));
    app.press("Second").unwrap();
    app.wait_for("Beta body").unwrap();
    assert!(!app.shows("Alpha body"));
    app.press("Second").unwrap();
    assert!(!app.shows("Beta body"));
    assert!(!app.shows("Hidden"));
    app.wait_for("Heads up").unwrap();
    app.press("role:button[Dismiss]").unwrap();
    assert!(!app.shows("Heads up"));
}

#[component]
fn Showcase() -> impl IntoElement {
    let r = from_source(include_str!("../examples/showcase.oui"));
    let sent = signal(String::new());
    effect(move || {
        for event in r.drain_events() {
            sent.set(event.human_friendly_message);
        }
    });
    view().child(render(r)).child(text(move || sent.get()))
}

#[test]
fn showcase_renders_every_component_family() {
    let mut app = start_sized::<Showcase>(2400.);
    for visible in [
        "Launch brief",
        "On track",
        "Weekly installs",
        "Platform share",
        "Freeze",
        "Americas",
        "Draft the announcement",
    ] {
        app.wait_for(visible).unwrap();
    }
    app.press("role:tab[Team]").unwrap();
    app.wait_for("Ada").unwrap();
    app.wait_for("renderer").unwrap();
    app.press("Lin").unwrap();
    app.wait_for("Open the docs plan").unwrap();
    app.press("role:tab[Notes]").unwrap();
    app.wait_for("cargo run --example chat").unwrap();
    app.wait_for("Release banner").unwrap();
    app.press("Draft the announcement").unwrap();
    app.wait_for("Draft the announcement").unwrap();
}

#[component]
fn Batched() -> impl IntoElement {
    let r = Renderer::new(Library::default());
    let old = r.stream();
    assert!(old.push("old"));
    let writer = r.stream();
    assert!(!old.push("stale"));
    assert!(!old.finish());
    assert!(!old.cancel());
    assert!(writer.push("root = Stack([title, extra])\n"));
    assert!(writer.push("title = TextContent(\"First frame\")\n"));
    assert!(r.with(|s| s.source().is_empty()));
    view()
        .child(render(r))
        .child(button().child("Done").on_press(move || {
            assert!(writer.push("extra = TextContent(\"Last frame\")"));
            assert!(writer.finish());
            assert!(!writer.push("late"));
            assert!(r.diagnostics().is_empty());
        }))
}

#[test]
fn stream_handle_batches_until_frame_and_finishes_synchronously() {
    let mut app = start::<Batched>();
    app.wait_for("First frame").unwrap();
    app.press("Done").unwrap();
    app.wait_for("Last frame").unwrap();
}

#[component]
fn Idle() -> impl IntoElement {
    let r = from_source("root = Stack([send])\nsend = Button(\"Send\", @ToAssistant(\"done\"))");
    let events = signal(0);
    let tools = signal(0);
    let diagnostics = signal(0);
    effect(move || {
        r.drain_events();
        events.update(|n| *n += 1);
    });
    effect(move || {
        r.drain_tools();
        tools.update(|n| *n += 1);
    });
    effect(move || {
        r.diagnostics();
        diagnostics.update(|n| *n += 1);
    });
    view()
        .child(render(r))
        .child(button().child("Tick").on_press(move || {
            for _ in 0..100 {
                r.update(|s| s.tick(std::time::Instant::now()));
            }
        }))
        .child(text(move || {
            format!(
                "checks {} {} {}",
                events.get(),
                tools.get(),
                diagnostics.get()
            )
        }))
}

#[test]
fn idle_ticks_do_not_notify_host_effects() {
    let mut app = start::<Idle>();
    app.wait_for("checks 1 1 1").unwrap();
    app.press("Tick").unwrap();
    assert!(app.shows("checks 1 1 1"));
    app.press("Send").unwrap();
    app.wait_for("checks 2 1 1").unwrap();
}
