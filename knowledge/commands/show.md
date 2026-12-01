---
type: Command
group: query
mutates: false
title: okf show
description: >-
  Shows a concept in full, as a heading outline with line numbers, or as a selected line
  range.
sources:
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
last_modified: 2026-10-04T20:39:29Z
---
# okf show

Read a single concept. The default text output shows its full content. With `--json` alone you receive metadata. Add `--body` to request the Markdown body.

## Example

Inspect the headings in the read command page, then retrieve its Arguments section by its full path,
from the document heading to the section heading.

```sh
okf show commands/read knowledge --outline
okf show commands/read knowledge --section '["okf read","Arguments"]'
```

The outline also gives one-based line numbers that include frontmatter. Pass one of these numbers or an inclusive range to `--lines`. For a batch of known concept IDs or sections see [read](read.md).

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `--section <value>` | string | no | Select a Markdown section by its full JSON heading path |
| `<concept>` | positional | yes | Concept id (leading slash optional), e.g. `tables/customers` |
| `<bundle>` | positional | no | Bundle directory |
| `--outline` | flag | no | Show only the Markdown heading outline with 1-based document line numbers |
| `--lines <value>` | string | no | Show only an inclusive 1-based document line range, `START:END` (or one line, `N`) |
| `--numbered` | flag | no | Print document line numbers (including frontmatter); excludes the display header |
| `--body` | flag | no | Print only the raw Markdown body, without frontmatter or display headers |
| `--project <value>` | repeatable text | no | Explicit metadata projection selector (repeatable). Computed fields: $id, $bundle, $version, $trust_tier, $effective_status |

[Global options and command support](../reference/cli-contracts.md#options-for-show)
