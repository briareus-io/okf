---
type: Command
group: query
mutates: false
title: okf artifact resolve
description: >-
  Resolves an OKF path-valued resource with declaring-concept context and containment
  checks.
sources:
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
last_modified: 2026-10-04T20:39:29Z
---
# okf artifact resolve

Classifies a resource as a concept, reserved file, opaque artifact, support resource, external URL,
scope descriptor, missing path, or blocked path. Relative paths resolve from the bundle root by
default. Pass `--from` to resolve a path from the declaring concept’s directory.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<resource>` | positional | yes | Resource path, URL, or scope descriptor |
| `<bundle>` | positional | no | Bundle directory |
| `--from <value>` | string | no | Resolve a relative resource against this declaring concept id |

[Global options and command support](../reference/cli-contracts.md#options-for-artifact-resolve) · [Path bases and repository sources](../concepts/sources-and-provenance.md#path-bases-and-repository-sources)

## Output

Reports the classification (`artifact_kind`), location (`path`), and available existence, size, or diagnostic information. Missing or blocked targets return exit 1.

## Example

```sh
okf artifact resolve references/changesets/reorganize.yaml knowledge
```
