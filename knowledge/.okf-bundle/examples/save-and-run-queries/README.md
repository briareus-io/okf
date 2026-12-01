# Preparing the worked example

The files in this directory are ready to inspect. These steps explain how the example was assembled.

## Model the example

Use a directory named `product` for this example. Each file below has a path relative to its
parent directory. Run each command from that parent directory.

```sh
okf init product
```

The command creates [product/index.md](product/index.md) and a starter ontology. Replace the starter ontology
with this one. When adapting the example to an existing bundle, merge the definitions into
its existing ontology and manifest.

Example file: [product/ontology.yaml](product/ontology.yaml).

Add these three documents. The defect **blocks** a feature and **has a triage note**. The note
links back to the defect in Markdown. An ordinary link participates in a hop that accepts Note
endpoints. A `kind` predicate requires an ontology relationship carrying that kind.

Example file: [product/features/export.md](product/features/export.md).

Example file: [product/defects/csv.md](product/defects/csv.md).

Example file: [product/notes/triage.md](product/notes/triage.md).

## Give each hop a direction and a filter

Save the following manifest. In `notes-for-open-blockers`, the first backlink hop finds an open
defect that blocks the feature. The second finds owned notes linking to that defect.
`triage-notes` changes direction at the defect and follows its declared triage relationship
outward.

Example file: [product/okf-bundle.yaml](product/okf-bundle.yaml).

```sh
okf bundle validate product
```

The command prints `manifest: valid`. If validation reports an unknown field named
`uses_queries`, upgrade that reader before using the manifest. The same parser handles
both text and JSON output.
