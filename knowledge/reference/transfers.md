---
type: Reference
audience: user
title: Transfer specifications
description: >-
  Select, transform and reconcile whole concepts across two independently managed
  bundles.
sources:
- resource: crates/okf-cli/src/commands/transfer.rs
  kind: git-path
- resource: crates/okf-cli/src/commands/saved_query.rs
  kind: git-path
- resource: crates/okf-core/src/transfer/mod.rs
  kind: git-path
- resource: crates/okf-core/src/transfer/mapping.rs
  kind: git-path
- resource: crates/okf-core/src/transfer/state.rs
  kind: git-path
- resource: crates/okf-core/src/transfer/changes.rs
  kind: git-path
---
# Transfer specifications

Use a version 1 YAML specification to transfer selected concepts into a destination bundle.
For a worked example with two ontologies, see [Transfer knowledge between bundles](../guides/transfer-between-bundles.md).
For a one-time request or a process written in bundle guidance, the
[publish](../skills/publish.md) and [ingest](../skills/ingest.md) skills can work without a
specification.

## Direction and aliases

The specification names the source bundles to read and the single destination to change.
The [direction is always from source to destination](../contributing/decisions/transfer-direction.md).
The transfer preserves the source concepts, links and metadata. A guarded read can create
a coordination lock file. The CLI accepts four spellings for the same five commands so
either team can describe the work from its perspective.

| CLI spelling | Typical use |
| --- | --- |
| `okf transfer` | Canonical spelling for scripts, command references and either perspective |
| `okf push`, `okf publish` | The source owner sends selected updates |
| `okf pull` | The destination owner brings in selected updates |

Every spelling uses the same specification, plan, digest checks and ledger.
Changing the verb never reverses a mapping or grants access to either bundle. The CLI works
with available bundles. Use [remote dependencies](../guides/remote-dependencies.md) to
acquire a managed source separately.

