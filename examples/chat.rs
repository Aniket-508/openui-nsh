//! A one-turn, offline chat. Each prompt streams a bundled OpenUI program into a fresh response.
mod desktop;

use nsh_base::{button, input, theme};
use nsh_core::{
    element::{ImageSrc, StyleRefinement},
    prelude::*,
};
use openui_nsh::{HostEvent, Library, Phase, RenderSession, Renderer, StreamId, render};
use std::{sync::LazyLock, time::Duration};

struct Example {
    name: &'static str,
    prompt: &'static str,
    keywords: &'static [&'static str],
    program: &'static str,
    binding: Option<&'static str>,
}

const EXAMPLES: [Example; 4] = [
    Example {
        name: "Orders",
        prompt: "Show me this week's orders by region.",
        keywords: &["order", "sales", "region"],
        program: include_str!("insights.oui"),
        binding: Some("$region"),
    },
    Example {
        name: "Sign up",
        prompt: "Make a sign-up form for the waitlist.",
        keywords: &["sign", "form", "waitlist"],
        program: include_str!("signup.oui"),
        binding: None,
    },
    Example {
        name: "Tickets",
        prompt: "Help me price tickets for demo night.",
        keywords: &["ticket", "pass", "guest"],
        program: include_str!("tickets.oui"),
        binding: Some("$guests"),
    },
    Example {
        name: "Launch",
        prompt: "Give me the launch brief for Friday.",
        keywords: &["launch", "brief", "release"],
        program: include_str!("showcase.oui"),
        binding: None,
    },
];

#[derive(Clone, Copy)]
struct Chat {
    renderer: Renderer,
    playback: Signal<(usize, StreamId)>,
    question: Signal<SharedString>,
    draft: Signal<String>,
    hint: Signal<bool>,
    event: Signal<Option<HostEvent>>,
    transcript: ElementRef,
}

impl Chat {
    fn play(self, index: usize, question: SharedString) {
        batch(|| {
            self.question.set(question);
            self.draft.set(String::new());
            self.hint.set(false);
            self.event.set(None);
            self.playback.set((index, self.renderer.begin()));
        });
        self.transcript.scroll_to(point(px(0.), px(0.)), false);
    }

    fn send(self, prompt: &str) {
        let prompt = prompt.trim();
        if prompt.is_empty() {
            return;
        }
        let lower = prompt.to_ascii_lowercase();
        let index = EXAMPLES
            .iter()
            .position(|example| example.keywords.iter().any(|&word| lower.contains(word)));
        if let Some(index) = index {
            self.play(index, prompt.to_owned().into());
        } else {
            self.hint.set(true);
        }
    }
}

const WINDOW_SIZE: (f32, f32) = (1120., 760.);

fn content() -> impl IntoElement {
    let renderer = Renderer::new(Library::default());
    let chat = Chat {
        renderer,
        playback: signal((0, renderer.begin())),
        question: signal(EXAMPLES[0].prompt.into()),
        draft: signal(String::new()),
        hint: signal(false),
        event: signal(None),
        transcript: element_ref(),
    };

    // Each replay gets its own effect-owned task, even when replaying the same preset.
    // Changing the stream drops the previous task and its pending timer.
    effect(move || {
        let (index, id) = chat.playback.get();
        spawn(async move {
            for line in EXAMPLES[index].program.split_inclusive('\n') {
                if !renderer.update(|session| session.push(id, line)) {
                    return;
                }
                timer(Duration::from_millis(150)).await;
            }
            // Problems with the finished reply surface in the inspector's diagnostics.
            renderer.update(|session| session.finish(id));
        });
    });
    effect(move || {
        if let Some(event) = renderer.drain_events().pop() {
            chat.event.set(Some(event));
            chat.transcript.scroll_to_end(true);
        }
    });

    view()
        .flex_1()
        .inline_style(|| {
            let layout = StyleRefinement::default();
            if window().width < px(840.) {
                layout.flex_col()
            } else {
                layout.flex_row()
            }
        })
        .bg(|| theme().background)
        .child(
            view()
                .flex_1()
                .flex_grow(1.25)
                .min_w(px(0.))
                .min_h(px(0.))
                .bg(|| theme().sidebar)
                .child(header(chat))
                .child(transcript(chat))
                .child(composer(chat)),
        )
        .child(inspector(chat))
}

