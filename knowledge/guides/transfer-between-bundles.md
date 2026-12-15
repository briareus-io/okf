---
type: Guide
audience: user
uses:
- /commands/bundle-context
- /commands/ontology-show
- /commands/query
- /commands/transfer-validate
- /commands/transfer-plan
- /commands/transfer-apply
- /commands/transfer-status
- /commands/show
- /commands/edit
explains:
- /concepts/bundles-and-concepts
- /concepts/ontology-and-relationships
title: Transfer knowledge between bundles
description: >-
  Push or pull approved updates using an agent, bundle guidance or a reusable transfer
  specification.
---
# Transfer knowledge between bundles

You manage projects in a personal OKF bundle. When you open the portfolio team’s bundle, you
see one report per project under `projects/`. You want your updates to look like the reports
already there, without copying drafts or private notes.

**Transfers preserve the source.** The manager can push updates or the portfolio team can
pull them. In both cases the source concepts stay in the personal bundle and the team gets
separate reports in the portfolio bundle. The same rules determine which details appear in
the reports. The person running the transfer needs access to read the source and permission
to write the destination.

## Start with the receiving bundle

Open an existing report in the team’s bundle. For example, `projects/borealis` has
type `ProjectStatus`, a status of `on-track` and a short paragraph about the latest milestone.
You can point the [publish skill](../skills/publish.md) at that example without knowing the
team’s field names.

> Look at the Borealis report in the portfolio bundle and the updates in my personal bundle.
> I want to publish reports like that for the projects I manage. Use only final updates linked
> to those projects. Green means on track and yellow means at risk. Share the title, status
> and confirmed milestone. Keep my notes private. Show me what Atlas would look like first.

The agent checks both bundles’ guidance, compares their ontologies, reads the sample and looks for
an existing Atlas report. Here is the mapping it can propose.

| Personal bundle | Portfolio bundle |
| --- | --- |
| Final `ProjectUpdate` for `project_id: atlas` | `ProjectStatus` at `projects/atlas` |
| `title: Atlas` | `title: Atlas` |
| `reported_status: green` | `project_status: on-track` |
| Confirmed milestone in the body | “The pilot started on schedule.” |
| `internal_note`, approval flag and draft updates | Omitted |

For a one-time transfer, review the proposed change and ask the agent to apply it. No
specification or ledger is needed. To repeat the process, decide **who edits the report**.

