---
name: review-verify
description: Review OKF concepts against their declared sources and append document-level verified events with the real reviewer actor. Use for sign-off or re-verification; do not use for executing or attesting a computation run.
---

# Review and verify concepts

For a [transfer](../../references/transfer/workflow.md), compare the selection against delivered claims, check
lineage and disclosure restrictions, and distinguish delivery from verification.

## Shared operating protocol

Read and follow the [shared OKF protocol](../../references/bundle-context.md) before CLI-dependent
work. It defines compatibility checks, bundle context, scope, output evidence, validation profiles,
and authoring conventions.

[Inspect the document](../../references/commands/show.md) · [Check source freshness](../../references/commands/stale.md) · [Record the review](../../references/commands/verify.md).
See the [command index](references/cli.md) for other operations.

`okf verify` records that a document was checked against its sources or resource. It does not
execute an Attested Computation and is never a substitute for a deterministic run attestation.

## CLI and review scope

Prefer `OKF_BUNDLE`; the fully qualified write is `okf verify <concept-id> <bundle> --by <actor>`.
If the installed
version differs or rejects documented syntax, use that command's `--help` output as the runtime
authority.

1. Open a named concept directly. When the review scope is not already specified, select concepts
   using `okf list <bundle> --json`, `okf stats <bundle>`, and change context. Establish the requested
   bundle scope first. Check scan completeness before claiming the selection covers every concept;
   use a sufficient `--scan-limit` or deliberate `--full-scan` for an exhaustive inventory, otherwise
   report the observed selection. Page limits do not reduce scan work. Check `okf stale
   <bundle>` but keep lifecycle expiry, source credibility/modification, and fingerprint drift as
   separate review facts. `unrecorded` means no fingerprint baseline; `missing`, `unavailable`, and `unsupported`
   distinguish absent evidence, inaccessible evidence, and unsupported fingerprinting. `drifted`
   means recorded fingerprint evidence changed; inspect the source before inferring content changes. `revision-changed` can indicate a different remote commit with identical
   bytes. Review the reported evidence rather than equating all states with missing sources. Stale findings exit successfully by default;
   use `--fail-on any` for a health gate and inspect the findings either way. Kind-less sources are
   not fingerprint-checked. Review evidence directly; do not refresh merely to make checks green.
2. Read the complete relevant document, using `okf show <concept-id> <bundle> --outline`, then `okf
   show <concept-id> <bundle> --lines <START:END>` when large. Use `--section` with the full
   path from the outline to read one named subsection at a time. The concept argument is required even
   when `OKF_BUNDLE` is set. Plain `show --json` is metadata only. Review all material claims,
   including tables, footnotes, and qualifications, against declared sources, applicable `resource`,
   and linked concepts. For sliced reads, track sections/claims covered and continue through the
   remaining document. Do not append document-wide verification after reviewing only selected
   sections.
   An acquired query or exact section can supply evidence for the declared review scope.
   Check the selected coverage, sources, and observation time. Treat the query producer's
   requirement outcomes and claims as producer evidence. Record what the named reviewer
   independently checked. Continue reading through the full document and relevant sources
   before appending a document-wide verification event.
3. Choose the source path base before reading evidence. For `file`, `line-range`, and
   `markdown-heading` sources, run `okf artifact resolve <resource> <bundle>` and bounded
   `okf artifact show <resource> <bundle>` without `--from` so the path resolves against the selected bundle root.
   For kind-less document-relative references, pass `--from <concept-id>` on both commands.
   Inspect `git-path` and `git-commit` sources in their declared repository context.
   For concepts, use `okf show` with the resolved bundle and snapshot identity. A `scope`, `missing`, or `blocked` result needs an explicit review decision and may
   prevent verification. Consult the artifact reference for external source access and truncation. A
   request to check named external sources supplies read authorization within that scope;
   inaccessible evidence remains a review gap. Inspection never authorizes code execution.
4. Confirm lifecycle and generation state: absent status is stable; expired `stale_after` is
   independent from fingerprint drift; generation after the latest check requires a new review.
5. Only after every material claim is checked and the document-wide review passes, run `okf verify
   <concept-id> <bundle> --by <actor>`. Valid actors are `human:<id>`, `process:<id>`, or
   `<agent>/<version>`. Use `human:` only after that identified person explicitly confirms the
   completed review; prior confirmation of this same review counts. Never invent an agent version if
   the actual identity is unavailable. If no legitimate actor can be established, report the completed
   review without appending an event and request that identity. The CLI appends a valid explicit-offset timestamp.
6. Re-read the concept and report the exact appended event and derived tier. Multiple `verified`
   entries are independent checks. Meaningful content changes invalidate current verification;
   a review retained for an earlier version applies to that version. For re-verification after
   an update, assess the final concept and its sources in this review before appending a new event.

## Computation boundary

For a request to attest a numeric or other computation result, do not call `okf verify` as a proxy.
The current CLI can run `okf computation check <concept-id> <bundle>` to inspect the exact `Attested
Computation` contract, but it cannot execute or attest it. Report this limitation and the missing
run verdict.

`references/` is only an optional convention: Markdown files are concepts and non-Markdown files are
opaque artifacts. Cite both the declaring concept and inspected source/artifact. Report verified
concepts and events, or the incomplete review scope and outstanding claims/sources. Include
lifecycle limitations and computation boundaries only when relevant.

## Resolution is separate from review

Catalog identity, relationship resolution, file digests, and requested-snapshot matches establish
reference evidence only. Inspect the source actually used and label unresolved expectations or
current candidates. Never manufacture a verification event from a successful resolver or lint
result. Review the relevant nested relationship conditions and each bundle's interpretation
settings before making a source-backed sign-off.
