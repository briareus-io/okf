# okf transfer plan

Preview destination changes and save a plan for review

```sh
okf transfer plan transfer.yaml --output plan.json
```

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<spec>` | positional | yes | YAML specification outside the participating bundles. Bundle paths resolve beside it |
| `--output <value>` | string | yes | New private file outside the bundles. The suffixes .ledger.json and .pending.json are reserved |
| `--candidates <value>` | string | no | JSON object mapping destination concept IDs to proposed Markdown bodies |

**Aliases** `okf push plan`, `okf pull plan`, `okf publish plan`

## JSON output

[transfer-plan](../records/transfer-plan.md)

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-transfer-plan)

Keep the plan private. Check blocked even on exit 0. For synthesize items, supply a JSON file with --candidates and save a new plan. Review the final diff before [applying](transfer-apply.md).
