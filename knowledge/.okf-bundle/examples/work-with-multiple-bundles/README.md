# Preparing the worked example

The files in this directory are ready to inspect. These steps explain how the example was assembled.

## Create two bundles and a local catalog

Create the product bundle.

```sh
okf init product
```

Create its sibling, the policy bundle.

```sh
okf init policy
```

Give each bundle a concept containing the word “retention”. That shared term lets you see
which bundles a search examined.

```sh
okf add notes/overview product --type Note --title "Product overview" --description "Product responsibilities" --body "Product teams follow the shared retention rule."
```

Add the rule to the policy team's bundle.

```sh
okf add policies/retention policy --type Policy --title "Retention rule" --description "Retention requirements" --body "Keep sample records for 30 days."
```

Register the two sibling directories in a workspace catalog.

Example file: [okf-catalog.yaml](okf-catalog.yaml).

Inspect the registrations.

```sh
okf catalog --json
```

Expect two available registrations. The CLI discovers [okf-catalog.yaml](okf-catalog.yaml) from the working
directory upward. Each location is relative to the catalog. Use distinct, non-overlapping
roots for separate registrations. For an older workspace configured with TOML, see the
[migration guide](../../../reference/migrations/0.6.0.md).
