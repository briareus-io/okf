---
type: Guide
audience: user
uses:
- /commands/bundle-context
- /commands/lint
- /commands/list
title: Customize a bundle
description: >-
  Keep portable settings, task guidance, workflows, and supporting resources with a
  bundle.
---
# Customize a bundle

A requirements team wants every author to preserve source URLs and wants a standard procedure
for importing a specification. When someone requests an import, the agent should ask which document
to use and return both the requirements and any unresolved questions. The manifest makes those
expectations available to every author.

Open the [vendor requirements example](../.okf-bundle/examples/customize-a-bundle/README.md) and run
the commands from the directory containing `bundle`.

## Select instructions for a task

Read the import instructions and expected deliverables before selecting a review level.

```sh
okf bundle context bundle --workflow import-specification --format agent
```

The workflow lists `Imported requirement records` and `A list of unresolved questions` under
`Outputs`. It also reports the missing `source`. For the input schema, request the structured
workflow record. Its `inputs.review_level.values` lists `standard` and `detailed`.

```sh
okf bundle context bundle --workflow import-specification --json
```

Supply a fictional document identifier and choose the detailed review.

```sh
okf bundle context bundle --workflow import-specification --inputs '{"source":"supplied-vendor-specification","review_level":"detailed"}' --json
```

The workflow record reports `inputs_complete: true` and the effective values. Omit
`review_level` to use `standard`. Omit the required `source` and the workflow record lists
the missing input. Selecting the workflow loads instructions for an author. The author still
needs to inspect the document, perform the requested import, and verify the result.

The author controls this behavior in two places. The
[manifest](../.okf-bundle/examples/customize-a-bundle/bundle/okf-bundle.yaml) names the required
input, default review level, expected outputs, and instructions file. The
[workflow instructions](../.okf-bundle/examples/customize-a-bundle/bundle/.okf-bundle/references/import-specification.md)
tell the agent how to handle source URLs. Changing the view that displays notes does not change
those instructions.

The example also has rules for specific commands. To see what applies while examining relationships, request both operations together.

```sh
okf bundle context bundle --operation links --operation backlinks --json
```

Look for the global instruction and the matching `relationship-evidence` rule. The rule's
applicability comes from its `operations` list. Plain `bundle context` shows the inventory,
and `--all` returns bodies for inspection.

### Reuse an instruction file

A rule and a workflow can point to the same bundle-relative `instructions_file`. When both are
delivered, the first prints the file and the second identifies the earlier rule or workflow.
For example, if global guidance and the import workflow share a file, the workflow shows
`Same instructions as [rule $global]` along with its own inputs and outputs. A summary alone
does not deliver the file. In JSON, resolve `content: shared` through `instructions_ref.kind`
and `instructions_ref.id` within the same bundle. The referring record supplies its own role.

## Display the inventory and check its quality

Apply the preset and view together.

```sh
okf list bundle --preset documented-notes --view overview --json
```

Expect one `projection` record for `/notes/overview` with the selected ID, title and
description. The manifest’s `extended_output: true` enables this view for JSON. To inspect
the filters that the preset contributes before running a query, request its context.

```sh
okf bundle context bundle --operation list --query '{"preset":"documented-notes"}' --json
```

The `effective-query` record contains the `Note` type filter. A preset can also select the
starting concepts for a [saved query](save-and-run-queries.md).

Check the manifest’s lint policy separately. The example should pass; a warning reaches the
failure threshold specified here.

```sh
okf lint bundle --fail-on warn --json
```

## Check context freshness before using it

If a later read or edit depends on exactly these instructions, request a token covering the
planned operations.

```sh
okf bundle context bundle --operation show --operation edit --operation validate --token --stats --json
```

Check the process exit and the terminal `operation-complete` record. Save the **value of the
`token` field** from the `context-token` record as `context-token.json` in the working
directory. Save its decoded string contents, including the JSON braces, without the outer
string quotes. Check the token for a planned edit.

```sh
okf bundle context bundle --check-token @context-token.json --operation edit --json
```

A current token covers this edit. Supply the same token on a covered read.

```sh
okf show notes/overview bundle --context @context-token.json --json
```

The read returns the note metadata. A stale token or uncovered operation fails before execution.
Reload context after changing settings, ontology, instructions, workflow resources, or scope.
Editing ordinary concept content alone leaves context current. Multi-bundle calls take one
`--context` token per examined bundle. Tokens check freshness at command entry; writes still
use their ordinary validation, baseline and authorization checks.

## Keep guidance and supporting materials usable

Use short mandatory rules for requirements that apply to every matching operation. Give an
optional explanatory rule `tier: reference` and a useful `description` so authors can request
its body with `--rule ID`. Named workflows hold procedures. `--stats` reports delivered bytes
per section; `--guidance-budget N` compares mandatory instruction bytes with an advisory budget.
An optional `provenance` mapping on instructions, rules or workflows records publisher
metadata in `origin.provenance`.

Choose one of `instructions` and `instructions_file` for each body. File and resource paths
are relative to the bundle root. Keep templates, scripts and operational reports under
`.okf-bundle/` when they need explicit inspection. Use an ordinary concept for a report
readers should find through knowledge search. Reading a workflow definition leaves its
scripts inert. The author decides which actions the task authorizes.

For a preset applied to a relationship, see [Follow a relationship across two hops](find-and-read-knowledge.md#follow-a-relationship-across-two-hops).

When a workflow depends on a recurring lookup, declare its saved-query names in
`uses_queries`. See the [feature review example](save-and-run-queries.md#give-a-workflow-its-saved-queries).
