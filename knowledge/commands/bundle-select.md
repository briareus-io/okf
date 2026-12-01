---
type: Command
group: query
mutates: false
title: okf bundle select
description: Resolve recovery-safe current bundle selection and issue a freshness token.
---
# okf bundle select

Resolve current bundle selection without reading bundle contents or loading guidance.
See [selection and scope](../concepts/selection-and-scope.md#retain-a-selection-across-commands)
and [write recovery](../reference/troubleshooting.md#recover-an-interrupted-write).

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<bundle>` | positional | no | Bundle directory |

[Global options and command support](../reference/cli-contracts.md#options-for-bundle-select)

## Output

Returns the resolved selection and a token that can bind a later command to it.
