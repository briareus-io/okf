---
type: Guide
audience: user
uses:
- /commands/links
- /commands/backlinks
- /commands/search
explains:
- /concepts/ontology-and-relationships
title: Query structured records and their relationships
description: Model a procedure's obligations, find its policy and team, and filter, expand, or aggregate matching documents.
sources:
- resource: crates/okf-core/src/query/selector.rs
  kind: git-path
- resource: crates/okf-core/src/graph/relationships.rs
  kind: git-path
---
# Query structured records and their relationships

Which team must review an account, and when? In the example below, a procedure names the
policy it implements and the team that owes the review. Nested records keep each action,
trigger, and deadline beside the reference they qualify.

The Platform team owes a review within 24 hours of account creation. To see why, inspect the
obligation on the onboarding procedure. Its bearer, action, and deadline belong to the same entry.
Another team’s 24-hour deadline would not answer this question.

Run the commands from the
[ready-to-use policy example](../.okf-bundle/examples/query-structured-records/README.md). Its
[procedure](../.okf-bundle/examples/query-structured-records/product/procedures/onboarding.md) shows
the authored obligation; its
[ontology](../.okf-bundle/examples/query-structured-records/product/ontology.yaml) identifies the
fields that form each relationship.

## Read the policy and the obligation

Start with the procedure. The outgoing occurrences name the access-control policy and the
Platform team.

```sh
okf links procedures/onboarding product --details
```

Now start with the policy. Find procedures that implement it.

```sh
okf backlinks policies/access-control product --kind implements --related-type Procedure --details
```

The incoming occurrence identifies the onboarding procedure and its `production` qualifier.
To find the team’s 24-hour obligations, start from the team and filter the incoming edge.

```sh
okf backlinks teams/platform product --kind obliges --edge-filter 'deadline.within=24' --details
```

The result includes the required action, `account-created`
trigger, and deadline. Its inverse label, `obligated-by`, reads from the team's perspective.
The assertion belongs to the procedure. Operational evidence would be needed to establish
whether anyone actually completed the review.

## Filter primary records, then choose what to display

Find procedures that have a security or production tag and a deadline triggered by account
creation. Return their IDs and declared deadlines.

```sh
okf search product --type Procedure --facet-filter 'tags[] in ["security","production"]' --facet-filter 'norms[].deadline.from="account-created"' --project '$id' --project 'norms[].deadline' --json
```

The projection contains `/procedures/onboarding` and a deadline of 24 hours from
`account-created`. `[]` walks each item of a list. Separate filters combine with AND at the
document level. They can match different items in the same list. Use edge predicates when
attributes must come from the same obligation.

To read the named team's title alongside the procedure, expand the obligations rule.

```sh
okf search product --type Procedure --expand obligations --target-field title --json
```

The related concept is `/teams/platform`, titled “Platform team”. Expansion follows one
outgoing rule and retains primary hits when no target qualifies. To return the endpoint of
a longer chain, use a [saved query](save-and-run-queries.md).

To count procedures by tag, request a facet.

```sh
okf search product --type Procedure --facet 'tags[]' --limit 1 --json
```

Expect one document in the `security` bucket and one in `production`. The same procedure
has both tags. Counts cover the matching population before pagination. Check the query,
facet, and expansion summaries separately. For scan budgets, partial totals, and continuation,
see [Performance and bounded reads](bounded-reads.md). For CLI authoring and guarded
changes, see [Model and edit structured knowledge](model-your-knowledge.md).
