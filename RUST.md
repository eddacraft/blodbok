# blodbok 0.2.0-preview.4 (Rust compatibility build)

blodbok compiles a directory of Markdown into a complete static documentation site. It ships as one native executable with a small reader interface, a local search index, a preview server and a native Mermaid renderer.

Blood is the primary implementation. This Rust executable is the compatibility preview for live reload, governed publishing, agent exports, freshness checks, verified examples and versioned documentation. Each archive contains the executable, documentation and licence notices. The private offline reader and its manual are excluded. Preparing an archive does not authorise distribution.

Preview limits: use trusted inputs, keep private files outside the project, and do not treat this preview as a hosting service. MDX and framework plugins are unsupported.

## Try the Linux build

Build from the tagged source with Rust 1.100.0 and Cargo, then run the example from the release directory.

```sh
git clone --branch v0.2.0-preview.4 --depth 1 https://github.com/eddacraft/blodbok.git
cd blodbok
cargo build --locked --release
cd target/release
./blodbok demo handbook
./blodbok serve handbook
```

Open http://127.0.0.1:3131/ and edit `handbook/docs/index.md`. Press Ctrl+C to stop the preview. To start a clean project, use a fresh folder.

```sh
./blodbok init manual
./blodbok check manual
./blodbok build manual
```

Serve the contents of `manual/dist/` on any static server with directory indexes. Routes use trailing slashes by default. You can host a site under a prefix as links and assets are relative. A normal site needs HTTP for search and directory navigation. The separately packaged one-file manual is a local preview of the example.

## Build the executable from source

Use Rust 1.100.0, edition 2024, on a machine with a native linker. The lockfile fixes the dependency graph. The initial Cargo build needs registry access or a populated cache.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release
./target/release/blodbok serve example
```

For a static x86-64 Linux binary, install the `x86_64-unknown-linux-musl` Rust target and build with `cargo build --locked --release --target x86_64-unknown-linux-musl`. Windows uses `blodbok.exe`. The Linux archive from native CI uses the GNU target. Verify a separate musl build before relying on static linking. The native CI matrix runs formatting, linting, tests, a release build and an example check on Linux, Windows and macOS.

## Author a site

Edit `blodbok.toml` and add pages under `docs/`. An empty TOML file is valid. Use `true` or `false` for `draft`, `unlisted` and `public_unlisted`. The importer and compiler accept mixed case and trailing comments and reject invalid flags. Unlisted pages cannot be navigation tabs. The example includes a 15-page reference manual. The opening H1 becomes the title. Leading HTML comments are ignored and source view preserves the Markdown. Add optional scalar front matter for page labels, group order, icons and drafts.

```md
---
group: Tutorials
sidebar_label: First steps
sidebar_position: 1
icon: compass
---
# Configure your workspace

