---
group: Writing docs
sidebar_position: 5
icon: pen
description: Write in CommonMark with tables, task lists, strikethrough, footnotes and GitHub-style alerts.
---
# Markdown

Write in CommonMark with tables, task lists, strikethrough, footnotes and GitHub-style alerts.

## Page titles

Use an opening level-one heading for the title. An optional front matter title takes precedence. Level-two and level-three headings populate the outline and divide the page into searchable sections.

## Tables

```md
| Command | Writes files |
| --- | --- |
| check | No |
| build | Yes |
```

| Command | Writes files |
| --- | --- |
| check | No |
| build | Yes |

## Callouts

```md
> [!TIP]
> Link to the Markdown source file.
```

> [!TIP]
> Link to the Markdown source file.

## Task lists

- [x] Write the page.
- [x] Check its links.
- [ ] Review the published result.

## Raw HTML

blodbok displays HTML as text. Use Markdown for content and a [stylesheet](themes.md) for layout. MDX components and JSX are unsupported.
