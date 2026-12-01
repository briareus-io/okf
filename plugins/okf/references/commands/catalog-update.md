# okf catalog update

Plan an upstream update, or explicitly apply a saved reviewed plan

```sh
okf catalog update --plan update-plan.json
```

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `--plan <value>` | string | no | Write the proposed dependency revisions and impact report to a new plan file. The catalog lock stays unchanged. Omit to save the plan in the cache |
| `--apply <value>` | string | no | Read a reviewed plan file, recheck its inputs, and update the catalog lock to the exact revisions in the plan |
| `--allow-incomplete-impact` | flag | no | With --apply, accept the update even if some consumer impact could not be examined. Compatibility, integrity, and stale-plan checks still apply |

## JSON output

[catalog-update-plan](../records/catalog-update-plan.md), `catalog-update-applied`, `plan-file`

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-catalog-update)

Planning obtains and reports an exact candidate without accepting it. Apply rechecks plan inputs and accepts that reviewed commit without re-resolving the upstream ref. Dependency update scope and consumer impact scope are distinct. Incomplete-impact acceptance never overrides compatibility, integrity, or stale-input failures.
