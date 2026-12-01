---
type: Command
group: render
mutates: false
title: okf render
description: Render a complete acquired query result using its captured passages and evidence.
---
# okf render

Turn a saved [exact read](read.md) or version 2 [query](query.md) into Markdown or agent-facing text. Rendering reads the captured passages from the result file, so the source bundles can be offline.

## Example

Use the complete stream saved as `result.ndjson` in the [read example](read.md#example).

```sh
okf render --from @result.ndjson --format md
```

For a version 2 named query, you can also request `--format md` or `--format agent` during evaluation. See the [worked query and exact-read renderings](../guides/compile-context.md#render-the-handoff-for-a-person-or-an-agent).

Keep the stream’s start, result, and completion records. A completed stream may record failed or unknown requirements. Keep those outcomes and the original evaluation time when sharing the rendering. Load any current guidance the recipient needs separately. See [Give an agent the context it needs for a task](../guides/compile-context.md) and [saved result fields](../reference/query-results.md).

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `--from <value>` | string | yes | Complete stream from a v2 query or exact read, from @file or stdin (-) |
| `--format <value>` | string | no | Render for an agent or as Markdown. Choices: `agent`, `md` (default: `agent`) |

[Global options and command support](../reference/cli-contracts.md#options-for-render)
