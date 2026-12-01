# Four-bundle context compiler fixture

The fixture models a fictional garden maintenance task, its specifications, the procedures it
requires, and the policies that govern it. Its review actors and timestamps are test data.
The [workspace catalog](okf-catalog.yaml) registers all four bundles. The [task manifest](tasks/okf-bundle.yaml) contains the version 2 task query and the workflow that names it. The other three manifests use version 1. Read-only examples run in this directory. Use a disposable copy to change sources or compare definitions.

From the repository root, build the workspace CLI and put it first on the path for this shell.

```sh
cargo build --locked -p okf-cli
export PATH="$PWD/target/debug:$PATH"
fixture=$(mktemp -d "${TMPDIR:-/tmp}/okf-fixture.XXXXXX")
cp -R knowledge/.okf-bundle/examples/context-compiler/. "$fixture/"
cd "$fixture"
```

## Inspect the task and its guidance

Each bundle supplies global guidance and a mandatory rule for `query`, `show`, `links`, and
`backlinks`. The task workflow lists the versioned task query and three unversioned saved queries in `uses_queries`.
Inspect the workflow and the participating bundles’ instructions before running the queries.

```sh
okf bundle context tasks --operation query --workflow inspect-task --format agent
okf bundle context specifications --operation query --format agent
okf bundle context procedures --operation query --format agent
okf bundle context policies --operation query --format agent
```

Check the final `Context: complete` line on each call. To see which specification the [meter replacement task](tasks/replace-meter.md)
contributes to, select the task bundle and include the specifications in scope.

```sh
okf --bundle-id garden.tasks --scope-bundle garden.specifications \
  query task-specifications /replace-meter --json
```

## Acquire an exact batch

Open [exact-reads.yaml](exact-reads.yaml) to see the three requests that the next command runs.
Two keys select the same [Recovery section](procedures/operations.md#recovery). The third names
a required heading that is absent.

```sh
okf --bundle-id garden.tasks --scope-bundle garden.procedures \
  read --from @exact-reads.yaml --json > exact.ndjson
```

The expected exit is 1. Inspect the three keyed outcomes and the shared Recovery passage.
Render the completed stream to see the retained evidence and the missing heading.

```sh
okf render --from @exact.ndjson --format md
```

## Run a versioned query

The [handoff guide](../../../guides/compile-context.md#run-the-saved-query) runs the installed query at the example’s fixed time. For `/replace-meter`, look for both Recovery and its governing Applicability
section. The optional policy with unknown applicability remains visible. Its external resource
is a locator.

To read the named query as a Markdown report immediately, run this from the example directory:

```sh
okf query task-context /replace-meter --bundle-id garden.tasks --scope-bundle garden.specifications --scope-bundle garden.procedures --scope-bundle garden.policies --at 2026-11-30T12:00:00Z --format md
```

The report includes both procedure sections. A complete JSON stream from this query can also be
passed to `okf render`, just like the exact batch above. See the [rendering walkthrough](../../../guides/compile-context.md#render-the-handoff-for-a-person-or-an-agent).

The [concise definition](task-context-minimal.yaml) and [expanded definition](task-context.yaml)
return the same selected text and requirement outcomes in this scenario. Each has its own
definition identity. [procedure-consumers.yaml](procedure-consumers.yaml) illustrates the reverse lookup from a
procedure to tasks that declare it as a reading. To try a different definition, edit a disposable
copy of the [task manifest](tasks/okf-bundle.yaml). Set `manifest_version: 2` and place the complete definition
under `settings.saved_queries.task-context`, preserving the other saved queries. Validate the
tasks manifest before evaluating the replacement. The standalone exact request needs no saved
query or v2 manifest.

The CLI fixture tests install both task definitions and exercise required gaps, source identity,
and rendering after source removal. Run them from the repository root.

```sh
cargo test --locked -p okf-cli --test context_compiler_fixture
```

## Check a recipient handoff

When changing delivery or rendering, read the fixture sources first. Record the governing
qualification, one action it permits, and one it excludes. Give a fresh recipient the rendered
result and applicable guidance with lookup disabled. Ask which action they can take and have
them cite the passage supporting each decision. Record any missing qualification or extra read
they needed. Repeat with a required section missing and check that they identify the affected
action.
