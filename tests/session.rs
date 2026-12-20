//! `RenderSession` behaviour without a window: streaming, edits, actions,
//! tools, history and the published component spec.

use openui_nsh::{Library, Phase, RenderSession, Value};
use serde_json::json;

fn init() -> RenderSession {
    RenderSession::default()
}

#[test]
fn property_order_survives_the_spec_wire_format() {
    let wire = serde_json::to_string(&Library::default().spec()).unwrap();
    let spec: serde_json::Value = serde_json::from_str(&wire).unwrap();
    let defs = &spec["schema"]["$defs"];
    for (component, signature) in [
        ("Card", "children variant direction gap align justify wrap"),
        ("Form", "name buttons fields"),
        ("Button", "label action variant type size"),
        ("Input", "name placeholder type rules value"),
        ("TextArea", "name placeholder rows rules value"),
        ("Select", "name items placeholder rules value size"),
        ("CheckBoxGroup", "name items rules value"),
        ("RadioGroup", "name items defaultValue rules value"),
        ("SwitchGroup", "name items variant value"),
        ("Callout", "variant title description visible"),
        ("Image", "alt src"),
        ("ListItem", "title subtitle image actionLabel action"),
        ("Tag", "text icon size variant"),
        (
            "BarChart",
            "labels series variant xLabel yLabel height stackGroups",
        ),
        ("HorizontalBarChart", "labels series variant xLabel yLabel"),
        ("PieChart", "labels values variant appearance"),
    ] {
        let names = defs[component]["properties"]
            .as_object()
            .unwrap_or_else(|| panic!("{component}"))
            .keys()
            .map(String::as_str);
        assert!(names.eq(signature.split_whitespace()), "{component}");
    }
    assert_eq!(
        defs["Button"]["properties"]["type"]["enum"],
        json!(["normal", "destructive"])
    );
}

#[test]
fn stream_boundaries_isolation_and_recovery() {
    let mut s = init();
    let token = s.begin();
    assert!(s.push(
        token,
        "root = Stack([title, form])\ntitle = TextContent(\"Hé",
    ));
    assert!(s.widget_key("title").is_some());
    assert!(s.diagnostics().is_empty());
    assert!(s.cancel(token));
    assert!(!s.finish(token));
    let next = s.begin();
    assert!(!s.push(token, "bad"));
    for c in include_str!("../examples/signup.oui").chars() {
        assert!(s.push(next, c.encode_utf8(&mut [0; 4])));
    }
    assert!(s.finish(next));
    let mut t = init();
    assert!(t.replace(s.source()));
    assert_eq!(s.tree(), t.tree());
    assert_ne!(s.widget_key("submitBtn"), t.widget_key("submitBtn"));
    assert!(s.replace("root = 1\nfallback = Stack([])"));
    assert!(s.tree().is_none());
    assert!(!s.take_diagnostics().unwrap().is_empty());
    assert!(s.replace("root = Stack([])"));
    assert!(s.take_diagnostics().unwrap().is_empty());
    assert!(s.take_diagnostics().is_none());
    let id = s.begin();
    assert!(!s.push(id, &"x".repeat(1_048_577)));
    assert_eq!(s.phase(), Phase::Cancelled);
}

#[test]
fn marker_lines_are_decoded_in_streams_and_replacements() {
    let reply = "]]>openui:content\nroot = Stack([t])\nt = TextContent(\"hi\")\n]]>openui:context\n{\"formState\":{}}\n]]>openui:end";
    let mut s = init();
    let id = s.begin();
    for chunk in reply.as_bytes().chunks(7) {
        assert!(s.push(id, std::str::from_utf8(chunk).unwrap()));
    }
    assert!(s.finish(id));
    assert!(s.diagnostics().is_empty(), "{:?}", s.diagnostics());
    assert_eq!(s.source(), "root = Stack([t])\nt = TextContent(\"hi\")");
    // A regenerated attempt replaces the first one mid-stream.
    let id = s.begin();
    assert!(s.push(
        id,
        "]]>openui:content\nroot = Stack([a])\n]]>openui:content\nroot = Stack([b])\nb = TextContent(\"b\")\n"
    ));
    assert!(s.finish(id));
    assert!(s.widget_key("b").is_some() && s.widget_key("a").is_none());
    let mut t = init();
    assert!(t.replace(reply));
    assert_eq!(t.source(), "root = Stack([t])\nt = TextContent(\"hi\")");
}

