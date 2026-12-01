# okf read

Acquire a keyed batch of explicitly requested concept passages and metadata

```sh
okf read knowledge --from '{request_version: 1, reads: [{key: review, id: /policies/review, body: true}]}' --json
```

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<bundle>` | positional | no | Primary bundle directory |
| `--from <value>` | string | yes | Version 1 exact request document: inline YAML/JSON, @file, or stdin (-) |
| `--passage-bytes <value>` | int | no | Positive retained passage byte limit |
| `--expect <value>` | string | no | Require the evaluation to match a saved exact result stream (@file or stdin) |

## JSON output

[snapshot-context](../records/snapshot-context.md), [guidance-scope](../records/guidance-scope.md), [guidance](../records/guidance.md), [query-result](../records/query-result.md)

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-read)

Each request has a unique key and selects a body, a full heading-title path, metadata fields, or text plus metadata. Repeated selectors share passage bytes and retain their distinct outcomes. Named bundles must be in scope. Load guidance for both read and show. Preserve the result and trailer when a required row fails.
