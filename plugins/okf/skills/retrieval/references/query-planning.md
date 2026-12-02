# Plan bounded, evidence-backed queries

Choose the smallest examination scope that answers the user's question. Inspect a configured
catalog once, retain effective identities/settings, and use explicit bundle IDs thereafter.
Add named bundles when the question needs them; catalog registration alone does not select them.

## Choose the operation

| Evidence needed | Preferred route |
| --- | --- |
| Known concept | Direct `show`; metadata only with `--json`, outline/lines for long prose |
| Known metadata condition | `search --facet-filter` with typed operands |
| Unknown vocabulary/distribution | One query with selected JSON facets; inspect exclusions/completeness |
| A few fields on primary hits | `--project`; handle separate projection records |
| Metadata on outbound targets | Selected `--expand` rules and `--target-field` selectors |
| Authored outgoing assertions and their conditions | `links --details`; preserve distinct occurrences to the same target |
| Incoming assertions and their conditions | `backlinks --details` in the necessary scope |
| Known sections from several concepts | `read --from` with one key per requested body, section, or projection |
| Selections and requirements defined in a manifest v2 query | Run the named query with its declared inputs and inspect its requirement outcomes |
| Supporting prose for a single concept | Open the relevant concept after metadata identifies it |

For a few metadata fields, use `okf search <bundle> --project '$id' --project 'owner' --limit 10 --json`
and inspect separate projection records before opening bodies.

Read the selected bundle's effective ontology to find actual relationship rule names. An ordinary
path-looking field does not create an expansion rule. Expansion is one hop, outbound only, with
deduplicated target payloads and distinct edge occurrences. It does not fetch target bodies.

For a catalog with `acme.product` and `acme.finance`, and a declared `policy-relations` rule:

```sh
okf catalog --json
okf search --bundle-id acme.product --scope-bundle acme.finance --type Procedure --project '$id' --project 'relations' --expand policy-relations --target-field title --target-field description --limit 20 --offset 0 --json
```

Read `query-summary`, `scope`, `relationship`, `related-concept`, `expansion-summary`, and `warning`
records by kind. Do not treat every NDJSON line as a primary concept. Join related payloads using
qualified bundle/concept/version identity, not an unqualified ID. An explicit projection replaces each primary concept payload with a `projection` record. Scope, summaries, warnings, expansions, and operation envelopes can still accompany the rows. Projection leaves the scan cost unchanged.

## Authored IDs and machine consumers

Unprojected concept records reserve `id` for the computed concept path. An authored frontmatter
`id` is retained under `frontmatter_conflicts.id`; other computed-field collisions are retained in
the same object. A consumer using authored IDs should read that field when the two keys collide.

Use `--project '$id' --project id` to select the computed path and authored ID separately in
projection records. For example, `/tasks/T1` can move while its authored `T1` remains the application
record identity. Include each other field the consumer needs and interpret the separate record
kinds correctly. `$id` is a selector, not the key of an unprojected concept row. See the
[operational-bundle recipe](../../init/references/operational-bundle.md) for a complete example.

Machine wrappers can pass `--guidance off` centrally:

```sh
okf list planning --full-scan --json --guidance off
```

Alternatively configure incidental JSON guidance in the bundle manifest:

```yaml
manifest_version: 1
guidance:
  display:
    json: off
```

Merge this setting with existing guidance; do not replace its instructions. Suppression affects
incidental display only. Agents still load the applicable `bundle context` before acting.
Consumers must require a supported `operation-start` and terminal `operation-complete` as well as
the actual successful process exit. Validate completeness when the trailer exists, and reject an
absent trailer too. Reject payload after completion; classify known informational records instead
of treating every object as a concept. Empty or truncated output is not a complete empty inventory.

## Complete the scan only when the answer needs it

The default budget examines 1,000 eligible documents across the selected scope. The primary bundle
supplies the query-wide configured budget. Filters and `--limit 10` do not promise ten document
reads: exact mode scans to establish counts and ordering, subject to its budget.

