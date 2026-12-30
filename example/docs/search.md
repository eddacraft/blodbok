---
group: Customisation
sidebar_position: 11
icon: search
description: Press Ctrl+K, ⌘K or / to find a page. Use the arrow keys to select a result and Enter to open it.
---
# Search

Press Ctrl+K, ⌘K or / to find a page. Use the arrow keys to select a result and Enter to open it.

## Ranking

blodbok matches words across titles, section headings, paragraphs and code. Exact title matches score highest. Matching ignores case and common accents. Search for `reading order` to jump directly to a section in Navigation.

## Index size

The browser requests `assets/search.json` on the first search and reuses the data on subsequent searches within that page. The index contains the text of published sections. Serve it with HTTP compression for larger manuals.

## Boundaries

Build public and restricted documentation separately. Protect each private project’s HTML, media and search index at the host. blodbok generates static files and has no login service.
