---
type: Command
group: meta
mutates: true
title: okf catalog update
description: Plans and explicitly accepts reviewed remote dependency revisions.
---
# okf catalog update

Plans and explicitly accepts reviewed remote dependency revisions.

See the [bundle customization guide](../guides/customize-a-bundle.md) and
[remote dependency guide](../guides/remote-dependencies.md) for selection, guidance, and access boundaries.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `--plan <value>` | string | no | Write the proposed dependency revisions and impact report to a new plan file. The catalog lock stays unchanged. Omit to save the plan in the cache |
| `--apply <value>` | string | no | Read a reviewed plan file, recheck its inputs, and update the catalog lock to the exact revisions in the plan |
| `--allow-incomplete-impact` | flag | no | With --apply, accept the update even if some consumer impact could not be examined. Compatibility, integrity, and stale-plan checks still apply |

[Global options and command support](../reference/cli-contracts.md#options-for-catalog-update)

## Example

Save a plan for review. After review, use `okf catalog update --apply update-plan.json` to accept its revisions.

```sh
okf catalog update --plan update-plan.json
```
