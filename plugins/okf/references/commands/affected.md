# okf affected

Impact query: concepts needing review given a set of changed links

```sh
okf affected knowledge --changed policies/review
```

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<bundle>` | positional | no | Bundle directory |
| `--changed <value>` | repeatable text | no | A changed link/concept-id/resource (repeatable; use - to read stdin) |
| `--changed-base <value>` | string | no | Choose the base for changed paths: bundle (bundle root), repo (Git worktree root), or filesystem (current directory for relative paths) (default: `bundle`) |
| `--transitive` | flag | no | Follow the cascade past direct dependents |
| `--depth <value>` | int | no | Cap hops with --transitive |
| `--heading-consumers` | flag | no | Include exact heading reference and saved-query section consumers |
| `--consumer-start <value>` | repeatable text | no | Evaluate concept-start saved queries at this anchor (repeatable) |
| `--fail-on <value>` | string | no | Fail (exit 1) on any affected consumer: never \| info \| warn \| error \| any (default: `never`) |

## JSON output

`affected`, [scope](../records/scope.md), [bundle-affected](../records/bundle-affected.md), [affected-heading-reference](../records/affected-heading-reference.md), [affected-saved-query](../records/affected-saved-query.md), [affected-heading-gap](../records/affected-heading-gap.md)

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-affected)


