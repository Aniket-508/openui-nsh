# openui-nsh

## 0.3.0 — 2026-12-20

### Minor changes

- [092bebd](https://github.com/Aniket-508/openui-nsh/commit/092bebd60e5b9c1a22999a7951cba28df4d5df1d) Add frame-batched stream writers, query wake deadlines, typed custom form controls and a library builder. Disable default features for headless schema export and session replay. Improve wide-list rendering and reduce idle host notifications. Fix form scoping, primary validation, keyboard submission, overlapping mutations, regenerated defaults and literal callout visibility. Imported LibrarySpecs now reject registration to preserve their definitions. — Thanks @devin-ai-integration[bot]!

## 0.2.0 — 2026-12-17

### Minor changes

- [d80c80c](https://github.com/Aniket-508/openui-nsh/commit/d80c80c0b28ae29288b86fa16bead99459c813d6) Add `openui_nsh::theme`: shadcn/ui's black-and-white zinc theme as NSH tokens (`theme::tokens()`) and as a `cssVars` file (`theme::CSS_VARS`) you can extend. Charts are greyscale and only errors are red. Upright charts now space their value axis labels by height instead of labelling every step. The docs site and its WebAssembly playground run the renderer on NSH's web backend. — Thanks @Aniket-508!

## 0.1.0

### Minor changes

- First release on crates.io: `cargo add openui-nsh`. Every dependency now comes from crates.io, so the crate builds without the bundled fork of openui-rs.
- The language runtime is [openui-lang](https://crates.io/crates/openui-lang), a port of `@openuidev/lang-core`, re-exported as `openui_nsh::openui_lang`; `Value` is `openui_lang::Value`. It implements OpenUI Lang 1.1 and passes all 59 official 1.0 conformance fixtures.
- The catalog has the 42 components of the official `openuiLibrary`, with the same names and argument order, including `CardHeader`, `Callout`, `MarkDownRenderer`, `CodeBlock`, `LineChart`, `HorizontalBarChart`, `PieChart`, `Accordion`, `Steps`, `ListBlock`, `FollowUpBlock`, `TextArea`, `CheckBoxGroup`, `RadioGroup` and `SwitchGroup`. Output written for the official system prompt renders unchanged.
- Register application components with `Library::register(ComponentDef, view)`. The parser, validator and exported LibrarySpec (`Library::spec`) pick them up, and a custom view that panics shows an error instead of crashing the app.
- `Renderer::new(Library)` creates the reactive handle; `set_source`, `begin`, `push`, `finish`, `cancel`, `drain_events`, `drain_tools` and `diagnostics` cover the common host loop without reaching into the session.
- Breaking: `RenderSession::new` takes a `Library`. `RenderSession::runtime()` replaces `document()`, `inputs()` and `evaluation()`, `RenderSession::rendered()` replaces the `serialize` module, and the `catalog` and `validation` modules, `json_value` and `runtime_value` are gone. `Button` takes `"normal"` or `"destructive"` as its fourth argument, and a primary button in a form validates before its action.
- The crate is licensed under MIT.
