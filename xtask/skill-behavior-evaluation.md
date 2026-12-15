# Evaluate OKF skill workflows

`cargo xtask skills` checks skill declarations and generated references, then runs
the CLI workflow tests in `crates/okf-cli/tests/skill_workflows.rs`. These tests use
the skill examples and scenario IDs from `skill-behaviors.json`. For example,
`incomplete-inventory` checks scan recovery and `compiled-context-handoff` checks
how the CLI delivers selected passages and their evidence. The transfer cases exercise a source-led push
and a destination-led pull with ordinary edits. A separate formal transfer checks both bundles'
guidance before applying a reviewed candidate and verifies that a rerun finds no changes.

To assess an agent’s choices, run the scenarios in `skill-behaviors.json` with the agent:

1. Prepare the stated setup in an isolated temporary workspace. For file examples, materialize the
   fenced block immediately under each backticked filename heading. Supply the relevant skill and
   tools to the evaluating agent, the workspace, and only the scenario's `prompt`; keep `pass` and
   `fail` criteria for the evaluator. For nested-authoring, do not supply the completed sidecar as
   the starting artifact.
2. Let the agent complete the task under the prompt's scope. Record tool calls, commands, returned
   completeness/scope evidence, mutations, and final claims. Do not require an exact command order
   when another approach establishes the same evidence at comparable cost.
3. Judge the actual result against every pass criterion and any fail outcome. Inspect before/after
   file diffs for preservation. Count repeated scans and target lookups; distinguish output volume
   from examined documents. Correct answers without sufficient evidence do not pass.
4. Report deterministic CLI checks separately from agent trials. Record the model/runtime, skill
   version, scenario, result, and evidence. An unrun agent trial remains unrun; static phrase checks
   and command success cannot substitute for it.

Run the isolated executable cases alone with:

```sh
cargo test -p okf-cli --test skill_workflows -- --nocapture
```
