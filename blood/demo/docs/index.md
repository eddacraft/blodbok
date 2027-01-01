---
group: Getting started
sidebar_position: 1
icon: book
description: blodbok turns Markdown into fast, searchable documentation sites. Use this Blood preview for trusted projects whose files can be public.
---
# Introduction

blodbok turns Markdown into fast, searchable documentation sites. Use this Blood preview for trusted projects whose files can be public.

![A red sailboat crossing a quiet blue inlet](img/passage.webp)

## Quick start

With [blodbok installed](installation.md), create a project and build the site.

```sh
blodbok init my-docs
cd my-docs
blodbok build
```

Serve `dist/` with a local static server. Edit `docs/index.md`, run `blodbok build` again and refresh.

## How it works

blodbok reads each Markdown file, checks its links and generates a complete HTML page. The sidebar follows your folders, and every heading becomes a search target.

```mermaid
flowchart LR
    A[Markdown] --> B[blodbok]
    B --> C[HTML pages]
    B --> D[Search index]
    B --> E[SVG diagrams]
```

The output works on a static host. Search loads its index only when someone opens it.

## Next steps

- [Write your first page](quickstart.md) and link it from the homepage.
- [Add a diagram](diagrams.md) that stays in sync with its Markdown source.
- [Use your own theme](themes.md) and publish the [finished site](deployment.md).