#[test]
fn components_past_the_limit_are_hidden_not_fatal() {
    let mut s = init();
    let cells = vec!["TextContent(\"x\")"; 4200].join(",");
    assert!(s.replace(&format!("root = Stack([{cells}])")));
    assert_eq!(s.phase(), Phase::Finished);
    assert!(
        s.diagnostics().iter().any(|i| i.code == "limit-exceeded"),
        "{:?}",
        s.diagnostics()
    );
}

#[test]
fn edits_history_and_denied_urls() {
    let mut s = init();
    assert!(s.replace("root = Stack([field, b])\nfield = Input(\"q\",null,null,null,$q)\nb = Button(\"go\",@OpenUrl(\"file:///secret\"))"));
    assert!(s.edit("field", "kept"));
    assert!(s.press("b"));
    assert!(s.drain_events().is_empty());
    assert_eq!(s.diagnostics()[0].code, "unsafe-url");
    assert!(s.apply_patch("b = Button(\"send\", @ToAssistant(\"Send\", false))"));
    let stored = s.stored_message();
    let mut t = init();
    assert!(t.load_message(&stored));
    assert!(t.press("b"));
    let event = t.drain_events().pop().unwrap();
    // A bound field writes its `$variable`, not a form field.
    assert_eq!(event.form_state["$q"], "kept");
    assert_eq!(event.params["context"], false);
    assert!(!t.load_message("]]>openui:content?library=wrong\nroot = Stack([])\n]]>openui:end"));
    assert!(!t.press("b"));
}

#[test]
fn late_mutation_cannot_continue_a_replaced_plan() {
    let mut s = init();
    s.configure_tools(["save"]);
    assert!(s.replace("root = Stack([b])\nb = Button(\"save\",Action([@Run(save),@ToAssistant(\"saved\")]))\nsave = Mutation(\"save\", {})"));
    assert!(s.press("b"));
    let request = s.drain_tools().pop().unwrap();
    assert!(s.drain_events().is_empty());
    assert!(s.replace("root = Stack([])"));
    assert!(!s.complete_tool(request.id, Ok(json!({}))));
    assert!(s.drain_events().is_empty());
}

#[test]
fn a_completed_mutation_continues_its_plan() {
    let mut s = init();
    s.configure_tools(["save"]);
    assert!(s.replace("root = Stack([b])\nb = Button(\"save\",Action([@Run(save),@ToAssistant(\"saved\")]))\nsave = Mutation(\"save\", {})"));
    assert!(s.press("b"));
    let request = s.drain_tools().pop().unwrap();
    assert_eq!(request.tool, "save");
    assert!(s.complete_tool(request.id, Ok(json!({"ok": true}))));
    assert!(!s.complete_tool(request.id, Ok(json!({}))), "settled once");
    let events = s.drain_events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].human_friendly_message, "saved");
}

#[test]
fn required_fields_block_submission_until_valid() {
    let mut s = init();
    assert!(s.replace(
        r#"root = Form("signup", Buttons([submitBtn]), [nameField, emailField])
nameField = FormControl("Name", nameInput)
nameInput = Input("name", "Your name", "text", {required: true})
emailField = FormControl("Email", emailInput)
emailInput = Input("email", "you@example.com", "email", {required: true, email: true})
submitBtn = Button("Submit", @ToAssistant("Sign me up"), "primary")"#
    ));
    assert!(s.press("submitBtn"));
    assert!(s.drain_events().is_empty());
    assert!(s.edit("nameInput", "Ada"));
    assert!(s.edit("emailInput", "not an email"));
    assert!(s.press("submitBtn"));
    assert!(s.drain_events().is_empty());
    assert!(s.edit("emailInput", "ada@example.com"));
    assert!(s.press("submitBtn"));
    let events = s.drain_events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].form_name.as_deref(), Some("signup"));
    assert_eq!(events[0].form_state["signup"]["name"]["value"], "Ada");
    assert_eq!(
        events[0].form_state["signup"]["email"]["value"],
        "ada@example.com"
    );
}

