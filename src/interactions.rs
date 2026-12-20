use super::*;
use crate::mount::Control;
use crate::tools::ToolCall;
use openui_lang::runtime::ToolError;

impl RenderSession {
    /// Authorize exactly these tool names (case-sensitive). A finished reply
    /// fetches its queries again; pending replies and suspended plans are dropped.
    pub fn configure_tools(&mut self, names: impl IntoIterator<Item = impl Into<String>>) {
        self.tools.configure(names);
        if self.phase == Phase::Finished {
            let parsed = self.runtime.parsed().clone();
            self.reset_runtime(true);
            self.set_program(parsed);
            self.refresh();
        }
    }
    /// Take the authorized tool calls the host has not seen yet.
    pub fn drain_tools(&mut self) -> Vec<ToolCall> {
        self.tools.drain()
    }
    /// Fetch metadata is for the host alone, never part of language inputs.
    pub fn tool_status(&self) -> Json {
        let mut loading = Vec::new();
        let mut refetching = Vec::new();
        for query in &self.runtime.parsed().queries {
            let (busy, _) = self.runtime.query_status(&query.id);
            if busy {
                loading.push(query.id.as_str());
                if self.runtime.read_at(&query.id).is_some() {
                    refetching.push(query.id.as_str());
                }
            }
        }
        json!({
            "__openui_loading": loading,
            "__openui_refetching": refetching,
            "__openui_errors": self.tools.diagnostics().collect::<Vec<_>>(),
        })
    }
    /// Report one authorized tool result. Late replies from replaced programs are ignored.
    #[must_use]
    pub fn complete_tool(&mut self, id: u64, result: Result<Json, String>) -> bool {
        if self.phase != Phase::Finished {
            return false;
        }
        let Some(fetch) = self.tools.complete(id, &result) else {
            return false;
        };
        let result = match result {
            Ok(data) => Ok(Value::from_json(&data)),
            Err(message) => Err(ToolError::Failed(message)),
        };
        let now = self.clock();
        let success = result.is_ok();
        let effects = self.runtime.deliver(fetch, result, now);
        self.run(effects);
        if let Some((plan, form)) = self.continuations.remove(&fetch)
            && success
        {
            self.execute(plan, form, true);
        }
        self.refresh();
        true
    }
    /// Next timer check after the first [`Self::tick`] establishes the host's
    /// clock. Recheck after delivering tool results or ticking. A refetch
    /// masking another query's deadline temporarily requires periodic checks.
    pub fn next_wake(&self) -> Option<Instant> {
        let (epoch, _) = self.clock?;
        epoch.checked_add(std::time::Duration::from_millis(self.wake_ms?))
    }

    /// Advance refresh timers from the host's poll loop, never from view construction.
    pub fn tick(&mut self, now: Instant) {
        if self.phase == Phase::Finished {
            let epoch = self.clock.map_or(now, |(epoch, _)| epoch);
            self.clock = Some((epoch, now));
            self.wake_ms = None;
            let effects = self.runtime.tick(self.clock());
            self.run(effects);
            self.report();
        }
    }
    /// Set an active text, select or radio field by OpenUI statement name.
    /// For repeated occurrences use the native control.
    #[must_use]
    pub fn edit(&mut self, statement: &str, text: &str) -> bool {
        let Some(&key) = self.mount.statements.get(statement) else {
            return false;
        };
        self.edit_at(key, text)
    }
    /// Write a custom control by statement name, checking its registered type.
    #[must_use]
    pub fn set_control<T: crate::ControlValue>(&mut self, statement: &str, value: T) -> bool {
        let Some(&key) = self.mount.statements.get(statement) else {
            return false;
        };
        self.set_control_at(key, value)
    }

    pub(crate) fn set_control_at<T: crate::ControlValue>(&mut self, key: Key, value: T) -> bool {
        if !self.active()
            || !self
                .mount
                .fields
                .get(&key)
                .is_some_and(|field| field.control == Control::Custom(T::TYPE))
        {
            return false;
        }
        let value = value.into();
        if value.is_null() || value.as_str().is_some_and(|s| s.len() > MAX_SOURCE) {
            return false;
        }
        self.store(key, Value::from_json(&value));
        true
    }