/// The OpenUI dog, cut from the official wordmark.
fn mark(size: f32) -> impl IntoElement {
    static MARK: LazyLock<ImageSrc> =
        LazyLock::new(|| ImageSrc::svg_markup(include_str!("openui-mark.svg")));
    svg(MARK.clone()).size(px(size))
}

/// The dog in a small bordered circle, used as the assistant's avatar.
fn avatar() -> View {
    view()
        .size(px(32.))
        .rounded_full()
        .flex_row()
        .items_center()
        .justify_center()
        .bg(|| theme().background)
        .border_1()
        .border_color(|| theme().border)
        .child(mark(22.))
}

fn header(chat: Chat) -> View {
    let mut presets = view()
        .flex_row()
        .gap_1()
        .p_1()
        .rounded(px(12.))
        .bg(|| theme().muted);
    for (index, example) in EXAMPLES.iter().enumerate() {
        let active = move || chat.playback.get().0 == index;
        presets = presets.child(
            button()
                .test_id(&format!("demo-{index}"))
                .selected(active)
                .on_press(move || chat.play(index, example.prompt.into()))
                .px_3()
                .py_2()
                .rounded(px(8.))
                .bg(move || {
                    if active() {
                        theme().card
                    } else {
                        theme().muted
                    }
                })
                .hover(|s| s.bg(|| theme().card.opacity(0.7)))
                .active(|s| s.opacity(0.65))
                .child(
                    text(example.name)
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || {
                            if active() {
                                theme().card_foreground
                            } else {
                                theme().muted_foreground
                            }
                        }),
                ),
        );
    }
    view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_3()
        .px_6()
        .py_4()
        .bg(|| theme().background)
        .border_b_1()
        .border_b_color(|| theme().border)
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(mark(34.))
                .child(
                    text("OpenUI for NSH")
                        .text_size(px(17.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(|| theme().foreground),
                ),
        )
        .child(presets)
}

fn transcript(chat: Chat) -> impl IntoElement {
    scroll()
        .flex_1()
        .min_h(px(0.))
        .element_ref(&chat.transcript)
        .child(
            view()
                .w_full()
                .px_6()
                .py_3()
                .gap_3()
                .child(
                    view()
                        .self_end()
                        .max_w(percentage(0.9))
                        .rounded(px(16.))
                        .px_4()
                        .py_3()
                        .bg(|| theme().muted)
                        .child(
                            text(chat.question)
                                .test_id("question")
                                .text_size(px(15.))
                                .line_height(px(21.))
                                .text_color(|| theme().foreground)
                                .select_text(),
                        ),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(avatar())
                        .child(
                            text("NSH")
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(|| theme().foreground),
                        ),
                )
                .child(
                    view()
                        .test_id("reply")
                        .w_full()
                        .p_4()
                        .rounded(px(16.))
                        .bg(|| theme().card)
                        .border_1()
                        .border_color(|| theme().border)
                        .child(render(chat.renderer)),
                )
                .child(dynamic(move || {
                    chat.event.with(|event| {
                        event.as_ref().map(|event| {
                            text(format!(
                                "Received locally: {}",
                                event.human_friendly_message
                            ))
                            .test_id("receipt")
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(|| theme().foreground)
                        })
                    })
                })),
        )
}

fn composer(chat: Chat) -> View {
    view()
        .px_6()
        .pb_4()
        .gap_2()
        .child(
            view()
                .flex_row()
                .items_center()
                .p_2()
                .rounded(px(16.))
                .bg(|| theme().background)
                .border_1()
                .border_color(|| theme().input)
                .child(
                    input()
                        .test_id("composer")
                        .label("Ask about orders, sign up, tickets or the launch")
                        .placeholder("Ask about orders, sign up, tickets or the launch…")
                        .placeholder_color(|| color(theme().muted_foreground))
                        .value(chat.draft)
                        .on_change(move |value: &str| {
                            chat.hint.set(false);
                            chat.draft.set(value.to_owned());
                        })
                        .on_submit(move |value: &str| chat.send(value))
                        .flex_1()
                        .min_w(px(0.))
                        .px_3()
                        .py_2()
                        .text_size(px(15.))
                        .text_color(|| theme().foreground),
                )
                .child(
                    button()
                        .test_id("send")
                        .on_press(move || chat.draft.with_untracked(|value| chat.send(value)))
                        .disabled(move || chat.draft.with(|value| value.trim().is_empty()))
                        .disabled_style(|s| s.opacity(0.4))
                        .hover(|s| s.opacity(0.85))
                        .active(|s| s.opacity(0.65))
                        .rounded(|| theme().radius)
                        .px_4()
                        .py_2()
                        .bg(|| theme().primary)
                        .child(
                            text("Send")
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(|| theme().primary_foreground),
                        ),
                ),
        )
        .child(
            text(move || {
                if chat.hint.get() {
                    "Try one of the four local topics: orders, sign up, tickets or the launch."
                } else {
                    "Offline demo  /  Each prompt replays a sample response."
                }
            })
            .text_size(px(12.))
            .text_color(move || {
                if chat.hint.get() {
                    theme().destructive
                } else {
                    theme().muted_foreground
                }
            }),
        )
}

