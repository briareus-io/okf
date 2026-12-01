# okf lint

Advisory checks (broken links, missing fields, orphans, ontology violations)

```sh
okf lint knowledge
```

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<bundle>` | positional | no | Bundle directory |
| `--baseline <value>` | string | no | Compare findings with a saved lint baseline |
| `--write-baseline <value>` | string | no | Atomically save all findings from a complete lint run |
| `--baseline-ref <value>` | string | no | Compare with the workspace catalog, lock and bundles at this exact local Git revision |
| `--fix` | flag | no | Reorder frontmatter in the selected bundle when the frontmatter-order rule is enabled |
| `--fail-on <value>` | string | no | Severity threshold that makes the run fail (exit 1): never\|info\|warn\|error\|any (default: `error`) |

## JSON output

`finding`, [scope](../records/scope.md), `fix`, [lint-baseline](../records/lint-baseline.md), [lint-comparison](../records/lint-comparison.md), [lint-comparison-summary](../records/lint-comparison-summary.md), [heading-reference-examination](../records/heading-reference-examination.md), [heading-reference-unchecked](../records/heading-reference-unchecked.md)

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-lint)

## Source health

For sources with a fingerprint kind, `source-unrecorded` warns when no baseline exists. `source-missing` errors when file, line-range, or markdown-heading sources cannot be fingerprinted, even without a baseline. These source-health rules skip URL fetching and Git fingerprint checks. Configure `source_unrecorded: off` (or `info`, `warn`, `error`; default `warn`) under `settings.lint` in `okf-bundle.yaml`. Legacy TOML bundle settings remain compatibility input. Disabling this rule leaves `source-missing` and `stale` checks active.

## Rule severities

Most lint rules accept `off`, `info`, `warn`, or `error`. Defaults: `broken_link` and `source_missing` are `error`; `missing_title`, `spec_v02` (finding rule `okf-v02`), `ontology_violation`, `source_unrecorded`, `invalid_reference`, and `index_coverage` are `warn`; `missing_description` and `orphan` are `info`. Omitted settings keep these defaults. `off` suppresses the selected lint rule only; validation and stale checks remain independent.

## Optional checks and limits

`index_exclude` controls index coverage exclusions and `finding_budget` limits ontology findings (positive, default 1,000 per concept). `heading_reference` defaults to `off`. In manifest v2, set it to `warn` or `error` to check heading references. The size rules `body_max_lines`, `frontmatter_max_lines`, and `max_line_length` default to `off` and each requires its corresponding positive `_limit` when enabled. CI can select a partial YAML `settings.lint` mapping with `OKF_SETTINGS_OVERRIDES`. Ontology lint reports incompatible top-level `status` declarations once per type, even in empty bundles.

## CI baselines

Use `--fail-on warn` to fail on warnings as well as errors. With `--baseline` or `--baseline-ref`, that threshold applies to introduced or worsened findings. `--write-baseline` captures all enabled severities.
