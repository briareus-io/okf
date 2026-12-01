# okf changeset apply

Validate then publish coordinated changes with a recoverable rollback journal

```sh
okf changeset apply knowledge --from @changes.yaml --dry-run
```

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<bundle>` | positional | no | Bundle directory |
| `--from <value>` | string | yes | Version 1 change document: inline YAML/JSON, @file, or stdin (-) |
| `--expect <value>` | string | no | Require the current baseline to match this digest when previewing or applying |
| `--dry-run` | flag | no | Validate and preview without publishing authored files (also the behavior of changeset plan) |
| `--require-ontology-gate` | flag | no | Require the ontology write gate even when bundle policy leaves it disabled |

## JSON output

[changeset-file](../records/changeset-file.md), [changeset-dangling-override](../records/changeset-dangling-override.md), [changeset-summary](../records/changeset-summary.md)

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-changeset-apply)

Pass the reviewed [change document](../changeset-input.md) and scope with `--expect` set to the plan digest. Use `--dry-run` to preview the per-file changes. Applying publishes the validated changes. After interrupted publication, use [changeset recover](changeset-recover.md).
