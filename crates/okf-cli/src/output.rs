//! Render core results as human text or NDJSON (`--json`).
//!
//! NDJSON records are `serde_json::Value` objects (built with `preserve_order`), one per
//! output line. A `concept` record mirrors the concept's frontmatter verbatim plus computed
//! `id`/`trust_tier` (via [`concept_record`]); other record types have documented shapes.
use okf_core::error::Result;
use okf_core::model::concept::Concept;
use okf_core::output::record::concept_record;
use okf_core::parse::writer;
use okf_core::query::search::SearchHit;
use serde_json::Value as Json;
use std::cell::RefCell;
use std::io::{BufWriter, Write};
use std::sync::atomic::{AtomicBool, Ordering};

/// Set once a write to our stdout fails with `BrokenPipe` (the reader went away).
static STDOUT_CLOSED: AtomicBool = AtomicBool::new(false);

/// Process stdout that remembers whether the reader closed the pipe, so the exit
/// path can tell `okf … | head` apart from a broken pipe to a git child process.
struct Stdout(std::io::Stdout);

impl Stdout {
    fn note<T>(result: std::io::Result<T>) -> std::io::Result<T> {
        if let Err(error) = &result
            && error.kind() == std::io::ErrorKind::BrokenPipe
        {
            STDOUT_CLOSED.store(true, Ordering::Relaxed);
        }
        result
    }
}

impl Write for Stdout {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        Self::note(self.0.write(buf))
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Self::note(self.0.flush())
    }
}

/// True when `error` is the broken pipe left by a reader that closed our stdout.
/// Such a failure ends the command quietly with exit 0, like `SIGPIPE` would.
pub fn is_closed_stdout(error: &okf_core::error::OkfError) -> bool {
    STDOUT_CLOSED.load(Ordering::Relaxed) && error.io_kind() == Some(std::io::ErrorKind::BrokenPipe)
}

thread_local! {
    static STDOUT: RefCell<BufWriter<Stdout>> =
        RefCell::new(BufWriter::with_capacity(64 * 1024, Stdout(std::io::stdout())));
    static OPERATION: RefCell<Option<Operation>> = const { RefCell::new(None) };
    static STREAM_BYTES: RefCell<Option<usize>> = const { RefCell::new(None) };
}

pub(crate) const COMPILER_STREAM_BYTES: usize = 64 * 1024 * 1024;
const TRAILER_RESERVE_BYTES: usize = 64 * 1024;

#[derive(Debug)]
struct Operation {
    json: bool,
    publication: &'static str,
    track_publication: bool,
    consistency: &'static str,
    examination: &'static str,
    matching: &'static str,
    delivery: &'static str,
    expansion: &'static str,
    content: &'static str,
    reasons: Vec<String>,
    retryable: bool,
    commit_reached: Option<Option<bool>>,
}

/// Track operation evidence for JSON streams and unversioned text query summaries.
pub fn begin(command: &str, json: bool, write: bool, revision: bool, version: u8) -> Result<()> {
    if !(json || command == "query" && version == 1) {
        return Ok(());
    }
    let matching = if matches!(command, "list" | "search" | "query") {
        "complete"
    } else {
        "not-applicable"
    };
    let publication_applicable = write
        || command.starts_with("changeset ")
        || matches!(
            command,
            "init" | "add" | "edit" | "mv" | "rm" | "verify" | "refresh" | "artifact put"
        )
        || command.starts_with("ontology ")
            && !matches!(
                command,
                "ontology list"
                    | "ontology show"
                    | "ontology field-type list"
                    | "ontology field-type show"
            );
    OPERATION.with(|state| {
        *state.borrow_mut() = Some(Operation {
            json,
            publication: if publication_applicable {
                "not-published"
            } else {
                "not-applicable"
            },
            track_publication: write,
            consistency: if publication_applicable {
                "guarded-baseline"
            } else if revision {
                "immutable-revision"
            } else {
                "working-tree"
            },
            examination: "complete",
            matching,
            delivery: "complete",
            expansion: "not-applicable",
            content: "not-applicable",
            reasons: Vec::new(),
            retryable: false,
            commit_reached: None,
        });
    });
    if !json {
        return Ok(());
    }
    STREAM_BYTES.with(|state| *state.borrow_mut() = (version == 2).then_some(0));
    raw_line(
        &serde_json::json!({"kind":"operation-start","schema_version":1,"command":command,"stream_version":version}),
    )
}

