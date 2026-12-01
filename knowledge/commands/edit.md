---
type: Command
group: mutate
mutates: true
title: okf edit
description: >-
  Edits a concept’s frontmatter or body and invalidates prior verification on a
  meaningful change.
sources:
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
- resource: crates/okf-cli/src/structured.rs
  kind: git-path
- resource: crates/okf-core/src/mutate/structured.rs
  kind: git-path
last_modified: 2026-10-05T10:16:06Z
---
# okf edit

Preview a title change and inspect the diff before publishing it.

```sh
okf edit commands/read knowledge --set 'title=Exact reads' --dry-run
```

Omit `--dry-run` to apply the edit. A meaningful edit clears prior verification and updates an existing generation timestamp. Review the revised concept against its sources before recording a new [verification](verify.md).

Choose the edit by the part of the concept you want to change.

| Target | Options |
| --- | --- |
| Frontmatter field | `--set` assigns a scalar, `--unset` removes a field, and `--add` and `--remove` change list membership. Adding the same item twice keeps one copy. |
| Structured data | `--set-yaml` replaces a complete value. Use `--set-path` or `--unset-path` for a nested property. A dotted key passed to `--set` is literal. |
| Guarded or ordered edits | `--patch` takes an RFC 6902 JSON Patch array in YAML or JSON, including list edits, moves, copies and tests. A failed patch leaves the file untouched. |
| Markdown body | Replace, append or clear the body, or edit a single section identified by its GitHub heading slug. Body and section text accept `@file` or `-` for standard input. |

Unrelated values survive the edit. YAML presentation follows the bundle settings. For presentation-only changes or Markdown wrapping, use [format](format.md).

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<concept>` | positional | yes | Concept id to edit |
| `<bundle>` | positional | no | Bundle directory |
| `--set <value>` | repeatable text | no | Set/update a scalar field, `key=value` (repeatable) |
| `--set-yaml <value>` | repeatable text | no | Replace a field with YAML: `key=value`, `key=@file`, or `key=-` (repeatable) |
| `--set-path <value>` | repeatable text | no | Set an object path with a YAML value, e.g. `deadline.within=72` (repeatable) |
| `--dry-run` | flag | no | Validate and show the resulting diff without writing |
| `--unset <value>` | repeatable text | no | Remove a field entirely, `key` (repeatable) |
| `--unset-path <value>` | repeatable text | no | Delete an object path (repeatable); absent keys are a no-op |
| `--patch <value>` | string | no | Apply an RFC 6902 JSON Patch to frontmatter, supplied as YAML, `@file`, or `-` |
| `--add <value>` | repeatable text | no | Append an item to a list field, `key=value` (repeatable, idempotent) |
| `--remove <value>` | repeatable text | no | Remove matching item(s) from a list field, `key=value` (repeatable) |
| `--add-source <value>` | repeatable text | no | Add a standard source, `resource=<path-or-uri>[,kind=<extension>][,id=...,...]` |
| `--add-source-json <value>` | repeatable text | no | Add a full source mapping as JSON/YAML or `@file` (repeatable) |
| `--remove-source <value>` | repeatable text | no | Remove sources matching `<path-or-uri>` or `resource=<path-or-uri>[,kind=<kind>]` (repeatable) |
| `--set-body <value>` | string | no | Replace the whole body. Use `@file` to read a file or `-` for stdin |
| `--append-body <value>` | string | no | Append a block to the body. Use `@file` or `-` (stdin) |
| `--replace <OLD> <NEW>` | repeatable text | no | Replace body text, `<old> <new>` (repeatable; defaults to exactly one match) |
| `--all` | flag | no | Replace every occurrence matched by `--replace` |
| `--clear-body` | flag | no | Empty the body |
| `--set-section <HEADING> <TEXT>` | repeatable text | no | Replace a section's content, `<heading> <text>` (repeatable). Text accepts `@file`/`-` |
| `--append-section <HEADING> <TEXT>` | repeatable text | no | Append to a section, `<heading> <text>` (repeatable). Text accepts `@file`/`-` |
| `--remove-section <value>` | repeatable text | no | Remove a section (heading + content), `<heading>` (repeatable) |
| `--rename-section <OLD> <NEW>` | repeatable text | no | Rename a section heading, `<old> <new>` (repeatable) |
| `--require-ontology-gate` | flag | no | Require the ontology write gate even when bundle policy leaves it disabled |

[Global options and command support](../reference/cli-contracts.md#options-for-edit)
