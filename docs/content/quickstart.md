---
title: Quickstart
description: Create an NSH desktop app that renders OpenUI Lang, using stable Rust and crates.io.
sidebar:
  icon: terminal
---

You need [Rust](https://rustup.rs/) 1.97 or later and your platform's [NSH build prerequisites](https://nsh.dev/docs/installation) (Xcode command line tools on macOS, GTK 4 on Linux). No Node, no API key.

## Create the project

```sh
cargo new nsh-status
cd nsh-status
```

## Set up the manifest

Replace `Cargo.toml`:

```toml Cargo.toml
[package]
name = "nsh-status"
version = "0.1.0"
edition = "2024"
publish = false

[dependencies]
openui-nsh = "0.2"
# NSH's `#[component]` macro expands to `::nsh_core` paths.
nsh-core = "0.9.0"

[target.'cfg(target_os = "macos")'.dependencies]
nsh-platform-macos = { version = "0.9.0", default-features = false }

[target.'cfg(target_os = "windows")'.dependencies]
nsh-platform-windows = { version = "0.9.0", default-features = false }

[target.'cfg(target_os = "linux")'.dependencies]
nsh-platform-linux = { version = "0.9.0", default-features = false }

[profile.dev]
debug = 0
incremental = false
```

Each platform crate opens native windows on its own OS. The `[profile.dev]` lines are optional and speed up debug builds.

## Write the app

Replace `src/main.rs`:

```rust src/main.rs
use nsh_core::{element::desktop, prelude::*};
#[cfg(target_os = "linux")]
use nsh_platform_linux as platform;
#[cfg(target_os = "macos")]
use nsh_platform_macos as platform;
#[cfg(target_os = "windows")]
use nsh_platform_windows as platform;
use openui_nsh::{Library, Renderer, render};

fn content() -> impl IntoElement {
    let ui = Renderer::new(Library::default());
    ui.set_source(r#"root = Stack([title, add])
$count = 0
title = TextContent("Guests: " + $count)
add = Button("Add guest", @Set($count, $count + 1))"#);
    view().flex_1().p_5().child(render(ui))
}

#[component]
fn App() -> impl IntoElement {
    desktop::window()
        .id("main")
        .title("Guests")
        .default_size(size(px(400.), px(240.)))
        .on_close_press(|_| desktop::quit())
        .content(content)
}

fn main() -> impl std::process::Termination {
    let root = platform::Root::of::<App>().tokens(openui_nsh::theme::tokens());
    platform::run_app(platform::AppSource::Rust(root), platform::AppOptions {
        title: "Guests".to_owned(),
        app_id: "dev.example.guests".to_owned(),
        ..Default::default()
    })
}
```

`openui_nsh::theme::tokens()` is shadcn/ui's black-and-white zinc theme. Your own views read the same tokens through `nsh_base::theme()`.

## Run it

```sh
cargo run
```

The first build is slow. Then a window opens. Press **Add guest** and the count goes from 0 to 1, with no network request.

The full [starter](https://github.com/Aniket-508/openui-nsh/tree/main/starter) adds a [custom component](/custom-components), prints the events the reply sends to your app and tests the window headlessly.

## Add it to an existing app

```sh
cargo add openui-nsh
```

Create a `Renderer` inside any component and mount it with [`render`](/embedding). It uses the NSH version your app already depends on (0.9).

## Try the examples

The <a href="/playground/" data-astro-reload>playground</a> runs the renderer in your browser, on NSH's WebAssembly backend.

| Example | Do this | You should see |
| --- | --- | --- |
| <a href="/playground/#insights" data-astro-reload>Orders</a> | Pick **East coast**, then **Table**. | The total drops from 421 to 245. The chart and table share the data. |
| <a href="/playground/#signup" data-astro-reload>Sign up</a> | Submit empty, then fill in a name and an email. | The first submit fails validation. The second sends an event. |
| <a href="/playground/#tickets" data-astro-reload>Tickets</a> | Add two guests, then confirm. | The total reaches \$96. The source still says `$guests = 2`; the live value is `4`. |

The same examples run natively from the repository:

```sh
git clone https://github.com/Aniket-508/openui-nsh.git
cd openui-nsh
cargo run --locked --example chat
```

The chat streams four bundled replies line by line and works offline after the first build. To open one program on its own:

```sh
OPENUI_FILE=examples/tickets.oui cargo run --locked --example renderer
```

The file is read once at startup. Without `OPENUI_FILE` you get the sign-up form.