pub fn mark_committed() {
    OPERATION.with(|state| {
        if let Some(op) = state.borrow_mut().as_mut() {
            op.publication = "committed";
        }
    });
}

pub fn mark_partial(dimension: &str, reason: &str) {
    OPERATION.with(|state| {
        if let Some(op) = state.borrow_mut().as_mut() {
            match dimension {
                "examination" => {
                    op.examination = "partial";
                    if op.matching == "complete" {
                        op.matching = "partial";
                    }
                }
                "matching" => op.matching = "partial",
                "delivery" => op.delivery = "partial",
                "expansion" => op.expansion = "partial",
                "content" => op.content = "partial",
                _ => return,
            }
            if !op.reasons.iter().any(|existing| existing == reason) {
                op.reasons.push(reason.into());
            }
        }
    });
}

pub fn mark_content_complete() {
    OPERATION.with(|state| {
        if let Some(op) = state.borrow_mut().as_mut() {
            op.content = "complete";
        }
    });
}

pub(crate) fn compiler_coverage(
    examination: &'static str,
    matching: &'static str,
    expansion: &'static str,
    content: &'static str,
) {
    OPERATION.with(|state| {
        if let Some(op) = state.borrow_mut().as_mut() {
            op.examination = examination;
            op.matching = matching;
            op.expansion = expansion;
            op.content = content;
        }
    });
}

pub(crate) fn mark_immutable_sources() {
    OPERATION.with(|state| {
        if let Some(op) = state.borrow_mut().as_mut() {
            op.consistency = "immutable-revision";
        }
    });
}

pub fn mark_failure(code: i32, reason: &str, retryable: bool) {
    OPERATION.with(|state| {
        if let Some(op) = state.borrow_mut().as_mut() {
            op.retryable = retryable;
            if code >= 2 {
                if !op.reasons.iter().any(|r| r == "lint-baseline-incomplete") {
                    op.examination = "not-applicable";
                }
                op.matching = "not-applicable";
                op.expansion = "not-applicable";
                op.content = "not-applicable";
                if reason != "baseline-conflict" && op.consistency == "guarded-baseline" {
                    op.consistency = "working-tree";
                }
            }
            if !op.reasons.iter().any(|existing| existing == reason) {
                op.reasons.push(reason.into());
            }
        }
    });
}

/// Emit the last record. A payload error still gets a trailer if normal handling can run.
pub fn complete(exit_code: i32) -> Result<()> {
    let Some(mut op) = OPERATION.with(|state| state.borrow_mut().take()) else {
        return Ok(());
    };
    if op.track_publication {
        use okf_core::mutate::transaction::{PublicationEvidence, publication_evidence};
        match publication_evidence() {
            PublicationEvidence::Committed => op.publication = "committed",
            PublicationEvidence::RecoveryRequired { commit_reached } => {
                op.publication = "recovery-required";
                op.commit_reached = Some(Some(commit_reached));
            }
            PublicationEvidence::None | PublicationEvidence::NotPublished => {}
        }
    }
    let partial = [
        op.examination,
        op.matching,
        op.delivery,
        op.expansion,
        op.content,
    ]
    .contains(&"partial");
    let outcome = if exit_code != 0 {
        "failed"
    } else if partial {
        "partial"
    } else {
        "ok"
    };
    if !op.json {
        if partial && exit_code == 0 {
            print_text_line(format_args!(
                "outcome: {outcome}; reasons: {}",
                op.reasons.join(", ")
            ))?;
        }
        return Ok(());
    }
    let mut record = serde_json::json!({
        "kind":"operation-complete","schema_version":1,"outcome":outcome,"exit_code":exit_code,
        "publication":op.publication,
        "completeness":{"examination":op.examination,"matching":op.matching,"delivery":op.delivery,"expansion":op.expansion,"content":op.content,"consistency":op.consistency},
        "reasons":op.reasons,
    });
    if let Some(commit) = op.commit_reached {
        record["commit_reached"] = serde_json::json!(commit);
    }
    if op.retryable {
        record["retryable"] = serde_json::json!(true);
    }
    let result = raw_line(&record);
    STREAM_BYTES.with(|state| *state.borrow_mut() = None);
    result
}

