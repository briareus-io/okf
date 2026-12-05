//! init, add, edit, mv, rm, verify, refresh. Each emits a `change` record under `--json`.
use crate::cli::{
    AddArgs, EditArgs, InitArgs, MvArgs, RefreshArgs, RefreshFailOn, RmArgs, VerifyArgs,
};
use crate::output;
use crate::structured::{InputReader, parse_yaml};
use okf_core::bundle::resolve::{resolve_bundle, resolve_bundle_target};
use okf_core::bundle::settings::load_for;
use okf_core::error::Result;
use okf_core::fingerprint::Engine;
use okf_core::model::source::{Fingerprint, Source, SourceKind};
use okf_core::mutate::add::{AddOptions, add};
use okf_core::mutate::edit::{EditChange, EditSpec, SourceSelector, edit, parse_kv};
use okf_core::mutate::init::{InitOptions, init};
use okf_core::mutate::mv::mv_with_ontology;
use okf_core::mutate::refresh::refresh_with_policy;
use okf_core::mutate::rm::rm_with_ontology;
use okf_core::mutate::structured::StructuredEdits;
use okf_core::mutate::verify::verify;
use okf_core::ports::clock::Clock;
use okf_core::ports::clock::SystemClock;
use okf_core::ports::fs::RealFs;
use okf_core::ports::git::RealGit;
use serde_json::json;

/// `okf init [bundle] [--title] [--no-index] [--no-ontology]`.
pub fn run_init(args: &InitArgs, json: bool) -> Result<i32> {
    let root = resolve_bundle_target(args.bundle.as_deref())?;
    let opts = InitOptions {
        index: !args.no_index,
        ontology: !args.no_ontology,
        title: args.title.clone(),
    };
    let r = init(&root, &opts)?;
    if json {
        output::print_line(&json!({
            "kind": "change",
            "op": "init",
            "root": r.root.to_string_lossy(),
            "created_dir": r.created_dir,
            "index": r.index_path.as_ref().map(|p| p.to_string_lossy().into_owned()),
            "ontology": r.ontology_path.as_ref().map(|p| p.to_string_lossy().into_owned()),
        }))?;
    } else {
        output::print_text_line(format_args!("initialized bundle at {}", r.root.display()))?;
        if let Some(p) = &r.index_path {
            output::print_text_line(format_args!("  wrote {}", p.display()))?;
        }
        if let Some(p) = &r.ontology_path {
            output::print_text_line(format_args!("  wrote {}", p.display()))?;
        }
    }
    Ok(0)
}

/// `okf add <path> [bundle] [--type] [--title] [--description] [--attested]`.
pub fn run_add(args: &AddArgs, json: bool) -> Result<i32> {
    let _gate = args
        .require_ontology_gate
        .then(okf_core::mutate::transaction::strengthen_ontology_gate);
    let root = resolve_bundle(args.bundle.as_deref())?;
    let (_, ontology) = load_for(&root)?;
    check_stdin_consumers(
        args.body
            .iter()
            .chain(args.inline_computation.iter())
            .chain(args.add_source_json.iter()),
        &args.set_yaml,
        &args.set_path,
        None,
    )?;
    let clock = SystemClock;
    let mut stdin_cache = None;
    let mut reader = InputReader::default();
    let structured = parse_structured(&args.set_yaml, &args.set_path, &[], None, &mut reader)?;
    let opts = AddOptions {
        structured,
        dry_run: args.dry_run,
        concept_type: args.type_.clone(),
        title: args.title.clone(),
        description: args.description.clone(),
        body: resolve_opt(&args.body, &mut stdin_cache)?,
        attested: args.attested,
        sets: parse_pairs("--set", &args.set)?
            .into_iter()
            .map(|(k, v)| (k, okf_core::mutate::edit::parse_scalar(&v)))
            .collect(),
        references: parse_pairs("--ref", &args.reference)?,
        sources: combined_sources(&args.add_source, &args.add_source_json, &mut reader)?,
        runtime: args.runtime.clone(),
        parameters: parse_parameters(&args.parameter)?,
        computation: args.computation.clone(),
        inline_computation: resolve_opt(&args.inline_computation, &mut stdin_cache)?,
        executor_resource: args.executor_resource.clone(),
        receipt: args.receipt.clone(),
        attester_resource: args.attester_resource.clone(),
        generated_by: args.generated_by.clone(),
        generated_at: args.generated_by.as_ref().map(|_| clock.now_rfc3339()),
    };
    let r = add(&root, &args.path, ontology.as_ref(), &opts)?;
    if args.dry_run {
        print_preview("add", &r.id.0, &r.path, "", &r.after, json)?;
    } else if json {
        output::print_line(&json!({
            "kind": "change",
            "op": "add",
            "id": r.id.0,
            "path": r.path.to_string_lossy(),
            "type": r.concept_type,
            "attested": r.attested,
        }))?;
    } else {
        output::print_text_line(format_args!(
            "added {} ({}) at {}",
            r.id.0,
            r.concept_type,
            r.path.display()
        ))?;
    }
    Ok(0)
}

