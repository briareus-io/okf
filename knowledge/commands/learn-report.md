---
type: Command
group: meta
mutates: false
title: okf learn report
description: Rank affected invocations within each command and CLI version.
sources:
- resource: crates/okf-cli/src/learn.rs
  kind: git-path
---
# okf learn report

List recognized patterns in descending order of affected invocations. Each row gives the command family, CLI version, number of invocations affected by that pattern, and total qualifying invocations for that family and version. An empty report means the store has no recorded patterns. See the [feedback guide](../guides/capture-local-feedback.md#optionally-count-recurring-cli-outcomes).

## Arguments

_No arguments._

[Global options and command support](../reference/cli-contracts.md#options-for-learn-report)
