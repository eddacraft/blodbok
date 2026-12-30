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

## Preview

```sh
blodbok serve my-docs --port 4141
```

The default address is `127.0.0.1:3131`. The preview retains the last valid build while you fix mistakes.

## Publish locally

```sh
blodbok build my-docs
```

Replaces generated `dist/` after validation. The command refuses to replace an unrelated non-empty directory.

## Import Markdown

```sh
blodbok migrate old-site/docs handbook
```

Import a docs directory into a new project. The source tree stays unchanged.

## Governed collections

The Rust executable also builds one collection under an operator policy, exports eligible pages for agents, checks documentation freshness and builds a locked version set. Those commands write private output. See the repository guide for the request files and host duties.

```sh
blodbok build handbook --policy private-run
blodbok verify-examples handbook --policy private-run
blodbok versions manual.git --policy manual-run
blodbok freshness handbook --policy private-run
```

## Inspect

```sh
blodbok --version
blodbok --help
```

Successful commands exit with status 0. Errors print a diagnostic to standard error and exit with status 1.
