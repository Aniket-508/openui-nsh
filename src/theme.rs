//! The renderer's default look: shadcn/ui's neutral zinc system. Black and
//! white with zinc greys, one hairline border colour, greyscale charts, and
//! red only for errors.
//!
//! NSH themes are shadcn `cssVars` files, so the same tokens style the
//! renderer and the rest of your app. Pass [`tokens`] to your platform root,
//! or lay your own `cssVars` over [`CSS_VARS`] with [`nsh_base::tokens_of`].
//!
//! ```no_run
//! use openui_nsh::nsh_core::prelude::*;
//!
//! #[component]
//! fn App() -> impl IntoElement {
//!     view()
//! }
//!
//! let root = nsh_core::element::Root::of::<App>().tokens(openui_nsh::theme::tokens());
//! ```

use nsh_core::element::Tokens;

/// The shadcn/ui zinc theme as a `cssVars` file, light and dark.
pub const CSS_VARS: &str = r##"{
  "name": "OpenUI zinc",
  "cssVars": {
    "theme": { "radius": "0.5rem" },
    "light": {
      "background": "#ffffff", "foreground": "#09090b",
      "card": "#ffffff", "card-foreground": "#09090b",
      "popover": "#ffffff", "popover-foreground": "#09090b",
      "primary": "#18181b", "primary-foreground": "#fafafa",
      "secondary": "#f4f4f5", "secondary-foreground": "#18181b",
      "muted": "#f4f4f5", "muted-foreground": "#71717a",
      "accent": "#f4f4f5", "accent-foreground": "#18181b",
      "destructive": "#dc2626",
      "border": "#e4e4e7", "input": "#e4e4e7", "ring": "#a1a1aa",
      "chart-1": "#18181b", "chart-2": "#a1a1aa", "chart-3": "#52525b",
      "chart-4": "#d4d4d8", "chart-5": "#3f3f46",
      "sidebar": "#ffffff", "sidebar-foreground": "#09090b",
      "sidebar-primary": "#18181b", "sidebar-primary-foreground": "#fafafa",
      "sidebar-accent": "#f4f4f5", "sidebar-accent-foreground": "#18181b",
      "sidebar-border": "#e4e4e7", "sidebar-ring": "#a1a1aa"
    },
    "dark": {
      "background": "#09090b", "foreground": "#fafafa",
      "card": "#09090b", "card-foreground": "#fafafa",
      "popover": "#09090b", "popover-foreground": "#fafafa",
      "primary": "#fafafa", "primary-foreground": "#18181b",
      "secondary": "#27272a", "secondary-foreground": "#fafafa",
      "muted": "#27272a", "muted-foreground": "#a1a1aa",
      "accent": "#27272a", "accent-foreground": "#fafafa",
      "destructive": "#f87171",
      "border": "#27272a", "input": "#27272a", "ring": "#71717a",
      "chart-1": "#fafafa", "chart-2": "#71717a", "chart-3": "#d4d4d8",
      "chart-4": "#3f3f46", "chart-5": "#a1a1aa",
      "sidebar": "#09090b", "sidebar-foreground": "#fafafa",
      "sidebar-primary": "#fafafa", "sidebar-primary-foreground": "#18181b",
      "sidebar-accent": "#27272a", "sidebar-accent-foreground": "#fafafa",
      "sidebar-border": "#27272a", "sidebar-ring": "#71717a"
    }
  }
}"##;

/// The design tokens of [`CSS_VARS`], for an NSH root's `.tokens(..)`.
pub fn tokens() -> Tokens {
    nsh_base::tokens_of(Some(CSS_VARS)).expect("the bundled zinc theme is valid")
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_zinc_token_is_read() {
        let tokens = super::tokens();
        for name in ["background", "primary", "destructive", "border", "chart-5"] {
            assert!(tokens.color(name).is_some(), "{name}");
        }
        assert_ne!(tokens, nsh_base::tokens_of(None).unwrap());
    }
}
