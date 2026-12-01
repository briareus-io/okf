---
type: Command
group: meta
mutates: false
title: okf catalog
description: Inspects configured and effective catalog locations, availability and bundle settings.
sources:
- resource: crates/okf-cli/src/commands/catalog.rs
  kind: git-path
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
- resource: crates/okf-core/src/bundle/catalog.rs
  kind: git-path
- resource: crates/okf-core/src/bundle/context.rs
  kind: git-path
last_modified: 2026-10-04T20:39:29Z
---
# okf catalog

Lists effective local registrations without selecting a primary bundle. IDs, configured and
overridden locations, availability and applicable tool settings are inspection context. Unknown
override IDs, conflicting registrations and malformed configuration are errors. Catalog
registration does not authorize traversal or prove publisher identity. Bare catalog inspection does not acquire
remote bundles or accept different snapshots through a location override. Explicit catalog sync
and reviewed update operations manage Git dependencies; see [remote dependencies](../guides/remote-dependencies.md).

Run `okf catalog` from a workspace with a catalog. Each row shows a bundle ID,
its effective location, and its availability. For example, if the row starts with
`okf.docs` and ends with `available`, inspect that registration's resolved root
with `okf bundle select --bundle-id okf.docs`. See [okf bundle select](./bundle-select.md).

## Arguments

_No arguments._

[Global options and command support](../reference/cli-contracts.md#options-for-catalog)
