---
group: Reference
sidebar_position: 15
icon: clock
description: Release notes for the standalone blodbok documentation generator.
---
# Changelog

Release notes for the standalone blodbok documentation generator.

## 0.2.0-preview.4

The [Linux x86-64 download](https://github.com/eddacraft/blodbok/releases/tag/v0.2.0-preview.4) uses Blood 0.0.30 and runs each distinct Mermaid diagram in a child process. A four-second timeout stops a stalled diagram before it can replace the previous site. The Blood CLI also rejects leading TOML front matter delimited by `+++`.

Both builds support footer links, flat sidebar groups and optional slashless page links. See [configuration](configuration.md) for the settings. Use the Rust compatibility build for live reload and governed publishing.

## 0.2.0-preview.3

This preview moves the generator source to its own repository. Blood remains the primary implementation. The Rust executable remains the compatibility build for live reload and governed collections.

## 0.2.0-preview.2

Maintainers can build a collection under an explicit publication policy, export eligible pages for agents and build separate documentation versions from approved Git tags. Run `blodbok freshness` to check tracked sources and review intervals.

The host must still enforce access on every request. Generator archives exclude the private offline reader and its synthetic manual.

## 0.2.0-preview.1

This candidate adds Markdown migration, route checks, redirects, nested navigation, blog feeds, edit links, admonitions and code tabs.

## 0.1.0

The first preview builds searchable static sites from Markdown in one Rust executable.

- Added project scaffolding, the illustrated demo and local live reload.
- Added source link checks, section search, theme switching and keyboard navigation.
- Added native Mermaid rendering and an image viewer.
- Added CSS token overrides and local font support.

## Compatibility

This release is designed for plain Markdown. It does not execute MDX, run framework plugins or provide a production hosting service. Use [the validation command](cli.md#validate) before moving an existing collection.
