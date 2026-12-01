---
type: Command
group: check
mutates: false
title: okf validate
description: >-
  Conformance validation: the spec's three hard rules only (parseable frontmatter,
  non-empty type, reserved-filename structure).
sources:
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
last_modified: 2026-10-04T20:39:29Z
---
# okf validate

Conformance validation: the spec's three hard rules only (parseable frontmatter, non-empty type,
reserved-filename structure). Stays permissive about everything else. Exit 1 if nonconformant.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<bundle>` | positional | no | Path to the bundle directory. Omit to use the selected bundle |
| `--profile <value>` | string | no | Core preserves OKF v0.2 file boundaries; bundle excludes the support namespace. Choices: `core`, `bundle` (default: `core`) |

[Global options and command support](../reference/cli-contracts.md#options-for-validate)

## Example

```sh
okf validate knowledge --profile bundle
```
