---
type: Command
group: check
mutates: true
title: okf doctor
description: >-
  Diagnoses conformance and compatibility changes before upgrading an existing bundle,
  with conservative safe repairs.
sources:
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
last_modified: 2026-10-04T20:39:29Z
---
# okf doctor

Inventories an existing bundle with a tolerant raw-byte walker, reports hard conformance blockers
and behavior changes, and can apply only allow-listed safe repairs when explicitly confirmed.

## Inspect and repair a bundle

Run `okf doctor knowledge` to inspect the bundle. Each finding lists its severity,
ID, repair disposition, affected path, and explanation. For example, a
`behavior-change` finding marked `review` about a relative link means you should
check which concept that link will resolve to after migration.

Preview the eligible automatic repairs with `okf doctor knowledge --fix-safe --dry-run`.
After reviewing that preview, apply the repairs with `okf doctor knowledge --fix-safe --yes`.
Run the inspection again to see which findings still need attention.

## Configuration migration

Configuration migration is explicit and separate from `--fix-safe`. Use
`okf doctor --migrate-config <okf.toml> --migration-plan <plan.yaml>` to inspect moves,
path rebases, conflicts, and retained legacy values. Supply `--default-bundle-id <id>`
when the old path-only default needs a registration identity. Apply the reviewed plan
with `okf doctor --migration-apply <plan.yaml>`; stale input digests prevent applying
an obsolete plan. See the [0.6 migration guide](../reference/migrations/0.6.0.md).

## Arguments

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

[Global options and command support](../reference/cli-contracts.md#options-for-doctor) · [Path bases and repository sources](../concepts/sources-and-provenance.md#path-bases-and-repository-sources)
