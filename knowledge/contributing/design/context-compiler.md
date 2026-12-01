---
type: Reference
audience: contributor
title: Context compiler design
description: How a read session binds acquisition, requirement evaluation, and reusable evidence.
---
# Context compiler design

An exact read starts with the passages a caller already knows it needs. A version 2 named query starts with a concept or preset and uses a bundle’s ontology to discover material and test requirements. Both use the same acquisition and evidence machinery. This lets a caller request keyed passages from a standalone or manifest v1 bundle while versioned definitions opt into manifest v2.

## Source consistency

One read session owns the selected revisions, explicit examination scope, and evaluation time. A historical selection resolves its workspace at the selected revision. A live read records observations and checks them at completion so a change during evaluation can be attributed to the evidence it affects. Failure to open the primary selection can prevent evaluation altogether. Failure in a secondary bundle can leave an independent branch usable. Preserving that distinction lets a recipient see which conclusion a busy or unavailable source affects.

## Identity and obligations

Several tasks can reach the same passage for different reasons. The result can store those bytes once while retaining each inclusion’s origin, purpose, and relationship occurrence. For example, two links to one procedure provide two occurrences but only one distinct procedure. A requirement evaluated per task uses the membership evidence for that task. A confirmed path from a different task cannot settle it.

Reading an available document and finding no matching heading can establish that a required section is missing. An unreadable source leaves that obligation unknown. The distinction survives aggregation, alongside separate measures of examination and acquisition. This lets an application explain a failed requirement and still deliver independently acquired passages.

## Reuse across a session boundary

The result owns the captured content and the evidence needed to interpret it. Rendering can therefore run after the checkout disappears. A new evaluation can compare its observations with the retained baseline, including inputs and search membership that could change the answer even if a familiar passage still has identical bytes. Current task guidance is delivered separately because it can change after acquisition.

For public syntax see [versioned saved queries](../../reference/versioned-queries.md) and [exact reads and saved results](../../reference/query-results.md). The [acquisition guide](../../guides/compile-context.md) runs both paths. See the [fixture and handoff checks](../../.okf-bundle/examples/context-compiler/README.md) when changing delivery. Rust callers can start with the executable example in the `okf_core::query::engine` module documentation.
