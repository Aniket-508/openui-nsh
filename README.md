# OpenUI for NSH

**Turn a streaming chat reply into native controls.** [OpenUI Lang](https://www.openui.com/docs/openui-lang/syntax) describes the interface. [Native Shell (NSH)](https://github.com/longbridge/nsh) renders it in Rust, without a browser, webview, or JavaScript runtime.

[**Watch the 25-second demo (MP4)**](media/demo.mp4?raw=true) · [Run it locally](#run-it-locally) · [Embed the renderer](#embed-the-renderer)

[![Weekly orders stream into the NSH chat. Choosing East coast updates the total and chart, and the Table tab shows the daily counts.](media/preview.gif)](media/demo.mp4?raw=true)

The left pane renders the reply. The right pane shows the exact OpenUI program, the current binding, and events sent back to the host. Changing the region updates the chart **without another model call**.

## Run it locally

Install [Rust via rustup](https://rustup.rs/) and your platform's [NSH native build prerequisites](https://nsh.dev/). From the repository root:

```sh
cargo run --locked --example chat
```

The demo streams three bundled responses line by line. After the first build it runs offline, without an API key. The inputs, validation, calculations, and events are real. No model, registration service, or payment processor is connected.

| [Orders](examples/insights.oui) | [Sign up](examples/signup.oui) | [Tickets](examples/tickets.oui) |
| --- | --- | --- |
| [![East coast orders chart and region binding](media/orders.png)](media/orders.png) | [![Completed signup form and host event](media/signup.png)](media/signup.png) | [![Four tickets and a total of $96](media/tickets.png)](media/tickets.png) |
| **0:00** · Choose **East coast**. The weekly total falls from 421 to 245. Switch to **Table** to see the daily counts. | **0:08** · Type “Make a signup form.” Submit it empty, then fill it in and submit again to see the event. | **0:18** · Choose **Tickets**, add two guests, and confirm. Watch `$guests` and the total change together. |

Select a heading to read its `.oui` file, or a screenshot to open it full size.

## Try your own response

Choose **Copy source** in the chat and save the program as a `.oui` file. Point the standalone renderer at that file, or try the bundled ticket calculator:

```sh
OPENUI_FILE=examples/tickets.oui cargo run --locked --example renderer
```

Without `OPENUI_FILE`, the renderer opens the signup form. Here's a smaller program you can save and run:

```text
root = Stack([total, add])
$guests = 2
total = TextContent("Total: $" + $guests * 24, "large-heavy")
add = Button("Add guest", @Set($guests, $guests + 1))
```

## Embed the renderer

Create one `Renderer` per response inside an NSH component. Mount `render` once; NSH keeps keyed controls alive as the program changes.

```rust
use nsh_core::prelude::*;
use openui_nsh::{RenderSession, Renderer, render};

#[component]
pub fn Reply() -> impl IntoElement {
    let renderer = Renderer::new(RenderSession::new());
    renderer.update(|s| s.replace(r#"root = Stack([TextContent("Hello, NSH")])"#));
    render(renderer)
}
```

- **Stream:** Get a token with `let id = renderer.update(RenderSession::begin)`. For each decoded text delta call `renderer.update(|s| s.push(id, delta))`, then `renderer.update(|s| s.finish(id))`. Use `cancel(id)` to stop a stream. Late chunks from an older response are ignored.
- **Inspect:** Read state and diagnostics through `renderer.with(...)` in NSH bindings. Use `update` on the session to revise the same response while retaining edits, or `replace` to start fresh.
- **Handle actions:** Call `renderer.drain_events()` in an NSH effect. The host decides whether to continue the conversation, open a URL, or take another action. Form events can contain user-entered data. Tools are disabled until the host explicitly configures them.

See the [standalone host](examples/renderer.rs), [streaming chat](examples/chat.rs), and [16-component catalog](src/catalog.rs).

## Generate a model prompt

The exported schema and native renderer use the same component definitions. Export the schema as JSON with `cargo run --locked --quiet --example spec`. To turn it into a system prompt on a Node.js backend:

```sh
npm --prefix prompt ci --ignore-scripts
cargo run --locked --quiet --example spec | node prompt/generate.mjs
```

Node.js is only needed for prompt generation and its tests, not for the desktop app.

## Test

```sh
cargo test --locked --all-targets
npm --prefix prompt test
```

The Rust tests cover OpenUI Lang 1.0 conformance, streaming, native interactions, and the chat demo. The prompt tests check the exported signatures and parse all three programs with `@openuidev/lang-core`.
