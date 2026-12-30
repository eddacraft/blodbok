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

blodbok pins the native `mermaid-svg` renderer. Mermaid syntax and layout can differ from the browser implementation. Test a representative diagram before migrating a collection.

A diagram can use up to 16 KiB of source and 300 lines. Each distinct diagram runs in a child process with a four-second deadline and a 4 MiB output limit. A render error stops publication. Use a pre-rendered SVG for unsupported syntax.
