---
group: Getting started
sidebar_position: 1
icon: book
description: blodbok turns Markdown into fast, searchable documentation sites. One Rust binary, with everything you need built in.
---
# Introduction

blodbok turns Markdown into fast, searchable documentation sites. One Rust binary, with everything you need built in.

![A red sailboat crossing a quiet blue inlet](img/passage.webp)

## Quick start

With [blodbok installed](installation.md), create a project and start the local preview.

```sh
blodbok init my-docs
cd my-docs
blodbok serve
```

Open [localhost:3131](http://localhost:3131/) and edit `docs/index.md`. The browser reloads when your changes pass validation.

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
