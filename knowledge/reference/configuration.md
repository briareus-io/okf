---
type: Reference
audience: user
title: Configuration
description: Bundle selection, catalog locations, settings, and lint policies.
---
# Configuration

Bundle paths and catalog IDs use distinct selectors. The workspace catalog owns registered IDs,
locations, and the default bundle. Each optional root `okf-bundle.yaml` owns its portable settings,
guidance, and workflows. `ontology.yaml` remains a separate file. For the grammar of entries under
`settings.saved_queries` in manifest v2, see [versioned saved query definitions](versioned-queries.md).

```yaml
# okf-catalog.yaml
catalog_version: 2
default_bundle: acme.product
bundles:
  acme.product:
    location: {type: directory, path: knowledge/product}
  acme.finance:
    location: {type: directory, path: knowledge/finance}
```

```yaml
# knowledge/product/okf-bundle.yaml
manifest_version: 1
description: Product knowledge and requirements.
settings:
  ontology: ontology.yaml
  lint:
    source_unrecorded: warn
  views:
    summary:
      columns: ["$id", title, description]
guidance:
  instructions: |
    Preserve source URLs and distinguish observations from current facts.
```

Manifest schema versions are independent of CLI versions. Supported schema versions are
machine-discoverable; malformed or unsupported manifests fail rather than disappearing from
interpretation. Inspect effective values and their origins with `okf bundle context <bundle>`.

Use `settings.query_presets` to name filters for individual operations and
`settings.saved_queries` to define named queries. An unversioned query follows a sequence
of reads. A v2 query can combine named populations, select evidence, and test requirements.
Both can start from a list or search preset. The [saved-query guide](../guides/save-and-run-queries.md)
shows how to declare the ontology and manifest for a mixed-direction read chain.

Each workflow may declare `uses_queries`, a list of names defined under `settings.saved_queries`
in the same manifest. An omitted or empty list declares no query dependencies. Agent and compact
context show the combined definitions for selected workflows. An explicit `--operation query`
includes every saved query. Full context retains all settings. Bundle validation reports both
the workflow and the missing name if a query is removed or renamed.

Selection follows explicit bundle path or `--bundle-id`, `OKF_BUNDLE`, a containing bundle,
configured default, an unambiguous sole catalog entry, then the legacy uncataloged working-directory
fallback. Path and ID selectors cannot be combined. `OKF_BUNDLE` always means a path. Use explicit
`--catalog <path>` to select a catalog instead of upward discovery. Catalog discovery does not merge
arbitrary ancestor catalogs or make every registered bundle part of examination scope.

Catalog-relative locations and bundle-root-relative manifest paths have different bases. Local
override paths resolve relative to the override file. Available registered roots are canonicalized
and cannot be equal or nested. The standalone manifest can identify a containing bundle without
requiring a catalog. A standalone bundle has no invented registration ID.

## Legacy configuration and migration

