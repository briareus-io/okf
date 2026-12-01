# okf learn draft

Create a private editable Markdown draft from synthetic guidance

```sh
okf learn draft feature-request
```

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<kind>` | positional | yes | Choose the draft template: defect, feature-request, guidance-gap, or workflow-lesson |
| `--pattern <value>` | string | no | Optional built-in outcome from the local report. Choices: `threshold-reached`, `invalid-bundle`, `broken-link`, `declaration-finding`, `scoped-referrers`, `baseline-conflict`, `write-gate-rejected`, `policy-refusal` |

## JSON output

[feedback](../records/feedback.md)

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-learn-draft)

Choose a feedback kind even when collection is off. Use invented data and exclude actual identifiers and usage counts.
