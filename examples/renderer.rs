//! OPENUI_FILE=examples/showcase.oui cargo run --locked --example renderer
mod desktop;

use nsh_base::theme;
use nsh_core::prelude::*;
use openui_nsh::{Library, Renderer, render};

const WINDOW_SIZE: (f32, f32) = (580., 700.);

fn content() -> impl IntoElement {
    let source = std::env::var_os("OPENUI_FILE").map_or_else(
        || Ok(include_str!("signup.oui").to_owned()),
        std::fs::read_to_string,
    );
    let source = match source {
        Ok(source) => source,
        Err(error) => {
            return text(format!("Cannot read OPENUI_FILE: {error}"))
                .p_5()
                .text_color(|| theme().destructive)
                .into_element();
        }
    };
    let renderer = Renderer::new(Library::default());
    if !renderer.set_source(&source) {
        eprintln!("Response rejected: {:?}", renderer.diagnostics());
    }
    let message = signal(String::new());
    effect(move || {
        if let Some(event) = renderer.drain_events().pop() {
            message.set(format!(
                "Local event: {} {}",
                event.kind, event.human_friendly_message
            ));
        }
    });
    scroll()
        .flex_1()
        .bg(|| theme().background)
        .child(
            view()
                .gap_4()
                .p_5()
                .child(render(renderer))
                .child(
                    text(move || message.get())
                        .test_id("event")
                        .text_sm()
                        .text_color(|| theme().muted_foreground)
                        .select_text(),
                )
                .child(dynamic(move || {
                    let mut issues = view().gap_1();
                    for issue in renderer.diagnostics() {
                        issues = issues.child(
                            text(format!("{}: {}", issue.code, issue.message))
                                .text_sm()
                                .text_color(|| theme().destructive),
                        );
                    }
                    issues
                })),
        )
        .into_element()
}

fn main() -> impl std::process::Termination {
    desktop::run()
}
