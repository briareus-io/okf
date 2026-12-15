# Push or pull project updates using ordinary guidance

“Publish my project updates” starts from the personal bundle. “Pull project updates into the
portfolio” starts from the receiving workflow. Both modify only the portfolio bundle.
The same prose can live in existing bundle guidance. For a one-time request, use the user's
instructions directly. No transfer specification is needed in either case.

These files form a small standalone example. When asked to save a scenario, merge only the
relevant guidance into the authorized bundle, preserve unrelated settings and validate the
manifest. Use the [guidance conventions](../../skills/init/references/guidance.md) for longer procedures.

## `personal/okf-bundle.yaml`

```yaml
manifest_version: 1
workflows:
  publish-project-updates:
    description: Publish my project updates to the portfolio bundle.
    instructions: |
      Use only ProjectUpdate documents with approval equal to final.
      Match project_id to the ProjectStatus in the portfolio bundle.
      Map green to on-track and yellow to at-risk. Report any other value.
      Share only the project_status value. Keep notes and source identifiers private.
```

## `portfolio/okf-bundle.yaml`

```yaml
manifest_version: 1
guidance:
  instructions: |
    Update only project_status on an existing ProjectStatus. Preserve director commentary.
    Flag missing or ambiguous matches for review.
workflows:
  pull-project-updates:
    description: Pull the latest approved project updates into the portfolio.
    instructions: |
      Use the personal bundle's publish-project-updates workflow for the disclosure
      and status mapping rules. Read final reports only. Flag multiple final reports
      for one project rather than guessing which one is current.
```

## `personal/report.md`

```markdown
---
type: ProjectUpdate
project_id: atlas
approval: final
reported_status: green
---
Private observation.
```

## `personal/draft.md`

```markdown
---
type: ProjectUpdate
project_id: atlas
approval: draft
reported_status: yellow
---
Unconfirmed assessment.
```

## `portfolio/projects/atlas.md`

```markdown
---
type: ProjectStatus
project_id: atlas
project_status: at-risk
---
Director commentary.
```

## Inspect and preview

Run from the example workspace. For a push, use the first two commands below. For a pull,
start with the portfolio context, adding `--workflow pull-project-updates` to that command.
Then select the personal workflow it names. Check both bundles’ instructions before using
the same list, show and edit commands in either direction.

```sh
okf bundle context personal --workflow publish-project-updates --operation list --operation show --token --json
okf bundle context portfolio --operation list --operation show --operation edit --operation "bundle validate" --operation validate --operation lint --token --json
okf list personal --type ProjectUpdate --field approval=final --full-scan --json
okf list portfolio --type ProjectStatus --field project_id=atlas --full-scan --json
okf show projects/atlas portfolio --body --json
okf edit projects/atlas portfolio --set project_status=on-track --dry-run
```

For an authorized update, check the personal token separately and repeat the edit without
`--dry-run` using the portfolio context token.
Check the resulting status and commentary, then run destination validation. A second run with
the same inputs should find the status already current and skip the edit.
