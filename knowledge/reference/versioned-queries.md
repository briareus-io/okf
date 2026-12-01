---
type: Reference
audience: user
title: Versioned saved query definitions
description: Fields, predicates, selections, and requirements in a query version 2 definition.
---
# Versioned saved query definitions

Declare a named query under `settings.saved_queries.<name>` in a manifest with `manifest_version: 2`. Set `query_version: 2` on the definition. For a runnable definition see the [four-bundle example](../.okf-bundle/examples/context-compiler/task-context-minimal.yaml). For the unversioned grammar see [Save and run a query](../guides/save-and-run-queries.md).

| Field | Meaning |
| --- | --- |
| `from` | Start from `concept` or a `list` or `search` object naming a preset. A preset starts in its owning bundle, which defaults to the primary bundle. |
| `inputs` | Named declarations with `type`, optional `required`, `default`, `description`, and string `values`. Types are string, boolean, integer, number, array, and object. A referenced input must be required or have a typed default. |
| `branches` | Ordered, named populations derived from the start, earlier branches, or scoped presets. |
| `select` | Ordered requests for text and metadata from a population. |
| `requirements` | Ordered assertions over populations. |
| `source` | Defaults to `{mode: selected, baseline: compare}`. Set `mode: current` to require current sources and the session clock. This mode rejects historical selection and an explicit `--at`. Set `baseline: match` to require an expected baseline and agreement. |
| `limits` | Lower ceilings for `documents`, `edges`, `derivations`, `source_bytes`, `passage_bytes`, and `trace_entries`. Inspect coverage when a limit is reached. |

## Branches and predicates

Give each branch an `id` and a `from`. Use `$start`, an earlier branch ID, an array of those names for a union, or a bundle-qualified preset. Optional `type: {bundle, concept}` qualifies the start. Each step in `steps` follows `links` or `backlinks`. Filter by `kind`, `inverse_kind`, `related_type`, `rule`, occurrence attributes (`edge`), or endpoint fields (`related`). The `source` and `target` qualifiers refer to the authored relationship in either direction. A repeated step takes `repeat: {max_depth: N}` with a depth of 1 through 64.

Branch `where` predicates apply together. An excluded member and a member whose eligibility is unknown have different effects on requirements. Use the following predicate forms.

| Form | Evaluation |
| --- | --- |
| Condition string | Uses the [selector and condition grammar](selectors.md). |
| `{field, op, value}` | Supports `eq`, `ne`, `in`, `not_in`. Omit `value` for `exists`, `absent`, `is_null`, or `is_not_null`. For `lt`, `lte`, `gt`, or `gte`, add `as: number` or `as: timestamp`. |
| `{record: {field, quantifier, where}}` | Apply nested predicates to the same list entry using `any`, `all`, or `none`. |
| `{decision: {field, pass, fail, unknown}}` | Assign the declared enum values to disjoint outcome lists. |

Operands can be literals or `{input: name}`. Timestamp comparisons also accept `{time: evaluation, offset_seconds: N}`, relative to the captured evaluation time. Ordered comparisons use typed numbers or timezone-aware timestamps. A malformed source value can leave a comparison unknown.

## Selections and requirements

A selection names an `id` and a branch in `from`. Choose `body: true` or a `section`, and optionally supply a `project` list. Omitting all three selects `$id`, `$bundle`, and `$version`. A section accepts a full heading path or `{from_reference: true}` to use the terminal reference to the reached target. If its fragment and section attribute disagree, the selection fails. A reference without either selects the body. A missing named section never broadens the read.

A literal `purpose` records why the material was selected. The `required` flag defaults to true. Either field may use `{edge: attribute-name}` to take its value from the terminal occurrence. Optional selections retain gaps. Required selections generate obligations, including uncertainty when the population was only partially examined.

Each requirement has an `id`, a population in `in`, and one `assert` operator. Add `for_each` with an ancestor branch to evaluate each origin separately.

| Assertion | When it passes |
| --- | --- |
| `all` | Every member passes the predicate list, with no possible counterexample. An empty population fails unless `empty: pass` is set. |
| `any` | At least one definite member passes. |
| `none` | No definite or possible matching member remains. |
| `count` | The entire possible count interval meets the specified `min` and/or `max`. Supply optional `where` and a `unit` of `concept` (default), `passage`, or `occurrence`. |

A definite failure determines aggregate failure. Otherwise an unresolved mandatory obligation leaves satisfaction unknown. Empty `for_each` populations fail by default. Allowing a proven empty population with `empty: pass` still requires enough evidence to establish emptiness.
