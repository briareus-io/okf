# okf stale

Drift detection: recorded vs. recomputed source fingerprints (+ `stale_after`)

```sh
okf stale knowledge
```

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<bundle>` | positional | no | Bundle directory |
| `--fail-on <value>` | string | no | Existing discovery failure threshold; state policy is separate. Choices: `never`, `info`, `warn`, `error`, `any` (default: `never`) |
| `--only <value>` | repeatable text | no | Display only these source-health states (comma-separated or repeatable). Choices: `drifted`, `unrecorded`, `missing`, `unavailable`, `unsupported`, `expired` |
| `--summary` | flag | no | Emit a count of examined, displayed, and omitted findings |
| `--fail-on-state <value>` | repeatable text | no | Exit 1 when an examined finding matches a listed state, including findings hidden by --only. Choices: `drifted`, `unrecorded`, `missing`, `unavailable`, `unsupported`, `expired` |

## JSON output

[drift](../records/drift.md), [diagnostic-summary](../records/diagnostic-summary.md)

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-stale)

Sources with fingerprint kinds but no recorded fingerprint are reported as `unrecorded`; unreadable sources are reported even without a baseline. Standard sources without a fingerprint kind are provenance only. Use `--fail-on any` for a failing exit status when findings exist. `validate` checks conformance, not source health.
