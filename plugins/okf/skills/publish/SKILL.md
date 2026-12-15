---
name: publish
description: Push or publish selected knowledge from an OKF bundle to another bundle. Use for ad-hoc sharing, guidance-driven reporting and reusable transfer specifications. Use ingest to pull into the receiving bundle.
---

# Publish knowledge from an OKF bundle

Read and follow the [shared OKF protocol](../../references/bundle-context.md) before CLI-dependent
work. See [bundle context](../../references/commands/bundle-context.md), [preview changes](../../references/commands/changeset-plan.md)
and the [command index](references/cli.md).

Start with the source's export rules, identify the intended audience and confirm what the receiving
bundle accepts. Use the [shared transfer workflow](../../references/transfer/workflow.md) for every
push. Leave the source intact. Removal or retirement is a separate operation.

- For an ad-hoc push, take the selection from the request and use ordinary destination edits.
- For a guidance-driven push, select the relevant source workflow and check destination guidance.
  See [project reporting](../../references/transfer/guidance.md).
- For a named specification, follow the [formal procedure](../../references/transfer/formal.md).
  Use the same source-to-destination mapping as a pull.

Only formal transfers need a specification and ledger. Check any `references/` content separately
for disclosure. Markdown there is ordinary knowledge and other files are artifacts. Route requests
to pull knowledge into the current bundle through [ingest](../ingest/SKILL.md). Use
[migrate](../migrate/SKILL.md) for conversion of legacy material.
