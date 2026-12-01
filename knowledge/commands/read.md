---
type: Command
group: query
mutates: false
title: okf read
description: Acquire an exact batch of qualified concept bodies, sections, or metadata.
---
# okf read

Read several known concepts or sections in one request and keep an outcome for each. To inspect one concept interactively, use [show](show.md).

## Example

Request the body of the read command page under the key `command`. To follow the [render example](render.md#example), save the entire JSON output as `result.ndjson`.

```sh
okf read knowledge --from '{request_version: 1, reads: [{key: command, id: /commands/read, body: true}]}' --json
```

Each entry in `reads` needs a distinct `key` and a concept `id`. To read from another selected bundle, include its identity in `bundle`. Choose either `body: true` or a `section` containing the full path of heading titles. Use `project` to request metadata by itself or alongside the passage.

Rows are required by default and can carry a `purpose`. Failed and unattempted rows retain their keys. Two requests for the same passage can share its text while preserving their distinct purposes and outcomes. Load the applicable read and show guidance for each participating bundle. See the [worked batch and coverage checks](../guides/compile-context.md#acquire-known-sections) and [request and result fields](../reference/query-results.md).

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<bundle>` | positional | no | Primary bundle directory |
| `--from <value>` | string | yes | Version 1 exact request document: inline YAML/JSON, @file, or stdin (-) |
| `--passage-bytes <value>` | int | no | Positive retained passage byte limit |
| `--expect <value>` | string | no | Require the evaluation to match a saved exact result stream (@file or stdin) |

[Global options and command support](../reference/cli-contracts.md#options-for-read)
