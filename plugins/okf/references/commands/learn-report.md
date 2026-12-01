# okf learn report

Rank locally counted outcomes by affected invocations

```sh
okf learn report --json
```

_No arguments._

## JSON output

[feedback](../records/feedback.md)

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-learn-report)

Each row counts affected invocations within a command family and CLI version. Contention can cause a missed sample.
