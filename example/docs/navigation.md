---
group: Writing docs
sidebar_position: 6
icon: compass
description: The sidebar follows the structure of your documentation. You can change the reading order without renaming files.
---
# Navigation

The sidebar follows the structure of your documentation. You can change the reading order without renaming files.

## Groups and labels

```yaml
---
group: Tutorials
sidebar_label: First steps
sidebar_position: 1
icon: compass
---
# Configure your first workspace
```

The short label appears in the sidebar. The complete title appears in the article, search results and browser tab.

## Reading order

List group names in `blodbok.toml` to choose their order. Extra groups follow alphabetically. The index at the root comes first in its group. Lower positions sort first, with the source path breaking ties.

```toml
groups = ["Tutorials", "Guides", "Reference"]
```

In large groups, **More pages** advances the visible set. Search covers the entire site.

## Deep links

Link to a page with its relative source path, such as `[Setup](../setup.md)`. Root-relative links start at `docs/`. Heading IDs use lower-case text with spaces replaced by hyphens. Repeated names get suffixes starting at `-1`.

Try [a link to the reading order](#reading-order).