/// Split typed values using the existing literal key syntax; path keys may include quoted `=`.
fn parse_structured(
    sets: &[String],
    paths: &[String],
    unsets: &[String],
    patch: Option<&str>,
    reader: &mut InputReader,
) -> Result<StructuredEdits> {
    let sets = sets
        .iter()
        .map(|arg| {
            let (key, raw) = parse_kv("--set-yaml", arg)?;
            Ok((key, parse_yaml(&reader.read(&raw)?)?))
        })
        .collect::<Result<_>>()?;
    let set_paths = paths
        .iter()
        .map(|arg| {
            let (key, raw) = okf_core::mutate::structured::parse_path_assignment(arg)?;
            Ok((key, parse_yaml(&reader.read(&raw)?)?))
        })
        .collect::<Result<_>>()?;
    let patch = match patch {
        Some(raw) => yaml_serde::from_value(parse_yaml(&reader.read(raw)?)?)
            .map_err(|e| okf_core::error::OkfError::Usage(format!("invalid --patch: {e}")))?,
        None => Vec::new(),
    };
    Ok(StructuredEdits {
        sets,
        set_paths,
        unset_paths: unsets.to_vec(),
        patch,
    })
}

fn check_stdin_consumers<'a>(
    texts: impl Iterator<Item = &'a String>,
    sets: &[String],
    paths: &[String],
    patch: Option<&str>,
) -> Result<()> {
    let mut count = texts.filter(|raw| raw.as_str() == "-").count();
    for arg in sets {
        if parse_kv("--set-yaml", arg)?.1 == "-" {
            count += 1;
        }
    }
    for arg in paths {
        if okf_core::mutate::structured::parse_path_assignment(arg)?.1 == "-" {
            count += 1;
        }
    }
    if patch == Some("-") {
        count += 1;
    }
    if count > 1 {
        return Err(okf_core::error::OkfError::Usage(
            "only one input may consume stdin per invocation".into(),
        ));
    }
    Ok(())
}

/// Render a unified diff with three context lines around each changed region.
fn edit_preview_diff(path: &std::path::Path, before: &str, after: &str) -> String {
    if before == after {
        return String::new();
    }
    let path = path.to_string_lossy();
    similar::TextDiff::from_lines(before, after)
        .unified_diff()
        .header(&path, &path)
        .to_string()
}

fn print_preview(
    op: &str,
    id: &str,
    path: &std::path::Path,
    before: &str,
    after: &str,
    json: bool,
) -> Result<()> {
    let diff = if op == "edit" {
        edit_preview_diff(path, before, after)
    } else {
        crate::structured::preview_diff(path, before, after)
    };
    if json {
        output::print_line(
            &json!({"kind": "change", "op": op, "id": id, "path": path.to_string_lossy(), "dry_run": true, "before": before, "after": after, "diff": diff}),
        )?;
    } else if diff.is_empty() {
        output::print_text_line(format_args!("no changes to {id}"))?;
    } else {
        output::print_text(format_args!("{diff}"))?;
    }
    Ok(())
}

