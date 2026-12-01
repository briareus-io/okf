---
type: Command
group: query
mutates: false
title: okf bundle resource show
description: Reads bounded support material without executing it.
---
# okf bundle resource show

Reads bounded support material without executing it.

See the [bundle customization guide](../guides/customize-a-bundle.md) and
[remote dependency guide](../guides/remote-dependencies.md) for selection, guidance, and access boundaries.

Find the resource path in the first column of
[okf bundle resource list](./bundle-resource-list.md). Pass that path first and
the same bundle directory second. The command prints the resource text.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<resource>` | positional | yes | Bundle-relative path to okf-bundle.yaml or a file under .okf-bundle/ |
| `<bundle>` | positional | no | Path to the bundle directory. Omit to use the selected bundle |
| `--max-bytes <value>` | int | no | Read at most this many bytes from the start of the file, before selecting lines. Larger resources are marked truncated (default: `65536`) |
| `--lines <value>` | string | no | Show an inclusive, one-based line range from the text read, e.g. 3:7 |

[Global options and command support](../reference/cli-contracts.md#options-for-bundle-resource-show)

## Example

```sh
okf bundle resource show .okf-bundle/workflows/check-documentation.md knowledge
```
