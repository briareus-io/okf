# okf edit

Edit a concept losslessly and invalidate its prior verification

```sh
okf edit policies/review knowledge --set 'title=Review' --dry-run
```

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

## JSON output

`change`

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-edit)

## Edit frontmatter

`--set` keeps literal scalar keys; a dotted key is not traversal. `--set-yaml` replaces a complete named value. `--set-path` parses YAML and creates intermediate maps for object-only paths; `--unset-path` removes an object property. `--patch` accepts an RFC 6902 array with concrete JSON Pointer paths, including list edits and `test` guards.

## Input forms

Inputs accept inline YAML/JSON, `@file`, or `-`; only one stdin consumer is permitted. Duplicate/non-string keys, tags, anchors, aliases, merge keys, nonfinite numbers and multiple documents fail. `--dry-run` previews without writes.

## Provenance

Use `--add-source-json @file` for source mappings. Do not fabricate verification. Meaningful edits remove active `verified` events and update existing `generated.at`; preserve needed historical evidence separately.

## Edit Markdown

Body files contain Markdown only, without frontmatter. Section flags take heading and text as separate values. `--replace OLD NEW` replaces exactly one literal body match; `--all` replaces every match and still fails if none exist. `--rename-section OLD NEW` changes a uniquely matched heading without replacing its content. Malformed YAML must be repaired before this command can load it.