fn parse_parameters(args: &[String]) -> Result<Vec<(String, String, bool)>> {
    use okf_core::error::OkfError;
    args.iter()
        .map(|raw| {
            let parts: Vec<&str> = raw.split(':').collect();
            if !(2..=3).contains(&parts.len())
                || parts[0].trim().is_empty()
                || parts[1].trim().is_empty()
                || (parts.len() == 3 && parts[2] != "required")
            {
                return Err(OkfError::Usage(format!(
                    "invalid --parameter {raw:?}: expected name:type[:required]"
                )));
            }
            Ok((parts[0].to_string(), parts[1].to_string(), parts.len() == 3))
        })
        .collect()
}

/// `okf edit <concept> [bundle]` with frontmatter (`--set/--unset/--add/--remove`) and body
/// (`--set-body/--append-body/--clear-body`, `--*-section`) operations.
pub fn run_edit(args: &EditArgs, json: bool) -> Result<i32> {
    let _gate = args
        .require_ontology_gate
        .then(okf_core::mutate::transaction::strengthen_ontology_gate);
    let root = resolve_bundle(args.bundle.as_deref())?;
    check_stdin_consumers(
        args.set_body
            .iter()
            .chain(args.append_body.iter())
            .chain(args.set_section.chunks(2).map(|pair| &pair[1]))
            .chain(args.append_section.chunks(2).map(|pair| &pair[1]))
            .chain(args.add_source_json.iter()),
        &args.set_yaml,
        &args.set_path,
        args.patch.as_deref(),
    )?;
    let mut stdin_cache: Option<String> = None;
    let mut reader = InputReader::default();
    let structured = parse_structured(
        &args.set_yaml,
        &args.set_path,
        &args.unset_path,
        args.patch.as_deref(),
        &mut reader,
    )?;

    let spec = EditSpec {
        structured,
        dry_run: args.dry_run,
        sets: parse_pairs("--set", &args.set)?,
        unsets: args.unset.clone(),
        adds: parse_pairs("--add", &args.add)?,
        removes: parse_pairs("--remove", &args.remove)?,
        add_sources: combined_sources(&args.add_source, &args.add_source_json, &mut reader)?,
        remove_sources: parse_source_selector_args(&args.remove_source)?,
        clear_body: args.clear_body,
        set_body: resolve_opt(&args.set_body, &mut stdin_cache)?,
        append_body: resolve_opt(&args.append_body, &mut stdin_cache)?,
        replacements: string_pairs(&args.replace),
        replace_all: args.all,
        set_sections: section_pairs(&args.set_section, &mut stdin_cache)?,
        append_sections: section_pairs(&args.append_section, &mut stdin_cache)?,
        remove_sections: args.remove_section.clone(),
        rename_sections: string_pairs(&args.rename_section),
    };

    let r = edit(&root, &args.concept, &spec)?;
    if args.dry_run {
        print_preview("edit", &r.id.0, &r.path, &r.before, &r.after, json)?;
    } else if json {
        let changes: Vec<_> = r.changes.iter().map(change_json).collect();
        output::print_line(&json!({
            "kind": "change",
            "op": "edit",
            "id": r.id.0,
            "path": r.path.to_string_lossy(),
            "changes": changes,
        }))?;
    } else {
        output::print_text_line(format_args!(
            "edited {} ({} change(s))",
            r.id.0,
            r.changes.len()
        ))?;
    }
    if !json {
        for change in &r.changes {
            if let EditChange::InvalidateVerification { removed } = change {
                let action = if args.dry_run {
                    "would remove"
                } else {
                    "removed"
                };
                output::print_text_line(format_args!(
                    "verification: {action} {removed} prior verification record(s); review the edited concept again"
                ))?;
            }
        }
    }
    Ok(0)
}

/// Split a list of `key=value` args for a given flag.
fn parse_pairs(flag: &str, args: &[String]) -> Result<Vec<(String, String)>> {
    args.iter().map(|a| parse_kv(flag, a)).collect()
}

