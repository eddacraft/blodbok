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

The Blood Mermaid renderer runs inside blodbok. Use trusted input. Each diagram is limited to 16 KiB and 300 lines with a 4 MiB SVG limit. There is no worker timeout. A rendering failure stops publication.
