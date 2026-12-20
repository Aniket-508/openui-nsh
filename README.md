<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="media/logo-dark.png">
    <img src="media/logo-light.png" alt="OpenUI for NSH" width="440">
  </picture>
</p>

<p align="center">
  <b>A native Rust renderer for <a href="https://www.openui.com/docs/openui-lang/syntax">OpenUI Lang</a>.</b><br>
  It streams a model's answer into real <a href="https://nsh.dev">Native Shell (NSH)</a> controls, with no webview and no JavaScript runtime.
</p>

<p align="center">
  <a href="https://github.com/Aniket-508/openui-nsh/actions/workflows/release.yml"><img src="https://github.com/Aniket-508/openui-nsh/actions/workflows/release.yml/badge.svg?branch=main" alt="CI and release"></a>
  <a href="https://crates.io/crates/openui-nsh"><img src="https://img.shields.io/crates/v/openui-nsh?color=18181b" alt="crates.io"></a>
  <a href="https://docs.rs/openui-nsh"><img src="https://img.shields.io/docsrs/openui-nsh" alt="docs.rs"></a>
  <a href="#spec-coverage"><img src="https://img.shields.io/badge/OpenUI_Lang_1.0-59%2F59_fixtures-2ea44f" alt="OpenUI Lang conformance: 59 of 59 fixtures"></a>
  <img src="https://img.shields.io/badge/rust-1.97%2B-18151a?logo=rust" alt="Rust 1.97+">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="License: MIT"></a>
</p>

<p align="center">
  <a href="https://openui-nsh.vercel.app/playground/"><b>Playground</b></a> ·
  <a href="https://openui-nsh.vercel.app/">Docs</a> ·
  <a href="media/demo.mp4?raw=true">Demo video</a> ·
  <a href="starter/">Starter</a>
</p>

<p align="center">
  <a href="media/demo.mp4?raw=true"><img src="media/preview.gif" alt="Native chat demo: the weekly orders chart streams in, switches to East coast and a table, a sign-up form validates and submits, and ticket guests update the total." width="820"></a>
</p>

---

## Why OpenUI for NSH

It works like `@openuidev/react-lang`, but for NSH apps written in Rust: macOS, Windows, Linux and the web from one renderer.

- ⚡ **Streams for real.** Each chunk re-renders the parsed prefix. Native controls are keyed by their place in the program, so focus, typed text and the selected tab survive every update.
- ✅ **Spec complete.** Passes all 59 official OpenUI Lang 1.0 conformance fixtures, plus the 1.1 additions.
- 🧩 **Official components.** 42 components with the official names and signatures, so output from the official prompt renders unchanged.
- 🦀 **Your own views.** Register an NSH view with a typed signature. The parser, validator and exported `LibrarySpec` all pick it up.
- 🎨 **shadcn look.** Draws with your app's NSH theme; `openui_nsh::theme` ships shadcn/ui's black-and-white zinc tokens.
- 🛡️ **Safe on untrusted output.** Uses `#![forbid(unsafe_code)]` and bounded parsing, and never makes network requests. Invalid statements are dropped while the rest still renders. A custom view that panics shows an error instead of crashing your app.

For a server that generates schemas or evaluates replies, set `default-features = false` on the `openui-nsh` dependency. This builds `LibraryBuilder` and `RenderSession` without NSH. The default `native` feature includes views and charts.

## Quick start

Add `nsh-core` directly because the `#[component]` macro expands to `::nsh_core` paths.

```sh
cargo add openui-nsh nsh-core@0.9.0
```

```rust
use openui_nsh::{Library, Renderer, nsh_core::prelude::*, render};

#[component]
fn Reply() -> impl IntoElement {
    let ui = Renderer::new(Library::default());
    ui.begin();
    // Use ui.stream() for automatic batching of asynchronous deltas.
    ui.push("root = Stack([title, add])\n$count = 0\n");
    ui.push("title = TextContent(\"Guests: \" + $count)\n");
    ui.push("add = Button(\"Add guest\", @Set($count, $count + 1))");
    ui.finish();
    render(ui)
}
```