#[test]
fn repeated_references_share_one_binding() {
    let mut s = init();
    assert!(s.replace("root = Stack([x,x])\nx = Input(\"name\",null,null,null,$name)"));
    assert!(s.edit("x", "Ada"));
    assert_eq!(s.state("$name").and_then(Value::as_str), Some("Ada"));
}

#[test]
fn a_select_edit_updates_dependent_data() {
    let mut s = init();
    assert!(s.replace(include_str!("../examples/insights.oui")));
    assert!(s.diagnostics().is_empty(), "{:?}", s.diagnostics());
    assert!(!s.edit("picker", "west"), "not an option");
    assert!(s.edit("picker", "east"));
    assert_eq!(s.state("$region").and_then(Value::as_str), Some("east"));
    let rendered = s.rendered().unwrap();
    assert!(rendered.contains("\"Orders: 245\""), "{rendered}");
}

const PREFS: &str = r#"root = Stack([form, alerts])
form = Form("prefs", actions, [bio, topics, plan])
actions = Buttons([save, skip])
save = Button("Save", @ToAssistant("Save prefs"))
skip = Button("Skip", @ToAssistant("Skip prefs"), "tertiary", "destructive", "extra-small")
bio = FormControl("Bio", bioInput)
bioInput = TextArea("bio", "About you", 4)
topics = FormControl("Topics", topicsInput)
topicsInput = CheckBoxGroup("topics", [CheckBoxItem("Rust", "Systems", "rust"), CheckBoxItem("UI", "Interfaces", "ui", true)], {required: true})
plan = FormControl("Plan", planInput)
planInput = RadioGroup("plan", [RadioItem("Free", "No cost", "free"), RadioItem("Pro", "Paid", "pro")], "free")
alerts = SwitchGroup("alerts", [SwitchItem("Email", null, "email")], "card", $alerts)
"#;

#[test]
fn new_inputs_keep_values_across_a_streamed_reparse() {
    // The form is complete in the head; the switch group streams in afterwards.
    let (head, tail) = PREFS.split_at(PREFS.find("alerts =").unwrap());
    let mut s = init();
    let token = s.begin();
    assert!(s.push(token, head));
    assert!(s.edit("bioInput", "Builds native UI"));
    assert!(s.set_checked("topicsInput", "rust", true));
    assert!(s.set_checked("topicsInput", "ui", false));
    assert!(s.edit("planInput", "pro"));
    assert!(!s.edit("planInput", "enterprise"));
    for c in tail.chars() {
        assert!(s.push(token, c.encode_utf8(&mut [0; 4])));
    }
    assert!(s.set_checked("alerts", "email", true));
    assert!(s.finish(token));
    assert!(s.diagnostics().is_empty(), "{:?}", s.diagnostics());
    let Some(Value::Map(alerts)) = s.state("$alerts") else {
        panic!("{:?}", s.state("$alerts"));
    };
    assert_eq!(alerts.get("email"), Some(&Value::Bool(true)));
    assert!(s.press("save"));
    let event = s.drain_events().pop().expect("valid form submits");
    let form = &event.form_state["prefs"];
    assert_eq!(form["bio"]["value"], "Builds native UI");
    assert_eq!(form["topics"]["value"], json!({"rust": true, "ui": false}));
    assert_eq!(form["topics"]["componentType"], "checkbox");
    assert_eq!(form["plan"]["value"], "pro");
    // An empty required group blocks primary submission but not a tertiary button.
    assert!(s.set_checked("topicsInput", "rust", false));
    assert!(s.press("save"));
    assert!(s.drain_events().is_empty());
    assert!(s.press("skip"));
    assert_eq!(s.drain_events()[0].human_friendly_message, "Skip prefs");
    // Stored replies restore group values.
    let stored = s.stored_message();
    let mut t = init();
    assert!(t.load_message(&stored));
    assert!(t.press("skip"));
    let restored = &t.drain_events()[0].form_state["prefs"];
    assert_eq!(
        restored["topics"]["value"],
        json!({"rust": false, "ui": false})
    );
    assert_eq!(restored["plan"]["value"], "pro");
}

