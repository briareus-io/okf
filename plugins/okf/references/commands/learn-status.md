# okf learn status

Inspect the managed location, consent, draft count, and data size

```sh
okf learn status --json
```

_No arguments._

## JSON output

[feedback](../records/feedback.md)

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-learn-status)

The directory is per OS user. Status works before the first draft or opt-in.
