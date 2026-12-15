# Transfer selected knowledge between OKF bundles

Use [publish](../../skills/publish/SKILL.md) for a push from the source and
[ingest](../../skills/ingest/SKILL.md) for a pull into the destination. The perspective
determines where to look for the requested scenario first. In both cases knowledge flows
from the selected sources to the destination, even when the bundles have different ontologies.

**Leave every source intact.** A transfer never moves, removes, retires or marks source
concepts as exported. Handle any requested removal or retirement as a separate operation
with its own scope, authorization and impact checks after verifying delivery. Never infer
a request to synchronize repositories, fetch dependencies or publish externally.

## Choose the workflow

Resolve the source, audience, destination and requested action (configure, preview or deliver).
Load applicable context for **each** bundle. Use an unselected context to discover workflows
when necessary, then select the relevant workflow and operations. Keep source disclosure rules
and destination acceptance rules distinct. Surface incompatible instructions before writing.

Follow the user's explicit choice. Otherwise use a clearly applicable named specification, then
matching guidance, then the request itself. Never run a specification just because it exists.

- **Ad hoc.** Take selection and transformation criteria from the request.
- **Guidance-driven.** Follow the scenario in bundle instructions or a named workflow. See the
  [project reporting example](guidance.md) to save a natural-language process when asked.
- **Specification-driven.** Use the [formal workflow](formal.md) for a selected
  specification or when asked to configure deterministic reconciliation. Honor its ownership and
  conflicts. Never bypass a blocked plan by switching to manual writes.

Ad hoc and guidance-driven transfers both work without a specification, ledger or dedicated
transfer commands. Do not create persistent process files unless requested. When formalizing
a previous transfer, identify pre-existing targets explicitly. Matching content alone does not
grant authority to take ownership.

## Prepare the slice

1. Inspect the requested IDs, saved query or filters in the source. Check scan and delivery
   completeness before claiming exhaustive selection. Use `okf show <concept> <bundle>` for
   full text. Plain JSON metadata omits the body. Verify each candidate meets the actual
   eligibility rule. Distinguish latest draft from latest approved version.
2. Inspect destination types and examples, search for existing equivalents and match by stable
   identity within the correct bundle. Map source IDs and versions to target IDs, including
   merges and splits. Preserve unrelated edits, guidance-defined ownership and known
   content managed by a transfer. Resolve ambiguous matches or conflicting evidence before writing.
3. Select allowed fields and body evidence. Preserve meaning, uncertainty and permitted lineage.
   Check titles, filenames, nested metadata, links, source identifiers and attachments for
   disclosure. For manual writes, remap links within the slice. For formal runs, review copied
   links and block unsafe mappings. Resolve or flag excluded dependencies without widening scope.
   Markdown under `references/` is ordinary knowledge. Other files are artifacts.
   Keep private evidence out of destination metadata and reports for its audience. Never carry
   verification over to transformed claims or silently relax the target ontology.
4. Review the proposed diff for coverage, disclosure and ownership. Honor any review requirement
   and stop at preview for a planning request. Inspect source freshness before applying changes.

## Deliver without a specification

Use ordinary destination-scoped commands. For example, preview a targeted field update with
`okf edit projects/atlas portfolio --set project_status=on-track --dry-run`. Use
[add](../commands/add.md) for new concepts and [edit](../commands/edit.md)
for scoped updates. Preview scaffolded fields. If the destination allows only specific fields,
use a changeset `create` with explicit frontmatter to avoid adding empty defaults.
For coordinated changes, prepare a private temporary
[change document](../changeset-input.md), run
`okf changeset plan portfolio --from @changes.yaml --json` and inspect each file. Apply the
same document and scope with `okf changeset apply portfolio --from @changes.yaml --expect BASE_DIGEST`,
substituting the reviewed `base_digest`.
Pass current guidance tokens on mutations as described in the protocol.

On repeat runs compare eligible evidence to actual destination content, skip equivalent results
and report uncertain baselines. Do not infer withdrawal or delete a target from absence alone.
Manual comparisons cannot guarantee drift detection.

## Verify delivery

Check destination bundle validation, lint, affected links and a targeted read of the resulting
content against the intended mapping. Report mode, source and destination, selection coverage,
changes and skips, withheld or unresolved items, disclosure concerns and check outcomes. Keep
external delivery, commits, Git pushes and changes to guidance outside scope unless requested.