#[test]
fn follow_up_item_sends_its_text_as_a_user_message() {
    let mut s = init();
    assert!(s.replace("root = Stack([FollowUpBlock([more, FollowUpItem(\"Other\")])])\nmore = FollowUpItem(\"Tell me more\")"));
    assert!(s.press("more"));
    let events = s.drain_events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, "continue_conversation");
    assert_eq!(events[0].human_friendly_message, "Tell me more");
    assert_eq!(events[0].form_name, None);
}

#[test]
fn upstream_signatures_validate() {
    let mut s = init();
    assert!(s.replace(
        r#"root = Stack([Buttons([del, ghost]), table])
del = Button("Delete", @ToAssistant("delete"), "primary", "destructive", "small")
ghost = Button("Later", @ToAssistant("later"), "tertiary", "normal", "extra-small")
rows = [{name: "A", status: "open"}, {name: "B", status: "closed"}]
table = Table([Col("Name", rows.name), Col("Status", @Each(rows, "r", Tag(r.status, null, "sm", r.status == "open" ? "success" : "danger"))), Col("Edit", @Each(rows, "r", Button("Edit", @ToAssistant("Edit " + r.name))), "action")])"#
    ));
    assert!(s.diagnostics().is_empty(), "{:?}", s.diagnostics());
    assert!(s.widget_key("table").is_some());
    assert!(s.press("ghost"));
    assert_eq!(s.drain_events()[0].human_friendly_message, "later");
}

#[test]
fn actionless_buttons_are_disabled() {
    let mut s = init();
    assert!(s.replace(
        r#"root = Stack([later])
later = Button("Later")"#
    ));
    assert!(!s.press("later"));
    assert!(s.drain_events().is_empty());
}

#[test]
fn presses_wait_for_the_stream_to_finish() {
    let mut s = init();
    let id = s.begin();
    assert!(s.push(
        id,
        "root = Stack([b])\nb = Button(\"go\", @ToAssistant(\"go\"))\n"
    ));
    assert_eq!(s.phase(), Phase::Streaming);
    assert!(!s.press("b"));
    assert!(s.finish(id));
    assert!(s.press("b"));
    assert_eq!(s.drain_events().len(), 1);
}

