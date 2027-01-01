---
group: Getting started
sidebar_position: 2
icon: download
description: The blodbok executable contains the generator, preview server, diagram renderer, reader interface and illustrated manual.
---
# Installation

The blodbok executable contains the generator, preview server, diagram renderer, reader interface and illustrated manual.

## Build from source

Use Rust 1.100.0 and Cargo for the compatibility build.

```sh
git clone --branch v0.2.0-preview.4 --depth 1 https://github.com/eddacraft/blodbok.git
cd blodbok
cargo test --locked
cargo install --locked --path .
blodbok --version
```

The first compilation downloads the locked crates. Site generation works offline once you have the executable.

## Try the example

```sh
blodbok demo manual
blodbok serve manual
```

This creates an editable copy of the manual you’re reading. Choose an empty folder.
