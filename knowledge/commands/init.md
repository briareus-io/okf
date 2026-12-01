---
type: Command
group: mutate
mutates: true
title: okf init
description: 'Creates a new empty OKF bundle: base structure plus a starter ontology.yaml.'
sources:
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
last_modified: 2026-10-04T20:39:29Z
---
# okf init

Creates a new empty OKF bundle: base structure plus a starter ontology.yaml. Does not invent
concepts.

To start a bundle in a new directory, run the following from its parent directory.

```sh
okf init product-knowledge --title 'Product knowledge'
```

The command prints the bundle location and the paths it wrote. Open
`product-knowledge/index.md` to edit the titled landing page. The starter
ontology is in `product-knowledge/ontology.yaml`. To create the first concept,
use [okf add](./add.md).

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<bundle>` | positional | no | Bundle directory to create |
| `--title <value>` | string | no | Title for the scaffolded root `index.md` |
| `--no-index` | flag | no | Do not scaffold a root `index.md` |
| `--no-ontology` | flag | no | Do not scaffold an `ontology.yaml` |

[Global options and command support](../reference/cli-contracts.md#options-for-init)
