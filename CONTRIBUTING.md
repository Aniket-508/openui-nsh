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
| `starter/` | standalone | A small app that depends on the crate, as users do. |
| `prompt/` | pnpm | Generates a system prompt from the exported LibrarySpec. |

The [conformance fixtures](tests/fixtures/1.0) are the unmodified official OpenUI Lang 1.0 fixtures. Don't edit them; fix the renderer instead.

## Changesets

If your change affects crate users, add a changeset and commit it with your pull request:

```sh
pnpm changeset
```

Choose `cargo/openui-nsh` and a bump: `patch` for fixes, `minor` for features. Until 1.0, breaking changes are `minor` too. Write the summary for people using the crate. Docs-only and tooling changes don't need one.

## Releasing

Releases are automated by the Release workflow, which runs after CI passes on `main`:

1. While changesets are pending, [Sampo](https://github.com/bruits/sampo) opens or updates a **Release (main)** pull request from `release/main`. It consumes the changesets, bumps `Cargo.toml` and `Cargo.lock`, and prepends `CHANGELOG.md`.
2. Review the changelog and merge the PR when you want to ship. More merged changesets keep updating the same PR.
3. After the merge, Sampo publishes the crate to crates.io, creates the `vX.Y.Z` tag and the GitHub release.

To preview locally, run `pnpm exec sampo release --dry-run`.

### crates.io credentials

crates.io only lets an existing crate add a trusted publisher, so the first upload needs an API token. Create one on crates.io (Account Settings → API Tokens, scopes `publish-new` and `publish-update`) and save it as the repository secret `CARGO_REGISTRY_TOKEN`.

After the first release, open `openui-nsh` → Settings → Trusted Publishing on crates.io, add repository `Aniket-508/openui-nsh` with workflow `release.yml`, then delete the `CARGO_REGISTRY_TOKEN` secret. Later releases sign in with short-lived tokens instead.
