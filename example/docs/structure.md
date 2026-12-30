---
group: Getting started
sidebar_position: 4
icon: folder
description: A project has a small TOML file at its root and a directory of Markdown and media files.
---
# Project structure

A project has a small TOML file at its root and a directory of Markdown and media files.

## Files and routes

| Source | Result |
| --- | --- |
| `docs/index.md` | `/` |
| `docs/guide.md` | `/guide/` |
| `docs/api/index.md` | `/api/` |
| `docs/api/tokens.md` | `/api/tokens/` |
| `docs/img/map.webp` | `/assets/media/img/map.webp` |

With no root index, blodbok redirects the homepage to the first page in navigation order. Two files cannot share a route. Reserve the top-level `assets/` route for generated files.

## Naming

Use letters, numbers, dots, underscores and hyphens in file names. Use lower-case `.md` for Markdown. Prefer short kebab-case names that make good URLs.

## What goes live

blodbok skips hidden files and directories and rejects symlinks. Pages marked `draft: true` stay out of the site and search. All supported media in `docs/` is copied, even if only a draft uses it.

> [!WARNING]
> Keep confidential material in a separate project. A draft flag does not restrict access to its images.
