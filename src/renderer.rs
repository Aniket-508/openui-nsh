use crate::{HostEvent, Issue, Library, RenderSession, StreamId, ToolCall};
use nsh_core::prelude::*;

/// A reactive handle to one response's [`RenderSession`]. It is `Copy`, so
/// handlers and bindings capture it freely. Create it inside an NSH component
/// (it belongs to that component's reactive owner) and mount it once with
/// [`render`](crate::render).
///
/// Methods that feed text return `true` while the response is live: the call
/// was accepted and the response was not cancelled (for example by the 1 MiB
/// source limit). A rejected or fatal call leaves details in
/// [`Renderer::diagnostics`].
///
/// ```no_run
/// use openui_nsh::{Library, Renderer, nsh_core::prelude::*, render};
///
/// #[component]
/// fn Reply() -> impl IntoElement {
///     let reply = Renderer::new(Library::default());
///     reply.begin();
///     reply.push("root = Stack([greeting])\n");
///     reply.push("greeting = TextContent(\"Hello\")");
///     reply.finish();
///     render(reply)
/// }
/// ```
#[derive(Clone, Copy)]
pub struct Renderer {
    session: Stored<RenderSession>,
    changed: Signal<()>,
}

impl Renderer {
    /// An empty response that parses and renders with `library`. Share one
    /// registered library across renderers by cloning it.
    pub fn new(library: Library) -> Self {
        Self::from_session(RenderSession::new(library))
    }

    /// Wrap a session prepared outside the view, for example restored history.
    pub fn from_session(session: RenderSession) -> Self {
        Self {
            session: stored(session),
            changed: signal_with((), SignalEquals::Never),
        }
    }

    /// Read the session. Inside a binding or effect, the read subscribes to
    /// every later [`Renderer::update`].
    pub fn with<R>(self, read: impl FnOnce(&RenderSession) -> R) -> R {
        self.changed.get();
        self.session.with(|s| read(s))
    }

    /// Read without subscribing, for values fixed for the session's lifetime.
    pub(crate) fn peek<R>(self, read: impl FnOnce(&RenderSession) -> R) -> R {
        self.session.with(|s| read(s))
    }

    /// Change the session and publish one update to the mounted view.
    pub fn update<R>(self, change: impl FnOnce(&mut RenderSession) -> R) -> R {
        let result = self.session.with(change);
        self.changed.set(());
        result
    }

    /// Load a complete response, discarding previous user state.
    pub fn set_source(self, source: &str) -> bool {
        self.update(|s| s.replace(source))
    }

    /// Start a fresh response. Keep the id when several producers may write:
    /// `update(|s| s.push(id, delta))` rejects chunks of an older stream.
    pub fn begin(self) -> StreamId {
        self.update(RenderSession::begin)
    }

    /// Append a decoded text delta to the current stream. Batch tokens once per frame.
    pub fn push(self, delta: &str) -> bool {
        self.update(|s| s.push(s.stream_id(), delta))
    }

    /// End the current stream. Queries run and buttons enable only after this.
    pub fn finish(self) -> bool {
        self.update(|s| s.finish(s.stream_id()))
    }

    /// Abort the current stream. What rendered stays visible but inert.
    pub fn cancel(self) -> bool {
        self.update(|s| s.cancel(s.stream_id()))
    }

    /// Take the host events produced since the last call. Call it from an NSH
    /// effect: the read subscribes, and draining does not publish an update.
    pub fn drain_events(self) -> Vec<HostEvent> {
        self.changed.get();
        self.session.with(RenderSession::drain_events)
    }

    /// Take authorized tool requests for the host to resolve outside the view.
    /// Return each result with `update(|s| s.complete_tool(id, result))`.
    pub fn drain_tools(self) -> Vec<ToolCall> {
        self.changed.get();
        self.session.with(RenderSession::drain_tools)
    }

    /// Parser, validation and runtime problems of the current response.
    pub fn diagnostics(self) -> Vec<Issue> {
        self.with(|s| s.diagnostics().to_vec())
    }
}

impl std::fmt::Debug for Renderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.session.with(|s| {
            f.debug_struct("Renderer")
                .field("phase", &s.phase())
                .field("source_len", &s.source().len())
                .field("diagnostics", &s.diagnostics().len())
                .finish_non_exhaustive()
        })
    }
}