    /// Check or uncheck one item of a CheckBoxGroup or SwitchGroup by statement name.
    #[must_use]
    pub fn set_checked(&mut self, statement: &str, item: &str, checked: bool) -> bool {
        let Some(&key) = self.mount.statements.get(statement) else {
            return false;
        };
        self.check_at(key, item, checked)
    }
    pub(crate) fn edit_at(&mut self, key: Key, text: &str) -> bool {
        if !self.active() || text.len() > MAX_SOURCE {
            return false;
        }
        let Some(field) = self.mount.fields.get(&key) else {
            return false;
        };
        if matches!(field.control, Control::Custom(_)) {
            return self.set_control_at(key, text.to_owned());
        }
        let choice = matches!(field.control, Control::Select | Control::Radio);
        if field.control.toggles() || (choice && !field.options.iter().any(|v| v == text)) {
            return false;
        }
        self.store(key, Value::Str(text.to_owned()));
        true
    }
    pub(crate) fn check_at(&mut self, key: Key, item: &str, checked: bool) -> bool {
        let Some(field) = self.mount.fields.get(&key) else {
            return false;
        };
        if !self.active() || !field.control.toggles() || !field.options.iter().any(|v| v == item) {
            return false;
        }
        let mut value = field.value.clone();
        value[item] = Json::Bool(checked);
        self.store(key, Value::from_json(&value));
        true
    }
    /// A bound field writes its `$variable`; any other writes its form field.
    fn store(&mut self, key: Key, value: Value) {
        let field = &self.mount.fields[&key];
        let effects = match &field.binding {
            Some(name) => self.runtime.write(name, value),
            None => self.runtime.set_field(
                field.address.scope.as_deref(),
                field.control.component_type(),
                &field.address.name,
                value,
            ),
        };
        self.run(effects);
        self.refresh();
    }
    /// Press a Button, actionable ListItem or FollowUpItem by statement name,
    /// as a user would. Validates its form first.
    #[must_use]
    pub fn press(&mut self, statement: &str) -> bool {
        let Some(&key) = self.mount.statements.get(statement) else {
            return false;
        };
        if !self.mount.buttons.contains_key(&key) || self.phase != Phase::Finished {
            return false;
        }
        self.press_at(key);
        true
    }
    #[cfg(feature = "native")]
    pub(crate) fn submit_from(&mut self, key: Key) -> Option<Key> {
        let scope = self.mount.fields.get(&key)?.address.scope.as_ref()?;
        let button = self
            .mount
            .buttons
            .iter()
            .find(|(_, b)| b.validates && b.scope.as_ref() == Some(scope))?
            .0;
        self.press_at(*button)
    }
    /// Run a pressable's action. Returns the first invalid field to focus.
    pub(crate) fn press_at(&mut self, key: Key) -> Option<Key> {
        if self.phase != Phase::Finished {
            return None;
        }
        let button = self.mount.buttons.get(&key)?;
        if button.validates {
            let mut invalid = false;
            let mut focus = None;
            for (&id, field) in &mut self.mount.fields {
                if field.address.scope != button.scope {
                    continue;
                }
                field.validate();
                if field.error.is_some() && !invalid {
                    invalid = true;
                    focus = field.focusable().then_some(id);
                }
            }
            if invalid {
                return focus;
            }
        }
        self.action_issue = None;
        self.execute(button.plan.clone(), button.scope.clone(), false);
        self.refresh();
        None
    }

