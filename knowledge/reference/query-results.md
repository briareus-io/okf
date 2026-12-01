---
type: Reference
audience: user
title: Exact reads and saved query results
description: Request fields, retained evidence, and evaluation-bound baseline comparison.
---
# Exact reads and saved query results

## Exact request version 1

Supply `request_version: 1` and a nonempty `reads` list to [okf read](../commands/read.md). Each row has a unique nonempty `key`, a concept `id`, and optionally a registered `bundle` in the selected scope. Omit `bundle` to use the primary selection. Use a separate `section` field for the full heading-title path.

Request at least one of `body: true`, `section`, or a nonempty `project` list. A projection can accompany either text selection. Body and section are mutually exclusive. Optional `purpose` carries the caller’s reason. The boolean `required` defaults to true.

## Read the acquired result

Keep the complete CLI stream, including its start, authoritative query-result record, and completion trailer. The embedded artifact identifies itself as `okf-query-result`, with `artifact_version: 1` and `query_contract: 2`. Its `query` identifies the request and `evaluated_at` records the evaluation time.

| Field | How to use it |
| --- | --- |
| `request_outcomes` | For exact reads, match each input key in request order to its outcome, including unattempted reads. Status is `acquired`, `failed`, or `unknown`. Follow its passage, projection, and diagnostic IDs when present. |
| `passages`, `projections`, `inclusions` | Read the retained text or metadata and preserve the reasons it was selected. Several inclusions can share one payload. |
| `requirements`, `diagnostics` | Identify the obligation and origin affected by missing or uncertain evidence. An optional gap can coexist with passed requirements. |
| `sources`, `derivations`, `explanation` | Inspect observed dependencies and available evidence for how the result was reached. |
| `outcome` | Inspect execution, examination, acquisition, satisfaction, and explanation independently. Satisfaction can be passed, failed, unknown, or not-applicable. |
| `baseline`, `baseline_comparison` | Retain the observations for a later comparison. Inspect component statuses when an expected result was supplied. |

A completed stream may carry a failed mandatory requirement. A missing section is an established failure. An unavailable source can leave the row unknown. Both outcomes can travel alongside usable passages. [okf render](../commands/render.md) reads captured evidence from the stream and preserves the original outcome.

## Compare a baseline

The embedded `okf-query-baseline` has `artifact_version: 1`, `query_contract: 2`, and `binding_scope: evaluation`. It retains query identity, evaluation time, observed scope, dependencies, membership, passage evidence, coverage, and a semantic digest. Changing an exact request’s key, order, or purpose can change its identity even when its text is identical.

Pass the previous complete result stream to `--expect` on a fresh evaluation. Inspect the
comparison components to distinguish changes in the request, definition, inputs, source
selection, dependencies, membership, or passage content. For an exact read, `--expect`
makes a match mandatory. A versioned named query reports the comparison by default.
Set `source.baseline: match` to require an expected baseline and a match.

A known change yields `changed`. If coverage or evidence is insufficient to establish
agreement, the comparison yields `unknown`. With sufficient evidence of agreement it yields
`matched`. The [acquisition guide](../guides/compile-context.md) demonstrates replay with a fixed time.

Rust consumers can validate standalone artifact bytes with `okf_core::query::evidence::decode_result` and `decode_baseline`. The CLI accepts the framed stream for comparison and rendering.
