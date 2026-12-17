# Contributing

## Setup

You need stable Rust (pinned in `rust-toolchain.toml`), your platform's [NSH build prerequisites](https://nsh.dev/docs/installation), Node.js 22.19+ and pnpm. The root `package.json` pins the pnpm version; Corepack or pnpm itself switches to it.

```sh
pnpm install
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
cargo test --locked --doc
pnpm prompt:test
```

| Path | Workspace | Purpose |
| --- | --- | --- |
| `.` | Cargo | The `openui-nsh` crate. The only released package. |
| `playground/` | Cargo | WebAssembly build of the crate on NSH's web backend, for the docs playground. |
| `starter/` | standalone | An app that depends on the published crate, as users do. |
| `docs/` | pnpm | Blume documentation site and playground UI. |
| `prompt/` | pnpm | Generates a system prompt from the exported LibrarySpec. |

The [conformance fixtures](tests/fixtures/1.0) are the unmodified official OpenUI Lang 1.0 fixtures. Don't edit them; fix the renderer instead.

## Docs and playground

The playground build needs the WebAssembly target, an LLVM clang with the WebAssembly backend (NSH's zstd dependency is C) and binaryen's `wasm-opt`:

```sh
rustup target add wasm32-unknown-unknown
brew install llvm binaryen   # Linux: clang, lld and binaryen from your package manager
pnpm docs:dev
```

`pnpm docs:build` writes the static site to `docs/dist/`. Deploy only that folder (`vercel deploy docs/dist --prod` from a linked `docs/`). The root `vercel.json` turns off Vercel's Git deployments: their builders have no Rust or WebAssembly toolchain, so a Git build would publish an empty site.

## Changesets

If your change affects crate users, add a changeset and commit it with your pull request:

```sh
pnpm changeset
```

Choose `cargo/openui-nsh` and a bump: `patch` for fixes, `minor` for features. Until 1.0, breaking changes are `minor` too. Write the summary for people using the crate. Docs-only and tooling changes don't need one.

## Releasing

Releases are automated by the Release workflow. Every push to `main` runs CI inside it, then:

1. While changesets are pending, [Sampo](https://github.com/bruits/sampo) opens or updates a **Release (main)** pull request from `release/main`. It consumes the changesets, bumps `Cargo.toml` and `Cargo.lock`, and prepends `CHANGELOG.md`.
2. Review the changelog and merge the PR when you want to ship. More merged changesets keep updating the same PR.
3. After the merge, Sampo publishes the crate to crates.io, creates the `vX.Y.Z` tag and the GitHub release.

To preview locally, run `pnpm exec sampo release --dry-run`.

### crates.io credentials

crates.io only lets an existing crate add a trusted publisher, so the first upload needs an API token. Create one on crates.io (Account Settings → API Tokens, scopes `publish-new` and `publish-update`) and save it as the repository secret `CARGO_REGISTRY_TOKEN`.

After the first release, open `openui-nsh` → Settings → Trusted Publishing on crates.io, add repository `Aniket-508/openui-nsh` with workflow `release.yml`, then delete the `CARGO_REGISTRY_TOKEN` secret. Later releases sign in with short-lived tokens instead.
