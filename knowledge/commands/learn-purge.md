---
type: Command
group: meta
mutates: false
title: okf learn purge
description: Delete managed counts and drafts and disable collection.
sources:
- resource: crates/okf-cli/src/learn.rs
  kind: git-path
---
# okf learn purge

Delete all managed drafts and counts in the active feedback directory and disable counting. Copies you exported stay at their destinations. See the [feedback guide](../guides/capture-local-feedback.md#optionally-count-recurring-cli-outcomes).

## Arguments

_No arguments._

[Global options and command support](../reference/cli-contracts.md#options-for-learn-purge)
