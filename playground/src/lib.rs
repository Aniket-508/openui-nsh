//! The docs playground: the renderer built for the browser with NSH's web
//! backend. The page drives it with `player.hostEvent(name, text)`
//! (`replace`, `begin`, `push`, `finish`) and hears diagnostics and host
//! events through the player's `host.post`.
#![cfg(target_arch = "wasm32")]

use nsh_core::prelude::*;
use openui_nsh::{Library, Renderer, nsh_base::theme, render};
use serde_json::json;

#[component]
fn Preview() -> impl IntoElement {
    let ui = Renderer::new(Library::default());
    let text = |payload: &serde_json::Value| payload.as_str().unwrap_or_default().to_owned();
    on_host_event("replace", move |source| {
        ui.set_source(&text(source));
    });
    on_host_event("begin", move |_| {
        ui.begin();
    });
    on_host_event("push", move |delta| {
        ui.push(&text(delta));
    });
    on_host_event("finish", move |_| {
        ui.finish();
    });
    effect(move || host_post("diagnostics", json!(ui.diagnostics())));
    effect(move || {
        for event in ui.drain_events() {
            host_post("action", json!(event));
        }
    });
    scroll()
        .flex_1()
        .bg(|| theme().background)
        .child(view().w_full().p_4().child(render(ui)))
}

nsh_platform_web::rust_app!(
    vec![openui_nsh::nsh_base::registry()],
    nsh_core::element::Root::of::<Preview>()
        .tokens(openui_nsh::theme::tokens())
        .capabilities_json(r#"{"host": ["diagnostics", "action"]}"#)
);
