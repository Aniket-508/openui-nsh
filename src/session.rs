use crate::{
    history,
    mount::{Context, Key, Mount, Node},
    tools::Tools,
};
use indexmap::IndexMap;
use openui_lang::{
    Element, Map, Plan, Problem, Stream, Value,
    parse::Parsed,
    problem::Source,
    runtime::{Effect, Event, Runtime},
};
use serde::Serialize;
use serde_json::{Value as Json, json};
use std::{
    collections::{HashMap, VecDeque},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Instant,
};
use url::Url;

#[path = "interactions.rs"]
mod interactions;

static NEXT: AtomicU64 = AtomicU64::new(1);
const MAX_SOURCE: usize = 1024 * 1024;
const MAX_EVENTS: usize = 128;

/// Identifies one stream. Chunks and results for an older stream are rejected.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct StreamId(u64);
fn fresh() -> StreamId {
    StreamId(NEXT.fetch_add(1, Ordering::Relaxed))
}

/// Where a response is in its lifecycle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Nothing loaded yet.
    Empty,
    /// Text is arriving; controls render, actions and queries wait.
    Streaming,
    /// Complete and interactive.
    Finished,
    /// Stopped by the host or a limit; what rendered stays visible but inert.
    Cancelled,
}

/// An action for the host: `continue_conversation`, `open_url` or a custom
/// action type. Serializes to the shape `@openuidev/react-lang` emits.
#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HostEvent {
    /// The event type, for example `continue_conversation`.
    #[serde(rename = "type")]
    pub kind: String,
    /// Text to show as the user's turn.
    pub human_friendly_message: String,
    /// Action parameters, such as `context` or `url`.
    pub params: Json,
    /// The form the action ran in, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub form_name: Option<String>,
    /// User-entered values. Treat as sensitive.
    pub form_state: Json,
}

/// A parser, runtime, tool or renderer problem, in the OpenUI diagnostic shape.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    /// `parser`, `runtime`, `query` or `mutation`.
    pub source: &'static str,
    /// A stable code such as `unknown-component` or `tool-not-found`.
    pub code: &'static str,
    /// The statement the problem belongs to.
    pub statement_id: Option<String>,
    /// The component the problem belongs to.
    pub component: Option<String>,
    /// The argument path, when known.
    pub path: Option<String>,
    /// A readable description.
    pub message: String,
    /// How to fix it, when known.
    pub hint: Option<String>,
    /// `warning` for recoverable problems; absent for errors.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub severity: Option<&'static str>,
    /// The tool involved in a failed query or mutation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_name: Option<String>,
}
impl Issue {
    pub(crate) fn new(code: &'static str, message: &str) -> Self {
        Self {
            source: "runtime",
            code,
            message: message.into(),
            statement_id: None,
            component: None,
            path: None,
            hint: None,
            severity: None,
            tool_name: None,
        }
    }
}
impl From<&Problem> for Issue {
    fn from(p: &Problem) -> Self {
        Self {
            source: match p.source {
                Source::Parser => "parser",
                Source::Runtime => "runtime",
                Source::Query => "query",
                Source::Mutation => "mutation",
            },
            code: p.code,
            statement_id: p.statement_id.clone(),
            component: p.component.clone(),
            path: p.path.clone(),
            message: p.message.clone(),
            hint: p.hint.clone(),
            severity: p.warning.then_some("warning"),
            tool_name: p.tool_name.clone(),
        }
    }
}

