//! OPENUI_FILE=examples/tickets.oui cargo run --locked --example renderer
mod desktop;

use nsh_base::theme;
use nsh_core::prelude::*;
use openui_nsh::{RenderSession, Renderer, render};

const WINDOW_SIZE: (f32, f32) = (580., 700.);

fn content() -> impl IntoElement {
    let mut session = RenderSession::new();
    let source = std::env::var_os("OPENUI_FILE").map_or_else(
        || Ok(include_str!("signup.oui").to_owned()),
        std::fs::read_to_string,
    );
    let Ok(source) = source else {
        return text(format!("Cannot read OPENUI_FILE: {}", source.unwrap_err()))
            .text_color(|| theme().destructive)
            .into_element();
    };
    session.replace(&source);
    for issue in session.diagnostics() {
        eprintln!("{}: {}", issue.code, issue.message);
    }
    let renderer = Renderer::new(session);
    let last = signal(String::new());
    effect(move || {
        for event in renderer.drain_events() {
            last.set(serde_json::to_string_pretty(&event).unwrap());
        }
    });
    scroll()
        .flex_1()
        .bg(|| theme().background)
        .child(
            view().gap_4().p_5().child(render(renderer)).child(
                text(move || last.get())
                    .text_sm()
                    .text_color(|| theme().muted_foreground),
            ),
        )
        .into_element()
}

fn main() -> impl std::process::Termination {
    desktop::run()
}
