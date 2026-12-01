---
type: Reference
audience: contributor
title: Develop and document OKF
description: Build the CLI, regenerate its references, and validate documentation changes.
sources:
- resource: xtask/src/main.rs
  kind: git-path
---
# Develop and document OKF

Development and acceptance checks use the workspace binary at `target/debug/okf`.
Use the [installation guide](../getting-started/installation.md) to match a CLI and plugin version.
To install the workspace CLI for your own use, run the following command.

```sh
cargo xtask install          # build + install `okf` to ~/.cargo/bin, then regenerate docs
```

`cargo xtask install` wraps `cargo install --path crates/okf-cli --locked` and then regenerates the
[generated references](#generated-documentation) so they match the freshly built CLI. Prefer it
over a bare `cargo install`, which installs the binary but leaves the references untouched.
The locked dependency set matches the tested workspace build.

Build without installing:

```sh
cargo xtask build --release  # cargo build --release, then regenerate docs (binary: target/release/okf)
cargo build --release        # plain build, no doc regeneration
# optional remote artifact retrieval (`artifact show --fetch`):
cargo build --release -p okf-cli --features url-sources
```

On macOS outside CI, `cargo xtask build` and `cargo xtask install` ad-hoc sign local
Mach-O executables with `codesign --force --sign -` and verify the resulting signatures.
Build signing follows Cargo's reported artifact paths, including custom profiles and target
directories. Install signing honors `CARGO_INSTALL_ROOT`, Cargo's `install.root` configuration,
and `CARGO_HOME`. Signing is skipped whenever `CI` is set, on other operating systems,
and for cross-compiled non-Mach-O executables. Release signing and notarization stay in
the release workflow. Plain `cargo build` and `cargo install` do not run this signing step.

Use the Rust toolchain pinned in `rust-toolchain.toml`. Git-backed sources, revision reads,
diffs, and managed Git dependencies require `git` on `PATH`.

## Generated documentation

`okf schema` supplies command arguments, supported globals, write capability, and output contracts.
`cargo xtask docs` updates the shared [CLI contracts](../reference/cli-contracts.md),
the argument table on every [command page](../commands/index.md), and the plugin’s shared
command pages, record shapes, and skill-specific indexes. For edits to command prose, follow the bundle’s
[command documentation guidance](../.okf-bundle/command-documentation.md).
`xtask/skill-scenarios.json` selects each skill's reference subset.

```sh
cargo xtask docs
cargo xtask docs --check
cargo xtask skills
cargo test --workspace --locked
python3 scripts/check-docs.py
```

The documentation check validates the bundle, local navigation, declared relationships and
worked artifacts in disposable bundles. Run it from the repository root after building the CLI.
Use `OKF_DOCS_BIN=target/debug/okf` to choose the binary explicitly.

## Writing worked examples

Open a guide with the user’s question and the evidence that answers it. Keep runnable examples
to direct `okf` invocations. Put shell setup, manifest injection, and test assertions with the
example or its checks. When reading the result is the task, provide the prepared workspace.
When authoring is the task, show the declaration the reader needs to write.

Show each ontology, concept, or configuration file in its native format. Put
**File: `relative/path`** immediately above its fenced block so readers and the documentation
check can associate the contents with the right file. Give each CLI operation its own command
block and describe the expected result beside it. A short output excerpt can identify the ID,
field, or status the reader should check.

Use disposable bundles for examples that change content or accept dependencies. Keep temporary
directory setup, receipt substitution, and assertions in the documentation check. The
[bundle tour](../guides/tour-the-bundle.md) illustrates read-only examples using the manual’s
own settings, relationships, and provenance.

## Placement and maintenance

The root index serves readers and contributors. Put task instructions in guides, reusable
explanations in concepts, exact behavior in reference/commands, and implementation reasoning
under contributing. Keep Rust API types in `cargo doc --workspace --no-deps`, not mirrored concepts.
Plugin `SKILL.md` files remain the executable agent instructions; bundle skill pages help users choose them.

Indexes are curated. Do not run `okf docs knowledge --format index` over them: it replaces
navigation prose. Add a local index link whenever adding a page, and review source-backed
pages when implementation changes. A fingerprint refresh records a new baseline, not verification.

Keep source references pointed at current repository files. This bundle does not store source
fingerprints or Git snapshot links; its local lint policy disables only `source_unrecorded`.
Use source-impact queries and direct review for maintenance. Do not append verification events
merely because checks pass.

## Measure query cost

For local measurement, `scripts/benchmark_contracts.py` creates disposable fixtures at 100,
1,000, and 10,000 concepts. Build the intended binary and run the helper with its matching
`--binary`, `--build-profile`, and `--output` options. It measures elapsed time and output size,
not peak memory, actual I/O, or a universal capacity limit. Compare like builds and retain
completeness requirements when comparing results.
