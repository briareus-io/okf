# okf bundle resource show

Read a bounded support file without executing it

```sh
okf bundle resource show .okf-bundle/workflows/check-documentation.md knowledge
```

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<resource>` | positional | yes | Bundle-relative path to okf-bundle.yaml or a file under .okf-bundle/ |
| `<bundle>` | positional | no | Path to the bundle directory. Omit to use the selected bundle |
| `--max-bytes <value>` | int | no | Read at most this many bytes from the start of the file, before selecting lines. Larger resources are marked truncated (default: `65536`) |
| `--lines <value>` | string | no | Show an inclusive, one-based line range from the text read, e.g. 3:7 |

## JSON output

[bundle-resource](../records/bundle-resource.md)

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-bundle-resource-show)

Support files are excluded from ordinary knowledge discovery. Explicit inspection is bounded, preserves containment, and never executes scripts or treats support Markdown as concepts.
