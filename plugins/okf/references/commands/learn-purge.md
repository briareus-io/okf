# okf learn purge

Remove managed feedback and disable counting

```sh
okf learn purge --json
```

_No arguments._

## JSON output

[feedback](../records/feedback.md)

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-learn-purge)

Purge removes managed drafts and counts. Copies previously exported to user-selected destinations remain there.
