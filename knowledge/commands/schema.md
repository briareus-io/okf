---
type: Command
group: meta
mutates: false
title: okf schema
description: >-
  Prints machine-readable CLI metadata as NDJSON: commands, mutation conditions, typed
  arguments, resolution, and output shapes.
sources:
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
last_modified: 2026-10-04T20:39:29Z
---
# okf schema

Prints machine-readable CLI metadata as NDJSON: every command with its group, mutation capability
and conditions, typed arguments, possible values, bundle-resolution metadata, and output shape.
Argument definitions come from the CLI parser. The schema adds command metadata and record
contracts. The first record advertises supported format versions and context compiler capabilities.

## Arguments

_No arguments._

[Global options and command support](../reference/cli-contracts.md#options-for-schema)