// shadcn-style monochrome highlighting: names, components, references and
// numbers stand out in white, strings in light zinc, punctuation recedes. Static
// slices keep the inspector independent of a borrow of the stream parser.
const INK: u32 = 0xfafafa;
const STRING: u32 = 0xd4d4d8;
const QUIET: u32 = 0x71717a;

fn strong(part: &'static str) -> Text {
    text(part)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(INK))
}

fn source_line(mut line: &'static str) -> Text {
    let mut code = text("")
        .font_family("ui-monospace")
        .text_size(px(13.))
        .line_height(px(21.))
        .text_color(rgb(QUIET));
    if let Some((name, rest)) = line.split_once(" = ") {
        code = code.child(strong(name)).child(" = ");
        line = rest;
    }
    while let Some(start) = line.find(|c: char| {
        matches!(c, '"' | '$' | '@') || c.is_ascii_uppercase() || c.is_ascii_digit()
    }) {
        if start != 0 {
            code = code.child(&line[..start]);
        }
        line = &line[start..];
        if let Some(literal) = line.strip_prefix('"') {
            let len = literal.find('"').map_or(line.len(), |i| i + 2);
            code = code.child(text(&line[..len]).text_color(rgb(STRING)));
            line = &line[len..];
            continue;
        }
        let len = line[1..]
            .find(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '.')
            .map_or(line.len(), |i| i + 1);
        code = code.child(strong(&line[..len]));
        line = &line[len..];
    }
    code.child(line)
}

fn source(chat: Chat) -> impl IntoElement {
    let code = element_ref();
    let bytes = computed(move || chat.renderer.with(|session| session.source().len()));
    effect(move || {
        bytes.get();
        code.scroll_to_end(false);
    });
    scroll()
        .flex_1()
        .min_h(px(0.))
        .element_ref(&code)
        .child(dynamic(move || {
            let mut lines = view().w_full().py_4().selectable(true).test_id("source");
            let mut end = 0;
            // Each statement mounts only once, when the session accepts its last byte.
            for line in EXAMPLES[chat.playback.get().0]
                .program
                .split_inclusive('\n')
            {
                end += line.len();
                lines = lines.child(when(
                    move || bytes.get() >= end,
                    move || source_line(line.trim_end_matches('\n')),
                ));
            }
            lines
        }))
}

