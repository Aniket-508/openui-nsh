//! Custom components share one definition between schema, parser and native view.

use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use openui_nsh::{ComponentDef, Library, Param, Phase, RenderSession, Renderer, Type, render};

fn start<C: Component<Props = ()>>() -> Headless {
    let mut config = EngineConfig::new(Root::of::<C>().tokens(nsh_base::tokens_of(None).unwrap()));
    config.viewport = size(px(440.), px(400.));
    let mut app = Headless::start(config).unwrap();
    app.first_render().unwrap();
    app
}

fn badge() -> ComponentDef {
    ComponentDef::new("Badge", "Status label")
        .param(Param::required("label", Type::String))
        .param(Param::optional("tone", Type::String).with_default("green"))
}

fn library() -> Library {
    let mut lib = Library::default();
    lib.register(badge(), |props| {
        text(format!(
            "{}: {}",
            props.string("tone"),
            props.string("label")
        ))
    })
    .unwrap();
    lib.register(
        ComponentDef::new("Boom", "Always fails"),
        |_| -> AnyElement { panic!("custom view failure") },
    )
    .unwrap();
    lib
}

#[test]
fn schema_and_native_view_share_a_definition() {
    let spec = library().spec();
    let defs = &spec["schema"]["$defs"];
    assert_eq!(defs["Badge"]["properties"]["tone"]["default"], "green");
    assert_eq!(defs["Badge"]["required"], serde_json::json!(["label"]));
    for (name, slot) in [
        ("Stack", "children"),
        ("Card", "children"),
        ("TabItem", "content"),
    ] {
        assert!(
            defs[name]["properties"][slot]["items"]["anyOf"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["$ref"] == "#/$defs/Badge"),
            "{name}"
        );
    }
}

#[component]
fn Status() -> impl IntoElement {
    let reply = Renderer::new(library());
    reply.begin();
    assert!(reply.push("root = Stack([Card([status]), change, Boom()])\n$status = \"Ready\"\n"));
    assert!(
        reply.push("status = Badge($status)\nchange = Button(\"Go\", @Set($status, \"Running\"))")
    );
    assert!(reply.finish());
    assert!(reply.diagnostics().is_empty(), "{:?}", reply.diagnostics());
    render(reply)
}

#[test]
fn custom_views_follow_state_and_a_panic_stays_contained() {
    let mut app = start::<Status>();
    app.wait_for("text:green: Ready").unwrap();
    app.wait_for("Boom failed to render").unwrap();
    app.press("role:button[Go]").unwrap();
    app.wait_for("text:green: Running").unwrap();
}

#[test]
fn invalid_definitions_are_atomic_and_clones_are_isolated() {
    let mut lib = library();
    let previous = lib.clone();
    for bad in [
        badge(),
        ComponentDef::new("Stack", "override"),
        ComponentDef::new("ActionExpression", "reserved"),
        ComponentDef::new("Banner", "bad order")
            .param(Param::optional("hint", Type::String))
            .param(Param::required("label", Type::String)),
        ComponentDef::new("Banner", "unsupported")
            .param(Param::required("onClick", Type::action())),
        ComponentDef::new("Banner", "bad default")
            .param(Param::optional("n", Type::Number).with_default("string")),
    ] {
        assert!(lib.register(bad, |_| view()).is_err());
        assert_eq!(lib.spec(), previous.spec());
    }
    lib.register(ComponentDef::new("Logo", "Logo"), |_| text("Logo"))
        .unwrap();
    let mut ui = RenderSession::new(lib);
    assert!(ui.replace("root = Stack([Logo()])"));
    assert!(ui.diagnostics().is_empty());
    let stored = ui.stored_message();
    let mut old = RenderSession::new(previous);
    assert!(!old.load_message(&stored));
    assert_eq!(old.diagnostics()[0].code, "library-mismatch");
    assert!(old.replace("root = Stack([Logo()])"));
    assert!(!old.diagnostics().is_empty());
    assert!(old.replace("root = Stack([Buttons([Badge(\"bad slot\")])])"));
    assert!(old.diagnostics().iter().any(|i| i.code == "type-mismatch"));
}