/// The state of one response: its stream, running page, user edits, pending
/// tools and host events. Keep one per independently mounted response; the
/// `Renderer` handle wraps it for NSH views.
pub struct RenderSession {
    pub(crate) views: crate::Library,
    generation: StreamId,
    parent: Key,
    phase: Phase,
    /// The decoded program, parsed as it arrives.
    stream: Stream,
    runtime: Runtime,
    /// Shared with the mounted NSH rows, which address their elements by path.
    tree: Option<Arc<Element>>,
    /// Problems evaluating `tree`.
    problems: Vec<Problem>,
    pub(crate) mount: Mount,
    /// Streamed text before decoding stored-message markers (spec §1.2).
    raw: String,
    tools: Tools,
    // Only the steps after a successful mutation, keyed by runtime fetch id.
    continuations: HashMap<u64, (Plan, Option<String>)>,
    /// The host's first and latest `tick`. The session never reads the
    /// clock itself, because `Instant::now` panics on `wasm32-unknown-unknown`.
    clock: Option<(Instant, Instant)>,
    wake_ms: Option<u64>,
    #[cfg(feature = "native")]
    events_revision: u64,
    #[cfg(feature = "native")]
    issues_revision: u64,
    events: Vec<HostEvent>,
    issues: Vec<Issue>,
    changed: bool,
    action_issue: Option<Issue>,
}

impl Default for RenderSession {
    fn default() -> Self {
        Self::new(crate::Library::default())
    }
}
impl RenderSession {
    /// A session parsing with `library`. Share one library across sessions by cloning it.
    pub fn new(views: crate::Library) -> Self {
        let generation = fresh();
        Self {
            runtime: Runtime::new(views.parser().clone()),
            views,
            generation,
            parent: Key(generation.0),
            phase: Phase::Empty,
            stream: Stream::new(),
            tree: None,
            problems: vec![],
            mount: Mount::default(),
            raw: String::new(),
            tools: Tools::default(),
            continuations: HashMap::new(),
            clock: None,
            wake_ms: None,
            #[cfg(feature = "native")]
            events_revision: 0,
            #[cfg(feature = "native")]
            issues_revision: 0,
            events: vec![],
            issues: vec![],
            changed: false,
            action_issue: None,
        }
    }
    /// The id of the current stream, as [`RenderSession::begin`] returned it.
    pub fn stream_id(&self) -> StreamId {
        self.generation
    }
    /// Where the response is in its lifecycle.
    pub fn phase(&self) -> Phase {
        self.phase
    }
    /// The library this session parses and renders with.
    pub fn library(&self) -> &crate::Library {
        &self.views
    }
    /// The running page: its parsed program, state store, queries and mutations.
    pub fn runtime(&self) -> &Runtime {
        &self.runtime
    }
    /// The decoded program text so far.
    pub fn source(&self) -> &str {
        self.stream.text()
    }
    /// A `$variable`, or a page-level form field as `{value, componentType}`.
    pub fn state(&self, name: &str) -> Option<&Value> {
        self.runtime.store().get(name)
    }
    /// Problems of the current response. Published once a stream finishes.
    pub fn diagnostics(&self) -> &[Issue] {
        &self.issues
    }
    /// The diagnostics if they changed since the last call.
    /// `Some(&[])` explicitly signals recovery from a previous error.
    pub fn take_diagnostics(&mut self) -> Option<&[Issue]> {
        std::mem::take(&mut self.changed).then_some(&self.issues)
    }
    /// Take the host events produced since the last call.
    pub fn drain_events(&mut self) -> Vec<HostEvent> {
        std::mem::take(&mut self.events)
    }
    #[cfg(feature = "native")]
    pub(crate) fn revisions(&self) -> (u64, u64, u64) {
        (
            self.events_revision,
            self.tools.revision(),
            self.issues_revision,
        )
    }