Read [the reference](reference.md#settings).
```

- `guide.md` becomes `guide/index.html`. A folder index maps to that folder. Use one of the two forms per route.
- Write internal links to Markdown paths, with optional heading fragments. Absolute URLs starting with HTTP or HTTPS are passed through. A leading slash means the root of this documentation project.
- Use `.md`, lower-case extension, and file names consisting of letters, digits, dots, hyphens or underscores. Hidden paths are skipped. The project rejects symlinks.
- Tables, task lists, alerts, footnotes and strikethrough extend CommonMark. Raw HTML is escaped. The front matter reader supports a small subset of YAML. MDX, JSX, Docusaurus plugins, executable code fences and nested YAML are outside this release.
- Local image files retain their original bytes. Select an image to zoom. Label a fence `mermaid` for build-time SVG. Each distinct diagram renders once per build in a child process of the same executable. The native renderer has syntax and layout differences from browser Mermaid. Limits per diagram are 16 KiB of input, 300 lines, four seconds and 4 MiB of output.
- Search runs in the browser. The index loads on first search, ranks matches in titles, headings and body text, and contains listed page text. A large index is downloaded in one request. Enable compression.
- Use an explicit site name, optional version, logo and ordered CSS files. Styles are resolved under `docs/`. The root element carries `data-theme="light"` or `data-theme="dark"`. The colour mode defaults to light and can be set to system or dark.

## Configure a published site

```toml
url = "https://docs.example.org/handbook/"
lang = "en-AU"
tabs = [
  {label = "Handbook", page = "index.md", scope = ""},
  {label = "API", page = "api/index.md", scope = "api/"}
]
```

Listed pages also carry social preview tags (`og:` and `twitter:card`) when `url` is set, and links to both feeds when `blog` is set. There is no preview image. Set `trailing_slash = false` when the host serves pages without a final slash. It applies to canonical links, social tags, feeds, the sitemap and every link between pages, including search results and redirects. It needs a `url` or a `mount`, because relative links depend on the slash. Local `serve` keeps the slash.

The optional `url` is the full public base URL. It sets the mount from the path or uses the configured `mount` when given an origin. Paths must agree if both are present. Only listed pages receive canonical links and sitemap entries. Omit `url` for private builds or standalone previews. All builds include a themed `404.html` that uses the configured mount, defaulting to the origin root. Configure the host to return it with HTTP 404. Local `serve` suppresses public metadata. The language defaults to `en`. It identifies the document language and does not translate interface labels.

With `scope` on each tab the longest matching folder prefix selects the active tab, sidebar and previous/next links. The empty prefix collects remaining pages. All pages must be covered. Omit `scope` on all tabs for a shared sidebar. Search covers the whole build, so keep different access policies in separate projects.

## Moving a Markdown site from Docusaurus

```sh
blodbok migrate old-site/docs handbook
blodbok check handbook --routes handbook/routes.txt
blodbok build handbook
```

Import a docs directory into a new destination. blodbok copies Markdown and supported images, CSS and fonts. It reads folder labels from `_category_.json`, preserves scalar front matter and creates aliases for changed document IDs. A label containing ` / ` loses those spaces, because ` / ` separates sidebar levels. It never executes TypeScript sidebars. Convert MDX, JSX and YAML category files first. The importer does not carry over exact sidebar order, design tokens or access boundaries. Configure those yourself. The input tree remains untouched. Errors name the source file, and names blodbok cannot publish are refused before the destination is created. If validation fails after copying, fix the staged files and run `check` again.

During migration, blodbok warns when it finds an unknown directive such as `:::warningg` or unexpected text after a bracketed title such as `:::tip[Warning] trailing text`. Each warning names the file. The opening line stays visible as written in the reader and in the Markdown source. A title may end with an attribute list such as `:::tip[Warning]{.wide}`. blodbok ignores the attributes when rendering. Fenced code examples stay literal and produce no warnings.

The generated list is an estimate from file names, IDs and slugs. Compare with an export of the deployed paths, especially numbered folders, custom routing and translated pages. Supply one site-relative path per line without the mount or query string. For example, `/guide/#setup` checks a specific heading. Blank lines and comments starting with `#` are ignored. A redirect satisfies a path check only. Empty inventories, missing headings, unlisted pages and drafts fail validation. A case-only alias produces a warning and the importer records the canonical spelling. Check the original spelling separately on case-sensitive hosts. Choose a destination outside the source tree.

### Navigation and redirects

```toml
groups = ["Start", "Guides", "Guides / API", "Guides / CLI"]
collapsed_groups = ["Guides / API"]
flat_groups = ["Overview"]
edit_url = "https://github.com/example/project/edit/main/docs/"

[redirects]
"/previous/start/" = "guides/start.md"
```

Folders nest automatically. Override with `group: Guides / API` and use `sidebar_position` to order pages. Names in `groups` and `collapsed_groups` ignore letter case. A parent you leave out takes the place of its first listed child. Configure the edit folder explicitly to enable GitHub links on listed source pages. The file path determines the canonical route. A scalar `slug` supplies an additional path relative to the folder, or the site root if it starts with `/`. An unlisted page gains no additional path, and a `[redirects]` entry cannot target one. Redirects are static HTML refresh pages with a fallback link. Configure HTTP redirects at the host if you need status codes, query strings or fragment preservation.

A group in `flat_groups` shows its pages without a heading, in the position set by `groups`. Use it for a page that sits outside any category. Only top-level groups can be flat.

### Footer

```toml
footer_text = "© 2026 Example"
footer_links = [
  {label = "Handbook", page = "index.md"},
  {label = "Source", url = "https://github.com/example/project"}
]
```

The footer appears when either setting is present. Each link needs a label and either a listed page or an HTTPS address. Style it with `.site-footer` in your own CSS.

### Writing guides

Use standalone `:::note`, `:::tip`, `:::info`, `:::warning`, `:::danger`, `:::success`, `:::important` or `:::caution` blocks with a closing `:::`. An optional title follows in brackets, or after a space as in Docusaurus 2. Keep directives at column one. Nested blocks fail the build. Put adjacent named fences together for keyboard-accessible tabs. Without JavaScript the reader sees every example.

````md
:::tip[Installation]
Choose a shell below.
:::

```bash tab="Linux"
blodbok --version
```

```powershell tab="Windows"
blodbok.exe --version
```
````

### Publishing updates

Set `blog = "news"` and `url = "https://docs.example.org/"` at the top level. Put posts in `docs/news/` with scalar front matter `title`, `date` (YYYY-MM-DD) and optional `description`. The folder needs at least one listed post. Reserve its index for the generated newest-first list. The build writes `news/rss.xml` and `news/atom.xml` with dated summaries and absolute links. Live preview suppresses public feeds. Draft and unlisted posts stay out of feeds and the index. Unlisted pages still have direct URLs.

## Bring your own design tokens

Copy your token stylesheet to `docs/brand/tokens.css` and your logo to `docs/brand/mark.svg`. Styles load in the listed order, after the built-in stylesheet.

```toml
name = "Handbook"
theme = "dark"
logo = "brand/mark.svg"
styles = ["brand/tokens.css", "brand/adapter.css"]
```

In `docs/brand/adapter.css`, map blodbok's variables to your tokens. Replace the `--brand-*` names with your own.

```css
:root[data-theme] {
  --paper: var(--brand-surface);
  --ink: var(--brand-heading);
  --body: var(--brand-text);
  --subtle: var(--brand-text-muted);
  --line: var(--brand-border);
  --soft: var(--brand-surface-raised);
  --accent: var(--brand-link);
  --tint: var(--brand-link-background);
  --font: var(--brand-font-sans);
  --mono: var(--brand-font-mono);
}
```

If your tokens name custom fonts, add the font stylesheet to `styles` and keep its relative paths to the font files. Include the font licences.

## Hosting multiple collections

- Keep a separate project, output directory and search index for every access policy. The host controls all reads, including media, JavaScript and search. Never serve private output on a public static origin.
- Set `mount = "/docs/"` to generate origin-relative paths for a host that serves clean URLs and aliases. Mount the *contents* of `dist/` at that path. Use `mount = "/"` for the origin root. Mounted builds also emit `404.html`.
- Set `logout = "/auth/logout"` to add a same-origin POST form. The host must handle that endpoint. Local `serve` always uses the loopback root and omits logout.
- Use `collapsed_groups = ["Reference"]` for initially closed sidebar groups. A page with `unlisted: true` or `public_unlisted: true` remains addressable by URL and carries a noindex tag. blodbok skips it in the sidebar, pager and search. Anyone with access to the collection can still read it.

### Build one governed collection

The 0.2.0-preview.4 executable includes the `--policy` option.

Run `blodbok build handbook --policy private-run` with an immutable source tree and a separate, operator-controlled directory. Use a fresh private directory per collection, audience and mount, outside the project and its history. Protect that directory and all build logs with the operator's access controls. The operator must verify the source revision and policy independently before invoking blodbok. The command compares the supplied revisions. It does not authenticate the operator or attest to the checkout.

The operator supplies two regular JSON files. For a manual containing only `handbook/docs/index.md`, a minimal `private-run/request.json` can look like this.

```json
{
  "scope": {"collection":"handbook","audience":"signed-in","mount":"/manual/","policy":"P1","source":"S1"},
  "records": [{"id":"intro","path":"index.md","policy":"P1"}]
}
```

Supply the current snapshot separately in `private-run/policy.json`. This example permits the listed introduction and its embedded Markdown, navigation and search.

```json
{
  "scope": {"collection":"handbook","audience":"signed-in","mount":"/manual/","policy":"P1","source":"S1"},
  "eligible": ["intro"], "denied": [],
  "enabled": ["embeddedSource","navigation","search"],
  "approvedAssets": [], "offline": false
}
```

- Use `public`, `signed-in` or `licensed` for the audience. The inventory binds logical IDs to paths under `docs/`. Keep removed records in it for an explicit absence decision. Only eligible records in this inventory can produce pages. Front matter can restrict visibility. Historical `blodbok.toml` settings and author-supplied slugs cannot grant access or add destinations.
- Each eligible listed page gets HTML. Other switches include `pager`, `summary`, `sitemap`, `feed`, `edit` and `alias`. Provide the approved absolute base `url` for the sitemap or collection feeds. Feeds require dated posts. Set `editUrl` to an approved GitHub folder and `aliases` to an ID-to-absolute-site-path map for those features. Direct-only pages get noindex HTML and, when enabled, embedded source. Only links to listed pages, local fragments and classified local media are supported. Private comments and unknown front matter fields fail validation.
- List approved local media paths and logical diagram names in `approvedAssets`. Explicit `deniedAssets` take precedence. Optional `styles` and `diagrams` maps associate each page ID with an array of stylesheet paths or diagram names in fence order. Give identical diagrams the same name. The builder follows literal local CSS imports and URLs. It rejects unsupported indirect references, escaped or commented CSS and non-standalone SVG dependencies. Use reviewed assets and documents. The bundled reader scripts, styles, font, licence and mark travel with each site.
- The `agent` policy switch records eligibility. Exporting Markdown also requires a request. The `query` switch records eligibility only. A request for `"offline":true` checks redistribution approval for the entire listed public collection and its reachable assets. The build records eligibility in the private manifest. Only the [separate rehearsal](docs/offline-reader.md) can produce a standalone reader for the approved synthetic manual.

**Keep the bundle private.** Only `private-run/dist/site/` is candidate host input. The sibling `manifest.json` contains restricted decisions, including excluded IDs and routes. The build replaces these together and leaves the project's ordinary `dist/` alone. A failed replacement can leave older files on disk.

The host must check the current policy, identity, entitlement and object permission on every request, including aliases, assets, search and cache hits. Partition and retire cache entries by full scope and destination. The Rust helper `PublicationScope::verify` compares the stored and independently current scopes. A match alone grants no access. Deny stale reads even during replacement failures or rollback. Keep ordinary builds and local previews outside this delivery path.

### Export Markdown for agents

Add `"agent"` to the policy's `enabled` list and set `"agent": true` at the top level of `request.json`. Rerun the governed build. Only listed pages with an agent grant can appear. With the example above, mounting `private-run/dist/site/` at `/manual/` exposes three additional paths to authorised readers.

| Path | Contents |
| --- | --- |
| `/manual/llms.txt` | Links to Markdown pages, sorted by canonical route |
| `/manual/llms-full.txt` | All eligible pages in the same order, each with a title and canonical link |
| `/manual/index.md` | The introduction, without its front matter |

Each nested page gets its own `index.md`. Page links and fragments resolve against the mounted HTML pages, and images use approved media paths. Code examples retain literal text. Keep private information out of prose and code. The exporter rejects private metadata and unsupported raw HTML. Reserve these paths in the collection, including aliases that differ only in case.

Remove the request flag and rebuild to retire the endpoints. A build with no eligible pages also emits no agent files. Invalidate old copies on the host, including cached responses. The manifest's `agent` bit alone cannot tell you whether an export was requested.

### Check documentation freshness

Use a local Git repository with the project at its root. First replace `S1` in **both** operator files with the full, verified commit ID of the checked-out source, then rebuild. Supply a separate `private-run/review.json` outside the checkout. Set `scope` to the same five current values. Replace the placeholders below with full lowercase commit IDs and supply the review and assessment times in UTC Unix seconds.

```json
{
  "scope": {"collection":"handbook","audience":"signed-in","mount":"/manual/","policy":"P1","source":"<current-commit>"},
  "now": 1704585600,
  "records": [
    {"id":"intro","paths":["docs/index.md"],"reviewed":"<reviewed-commit>","reviewedAt":1704067200,"intervalDays":7}
  ]
}
```

Select only listed records. Use repository-relative file paths and include the files whose changes should trigger a review. blodbok checks that the current Git tree is readable, then compares the selected paths between the reviewed and current commits. Keep the checkout immutable and verify its contents independently. Uncommitted edits fall outside the comparison.

```sh
blodbok freshness handbook --policy private-run
blodbok freshness handbook --policy private-run --json --strict
```

The first command prints aggregate counts. The second prints the same counts as JSON and enables strict exit status. Both write per-page results to **private-run/freshness.json**. Keep that file private, run one assessment at a time and use only a report from a successful assessment of the current selection. A stale manifest or an ineligible record invalidates the entire request.

- **Drift** is changed if a tracked file changed, moved or disappeared. Incomplete or unrelated history can leave drift unknown.
- **Age** is overdue at the exact interval boundary. In this example six days have passed, so an unchanged page is current. A missing clock or future review makes age unknown. Supply a positive integer for `intervalDays` or omit the field to disable only the age check. A value of `null` is invalid.

The default exit status is 0 for a valid assessment, including unknowns. With `--strict`, any changed, overdue or unknown result yields 1. Invalid inputs or a failed assessment yield 2 in either mode. Neither command changes the site.

### Verify synthetic CLI examples

The [private verification protocol](docs/cli-examples.md) lets a CI owner compare explicitly selected examples with a reviewed registry. Only a separate, trusted supervisor can start the fixed synthetic fixture. The `verify-examples` command checks the current governed build and the supervisor's receipts. Rendering, previewing and migrating documentation never execute example text.

### Build versioned documentation

Use [versioned documentation](docs/versioned-docs.md) to build a private set from explicitly allowed, immutable Git snapshots. The operator must approve each page and asset for both the historical version and the current audience. Keep the combined manifest private and recheck access before serving any version.

## Operational behaviour

Use trusted inputs. An ordinary build without `--policy` includes all supported image, CSS and font files under `docs/`, including media linked only by drafts. Keep private assets outside the public tree. The renderer process boundary is for fault containment. It does not sandbox hostile documents. The preview server binds to loopback, polls for file changes and retains the last valid snapshot on a compilation error.

The build validates the complete project in memory before writing. It stages files beside `dist/` and swaps directories by rename. It refuses to overwrite a non-empty directory without the blodbok marker. Everything in a marked output directory is disposable. A crash between renames can leave `.blodbok-previous` or `.blodbok-building`. Inspect those directories and restore the last complete output before rebuilding. Deploy a completed artefact via the host’s release mechanism.

## Optional developer checks

The generator has no JavaScript toolchain dependency. The following optional release scripts use Node.js. The last script also requires Playwright and a Chromium browser. Set `CHROMIUM` to an explicit executable if necessary.

```sh
./target/release/blodbok build example
node scripts/preview.mjs blodbok.html
node scripts/benchmark.mjs ./target/release/blodbok
node scripts/browser.cjs ./target/release/blodbok blodbok.html
```

The preview helper supports this example. Regular builds generate a multi-page site. The embedded example is compiled into the executable by `build.rs`. Only place distributable material in the example documentation folder.

## Licence

blodbok is licensed under the [Apache License, Version 2.0](LICENSE) (`Apache-2.0`). Third-party components retain their own licences. See [acknowledgements](ACKNOWLEDGEMENTS.md), [third-party notices](THIRD-PARTY-NOTICES.txt) and the [Inter font licence](web/Inter-OFL.txt).

## Updating acknowledgements

The release archives carry `ACKNOWLEDGEMENTS.md` beside the executable. The existing notices also cover the toolchain, font and static Linux distribution. The generator and scanner run only during maintenance and CI. Building and using blodbok requires neither tool.

The unmodified [starter v1.3.0](https://github.com/eddacraft/acknowledgements-starter/tree/1430a70d6030010724effa220a7ee8c52a167dc2) lives at `tools/starters/acknowledgements`. For an upgrade, replace that entire directory from a reviewed release, verify the new commit and update the version and file digest in `.github/workflows/test.yml`. Keep consumer settings in `attribution.toml` and the Rust licence policy in `licences.toml`. Follow the [starter instructions](tools/starters/acknowledgements/AGENTS.md).

After a dependency or policy change, use Bash, Python 3.11+, jq and `cargo-about` 0.9.3 at the repository root. Install the scanner once with `cargo install cargo-about --locked --version 0.9.3` or use the verified Linux release in CI.

```sh
KIT=tools/starters/acknowledgements
cargo fetch --locked
"$KIT/expand-licences.sh"
"$KIT/generate-acknowledgements.sh"
"$KIT/expand-licences.sh" --check
"$KIT/generate-acknowledgements.sh" --check
```

Review and commit the updated inputs and generated files together. Keep manual credits outside the Rust markers. CI checks both generated files before native packaging and draft releases.

## Continuous integration

Pushes and pull requests run **Quick checks** on Linux alongside the native release builds. The job checks formatting, Cargo metadata, JavaScript syntax, Clippy and the test suite. It also builds the example and verifies the generated HTML, reader assets, Mermaid diagrams and search targets. The native jobs run platform checks on Windows and macOS and package all three builds. A new commit on a pull request cancels its superseded run.

To repeat the site check locally after running the Rust checks above, run `cargo run --locked -- build example` followed by `node scripts/check-example.mjs`.

## Release process

See the [release runbook](docs/release-runbook.md) for the operator checks. A merge, a draft release and publication are separate decisions. This guide grants no authority to tag or publish.

The native matrix runs `node scripts/package.mjs` after testing each build. It packages the native executable, README, changelog, acknowledgements, third-party notices and licences, then unpacks the archive, compares the Apache licence and acknowledgements with the source files, checks the version and validates a new demo. The resulting `.tar.gz` and `.sha256` files are available from GitHub Actions. For a local musl package use `node scripts/package.mjs x86_64-unknown-linux-musl` after compiling that target.

An authorised push of a `v` tag matching the binary version runs the same checks, verifies all three digests and prepares a **draft** GitHub release with the archives and combined `SHA256SUMS`. Review the changelog, licence and intended audience before publishing. Verify downloaded archives against the corresponding entries with `sha256sum --check --ignore-missing SHA256SUMS`.
