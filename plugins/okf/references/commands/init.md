# okf init

Create a new empty OKF bundle

```sh
okf init knowledge --title 'Product knowledge'
```

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<bundle>` | positional | no | Bundle directory to create |
| `--title <value>` | string | no | Title for the scaffolded root `index.md` |
| `--no-index` | flag | no | Do not scaffold a root `index.md` |
| `--no-ontology` | flag | no | Do not scaffold an `ontology.yaml` |

## JSON output

`change`

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-init)