    /// The NSH `test_id` of the first mounted occurrence of a statement, for
    /// tests and host automation.
    pub fn widget_key(&self, statement: &str) -> Option<String> {
        self.mount.statements.get(statement).map(|key| key.id())
    }
    /// OpenUI Lang §9.2 source of the current render, not of the original text:
    /// named components keep their statements, bindings stay `$variables`, and
    /// the current `$variable` values follow. `None` while nothing renders.
    pub fn rendered(&self) -> Option<String> {
        let state: Map = self
            .runtime
            .store()
            .snapshot()
            .into_iter()
            .filter(|(name, _)| name.starts_with('$'))
            .collect();
        let tree = self.tree.as_ref()?;
        Some(openui_lang::serialize::program(
            tree,
            &state,
            self.views.parser(),
        ))
    }
    /// The evaluated root component at the current state, if one renders.
    pub fn tree(&self) -> Option<&Element> {
        self.tree.as_deref()
    }
    #[cfg(feature = "native")]
    pub(crate) fn root(&self) -> Option<crate::mount::Row> {
        let row = crate::mount::Row::root(self.parent, self.tree.clone()?);
        (!self.mount.hidden.contains(&row.key)).then_some(row)
    }
    pub(crate) fn active(&self) -> bool {
        matches!(self.phase, Phase::Streaming | Phase::Finished)
    }
    fn detach(&mut self) {
        self.generation = fresh();
        self.wake_ms = None;
        self.tools.reset();
        self.continuations.clear();
        self.events.clear();
        self.action_issue = None;
    }
    /// A fresh runtime: no tool results or suspended plans. `keep` carries
    /// over what the user changed.
    fn reset_runtime(&mut self, keep: bool) {
        self.continuations.clear();
        self.wake_ms = None;
        let mut runtime = Runtime::new(self.views.parser().clone());
        if keep {
            runtime.restore(&self.runtime.store().changed(), IndexMap::new());
        }
        self.runtime = runtime;
    }
    fn start(&mut self, keep: bool) {
        self.detach();
        self.reset_runtime(keep);
        self.stream = Stream::new();
        self.raw.clear();
        if !keep {
            self.parent = Key(self.generation.0);
            self.mount = Mount::default();
        }
    }
    /// Start a new mounted response. Old tokens cannot append to it.
    pub fn begin(&mut self) -> StreamId {
        self.start(false);
        self.publish(vec![]);
        self.phase = Phase::Streaming;
        let parsed = self.stream.push("", false, self.views.parser());
        self.set_program(parsed);
        self.refresh();
        self.generation
    }
    /// Feed one ordered batch of decoded text deltas, typically once per frame.
    /// `]]>openui:` marker lines are decoded as in a stored message.
    #[must_use]
    pub fn push(&mut self, id: StreamId, delta: &str) -> bool {
        if !self.append(id, delta) {
            return false;
        }
        self.flush();
        self.active()
    }

    pub(crate) fn append(&mut self, id: StreamId, delta: &str) -> bool {
        if self.generation != id || self.phase != Phase::Streaming {
            return false;
        }
        if self.raw.len().saturating_add(delta.len()) > MAX_SOURCE {
            return self.overflow();
        }
        self.raw.push_str(delta);
        true
    }

    pub(crate) fn flush(&mut self) {
        if self.advance(false) {
            self.refresh();
        }
    }

