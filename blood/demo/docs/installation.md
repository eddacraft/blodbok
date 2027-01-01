---
group: Getting started
sidebar_position: 2
icon: download
description: Build the development CLI with the pinned Blood compiler.
---
# Installation

## Build from source

On x86-64 Linux, install Git, Make, Node.js 22 or later, curl, tar, binutils and Clang 16 or later. Make sure `clang` is on your PATH. For Ubuntu’s `clang-19` package, run `export PATH="/usr/lib/llvm-19/bin:$PATH"` first.

Clone the [blodbok repository](https://github.com/eddacraft/blodbok) and build the preview.

```sh
git clone https://github.com/eddacraft/blodbok.git
cd blodbok
make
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

With Python 3 installed, run the following command and open [the local manual](http://localhost:8000/).

```sh
python3 -m http.server 8000 --directory manual/dist
```

Only build projects you trust. Everything under `docs/` can become public, including media linked only from drafts. Use the Rust preview for governed collections.
