---
type: Guide
audience: user
uses:
- /commands/catalog
- /commands/catalog-update
- /commands/catalog-sync
- /commands/resolve
- /commands/links
title: Consume remote bundles
description: >-
  Declare Git dependencies, review candidate revisions, and read accepted snapshots
  without implicit fetching.
---
# Consume remote bundles

Your application uses product definitions maintained by another team. When that team changes its
bundle, you want to see which definitions and consumers are affected before your application starts
reading a new revision.

| Stage | What the consumer reads |
| --- | --- |
| A branch advances upstream | The consumer still reads the commit in its accepted lock. |
| You generate a plan | The plan identifies a candidate commit and reports the examined consumer impact. The accepted lock still selects the old commit. |
| You accept the reviewed plan | The lock selects the reviewed commit. Sync makes its contents available locally. |

For this example you need an application bundle in `knowledge/` and read access to a Git repository
with a bundle at `bundles/products`. Substitute its URL, branch, and bundle path below. Run the
commands from the directory containing the catalog.

## Declare the dependency

**File: `okf-catalog.yaml`**

```yaml
catalog_version: 2
default_bundle: example.application
bundles:
  example.application:
    location: {type: directory, path: knowledge}
  acme.products:
    location:
      type: git
      url: ssh://git@code.example.org/shared-knowledge.git
      ref: refs/heads/main
      path: bundles/products
    access: read-only
    accepts:
      okf_spec: ["0.2"]
      manifest_versions: [1]
      manifest_required: false
```

This example accepts a v1 manifest or a bundle without a manifest. To consume a v2 manifest,
include `2` in `manifest_versions` after checking your readers support it. Remote candidates
must pass bundle-profile conformance and manifest/ontology validation. An
explicitly configured ontology must be contained in the remote bundle; acquisition does not read a
consumer-machine path named by upstream metadata.

One accepted revision per repository is supported in a catalog. Registrations sharing that
repository share the update unit; updating one reports the other affected members. Consumer
examination scope is separate and must be explicit.

## Plan, review, and accept

Resolve the branch to an exact candidate and save a reviewable plan. Include the application
bundle so the plan can examine its references.

```sh
okf catalog update --bundle-id acme.products --scope-bundle example.application --plan products-update.yaml
```

Open `products-update.yaml`. Review the candidate commit, compatibility, consumer scope, and
changes to concepts, ontology, manifests, instructions, and scripts. The first plan has no
previous accepted revision to compare. Planning can contact the upstream and leaves the
accepted lock unchanged.

After reviewing and accepting the candidate, apply that specific plan.

```sh
okf catalog update --apply products-update.yaml
```

The lock now records the reviewed commit. Apply checks for changes to the plan inputs and
uses the candidate identified during planning. Incomplete impact requires an explicit
`--allow-incomplete-impact` acknowledgment; compatibility, integrity, and stale-plan errors
still prevent application. Acceptance leaves source fingerprints, authored references and
verification history under the control of their own workflows.

Materialize the locked revision for reading.

```sh
okf catalog sync --bundle-id acme.products
```

The consumer can now read the local managed snapshot. Check it offline before using it as
evidence.

```sh
okf catalog sync --check --bundle-id acme.products
```

A successful check confirms local correspondence and integrity. Remote reachability and
credential validity require a separate online operation. Supply credentials through the
existing Git mechanism and keep secrets out of catalog URLs.

## Reference a bundle independently of its checkout path

If the upstream has a concept in `products/widget.md`, add an application note that links
to its catalog identity.

**File: `knowledge/notes/widget.md`**

```markdown
---
type: Note
title: Widget dependency
---
See the [product definition](okf://acme.products/products/widget.md).
```

Resolve the outgoing link with the upstream in examination scope.

```sh
okf links notes/widget --bundle-id example.application --scope-bundle acme.products --details --json
```

The target should identify `acme.products`, its widget concept, and the accepted version.
A logical URI uses a registered bundle ID and a bundle-relative path. The consumer catalog
and lock select the actual bytes. Ordinary Markdown viewers may require a relative or web
link. Existing paths and HTTPS URLs retain their usual meanings.

A source may also declare `bundle_ref.snapshot` when its claim requires a particular observation.
A conflict with the accepted lock remains visible; available content is not automatically an
acceptable substitute. Cross-bundle access still follows examination scope and never implicitly
acquires a dependency.

## If a checkout or historical read differs

A managed dependency is read-only. If a local override disagrees with the lock, inspect the accepted
revision before trusting the checkout. For cache sharing, worktree protection, and historical
snapshot selection, see
[cache and local overrides](../contributing/design/remote-bundles.md#cache-and-local-overrides),
[managed writes](../contributing/design/remote-bundles.md#managed-read-only-enforcement), and
[historical context](../contributing/design/remote-bundles.md#historical-context). See
[configuration](../reference/configuration.md) for catalog selection and overrides.
