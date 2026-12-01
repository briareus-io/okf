---
type: Command
group: query
mutates: false
title: okf artifact list
description: >-
  Inventories concepts, reserved files, and opaque artifacts under a bundle directory
  such as references/.
sources:
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
last_modified: 2026-10-04T20:39:29Z
---
# okf artifact list

Lists bundle files with their artifact classification and size, optionally computing a SHA-256 digest. The `references/` directory is supported as an optional OKF convention, not required.

Use `--directory .` to inventory bundle content recursively. Add `--exclude-concepts` to retain opaque artifacts and reserved files such as `index.md` and `log.md`. Use [okf bundle resource list](bundle-resource-list.md) for the root `.okf-bundle/` support directory.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<bundle>` | positional | no | Bundle root directory; use --directory to select a directory within the bundle |
| `--directory <value>` | string | no | Bundle-relative directory to inventory (default: `references`) |
| `--exclude-concepts` | flag | no | Exclude concepts, retaining opaque artifacts and reserved files |
| `--digest` | flag | no | Compute SHA-256 digests (reads each file) |

[Global options and command support](../reference/cli-contracts.md#options-for-artifact-list)
