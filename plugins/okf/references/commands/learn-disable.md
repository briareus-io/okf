# okf learn disable

Stop counting and retain local feedback

```sh
okf learn disable --json
```

_No arguments._

## JSON output

[feedback](../records/feedback.md)

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-learn-disable)

Disabling collection preserves existing aggregates and drafts.
