---
type: Guide
audience: user
title: Use OKF with an agent
description: Install the shared plugin and choose an agent workflow.
---
# Use OKF with an agent

The agent skills ship as an **`okf`** plugin for both Claude Code and Codex. This repository is a
single-plugin marketplace for each agent. Both marketplaces reference the same self-contained
package under `plugins/okf/`, whose `skills/` directory is the canonical source.

### Claude Code

Claude Code marketplace metadata lives in `.claude-plugin/marketplace.json`; the package manifest
lives in `plugins/okf/.claude-plugin/plugin.json`. Claude auto-discovers the package's shared
`skills/` directory.

Register this repository in Claude Code:

```text
/plugin marketplace add briareus-io/okf
```

This adds the marketplace. You can also supply a Git URL or local path. Install its OKF plugin:

```text
/plugin install okf@okf-marketplace
```

### Codex

Codex marketplace metadata lives in `.agents/plugins/marketplace.json`; its package manifest lives
in `plugins/okf/.codex-plugin/plugin.json`. It uses the same `plugins/okf/skills/` directory as
Claude Code.

Register this repository as a Codex marketplace:

```sh
codex plugin marketplace add briareus-io/okf
```

You can also register a Git URL or local path. Install the plugin from that marketplace:

```sh
codex plugin add okf@okf-marketplace
```

Start a new Codex thread after installation so the skills are loaded.

The skills are namespaced by the plugin in both agents:

| Skill | Claude Code | Codex |
|-------|-------------|-------|
| Start a new bundle | `/okf:init` | `$okf:init` |
| Migrate existing docs | `/okf:migrate` | `$okf:migrate` |
| [Push knowledge to another bundle](../skills/publish.md) | `/okf:publish` | `$okf:publish` |
| [Pull knowledge into a bundle or research a repository](../skills/ingest.md) | `/okf:ingest` | `$okf:ingest` |
| Answer questions (retrieval) | `/okf:retrieval` | `$okf:retrieval` |
| Manage the ontology | `/okf:ontology` | `$okf:ontology` |
| Infer an ontology | `/okf:infer-ontology` | `$okf:infer-ontology` |
| Sync docs after changes | `/okf:update` | `$okf:update` |
| Review & verify documents | `/okf:review-verify` | `$okf:review-verify` |
| Repair or upgrade a bundle | `/okf:repair` | `$okf:repair` |
| Capture local authoring feedback | `/okf:feedback` | `$okf:feedback` |
| Reorganize the tree | `/okf:reorganize` | `$okf:reorganize` |

Install a compatible [CLI](installation.md) and ensure the agent can find it on PATH.
The plugin checks the selected executable before using it. Run `okf <command> --help`
to inspect the arguments of an installed command.

Choose [retrieval](../skills/retrieval.md) for questions or [update](../skills/update.md) after
source changes. For a [transfer between bundles](../guides/transfer-between-bundles.md), the
source team can push with [publish](../skills/publish.md) and the receiving team can pull
with [ingest](../skills/ingest.md). One-time requests and bundle guidance work with ordinary
authoring commands. For specification-driven transfers, check `okf transfer --help`.
See the [workflow index](../skills/index.md) for all skills.
