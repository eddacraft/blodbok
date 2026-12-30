---
group: Getting started
sidebar_position: 3
icon: zap
description: Add a second page to a small site and make sure its links work before publishing.
---
# Quickstart

Add a second page to a small site and make sure its links work before publishing.

## Create a starter

```sh
blodbok init handbook
cd handbook
```

The starter includes a home page, a guide and a configuration file.

## Write a page

Create `docs/release.md` with the following contents.

```md
# Release process

## Before you ship

Read [the guide](guide.md) and run the checks.
```

Add this link to `docs/index.md`.

```md
[Release checklist](release.md#before-you-ship)
```

## Check and preview

```sh
blodbok check
blodbok build
```

Serve `dist/` over HTTP and follow the new link. The browser should scroll to **Before you ship**.

## Build

Run `blodbok build` after each change. [Deployment](deployment.md) covers the hosting details.