The CLI also reads `okf.toml`. A configured ontology path in `bundle_settings` resolves relative
to the TOML file. A manifest ontology path resolves relative to the bundle root. Use the explicit
doctor migration plan to inspect the rebased paths before applying it. See the
[configuration migration procedure](migrations/0.6.0.md#move-configuration-deliberately).

When old and new configuration coexist, equal effective values are redundant; conflicting values are
errors with both origins reported. Values declared only in TOML appear in the effective configuration. A broken
manifest does not trigger a silent fallback to TOML. Migration preserves unrelated legacy content
and reports values or identity choices it cannot safely convert.

## Local overrides and remote dependencies

`OKF_CATALOG_OVERRIDES` can select a YAML file mapping registered IDs to locations:

```yaml
bundles:
  acme.finance: ../finance-checkout/knowledge
```

Overrides cannot register new IDs, weaken access policy, or accept different locked content. A
Git registration resolves through its accepted lock; explicit sync materializes that revision.
Ordinary reads inspect local material only. See [remote dependencies](../guides/remote-dependencies.md)
for planning, acceptance, acquisition, and offline checks.

A logical authored reference such as `okf://acme.finance/policies/margin-standard.md` resolves by
catalog identity and bundle-relative path. It is independent of a cache location but follows the
selected lock. Ordinary relative paths and web URLs retain their original meaning. Optional
`bundle_ref.snapshot` expectations remain separate: a current candidate does not satisfy a known
mismatch. Resolution does not verify claims or refresh fingerprints.

Selection and examination scope remain separate. Use supported `--scope-bundle` options or
deliberate `--catalog-scope` for additional examination, and retain completeness/unavailability
records. Historical workspace selection identifies the consumer catalog and lock at a revision;
explicit bundle revision selection inspects available historical objects without accepting a new
lock. The [generated command contracts](cli-contracts.md) show which commands admit each selector.

See [bundle customization](../guides/customize-a-bundle.md) for guidance and support resources.

## Source baseline lint setting

Sources with a fingerprint `kind` but no baseline produce `source-unrecorded` warnings by default.
This repository uses `knowledge/okf-bundle.yaml` and catalog ID `okf.docs`. Its manifest preserves
the documentation policy with:

```yaml
settings:
  lint:
    source_unrecorded: "off"
```

Accepted values are `off`, `info`, `warn`, and `error` (default `warn`). The selected bundle
manifest owns its policy. This setting leaves `source-missing` errors and
`okf stale` checks active; it does not record or refresh fingerprints.

All lint rules accept `off`, `info`, `warn`, or `error` under the same settings mapping.
Omitted settings retain these defaults:

| Setting | Finding rule | Default |
|---------|--------------|---------|
| `broken_link` | broken-link | error |
| `invalid_reference` | invalid-reference | warn |
| `missing_title` | missing-title | warn |
| `frontmatter_order` | frontmatter-order | warn |
| `missing_description` | missing-description | info |
| `orphan` | orphan | info |
| `ontology_violation` | ontology-violation | warn |
| `spec_v02` | okf-v02 | warn |
| `source_unrecorded` | source-unrecorded | warn |
| `source_missing` | source-missing | error |
| `index_coverage` | index-coverage | warn |
| `body_max_lines` | body-max-lines | off |
| `frontmatter_max_lines` | frontmatter-max-lines | off |
| `max_line_length` | max-line-length | off |
| `heading_reference` (manifest v2) | heading-reference | off |

`off` suppresses only the selected lint rule. Conformance validation and `stale` checks
remain independent. `index_exclude` accepts glob patterns for index coverage exclusions.
`finding_budget` is a positive ontology finding limit (default 1,000 per concept).
`--fail-on` controls only the exit threshold; it does not change finding severities.

To check heading references, set `settings.lint.heading_reference` to `warn`
or `error` in a manifest v2. Review missing and ambiguous headings, unsupported selectors,
and unchecked targets separately. The [lint command](../commands/lint.md) describes the resulting findings.

### Section selectors

Exact reads, versioned queries, and heading lint use ATX headings such as `# Operations` and
`## Recovery`. A full title path such as `[Operations, Recovery]` follows all enclosing
headings and matches each title case-sensitively. Repeated full paths are ambiguous.
Selecting a parent includes its child sections. A child starts at its own heading.

For a fragment such as `#recovery`, the resolver decodes percent escapes once and compares the
result to the OKF heading slug. Slugs lowercase Unicode letters and digits, join spaces,
hyphens, and underscores with one hyphen, and discard other punctuation. Colliding slugs are
ambiguous. When both a fragment and a title path are supplied, they must resolve to the same
section. Headings inside fenced code are excluded. Setext headings, explicit HTML anchors,
line-range fragments, and external URI fragments are unsupported section selectors.

## CI lint overrides

A bundle can give authors a warning when a concept exceeds a shared limit:

```yaml
# okf-bundle.yaml
manifest_version: 1
settings:
  lint:
    body_max_lines: warn
    body_max_lines_limit: 300
```

CI can promote that warning to an error while inheriting the 300-line limit:

```yaml
# .ci/okf-settings.yaml
settings:
  lint:
    body_max_lines: error
```

Run `OKF_SETTINGS_OVERRIDES=.ci/okf-settings.yaml okf lint` from the project root. The path
is relative to the working directory or absolute. The CLI reads this file only when selected.
Use the same environment variable with `okf bundle context` to inspect effective values and
the source of each overridden key.

The override file accepts a partial `settings.lint` mapping. Each supplied key replaces its
bundle value, including list-valued settings such as `index_exclude`. Omitted keys retain their
effective values. Unknown override keys, null values, unreadable files, and invalid effective
settings produce configuration errors. Existing legacy/manifest conflicts must be resolved first.
For catalog scope the same file applies separately to every examined bundle, each retaining its
own omitted values. Pin CI to a CLI version with override support.

For the three size rules, the corresponding positive integer keys are `body_max_lines_limit`,
`frontmatter_max_lines_limit`, and `max_line_length_limit`. A limit alone leaves the rule's
severity unchanged. See [concept size](../commands/lint.md#concept-size) for counting rules,
line-length scope, and Markdown exclusions.

## Presentation formatting

The bundle manifest accepts `settings.formatting.yaml` and `settings.formatting.markdown`:

```yaml
settings:
  formatting:
    yaml: {style: readable, line_width: 100}
    markdown: {wrap_prose: false, line_width: 100}
```

These are the defaults. YAML style accepts `readable` or `legacy`; `line_width: 0` disables
wrapping for either format. Width is a target, so indivisible tokens can exceed it. Markdown
wrapping is opt-in and occurs only through explicit [format](../commands/format.md) invocations;
normal concept edits only apply the YAML policy. See that command for the supported Markdown
subset, value-preservation checks, and check/preview/apply examples.

Legacy TOML accepts `[bundle_settings.default.formatting.yaml]` and
`[bundle_settings.default.formatting.markdown]`, or the corresponding named-bundle tables.
Existing conflict rules apply when TOML and manifest settings coexist. `bundle context` exposes
effective formatting settings and their origins. Formatting policy is a local tool setting,
not an additional OKF conformance requirement or a mandate to reformat every bundle.
