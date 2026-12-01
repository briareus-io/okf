---
type: Command
group: check
mutates: false
title: okf affected
description: >-
  Impact query: given a set of changed links, computes the blast radius of concepts that
  may need review via a reverse walk, direct by default or --transitive.
sources:
- resource: crates/okf-cli/src/commands/check.rs
  kind: git-path
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
last_modified: 2026-10-04T20:39:29Z
---
# okf affected

Find concepts that directly depend on a changed concept or source. Add `--transitive` to follow dependencies through additional concepts.

Catalog-aware affected analysis walks qualified reverse edges within explicitly examined scope.
Requested and available bundle/version scope accompany results; consumers outside that scope remain
unknown. Snapshot mismatch, ordinary target resolution and fingerprint change are separate results.
A current candidate is not an accepted substitute.

The command reads piped changed resources only when `--changed -` is explicit, or
when no changed arguments were supplied and the stdin-only fallback applies.
`--changed-base` selects the bundle (default), repository worktree or filesystem
namespace for every changed input. `--depth` requires `--transitive`.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<bundle>` | positional | no | Bundle directory |
| `--changed <value>` | repeatable text | no | A changed link/concept-id/resource (repeatable; use - to read stdin) |
| `--changed-base <value>` | string | no | Choose the base for changed paths: bundle (bundle root), repo (Git worktree root), or filesystem (current directory for relative paths) (default: `bundle`) |
| `--transitive` | flag | no | Follow the cascade past direct dependents |
| `--depth <value>` | int | no | Cap hops with --transitive |
| `--heading-consumers` | flag | no | Include exact heading reference and saved-query section consumers |
| `--consumer-start <value>` | repeatable text | no | Evaluate concept-start saved queries at this anchor (repeatable) |
| `--fail-on <value>` | string | no | Fail (exit 1) on any affected consumer: never \| info \| warn \| error \| any (default: `never`) |

[Global options and command support](../reference/cli-contracts.md#options-for-affected)

## Example

```sh
okf affected knowledge --changed crates/okf-cli/src/cli.rs --changed-base repo
```
