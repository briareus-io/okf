---
type: Command
group: meta
mutates: true
title: okf catalog sync
description: Materializes exact accepted Git revisions or checks local lock correspondence offline.
---
# okf catalog sync

Materializes exact accepted Git revisions or checks local lock correspondence offline.

See the [bundle customization guide](../guides/customize-a-bundle.md) and
[remote dependency guide](../guides/remote-dependencies.md) for selection, guidance, and access boundaries.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `--check` | flag | no | Check offline whether the accepted revisions are available locally, without fetching or rebuilding them |
| `--rebuild` | flag | no | Quarantine damaged cache entries and rematerialize the selected dependencies at their accepted revisions |

[Global options and command support](../reference/cli-contracts.md#options-for-catalog-sync)

## Example

```sh
okf catalog sync --check
```
