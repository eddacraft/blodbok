---
group: Getting started
sidebar_position: 2
icon: download
description: The blodbok executable contains the generator, preview server, diagram renderer, reader interface and illustrated manual.
---
# Installation

The blodbok executable contains the generator, preview server, diagram renderer, reader interface and illustrated manual.

## Use the Linux binary

On x86-64 Linux, extract the release archive and run these commands from the extracted folder.

```sh
mkdir -p "$HOME/.local/bin"
install -m 755 blodbok "$HOME/.local/bin/blodbok"
export PATH="$HOME/.local/bin:$PATH"
blodbok --version
```

To keep the command available after closing the terminal, include `$HOME/.local/bin` in your shell’s startup path.

## Build from source

Use Rust 1.100.0 and Cargo. From the source directory, run the tests and install locally.

```sh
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