| If… | Ask the agent… | What it creates |
| --- | --- | --- |
| A director also writes on the page | “Save this as a workflow in my personal bundle. Preserve the director’s assessment and flag competing updates.” | [Guidance](#repeat-a-process-with-guidance) for targeted edits |
| You control the entire page | “Build a deterministic transfer for new reports. Find or create a query for those updates and show me the plan before writing.” | A [specification](#track-whole-reports-with-a-ledger) and a private review plan |

The agent can infer the report format from the sample. You decide who owns the report and which
details can be shared. If the agent finds an existing Atlas report it does not manage, the
deterministic plan flags a conflict. It cannot silently adopt the report.

## Pull updates as the receiving team

Suppose you maintain the portfolio bundle. With access to the manager’s source, you can ask
the [ingest skill](../skills/ingest.md) to start the same transfer from your side.

> Pull the final updates for managed projects into our portfolio. Use the manager’s
> final-updates query. Follow our Borealis report format, exclude private notes and show
> me what would change. Reuse report.yaml if it already defines this transfer.

For a one-time pull, the agent can compare both bundles and propose a scoped edit. For repeated
pulls you can save the receiving rules in portfolio guidance. The query stays in the source bundle.
If the team cannot read the manager’s private bundle, the manager can push approved reports instead.
A query filter grants no access and cannot hide other files from someone with read access to the
source directory.

## Inspect the bundles

If you already have both bundles, the agent can inspect them directly. To try the example
from scratch, save the files below in a fresh directory. In an existing bundle the agent
should merge new entries into the manifest and keep the other settings.
The source manifest defines one [saved query](save-and-run-queries.md). The optional
`workflows` section shows how an agent can make that query discoverable in guidance.
The specification can use the same saved query independently.
See [how the query follows project links](#reuse-the-same-query-for-both-paths).

**File: `personal/okf-bundle.yaml`**

```yaml
manifest_version: 1
settings:
  query_presets:
    managed-projects:
      operations: [list]
      query: {type: Project, tag: managed}
  saved_queries:
    final-updates:
      from: {list: {preset: managed-projects}}
      steps:
        - links:
            related_type: [ProjectUpdate]
            related_filter: ['approval="final"']
      select: [title]
workflows:
  portfolio-update:
    description: Publish my project updates to the portfolio bundle.
    uses_queries: [final-updates]
    instructions: |
      Run final-updates. Match project_id to the report path under projects/.
      Flag multiple updates for a project. Share the title and confirmed milestones.
      Map green to on-track and yellow to at-risk in project_status.
      Keep internal notes private. Preserve the director’s assessment in existing reports.
```

**File: `personal/ontology.yaml`**

```yaml
okf_ontology: '0.1'
concepts:
  Project: {}
  ProjectUpdate:
    fields:
      project_id: {type: string}
      approval: {type: string}
      reported_status: {type: string}
      internal_note: {type: string}
```

**File: `personal/projects/atlas.md`**

```markdown
---
type: Project
tags: [managed]
---
[Atlas update](/updates/atlas.md)
```

**File: `personal/projects/orion.md`**

```markdown
---
type: Project
tags: [managed]
---
[Orion update](/updates/orion.md)
```

**File: `personal/updates/atlas.md`**

```markdown
---
type: ProjectUpdate
title: Atlas
project_id: atlas
approval: final
reported_status: green
internal_note: Discuss staffing with the team.
---
The pilot started on schedule.
```

**File: `personal/updates/orion.md`**

```markdown
---
type: ProjectUpdate
title: Orion
project_id: orion
approval: draft
reported_status: yellow
---
The team is revising its timeline.
```

**File: `portfolio/ontology.yaml`**

```yaml
okf_ontology: '0.1'
concepts:
  ProjectStatus:
    fields:
      project_status: {type: enum, values: [on-track, at-risk], required: true}
```

**File: `portfolio/projects/borealis.md`**

```markdown
---
type: ProjectStatus
title: Borealis
project_status: on-track
---
The team finished the field trial.
```

Check the destination guidance and compare the relevant types. For real bundles, also inspect
representative reports for conventions missing from the ontology.

```sh
okf bundle context portfolio --format agent
```

```sh
okf show projects/borealis portfolio
```

```sh
okf ontology show ProjectStatus portfolio
```

```sh
okf ontology show ProjectUpdate personal
```

The destination requires `project_status` with values `on-track` or `at-risk`. The source has
`reported_status`, a project ID and a private note. The manager supplies the meaning of the
colors. The agent can use those decisions to write the workflow or the field mapping.

## Reuse the same query for both paths

The agent can reuse a saved query or add one to `settings.saved_queries` as shown above.
Run it to check the selection before choosing how to publish.

```sh
okf query final-updates --bundle personal --json
```

The query starts at both managed projects. The `links` step follows their Markdown links
and keeps only final updates. The projection shows the title of `/updates/atlas`. Orion’s
draft and the two starting projects stay out of the result. For links pointing the other
way, see the [backlinks example](save-and-run-queries.md#publish-the-defects-reached-by-a-query).

**Selection and disclosure are separate decisions.** The query’s `select: [title]` controls
the displayed fields. The transfer reads the whole matching update. Review the fields
included by the mapping and check the body separately.

## Repeat a process with guidance

For shared reports, the agent adds the `workflows.portfolio-update` entry shown above.
Next time, say “Run my portfolio update. Show me the changes before applying them.”
Inspect the instructions with this command.

```sh
okf bundle context personal --workflow portfolio-update --operation query --format agent
```

Look for the workflow instructions and `[saved query final-updates]`. The
[`uses_queries` declaration](save-and-run-queries.md#give-a-workflow-its-saved-queries)
makes the definition visible. The agent runs the query separately.

The agent can now propose a targeted edit that preserves other authors’ sections. It can
repeat those instructions on later requests without a specification or ledger. For a pull,
keep the receiving team’s instructions in its own workflow and name the source bundle and
query there. A workflow’s `uses_queries` can name only queries in its own bundle. Stop here if
the report has shared authorship. To try the CLI below, leave `projects/atlas` uncreated.

## Track whole reports with a ledger

For reports you own in full, the agent writes `report.yaml` beside the two bundles. The
specification selects whole concepts using the same unversioned query syntax as `okf query`, including local relationship steps.
Start with a list or search preset. See [query compatibility](../reference/transfers.md#select-concepts-with-a-saved-query)
for the supported subset. Two selected updates with the same project ID would collide.

Keep the specification, plan and ledger outside both bundles. They can reveal private information.
The [transfer specification](../reference/transfers.md) uses the project ID for the
destination path. Only the named fields and new type go into the destination frontmatter.
The body is copied in full, so check it for sensitive text and links. If the source prose
contains private observations, use a [candidate body](../reference/transfers.md#supply-a-candidate-body)
to provide a summary for this audience.

**File: `report.yaml`**

```yaml
version: 1
name: project-reporting
sources:
  - bundle: personal
    query: final-updates
destination:
  bundle: portfolio
  directory: projects
mappings:
  - from: ProjectUpdate
    to: ProjectStatus
    identity: {field: project_id}
    fields:
      title: {from: title}
      project_status:
        from: reported_status
        values: {green: on-track, yellow: at-risk}
```

Check the mapping and save a review plan.

```sh
okf transfer validate report.yaml
```

```sh
okf transfer plan report.yaml --output plan.json
```

## Preview the same transfer from either side

The project manager can use `okf push` or its synonym `okf publish` to preview the outgoing
reports. The portfolio team can run `okf pull` to preview incoming reports. Try both
commands with the existing `report.yaml` in the same scratch directory.

```sh
okf push plan report.yaml --output outgoing.json
```

```sh
okf pull plan report.yaml --output incoming.json --json
```

These are CLI aliases for `okf transfer`. The specification always reads `personal` and
writes to `portfolio`. The aliases never swap those roles or fetch a remote repository.
With unchanged inputs, all three plan files have the same digest. The pull’s JSON stream
uses the command name `transfer plan` and the record kind `transfer-plan`.

Use **one** plan and retain the same ledger across runs. If the receiving team runs the
transfer, it needs the existing ledger alongside the specification to update reports
already managed by this transfer. Keep both files in an authorized working directory.

Review `plan.json`. Look for one `create` action for `projects/atlas`, with `project_status`
set to `on-track` and the pilot announcement. Check that the proposed destination content
omits the internal note and Orion draft. Stop if `blocked` is true. Copy the accepted plan’s
[`digest`](../reference/command-contracts.md#review-a-transfer-between-bundles).

## Apply and check the result

Replace `REVIEWED_DIGEST` with that value. Applying the plan writes the portfolio report and
records the baseline in `report.yaml.ledger.json`.

```sh
okf transfer apply plan.json --expect REVIEWED_DIGEST
```

```sh
okf show projects/atlas portfolio
```

```sh
okf transfer status report.yaml
```

Compare the report with the [proposed mapping](#start-with-the-receiving-bundle). The original
`personal/updates/atlas.md` still contains the private note. The portfolio report omits it.
Atlas should now be `unchanged`. For the next report, update the personal concept and plan
again using a fresh output path. If someone edits the portfolio report directly, inspect the
[conflict](../reference/transfers.md#interpret-the-actions) before proceeding.

## Check an approval change

Suppose Atlas loses approval. In the scratch source, return the update to draft.

```sh
okf edit updates/atlas personal --set approval=draft
```

```sh
okf transfer status report.yaml --json
```

The `transfer-status` record now shows `blocked: true` and the `review` action for
`projects/atlas`. The existing portfolio report remains in place. Check whether the
approval change was intentional and agree on any withdrawal with the receiving team.
The CLI never deletes a report simply because it disappears from the query.
