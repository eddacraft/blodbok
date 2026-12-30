---
group: Reference
sidebar_position: 14
icon: terminal
description: Run a command in your project directory or pass the path explicitly.
---
# CLI reference

Run a command in your project directory or pass the path explicitly.

## Create

```sh
blodbok init my-docs
blodbok demo example-docs
```

Both commands require a new or empty directory. The first creates two small pages. The second installs this complete illustrated manual.

## Validate

```sh
blodbok check my-docs
```

Check the project, links, heading fragments, local images and Mermaid blocks without writing output. External web links are left alone.

## Check old routes

```sh
blodbok check my-docs --routes routes.txt
```

Supply a path per line, such as `/guide/#setup`. For live reload or publication policies use the Rust preview.

## Publish locally

```sh
blodbok build my-docs
```

Replaces generated `dist/` after validation. The command refuses to replace an unrelated non-empty directory.

## Inspect

```sh
blodbok --version
blodbok --help
```

Successful commands exit with status 0. Errors print a diagnostic to standard error and exit with status 1.
