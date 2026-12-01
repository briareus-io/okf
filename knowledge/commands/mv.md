---
type: Command
group: mutate
mutates: true
title: okf mv
description: >-
  Moves a concept and rewrites its affected links and references within the selected
  bundle.
sources:
- resource: crates/okf-cli/src/commands/mutate.rs
  kind: git-path
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
last_modified: 2026-10-04T20:39:29Z
---
# okf mv

Moves or renames a concept and rewrites body links, ontology references, and standard internal `sources[].resource` paths. It also rebases the moved concept's relative standard paths. Repository-relative `git-path` and `git-commit` source resources remain unchanged.

Moves rewrite declared nested-reference occurrences and curated navigation within the selected
bundle. Publication is journaled per file. Cross-bundle move orchestration remains unsupported.
Use [backlinks](backlinks.md) to inspect incoming references and [affected](affected.md) to check consumers in the relevant bundle scope. Coordinate changes in those bundles separately; a
single-bundle move cannot establish that every external consumer was repaired.

For a preview before moving a concept, follow the [worked changeset](../guides/reorganize-a-bundle.md). It shows the affected files and how to inspect the rewritten links.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<old>` | positional | yes | Existing concept id |
| `<new>` | positional | yes | New concept id |
| `<bundle>` | positional | no | Bundle directory |
| `--require-ontology-gate` | flag | no | Require the ontology write gate even when bundle policy leaves it disabled |

[Global options and command support](../reference/cli-contracts.md#options-for-mv)
