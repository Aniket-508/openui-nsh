import { defineConfig } from "blume";

const repository = "https://github.com/Aniket-508/openui-nsh";

export default defineConfig({
  title: "OpenUI for NSH",
  description: "Render OpenUI Lang as interactive Native Shell (NSH) views in Rust.",
  content: { root: "content" },
  deployment: { site: "https://openui-nsh.vercel.app" },
  logo: {
    image: { light: "/openui-logo-wordmark.svg", alt: "OpenUI" },
    text: "for NSH",
  },
  navigation: {
    actions: [{ label: "GitHub", href: repository }],
    cta: { label: "Playground", href: "/playground/" },
    sidebar: [
      { label: "Get started", items: ["/", "/quickstart"] },
      { label: "Rust integration", items: ["/embedding", "/custom-components", "/streaming", "/actions"] },
      { label: "Reference", items: ["/components"] },
    ],
  },
  footer: {
    links: [
      { label: "Playground", href: "/playground/" },
      { label: "crates.io", href: "https://crates.io/crates/openui-nsh" },
      { label: "NSH", href: "https://nsh.dev" },
      { label: "OpenUI", href: "https://www.openui.com/" },
    ],
    socials: { github: repository },
  },
  theme: {
    mode: "light",
    toggle: false,
    background: "#ffffff",
    accent: "#18181b",
    radius: "md",
    fonts: { display: "inter", body: "inter", mono: "jetbrains-mono" },
  },
  markdown: { imageZoom: true, code: { wrap: true, icons: false } },
});
