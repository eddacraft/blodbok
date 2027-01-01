---
group: Reference
sidebar_position: 15
icon: clock
description: Release notes for the standalone blodbok documentation generator.
---
# Changelog

Release notes for the standalone blodbok documentation generator.

## Blood development build

blodbok now uses Blood for the public Markdown generator. The following entries describe Rust preview candidates. Commands for governed collections remain available there.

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