/// Parse a compact standard source plus optional extension/signals. Full mappings and values
/// containing commas should use `--add-source-json`.
fn parse_source_args(args: &[String]) -> Result<Vec<Source>> {
    use okf_core::error::OkfError;
    args.iter()
        .map(|arg| {
            let mut resource = None;
            let mut kind = None;
            let mut extra = indexmap::IndexMap::new();
            for part in arg.split(',') {
                let (key, value) = part.split_once('=').ok_or_else(|| {
                    OkfError::Usage(format!(
                        "invalid --add-source {arg:?}: expected comma-separated key=value fields"
                    ))
                })?;
                match key.trim() {
                    "resource" if !value.trim().is_empty() => {
                        resource = Some(value.trim().to_string());
                    }
                    "kind" if !value.trim().is_empty() => kind = Some(value.trim().to_string()),
                    "id" | "title" | "author" | "last_modified" if !value.trim().is_empty() => {
                        extra.insert(
                            key.trim().to_string(),
                            yaml_serde::Value::String(value.trim().to_string()),
                        );
                    }
                    "usage_count" if let Ok(count) = value.trim().parse::<u64>() => {
                        extra.insert(
                            "usage_count".to_string(),
                            yaml_serde::Value::Number(count.into()),
                        );
                    }
                    other => {
                        return Err(OkfError::Usage(format!(
                            "invalid --add-source key {other:?}: expected resource, kind, id, title, author, usage_count, or last_modified"
                        )))
                    }
                }
            }
            let resource = resource.ok_or_else(|| {
                OkfError::Usage("--add-source requires resource=<value>".to_string())
            })?;
            Ok(Source {
                resource,
                kind: kind
                    .as_deref().map_or_else(|| SourceKind::Other(String::new()), SourceKind::from_kind_str),
                fingerprint: Fingerprint::default(),
                extra,
            })
        })
        .collect()
}

fn combined_sources(
    compact: &[String],
    structured: &[String],
    reader: &mut InputReader,
) -> Result<Vec<Source>> {
    let mut sources = parse_source_args(compact)?;
    sources.extend(parse_source_json_args(structured, reader)?);
    Ok(sources)
}

fn parse_source_json_args(args: &[String], reader: &mut InputReader) -> Result<Vec<Source>> {
    use okf_core::error::OkfError;
    args.iter()
        .map(|raw| {
            let content = reader.read(raw)?;
            let value: yaml_serde::Value = yaml_serde::from_str(&content)
                .map_err(|e| OkfError::Usage(format!("invalid --add-source-json: {e}")))?;
            let source = Source::from_value(&value).ok_or_else(|| {
                OkfError::Usage("--add-source-json must be a source mapping".to_string())
            })?;
            if source.resource.trim().is_empty() {
                return Err(OkfError::Usage(
                    "--add-source-json requires non-empty resource".to_string(),
                ));
            }
            Ok(source)
        })
        .collect()
}

/// Parse a `--remove-source` selector. A bare value matches every source with that resource;
/// the structured form can additionally restrict the match to one source kind.
fn parse_source_selector_args(args: &[String]) -> Result<Vec<SourceSelector>> {
    use okf_core::error::OkfError;
    args.iter()
        .map(|arg| {
            if !arg.contains('=') {
                let resource = arg.trim();
                if resource.is_empty() {
                    return Err(OkfError::Usage(
                        "--remove-source requires a non-empty resource".to_string(),
                    ));
                }
                return Ok(SourceSelector {
                    resource: resource.to_string(),
                    kind: None,
                });
            }

            let mut resource = None;
            let mut kind = None;
            for part in arg.split(',') {
                let (key, value) = part.split_once('=').ok_or_else(|| {
                    OkfError::Usage(format!(
                        "invalid --remove-source {arg:?}: expected resource=<value>[,kind=<value>]"
                    ))
                })?;
                match key.trim() {
                    "resource" if !value.trim().is_empty() => {
                        resource = Some(value.trim().to_string());
                    }
                    "kind" if !value.trim().is_empty() => {
                        kind = Some(SourceKind::from_kind_str(value.trim()));
                    }
                    other => {
                        return Err(OkfError::Usage(format!(
                            "invalid --remove-source key {other:?}: expected resource and optional kind"
                        )))
                    }
                }
            }
            Ok(SourceSelector {
                resource: resource.ok_or_else(|| {
                    OkfError::Usage("--remove-source requires resource=<value>".to_string())
                })?,
                kind,
            })
        })
        .collect()
}

