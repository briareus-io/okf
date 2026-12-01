---
type: Command
group: query
mutates: false
title: okf changeset digest
description: Reads a guarded baseline token for a selected bundle without an operation document.
sources:
- resource: crates/okf-core/src/mutate/changeset.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
- resource: crates/okf-cli/src/commands/changeset.rs
  kind: git-path
---
# okf changeset digest

Use this command when you need to capture the current bundle state before preparing a changeset. If you already have the operation document, [changeset plan](changeset-plan.md) returns a digest with its preview.

```sh
okf changeset digest knowledge
```

Copy the printed token and pass it with `--expect` to the subsequent plan or apply. OKF checks the bundle inputs again and reports a conflict if they changed. A digest may create a lock file, so the bundle needs the corresponding filesystem permissions.

If you supplied `--scope-bundle` or `--catalog-scope`, use the same scope on the later command. Changes in an examined bundle, its catalog, or its configuration can invalidate the token. Use a plan to validate proposed edits and their types. For the exact inputs and consistency limits, see the [scoped write-gate contract](../reference/command-contracts.md#apply-a-local-ontology-write-policy).

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<bundle>` | positional | no | Bundle directory |

[Global options and command support](../reference/cli-contracts.md#options-for-changeset-digest)
