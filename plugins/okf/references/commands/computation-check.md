# okf computation check

Check and display a computation contract; never executes code

```sh
okf computation check computations/monthly-total knowledge --json
```

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<concept>` | positional | yes | Attested Computation concept ID, e.g. computations/monthly-total |
| `<bundle>` | positional | no | Bundle directory |
| `--details` | flag | no | Accepted for compatibility. Use --json for contract details |

## JSON output

`computation-contract`

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-computation-check)

Inspect-only: `execution: not-run` is not a passing runtime attestation. Document verification and inspection of executable resources never establish a run verdict.