Use canonical names such as `transfer plan` in manifest guidance and context requests.
The aliases apply only to CLI invocations. [Schema](../commands/schema.md) lists aliases on
the canonical command record. JSON operation streams keep the canonical command name and
record kinds such as `transfer-plan`. The `publication` field on the terminal record retains
its [write outcome meaning](command-contracts.md#review-a-transfer-between-bundles).

## Select the source and destination

```yaml
version: 1
name: final-knowledge
sources:
  - bundle: research
    query: final-conclusions
destination:
  bundle: shared
mappings:
  - mode: copy
```

| Key | Meaning |
| --- | --- |
| `version` | Integer `1` |
| `name` | Name of this transfer |
| `sources[].bundle` | Directory relative to the specification or quoted catalog selector such as `"@demo.research"` |
| `sources[].query` | Optional unversioned saved query in that bundle. Omitting it selects all concepts. |
| `destination.bundle` | Writable destination directory or catalog selector |
| `destination.directory` | Optional prefix for destination concept IDs |
| `mappings` | Rules for transforming selected concepts |

Select one destination and at least one source. All roots must be distinct, with no bundle nested
inside another. Use a mapping for each type to transfer, or a single copy rule. Use plain YAML
without tags, anchors, aliases or duplicate keys. Unknown options are errors.

For source identity, a directory selector uses its canonical path even when a catalog also
registers that directory. An explicit catalog selector uses the registered ID. Changing
selectors between runs can therefore change identity. Keep the same catalog available
during planning and application. Use `--catalog` to select it explicitly.

Relative bundle paths and instruction files resolve from the specification directory. Relative
CLI arguments such as `--catalog`, `--output` and `--candidates` resolve from the directory where
you run the command. The CLI checks the mapping. An author or agent must separately check each
bundle’s [guidance](../commands/bundle-context.md) and audience restrictions.

## Select concepts with a saved query

Set `sources[].query` to the name of an existing entry in that source’s
`settings.saved_queries`. The CLI uses the [saved query](../guides/save-and-run-queries.md)
definition directly. Each query runs within its source bundle. An incomplete scan or
unresolved traversal blocks selection.

| Query feature | Behavior in a version 1 transfer |
| --- | --- |
| Unversioned `from: {list: {preset: ...}}` or `from: {search: {preset: ...}}` | Starts with the concepts matched by that preset. Without steps, these are the selected concepts. |
| `steps` with `links` or `backlinks` | Follows the declared relationship filters and selects distinct concepts at the end of the chain. Intermediate concepts are excluded unless they are also endpoints. |
| `select` | Affects display in ordinary queries. The transfer reads each matched concept in full, including its body. |
| `from: concept`, version 2 definitions, additional examination scope or runtime query flags | Use [query](../commands/query.md) separately and review the selection with [publish](../skills/publish.md) or [ingest](../skills/ingest.md). The specification accepts no starting ID or runtime parameters. |

See [how a team publishes defects reached through relationships](../guides/save-and-run-queries.md#publish-the-defects-reached-by-a-query).
To share the same lookup with an agent, add its name to the workflow’s
[`uses_queries`](../guides/transfer-between-bundles.md#repeat-a-process-with-guidance). To limit
what readers receive, configure the mapping and inspect the proposed content.

## Map fields and identities

`mode: copy` keeps the source type and metadata except `verified` and `generated`. It can
disclose private provenance. It accepts optional `identity` and `body` settings. For control
over the type and included fields, replace the copy rule with explicit mappings.

```yaml
mappings:
  - from: ProjectUpdate
    to: ProjectStatus
    identity: {field: project_id}
    fields:
      title: {from: title}
      project_status:
        from: reported_status
        values: {green: on-track, yellow: at-risk}
```

Use one copy rule or one explicit mapping per included source type. An explicit mapping
(`mode: map` by default) selects a source type with `from` and assigns the destination type
with `to`. Other source types are skipped. The optional `fields` table names the destination
fields. Each `from` names a required top-level source field. An optional `values` table
translates strings and must cover every selected value. Omitted fields stay out of the destination.
Do not target `type`, `verified` or `generated` in this table.

When an ontology is available, declare the custom fields that the mapping reads or writes. If all
sources have ontologies, at least one must declare each mapped source type. The destination ontology
governs the resulting concept. The transfer leaves both ontologies intact.

By default, the destination ID is the source ID under the optional directory prefix. Set
`identity.field` to use a stable string field instead. With directory `projects` and
`project_id: atlas`, the ID is `projects/atlas` and the file is `projects/atlas.md`.
Distinct inputs must resolve to distinct targets. The CLI manages each destination concept as a
whole. Use separate concepts for independently maintained commentary.

Both mapping styles copy the body by default (`body: {mode: copy}`). Inspect links in the
resulting bundle because a relative link can resolve differently there. The CLI does not
rewrite links or copy linked artifacts for you.

## Supply a candidate body

To rewrite prose for another audience, set the following on the mapping. The instructions file is
relative to the specification.

```yaml
body:
  mode: synthesize
  instructions: ./status.md
```

The CLI reports `synthesize` for items awaiting prose. A person or agent reads the instructions
and prepares a JSON object keyed by the exact `destination` IDs in the plan. Use each ID once
and keep the file within 32 MiB. Values contain Markdown bodies without frontmatter.

```json
{
  "projects/atlas": "The Atlas pilot started on schedule."
}
```

Save the object privately as `bodies.json` and pass it to [plan](../commands/transfer-plan.md)
with `--candidates bodies.json`. Include only requested candidates. Review the final content
and use the new plan’s digest. Keep the candidates file in place and unchanged until apply
finishes. Unchanged transfers reuse the accepted result.

## Interpret the actions

[Status](../commands/transfer-status.md) and [plan](../commands/transfer-plan.md) can succeed even
when a transfer is blocked. Check `blocked` and each action in `items`.

| Action | What to do |
| --- | --- |
| `create` | Check the new identity and content. |
| `update` | Review changes to a previously published concept. |
| `unchanged` | No write needed. |
| `conflict` | Inspect a collision or independent destination edit. |
| `review` | Investigate missing or no longer eligible content. Absence does not authorize deletion. |
| `synthesize` | Prepare the requested candidate body and plan again. |

The last three actions block the entire apply. A blocked plan lists actions but omits file diffs.
Check the affected sources, selection and destination before preparing another plan. A new transfer
cannot take ownership of an existing concept simply because its content matches.

The CLI compares each selected source identity and content, the specification, any synthesis
instructions and the current destination file against the accepted baseline. Changing only private
source fields can trigger an update even if the public content stays the same. Replacing a source
with another concept at the same destination triggers a conflict. Restore missing files or correct
an unintended change in selection before continuing. Version 1 has no automatic withdrawal or
conflict override.

## Retain the transfer state

Store the specification outside the bundles. Keep the plan, candidates and operational state
private. A specification named `report.yaml` uses `report.yaml.ledger.json` beside it to track
accepted source and destination baselines. Preserve that file across runs. The ledger is bound
to the transfer name and resolved destination directory. A copy of the specification alone
cannot establish ownership of existing reports.

[Apply](../commands/transfer-apply.md) requires the [reviewed plan digest](command-contracts.md#review-a-transfer-between-bundles)
and rechecks inputs. A change elsewhere in the destination bundle can invalidate its baseline.
If a write stops with `report.yaml.pending.json`, preserve it and use
[recover](../commands/transfer-recover.md) with the same specification.

## Reuse a specification from a development build

If a pre-release build produced a plan with kind `publication-plan`, finish any pending
recovery with that build first. Keep the specification and ledger together. Generate a
fresh `transfer-plan` and review its digest before applying it. Changing the kind in a saved
plan invalidates the digest. In manifest operation lists, use `transfer apply` and the other
canonical names even when you invoke the CLI through `publish`.
