# okf add

Add a new concept document, scaffolded from the ontology

```sh
okf add policies/review knowledge --type Policy --title Review --dry-run
```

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

## JSON output

`change`

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-add)

## Create the concept

Creation scaffolds a concept; `--body @file` supplies Markdown in the same write (literal text and `-` for stdin also work). `--set-yaml key=value` sets structured YAML/JSON values, with `@file` or `-` input; `--set-path path=value` sets an object property and creates missing maps. Existing `--set` remains literal/scalar. `--dry-run` previews without writes. Input failures leave no skeleton concept.

## Generation history

`--generated-by` records the supplied actor and the CLI's current timestamp. Do not invent a historical generation time or actor.

## Attested Computations

For a requested computation only, `--attested --runtime <runtime>` selects exact `Attested Computation`; declare actual parameters with repeatable `--parameter name:type:required` (omit `:required` when optional). Choose `--computation <resource>` or `--inline-computation @file`, then add reviewed executor/receipt/attester fields as needed. These describe a contract and authorize no execution.
