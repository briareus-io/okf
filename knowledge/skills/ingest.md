---
type: Skill
trigger: pull knowledge from another OKF bundle or research external sources
uses:
- /commands/catalog
- /commands/bundle-context
- /commands/transfer-validate
- /commands/transfer-status
- /commands/transfer-plan
- /commands/transfer-apply
- /commands/transfer-recover
- /commands/source-scan
- /commands/add
- /commands/edit
- /commands/links
- /commands/computation-check
- /commands/validate
- /commands/lint
- /commands/docs
- /commands/artifact-resolve
- /commands/artifact-show
title: okf:ingest skill
description: >-
  Pull selected knowledge from another bundle or research a repository to author grounded
  OKF v0.2 concepts.
sources:
- resource: plugins/okf/references/transfer/workflow.md
  kind: git-path
- resource: plugins/okf/references/transfer/formal.md
  kind: git-path
- resource: plugins/okf/skills/ingest/references/cli.md
  kind: git-path
- resource: plugins/okf/skills/ingest/SKILL.md
  kind: git-path
- resource: plugins/okf/skills/ontology/references/structured-authoring.md
  kind: git-path
last_modified: 2026-10-05T10:16:06Z
---
# okf:ingest skill

## Pull from another bundle

Start with the receiving bundle. Ask the agent to [pull selected concepts](../guides/transfer-between-bundles.md#pull-updates-as-the-receiving-team)
and adapt them to your ontology. It checks the source’s disclosure rules and keeps the
original concepts intact. A one-time pull or a workflow in your receiving bundle’s guidance
can use ordinary destination edits.

For whole reports managed by a [transfer specification](../reference/transfers.md), use
the same specification and ledger as the source team. The `pull` alias keeps the source
and destination in their declared order. Use [publish](publish.md) to push from a source bundle.

## Research a repository

Uses `source-scan`, standard source fields and footnotes, optional bounded artifacts, and exact
Attested Computation contracts without treating arbitrary code as a sanctioned computation.

The workflow connects [source-scan](../commands/source-scan.md), [add](../commands/add.md),
[edit](../commands/edit.md), [links](../commands/links.md),
[computation check](../commands/computation-check.md),
[validate](../commands/validate.md), [lint](../commands/lint.md), [docs](../commands/docs.md),
[artifact resolve](../commands/artifact-resolve.md), and
[artifact show](../commands/artifact-show.md). Use [migrate](migrate.md) for pre-written
documents and [init](init.md) for an empty bundle.
