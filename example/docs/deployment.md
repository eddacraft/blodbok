---
group: Customisation
sidebar_position: 12
icon: cloud
description: blodbok writes directory-style HTML that can be hosted under a domain or a path prefix.
---
# Deployment

blodbok writes directory-style HTML that can be hosted under a domain or a path prefix.

## Prepare an artefact

```sh
blodbok check
blodbok build
```

Upload the contents of `dist/` as one release. Keep the hidden ownership marker local if your host excludes dotfiles. The preview server is for local development only.

## Hosting rules

- Serve `index.html` for directory requests. By default, redirect slashless paths to the directory URL. If you set `trailing_slash = false`, configure the host to serve those paths directly.
- Serve CSS, JavaScript, JSON, SVG and WOFF2 files with their usual media types.
- Forward the complete `assets/` tree alongside your page routes.
- Revalidate assets on deployment. File names are stable across builds.

## Verify a release

Load a deep link in a fresh browser session. Follow an internal link, open an image and run a search. For restricted manuals, verify access controls on both pages and assets.
