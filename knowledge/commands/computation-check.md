---
type: Command
group: check
mutates: false
title: okf computation check
description: >-
  Inspects an Attested Computation contract and its artifacts without executing the
  computation.
sources:
- resource: crates/okf-cli/src/commands/artifact.rs
  kind: git-path
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
last_modified: 2026-10-04T20:39:29Z
---
# okf computation check

Inspect an `Attested Computation` concept's runtime, parameters, inline or file-based computation, executor receipt, and attester resources. The report lists contract issues, including missing or blocked resources. A completed inspection returns exit code `0` when the issue list is empty and `1` when it finds issues. The execution state is always `not-run`.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<concept>` | positional | yes | Attested Computation concept ID, e.g. computations/monthly-total |
| `<bundle>` | positional | no | Bundle directory |
| `--details` | flag | no | Accepted for compatibility. Use --json for contract details |

[Global options and command support](../reference/cli-contracts.md#options-for-computation-check)

## Example

For a bundle with an Attested Computation at `computations/monthly-total`, inspect its contract and resolved resources.

```sh
okf computation check computations/monthly-total knowledge --json
```
