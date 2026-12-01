---
type: Command
group: meta
mutates: false
title: okf learn draft
description: Create a synthetic Markdown draft with collection on or off.
sources:
- resource: crates/okf-cli/src/learn.rs
  kind: git-path
---
# okf learn draft

Create a private Markdown template with counting enabled or disabled. The command prints its path and text. Open the file to describe your experience using fictional details. See the [feedback guide](../guides/capture-local-feedback.md#create-a-draft).

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<kind>` | positional | yes | Choose the draft template: defect, feature-request, guidance-gap, or workflow-lesson |
| `--pattern <value>` | string | no | Optional built-in outcome from the local report. Choices: `threshold-reached`, `invalid-bundle`, `broken-link`, `declaration-finding`, `scoped-referrers`, `baseline-conflict`, `write-gate-rejected`, `policy-refusal` |

[Global options and command support](../reference/cli-contracts.md#options-for-learn-draft)

## Example

```sh
okf learn draft feature-request
```