    /// Stop at each mutation so openui-lang's single continuation slot
    /// never owns another request's tail. A resumed plan starts with a
    /// changed tree because its mutation result just arrived.
    fn execute(&mut self, plan: Plan, form: Option<String>, mut tree_changed: bool) {
        let mut steps = plan.steps.into_iter();
        let mut active = None;
        while let Some(step) = steps.next() {
            let mutation = matches!(step, openui_lang::Step::Run { mutation: true, .. });
            // Ask for a page snapshot so both bound and unbound fields are available.
            let mut effects = self
                .runtime
                .act("", None, Some(&Plan { steps: vec![step] }));
            for effect in &mut effects {
                match effect {
                    Effect::Redraw => {
                        tree_changed = true;
                        active = None;
                    }
                    Effect::Event(event) => {
                        let Some(scope) = &form else { continue };
                        // @Set or @Reset can switch fields mid-plan. Inspect the
                        // intermediate tree without committing transient choices.
                        if tree_changed {
                            active = Some(self.build_mount(self.runtime.tree().0.as_ref()));
                            tree_changed = false;
                        }
                        let mount = active.as_ref().unwrap_or(&self.mount);
                        event.form_name = Some(scope.clone());
                        event.form_state = Self::form_state(mount, scope, &event.form_state);
                    }
                    _ => {}
                }
            }
            if !mutation {
                self.run(effects);
                continue;
            }
            if steps.len() > 0
                && let Some(Effect::Fetch {
                    id, mutation: true, ..
                }) = effects.last()
            {
                let tail = Plan {
                    steps: steps.collect(),
                };
                self.continuations.insert(*id, (tail, form));
            }
            self.run(effects);
            return;
        }
    }