fn status(chat: Chat) -> View {
    view()
        .rounded(px(12.))
        .p_4()
        .gap_2()
        .bg(rgb(0x111113))
        .border_1()
        .border_color(|| theme().border.dark)
        .child(dynamic(move || {
            EXAMPLES[chat.playback.get().0].binding.map(|name| {
                view()
                    .gap_1()
                    .child(
                        text("Live binding")
                            .test_id("binding-label")
                            .text_size(px(13.))
                            .text_color(|| theme().muted_foreground.dark),
                    )
                    .child(
                        text(move || {
                            chat.renderer.with(|session| match session.state(name) {
                                Some(value) => format!("{name} = {}", value.to_json()),
                                None => format!("{name} …"),
                            })
                        })
                        .test_id("binding-value")
                        .font_family("ui-monospace")
                        .text_size(px(14.))
                        .text_color(|| theme().foreground.dark)
                        .select_text(),
                    )
            })
        }))
        .child(dynamic(move || {
            chat.event.with(|event| {
                if let Some(event) = event {
                    Some(
                        view()
                            .gap_1()
                            .child(
                                text(format!("Host event  /  {}", event.kind))
                                    .test_id("event-type")
                                    .text_size(px(13.))
                                    .text_color(|| theme().muted_foreground.dark),
                            )
                            .child(
                                scroll().max_h(px(90.)).child(
                                    text(event.form_state.to_string())
                                        .test_id("event-data")
                                        .font_family("ui-monospace")
                                        .text_size(px(14.))
                                        .text_color(|| theme().foreground.dark)
                                        .select_text(),
                                ),
                            ),
                    )
                } else if EXAMPLES[chat.playback.get().0].binding.is_none() {
                    Some(
                        view()
                            .gap_1()
                            .child(
                                text("Host events")
                                    .text_size(px(13.))
                                    .text_color(|| theme().muted_foreground.dark),
                            )
                            .child(
                                text("Waiting for a form action")
                                    .text_color(|| theme().foreground.dark),
                            ),
                    )
                } else {
                    None
                }
            })
        }))
        .child(dynamic(move || {
            let mut issues = view().gap_1().test_id("diagnostics");
            for issue in chat.renderer.diagnostics() {
                issues = issues.child(
                    text(format!("{}: {}", issue.code, issue.message))
                        .text_size(px(13.))
                        .text_color(|| theme().destructive.dark)
                        .select_text(),
                );
            }
            issues
        }))
}

fn inspector(chat: Chat) -> View {
    let phase = computed(move || chat.renderer.with(RenderSession::phase));
    let copy_label = signal("Copy source");
    view()
        .flex_1()
        .min_w(px(0.))
        .min_h(px(0.))
        .px_6()
        .pb_5()
        .bg(|| theme().background.dark)
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_3()
                .py_5()
                .border_b_1()
                .border_b_color(|| theme().border.dark)
                .child(
                    text("OpenUI Lang")
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(17.))
                        .text_color(|| theme().foreground.dark),
                )
                .child(
                    button()
                        .test_id("copy")
                        .px_3()
                        .py_2()
                        .rounded(px(8.))
                        .bg(|| theme().secondary.dark)
                        .hover(|s| s.opacity(0.85))
                        .active(|s| s.opacity(0.65))
                        .on_press(move || {
                            let copy = chat.renderer.with(|s| set_clipboard_text(s.source()));
                            spawn(async move {
                                copy_label.set(match copy.await {
                                    ClipboardWrite::Written => "Copied",
                                    ClipboardWrite::Failed => "Copy failed",
                                    ClipboardWrite::Requested => "Copy requested",
                                });
                                timer(Duration::from_millis(1400)).await;
                                copy_label.set("Copy source");
                            });
                        })
                        .child(
                            text(move || copy_label.get())
                                .text_size(px(12.))
                                .text_color(|| theme().secondary_foreground.dark),
                        ),
                )
                .child(view().flex_1())
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(view().size(px(8.)).rounded_full().bg(move || {
                            if phase.get() == Phase::Streaming {
                                theme().foreground.dark
                            } else {
                                theme().muted_foreground.dark
                            }
                        }))
                        .child(
                            text(move || match phase.get() {
                                Phase::Empty => "Ready",
                                Phase::Streaming => "Streaming",
                                Phase::Finished => "Complete",
                                Phase::Cancelled => "Cancelled",
                            })
                            .text_size(px(13.))
                            .text_color(|| theme().foreground.dark),
                        ),
                ),
        )
        .child(source(chat))
        .child(status(chat))
}

fn main() -> impl std::process::Termination {
    desktop::run()
}

#[test]
fn changing_topics_mid_stream_replaces_the_old_reply() {
    use nsh_engine::EngineConfig;
    use nsh_testing::Headless;

    let mut config = EngineConfig::new(desktop::root());
    config.viewport = size(px(1120.), px(760.));
    let mut app = Headless::start(config).unwrap();
    app.wait_for("Weekly orders").unwrap();
    app.type_text("id:composer", "Help with tickets").unwrap();
    app.press("id:send").unwrap();
    app.wait_for("Complete").unwrap();
    app.wait_for("Total: $48").unwrap();
    assert!(!app.shows("Weekly orders"));
    app.press("Add guest").unwrap();
    app.wait_for("Total: $72").unwrap();
    app.press("Confirm selection").unwrap();
    app.wait_for("Received locally: Passes selected: 3")
        .unwrap();
    app.press("Reset").unwrap();
    app.wait_for("Total: $48").unwrap();
}