/// Chunk a `num_args = 2` section flag (`<heading> <text>` pairs) into `(heading, text)`,
/// resolving each text through `@file`/`-`/literal.
fn section_pairs(
    flat: &[String],
    stdin_cache: &mut Option<String>,
) -> Result<Vec<(String, String)>> {
    let mut out = Vec::with_capacity(flat.len() / 2);
    for pair in flat.chunks(2) {
        // clap enforces num_args = 2, so every chunk has exactly two elements.
        let text = resolve_text(&pair[1], stdin_cache)?;
        out.push((pair[0].clone(), text));
    }
    Ok(out)
}

/// Chunk flat pairs supplied by repeatable two-value flags.
fn string_pairs(flat: &[String]) -> Vec<(String, String)> {
    flat.as_chunks::<2>()
        .0
        .iter()
        .map(|pair| (pair[0].clone(), pair[1].clone()))
        .collect()
}

/// Resolve an optional body-text arg through the content resolver.
fn resolve_opt(arg: &Option<String>, stdin_cache: &mut Option<String>) -> Result<Option<String>> {
    match arg {
        Some(raw) => Ok(Some(resolve_text(raw, stdin_cache)?)),
        None => Ok(None),
    }
}

/// Resolve document text: `@path` reads a file, `-` reads stdin (once, cached), anything else
/// is literal. A literal `@`/`-` can be escaped by prefixing another `@` (e.g. `@@`).
fn resolve_text(raw: &str, stdin_cache: &mut Option<String>) -> Result<String> {
    use okf_core::error::OkfError;
    if raw == "-" {
        if let Some(cached) = stdin_cache {
            return Ok(cached.clone());
        }
        let mut buf = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut buf)
            .map_err(|e| OkfError::io_with(format!("reading stdin: {e}"), e))?;
        // One copy is kept so a later `-` argument can reuse the already-consumed stdin.
        *stdin_cache = Some(buf.clone());
        return Ok(buf);
    }
    if let Some(path) = raw.strip_prefix('@') {
        if let Some(escaped) = path.strip_prefix('@') {
            return Ok(format!("@{escaped}")); // `@@foo` → literal `@foo`
        }
        return std::fs::read_to_string(path)
            .map_err(|e| OkfError::Environment(format!("cannot read {path}: {e}")));
    }
    Ok(raw.to_string())
}

/// Render one applied change as a `--json` object.
fn change_json(c: &EditChange) -> serde_json::Value {
    match c {
        EditChange::Structured => json!({"op": "structured"}),
        EditChange::Set { key, existed } => json!({"op": "set", "key": key, "existed": existed}),
        EditChange::Unset { key, existed } => {
            json!({"op": "unset", "key": key, "existed": existed})
        }
        EditChange::Add { key, added } => json!({"op": "add", "key": key, "added": added}),
        EditChange::Remove { key, removed } => {
            json!({"op": "remove", "key": key, "removed": removed})
        }
        EditChange::SetBody => json!({"op": "set-body"}),
        EditChange::AppendBody => json!({"op": "append-body"}),
        EditChange::ReplaceText { old, new, count } => {
            json!({"op": "replace", "old": old, "new": new, "count": count})
        }
        EditChange::ClearBody => json!({"op": "clear-body"}),
        EditChange::SetSection { heading } => json!({"op": "set-section", "heading": heading}),
        EditChange::AppendSection { heading } => {
            json!({"op": "append-section", "heading": heading})
        }
        EditChange::RemoveSection { heading } => {
            json!({"op": "remove-section", "heading": heading})
        }
        EditChange::RenameSection { from, to } => {
            json!({"op": "rename-section", "from": from, "to": to})
        }
        EditChange::InvalidateVerification { removed } => {
            json!({"op": "invalidate-verification", "removed": removed})
        }
    }
}

/// `okf mv <old> <new> [bundle]`.
pub fn run_mv(args: &MvArgs, json: bool) -> Result<i32> {
    let _gate = args
        .require_ontology_gate
        .then(okf_core::mutate::transaction::strengthen_ontology_gate);
    let root = resolve_bundle(args.bundle.as_deref())?;
    let (_, ontology) = load_for(&root)?;
    let r = mv_with_ontology(&root, &args.old, &args.new, ontology.as_ref())?;
    if json {
        let rewritten: Vec<_> = r.rewritten.iter().map(|c| c.0.clone()).collect();
        output::print_line(&json!({
            "kind": "change",
            "op": "mv",
            "from": r.from.0,
            "to": r.to.0,
            "rewritten": rewritten,
        }))?;
    } else {
        output::print_text_line(format_args!(
            "moved {} -> {} ({} referrer(s) rewritten)",
            r.from.0,
            r.to.0,
            r.rewritten.len()
        ))?;
    }
    Ok(0)
}