    fn form_state(mount: &Mount, scope: &str, snapshot: &Value) -> Value {
        let mut state = Map::new();
        let mut local = Map::new();
        if let Value::Map(page) = snapshot {
            for field in mount
                .fields
                .values()
                .filter(|field| field.address.scope.as_deref() == Some(scope))
            {
                if let Some(name) = &field.binding {
                    if let Some(value) = page.get(name) {
                        state.insert(name.clone(), value.clone());
                    }
                } else if let Some(Value::Map(fields)) = page.get(scope)
                    && let Some(value) = fields.get(&field.address.name)
                {
                    local.insert(field.address.name.clone(), value.clone());
                }
            }
        }
        if !local.is_empty() {
            state.insert(scope.to_owned(), Value::Map(local));
        }
        Value::Map(state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::MAX_PENDING;
    use std::time::Duration;

    fn session(tools: &[&str], source: &str) -> RenderSession {
        let mut s = RenderSession::default();
        s.configure_tools(tools.iter().copied());
        assert!(s.replace(source));
        s
    }

    fn only(s: &mut RenderSession) -> ToolCall {
        let [call]: [ToolCall; 1] = s.drain_tools().try_into().unwrap();
        call
    }

    /// Every `text` prop in the rendered tree, in order.
    fn texts(s: &RenderSession) -> Vec<String> {
        fn walk(v: &Value, out: &mut Vec<String>) {
            match v {
                Value::Element(e) => {
                    if let Some(Value::Str(t)) = e.props.get("text") {
                        out.push(t.clone());
                    }
                    e.props.values().for_each(|p| walk(p, out));
                }
                Value::List(items) => items.iter().for_each(|i| walk(i, out)),
                _ => {}
            }
        }
        let mut out = Vec::new();
        if let Some(e) = s.tree() {
            walk(&Value::Element(Box::new(e.clone())), &mut out);
        }
        out
    }

    #[test]
    fn streaming_and_case_sensitive_authorization_gate_effects() {
        let mut s = RenderSession::default();
        s.configure_tools(["read", "Save"]);
        let id = s.begin();
        assert!(s.push(
            id,
            "root = Stack([b, status])\nb = Button(\"go\", @Run(save))\nstatus = TextContent(save.status)\nitems = Query(\"read\", {}, [])\nsave = Mutation(\"save\", {})\n",
        ));
        assert!(!s.press("b"));
        assert!(s.drain_tools().is_empty());
        assert!(s.finish(id));
        assert_eq!(only(&mut s).tool, "read");
        assert_eq!(texts(&s), ["idle"]);
        assert!(s.press("b"));
        assert!(s.drain_tools().is_empty());
        let error = s
            .diagnostics()
            .iter()
            .find(|i| i.source == "mutation")
            .unwrap();
        assert_eq!(error.code, "tool-not-found");
        assert_eq!(error.tool_name.as_deref(), Some("save"));
        assert!(error.hint.as_deref().unwrap().contains("Save"));
        assert_eq!(texts(&s), ["error"]);
    }

    #[test]
    fn a_query_waits_for_the_results_it_reads() {
        let mut s = session(
            &["user", "fetch"],
            "root = Stack([])\nchild = Query(\"fetch\", {city: account.address.city}, {})\naccount = Query(\"user\", {}, {})",
        );
        let account = only(&mut s);
        assert_eq!(account.tool, "user");
        assert_eq!(s.tool_status()["__openui_loading"], json!(["account"]));
        assert!(s.complete_tool(account.id, Ok(json!({"address": {"city": "Oslo"}}))));
        let child = only(&mut s);
        assert_eq!(
            (child.tool.as_str(), child.args),
            ("fetch", json!({"city": "Oslo"}))
        );
    }

    #[test]
    fn a_new_fetch_supersedes_the_pending_one() {
        let mut s = session(
            &["config"],
            "root = Stack([f])\nf = Input(\"key\", null, null, null, $key)\nsource = Query(\"config\", {key: $key}, null)",
        );
        let first = only(&mut s);
        assert!(s.edit("f", "a"));
        let second = only(&mut s);
        assert_eq!(second.args, json!({"key": "a"}));
        assert!(!s.complete_tool(first.id, Ok(json!("stale"))));
        // Undrained calls are replaced before the host sees them.
        assert!(s.edit("f", "b"));
        assert!(s.edit("f", "c"));
        assert_eq!(only(&mut s).args, json!({"key": "c"}));
        assert!(!s.complete_tool(second.id, Ok(json!("stale"))));
    }

    #[test]
    fn the_pending_limit_defers_calls_until_one_completes() {
        let mut source = String::from("root = Stack([])\n");
        for i in 0..=MAX_PENDING {
            source.push_str(&format!("q{i} = Query(\"read\", {{}}, {{}})\n"));
        }
        let mut s = session(&["read"], &source);
        let batch = s.drain_tools();
        assert_eq!(batch.len(), MAX_PENDING);
        assert!(s.complete_tool(batch[0].id, Ok(Json::Null)));
        assert_eq!(only(&mut s).statement, format!("q{MAX_PENDING}"));
    }

    #[cfg(feature = "native")]
    #[test]
    fn an_intermediate_form_snapshot_preserves_tab_selection() {
        let mut s = session(
            &[],
            r#"root = Stack([tabs, form])
$hide = false
tabs = Tabs([first, $hide ? alternate : second])
alternate = TabItem("other", "Other", [TextContent("Other")])
first = TabItem("first", "First", [TextContent("One")])
second = TabItem("second", "Second", [TextContent("Two")])
form = Form("signup", Buttons([send]), [FormControl("City", Input("city"))])
send = Button("Send", Action([@Set($hide, true), @ToAssistant("submitted"), @Reset($hide)]))"#,
        );
        assert!(s.diagnostics().is_empty(), "{:?}", s.diagnostics());
        let tabs = s.mount.statements["tabs"];
        s.choose(tabs, "second".into());
        assert_eq!(s.mount.choices[&tabs], "second");
        assert!(s.press("send"));
        assert_eq!(s.drain_events().len(), 1);
        assert_eq!(s.mount.choices[&tabs], "second");
    }

    #[test]
    fn inline_custom_control_keeps_its_key_when_a_sibling_is_inserted() {
        let mut builder = crate::Library::builder();
        builder.define_control::<f64>("Rating", "Score").unwrap();
        let mut s = RenderSession::new(builder.build());
        assert!(s.replace(r#"root = Stack([Rating("score", $stars)])"#));
        let before: Vec<_> = s.mount.fields.keys().copied().collect();
        assert_eq!(before.len(), 1);
        assert!(s.update(r#"root = Stack([Rating("extra", $other), Rating("score", $stars)])"#));
        assert!(s.mount.fields.contains_key(&before[0]));
    }

    #[test]
    fn overdue_refresh_waits_for_an_in_flight_refetch() {
        let mut s = session(
            &["poll"],
            r#"root = Stack([input])
input = Input("search", null, null, null, $term)
q = Query("poll", {term: $term}, "none", 2)"#,
        );
        let start = Instant::now();
        s.tick(start);
        let first = only(&mut s);
        assert!(s.complete_tool(first.id, Ok(json!("old"))));
        assert!(s.edit("input", "latest"));
        let next = only(&mut s);
        s.tick(start + Duration::from_secs(2));
        assert_eq!(s.next_wake(), None);
        assert!(s.complete_tool(next.id, Ok(json!("new"))));
        assert_eq!(s.next_wake(), Some(start + Duration::from_secs(4)));
    }

    #[test]
    fn overdue_refetch_does_not_block_another_refresh() {
        let mut s = session(
            &["poll"],
            r#"root = Stack([input])
input = Input("search", null, null, null, $term)
slow = Query("poll", {term: $term}, "none", 2)
independent = Query("poll", {}, "none", 3)"#,
        );
        let start = Instant::now();
        s.tick(start);
        for call in s.drain_tools() {
            assert!(s.complete_tool(call.id, Ok(json!("old"))));
        }
        assert!(s.edit("input", "latest"));
        assert_eq!(only(&mut s).statement, "slow");
        s.tick(start + Duration::from_secs(2));
        let deadline = start + Duration::from_secs(3);
        let mut now = start + Duration::from_secs(2);
        while now < deadline {
            let wake = s.next_wake().expect("independent query needs a timer");
            assert!(wake > now && wake <= deadline + Duration::from_millis(16));
            s.tick(wake);
            now = wake;
        }
        assert_eq!(only(&mut s).statement, "independent");
        assert_eq!(s.next_wake(), None);
    }

    #[test]
    fn timed_refresh_keeps_previous_data_until_success() {
        let mut s = session(
            &["poll"],
            "root = Stack([TextContent(q)])\nq = Query(\"poll\", {}, \"none\", 2)",
        );
        let start = Instant::now();
        s.tick(start);
        let first = only(&mut s);
        assert!(s.complete_tool(first.id, Ok(json!("old"))));
        assert_eq!(texts(&s), ["old"]);
        assert_eq!(s.next_wake(), Some(start + Duration::from_secs(2)));
        s.tick(start + Duration::from_secs(1));
        assert!(s.drain_tools().is_empty());
        s.tick(start + Duration::from_secs(2));
        let refresh = only(&mut s);
        assert_eq!(s.next_wake(), None);
        // Never two timer-driven fetches of one query at once.
        s.tick(start + Duration::from_secs(7));
        assert!(s.drain_tools().is_empty());
        assert!(s.complete_tool(refresh.id, Err("offline".into())));
        assert_eq!(texts(&s), ["old"]);
        assert_eq!(s.tool_status()["__openui_errors"][0]["code"], "tool-error");
        s.tick(start + Duration::from_secs(9));
        let retry = only(&mut s);
        // A replaced reply ignores late results.
        assert!(s.replace(s.source().to_owned().as_str()));
        assert!(!s.complete_tool(retry.id, Ok(json!("wrong mount"))));
        let active = only(&mut s);
        assert!(s.complete_tool(active.id, Ok(json!("new"))));
        assert_eq!(texts(&s), ["new"]);
    }

    #[test]
    fn mutations_are_late_bound_exclusive_and_only_success_resumes() {
        let mut s = session(
            &["create"],
            "root = Stack([f, b])\n$title = \"default\"\nf = Input(\"t\", null, null, null, $title)\nb = Button(\"Save\", Action([@Run(save), @ToAssistant(\"saved\")]))\nsave = Mutation(\"create\", {title: $title})",
        );
        assert!(s.drain_tools().is_empty());
        assert!(s.edit("f", "edited"));
        assert!(s.press("b"));
        assert!(s.press("b"));
        let call = only(&mut s);
        assert_eq!(call.args, json!({"title": "edited"}));
        assert!(s.complete_tool(call.id, Err("denied".into())));
        assert!(s.drain_events().is_empty());
        let error = s
            .diagnostics()
            .iter()
            .find(|i| i.source == "mutation")
            .unwrap();
        assert_eq!(
            (error.code, error.message.as_str()),
            ("tool-error", "denied")
        );
        assert!(!s.complete_tool(call.id, Ok(Json::Null)));
        assert!(s.press("b"));
        let retry = only(&mut s);
        assert!(s.complete_tool(retry.id, Ok(json!(false))));
        assert_eq!(s.drain_events()[0].human_friendly_message, "saved");
        assert!(s.diagnostics().is_empty(), "{:?}", s.diagnostics());
    }
}
