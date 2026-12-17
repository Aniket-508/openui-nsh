#!/usr/bin/env bash
# Builds the docs playground: the renderer for wasm32 on NSH's web backend.
# Needs `rustup target add wasm32-unknown-unknown` and an LLVM clang with the
# WebAssembly backend for NSH's C dependencies (zstd): Homebrew's `llvm` on
# macOS, `clang` on Linux. Set CLANG to another one. `wasm-opt` (binaryen)
# shrinks the module by half.
set -euo pipefail
cd "$(dirname "$0")/.."

target=wasm32-unknown-unknown
out=docs/public/playground
clang=${CLANG:-$(brew --prefix llvm 2>/dev/null || echo /usr)/bin/clang}
export CC_wasm32_unknown_unknown=$clang AR_wasm32_unknown_unknown=${clang%clang}llvm-ar
export CARGO_PROFILE_RELEASE_OPT_LEVEL=s CARGO_PROFILE_RELEASE_LTO=thin CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=/home --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"
cargo build --locked --release --target "$target" -p openui-nsh-playground

# The web backend's JavaScript runtime ships in the crate's `web/` folder.
paths=$(cargo metadata --locked --format-version 1 --filter-platform "$target" | node -e '
    const meta = JSON.parse(require("node:fs").readFileSync(0, "utf8"));
    console.log(meta.target_directory);
    console.log(require("node:path").dirname(meta.packages.find(p => p.name === "nsh-platform-web").manifest_path));
')
target_dir=${paths%%$'\n'*}
web=${paths#*$'\n'}/web
mkdir -p "$out"
command -v wasm-opt >/dev/null || { echo "Install binaryen for wasm-opt" >&2; exit 1; }
wasm-opt -Oz --strip-debug --strip-producers \
    --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext \
    --enable-mutable-globals --enable-reference-types --enable-multivalue \
    "$target_dir/$target/release/openui_nsh_playground.wasm" -o "$out/openui-nsh.wasm"
cp "$web/nsh.js" "$out/"
