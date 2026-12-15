---
type: Command
group: query
mutates: false
title: okf transfer plan
description: Save a reviewable transfer plan without writing destination concepts.
sources:
- resource: crates/okf-cli/src/commands/transfer.rs
  kind: git-path
- resource: crates/okf-core/src/transfer/mod.rs
  kind: git-path
- resource: crates/okf-core/src/transfer/mapping.rs
  kind: git-path
- resource: crates/okf-core/src/transfer/changes.rs
  kind: git-path
---
# okf transfer plan

Preview the destination content for the [project reporting example](../guides/transfer-between-bundles.md).
Choose a new output file outside all participating bundles. The suffixes `.ledger.json` and
`.pending.json` are reserved. Keep the file and command output private because they can contain
source identities, paths and diffs.

```sh
okf transfer plan report.yaml --output plan.json
```

Inspect `blocked` and each [action](../reference/transfers.md#interpret-the-actions). A successful
preview may still need work. The example above copies the body. Use the next command only for
a mapping that requests [candidate bodies](../reference/transfers.md#supply-a-candidate-body).
Review those bodies before supplying them to a new preview.

```sh
okf transfer plan report.yaml --candidates bodies.json --output reviewed.json
```

Check the resulting content, including references and source metadata. Retain the `digest` of the
accepted, unblocked plan for [apply](transfer-apply.md). The output file holds a single
[transfer-plan object](../reference/cli-contracts.md#transfer-plan). With `--json`,
stdout also carries operation records.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<spec>` | positional | yes | YAML specification outside the participating bundles. Bundle paths resolve beside it |
| `--output <value>` | string | yes | New private file outside the bundles. The suffixes .ledger.json and .pending.json are reserved |
| `--candidates <value>` | string | no | JSON object mapping destination concept IDs to proposed Markdown bodies |

**Aliases** `okf push plan`, `okf pull plan`, `okf publish plan`

[Global options and command support](../reference/cli-contracts.md#options-for-transfer-plan)
