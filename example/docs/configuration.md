---
group: Reference
sidebar_position: 13
icon: sliders
description: Keep project settings in a UTF-8 file named blodbok.toml beside the docs/ directory.
---
# Configuration

Keep project settings in a UTF-8 file named `blodbok.toml` beside the `docs/` directory.

## Site settings

| Key | Meaning |
| --- | --- |
| `name` | Site name and browser title suffix |
| `version` | Optional version label |
| `theme` | Initial light, dark or system preference |
| `styles` | Ordered list of CSS files under docs |
| `logo` | Custom logo and favicon path |
| `groups` | Ordered sidebar group names |
| `tabs` | Navigation entries with label and page |
| `repo` | Optional HTTPS repository URL |
| `flat_groups` | Top-level groups shown without a heading |
| `footer_text` | Optional footer text |
| `footer_links` | Footer entries with label and page, or label and url |
| `url` | Public site URL including any path prefix, used for canonical links and the sitemap |
| `mount` | Path prefix for a site hosted below the domain root |
| `trailing_slash` | Set to false to drop the final slash from public addresses and page links. Needs a url or mount |

The reader’s saved colour preference overrides the configured default.

## Header links

```toml
tabs = [
  { label = "Docs", page = "index.md" },
  { label = "CLI", page = "cli.md" }
]
```

The first tab is the default section for pages without their own tab.

## Page settings

Front matter supports top-level scalar values between lines of three hyphens. Supported keys are `title`, `description`, `group`, `sidebar_label`, `sidebar_position`, `draft` and `icon`. Unknown metadata is ignored. Nested YAML structures are outside this subset.

## Icons

Choose from book, download, zap, folder, pen, compass, image, diagram, layers, palette, code, terminal, search, sliders, cloud, list and clock. Other values use the default document icon.
