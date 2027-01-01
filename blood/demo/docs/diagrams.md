---
group: Writing docs
sidebar_position: 8
icon: diagram
description: Write Mermaid in a fenced block. blodbok compiles it to an SVG during the build, so the browser can display it without a diagram library.
---
# Diagrams

Write Mermaid in a fenced block. blodbok compiles it to an SVG during the build, so the browser can display it without a diagram library.

## Flowcharts

```mermaid
flowchart LR
    A[Edit] --> B{Valid?}
    B -->|Yes| C[Publish]
    B -->|No| D[Revise]
    D --> A
```

Expand **Mermaid source** to inspect or copy the diagram. Paste it into a code fence labelled `mermaid` on your own page.

## Sequence diagrams

```mermaid
sequenceDiagram
    participant Editor
    participant blodbok
    participant Browser
    Editor->>blodbok: Save page
    blodbok->>blodbok: Check links
    Browser->>blodbok: Check revision
    blodbok-->>Browser: New revision
    Browser->>blodbok: Load HTML
```

## Rendering limits

Use trusted input. Each distinct diagram runs in a child process with a four-second timeout. The child runs with your permissions. Local process monitors may see the encoded diagram source. The source can be up to 16 KiB and 300 lines, and the SVG can be up to 4 MiB. If rendering fails, `check` and `build` report the page and leave the previous site intact.
