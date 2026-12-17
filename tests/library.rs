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