fn raw_line(value: &Json) -> Result<()> {
    if STREAM_BYTES.with(|state| state.borrow().is_some()) {
        let bytes = serde_json::to_vec(value)
            .map_err(|err| okf_core::error::OkfError::Internal(err.to_string()))?;
        return compiler_line(&bytes, value["kind"] == "operation-complete");
    }
    STDOUT.with(|output| {
        let mut output = output.borrow_mut();
        serde_json::to_writer(&mut *output, value).map_err(|error| {
            if error.is_io() {
                okf_core::error::OkfError::from(std::io::Error::from(error))
            } else {
                okf_core::error::OkfError::Internal(error.to_string())
            }
        })?;
        output.write_all(b"\n").map_err(Into::into)
    })
}

fn compiler_line(bytes: &[u8], terminal: bool) -> Result<()> {
    STREAM_BYTES.with(|state| {
        let mut state = state.borrow_mut();
        let Some(written) = state.as_mut() else {
            return Err(okf_core::error::OkfError::Internal(
                "compiler JSON record requires stream v2".into(),
            ));
        };
        let limit = COMPILER_STREAM_BYTES - if terminal { 0 } else { TRAILER_RESERVE_BYTES };
        let total = *written + bytes.len() + 1;
        if total > limit {
            return Err(okf_core::error::OkfError::classified(
                okf_core::error::FailureReason::ResourceLimit,
                "compiler stream exceeds its 64 MiB encoded byte limit",
            ));
        }
        STDOUT.with(|output| {
            let mut output = output.borrow_mut();
            output.write_all(bytes)?;
            output.write_all(b"\n")
        })?;
        *written = total;
        Ok(())
    })
}

pub(crate) fn print_query_result(encoded: &[u8]) -> Result<()> {
    let mut record = b"{\"kind\":\"query-result\",\"schema_version\":1,\"result\":".to_vec();
    record.extend_from_slice(encoded);
    record.push(b'}');
    compiler_line(&record, false)
}

#[derive(Debug)]
struct Heading<'a> {
    line: usize,
    level: usize,
    text: &'a str,
}

/// Print one NDJSON record (object per line).
pub fn print_line(value: &Json) -> Result<()> {
    if value.get("kind").and_then(Json::as_str) == Some("query-summary")
        && value.get("scan_complete").and_then(Json::as_bool) == Some(false)
    {
        mark_partial("examination", "scan-limit");
    }
    if value.get("kind").and_then(Json::as_str) == Some("expansion-summary")
        && value.get("truncated").and_then(Json::as_bool) == Some(true)
    {
        mark_partial("expansion", "expansion-limit");
    }
    if value.get("kind").and_then(Json::as_str) == Some("scope")
        && value
            .get("unavailable")
            .and_then(Json::as_array)
            .is_some_and(|a| !a.is_empty())
    {
        mark_partial("examination", "scope-unavailable");
    }
    raw_line(value)
}

pub fn flush() -> Result<()> {
    STDOUT.with(|output| output.borrow_mut().flush().map_err(Into::into))
}

pub fn print_text(args: std::fmt::Arguments<'_>) -> Result<()> {
    STDOUT.with(|output| output.borrow_mut().write_fmt(args).map_err(Into::into))
}

pub fn print_text_line(args: std::fmt::Arguments<'_>) -> Result<()> {
    STDOUT.with(|output| {
        let mut output = output.borrow_mut();
        output.write_fmt(args)?;
        output.write_all(b"\n").map_err(Into::into)
    })
}

pub const COMPACT_HEADER: &str = "ID\tTYPE\tTRUST\tSTATUS\tTITLE";

pub fn table_cell(value: &str) -> String {
    let mut cell = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\t' => cell.push_str("\\t"),
            '\n' => cell.push_str("\\n"),
            '\r' => cell.push_str("\\r"),
            ch if ch.is_control() => cell.extend(ch.escape_default()),
            ch => cell.push(ch),
        }
    }
    cell
}

pub fn print_compact_concept(c: &Concept, mark_missing: bool) -> Result<()> {
    let cells = [
        &c.id.0,
        c.concept_type()
            .unwrap_or(if mark_missing { "—" } else { "-" }),
        c.trust_tier().as_str(),
        c.effective_status(),
        c.title().unwrap_or(if mark_missing { "—" } else { "" }),
    ]
    .map(table_cell);
    print_text_line(format_args!("{}", cells.join("\t")))
}

/// Print a list of concepts as either NDJSON `concept` records or a human table.
pub fn print_concepts(concepts: &[&Concept], json: bool) -> Result<()> {
    if json {
        for c in concepts {
            print_line(&concept_record(c))?;
        }
        return Ok(());
    }

    print_concept_table(concepts, false)
}

