# Share public articles with edda-web

For an article you plan to use in both tools, start with a single plain-text H1 and leave out frontmatter. Keep the files in one directory. Link to sibling Markdown filenames. Use unique lower-case ASCII words separated by spaces for section headings, and join the words with hyphens in fragments.

Use this for `docs/index.md`.

```md
# Handbook

[Read the guide](guide.md#first-steps)
```

Put the target section in `docs/guide.md`.

```md
# Guide

## first steps

[Home](index.md)
```

Run `blodbok check` and `blodbok build`. In a default blodbok site the link opens `/guide/#first-steps`. The edda-web site supplies its own routes and article metadata.

Review the publication decision before copying a file. Keep drafts and unlisted pages outside the shared set. blodbok's own `---` metadata supports `draft: true` for excluding a page, but associated media can still be copied. The Blood CLI rejects a standalone `+++` on the first nonblank line in `check`, `build` and `migrate`. Export only the public body of an edda-web TOML article, with a heading and source-relative links. The Rust preview has a separate parser.

blodbok uses Blood 0.0.30. If you already build edda-web on Linux x86-64, you can reuse Clang 22 to run `just` here. blodbok downloads and checks its own pinned copy of Blood.
