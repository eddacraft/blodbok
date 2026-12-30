---
group: Getting started
sidebar_position: 2
icon: download
description: Build the development CLI with the pinned Blood compiler.
---
# Installation

## Build from source

On x86-64 Linux, install Node.js 22 or later, curl, tar, binutils and Clang 19. Put Clang 19 on your PATH. From the blodbok checkout run

```sh
node scripts/build.mjs
export PATH="$PWD/target/blood:$PATH"
blodbok --version
```

The first build downloads and checks Blood and its packages. The executable generates sites offline.

## Try the example

```sh
blodbok demo manual
blodbok check manual
blodbok build manual
```

Serve `manual/dist/` with a static server. Use the Rust preview for governed collections.
