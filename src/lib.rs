//! Native NSH views for streaming [OpenUI Lang](https://www.openui.com/docs/openui-lang/specification).
//!
//! Create a [`Renderer`] inside an NSH component and mount it once with
//! [`render`]. Feed it a complete response with [`Renderer::set_source`], or
//! stream decoded text with [`Renderer::begin`], [`Renderer::push`] and
//! [`Renderer::finish`]. Controls keep focus and typed text while the response
//! streams. User actions become [`HostEvent`]s that the host drains with
//! [`Renderer::drain_events`]; the renderer never opens URLs, sends data or
//! runs tools on its own.
//!
//! The built-in [`Library`] matches the official `openuiLibrary` by name and
//! argument order. Register application components with [`Library::register`]
//! and export the ordered LibrarySpec for the model prompt with
//! [`Library::spec`].
//!
//! The renderer draws with your app's NSH theme. [`theme::tokens`] is
//! shadcn/ui's black-and-white zinc theme the examples use.
//!
//! The language itself (parsing, streaming, evaluation, state, queries,
//! mutations and actions) is [`openui_lang`]; this crate mounts its pages as
//! native views and connects them to the host.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod catalog;
mod component;
pub mod history;
mod mount;
mod registry;
mod renderer;
mod session;
pub mod theme;
mod tools;
mod view;

pub use component::{ComponentDef, Param, Type};
pub use nsh_base;
pub use nsh_core;
pub use openui_lang;
pub use openui_lang::Value;
pub use registry::{Library, Props, RegistrationError};
pub use renderer::{Renderer, StreamHandle};
pub use session::{HostEvent, Issue, Phase, RenderSession, StreamId};
pub use tools::ToolCall;
pub use view::render;
