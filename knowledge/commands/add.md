---
type: Command
group: mutate
mutates: true
title: okf add
description: >-
  Adds a new concept document, scaffolded from the ontology so required fields and
  reference keys start present.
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
# okf add

Create a concept at a new bundle-relative path. To preview a Topic with the manual's ontology, run
this from the repository root.

```sh
okf add concepts/review knowledge --type Topic --title "Review procedure" --dry-run
```

Inspect the generated frontmatter and body. Omit `--dry-run` to create the file. The ontology supplies placeholders for required fields and declared references.

Use `--set` for a literal scalar, `--set-yaml` for a list or map, and `--set-path` for a property inside a map. A nested path can create missing maps. Traversing a scalar or list produces an error. YAML values accept inline input, `@file`, or `-` for standard input, including JSON syntax.

For an Attested Computation, supply `--attested`, a runtime, and either a computation file or inline computation.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<path>` | positional | yes | Bundle-relative path of the new concept (with or without `.md`) |
| `<bundle>` | positional | no | Bundle directory |
| `--type <value>` | string | no | Concept `type` (an ontology concept-type key). Optional with `--attested` |
| `--title <value>` | string | no | Concept title |
| `--description <value>` | string | no | Concept description |
| `--body <value>` | string | no | Replace the generated Markdown body. Use `@file` or `-` for stdin |
| `--attested` | flag | no | Scaffold exact `type: Attested Computation`; requires `--runtime` |
| `--set <value>` | repeatable text | no | Set a custom scalar field at creation, `key=value` (repeatable) |
| `--set-yaml <value>` | repeatable text | no | Replace a field with YAML: `key=value`, `key=@file`, or `key=-` (repeatable) |
| `--set-path <value>` | repeatable text | no | Set an object path with a YAML value, e.g. `deadline.within=72` (repeatable) |
| `--dry-run` | flag | no | Validate and show the resulting diff without writing |
| `--ref <value>` | repeatable text | no | Set a declared reference at creation, `key=link` (repeatable) |
| `--add-source <value>` | repeatable text | no | Add a standard source, `resource=<path-or-uri>[,kind=<extension>][,id=...,...]` |
| `--add-source-json <value>` | repeatable text | no | Add a full source mapping as JSON/YAML or `@file` (repeatable) |
| `--runtime <value>` | string | no | Runtime for an exact `type: Attested Computation` |
| `--parameter <value>` | repeatable text | no | Declared parameter `name:type[:required]` (repeatable) |
| `--computation <value>` | string | no | Path to the computation file for an Attested Computation |
| `--inline-computation <value>` | string | no | Inline sanctioned computation text, literal, `@file`, or `-` for stdin |
| `--executor-resource <value>` | string | no | Executor instructions/code resource |
| `--receipt <value>` | repeatable text | no | Required executor receipt field (repeatable) |
| `--attester-resource <value>` | string | no | Deterministic attester code resource |
| `--generated-by <value>` | string | no | Actor that generated this content |
| `--require-ontology-gate` | flag | no | Require the ontology write gate even when bundle policy leaves it disabled |

[Global options and command support](../reference/cli-contracts.md#options-for-add)
