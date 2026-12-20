---
title: Embed a response
description: Put a model reply inside your own NSH view and handle its events in your code.
sidebar:
  icon: panels-top-left
---

## Mount a renderer

A `Renderer` is a small `Copy` handle to one reply. Create it inside an NSH component, so it belongs to that component's reactive owner, and mount it once with `render`:

```rust
use openui_nsh::{Library, Renderer, nsh_base::theme, nsh_core::prelude::*, render};

#[component]
fn Review() -> impl IntoElement {
    let reply = Renderer::new(Library::default());
    reply.set_source(r#"root = Stack([confirm])
confirm = Button("Accept", @ToAssistant("Accepted"))"#);
    let accepted = signal(false);
    effect(move || {
        for event in reply.drain_events() {
            accepted.update(|a| *a |= event.human_friendly_message == "Accepted");
        }
    });
    view()
        .gap_3()
        .child(render(reply))
        .child(when(move || accepted.get(), || {
            text("Accepted").text_color(|| theme().muted_foreground)
        }))
}
```

Press **Accept**. The effect drains the event and sets your signal. Your code decides what an event does; model output is never permission for a real transaction.

- `render(reply)` mounts once. NSH keeps every native control alive by its place in the program, so a streamed update never replaces a focused field.
- `set_source` loads a new reply and drops user input. It returns `true` even when some statements fail, so check `diagnostics()`.
- Handlers and effects capture the handle by copy. `with(|session| ..)` reads the full `RenderSession` and subscribes; `update(|session| ..)` changes it and redraws.
- `drain_events()`, `drain_tools()` and `diagnostics()` subscribe independently. Use `with()` when your effect needs every update.
- Keep one renderer per reply. Two mounted replies never share focus, values or pending work, even with identical statements.

To show a reply as it generates, [stream it](/streaming). For forms and tools, see [Actions and forms](/actions).

## Headless builds

To export a prompt schema, validate a reply or replay history on a server, use the same crate with its default features disabled.

```sh
cargo add openui-nsh --no-default-features
```

Use `Library::builder()` to collect definitions with `define()` and `define_control()`. Call `build()` once and pass the resulting library to `RenderSession::new()`. Export `library.spec_ref()` with property order preserved. A native app can register the same definitions in the same order with their views.

## Theme

The renderer draws with your app's NSH theme. `openui_nsh::theme::tokens()` is the black-and-white shadcn/ui zinc theme the examples use, light and dark:

```rust
let root = platform::Root::of::<App>().tokens(openui_nsh::theme::tokens());
```

It is a plain shadcn `cssVars` file (`openui_nsh::theme::CSS_VARS`), so you can lay your own colours over it with `nsh_base::tokens_of`, or pass your app's theme instead. Buttons use `primary`, cards `card` and `border`, errors `destructive`, and charts `chart-1` to `chart-5`. See the [chat example](https://github.com/Aniket-508/openui-nsh/blob/main/examples/chat.rs).