1. Inspect `scan_complete`, `partial`, warnings, and examined/unavailable scope before interpreting
   an empty result or a total. `total_matches: null` means unknown, not zero. Observed matches are
   not a complete inventory. An incomplete scan cannot establish a globally ordered page.
2. If the question is already answered by inspected evidence, stop and qualify the scope. If it
   requires absence, exact totals, or exhaustive inference, reduce scope only if that still answers
   the question; otherwise increase `--scan-limit` or deliberately use `--full-scan`.
3. Re-run the same query and inspect completeness again. A larger finite budget may still exhaust.
   Do not increment `--offset` to recover from scan exhaustion; incomplete scans have no
   authoritative continuation. `--full-scan` conflicts with `--scan-limit` and leaves result,
   facet, expansion, and availability bounds in force.

```sh
okf search knowledge/product --type Procedure --scan-limit 10000 --limit 20 --offset 0 --json
okf search knowledge/product --type Procedure --full-scan --limit 20 --offset 0 --json
```

Primary scan completeness, facet aggregation/presentation, and expansion completeness are separate.
A complete scan with a truncated page still has exact totals. A complete scan with truncated
expansion does not mean all related evidence was returned. Missing facet values may reflect a
high-cardinality exclusion or output bound. Increase only the bound needed for the question, or
open the specific unresolved target; retain gaps that remain.

## Avoid repeated work

Each offset request independently scans its scope; there are no shared query caches or saved result
sets. Use pagination for bounded presentation, not as a scan optimization. For exhaustive analysis,
prefer one complete metadata stream with no result limit, aggregate it locally, and bring only the
useful summary into context. Retain its query, scope, revision, interpretation, and warnings.
Do not discard warnings when filtering records for aggregation.

Request facets only when their distributions help. Use selected expansion instead of one `show`
call per target when related metadata suffices. Reuse already inspected results while their
content/settings remain applicable. If pages are necessary, keep filters, scope, sort, and
interpretation fixed. Working trees can change between pages; immutable available revisions help,
but external interpretation settings must also remain unchanged.

## Same-record conditions require inspection

Suppose one procedure contains:

```yaml
norms:
  - bearer: /teams/platform.md
    deadline: {within: 72, unit: hours}
  - bearer: /teams/security.md
    deadline: {within: 24, unit: hours}
```

This query matches the document:

```sh
okf search knowledge/product --facet-filter 'norms[].bearer="/teams/platform.md"' --facet-filter 'norms[].deadline.within=24' --project norms --json
```

It does **not** establish that Platform has a 24-hour deadline. Each condition is existential and
can match a different record; correlated predicates are unsupported. Inspect the projected whole
`norms` records or an expanded semantic edge with its concrete field path and paired attributes.
Here Platform's recorded deadline is 72 hours and Security's is 24. If only sampled evidence is
available, report that limitation before making an exhaustive claim about obligations.

Separate `tags[]="security"` and `tags[]="production"` conditions require both tags. One
`tags[] in ["security","production"]` condition accepts either. `not in` checks the entire list;
missing/null fields do not satisfy it, while a present empty list can. Typed operands do not coerce
strings to numbers or booleans.

Use explicit presence predicates when missing values matter:

```sh
okf search knowledge/product --facet-filter 'impl_status not in ["implemented"] OR impl_status absent' --full-scan --json
```

`exists` means the selector has at least one occurrence or selected empty list, including a null
or empty container; `absent` means it has neither. `is null` and `is not null` are existential over
selected values, so a mixed list can satisfy both through different elements. A selected empty
list also satisfies `is not null`. `!=` and `not in`
still exclude absent/null values. Top-level uppercase `OR` combines alternatives within one filter;
repeated filters remain AND. Quoted strings and JSON arrays can contain the text `OR` without
becoming operators. An empty `tags` list and its `tags[]` traversal both count as present, although
the latter has no selected element. Missing nested branches do not become selected empty lists.

