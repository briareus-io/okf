---
type: Skill
trigger: restructure the bundle layout
uses:
- /commands/catalog
- /commands/list
- /commands/graph
- /commands/artifact-list
- /commands/affected
- /commands/mv
- /commands/links
- /commands/backlinks
- /commands/validate
- /commands/lint
- /commands/artifact-resolve
- /commands/docs
- /commands/diff
title: okf:reorganize skill
description: >-
  Moves concepts while rebasing body links and standard source resources, preserving
  opaque artifacts and maintaining curated navigation.
sources:
- resource: plugins/okf/skills/reorganize/references/cli.md
  kind: git-path
- resource: plugins/okf/skills/reorganize/SKILL.md
  kind: git-path
last_modified: 2026-10-04T20:39:29Z
---
# okf:reorganize skill

Plans explicit mappings, distinguishes Markdown concepts from opaque `references/` artifacts,
and treats link rebasing as an expected referring-document change.

The workflow connects [list](../commands/list.md), [graph](../commands/graph.md),
[artifact list](../commands/artifact-list.md), [mv](../commands/mv.md),
[links](../commands/links.md), [backlinks](../commands/backlinks.md),
[validate](../commands/validate.md),
[lint](../commands/lint.md), [artifact resolve](../commands/artifact-resolve.md),
[docs](../commands/docs.md), and [diff](../commands/diff.md). Route prose changes through
[update](update.md) and subsequent review through [review-verify](review-verify.md).

For moves that change section consumers, use [affected](../commands/affected.md) with
`--heading-consumers` to find affected references and saved queries. Inspect coverage gaps
and rerun affected queries with their original inputs and scope.

Check [transfer identities](../reference/transfers.md#map-fields-and-identities) before
moving a published concept or its source. A rename can change the destination ID or leave the
transfer ledger pointing at a missing concept.