/// `okf rm <concept> [bundle] [--force]`.
pub fn run_rm(args: &RmArgs, json: bool) -> Result<i32> {
    let _gate = args
        .require_ontology_gate
        .then(okf_core::mutate::transaction::strengthen_ontology_gate);
    let root = resolve_bundle(args.bundle.as_deref())?;
    let (_, ontology) = load_for(&root)?;
    let r = rm_with_ontology(&root, &args.concept, args.force, ontology.as_ref())?;
    if json {
        let dangling: Vec<_> = r.dangling_referrers.iter().map(|c| c.0.clone()).collect();
        output::print_line(&json!({
            "kind": "change",
            "op": "rm",
            "id": r.id.0,
            "removed": r.removed,
            "dangling_referrers": dangling,
        }))?;
    } else {
        output::print_text_line(format_args!("removed {}", r.id.0))?;
        if !r.dangling_referrers.is_empty() {
            eprintln!(
                "warning: {} referrer(s) now dangle",
                r.dangling_referrers.len()
            );
        }
    }
    Ok(0)
}

/// `okf verify <concept> [bundle] --by <actor>`.
pub fn run_verify(args: &VerifyArgs, json: bool) -> Result<i32> {
    let _gate = args
        .require_ontology_gate
        .then(okf_core::mutate::transaction::strengthen_ontology_gate);
    let root = resolve_bundle(args.bundle.as_deref())?;
    let clock = SystemClock;
    let r = verify(&root, &args.concept, &args.by, &clock)?;
    if json {
        output::print_line(&json!({
            "kind": "change",
            "op": "verify",
            "id": r.id.0,
            "actor": r.actor,
            "at": r.at,
        }))?;
    } else {
        output::print_text_line(format_args!(
            "verified {} by {} at {}",
            r.id.0, r.actor, r.at
        ))?;
    }
    Ok(0)
}

/// `okf refresh <concept> [bundle]`.
pub fn run_refresh(args: &RefreshArgs, json: bool) -> Result<i32> {
    let _gate = args
        .require_ontology_gate
        .then(okf_core::mutate::transaction::strengthen_ontology_gate);
    let root = resolve_bundle(args.bundle.as_deref())?;
    let fs = RealFs;
    let git = RealGit;
    let clock = SystemClock;
    let context = okf_core::bundle::context::current_context(Some(&root.to_string_lossy()), None)?;
    let scope = super::catalog::examination_scope();
    let engine = Engine::new(&root, &fs, &git, None).with_bundle_context(&context, &scope);
    let reject_skips = matches!(
        args.fail_on,
        Some(RefreshFailOn::Skipped | RefreshFailOn::Any)
    );
    let r = refresh_with_policy(&root, &args.concept, &engine, &clock, reject_skips)?;
    if json {
        let skipped: Vec<_> = r
            .skipped
            .iter()
            .map(|s| json!({"resource": s.resource, "reason": s.reason}))
            .collect();
        output::print_line(&json!({
            "kind": "change",
            "op": "refresh",
            "id": r.id.0,
            "updated": r.updated,
            "unchanged": r.unchanged,
            "skipped": skipped,
            "refreshed_at": r.refreshed_at,
        }))?;
    } else {
        output::print_text_line(format_args!(
            "refreshed {} ({} updated, {} unchanged, {} skipped)",
            r.id.0,
            r.updated.len(),
            r.unchanged.len(),
            r.skipped.len()
        ))?;
        for skipped in &r.skipped {
            eprintln!("  skipped {}: {}", skipped.resource, skipped.reason);
        }
    }
    let fail = match args.fail_on {
        None | Some(RefreshFailOn::Never) => false,
        Some(RefreshFailOn::Any | RefreshFailOn::Skipped) => !r.skipped.is_empty(),
    };
    Ok(if fail { 1 } else { 0 })
}