## Combine a primary query preset with CLI criteria

`list` and `search` share their filters. Check that the manifest preset declares the chosen
operation. For a preset named `with-owner` whose query contains `facet_filter: ["owner exists"]`,
`okf search <bundle> --preset with-owner --text renewal` requires the field and the text.
Supplying `--facet-filter 'status="open"'` replaces the entire inherited facet-filter list.
To keep both, pass `--facet-filter 'owner exists' --facet-filter 'status="open"'`. Resolve
type, tag, text, field, and facet-filter independently. Use `--clear-filter <category>` to
remove an inherited category.

## Relationship filtering and snapshots

Use explicit `--kind`, `--inverse-kind`, or `--preset` when the question needs a relationship subset.
Authored kinds retain their meaning in incoming and outgoing queries; the related endpoint is the
source for backlinks and the target for links. Edge predicates are evaluated on one occurrence.
Expansion predicates affect expanded edges, not primary hits. Graph predicates constrain traversal.

For a chain `Note → Defect → Feature`, use `graph <bundle> --root <feature-id> --direction
incoming --depth 2` to inspect the neighborhood up to two hops away. To return just the notes
that link to blocking defects, run `backlinks <feature-id> <bundle> --kind blocks --related-type Defect`,
then `backlinks <defect-id> <bundle> --related-type Note` for each matching defect. This lets
each hop use its own criteria. A graph filter applies at every hop. Check completeness at both
steps before reporting all matching notes.

Only declared metadata references create semantic edges. Inspect edge attributes together when
conditions must belong to the same record. An inverse label does not assert acceptance or fulfillment.
For authored keys containing dots, use a literal-key selector such as `["policy.status"]` rather
than interpreting it as a nested path. Consult the generated reference for the typed selector grammar.

A view with `extended_output: true` explicitly enables configured JSON projections and expansion;
ordinary views preserve default machine output. Read records by kind and inspect expansion bounds.
Historical reads must reopen the reported immutable identity; a changed working tree is not a
substitute for unavailable historical evidence. The shared protocol owns snapshot/lock distinctions.

## Effective dates and historical knowledge

“Who managed Team A on March 5?” asks when an assignment was effective (valid time).
“What did the bundle say on March 6 about March 5?” adds a cutoff for what had been
recorded (transaction time). Keep March 5 fixed when comparing the earlier answer to
today’s. Use the bundle’s timezone and date granularity. If an assignment changed
during the requested day, report the change or establish which instant matters.

**Git-backed evidence.** Identify the branch or publication channel relevant to the
question. For a published bundle, look for a dated release or deployment record that
identifies the commit in effect at the cutoff. A commit timestamp alone establishes
neither publication nor availability to readers. If commit history itself is the agreed
record, state that convention. Open the identified revision, for example with
`okf show teams/team-a "$bundle" --revision "$commit"` when that concept holds the
assignments. Read the effective dates there and cite the commit and concept. For a
saved v2 query with selected sources, `--at` supplies an evaluation instant to its
predicates. Revision selection determines which evidence the query reads.

**Dated records.** Inspect the meaning of each authored date. For example, a bundle
might preserve assignment versions with effective and recorded intervals. If its
convention includes each start and excludes each end, select a version whose effective
interval contains March 5 and whose recorded interval contains the March 6 cutoff.
Apply both checks to the same version. Treat a missing end as open only if the bundle
defines it that way. For an append-only history, use the documented correction or
supersession rules to reconstruct the version visible at the cutoff.

For example, a March 10 correction may say Bob took over on March 1. If the March 6
snapshot or retained record still names Alice for March 5, report Alice for the
historical question and Bob for the corrected view, citing each version. If only the
corrected assignment survives, its effective date can answer the first question.
Report the earlier recorded answer as unknown. A verification date alone cannot
recover it.

## Run a saved read chain

