---
type: Command
group: meta
mutates: false
title: okf learn disable
description: Stop counting and retain managed feedback.
sources:
- resource: crates/okf-cli/src/learn.rs
  kind: git-path
---
# okf learn disable

Stop counting recognized CLI outcomes. Existing counts and drafts stay in the current feedback store. See the [feedback guide](../guides/capture-local-feedback.md#optionally-count-recurring-cli-outcomes).

## Arguments

_No arguments._

[Global options and command support](../reference/cli-contracts.md#options-for-learn-disable)
