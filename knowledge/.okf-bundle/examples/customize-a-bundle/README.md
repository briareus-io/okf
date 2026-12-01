# Preparing the worked example

The files in this directory are ready to inspect. These steps explain how the example was assembled.

## Give the bundle one note

Create a bundle named `bundle`.

```sh
okf init bundle
```

Declare the note type. This creates or updates [bundle/ontology.yaml](bundle/ontology.yaml).

```sh
okf ontology add Note bundle
```

Add a note that the inventory can find.

```sh
okf add notes/overview bundle --type Note --title "Vendor documentation" --description "Requirements collected from selected sources." --body "Record source observations separately from current facts."
```

## Define instructions, a workflow, and a view

Create the following two files, including the directories in their paths. The first file gives
an author the procedure to follow when someone requests a specification import.

Example file: [bundle/.okf-bundle/references/import-specification.md](bundle/.okf-bundle/references/import-specification.md).

The manifest below makes the URL-preservation rule bundle-wide and adds a rule specific to
relationship reads. The named workflow takes a required `source` and an optional `review_level`.
The `overview` view selects fields for display and the `documented-notes` preset selects concepts.

Example file: [bundle/okf-bundle.yaml](bundle/okf-bundle.yaml).

Check the manifest. A successful validation confirms its schema and configured resources.

```sh
okf bundle validate bundle
```

Generate navigation for this new example bundle. In a bundle with curated indexes this
command replaces authored index prose.

```sh
okf docs bundle --format index
```

Validate the knowledge documents using the bundle profile. Its scope excludes the workflow
instructions in `.okf-bundle/`, which have no concept frontmatter.

```sh
okf validate bundle --profile bundle
```

The manifest travels with the bundle. `manifest_version` names the schema version. A catalog
owns workspace IDs and locations. [Configuration](../../../reference/configuration.md) describes
the precedence of these settings.
