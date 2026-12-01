# okf artifact resolve

Resolve any OKF path-valued resource with document context

```sh
okf artifact resolve references/schema.json knowledge
```

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<resource>` | positional | yes | Resource path, URL, or scope descriptor |
| `<bundle>` | positional | no | Bundle directory |
| `--from <value>` | string | no | Resolve a relative resource against this declaring concept id |

## JSON output

`artifact-resolution`

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-artifact-resolve)

## Resolution result

Use the same `--from` when reading the resolved resource with `artifact show`.

| JSON field | Meaning |
| --- | --- |
| `artifact_kind` | Classification: concept, artifact, reserved, support, external, scope, missing, or blocked. |
| `path` | Resolved location, when available. |
| `exists`, `size` | Availability and size, when known. |
| `message` | Explanation of the resolution outcome. |

Missing or blocked targets return exit 1. A scope descriptor records provenance.

[Path bases and repository sources](../bundle-context.md#path-bases-and-repository-sources)
