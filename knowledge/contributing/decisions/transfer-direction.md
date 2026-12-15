---
type: DesignDecision
decision_status: accepted
audience: contributor
explains:
- /concepts/bundles-and-concepts
- /concepts/selection-and-scope
title: Preserve sources and declare transfer direction once
description: Push, pull and publish share one transfer contract regardless of who initiates it.
sources:
- resource: crates/okf-core/src/transfer/mod.rs
  kind: git-path
- resource: crates/okf-core/src/transfer/mapping.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
- resource: crates/okf-cli/tests/transfer.rs
  kind: git-path
---
# Preserve sources and declare transfer direction once

## Context

A team can push final updates to a portfolio, or a portfolio manager can pull the same
updates from the team. Both operators need the same selection, transformation and ownership
checks. The word “transfer” could also suggest moving a document out of its original bundle.

## Choice

**A transfer creates or updates a derived representation of knowledge in a destination bundle.
The source bundle remains unchanged. Removing or retiring source knowledge is a separate
operation.**

The specification alone determines the direction, from each entry in `sources` to
`destination`. The canonical CLI family is `transfer`. Its visible aliases `push`, `pull`
and `publish` express the operator’s perspective. None reverses the mapping, switches
the current bundle, fetches remote content or grants additional permissions.

## Alternatives

Separate push and pull implementations could drift on query selection or conflict handling.
Reversing a mapping on pull would also require reconstructing omitted fields and private text.
A mapping need not have an inverse.

## Consequences

Use the canonical command names in manifest guidance, schema records and operation streams.
Shell callers can mix aliases across planning, application, inspection and recovery. Identical
inputs have the same plan digest regardless of spelling. A specification and its adjacent
ledger belong together. Copying the specification to another operator without the ledger
does not grant ownership of previously written reports.

The transfer reads source documents and writes concepts only in the destination. As with
other guarded reads, source access may create a coordination lock file. Keep the specification,
plans and ledger outside the participating bundles. Losing source eligibility requests review
and leaves the destination report in place.

Producer requests enter through [publish](../../skills/publish.md). Consumer requests enter
through [ingest](../../skills/ingest.md). Both support one-time instructions and reusable
guidance without a specification. The same source-preservation rule applies to those paths.

## Reconsider when

Revisit the command boundary if a workflow requires independent write authority on both
sides, destructive migration or bidirectional reconciliation. Each would need its own
conflict and recovery rules.

## Related guidance

- [Transfer between bundles](../../guides/transfer-between-bundles.md)
- [Transfer specifications](../../reference/transfers.md)
