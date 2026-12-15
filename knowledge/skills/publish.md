---
type: Skill
trigger: publish selected knowledge into another bundle
uses:
- /commands/bundle-context
- /commands/changeset-plan
- /commands/changeset-apply
- /commands/transfer-validate
- /commands/transfer-status
- /commands/transfer-plan
- /commands/transfer-apply
- /commands/transfer-recover
title: okf:publish skill
description: Adapt selected concepts to another bundle’s audience and ontology.
sources:
- resource: plugins/okf/skills/publish/SKILL.md
  kind: git-path
- resource: plugins/okf/references/transfer/workflow.md
  kind: git-path
- resource: plugins/okf/references/transfer/formal.md
  kind: git-path
---
# okf:publish skill

Ask the agent to [push selected knowledge](../guides/transfer-between-bundles.md) from your
bundle when a second audience needs its own copy or summary. Specify the source, destination,
what qualifies and what the receiving audience can see. The transfer leaves your concepts
intact. If the receiving team initiates the transfer, use [ingest](ingest.md) to pull.

If you already know the receiving bundle, ask the agent to inspect its guidance, ontology and
examples alongside your source bundle. It can draft a workflow or a specification using
[compatible saved queries](../reference/transfers.md#select-concepts-with-a-saved-query).
You can request the draft and preview separately from delivery.

For a one-time request or a scenario in [bundle guidance](../guides/customize-a-bundle.md), the
skill can use ordinary authoring commands. The agent checks destination conventions, existing
content, references and disclosure before writing. Neither mode needs a ledger.

For repeatable whole-concept updates, use a [transfer specification](../reference/transfers.md)
and review the [plan](../commands/transfer-plan.md). The agent can supply a rewritten body if
the mapping calls for one. The CLI tracks accepted inputs and reports destination conflicts.

See [migrate](migrate.md) for converting existing documents, [update](update.md) for maintaining
source-backed knowledge and [retrieval](retrieval.md) for reading across bundles.