pub fn print_concept_table(concepts: &[&Concept], no_align: bool) -> Result<()> {
    if concepts.is_empty() {
        print_text_line(format_args!("(no concepts)"))?;
        return Ok(());
    }

    if no_align {
        print_text_line(format_args!("{COMPACT_HEADER}"))?;
        for concept in concepts {
            print_compact_concept(concept, true)?;
        }
        return Ok(());
    }

    let id_w = concepts
        .iter()
        .map(|c| c.id.0.len())
        .max()
        .unwrap_or(2)
        .max(2);
    let ty_w = concepts
        .iter()
        .map(|c| c.concept_type().unwrap_or("-").len())
        .max()
        .unwrap_or(4)
        .max(4);
    let tier_w = 17; // widest tier string, "machine-confirmed"
    let status_w = concepts
        .iter()
        .map(|c| c.effective_status().len())
        .max()
        .unwrap_or(6)
        .max(6);

    print_text_line(format_args!(
        "{:<id_w$}  {:<ty_w$}  {:<tier_w$}  {}",
        "ID",
        "TYPE",
        "TRUST",
        format_args!("{:<status_w$}  {}", "STATUS", "TITLE")
    ))?;
    for c in concepts {
        print_text_line(format_args!(
            "{:<id_w$}  {:<ty_w$}  {:<tier_w$}  {}",
            c.id.0,
            c.concept_type().unwrap_or("-"),
            c.trust_tier().as_str(),
            format_args!(
                "{:<status_w$}  {}",
                c.effective_status(),
                c.title().unwrap_or("")
            ),
        ))?;
    }
    flush()
}