Choose a saved query when its starting set, hop directions, and filters answer a recurring
question. Use direct `links` or `backlinks` for a one-off lookup with no matching definition.
For example, the product bundle’s `metric-policies` query follows a metric to the policies
it references. If finance owns the target policy, run:

```sh
okf query metric-policies metrics/revenue --bundle-id acme.product --scope-bundle acme.finance --json
```

Expect the projection for `acme.finance:/policies/margin-standard`. Check the examined scope
and matching completeness before claiming these are all the policies. The
[worked setup](../../init/references/multi-bundle.md#save-a-recurring-policy-lookup) shows the manifest.


For a bundle defining `triage-notes` as incoming `blocks` from Defects followed by outgoing
links to Notes, run `okf query triage-notes features/export --bundle-id acme.product --project owner --json`.
A preset-start definition takes no concept argument. CLI filters such as `--tag urgent` apply to
the final notes. Use `--outline` to discover a heading path and `--section '["Operations","Recovery"]'`
to read it across matches. Check section warnings, stage counts and completeness in
`saved-query-summary` and the operation trailer before making exhaustive claims.

For `strategy: outgoing`, examination counts cover documents reached by this local chain.
A complete result supports a reachability claim within the selected scope. Use validation for
a bundle-wide health claim.
The `scope` strategy covers incoming hops, preset starts, explicit examination scope, and
historical reads. In either strategy, a budget-deferred endpoint can leave later empty stages
with partial matching. When a section path is missing or ambiguous, check its per-concept
warning and `section_errors`, then inspect that concept’s outline. Other matches may still
have delivered their sections.

## Acquire and deliver context

Choose an exact request when you already know the target IDs and fields or sections. Choose a
versioned saved query when the manifest defines how to discover and evaluate the evidence. For
interoperability checks, `okf version --json` reports supported manifest, request, artifact,
and operation-stream versions separately.

Inspect definitions with `okf bundle context <bundle> --operation query --format agent`. Reload
the applicable guidance in each participating bundle as described in the shared protocol.
Workflow inspection can show its declared `uses_queries` without running them. For a v2 definition with a concept start, use
`okf query <name> <concept-id> --bundle <bundle> --inputs @inputs.yaml --explain --json` when
inputs and explanation are needed. For a list or search preset start, omit the concept ID. Pass one mapping using
the declared names and types. Leave defaulted values out when the declared default applies.
Explicit null is rejected by the current input types. Follow the definition's
source policy. Pass a prior complete acquired stream
with `--expect @result.ndjson` if the definition requires a match or the task needs comparison.
Use the prior result to compare observations while reading the requested sources anew.
Use the definition's inputs to vary selection rather than legacy shaping flags.

For explicitly known sections or metadata, use
`okf read <bundle> --from @reads.yaml --json` for the keyed reads. Load guidance
for both `read` and `show`. Give every row a distinct key and retain its purpose and required flag.
Using the same selector in two rows preserves two outcomes and can share one passage. Use full
heading title paths and include the parent section or a separate qualification when the question
requires it. Reading only a child section does not include the parent's introductory text.

Check the actual process exit, stream versions and framing, and the single acquired result.
Reject interrupted or incompatible streams for evidence reuse. Read examination, matching,
acquisition, content and delivery coverage independently of requirement status. A complete
result can report a failed or unknown mandatory requirement. Use its diagnostics and bounded
explanation to locate the gap and stop dependent action. Preserve optional gaps
and other acquired passages. Check the request outcomes, inclusions and their purposes before
handing off actual passage text with its source, section and revision. Reuse exact acquired text
when it meets the task's coverage. Open more source text only when additional qualifications or
evidence matter.

Retain the complete structured stream and check its
matching, content, and operation delivery coverage before rendering. Use
`okf render --from @result.ndjson --format agent` to prepare a handoff. Check the original
observation time and requirement outcomes alongside delivery of the new representation.
Render success reports artifact production. The shared protocol explains how to supply
applicable guidance and verify actual delivery to a fresh recipient.
