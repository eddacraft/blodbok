---
group: Customisation
sidebar_position: 10
icon: palette
description: Give the same Markdown a different visual identity by adding your logo and one or more local stylesheets.
---
# Themes

Give the same Markdown a different visual identity by adding your logo and one or more local stylesheets.

## Configure a skin

Place your files in `docs/brand/` and reference them from `blodbok.toml`. Styles load in the listed order, after the built-in stylesheet.

```toml
name = "Field guide"
theme = "system"
logo = "brand/mark.svg"
styles = ["brand/tokens.css", "brand/skin.css"]
```

## Colour and type

Set the variables in `skin.css`. Match the specificity of the built-in dark theme with `:root[data-theme]`.

```css
:root[data-theme] {
  --frame: 0px;
  --radius: 2px;
  --font: system-ui, sans-serif;
}
:root[data-theme="light"] {
  --accent: #00634d;
  --tint: #e3f6ef;
}
:root[data-theme="dark"] {
  --accent: #74e4bf;
  --tint: #15352e;
}
```

## Reuse a design system

Load the existing token sheet first. Map `--paper`, `--ink`, `--body`, `--subtle`, `--line`, `--soft` and `--accent` to your semantic tokens. Keep the built-in stylesheet and add your own CSS files after it.

## Fonts

Include local WOFF or WOFF2 files next to your font stylesheet. Relative URLs inside CSS keep working because media paths retain their directory structure.
