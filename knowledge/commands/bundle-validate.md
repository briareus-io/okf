---
type: Command
group: check
mutates: false
title: okf bundle validate
description: Validates manifest structure, supported versions, guidance, and workflow declarations.
---
# okf bundle validate

Validates manifest structure, supported versions, guidance, and workflow declarations.

See the [bundle customization guide](../guides/customize-a-bundle.md) and
[remote dependency guide](../guides/remote-dependencies.md) for selection, guidance, and access boundaries.

Run `okf bundle validate knowledge` after changing the bundle manifest. The
documentation bundle prints `manifest: valid` when its manifest passes. To
check the bundle's concept documents, run
`okf validate knowledge --profile bundle`. See [okf validate](./validate.md).

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<bundle>` | positional | no | Bundle directory |

[Global options and command support](../reference/cli-contracts.md#options-for-bundle-validate)
