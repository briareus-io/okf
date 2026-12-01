---
type: Command
group: query
mutates: false
title: okf artifact show
description: >-
  Retrieves a bounded local or explicitly authorized remote artifact without executing
  it.
sources:
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
last_modified: 2026-10-04T20:39:29Z
---
# okf artifact show

Returns bounded UTF-8 text or binary metadata and a digest. Remote HTTP(S) retrieval requires `--fetch` and the network-enabled build feature. Retrieval never grants execution authority.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<resource>` | positional | yes | Artifact path relative to the bundle root, or to --from when provided |
| `<bundle>` | positional | no | Bundle directory |
| `--from <value>` | string | no | Resolve a relative resource against this declaring concept id |
| `--lines <value>` | string | no | Retrieve only an inclusive, one-based START:END line range |
| `--max-bytes <value>` | int | no | Maximum bytes read into output (default: `65536`) |
| `--fetch` | flag | no | Request remote retrieval; unavailable unless built with url-sources and allowed by policy |

[Global options and command support](../reference/cli-contracts.md#options-for-artifact-show) · [Path bases and repository sources](../concepts/sources-and-provenance.md#path-bases-and-repository-sources)

## Output

Returns text within the requested bounds or metadata for binary content. In JSON, check `truncated` before treating the text as complete.

## Example

```sh
okf artifact show references/changesets/reorganize.yaml knowledge
```