    /// End stream `id`: parse the rest, run queries and enable actions.
    #[must_use]
    pub fn finish(&mut self, id: StreamId) -> bool {
        if self.generation != id || self.phase != Phase::Streaming {
            return false;
        }
        self.phase = Phase::Finished;
        self.advance(true);
        self.refresh();
        self.active()
    }
    /// Bring the parser up to the decoded program. A regenerated `content`
    /// section restarts parsing in place, keeping user state.
    fn advance(&mut self, end: bool) -> bool {
        let parsed = {
            let decoded = if end {
                history::decode(&self.raw)
            } else {
                history::decode_partial(&self.raw)
            };
            if !end && decoded.program == self.stream.text() {
                return false;
            }
            self.stream.set(&decoded.program, end, self.views.parser())
        };
        // The runtime initializes new defaults but retains removed ones.
        // A regenerated response must carry over only actual edits.
        if self
            .runtime
            .parsed()
            .state
            .keys()
            .any(|k| !parsed.state.contains_key(k))
        {
            self.reset_runtime(true);
        }
        self.set_program(parsed);
        true
    }
    /// Stop stream `id`. What rendered stays visible but inert.
    #[must_use]
    pub fn cancel(&mut self, id: StreamId) -> bool {
        if self.generation != id || self.phase != Phase::Streaming {
            return false;
        }
        self.detach();
        self.phase = Phase::Cancelled;
        true
    }
    fn overflow(&mut self) -> bool {
        self.detach();
        self.phase = Phase::Cancelled;
        self.publish(vec![Issue::new(
            "limit-exceeded",
            "OpenUI response exceeds 1 MiB",
        )]);
        false
    }
    /// Load a new, complete response, discarding any previous user state.
    /// `]]>openui:` marker lines are decoded; stored context is ignored.
    #[must_use]
    pub fn replace(&mut self, source: &str) -> bool {
        self.load(&history::decode(source).program, false, None)
    }
    /// Replace the source of the same response, retaining user edits and control identity.
    #[must_use]
    pub fn update(&mut self, source: &str) -> bool {
        self.load(&history::decode(source).program, true, None)
    }
    fn load(&mut self, source: &str, keep: bool, context: Option<&Json>) -> bool {
        if source.len() > MAX_SOURCE {
            return self.overflow();
        }
        self.start(keep);
        self.phase = Phase::Finished;
        if let Some(ctx) = context {
            self.restore(ctx);
        }
        let parsed = self.stream.set(source, true, self.views.parser());
        self.set_program(parsed);
        self.refresh();
        self.active()
    }
    /// Invoke only after an edit response has finished streaming.
    #[must_use]
    pub fn apply_patch(&mut self, patch: &str) -> bool {
        if self.phase != Phase::Finished {
            return false;
        }
        if patch.len() > MAX_SOURCE {
            return self.overflow();
        }
        let next = history::merge(self.source(), patch);
        self.update(&next)
    }
    /// The program in stored-message form, with what the user changed
    /// (`$variables` and form fields) as its context.
    pub fn stored_message(&self) -> String {
        let state = Value::Map(self.runtime.store().changed()).to_json();
        history::encode(
            self.source(),
            Some(&self.views.identity()),
            Some(&json!({ "formState": state })),
            self.phase == Phase::Finished,
        )
    }
    /// Unfinished marked history is display-only. Explicitly resume with a new stream instead of firing tools.
    #[must_use]
    pub fn load_message(&mut self, text: &str) -> bool {
        if text.len() > MAX_SOURCE * 2 {
            return self.overflow();
        }
        let msg = history::decode(text);
        let lib = &self.views;
        if msg
            .library
            .as_deref()
            .is_some_and(|id| id != lib.id() && id != lib.identity())
            || msg
                .library_version
                .as_deref()
                .is_some_and(|version| version != lib.version())
        {
            self.detach();
            self.phase = Phase::Cancelled;
            self.publish(vec![Issue::new(
                "library-mismatch",
                "Stored response requires a different library",
            )]);
            return false;
        }
        if msg.marked && !msg.complete {
            let id = self.begin();
            if let Some(ctx) = &msg.context {
                self.restore(ctx);
            }
            return self.push(id, &msg.program) && self.cancel(id);
        }
        self.load(&msg.program, false, msg.context.as_ref())
    }
    /// Stored `formState`: `$variables`, page-level fields and forms, as the
    /// runtime's store holds them.
    fn restore(&mut self, ctx: &Json) {
        let Some(state) = ctx.get("formState").and_then(Json::as_object) else {
            return;
        };
        let state: Map = state
            .iter()
            .map(|(name, v)| (name.clone(), Value::from_json(v)))
            .collect();
        self.runtime.restore(&state, IndexMap::new());
    }
    /// Hand a new parse to the runtime; queries run once the stream has ended.
    fn set_program(&mut self, parsed: Parsed) {
        let effects = self
            .runtime
            .set_program(parsed, self.phase == Phase::Streaming);
        self.run(effects);
    }
    /// Carry out the runtime's effects: tool fetches go to the host queue (or
    /// fail at once when unauthorized), host events to the event queue.
    fn run(&mut self, effects: Vec<Effect>) {
        let mut effects = VecDeque::from(effects);
        while let Some(effect) = effects.pop_front() {
            match effect {
                Effect::Fetch {
                    id,
                    statement,
                    tool,
                    args,
                    mutation,
                } => {
                    if let Err(error) = self.tools.submit(id, statement, tool, &args, mutation) {
                        self.continuations.remove(&id);
                        let now = self.clock();
                        effects.extend(self.runtime.deliver(id, Err(error), now));
                    }
                }
                Effect::Event(event) => self.emit(event),
                Effect::Wake { at_ms } => self.wake_ms = self.next_check(at_ms),
                Effect::Redraw => {}
            }
        }
    }
    fn next_check(&self, at_ms: u64) -> Option<u64> {
        let now = self.clock();
        if at_ms > now {
            return Some(at_ms);
        }
        // The runtime reports only the minimum, including stale deadlines
        // of in-flight refetches. Check once per frame while another timed
        // query may be due, otherwise wait for tool delivery.
        self.runtime
            .parsed()
            .queries
            .iter()
            .any(|q| q.refresh.is_some() && !self.runtime.query_status(&q.id).0)
            .then(|| now.saturating_add(16))
    }

