<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/brand/blodbok-wordmark-white.svg">
    <img src="docs/brand/blodbok-wordmark-void.svg" width="376" height="64" alt="blodbok">
  </picture>
</h1>

blodbok turns Markdown into a searchable static site. **Blood is the primary implementation.** One executable reads the project, renders Markdown and Mermaid, checks links and writes a site with local search. Site generation works offline.

This is a development preview for trusted projects whose entire input tree can be public. Keep private material outside the project. Even media referenced only by drafts can be copied. Use the [Rust compatibility preview](RUST.md) for governed publishing, agent exports, freshness, verified examples, versioned docs and live reload.

Source: [github.com/eddacraft/blodbok](https://github.com/eddacraft/blodbok).

## Preview limits

- Blood covers `init`, `demo`, `check`, `build` and `migrate`. Live reload and governed collections stay on the Rust executable.
- Use trusted input only. The renderer does not sandbox hostile documents. Blood renders Mermaid in process without a time limit, so a bad diagram can crash or stall the build.
- MDX, JSX and framework plugins are unsupported.
- No Blood release or public deployment is authorised by this source tree.
- `plans/verification/` holds synthetic fixtures used by the tests. It is not product documentation.

## Build and try it

On x86-64 Linux, install Node.js 22 or later, curl, tar, binutils and Clang 19. For Ubuntu with clang-19 installed, run the following from a clean checkout.

```sh
export PATH="/usr/lib/llvm-19/bin:$PATH"
make
export PATH="$PWD/target/blood:$PATH"
blodbok --version
blodbok demo handbook
blodbok check handbook
blodbok build handbook
```

Serve `handbook/dist/` on a static HTTP server with directory indexes. Edit a page under `handbook/docs/`, then run `blodbok build handbook` and refresh. For a two-page starter, use `blodbok init manual` in a fresh directory.

| Command | Behaviour |
| --- | --- |
| `blodbok check [folder]` | Validate the site without writing it |
| `blodbok check [folder] --routes routes.txt` | Also check public paths and fragments, one per line |
| `blodbok build [folder]` | Stage the site and replace its generated `dist/` after validation |
| `blodbok migrate docs new-site` | Import a Markdown tree into a new project |
| `blodbok demo folder` | Create the illustrated Blood manual |
| `blodbok init folder` | Create a minimal site |

The current directory is the default for check and build. Keep `blodbok.toml` next to `docs/`. Start with `docs/index.md` and link to Markdown source files. The first H1 supplies the page title. Local assets, nested navigation, redirects, blog feeds, search and diagrams are generated at build time. MDX is unsupported. Mermaid runs in process without a worker timeout.

## Develop in Blood

Work in [blood/](blood/) and the shared [reader](web/). [The build](scripts/build.mjs) verifies the Blood 0.0.28 compiler and source archives using pinned SHA-256 digests. It caches archives in `target/cache/`, creates a temporary offline workspace, embeds the reader and demo and installs `target/blood/blodbok`. Run `node scripts/build.mjs` directly without Make. Windows uses `blodbok.exe`. Node and the compiler are build tools only.

- `make smoke` builds and checks the demo, command handling, search targets, diagrams and failed builds without Rust.
- `make test` also uses rustc 1.100.0 to run the existing CLI and publishing tests against the Blood executable. The test drivers launch the binary as a separate process.
- `make package` prepares a local development archive with its checksum and notices under `target/blood/`. That archive is not a release.
- `make reference` builds Rust into `target/release/` for compatibility checks. Running Cargo always selects Rust. The original [example](example/) remains a shared benchmark fixture. [Demo overrides](blood/demo/) describe the Blood CLI.

### Compare full site builds

Build both executables with `make build reference`. Run `node scripts/compare-sites.mjs` for the example or pass a trusted public project directory as the first argument. The driver makes isolated copies, checks the output file list, static assets, search targets and diagram presence, then records 51 alternating rebuilds per binary after warm-up. It checks the outputs again before printing timings and binary sizes. Rendering still needs a visual review.

## Documentation

- [Rust compatibility preview](RUST.md)
- [CLI example checks](docs/cli-examples.md)
- [Versioned documentation](docs/versioned-docs.md)
- [Offline reader rehearsal](docs/offline-reader.md)
- [Release runbook](docs/release-runbook.md)
- [Contributing](CONTRIBUTING.md)
- [Security](SECURITY.md)

## Choose a project

Choose **blodbok** for a searchable manual built from Markdown. Choose [edda-web](https://github.com/eddacraft/edda-web) to build custom pages, interactive components and request handlers in Blood. You can use both independently or [share public articles](docs/portable-markdown.md) between an application and its manual.

## Licence

[Apache-2.0](LICENSE). See [Blood notices](blood/ACKNOWLEDGEMENTS.md) and the separate [Rust inventory](ACKNOWLEDGEMENTS.md). The [release runbook](docs/release-runbook.md) covers the Rust preview. No Blood release or deployment has been authorised.
