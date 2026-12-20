---
title: Custom components
description: Register a native NSH view the model can call by name, and give the model its schema.
sidebar:
  icon: puzzle
---

## Register a view

Build the library before you create the renderer:

```rust
use openui_nsh::{
    ComponentDef, Library, Param, Renderer, Type, nsh_base::theme, nsh_core::prelude::*, render,
};

fn library() -> Library {
    let mut library = Library::default();
    library.register(
        ComponentDef::new("Badge", "Show a build status")
            .param(Param::required("label", Type::String))
            .param(Param::optional("prefix", Type::String).with_default("Build")),
        |props| {
            text(format!("{}: {}", props.string("prefix"), props.string("label")))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(|| theme().foreground)
        },
    ).expect("valid Badge schema");
    library
}

#[component]
fn Status() -> impl IntoElement {
    let ui = Renderer::new(library());
    ui.set_source(r#"root = Stack([status, start])
$status = "Ready"
status = Badge($status)
start = Button("Start", @Set($status, "Running"))"#);
    render(ui)
}
```

Press **Start** and the badge changes from **Build: Ready** to **Build: Running**. The model only names `Badge` and its arguments; your Rust code draws it. The view runs again whenever its props change, so it should only build elements. The playground can't run this, since it has only the built-in components.

## Rules for display views

- Names start with an uppercase letter and can't reuse a built-in or registered name.
- Arguments are positional, in the order you add them, and required ones come first. `Badge("Ready", "Deploy")` sets `label`, then `prefix`.
- Parameters are plain data: strings, numbers, booleans, string enums, lists, objects, or unions of these. No actions, child components or two-way bindings.
- Custom views are leaves inside `Stack`, `Card` or `TabItem`. Built-in buttons and inputs can change the state they read.
- A bad definition makes `register` return a `RegistrationError` and leaves the library unchanged.
- A view that panics shows "Badge failed to render" in place of the component; the rest of the reply keeps working.

`props.string(name)` gives `""` for missing or non-string values. For other types, match on `props.get(name)`, such as `Some(openui_nsh::Value::Num(n))`. It returns `None` while an argument is still streaming in. `props.key()` is the occurrence's stable key, also its NSH `test_id`. Clone the library to share it between renderers.

## Register a control

A custom control accepts `name`, an optional literal or bound `value`, and optional `rules`. Use `f64`, `String` or `bool` for its Rust value. The renderer displays validation errors and tracks edits through form submission and saved history.

```rust
use openui_nsh::{Library, nsh_base::button, nsh_core::prelude::*};

let mut library = Library::default();
library.register_control::<f64, _>("Rating", "Rate from 1 to 5", |_, rating| {
    button()
        .disabled(move || rating.disabled())
        .child(text(move || format!("Rating {}", rating.value().unwrap_or(0.0))))
        .on_press(move || {
            let next = rating.value().unwrap_or(0.0) % 5.0 + 1.0;
            let _ = rating.set(next);
        })
}).unwrap();
```

```text
root = Stack([form])
form = Form("review", Buttons([send]), [FormControl("Score", stars)])
stars = Rating("score", $stars, {required: true, min: 1, max: 5})
send = Button("Submit", @ToAssistant("Rated"))
```

For several components, call `Library::builder()`, register each view or control on the builder, then call `build()` to compile a single snapshot. A library created from an imported LibrarySpec rejects registration with `RegistrationError::Imported`.

## Give the model the schema

`library.spec()` returns the ordered LibrarySpec JSON, your views included. The parser reads the same spec:

```rust
std::fs::write("library.json", library.spec().to_string())?;
```

On your server, pass it to `generateSystemPrompt` from `@openuidev/lang-core`, or use the [prompt generator](/streaming#generate-a-matching-system-prompt). Keep its property order.

Registering a view changes the library version, and saved replies only load into a matching one. The [starter](https://github.com/Aniket-508/openui-nsh/tree/main/starter) is a complete app with a custom view, a host event and a headless test.
