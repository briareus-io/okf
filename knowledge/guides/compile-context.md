---
type: Guide
audience: user
uses:
- /commands/bundle-context
- /commands/read
- /commands/query
- /commands/render
explains:
- /concepts/selection-and-scope
title: Give an agent the context it needs for a task
description: Acquire exact concept passages or run a saved query with explicit coverage and requirements.
---
# Give an agent the context it needs for a task

A technician asks what to do after a replacement meter fails calibration. Sending only the recovery
paragraph could leave out a condition that governs the work. Sending the entire procedures bundle
leaves the technician to find that condition. With the OKF plugin, ask for the evidence needed for
this particular decision:

> Prepare the handoff for the meter replacement. Include recovery instructions and the conditions that govern them. Tell me if a required reading is missing or its review has expired.

## What the recipient needs to see

The [task](../.okf-bundle/examples/context-compiler/tasks/replace-meter.md) declares both the
Recovery and Applicability sections as required readings. The
[saved query](../.okf-bundle/examples/context-compiler/task-context-minimal.yaml) follows those
relationships, selects their text, and checks the declared requirements, including a current review
on the material it designates for review. Here are two excerpts from the
[procedure](../.okf-bundle/examples/context-compiler/procedures/operations.md) delivered for this
task:

| Passage | Captured instruction |
| --- | --- |
| Operations → Applicability | “All steps below require the upstream valve to be closed unless a section explicitly permits flow.” |
| Operations → Recovery | “If the meter has never been disconnected, recording the result is sufficient; do not remove it.” |

The first passage qualifies the second. A useful handoff keeps both citations and the reasons for
their inclusion. When the task and a policy select the same passage, the result can carry its text
once and retain both reasons.

## Run the saved query

The [worked workspace](../.okf-bundle/examples/context-compiler/README.md) includes the task, its
procedures, the governing policies and specifications, and the installed query. Run these commands
from that directory with the workspace CLI. An agent first loads applicable instructions for the
participating bundles:

```sh
okf bundle context --bundle-id garden.tasks --scope-bundle garden.specifications --scope-bundle garden.procedures --scope-bundle garden.policies --operation query --format agent
```

Then ask for evidence for the particular task. The example uses a fixed evaluation time so its fictional review dates have a reproducible meaning.

```sh
okf query task-context /replace-meter --bundle-id garden.tasks --scope-bundle garden.specifications --scope-bundle garden.procedures --scope-bundle garden.policies --at 2026-11-30T12:00:00Z --json
```

Excerpt from the result’s `outcome`:

```json
{"acquisition":"complete","examination":"complete","execution":"completed","satisfaction":"passed"}
```

The agent can deliver the selected material with its qualifications. Keep the optional policy’s
unknown applicability visible. Passing the task’s mandatory checks establishes what this query asked
and examined. If the team omits a governing relationship or never defines a review requirement, a
passing result cannot discover that omission for them.

## When the agent should pause

Run the same task after its review window expires:

```sh
okf query task-context /replace-meter --bundle-id garden.tasks --scope-bundle garden.specifications --scope-bundle garden.procedures --scope-bundle garden.policies --at 2027-12-01T00:00:00Z --explain --json
```

The passages can still be read. The result reports complete acquisition, but the requirement
`current-review-evidence` is `failed` and the command exits 1. The agent should tell the technician
which material needs review before relying on it. Here the query explicitly checks verification
currency and expiry. If a required procedure has no current review, ask its owner to review the
source and rerun the query. Do not mark a document verified just to clear the requirement.

| Other result | What the agent can tell the user |
| --- | --- |
| A required heading was examined and is missing | Identify the source and heading to repair. Pause the step that needs that passage. |
| A required source could not be examined | Report the gap as unknown. Check access and scope before concluding the material is absent. |
| Only an optional selection is missing | Deliver the usable evidence and carry the optional gap with the handoff. |

## Acquire known sections

Use an exact batch when you can name the passages in advance. The
[worked request](../.okf-bundle/examples/context-compiler/handoff-reads.yaml) asks for Recovery for
two purposes and marks Escalation optional. Load the participating bundles’ `read` and `show`
guidance, then run:

```sh
okf read --bundle-id garden.tasks --scope-bundle garden.procedures --from @handoff-reads.yaml --json
```

Each key gets its own outcome. Both Recovery keys can point to the same passage. The optional
Escalation heading is absent. This batch answers a narrow reading request; for a technician’s
handoff include the governing qualification or use the task query.

Exact batches work without a versioned manifest. A version 2 saved query needs a manifest v2
definition. Inspect available definitions with `okf bundle context` and a selected workflow or the
query operation. Supply declared inputs as a YAML or JSON mapping; omission can use an authored
default, while explicit null is invalid. A concept start takes an ID and a preset start takes none.
See [query definitions](../reference/versioned-queries.md) and
[exact requests](../reference/query-results.md) for field syntax.

## Render the handoff for a person or an agent

For a person reviewing the task, ask the version 2 query to return Markdown directly:

```sh
okf query task-context /replace-meter --bundle-id garden.tasks --scope-bundle garden.specifications --scope-bundle garden.procedures --scope-bundle garden.policies --at 2026-11-30T12:00:00Z --format md
```

The report opens with the evaluation time and this status line, followed by source observations
and the selected evidence:

> Execution completed · Examination complete · Acquisition complete · Satisfaction passed

If you already have the full JSON stream from either the saved query or an exact batch, use
[okf render](../commands/render.md) to present the captured evidence again. For example, with the
output of the exact read above saved as `readings.ndjson`:

```sh
okf render --from @readings.ndjson --format md
```

Here the status line reads **Acquisition partial · Satisfaction passed**: the optional Escalation
section was missing, and both required Recovery readings were acquired. Use `--format agent` to
give an agent the same passages and outcomes. Rendering preserves the evaluation time and works
even when the source bundles are offline.

## Can I reuse an earlier handoff?

If you have retained the complete prior result stream as `result.ndjson` in the example directory,
repeat the evaluation with the same scope, start, inputs and time:

```sh
okf query task-context /replace-meter --bundle-id garden.tasks --scope-bundle garden.specifications --scope-bundle garden.procedures --scope-bundle garden.policies --at 2026-11-30T12:00:00Z --expect @result.ndjson --json
```

Unchanged observations give `matched`. Inspect the comparison components for `changed` or `unknown`.
The default comparison reports the outcome; an authored `match` policy requires agreement. To
deliver the passages as originally captured, render the saved stream:

```sh
okf render --from @result.ndjson --format agent
```

A saved result carries the original evidence. Load current task instructions separately for the
recipient. A [context receipt](customize-a-bundle.md#check-context-freshness-before-using-it) checks
the instructions loaded for an operation. For automated handoffs, check the process exit and
complete stream before accepting the result. See [Automate with JSON](automate-with-json.md).