    fn emit(&mut self, event: Event) {
        if event.kind == "open_url"
            && !event
                .params
                .get("url")
                .and_then(Value::as_str)
                .and_then(|url| Url::parse(url).ok())
                .is_some_and(|u| {
                    matches!(u.scheme(), "https" | "http")
                        && u.has_host()
                        && u.username().is_empty()
                        && u.password().is_none()
                })
        {
            self.action_issue = Some(Issue::new(
                "unsafe-url",
                "Only HTTP(S) links without credentials are allowed",
            ));
            return;
        }
        if self.events.len() >= MAX_EVENTS {
            self.action_issue = Some(Issue::new("limit-exceeded", "Host event queue is full"));
            return;
        }
        self.events.push(HostEvent {
            kind: event.kind,
            human_friendly_message: event.message,
            params: Value::Map(event.params).to_json(),
            form_name: event.form_name,
            form_state: event.form_state.to_json(),
        });
        #[cfg(feature = "native")]
        {
            self.events_revision = self.events_revision.wrapping_add(1);
        }
    }
    /// Milliseconds on the runtime's clock: from the host's first `tick` to its
    /// latest, or 0 before any tick.
    fn clock(&self) -> u64 {
        self.clock.map_or(0, |(epoch, now)| {
            now.saturating_duration_since(epoch).as_millis() as u64
        })
    }
    fn build_mount(&self, tree: Option<&Element>) -> Mount {
        let cx = Context {
            previous: &self.mount,
            runtime: &self.runtime,
            library: &self.views,
        };
        let root = tree.map(|e| Node::root(self.parent, e));
        Mount::build(root, cx)
    }
    fn refresh(&mut self) {
        let (tree, problems) = self.runtime.tree();
        self.mount = self.build_mount(tree.as_ref());
        self.tree = tree.map(Arc::new);
        self.problems = problems;
        if self.phase == Phase::Finished {
            self.report();
        }
    }
    fn report(&mut self) {
        let mut issues: Vec<_> = self
            .runtime
            .parsed()
            .errors
            .iter()
            .chain(&self.problems)
            .map(Issue::from)
            .collect();
        issues.extend(self.mount.issues.iter().cloned());
        issues.extend(self.tools.diagnostics().cloned());
        issues.extend(self.action_issue.iter().cloned());
        self.publish(issues);
    }
    fn publish(&mut self, issues: Vec<Issue>) {
        if self.issues != issues {
            self.issues = issues;
            self.changed = true;
            #[cfg(feature = "native")]
            {
                self.issues_revision = self.issues_revision.wrapping_add(1);
            }
        }
    }
    #[cfg(feature = "native")]
    /// Select a tab, or open an accordion section ("" closes all).
    pub(crate) fn choose(&mut self, key: Key, value: String) {
        if self.active()
            && let Some(choice) = self.mount.choices.get_mut(&key)
            && *choice != value
        {
            *choice = value;
            self.refresh();
        }
    }
    #[cfg(feature = "native")]
    /// Write a `$binding` from a native control that has no field, e.g. a dismissed Callout.
    pub(crate) fn set_binding(&mut self, name: &str, value: Value) {
        if self.active() {
            let effects = self.runtime.write(name, value);
            self.run(effects);
            self.refresh();
        }
    }
}
