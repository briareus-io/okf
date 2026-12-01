---
type: Command
group: render
mutates: true
title: okf docs
description: >-
  Export a bundle as Markdown, HTML, GraphML, or Obsidian Markdown, or regenerate its
  directory indexes.
sources:
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
last_modified: 2026-10-04T20:39:29Z
---
# okf docs

Run `okf docs knowledge` to print the selected bundle as Markdown. Choose `html`, `graphml`, or `obsidian` with `--format` to print another format. For example, save an HTML copy with:

```sh
okf docs knowledge --format html > manual.html
```

With `--json`, the `docs` payload contains the format and generated content. Choosing `--format index` writes `index.md` files inside the bundle and replaces existing navigation content.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<bundle>` | positional | no | Bundle directory |
| `--format <value>` | string | no | Output format: md\|html\|graphml\|obsidian\|index; pdf is retained but unavailable (default: `md`) |

[Global options and command support](../reference/cli-contracts.md#options-for-docs)
