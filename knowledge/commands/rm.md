---
type: Command
group: mutate
mutates: true
title: okf rm
description: Removes a concept, refusing if backlinks would dangle unless --force is given.
sources:
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
last_modified: 2026-10-04T20:39:29Z
---
# okf rm

Remove a concept after checking which records link to it. For example, inspect incoming links to the
manual's read command.

```sh
okf backlinks commands/read knowledge
```

If a deletion is refused, update the listed referrers first. To redirect links and retire the old concept together, follow the [worked changeset](../guides/reorganize-a-bundle.md). Use `--force` only when you intend to leave the incoming links dangling.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<concept>` | positional | yes | Concept id to remove |
| `<bundle>` | positional | no | Bundle directory |
| `--force` | flag | no | Remove even if backlinks would dangle |
| `--require-ontology-gate` | flag | no | Require the ontology write gate even when bundle policy leaves it disabled |

[Global options and command support](../reference/cli-contracts.md#options-for-rm)
