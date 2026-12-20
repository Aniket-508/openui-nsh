---
title: Stream a response
description: Feed a reply to the renderer as it arrives and draw each partial program.
sidebar:
  icon: radio
---

## Stream a reply

```rust
let ui = Renderer::new(Library::default());
ui.begin();
assert!(ui.push("root = Stack([title, detail])\n"));
assert!(ui.push("title = TextContent(\"Weekly orders\")\n"));
assert!(ui.push("detail = TextContent(\"East"));
assert!(ui.push(" coast: 245\")\n"));
assert!(ui.finish());
assert!(ui.diagnostics().is_empty());
```

Each `push` reparses what has arrived and updates the mounted view, so chunks can split statements anywhere. Push only the new decoded text, not JSON envelopes or the whole reply so far. Batch tokens and push once per frame. In an async task, push as deltas arrive; the [chat example](https://github.com/Aniket-508/openui-nsh/blob/main/examples/chat.rs) streams a program line by line with NSH's `spawn` and `timer`.

## What shows mid-stream

Prompt the model to write `root` first and refer to content by name. NSH draws `title` before `detail` arrives, and the controls already on screen keep their focus, caret and typed text when siblings arrive.

| Phase | Entered by | Inputs | Buttons and queries |
| --- | --- | --- | --- |
| `Streaming` | `begin()` | Editable | Off |
| `Finished` | `finish()` | Editable | On |
| `Cancelled` | `cancel()` | Off | Off |

`begin()` clears the previous reply. `cancel()` leaves the partial view on screen. Read the phase with `ui.with(|s| s.phase())`.

## Handle overlapping requests

For a token stream, create one writer per request and capture it in the producer's callbacks.

```rust
let writer = ui.stream();
assert!(writer.push("root = Stack([title])\n"));
assert!(writer.push("title = TextContent(\"Latest\")"));
assert!(writer.finish());
```

Each `writer.push()` queues text for the next display frame. `finish()` parses any queued text immediately. `cancel()` keeps the last displayed frame. A replacement response invalidates this writer and its scheduled frame. Late calls return `false`.

`Renderer::push`, `finish` and `cancel` always target the latest stream. If an old request might still deliver text, keep the `StreamId` from `let id = ui.begin()` with that request and call `ui.update(|s| s.push(id, delta))` and `ui.update(|s| s.finish(id))`. Once a newer `begin()` runs, calls with the old ID return `false` and can't touch the new reply.

## Limits and diagnostics

A reply can be at most 1 MiB of source. Going over cancels the stream and reports `limit-exceeded`. Stop feeding a stream once `push` returns `false`.

`finish` returning `true` means the stream ended, not that every statement was valid. Check `diagnostics()`. On a session, `take_diagnostics()` returns `None` when nothing changed, and `Some(&[])` once earlier problems clear. Each issue has a `code` and `message`, and often a `statement_id` or `hint`. Content that is missing mid-stream may still arrive, so wait for `finish` before calling it an error.

## Replace, edit or restore

These `RenderSession` methods are reached through `ui.update(|s| ..)`:

- `replace(source)` loads a new complete reply and drops user input. `Renderer::set_source` calls it.
- `update(source)` swaps in the full source of the same reply and keeps user input.
- `apply_patch(patch)` merges changed statements into a finished reply. Collect the whole edit first, and don't call `begin()` for it.
- `stored_message()` saves the program with what the user changed, and `load_message(text)` restores it. A reply saved mid-stream loads as display-only.

A session works without a window too: `RenderSession::new(library)` takes the same calls, which is how the test suite replays the official conformance fixtures.

## Generate a matching system prompt

From the repository root, export the library spec and pipe it into the bundled generator. This needs Node.js and pnpm:

```sh
pnpm install
cargo run --locked --quiet --example spec | node prompt/generate.mjs > system-prompt.txt
```

Use the output as the model's system prompt on your server. If you [registered views](/custom-components), pipe in your own `library.spec()` instead, with its property order intact. Keep model keys and [tool authorization](/actions) on the host.
