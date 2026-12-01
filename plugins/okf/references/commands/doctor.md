# okf doctor

Diagnose compatibility and safely repair an existing bundle for OKF v0.2

```sh
okf doctor knowledge
```

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `--default-bundle-id <value>` | string | no | During --migrate-config, map the legacy default bundle path to this catalog registration ID |
| `--migrate-config <value>` | string | no | Plan legacy TOML migration from this exact configuration file |
| `--migration-plan <value>` | string | no | Save a migration plan to this path |
| `--migration-apply <value>` | string | no | Explicitly apply a saved configuration migration plan |
| `<bundle>` | positional | no | Bundle directory |
| `--target <value>` | string | no | Target OKF version. Choices: `0.2` (default: `0.2`) |
| `--fix-safe` | flag | no | Enable the allow-listed safe repair set |
| `--normalize-relative-links` | flag | no | Explicitly normalize bare body links to their current document-relative targets; preview unless --yes |
| `--dry-run` | flag | no | Show requested repairs without writing (the default without --yes) |
| `--yes` | flag | no | Confirm applying --fix-safe or --normalize-relative-links changes non-interactively |

## JSON output

`doctor-finding`, `doctor-summary`, [doctor-normalization](../records/doctor-normalization.md), [migration-plan](../records/migration-plan.md), [migration-applied](../records/migration-applied.md)

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-doctor)

Inspect migration findings without changing files by default. --selection is incompatible with --migrate-config and --migration-apply because configuration migration has its own targets and guards. Catalog-aware source checks require explicit `--scope-bundle` or `--catalog-scope` for other registered bundles.

`--normalize-relative-links` explicitly chooses current document-relative semantics for bare body links and previews exact mappings and diffs; add `--yes` to publish, while `--dry-run` always previews. It does not infer original author intent and is separate from `--fix-safe`. Only checked existing local targets are normalized; missing, blocked, and unrecognized or ambiguous destination syntax remain for review. Destination-only rewrites preserve frontmatter, source entries, labels, titles, and query/fragment suffixes. Normalization is published before any requested safe repairs, in a separate transaction; the two are not one atomic operation. Review completion evidence if later checks or repairs fail.

[Path bases and repository sources](../bundle-context.md#path-bases-and-repository-sources)