#[test]
fn cancellation_replacement_and_actions_are_isolated() {
    let mut s = RenderSession::default();
    assert!(!s.push(s.stream_id(), "late"));
    let old = s.begin();
    assert!(s.push(old, "root = Stack([title])\n"));
    assert!(s.cancel(old));
    assert!(!s.finish(old));
    let _ = s.begin();
    assert!(!s.push(old, "old"));
    assert!(s.replace("root = Stack([ok])\nok = Button(\"OK\", @ToAssistant(\"accepted\"))"));
    assert!(!s.push(s.stream_id(), "late"));
    assert_eq!(s.phase(), Phase::Finished);
    assert!(s.press("ok"));
    assert_eq!(s.drain_events()[0].human_friendly_message, "accepted");
    assert!(s.drain_events().is_empty());
}

#[test]
fn imported_spec_rejects_registration_without_losing_components_or_calls() {
    let imported =
        openui_nsh::openui_lang::Library::from_text(include_str!("fixtures/1.0/library.json"))
            .unwrap();
    let mut library = Library::from(imported);
    let before = library.spec();
    assert!(before["components"]["Text"].is_object());
    assert!(before["functions"]["Upper"].is_object());
    assert!(matches!(
        library.register(badge(), |_| text("Badge")),
        Err(openui_nsh::RegistrationError::Imported)
    ));
    assert_eq!(library.spec_ref(), &before);
}

#[test]
fn batched_and_sequential_registrations_match() {
    let mut builder = Library::builder();
    builder.register(badge(), |_| text("Status")).unwrap();
    assert!(builder.define(badge()).is_err());
    builder
        .register(ComponentDef::new("Boom", "Always fails"), |_| view())
        .unwrap();
    assert_eq!(builder.build().spec_ref(), library().spec_ref());
}

#[component]
fn Feedback() -> impl IntoElement {
    let builds = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = builds.clone();
    let mut library = Library::default();
    library
        .register_control::<f64, _>("Rating", "Score", move |props, rating| {
            let n = count.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            let max = match props.get("rules") {
                Some(openui_nsh::Value::Map(m)) => match m.get("max") {
                    Some(openui_nsh::Value::Num(n)) => *n,
                    _ => 5.0,
                },
                _ => 5.0,
            };
            nsh_base::button()
                .disabled(move || rating.disabled())
                .child(text(move || {
                    format!(
                        "Rate {}/{max} (mount {n})",
                        rating.value().unwrap_or_default()
                    )
                }))
                .on_press(move || assert!(rating.set(5.0)))
        })
        .unwrap();
    let r = Renderer::new(library);
    assert!(r.set_source(
        r#"root = Stack([form])
form = Form("review", Buttons([send]), [FormControl("Score", stars)])
stars = Rating("score", $stars, {required:true, max:5})
send = Button("Submit", @ToAssistant("sent"))"#
    ));
    assert!(r.diagnostics().is_empty(), "{:?}", r.diagnostics());
    let sent = signal(false);
    effect(move || {
        for event in r.drain_events() {
            assert_eq!(event.form_state["$stars"].as_f64(), Some(5.0));
            sent.set(true);
        }
    });
    view()
        .child(render(r))
        .child(nsh_base::button().child("Expand").on_press(move || {
            assert!(r.update(|s| {
                s.apply_patch("stars = Rating(\"score\", $stars, {required:true, max:10})")
            }));
        }))
        .child(when(move || sent.get(), || text("Submitted")))
}

#[test]
fn native_custom_control_edits_the_form_binding() {
    let mut app = start::<Feedback>();
    app.press("Submit").unwrap();
    app.wait_for("This field is required").unwrap();
    app.press("Rate 0/5 (mount 1)").unwrap();
    app.wait_for("Rate 5/5 (mount 1)").unwrap();
    assert!(!app.shows("This field is required"));
    app.press("Expand").unwrap();
    app.wait_for("Rate 5/10 (mount 2)").unwrap();
    app.press("Submit").unwrap();
    app.wait_for("Submitted").unwrap();
}
