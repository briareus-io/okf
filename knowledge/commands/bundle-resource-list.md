---
type: Command
group: query
mutates: false
title: okf bundle resource list
description: Lists support resources explicitly without exposing them as knowledge concepts.
---
# okf bundle resource list

Lists support resources explicitly without exposing them as knowledge concepts.

See the [bundle customization guide](../guides/customize-a-bundle.md) and
[remote dependency guide](../guides/remote-dependencies.md) for selection, guidance, and access boundaries.

Run `okf bundle resource list knowledge` to print each resource's bundle-relative
path and size in bytes. Copy the path from the first column into
[okf bundle resource show](./bundle-resource-show.md). For example, to read
the first three lines of the documentation workflow, run the following command.

```sh
okf bundle resource show .okf-bundle/workflows/check-documentation.md knowledge --lines 1:3
```

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<bundle>` | positional | no | Bundle directory |

[Global options and command support](../reference/cli-contracts.md#options-for-bundle-resource-list)
