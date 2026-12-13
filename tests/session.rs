use openui_nsh::{Phase, RenderSession};

fn init() -> RenderSession {
    RenderSession::new()
}

#[test]
fn property_order_survives_the_spec_wire_format() {
    let wire = serde_json::to_string(&openui_nsh::catalog::spec()).unwrap();
    let spec: serde_json::Value = serde_json::from_str(&wire).unwrap();
    let defs = &spec["schema"]["$defs"];
    for (component, signature) in [
        ("Card", "children variant direction gap align justify wrap"),
        ("Form", "name buttons fields"),
        ("Button", "label action variant type size"),
        ("Input", "name placeholder type rules value"),
        ("Select", "name items placeholder rules value size"),
        ("BarChart", "labels series variant xLabel yLabel height"),
    ] {
        let names = defs[component]["properties"]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str);
        assert!(names.eq(signature.split_whitespace()), "{component}");
    }
}

#[test]
fn stream_boundaries_isolation_and_recovery() {
    let mut s = init();
    let token = s.begin();
    s.push(
        token,
        "root = Stack([title, form])\ntitle = TextContent(\"Hé",
    );
    assert!(s.widget_key("title").is_some());
    assert!(s.diagnostics().is_empty());
    assert!(s.cancel(token));
    assert!(!s.finish(token));
    let next = s.begin();
    assert!(!s.push(token, "bad"));
    for c in include_str!("../examples/signup.oui").chars() {
        assert!(s.push(next, c.encode_utf8(&mut [0; 4])));
    }
    s.finish(next);
    let mut t = init();
    t.replace(s.source());
    assert_eq!(s.evaluation().root(), t.evaluation().root());
    assert_ne!(s.widget_key("submitBtn"), t.widget_key("submitBtn"));
    s.replace("root = 1\nfallback = Stack([])");
    assert!(s.evaluation().root().is_none());
    assert!(!s.take_diagnostics().unwrap().is_empty());
    s.replace("root = Stack([])");
    assert!(s.take_diagnostics().unwrap().is_empty());
    assert!(s.take_diagnostics().is_none());
    let id = s.begin();
    assert!(!s.push(id, &"x".repeat(1_048_577)));
    assert_eq!(s.phase(), Phase::Cancelled);
}
#[test]
fn edits_history_and_denied_urls() {
    let mut s = init();
    s.replace("root = Stack([field, b])\nfield = Input(\"q\",null,null,null,$q)\nb = Button(\"go\",@OpenUrl(\"file:///secret\"))");
    assert!(s.edit("field", "kept"));
    s.press("b");
    assert!(s.drain_events().is_empty());
    assert_eq!(s.diagnostics()[0].code, "unsafe-url");
    assert!(s.apply_patch("b = Button(\"send\", @ToAssistant(\"Send\", false))"));
    let stored = s.stored_message();
    let mut t = init();
    assert!(t.load_message(&stored));
    t.press("b");
    let event = t.drain_events().pop().unwrap();
    assert_eq!(event.form_state["q"]["value"], "kept");
    assert_eq!(event.params["context"], false);
    assert!(!t.load_message("]]>openui:content?library=wrong\nroot = Stack([])\n]]>openui:end"));
    assert!(!t.press("b"));
}
#[test]
fn late_mutation_cannot_continue_a_replaced_plan() {
    let mut s = init();
    s.configure_tools(["save"]);
    s.replace("root = Stack([b])\nb = Button(\"save\",Action([@Run(save),@ToAssistant(\"saved\")]))\nsave = Mutation(\"save\", {})");
    s.press("b");
    let request = s.drain_tools().pop().unwrap();
    assert!(s.drain_events().is_empty());
    s.replace("root = Stack([])");
    assert!(!s.complete_tool(request.id, Ok(serde_json::json!({}))));
    assert!(s.drain_events().is_empty());
}