/// Print ranked search hits. Human output retains the concept table; NDJSON adds bounded
/// evidence under a computed search object while preserving a conflicting frontmatter value.
pub fn print_search_hits(hits: &[SearchHit<'_>], json: bool) -> Result<()> {
    if json {
        for hit in hits {
            let matches: Vec<Json> = hit
                .matches
                .iter()
                .map(|evidence| {
                    serde_json::json!({
                        "query": evidence.query,
                        "field": evidence.field,
                        "line": evidence.line,
                        "snippet": evidence.snippet,
                    })
                })
                .collect();
            let mut record = concept_record(hit.concept);
            if let Json::Object(object) = &mut record {
                let search = serde_json::json!({
                    "score": hit.score,
                    "matches": matches,
                });
                if let Some(conflict) = object.insert("search".to_string(), search) {
                    let previous = object.remove("frontmatter_conflicts");
                    let mut conflicts = match previous {
                        Some(Json::Object(conflicts)) => conflicts,
                        Some(value) => {
                            let mut conflicts = serde_json::Map::new();
                            conflicts.insert("frontmatter_conflicts".to_string(), value);
                            conflicts
                        }
                        None => serde_json::Map::new(),
                    };
                    conflicts.insert("search".to_string(), conflict);
                    object.insert("frontmatter_conflicts".to_string(), Json::Object(conflicts));
                }
            }
            print_line(&record)?;
        }
        return Ok(());
    }

    let concepts: Vec<&Concept> = hits.iter().map(|hit| hit.concept).collect();
    print_concepts(&concepts, false)
}

/// Print a concept metadata record in JSON mode, or its full document in human mode.
pub fn print_concept(concept: &Concept, json: bool) -> Result<()> {
    if json {
        return print_line(&concept_record(concept));
    }
    print_text_line(format_args!("# {}", concept.id.0))?;
    print_text_line(format_args!(
        "trust_tier: {}",
        concept.trust_tier().as_str()
    ))?;
    print_text_line(format_args!(""))?;
    print_text(format_args!("{}", writer::write_concept(concept)?))?;
    Ok(())
}

/// Print only the Markdown heading structure, with physical line numbers in the serialized
/// concept document. ATX-like text inside fenced code blocks is ignored.
pub fn print_concept_outline(concept: &Concept, json: bool) -> Result<()> {
    if json {
        return print_line(&outline_record(concept)?);
    }
    let source = writer::write_concept(concept)?;
    let headings = headings(&source);
    print_text_line(format_args!("# {}", concept.id.0))?;
    print_text_line(format_args!(
        "trust_tier: {}",
        concept.trust_tier().as_str()
    ))?;
    print_text_line(format_args!(""))?;
    for h in headings {
        print_text_line(format_args!(
            "{}: {} {}",
            h.line,
            "#".repeat(h.level),
            h.text
        ))?;
    }
    Ok(())
}

pub fn outline_record(concept: &Concept) -> Result<Json> {
    let source = writer::write_concept(concept)?;
    let headings = headings(&source);

    mark_partial("content", "outline-only");
    let outline: Vec<Json> = headings
        .iter()
        .map(|h| serde_json::json!({"line": h.line, "level": h.level, "text": h.text}))
        .collect();
    Ok(serde_json::json!({
        "kind": "outline",
        "id": concept.id.0,
        "trust_tier": concept.trust_tier().as_str(),
        "headings": outline,
    }))
}

/// Print an inclusive, 1-based slice of the serialized concept document.
pub fn print_concept_lines(concept: &Concept, start: usize, end: usize, json: bool) -> Result<()> {
    let source = writer::write_concept(concept)?;
    let total = source.lines().count();
    if start > total {
        return Err(okf_core::error::OkfError::Usage(format!(
            "--lines starts at {start}, but {} has only {total} lines",
            concept.id.0
        )));
    }
    let actual_end = end.min(total);
    let selected: Vec<(usize, &str)> = source
        .lines()
        .enumerate()
        .filter_map(|(i, line)| {
            let n = i + 1;
            (n >= start && n <= actual_end).then_some((n, line))
        })
        .collect();
    if json {
        if start > 1 || actual_end < total {
            mark_partial("content", "line-range");
        } else {
            mark_content_complete();
        }
        let lines: Vec<Json> = selected
            .iter()
            .map(|(line, text)| serde_json::json!({"line": line, "text": text}))
            .collect();
        return print_line(&serde_json::json!({
            "kind": "line-range",
            "id": concept.id.0,
            "trust_tier": concept.trust_tier().as_str(),
            "start": start,
            "end": actual_end,
            "lines": lines,
        }));
    }
    for (line, text) in selected {
        print_text_line(format_args!("{line}: {text}"))?;
    }
    Ok(())
}

pub fn section_record(concept: &Concept, path: &[String]) -> Result<Json> {
    let source = writer::write_concept(concept)?;
    use okf_core::query::section::{SectionError, SectionIndex};

    let body_start = source.len() - concept.body.len();
    let lead_lines = source[..body_start].lines().count();
    let span = SectionIndex::new(&concept.body)
        .by_path(path)
        .map_err(|error| {
            let message = match error {
                SectionError::Ambiguous => {
                    format!("ambiguous heading path {path:?} in {}", concept.id.0)
                }
                _ => format!("heading path {path:?} missing in {}", concept.id.0),
            };
            okf_core::error::OkfError::Usage(message)
        })?;
    Ok(serde_json::json!({
        "kind":"section","id":concept.id.0,"path":path,
        "start":lead_lines + span.start_line(),"end":lead_lines + span.end_line(),
        "text":&concept.body[span.bytes()]
    }))
}
pub fn print_section(record: &Json, json: bool) -> Result<()> {
    mark_partial("content", "section-only");
    if json {
        print_line(record)
    } else {
        print_text(format_args!(
            "{}",
            record["text"].as_str().unwrap_or_default()
        ))
    }
}
fn headings(source: &str) -> Vec<Heading<'_>> {
    let mut result = Vec::new();
    let mut in_frontmatter = false;
    let mut frontmatter_closed = false;
    let mut fence: Option<(char, usize)> = None;
    for (i, line) in source.lines().enumerate() {
        if i == 0 && line.trim_end() == "---" {
            in_frontmatter = true;
            continue;
        }
        if in_frontmatter {
            if line.trim_end() == "---" {
                in_frontmatter = false;
                frontmatter_closed = true;
            }
            continue;
        }
        if !frontmatter_closed {
            continue;
        }
        let trimmed = line.trim_start();
        if let Some((marker, width)) = fence {
            let run = trimmed.chars().take_while(|c| *c == marker).count();
            if run >= width && trimmed[run..].trim().is_empty() {
                fence = None;
            }
            continue;
        }
        if let Some(marker @ ('`' | '~')) = trimmed.chars().next() {
            let width = trimmed.chars().take_while(|c| *c == marker).count();
            if width >= 3 {
                fence = Some((marker, width));
                continue;
            }
        }
        let level = trimmed.chars().take_while(|c| *c == '#').count();
        if level == 0 || level > 6 {
            continue;
        }
        let rest = &trimmed[level..];
        if !rest.is_empty() && !rest.starts_with([' ', '\t']) {
            continue;
        }
        result.push(Heading {
            line: i + 1,
            level,
            text: rest.trim().trim_end_matches('#').trim_end(),
        });
    }
    result
}
