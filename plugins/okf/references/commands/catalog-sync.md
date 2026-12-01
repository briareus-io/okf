# okf catalog sync

Materialize exact accepted revisions; --check performs offline verification only

```sh
okf catalog sync --check
```

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `--check` | flag | no | Check offline whether the accepted revisions are available locally, without fetching or rebuilding them |
| `--rebuild` | flag | no | Quarantine damaged cache entries and rematerialize the selected dependencies at their accepted revisions |

## JSON output

`catalog-sync`

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-catalog-sync)

Materialize exact accepted revisions only; a missing lock does not authorize resolving a moving branch. --check is offline and cannot prove upstream reachability. Sync does not refresh fingerprints or execute upstream procedures.
