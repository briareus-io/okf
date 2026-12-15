# okf — a harness for the Open Knowledge Format

`okf` works with directories of Markdown knowledge: create and query concepts, follow
relationships, track source changes, and maintain documentation with explicit review evidence.
It provides readable CLI output for people and NDJSON for programs and agents. Agent skills
supply the judgment around its deterministic operations.

The [knowledge bundle](knowledge/index.md) is the user manual, CLI reference, contributor
guide, and a working example of OKF. [Tour the bundle](knowledge/guides/tour-the-bundle.md)
to inspect its live manifest and catalog, use views and query presets, follow relationships,
inspect workflow context and artifacts, and trace source impact.

## Install

For a published binary, follow the [installation guide](knowledge/getting-started/installation.md)
to select a release archive or use its checksum-verifying installer. The OKF agent plugin in
this checkout requires a stable CLI version `>=0.7.0, <0.8.0`.

**BREAKING CHANGE for shared bundles:** upgrade all readers before adopting manifest v2 or
versioned saved queries. See the [0.7 migration guide](knowledge/reference/migrations/0.7.0.md)
for CLI, library, and result-stream compatibility.

To run the CLI from this checkout, use these commands from the repository root:

```sh
cargo build --locked -p okf-cli
export PATH="$PWD/target/debug:$PATH"
okf version
```

For Claude Code or Codex, follow [agent plugin setup](knowledge/getting-started/agent-plugins.md).

## Try it

Run in a scratch directory. Explicit bundle paths keep the example independent of local settings.

```sh
okf init mybundle
okf add notes/hello mybundle --type Note --title "Hello" --description "A first note" --body "Hello from OKF."
okf search mybundle --text Hello
okf show notes/hello mybundle
okf validate mybundle
```

## Find your next step

- [Getting started](knowledge/getting-started/index.md): installation and your first bundle.
- [Task guides](knowledge/guides/index.md): retrieve, model, maintain, reorganize, and automate.
- [Transfer knowledge between bundles](knowledge/guides/transfer-between-bundles.md). Push with the
  publish skill or pull with ingest. The CLI accepts `push`, `pull` and `publish` as aliases for
  `okf transfer`. Each preserves the source and follows the same mapping to the destination.
- [Concepts](knowledge/concepts/index.md): provenance, verification, ontology, and scope.
- [CLI commands](knowledge/commands/index.md) and [shared reference](knowledge/reference/index.md).
- [Agent workflows](knowledge/skills/index.md): choose the skill for your task.
- [Contributing](knowledge/contributing/index.md): development, architecture, decisions, and releases.

Capture private authoring feedback with the feedback skill or `okf learn draft feature-request`.
[Capture local authoring feedback](knowledge/guides/capture-local-feedback.md)