Mount `Reply` in a window and give the root the theme: `Root::of::<App>().tokens(openui_nsh::theme::tokens())`. The [quickstart](https://openui-nsh.vercel.app/quickstart) has the full `main.rs`, and the [starter](starter/src/main.rs) is a complete app with a headless test.

`Renderer` is a `Copy` handle; keep one per reply. In an NSH effect:

- `drain_events()` returns `@ToAssistant` messages, form submissions, URLs and custom actions.
- `diagnostics()` returns parser, validation and runtime problems.
- `set_source()` renders a complete answer in one call.

For overlapping producers, see [stream IDs](https://openui-nsh.vercel.app/streaming).

## Custom components

```rust
use openui_nsh::{ComponentDef, Library, Param, Renderer, Type, nsh_core::prelude::*};

let mut library = Library::default();
library.register(
    ComponentDef::new("Badge", "Display a status")
        .param(Param::required("label", Type::String)),
    |props| text(props.string("label").to_owned()),
)?;

let spec = library.spec(); // Send to generateSystemPrompt on your server.
let ui = Renderer::new(library);
ui.set_source(r#"root = Stack([Badge("Ready")])"#);
```

Guides: [custom components](https://openui-nsh.vercel.app/custom-components) · [embedding in larger apps](https://openui-nsh.vercel.app/embedding) · [standalone starter](starter/src/main.rs)

## Spec coverage

The [conformance harness](tests/conformance.rs) runs every unmodified official fixture through the renderer's own session. Fixtures with recorded chunks also stream chunk by chunk, and the 12 recorded interaction replays click and type through the live page. The language core is [openui-lang](https://crates.io/crates/openui-lang), a port of OpenUI's `@openuidev/lang-core`.

| Area ([language.md](https://github.com/thesysdev/openui/blob/main/spec/language.md)) | Fixtures | Result |
| --- | :---: | --- |
| Grammar (§1) | 7 | ✅ plus 1.1 fence rules |
| Entry and references (§2) | 7 | ✅ |
| Evaluation and built-ins (§3) | 9 | ✅ plus 1.1 list rounding |
| Streaming (§4) | 4 | ✅ |
| State, forms and validation (§5) | 5 | ✅ plus 1.1 expression defaults |
| Queries, mutations and actions (§6) | 10 | ✅ including chained queries and `query-cycle` |
| Incremental editing (§7) | 5 | ✅ |
| Errors and recovery (§8) | 12 | ✅ |
| **Total** | **59** | **59 / 59** |

<details>
<summary><b>All 42 components</b>, matching the official <code>openuiLibrary</code></summary>

<br>

| Group | Components |
| --- | --- |
| Layout | `Stack` `Card` `Tabs` `TabItem` `Accordion` `AccordionItem` `Steps` `StepsItem` `Separator` |
| Content | `CardHeader` `TextContent` `MarkDownRenderer` `Callout` `Image` `CodeBlock` |
| Data | `Table` `Col` `Tag` `TagBlock` `ListBlock` `ListItem` `FollowUpBlock` `FollowUpItem` |
| Charts | `BarChart` `HorizontalBarChart` `LineChart` `PieChart` `Series` |
| Forms | `Form` `FormControl` `Input` `TextArea` `Select` `SelectItem` `CheckBoxGroup` `CheckBoxItem` `RadioGroup` `RadioItem` `SwitchGroup` `SwitchItem` |
| Buttons | `Buttons` `Button` |

The renderer never makes network requests, so `Image` shows a framed placeholder with its alt text. The [component reference](https://openui-nsh.vercel.app/components) lists every signature, along with the official components that aren't rendered yet.

</details>

## How streaming works

```mermaid
flowchart LR
  model[Model deltas] --> push[Renderer::push]
  push --> parser[Streaming parser<br/>completed statements cached]
  parser --> eval[Evaluate with state]
  eval --> mount[Mount tree<br/>path-stable keys]
  mount --> view[Native NSH controls]
  view -->|edits, clicks| state[(State store)]
  state --> eval
  view -->|events| host[Your host]
```

- **Incremental.** Completed statements are parsed once. The unfinished tail renders as far as it is valid. A reference to a statement that hasn't arrived yet renders nothing until it arrives.
- **Stable identity.** Keys come from the component's path, never from the parse revision. NSH keeps each keyed control alive and only updates rows whose props changed, so caret, focus, selected tab and typed values survive every re-parse.
- **Spec-timed actions.** Buttons enable and queries run only after `finish()`, as §4 requires. A cancelled stream stays visible but can't be used.

## Run the demo

Install Rust and your platform's [NSH build prerequisites](https://nsh.dev/docs/installation), then run the demo. It works offline with no API key, replaying bundled responses one line at a time:

```sh
cargo run --locked --example chat
```

| [Orders](examples/insights.oui) | [Sign up](examples/signup.oui) | [Tickets](examples/tickets.oui) |
| :---: | :---: | :---: |
| [![East coast orders: 245 with the bar chart and the live $region binding](media/orders.png)](media/orders.png) | [![Completed sign-up form with structured host event](media/signup.png)](media/signup.png) | [![Four demo night tickets with a calculated total of $96](media/tickets.png)](media/tickets.png) |
| Choose a region: the data updates with no model call | Validation, then a typed host event | `$guests` and the total stay in sync |

The **Launch** prompt streams the [showcase](examples/showcase.oui), which uses every component family:

[![Launch brief with a callout, line chart and cards streamed into the chat](media/launch.png)](media/launch.png)

Open any `.oui` file in the standalone renderer:

```sh
OPENUI_FILE=examples/showcase.oui cargo run --locked --example renderer
```

Or skip the build: the [playground](https://openui-nsh.vercel.app/playground/) runs the same renderer in your browser on NSH's WebAssembly backend.

<details>
<summary><b>Runtime and host responsibilities</b></summary>

<br>

`Renderer` runs on [openui-lang](https://crates.io/crates/openui-lang), a Rust port of OpenUI's `@openuidev/lang-core` that parses, evaluates and runs the program: state, forms, queries, mutations, actions and edit merging. This crate mounts its pages as native NSH controls and connects effects to the host. It is re-exported as `openui_nsh::openui_lang` for advanced use, and `nsh_core` and `nsh_base` are re-exported too.

Tools are disabled by default. The host owns model requests, authorization, storage and real-world effects.

</details>

<details>
<summary><b>Contributing and the docs site</b></summary>

<br>

This repository has two workspaces:

- A Cargo workspace for the crate and the WebAssembly playground.
- A pnpm workspace for the [Blume](https://useblume.dev/) docs and the prompt generator.

CI runs rustfmt, clippy with `-D warnings`, all tests, doc tests, a crates.io packaging dry run and the starter app. [Sampo](https://github.com/bruits/sampo) handles versioning and crates.io releases. See [CONTRIBUTING.md](CONTRIBUTING.md).

</details>

## License

[MIT](LICENSE). The [conformance fixtures](tests/fixtures/LICENSE) are © OpenUI contributors under MIT.
