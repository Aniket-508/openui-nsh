---
cargo/openui-nsh: minor
---

Add `openui_nsh::theme`: shadcn/ui's black-and-white zinc theme as NSH tokens (`theme::tokens()`) and as a `cssVars` file (`theme::CSS_VARS`) you can extend. Charts are greyscale and only errors are red. Upright charts now space their value axis labels by height instead of labelling every step. The docs site and its WebAssembly playground run the renderer on NSH's web backend.
