# OpenUI for NSH

**A native Rust renderer for [OpenUI Lang](https://www.openui.com/docs/openui-lang/syntax).** It streams a model's answer into real [Native Shell (NSH)](https://nsh.dev) controls, with no webview and no JavaScript runtime.

[![CI](https://github.com/Aniket-508/openui-nsh/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Aniket-508/openui-nsh/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/openui-nsh)](https://crates.io/crates/openui-nsh)
[![docs.rs](https://img.shields.io/docsrs/openui-nsh)](https://docs.rs/openui-nsh)
[![OpenUI Lang 1.0: 59/59 fixtures](https://img.shields.io/badge/OpenUI_Lang_1.0-59%2F59_fixtures-2ea44f)](#spec-coverage)
![Rust 1.97+](https://img.shields.io/badge/rust-1.97%2B-18151a?logo=rust)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

[![Weekly orders stream into the NSH chat. Choosing East coast updates the total and chart, and the Table tab shows the daily counts.](media/preview.gif)](media/demo.mp4?raw=true)

## Why OpenUI for NSH

It works like `@openuidev/react-lang`, but for NSH apps written in Rust.

- **Streams for real.** Each chunk re-renders the parsed prefix. Native controls are keyed by their place in the program, so focus, typed text and the selected tab survive every update.
- **Spec complete.** Passes all 59 official OpenUI Lang 1.0 conformance fixtures, plus the 1.1 additions.
- **Official components.** 42 components with the official names and signatures, so output written for the official system prompt renders unchanged.
- **Your own views.** Register an NSH view with a typed signature. The parser, validator and exported `LibrarySpec` all pick it up.
- **Safe on untrusted output.** `#![forbid(unsafe_code)]`, bounded parsing, no network requests. Invalid statements are dropped while the rest renders, and a custom view that panics shows an error instead of crashing the app.

## Quick start

```sh
cargo add openui-nsh
```

Create a `Renderer` inside an NSH component and mount it once:

```rust
use openui_nsh::{Library, Renderer, nsh_core::prelude::*, render};

#[component]
pub fn Reply() -> impl IntoElement {
    let ui = Renderer::new(Library::default());
    ui.begin();
    // Feed decoded model deltas as they arrive; the view updates after each push.
    ui.push("root = Stack([title, add])\n$count = 0\n");
    ui.push("title = TextContent(\"Guests: \" + $count)\n");
    ui.push("add = Button(\"Add guest\", @Set($count, $count + 1))");
    ui.finish();
    render(ui)
}
```

`Renderer` is a `Copy` handle, so handlers and effects capture it freely. Keep one per reply:

- `drain_events()` in an NSH effect returns `@ToAssistant` messages, form submissions, URLs to open and custom actions. The host decides what leaves the device.
- `diagnostics()` returns parser, validation and runtime problems.
- `set_source()` renders a complete answer in one call.
- `with(|session| ..)` and `update(|session| ..)` reach the full `RenderSession`: stream ids for overlapping producers, stored messages, incremental edits and tools.

A runnable app lives in [`starter/`](starter/src/main.rs).

## Custom components

```rust
use openui_nsh::{ComponentDef, Library, Param, Renderer, Type, nsh_core::prelude::*};

let mut library = Library::default();
library.register(
    ComponentDef::new("Badge", "Display a status").param(Param::required("label", Type::String)),
    |props| text(props.string("label").to_owned()),
)?;

let spec = library.spec(); // Send to generateSystemPrompt on your server.
let ui = Renderer::new(library);
ui.set_source(r#"root = Stack([Badge("Ready")])"#);
```

Custom components are allowed wherever content is (`Stack`, `Card`, `TabItem` and the other content slots). Clones of a `Library` share one immutable snapshot, so registering never changes a renderer that already exists, and a stored reply only loads into a library with the same schema.

## Generate the model prompt

The native renderer needs no Node.js. To build a system prompt on a JavaScript backend from the exact component definitions the renderer uses:

```sh
pnpm install
cargo run --locked --quiet --example spec | node prompt/generate.mjs
```

Import `nshPrompt(library, { tools, editMode })` from [`prompt/generate.mjs`](prompt/generate.mjs) to enable authorized tools or editing per request.

## Spec coverage

The [conformance harness](tests/conformance.rs) runs every unmodified official fixture through the renderer's own session. Fixtures with recorded chunks also stream chunk by chunk, and the 12 recorded interaction replays click and type through the live page. The language core is [openui-lang](https://crates.io/crates/openui-lang), a Rust port of `@openuidev/lang-core`.

| Area ([language.md](https://github.com/thesysdev/openui/blob/main/spec/language.md)) | Fixtures | Result |
| --- | :---: | --- |
| Grammar (§1) | 7 | ✅ |
| Entry and references (§2) | 7 | ✅ |
| Evaluation and built-ins (§3) | 9 | ✅ |
| Streaming (§4) | 4 | ✅ |
| State, forms and validation (§5) | 5 | ✅ |
| Queries, mutations and actions (§6) | 10 | ✅ including chained queries and `query-cycle` |
| Incremental editing (§7) | 5 | ✅ |
| Errors and recovery (§8) | 12 | ✅ |
| **Total** | **59** | **59 / 59** |

| Group | Components |
| --- | --- |
| Layout | `Stack` `Card` `Tabs` `TabItem` `Accordion` `AccordionItem` `Steps` `StepsItem` `Separator` |
| Content | `CardHeader` `TextContent` `MarkDownRenderer` `Callout` `Image` `CodeBlock` |
| Data | `Table` `Col` `Tag` `TagBlock` `ListBlock` `ListItem` `FollowUpBlock` `FollowUpItem` |
| Charts | `BarChart` `HorizontalBarChart` `LineChart` `PieChart` `Series` |
| Forms | `Form` `FormControl` `Input` `TextArea` `Select` `SelectItem` `CheckBoxGroup` `CheckBoxItem` `RadioGroup` `RadioItem` `SwitchGroup` `SwitchItem` |
| Buttons | `Buttons` `Button` |

The renderer never issues network requests, so `Image` shows a framed placeholder with its alt text, and Markdown links are shown, not opened.

## How streaming works

```mermaid
flowchart LR
  model[Model deltas] --> push[Renderer::push]
  push --> parser[Streaming parser]
  parser --> eval[Evaluate with state]
  eval --> mount[Mount tree<br/>path-stable keys]
  mount --> view[Native NSH controls]
  view -->|edits, clicks| state[(State store)]
  state --> eval
  view -->|events| host[Your host]
```

- **Incremental.** Completed statements are parsed once; the unfinished tail renders as far as it is valid. A reference to a statement that hasn't arrived renders nothing until it arrives.
- **Stable identity.** Keys come from the component's path, never from the parse revision. NSH keeps each keyed control alive and only updates the rows whose evaluated props changed.
- **Spec-timed actions.** Buttons enable and queries run only after `finish()`. A cancelled stream stays visible but inert.

## Run the demos

Install Rust and your platform's [NSH build prerequisites](https://nsh.dev/docs/installation). The chat demo works offline with no API key, replaying bundled responses line by line:

```sh
cargo run --locked --example chat
```

| [Orders](examples/insights.oui) | [Sign up](examples/signup.oui) | [Tickets](examples/tickets.oui) |
| :---: | :---: | :---: |
| [![East coast orders chart and region binding](media/orders.png)](media/orders.png) | [![Completed signup form and host event](media/signup.png)](media/signup.png) | [![Four tickets and a total of $96](media/tickets.png)](media/tickets.png) |
| Choose a region: the data updates with no model call | Validation, then a typed host event | `$guests` and the total stay in sync |

The **Launch** prompt streams the [showcase](examples/showcase.oui), which uses every component family:

[![Launch brief with a callout, line chart and cards streamed into the chat](media/launch.png)](media/launch.png)

Open any `.oui` file in the standalone renderer:

```sh
OPENUI_FILE=examples/showcase.oui cargo run --locked --example renderer
```

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). CI runs rustfmt, clippy with `-D warnings`, all tests, doc tests, a crates.io packaging dry run and the starter app. [Sampo](https://github.com/bruits/sampo) handles versioning and releases.

## License

[MIT](LICENSE). The [conformance fixtures](tests/fixtures/LICENSE) are © OpenUI contributors under MIT.
