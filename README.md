<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/brand/blodbok-wordmark-white.svg">
    <img src="docs/brand/blodbok-wordmark-void.svg" width="376" height="64" alt="blodbok">
  </picture>
</h1>

blodbok turns Markdown into fast, searchable documentation sites. One binary, with everything you need built in.

**[Read the live manual](https://eddacraft.github.io/blodbok/)** · [Quick start](#quick-start) · [What it does](#what-it-does) · [Commands](#commands) · [Two builds](#two-builds) · [Preview limits](#preview-limits) · [Develop](#develop)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/brand/manual-dark.webp">
  <img src="docs/brand/manual-light.webp" alt="The blodbok manual: a sidebar of pages, the Introduction page with its quick start, and an outline of headings on the right">
</picture>

> [!IMPORTANT]
> **[v0.2.0-preview.4](https://github.com/eddacraft/blodbok/releases/tag/v0.2.0-preview.4)** is a preview. Use it only for projects you trust and whose every file can be public. See [preview limits](#preview-limits).

## Quick start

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

### Try the manual

```sh
blodbok demo handbook
blodbok build handbook
```

`handbook/dist/` now holds the illustrated manual shown above. Serve it with Python 3 or any static server that supports directory indexes.

```sh
python3 -m http.server 8000 --directory handbook/dist
```

Open [localhost:8000](http://localhost:8000/). To change a page, edit it under `handbook/docs/`, run `blodbok build handbook` again and refresh.

## Build from source

On x86-64 Linux, install Git, [Just](https://just.systems/) 1.46, Python 3.11 or later, curl, tar, binutils and Clang 19 or later. Put `clang` on your PATH or set `BLOOD_CC` to its absolute path. On macOS select Homebrew LLVM alongside Xcode. For Ubuntu’s `clang-19` package, run `export PATH="/usr/lib/llvm-19/bin:$PATH"` first.

```sh
git clone --depth 1 https://github.com/eddacraft/blodbok.git
cd blodbok
just
export PATH="$PWD/target/blood:$PATH"
blodbok --version
```

The first build downloads Blood 0.0.30 and checks the archive digests. Site generation works offline.

## Start your own site

```sh
blodbok init manual
blodbok check manual
blodbok build manual
```

`init` creates two pages and a settings file:

```text
manual/
  blodbok.toml      site name, theme, tabs, redirects
  docs/
    index.md        /
    guide.md        /guide/
```

The first H1 is the page title. Link to other pages by their Markdown path, such as `[the guide](guide.md#build-the-site)`. A broken link fails the build.

Coming from Docusaurus? `blodbok migrate docs new-site` imports a Markdown tree into a new project and leaves the original untouched.

## What it does

- **Search:** every heading is a search target. The index is a local file that loads when a reader first searches.
- **Diagrams:** Mermaid fences become SVG at build time.
- **Checks:** links, headings, images and diagrams are validated before `dist/` is replaced. A failed build leaves the previous site in place.
- **Navigation:** the sidebar follows your folders. Add tabs, groups, redirects and a footer in `blodbok.toml`.
- **Reading:** light and dark themes, highlighted code, code tabs, callouts, image zoom and copy buttons.
- **Publishing:** plain HTML for any static host, with optional sitemap, canonical links and RSS and Atom feeds.
- **Theming:** your own logo, stylesheets and fonts.

## Commands

| Command | Behaviour |
| --- | --- |
| `blodbok init <folder>` | Create a two-page starter |
| `blodbok demo <folder>` | Create the illustrated manual |
| `blodbok check [folder]` | Validate the site without writing it |
| `blodbok check [folder] --routes routes.txt` | Also check public paths and fragments, one per line |
| `blodbok build [folder]` | Validate the site, then replace its generated `dist/` |
| `blodbok migrate <docs> <new-site>` | Import a Markdown tree into a new project |

`check` and `build` use the current directory when you leave out the folder.

## Two builds

This repository holds two implementations. **Blood is the primary one**, and everything above describes it. The Rust build is a compatibility preview for features that Blood does not have yet.

| | Blood | Rust |
| --- | --- | --- |
| Build it with | `just` | `just reference` |
| Executable | `target/blood/blodbok` | `target/release/blodbok` |
| `init`, `demo`, `check`, `build`, `migrate` | yes | yes |
| Live reload with `blodbok serve` | no | yes |
| [Versioned docs](docs/versioned-docs.md), freshness checks, [verified examples](docs/cli-examples.md) | no | yes |
| Governed publishing and agent exports | no | yes |

See the [Rust compatibility preview](RUST.md) for its commands and full reference.

## Preview limits

- **Everything under `docs/` can become public.** Images and other media are copied even if only a draft uses them. Keep private files outside the project.
- **Trusted input only.** The renderer does not sandbox hostile documents. Each distinct Mermaid diagram runs in a child process with a four-second timeout. A failed diagram stops the build and preserves the previous site.
- **Markdown only.** MDX, JSX and framework plugins are unsupported.
- **Compatibility.** Blood and Rust can generate different heading links for punctuation and inline code. Check existing bookmarks with `blodbok check manual --routes routes.txt` before switching builds.

## Develop

Blood sources are in [blood/](blood/), the reader interface in [web/](web/) and the Rust build in [src/](src/). Run `just --list` to discover the recipes. CI uses Just 1.46.0.

| Command | What it runs |
| --- | --- |
| `just` | Build the Blood executable |
| `just smoke` | Build, then check the demo, commands, search targets, diagrams and failed builds. Needs no Rust. |
| `just test` | The smoke checks plus the CLI and publishing tests. Needs rustc 1.100.0. |
| `just package` | Make a local development archive with its checksum and notices. This is not a release. |
| `just reference` | Build the Rust executable |

<details>
<summary>How the Blood build works</summary>

[scripts/bootstrap.py](scripts/bootstrap.py) verifies the Blood 0.0.30 compiler and source archives against pinned SHA-256 digests and caches them in `target/cache/`. It compiles [the Blood tools](scripts/tasks/) in an isolated workspace. They embed the reader and demo, build offline and install `target/blood/blodbok`. Python handles compiler bootstrap and scratch cleanup. On Windows install Python as `python` and use Git Bash for Just. On Windows the executable is `blodbok.exe`.

The [example](example/) manual is a shared fixture for both builds. [Demo overrides](blood/demo/) replace the pages that differ in the Blood CLI. `plans/verification/` holds synthetic test fixtures, not product documentation.

</details>

<details>
<summary>Compare the two builds</summary>

Build both with `just build reference`, then run `just compare`. It uses the example, or a trusted public project folder given as the first argument. The driver works on isolated copies and checks the output file list, static assets, search targets and diagram presence. It then records 51 alternating rebuilds per binary after warm-up, checks the outputs again, and prints timings and binary sizes. Rendering still needs a visual review. See [benchmarks](benchmarks/README.md) for how to measure and report results.

</details>

Read [CONTRIBUTING.md](CONTRIBUTING.md) before you open a pull request, and report vulnerabilities through [SECURITY.md](SECURITY.md). Maintainers can also use the [offline reader rehearsal](docs/offline-reader.md) and the [release runbook](docs/release-runbook.md), which covers the Rust preview.

## Choose a project

Choose **blodbok** for a searchable manual built from Markdown. Choose [edda-web](https://github.com/eddacraft/edda-web) to build custom pages, interactive components and request handlers in Blood. You can use both independently or [share public articles](docs/portable-markdown.md) between an application and its manual.

## Licence

[Apache-2.0](LICENSE). Third-party notices: [Blood](blood/ACKNOWLEDGEMENTS.md) and [Rust](ACKNOWLEDGEMENTS.md).
