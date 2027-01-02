---
group: Getting started
sidebar_position: 2
icon: download
description: Download the Linux x86-64 preview or build from source with Blood 0.0.30.
---
# Installation

## Linux x86-64 download

On x86-64 Linux with glibc, download the [Blood preview](https://github.com/eddacraft/blodbok/releases/download/v0.2.0-preview.4/blodbok-0.2.0-preview.4-linux-x64.tar.gz) and its [checksum](https://github.com/eddacraft/blodbok/releases/download/v0.2.0-preview.4/SHA256SUMS). Run these commands in a fresh folder. The executable needs no compiler, Node.js or Rust at runtime.

```sh
base=https://github.com/eddacraft/blodbok/releases/download/v0.2.0-preview.4
curl -fLO "$base/blodbok-0.2.0-preview.4-linux-x64.tar.gz" &&
curl -fLO "$base/SHA256SUMS" &&
sha256sum --check SHA256SUMS &&
tar -xzf blodbok-0.2.0-preview.4-linux-x64.tar.gz &&
export PATH="$PWD/blodbok-0.2.0-preview.4-linux-x64:$PATH" &&
blodbok --version
```

Expect `blodbok 0.2.0-preview.4`. The PATH change lasts for this shell. If your system uses musl or reports a missing glibc version, build from source.

## Build from source

On x86-64 Linux, install Git, [Just](https://just.systems/) 1.46, Python 3.11 or later, curl, tar, binutils and Clang 19 or later. Put `clang` on your PATH or set `BLOOD_CC` to its absolute path. On macOS select Homebrew LLVM alongside Xcode. For Ubuntu’s `clang-19` package, run `export PATH="/usr/lib/llvm-19/bin:$PATH"` first.

Clone the [blodbok repository](https://github.com/eddacraft/blodbok) and build the preview.

```sh
git clone --depth 1 https://github.com/eddacraft/blodbok.git
cd blodbok
just
export PATH="$PWD/target/blood:$PATH"
blodbok --version
```

Expect `blodbok 0.2.0-preview.4`. The first build downloads Blood 0.0.30 and its packages and checks their SHA-256 digests. The executable generates sites offline.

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
