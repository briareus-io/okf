---
type: Command
group: meta
mutates: false
title: okf learn status
description: Inspect the private state location, consent, draft count, and data size.
sources:
- resource: crates/okf-cli/src/learn.rs
  kind: git-path
---
# okf learn status

Show the active feedback directory, whether counting is enabled, how many drafts it contains, and how many bytes the managed files occupy. See the [feedback guide](../guides/capture-local-feedback.md#optionally-count-recurring-cli-outcomes).

## Arguments

_No arguments._

[Global options and command support](../reference/cli-contracts.md#options-for-learn-status)