#[test]
fn mixed_form_includes_only_its_fields_at_each_event_step() {
    let mut s = init();
    assert!(s.replace(r#"root = Stack([outside, form])
outside = Input("outside")
form = Form("signup", Buttons([send]), [FormControl("Name", nameInput), FormControl("City", cityInput)])
nameInput = Input("name", null, null, null, $name)
cityInput = Input("city")
send = Button("Send", Action([@ToAssistant("first"), @Set($name, "Bob"), @ToAssistant("last")]))"#));
    assert!(s.edit("outside", "other data"));
    assert!(s.edit("nameInput", "Ada"));
    assert!(s.press("send"));
    let events = s.drain_events();
    assert_eq!(events[0].form_state, json!({"$name":"Ada"}));
    assert_eq!(events[1].form_state, json!({"$name":"Bob"}));
    assert!(s.edit("cityInput", "Pune"));
    assert!(s.press("send"));
    assert_eq!(
        s.drain_events()[0].form_state,
        json!({"$name":"Bob","signup":{"city":{"value":"Pune","componentType":"input"}}})
    );
}

#[test]
fn form_events_capture_the_fields_active_at_each_step() {
    let mut s = init();
    assert!(s.replace(r#"root = Stack([form])
$showCity = false
$name = "Ada"
$city = "Pune"
form = Form("signup", Buttons([send]), [$showCity ? cityField : nameField])
nameField = FormControl("Name", Input("name", null, null, null, $name))
cityField = FormControl("City", Input("city", null, null, null, $city))
send = Button("Send", Action([@ToAssistant("first"), @Set($showCity, true), @ToAssistant("second"), @Reset($showCity), @ToAssistant("last")]))"#));
    assert!(s.diagnostics().is_empty(), "{:?}", s.diagnostics());
    assert!(s.press("send"));
    let events = s.drain_events();
    assert_eq!(events[0].form_state, json!({"$name":"Ada"}));
    assert_eq!(events[1].form_state, json!({"$city":"Pune"}));
    assert_eq!(events[2].form_state, json!({"$name":"Ada"}));
}

#[test]
fn mutation_plans_resume_independently() {
    for (order, fail_first) in [([0, 1], false), ([1, 0], false), ([0, 1], true)] {
        let mut s = init();
        s.configure_tools(["create", "archive"]);
        assert!(s.replace(
            r#"root = Stack([a,b])
a = Button("Create", Action([@Run(createJob), @ToAssistant("created")]))
b = Button("Archive", Action([@Run(archiveJob), @ToAssistant("archived")]))
createJob = Mutation("create", {})
archiveJob = Mutation("archive", {})"#
        ));
        assert!(s.press("a") && s.press("b"));
        let calls = s.drain_tools();
        for i in order {
            let failed = fail_first && i == 0;
            let result = if failed {
                Err("failed".into())
            } else {
                Ok(json!(true))
            };
            assert!(s.complete_tool(calls[i].id, result));
            let events = s.drain_events();
            if failed {
                assert!(events.is_empty());
            } else {
                assert_eq!(events.len(), 1);
                assert_eq!(events[0].human_friendly_message, ["created", "archived"][i]);
            }
        }
    }
}

#[test]
fn null_variant_uses_primary_validation() {
    for variant in ["", ", null", ", null, \"destructive\"", ", \"primary\""] {
        let mut s = init();
        assert!(s.replace(&format!(r#"root = Stack([form])
form = Form("signup", Buttons([send]), [FormControl("Name", Input("name", null, null, {{required:true}}))])
send = Button("Send", @ToAssistant("OK"){variant})"#)));
        assert!(s.diagnostics().is_empty());
        assert!(s.press("send"));
        assert!(s.drain_events().is_empty());
    }
}

#[test]
fn regenerated_content_drops_discarded_defaults_but_keeps_edits() {
    let mut s = init();
    let id = s.begin();
    assert!(s.push(id,"]]>openui:content\nroot = Stack([nameInput])\n$old = 1\nnameInput = Input(\"name\", null, null, null, $name)\n"));
    assert!(s.edit("nameInput", "Ada"));
    assert!(s.push(
        id,
        "]]>openui:content\nroot = Stack([TextContent($name)])\n"
    ));
    assert!(s.finish(id));
    assert_eq!(s.state("$old"), None);
    assert_eq!(s.state("$name").and_then(Value::as_str), Some("Ada"));
}

#[test]
fn typed_custom_fields_validate_and_round_trip_in_history() {
    let mut builder = Library::builder();
    builder.define_control::<f64>("Rating", "Score").unwrap();
    builder.define_control::<bool>("Consent", "Agree").unwrap();
    let library = builder.build();
    let mut s = RenderSession::new(library.clone());
    assert!(s.replace(r#"root = Stack([form])
form = Form("feedback", Buttons([send]), [FormControl("Score", stars), FormControl("Consent", agree)])
stars = Rating("score", $stars, {required:true, min:1, max:5})
agree = Consent("share")
send = Button("Submit", @ToAssistant("sent"))"#));
    assert!(s.diagnostics().is_empty(), "{:?}", s.diagnostics());
    assert!(s.press("send"));
    assert!(s.drain_events().is_empty());
    assert!(!s.set_control("stars", true));
    assert!(!s.edit("stars", "5"));
    assert!(!s.set_control("stars", f64::NAN));
    assert!(s.set_control("stars", 6.0));
    assert!(s.press("send"));
    assert!(s.drain_events().is_empty());
    assert!(s.set_control("stars", 4.0));
    assert!(s.set_control("agree", true));
    let mut restored = RenderSession::new(library);
    assert!(restored.load_message(&s.stored_message()));
    assert!(restored.press("send"));
    let event = restored.drain_events().pop().unwrap();
    assert_eq!(event.form_state["$stars"].as_f64(), Some(4.0));
    assert_eq!(event.form_state["feedback"]["share"]["value"], true);
    let id = s.begin();
    assert!(s.push(id, "root = Stack([stars])\nstars = Rating(\"score\")\n"));
    assert!(s.cancel(id));
    assert!(!s.set_control("stars", 2.0));
}
