---
type: Command
group: query
mutates: false
title: okf bundle context
description: >-
  Inspects effective settings, global guidance, scoped rules, and selected workflow
  instructions.
---
# okf bundle context

Inspects effective settings, global guidance, scoped rules, and selected workflow instructions.

See the [bundle customization guide](../guides/customize-a-bundle.md) and
[remote dependency guide](../guides/remote-dependencies.md) for selection, guidance, and access boundaries.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<bundle>` | positional | no | Path to the bundle directory. Omit to use the selected bundle |
| `--operation <value>` | repeatable text | no | Load the guidance applicable to this CLI operation, e.g. query. Repeat for a task that uses several operations |
| `--rule <value>` | repeatable text | no | Expand a guidance rule for inspection, including optional reference material (repeatable) |
| `--workflow <value>` | repeatable text | no | Load the named manifest workflow’s instructions, resources, and declared outputs for inspection |
| `--all` | flag | no | Show every declared rule and workflow for inspection, including those outside a particular task |
| `--format <value>` | string | no | Render concise guidance, workflow resources, outputs, and saved queries. Conflicts with --json, --settings-detail, and --check-token. Choices: `agent` |
| `--settings-detail <value>` | string | no | Settings projection; full preserves the complete JSON contract, compact shows relevant values (default: `full`) |
| `--stats` | flag | no | Show delivered instruction bytes per section and totals (not estimated tokens) |
| `--guidance-budget <value>` | int | no | Advisory byte budget for delivered mandatory instructions; never truncates instructions |
| `--token` | flag | no | Issue a stateless context token after complete applicable instruction delivery |
| `--check-token <value>` | string | no | Check a token without executing an operation; optional --operation checks coverage too |
| `--inputs <value>` | string | no | JSON input object or @file; values remain typed data |
| `--query <value>` | string | no | JSON query object or @file; resolve without executing the query |

[Global options and command support](../reference/cli-contracts.md#options-for-bundle-context)

## Output

Returns applicable instructions, workflow resources, and settings. In agent format a completed delivery ends with `Context: complete`.

## Examples

Read the instructions that apply when running a query. The last line confirms complete delivery.

```sh
okf bundle context knowledge --operation query --format agent
```

To inspect the effective settings as compact JSON, run the following command.

```sh
okf bundle context knowledge --settings-detail compact --json
```
