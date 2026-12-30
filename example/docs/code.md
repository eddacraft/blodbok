---
group: Writing docs
sidebar_position: 9
icon: code
description: Fence examples with three backticks and a language name. Readers can copy a complete example in one click.
---
# Code blocks

Fence examples with three backticks and a language name. Readers can copy a complete example in one click.

## Terminal sessions

Use `sh` for commands. blodbok draws a prompt beside each line and omits the prompt from copied text.

```sh
blodbok check handbook
blodbok build handbook
```

## Syntax colours

A small lexical highlighter colours common tokens in shell, Rust, Python, Go, JavaScript, TypeScript, JSON, YAML, TOML and CSS. Other languages render as plain text.

```rust
fn main() {
    let title = "Field guide";
    println!("{}", title);
}
```

## Long lines

Code scrolls horizontally without moving the whole article. For comments spanning multiple lines or languages with embedded expressions, expect simpler colouring than in an editor.
