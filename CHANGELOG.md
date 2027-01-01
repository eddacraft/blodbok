# Changelog

## Unreleased

Use `just` in place of `make` for source builds. Blood now drives asset generation, CLI checks, packaging, the standalone preview and benchmarks. The bootstrap uses Python 3.11+. Node.js remains for browser automation and reader syntax checks.

## 0.2.0-preview.4 — 1 January 2027

The first versioned public preview includes source and a Linux x86-64 Blood executable for trusted public projects. It uses Blood 0.0.30 and requires glibc. The Rust compatibility build retains live reload and governed publishing.

Run each distinct Mermaid diagram in a separate process with a four-second timeout. A failed worker stops validation before the site is replaced.

The Blood CLI now rejects leading `+++` TOML frontmatter in `check`, `build` and `migrate` before it can appear in HTML or search. See [how to share public articles with edda-web](docs/portable-markdown.md).

These settings work in both the Blood and Rust builds.

- Add a site footer with `footer_text` and `footer_links`.
- Show pages outside a sidebar category with `flat_groups`.
- Drop the final slash from page links, canonical links, feeds and the sitemap with `trailing_slash = false`. It needs a `url` or a `mount`.
- Add social preview tags to listed pages when `url` is set, and feed links when `blog` is set.
- Use `make` to build blodbok in Blood and `make test` to run the CLI and publishing contracts. The Rust preview remains available for live reload and governed collections.
- Give the illustrated manual an eddacraft header through its own `logo` and `styles` settings. The default theme for other sites is unchanged.

## 0.2.0-preview.3 — candidate

This is the first source snapshot in the blodbok repository. Blood is the primary implementation. The Rust executable remains the compatibility preview.

- Include the generator, illustrated manuals, product documentation and synthetic test fixtures.
- Keep governed publishing, agent exports, freshness checks, versioned documentation and live reload on the Rust executable.
- Record preview limits plainly: trusted public inputs, no MDX, and no authorised Blood release.

## 0.2.0-preview.2 — candidate

- Build [versioned documentation](docs/versioned-docs.md) from approved Git tags with separate search indexes, version links and a default destination.
- Export listed pages as mounted Markdown, `llms.txt` and `llms-full.txt` when the operator requests agent files and the policy permits them.
- Check tracked Git paths and review intervals with `blodbok freshness`. Detailed results stay private. Use `--strict` to fail on changes, overdue reviews or unknown results.
- Build one governed collection with `blodbok build <project> --policy <private-directory>`. The operator supplies the inventory and policy. Only the generated `site/` subtree is host input. Keep the manifest private and enforce the current policy on every request.

The host remains responsible for access checks and cache invalidation. The [CLI example checks](docs/cli-examples.md) require a separate supervisor. The [offline search rehearsal](docs/offline-reader.md) covers one synthetic manual. Generator archives exclude the private reader and manual.

## 0.2.0-preview.1 — candidate

- Import Markdown documentation, check old URLs, generate aliases and nest navigation categories.
- Migration now names files with unknown admonition kinds or unexpected text after a bracketed title. The reader keeps malformed guidance visible.
- Publish dated blog posts with RSS and Atom feeds.
- Add GitHub edit links, Docusaurus-style admonitions, accessible code tabs and more language highlighting.
- Nested folders now form nested sidebar groups. `groups` and `collapsed_groups` match group paths without regard to letter case, and a parent left out of `groups` takes the place of its first listed child.
- A `slug` now adds a redirect to its page. Unlisted pages gain no redirect.
- Builds reject output paths that differ only by letter case, or that need a file and a folder at one path, and name both.

## 0.1.0 — preview

- Added generated Rust acknowledgements to release archives and CI freshness checks. The executable remains standalone.
- Licensed blodbok under Apache-2.0 and added a check for the licence in every native archive.
- Build searchable static documentation from Markdown using a single Rust executable. Includes local preview, source validation, native Mermaid rendering, image zoom and custom themes.
- Added optional site URLs, canonical links, sitemaps, language tags and themed 404 pages. Drafts and unlisted pages stay out of sitemaps.
- Added folder scopes so tabs can have independent sidebars and previous/next navigation.
- Fixed comment highlighting in shell, YAML, JavaScript, Rust and Python. Leading HTML comments no longer duplicate the first heading or replace the page title.
- Native CI verifies archives and checksums for Linux, macOS and Windows. Matching version tags prepare a draft release.
