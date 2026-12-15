//! Workspace automation. `cargo xtask <task>`.
//!
//! Tasks:
//!   docs            Regenerate the schema-derived docs (writes files).
//!   docs --check    Verify they are up to date; exit 1 if regeneration would change anything.
//!   skills          Validate skills/docs and execute example workflow scenarios.
//!   build [args…]   `cargo build [args…]`, then regenerate the docs.
//!   install         `cargo install --path crates/okf-cli --force`, then regenerate the docs.
//!
//! `build`/`install` exist because `okf schema` (the source the docs derive from) only exists
//! once the CLI is compiled — a `build.rs` cannot run the not-yet-built binary, and would
//! deadlock re-entering cargo. So the regenerate step is bolted onto the build/install commands
//! here instead: use `cargo xtask install` (not bare `cargo install`) to keep references current.
//!
//! "Schema-derived docs" = shared globals/record contracts in the knowledge bundle,
//! shared plugin command pages and record shapes, per-skill indexes
//! (`plugins/okf/skills/*/references/cli.md`), and the `## Arguments` section of every command
//! concept (`knowledge/commands/*.md`). All three surfaces are generated from
//! `okf schema --json`, so this is the single command that keeps them in lockstep with the CLI.
mod local_signing;

use serde_json::Value;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

const GROUP_ORDER: &[&str] = &["meta", "query", "check", "mutate", "render"];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let task = args.first().map(String::as_str);
    let check = args.iter().any(|a| a == "--check");
    let root = repo_root();
    if matches!(task, Some("build" | "install" | "docs")) && !check {
        let (destination, template) = feedback_template(&root);
        if std::fs::read_to_string(&destination).ok().as_ref() != Some(&template) {
            std::fs::write(destination, template)
                .expect("sync standalone CLI template before compilation");
        }
    }
    match task {
        Some("docs") => run_docs(check),
        Some("skills") => {
            run_skill_checks();
            run_docs(true);
            cargo(
                &root,
                &[
                    "test",
                    "-p",
                    "okf-cli",
                    "--test",
                    "skill_workflows",
                    "--",
                    "--nocapture",
                ],
            );
        }
        Some("build") => {
            let mut cargo_args = vec!["build"];
            cargo_args.extend(args[1..].iter().map(String::as_str));
            if local_signing::enabled() {
                or_exit(local_signing::build(&root, &cargo_args));
            } else {
                cargo(&root, &cargo_args);
            }
            run_docs(false);
        }
        Some("install") => {
            eprintln!(
                "BREAKING CHANGE: The 0.7 plugin requires stable CLI >=0.7.0, <0.8.0. Upgrade all shared-bundle readers before adopting manifest v2. See knowledge/reference/migrations/0.7.0.md."
            );
            if local_signing::enabled() {
                let install_root = local_signing::install_root(&root);
                cargo(
                    &root,
                    &[
                        "install",
                        "--locked",
                        "--path",
                        "crates/okf-cli",
                        "--force",
                        "--root",
                        install_root.to_str().expect("UTF-8 install root"),
                    ],
                );
                or_exit(local_signing::sign(&install_root.join("bin/okf")));
            } else {
                cargo(
                    &root,
                    &["install", "--locked", "--path", "crates/okf-cli", "--force"],
                );
            }
            run_docs(false);
        }
        _ => {
            eprintln!("usage: cargo xtask <docs [--check] | skills | build [args…] | install>");
            std::process::exit(2);
        }
    }
}

/// Report a failed task step and exit non-zero.
fn or_exit(result: Result<(), String>) {
    if let Err(message) = result {
        eprintln!("xtask: {message}");
        std::process::exit(1);
    }
}

/// Run a cargo subcommand from `root`, inheriting stdio; exit on failure.
fn cargo(root: &Path, args: &[&str]) {
    let status = Command::new(env!("CARGO"))
        .args(args)
        .current_dir(root)
        .status()
        .expect("spawn cargo");
    if !status.success() {
        std::process::exit(status.code().unwrap_or(1));
    }
}

fn feedback_template(root: &Path) -> (PathBuf, String) {
    (
        root.join("crates/okf-cli/templates/feedback.md"),
        std::fs::read_to_string(root.join("plugins/okf/skills/feedback/assets/template.md"))
            .expect("read canonical feedback template"),
    )
}

fn run_docs(check: bool) {
    let root = repo_root();
    let records = schema_records(&root);
    let scenarios = skill_scenarios();
    let header = records
        .iter()
        .find(|r| r["kind"] == "schema")
        .expect("schema header record");
    let commands: Vec<&Value> = records.iter().filter(|r| r["kind"] == "command").collect();

    // Collect (path, desired-content) for every generated artifact.
    let mut artifacts: Vec<(PathBuf, String)> = Vec::new();

    artifacts.push(feedback_template(&root));
    // The plugin ships shared command and record pages. Each skill indexes its workflow subset.
    let support = global_option_support(&commands);
    let contracts = shared_contracts(header, &support);
    let plugin_refs = root.join("plugins/okf/references");
    let manual_contracts =
        std::fs::read_to_string(root.join("knowledge/reference/command-contracts.md"))
            .expect("manual command contracts");
    let changeset_section = manual_contracts
        .split_once("## Preview and apply coordinated changes\n")
        .expect("changeset contract heading")
        .1
        .trim_start();
    let (input, operations) = changeset_section
        .split_once("\n\n")
        .expect("changeset input");
    let table = operations
        .lines()
        .take_while(|line| line.starts_with('|'))
        .collect::<Vec<_>>();
    assert!(table.len() > 2, "changeset operation table");
    artifacts.push((
        plugin_refs.join("changeset-input.md"),
        format!("# Changeset input\n\n{input}\n\n{}\n", table.join("\n")),
    ));
    let global_args = args_table(&serde_json::json!({"args": header["global_args"]}));
    artifacts.push((
        plugin_refs.join("globals.md"),
        format!("# Global CLI arguments\n\n{global_args}\n\n{support}\n[Bundle selection, scope, and completion](bundle-context.md)\n"),
    ));
    let shapes = header["output_records"]
        .as_object()
        .expect("record contracts");
    for (kind, shape) in shapes {
        artifacts.push((
            plugin_refs.join("records").join(format!("{kind}.md")),
            format!(
                "# {kind}\n\n```json\n{}\n```\n",
                serde_json::to_string_pretty(shape).unwrap()
            ),
        ));
    }
    artifacts.push((
        root.join("knowledge/reference/cli-contracts.md"),
        format!("---\ntype: Reference\naudience: user\ntitle: CLI globals and record contracts\ndescription: Generated global arguments and extension record shapes.\nsources:\n- resource: xtask/src/main.rs\n  kind: git-path\n- resource: crates/okf-cli/src/commands/schema.rs\n  kind: git-path\n---\n{contracts}"),
    ));
    for skill in skill_dirs(&root) {
        let name = skill
            .file_name()
            .and_then(|value| value.to_str())
            .expect("UTF-8 skill directory name");
        let selected = commands_for_skill(name, &scenarios, &commands)
            .unwrap_or_else(|error| panic!("{error}"));
        artifacts.push((
            skill.join("references/cli.md"),
            skill_index(name, &selected),
        ));
    }

    // 2. The `## Arguments` section of each command concept.
    for cmd in &commands {
        let stem = cmd["name"].as_str().unwrap().replace(' ', "-");
        let path = root.join("knowledge/commands").join(format!("{stem}.md"));
        assert!(path.exists(), "missing command concept for {stem}");
        let body = std::fs::read_to_string(&path).unwrap();
        let (frontmatter, prose) = body
            .strip_prefix("---\n")
            .and_then(|body| body.split_once("\n---\n"))
            .expect("command concept frontmatter");
        // These fields drive the manual's structured command queries, so they
        // must track the same schema as the visible argument reference.
        assert!(frontmatter.lines().any(|line| line.starts_with("group: ")));
        assert!(
            frontmatter
                .lines()
                .any(|line| line.starts_with("mutates: "))
        );
        let frontmatter = frontmatter
            .lines()
            .map(|line| {
                if line.starts_with("group: ") {
                    format!("group: {}", cmd["group"].as_str().expect("command group"))
                } else if line.starts_with("mutates: ") {
                    format!(
                        "mutates: {}",
                        cmd["mutates"].as_bool().expect("write capability")
                    )
                } else {
                    line.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        let body = format!("---\n{frontmatter}\n---\n{prose}");
        let name = cmd["name"].as_str().unwrap();
        let example = command_example(name);
        let mut card = format!(
            "# okf {name}\n\n{}\n\n```sh\nokf {name} {example}\n```\n\n",
            cmd["summary"].as_str().unwrap_or("")
        );
        let aliases = cmd["aliases"]
            .as_array()
            .expect("command aliases")
            .iter()
            .map(|alias| format!("`okf {}`", alias.as_str().unwrap()))
            .collect::<Vec<_>>();
        let mut arguments = args_table(cmd);
        if !aliases.is_empty() {
            let _ = write!(arguments, "\n\n**Aliases** {}", aliases.join(", "));
        }
        let _ = writeln!(card, "{arguments}\n");
        card.push_str("## JSON output\n\n");
        let stream = cmd["output"]["stream"].as_str().expect("record kinds");
        let record = |kind: &str| {
            if shapes.contains_key(kind) {
                format!("[{kind}](../records/{kind}.md)")
            } else {
                format!("`{kind}`")
            }
        };
        if name == "query" {
            card.push_str("| Query definition | Possible records |\n| --- | --- |\n");
            for (mode, payload) in [
                ("Version 2", "query-result"),
                ("Unversioned", "saved-query-summary"),
            ] {
                let _ = writeln!(card, "| {mode} | {} |", record(payload));
            }
            let related = stream
                .split(',')
                .filter(|kind| !matches!(*kind, "query-result" | "saved-query-summary"))
                .map(record)
                .collect::<Vec<_>>()
                .join(", ");
            let _ = writeln!(
                card,
                "\nDepending on the query and scope, the stream can also carry {related}."
            );
            card.push('\n');
        } else if let Some(modes) = cmd["output"]["stream_when"].as_object() {
            card.push_str("| Mode | Record |\n| --- | --- |\n");
            for (mode, kind) in modes {
                let _ = writeln!(card, "| `{mode}` | {} |", record(kind.as_str().unwrap()));
            }
            card.push('\n');
        } else {
            let kinds = stream.split(',').map(record).collect::<Vec<_>>().join(", ");
            let _ = writeln!(card, "{kinds}\n");
        }
        if !cmd["stream_contract"].is_null() {
            card.push_str("NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.\n\n");
        }
        if name == "ontology field-type update" {
            card.push_str("Read the [current field type](ontology-field-type-show.md). Copy its authored definition into `money-proposed.yaml`, preserve its base or extends and other constraints, then change the intended bound.\n\n");
        }
        let _ = writeln!(
            card,
            "[Global options and command support](../globals.md#options-for-{stem})\n\n{}",
            command_guidance(name)
        );
        if matches!(name, "artifact resolve" | "artifact show" | "doctor") {
            card.push_str("\n[Path bases and repository sources](../bundle-context.md#path-bases-and-repository-sources)\n");
        }
        artifacts.push((
            plugin_refs.join("commands").join(format!("{stem}.md")),
            card,
        ));
        let body = body.replace(
            "cli-contracts.md#global-arguments)",
            &format!("cli-contracts.md#options-for-{stem})"),
        );
        artifacts.push((path, replace_argument_table(&body, &arguments)));
    }

    // Generated bundle pages follow the same presentation policy as authored pages.
    // Normalize before comparing as well as writing, so regeneration and format agree.
    let knowledge = root.join("knowledge");
    let (effective, _) = okf_core::bundle::settings::load_for(&knowledge)
        .expect("load documentation bundle formatting settings");
    for (path, content) in &mut artifacts {
        if path.starts_with(&knowledge) {
            *content =
                okf_core::mutate::format::format_document(content, &effective.settings.formatting)
                    .unwrap_or_else(|error| panic!("format {}: {error}", path.display()));
        }
    }

    if check {
        let stale: Vec<&PathBuf> = artifacts
            .iter()
            .filter(|(p, want)| std::fs::read_to_string(p).ok().as_deref() != Some(want.as_str()))
            .map(|(p, _)| p)
            .collect();
        if stale.is_empty() {
            println!("docs: up to date ({} artifacts)", artifacts.len());
        } else {
            eprintln!(
                "docs: {} stale artifact(s); run `cargo xtask docs`:",
                stale.len()
            );
            for p in stale {
                eprintln!("  {}", rel(&root, p));
            }
            std::process::exit(1);
        }
    } else {
        for (path, content) in &artifacts {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).unwrap();
            }
            std::fs::write(path, content).unwrap();
        }
        println!("docs: wrote {} artifacts", artifacts.len());
    }
}

/// The workspace root (this crate lives at `<root>/xtask`).
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask has a parent")
        .to_path_buf()
}

fn rel(root: &Path, p: &Path) -> String {
    p.strip_prefix(root).unwrap_or(p).display().to_string()
}

/// The plugin skill directories that bundle the CLI reference (those containing a `SKILL.md`).
fn skill_dirs(root: &Path) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(root.join("plugins/okf/skills"))
        .expect("skills dir")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.join("SKILL.md").exists())
        .collect();
    dirs.sort();
    dirs
}

fn skill_scenarios() -> Value {
    serde_json::from_str(include_str!("../skill-scenarios.json"))
        .expect("valid skill scenario checklist JSON")
}

fn commands_for_skill<'a>(
    skill: &str,
    scenarios: &Value,
    commands: &[&'a Value],
) -> Result<Vec<&'a Value>, String> {
    let entry = scenarios
        .as_array()
        .and_then(|entries| entries.iter().find(|entry| entry["skill"] == skill))
        .ok_or_else(|| format!("{skill}: missing skill scenario checklist"))?;
    let names = entry["reference_commands"]
        .as_array()
        .ok_or_else(|| format!("{skill}: reference_commands must be an array"))?;
    let mut selected = Vec::new();
    let mut seen = Vec::new();
    for name in names {
        let name = name
            .as_str()
            .ok_or_else(|| format!("{skill}: reference command names must be strings"))?;
        if seen.contains(&name) {
            return Err(format!("{skill}: duplicate reference command `{name}`"));
        }
        seen.push(name);
        let command = commands
            .iter()
            .find(|command| command["name"] == name)
            .copied()
            .ok_or_else(|| format!("{skill}: unknown reference command `{name}`"))?;
        selected.push(command);
    }
    if selected.is_empty() {
        return Err(format!("{skill}: reference_commands must not be empty"));
    }
    Ok(selected)
}

/// Run `okf schema --json` and parse the NDJSON stream.
fn schema_records(root: &Path) -> Vec<Value> {
    let out = Command::new(env!("CARGO"))
        .args([
            "run", "-q", "-p", "okf-cli", "--bin", "okf", "--", "schema", "--json",
        ])
        .current_dir(root)
        .output()
        .expect("run okf schema");
    if !out.status.success() {
        eprintln!("{}", String::from_utf8_lossy(&out.stderr));
        std::process::exit(1);
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let mut record: Value = serde_json::from_str(l).expect("valid NDJSON from okf schema");
            // Keep generated ordering stable across serde_json feature unification.
            record.sort_all_objects();
            record
        })
        .collect()
}

// ---- rendering (mirrors the argument tables in the command concepts) ----

fn flag_display(a: &Value) -> String {
    let name = a["name"].as_str().unwrap();
    if a["kind"] == "positional" {
        return format!("`<{name}>`");
    }
    let flag = format!("--{}", name.replace('_', "-"));
    let vns: Vec<&str> = a["value_names"]
        .as_array()
        .map(|v| v.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    if !vns.is_empty() {
        let parts: Vec<String> = vns.iter().map(|v| format!("<{v}>")).collect();
        return format!("`{flag} {}`", parts.join(" "));
    }
    if a["type"] == "bool" {
        format!("`{flag}`")
    } else {
        format!("`{flag} <value>`")
    }
}

fn arg_type(a: &Value) -> String {
    if a["kind"] == "positional" {
        "positional".into()
    } else {
        match a["type"].as_str() {
            Some("list<string>") => "repeatable text".into(),
            Some("bool") => "flag".into(),
            Some(other) => other.into(),
            None => "string".into(),
        }
    }
}

fn arg_desc(a: &Value) -> String {
    let mut d = a["help"].as_str().unwrap_or("").trim().to_string();
    if let Some(choices) = a["possible_values"].as_array() {
        let values = choices.iter().filter_map(Value::as_str).collect::<Vec<_>>();
        let words = d
            .split(|ch: char| !ch.is_alphanumeric() && ch != '-')
            .collect::<Vec<_>>();
        if values.iter().any(|value| !words.contains(value)) {
            let choices = values
                .iter()
                .map(|value| format!("`{value}`"))
                .collect::<Vec<_>>()
                .join(", ");
            let _ = write!(d, ". Choices: {choices}");
        }
    }
    let default = match &a["default"] {
        Value::String(value) if !value.is_empty() => Some(value.clone()),
        Value::Number(value) => Some(value.to_string()),
        Value::Bool(true) => Some("true".to_owned()),
        Value::Array(values) if !values.is_empty() => Some(
            values
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(","),
        ),
        _ => None,
    };
    if let Some(default) = default {
        let _ = write!(d, " (default: `{default}`)");
    }
    if d.is_empty() { "—".into() } else { d }
}

fn args_table(cmd: &Value) -> String {
    let mut args = cmd["args"].as_array().cloned().unwrap_or_default();
    if matches!(cmd["name"].as_str(), Some("list" | "search")) {
        args.sort_by_key(|arg| {
            let name = arg["name"].as_str().unwrap();
            if name.starts_with("expand")
                || matches!(name, "target-field" | "max-related" | "max-edges")
            {
                3
            } else if matches!(name, "preset" | "clear-filter") {
                2
            } else if arg["kind"] == "positional" {
                0
            } else {
                1
            }
        });
    }
    if cmd["name"] == "ontology add" {
        args.retain(|arg| {
            !matches!(
                arg["name"].as_str(),
                Some("remove-field" | "remove-ref" | "remove-relationship")
            )
        });
    }
    if args.is_empty() {
        return "_No arguments._".into();
    }
    let mut rows = vec![
        "| Argument | Type | Required | Description |".to_string(),
        "|----------|------|----------|-------------|".to_string(),
    ];
    for a in &args {
        let req = if a["required"].as_bool().unwrap_or(false) {
            "yes"
        } else {
            "no"
        };
        rows.push(format!(
            "| {} | {} | {} | {} |",
            flag_display(a),
            arg_type(a),
            req,
            arg_desc(a).replace('|', "\\|")
        ));
    }
    rows.join("\n")
}

fn global_option_support(commands: &[&Value]) -> String {
    let mut groups = std::collections::BTreeMap::<Vec<String>, Vec<String>>::new();
    for cmd in commands {
        let options = cmd["supported_globals"]
            .as_object()
            .expect("command globals")
            .iter()
            .filter(|(_, enabled)| enabled.as_bool() == Some(true))
            .map(|(name, _)| format!("`--{name}`"))
            .collect();
        groups
            .entry(options)
            .or_default()
            .push(cmd["name"].as_str().unwrap().to_owned());
    }
    let mut out = String::from(
        "### Command support\n\nCommands in the same row accept the same global options.\n\n| Commands | Accepted global options |\n| --- | --- |\n",
    );
    for (options, mut names) in groups {
        names.sort();
        let labels = names
            .iter()
            .map(|name| {
                let stem = name.replace(' ', "-");
                format!("<a id=\"options-for-{stem}\"></a>`{name}`")
            })
            .collect::<Vec<_>>();
        let _ = writeln!(out, "| {} | {} |", labels.join(", "), options.join(", "));
    }
    out
}

fn shared_contracts(header: &Value, support: &str) -> String {
    let mut out = format!(
        "# CLI globals and record contracts\n\nGenerated from `okf schema` for CLI {}. See the [command index](../commands/index.md) for individual arguments and [command contracts](command-contracts.md) for shared behavior.\n\n",
        header["tool_version"].as_str().unwrap()
    );
    out.push_str(
        "Commands with a human form accept global `--json` for NDJSON; `schema` is always \
         NDJSON. Most bundle-aware commands take an optional trailing `bundle` path or a separate \
         `--bundle-id` selector; `format` uses `--bundle <path>` and an optional concept ID positional. Selection uses explicit path or ID, `$OKF_BUNDLE` (path), registered containing bundle, configured \
         default, sole catalog entry, then uncataloged cwd. Catalog registration alone does not \
         extend examination scope. Meta commands have no bundle, and `source-scan` takes an \
         explicit arbitrary directory.\n\n\
         Exit codes: 0 means success under the selected failure threshold, not necessarily no \
         findings; 1 means findings or an unsuccessful resolution; 2 means usage errors; \
         3 means environment/I/O/YAML errors; 4 means an internal error. Inspect findings even with \
         `--fail-on never`. NDJSON is one record per line, not a JSON array. \
         Except for `schema` and `version`, parsed JSON commands begin with `operation-start` and normally end with `operation-complete`; \
         require the terminal record and check the actual exit before accepting a complete result. \
         A successful bounded read may still report partial examination or matching. Preview and \
         dry-run operations do not publish authored content but may create coordination state.\n\n",
    );

    out.push_str("## Global arguments\n\n");
    out.push_str(&args_table(
        &serde_json::json!({"args": header["global_args"]}),
    ));
    out.push_str("\n\n");
    out.push_str(support);
    out.push('\n');
    if let Some(contracts) = header["output_records"].as_object() {
        out.push_str("## Extension record contracts\n\nFind the record kind in the command’s JSON output, then look up its fields below. Run `okf schema` to read the complete machine-readable dictionary.\n");
        for (kind, fields) in contracts {
            let shape = serde_json::to_string_pretty(fields).unwrap();
            let _ = writeln!(out, "\n### {kind}\n\n```json\n{shape}\n```");
        }
    }
    out
}

fn skill_index(skill: &str, commands: &[&Value]) -> String {
    let mut out = format!("# {skill} command index\n");
    for group in GROUP_ORDER {
        let mut selected = commands.iter().filter(|c| c["group"] == *group).peekable();
        if selected.peek().is_none() {
            continue;
        }
        let _ = writeln!(out, "\n## {group}\n");
        for cmd in selected {
            let name = cmd["name"].as_str().unwrap();
            let _ = writeln!(
                out,
                "- [{name}](../../../references/commands/{}.md)",
                name.replace(' ', "-")
            );
        }
    }
    out
}

fn command_example(name: &str) -> &'static str {
    match name {
        "ontology add" => "Invoice knowledge --field 'stage:enum:draft|paid' --dry-run",
        "ontology field-type add" => "money knowledge --from '{base: int, min: 0}' --dry-run",
        "ontology field-type update" => {
            "money knowledge --from money-proposed.yaml --dry-run --check-dependent-bundles"
        }
        "ontology update" => "Invoice knowledge --field 'paid:bool' --dry-run",
        "ontology remove" => "Invoice knowledge --dry-run",
        "ontology show" => "Invoice knowledge --json",
        "ontology field-type show" => "money knowledge --json",
        "ontology field-type remove" => "money knowledge --dry-run",
        "ontology apply" => {
            "knowledge --from '{field_types: {money: {base: int, min: 0}}, concepts: {Invoice: {fields: {total: {type: money}}}}}' --dry-run"
        }
        "query" => "triage-notes features/export --bundle-id acme.product --project owner --json",
        "read" => {
            "knowledge --from '{request_version: 1, reads: [{key: review, id: /policies/review, body: true}]}' --json"
        }
        "render" => "--from @result.ndjson --format md",
        "show" => "policies/review knowledge --lines 1:5 --json",
        "search" => {
            "--bundle-id acme.a --scope-bundle acme.b --type Policy --sort id --full-scan --limit 10 --json"
        }
        "list" => "knowledge --limit 10 --json",
        "learn draft" => "feature-request",
        "learn export" => "draft-AbCd12.md --output feedback.md",
        "learn enable" | "learn disable" | "learn purge" | "learn status" | "learn report" => {
            "--json"
        }
        "catalog" | "version" | "schema" => "--json",
        "catalog sync" => "--check",
        "catalog update" => "--plan update-plan.json",
        "artifact put" => "references/schema.json @schema.json knowledge --create-only",
        "artifact show" | "artifact resolve" => "references/schema.json knowledge",
        "bundle resource show" => ".okf-bundle/workflows/check-documentation.md knowledge",
        "bundle context" => "knowledge --settings-detail compact --json",
        "init" => "knowledge --title 'Product knowledge'",
        "format" => "--bundle knowledge --check",
        "links" | "backlinks" | "refresh" => "policies/review knowledge",
        "resolve" => "review.md knowledge --from policies/index",
        "verify" => "policies/review knowledge --by human:reviewer",
        "source-scan" => "src",
        "affected" => "knowledge --changed policies/review",
        "diff" => "HEAD knowledge",
        "computation check" => "computations/monthly-total knowledge --json",
        "transfer validate" | "transfer status" | "transfer recover" => "transfer.yaml",
        "transfer plan" => "transfer.yaml --output plan.json",
        "transfer apply" => "plan.json --expect REVIEWED_DIGEST",
        "changeset plan" => "knowledge --from @changes.yaml",
        "changeset apply" => "knowledge --from @changes.yaml --dry-run",
        "add" => "policies/review knowledge --type Policy --title Review --dry-run",
        "edit" => "policies/review knowledge --set 'title=Review' --dry-run",
        "mv" => "policies/old policies/review knowledge",
        "rm" => "policies/obsolete knowledge",
        "validate" => "knowledge --profile bundle",
        "docs" => "knowledge --format md",
        "graph"
        | "stats"
        | "scan"
        | "lint"
        | "doctor"
        | "stale"
        | "browse"
        | "bundle select"
        | "bundle validate"
        | "bundle resource list"
        | "changeset digest"
        | "changeset recover"
        | "artifact list"
        | "ontology list"
        | "ontology field-type list" => "knowledge",
        _ => panic!("missing command example for {name}"),
    }
}

/// Curated usage semantics alongside schema-derived arguments. Keep these notes focused on
/// observable behavior that cannot be inferred from the argument table.
fn command_guidance(name: &str) -> &'static str {
    match name {
        "read" => {
            "Each request has a unique key and selects a body, a full heading-title path, metadata fields, or text plus metadata. Repeated selectors share passage bytes and retain their distinct outcomes. Named bundles must be in scope. Load guidance for both read and show. Preserve the result and trailer when a required row fails."
        }
        "render" => {
            "Provide a complete stream v2 acquisition from read or query. The artifact preserves the original evaluation outcome. Successful rendering can include unresolved or failed requirements. Original bundles and ambient configuration are unused."
        }
        "learn enable" => {
            "Type enable at the terminal prompt to begin counting qualifying outcomes across checkouts."
        }
        "learn disable" => "Disabling collection preserves existing aggregates and drafts.",
        "learn purge" => {
            "Purge removes managed drafts and counts. Copies previously exported to user-selected destinations remain there."
        }
        "learn status" => {
            "The directory is per OS user. Status works before the first draft or opt-in."
        }
        "learn report" => {
            "Each row counts affected invocations within a command family and CLI version. Contention can cause a missed sample."
        }
        "learn draft" => {
            "Choose a feedback kind even when collection is off. Use invented data and exclude actual identifiers and usage counts."
        }
        "learn export" => {
            "Preview the complete text and destination first. Pass the returned digest only after review. The destination must be a new file."
        }
        "bundle select" => {
            "Resolve an existing bundle root and its identity/access policy without reading transactional bundle contents. \
            Selection remains available with a pending recovery journal. Retain the returned token and pass it with \
            --selection (or @file) to subsequent operations, including changeset recover, after acquiring any caller-owned root lock. \
            The receipt binds the original selection context across working directories and rejects changed selection inputs. \
            It is a freshness check, not an authorization credential, content baseline, or global filesystem lock. \
            Load normal bundle context after recovery and retain --expect for guarded changeset publication."
        }
        "bundle context" => {
            "## Load instructions\n\nBatch known operations in the initial request to load global and mandatory scoped instructions together. \
            Within each bundle, a shared instruction file is delivered once. Later records carry content=shared and instructions_ref identifying the earlier record by kind and id. Each record retains its own instruction_role. Reference-tier rules expand with --rule; --all and historical context are inspection only.\n\n\
            ## Choose a representation\n\n--format agent delivers concise rules, workflow resources and declared outputs, labels inspected bodies, lists available rules and workflows, and reports scope completion. Agent and compact context include definitions from the selected workflows' uses_queries lists. --operation query includes every saved query. For structured compact settings, replace --format agent with --settings-detail compact --json. Use full JSON for workflow input schemas, including enum choices. Run --check-token separately. \
            --settings-detail compact explicitly projects settings; full JSON remains the default. --stats reports delivered instruction bytes.\n\n\
            ## Check a receipt\n\n--token emits a stateless receipt after delivery; pass it with --context (or @file) on covered commands, or check with --check-token. \
            A stale supplied token fails before execution; tokens are optional and are not authorization or concept-content guards. \
            Context digest version 2 covers loaded instructions and selected workflow resources as well as settings, ontology and snapshot identity.\n\n\
            ## Recovery\n\nIncidental guidance never replaces pre-action loading. Use bundle select to discover and bind a recovery root \
            while a pending transaction prevents normal context reads."
        }
        "bundle validate" => {
            "Validate the optional manifest's structure and supported schema without treating prose instructions as executable checks. \
            Manifest validation is distinct from core concept conformance and bundle-profile knowledge validation."
        }
        "bundle resource list" | "bundle resource show" => {
            "Support files are excluded from ordinary knowledge discovery. \
            Explicit inspection is bounded, preserves containment, and never executes scripts or treats support Markdown as concepts."
        }
        "catalog sync" => {
            "Materialize exact accepted revisions only; a missing lock does not authorize resolving a moving branch. \
            --check is offline and cannot prove upstream reachability. Sync does not refresh fingerprints or execute upstream procedures."
        }
        "catalog update" => {
            "Planning obtains and reports an exact candidate without accepting it. Apply rechecks plan inputs and accepts that reviewed commit \
            without re-resolving the upstream ref. Dependency update scope and consumer impact scope are distinct. \
            Incomplete-impact acceptance never overrides compatibility, integrity, or stale-input failures."
        }
        "transfer validate" => {
            "Check source selection and destination mappings. Validation can succeed even when conflicts block a transfer. Check [status](transfer-status.md) before planning."
        }
        "transfer status" => {
            "Compare current sources and destinations with the private ledger. Inspect blocked and each item even on exit 0. A status digest cannot authorize apply."
        }
        "transfer plan" => {
            "Keep the plan private. Check blocked even on exit 0. For synthesize items, supply a JSON file with --candidates and save a new plan. Review the final diff before [applying](transfer-apply.md)."
        }
        "transfer apply" => {
            "This writes whole destination concepts and updates the private ledger. Replace REVIEWED_DIGEST with digest from the accepted [plan](transfer-plan.md). Keep any candidates file unchanged. After interruption use [transfer recover](transfer-recover.md)."
        }
        "transfer recover" => {
            "Use the original specification after an interrupted [apply](transfer-apply.md). Recovery can roll back destination files or complete the ledger update. Preserve pending state if recovery reports a conflict."
        }
        "changeset plan" => {
            "Preview the [change document](../changeset-input.md) and inspect its per-file changes. Save the base digest for `changeset apply --expect` with the same document and scope."
        }
        "changeset apply" => {
            "Pass the reviewed [change document](../changeset-input.md) and scope with `--expect` set to the plan digest. Use `--dry-run` to preview the per-file changes. Applying publishes the validated changes. After interrupted publication, use [changeset recover](changeset-recover.md)."
        }
        "changeset digest" => {
            "Returns the baseline token without an operation document. Use the same `--scope-bundle` or `--catalog-scope` \
            as the later scoped plan/apply to cover its examined target inputs. The token does not establish ontology correctness \
            or approve an operation document; apply validates the proposed changes and rechecks its covered baseline."
        }
        "changeset recover" => {
            "Roll back an interrupted uncommitted publication, or finish cleanup of a committed one. \
            Recovery refuses an active publisher and refuses to overwrite intervening edits. \
            Preserve the journal if recovery reports a conflict; reconcile those files before retrying. \
            Use bundle select and --selection to bind the recovery root before acquiring a caller-owned mutex. \
            Recovery skips guidance; --guidance off is accepted, while full/summary and --context are rejected. \
            Reload normal context after recovery."
        }
        "mv" => {
            "Moves rewrite inline/reference-style Markdown, self-links, declared simple/nested references, and curated index/log links within the selected bundle. \
            File/text fingerprint sources retain bundle-root semantics; Git sources retain worktree-root semantics. \
            Destinations must be absent. The complete write set is prevalidated and journaled for rollback. \
            Use changeset plan/apply for coordinated moves, replacement, splits, or cleanup. Cross-bundle referrers are not rewritten."
        }
        "rm" => {
            "The backlink guard includes curated index/log navigation, declared structured references, and standard internal resources. \
            --force deliberately permits dangling references. For coordinated cleanup, remove references and records in one changeset."
        }
        "ontology field-type list" | "ontology field-type show" => {
            "Inspect authored reusable definitions and resolved inherited constraints. JSON includes both definition and effective fields."
        }
        "show" => {
            "## Document and metadata\n\nWithout `--json`, show includes the serialized frontmatter and full Markdown body. \
            Use `--section '[\"Operations\",\"Recovery\"]'` for a unique full heading path. Plain `show --json` returns metadata only: frontmatter plus `id`, `trust_tier`, \
            `effective_status`, `effective_generated_at`, `latest_verified_at`, and \
            `verification_current`. It does not include the body.\n\n## Headings and lines\n\n`--outline --json` returns \
            `headings` with `line`, `level`, and `text`; `--lines START:END --json` returns \
            `start`, actual `end`, and `lines` containing `line` and `text`. Line numbers refer \
            to the serialized document, including frontmatter, excluding the three-line display header. \
            `show -n` (or `--numbered`) prints the full document with these numbers and no header; \
            its JSON uses the same line-range record.\n\n## Body and coverage\n\n`show --body` prints only raw Markdown; \
            with `--json` it returns a body record containing `id` and `body`. An outline or selected slice \
            does not establish complete document-review coverage.\n\n## Identity and verification\n\nUnprojected `id` is the computed path; \
            an authored frontmatter `id` is preserved in `frontmatter_conflicts.id`. \
            `verification_current` compares a valid latest verification timestamp with the effective generation timestamp; \
            null means the comparison is unavailable, not necessarily that the concept has never been reviewed."
        }
        "list" => {
            "## Metadata\n\nJSON records contain frontmatter and computed lifecycle/trust metadata, not bodies. \
            Aggregate field occurrence counts only after checking scan completeness and output warnings.\n\n\
            ## Scan coverage\n\nThe default scan budget is 1,000 eligible documents across scope; --limit bounds output, \
            not scan work. For exhaustive inventory use a sufficient --scan-limit or deliberate \
            --full-scan, and aggregate metadata locally rather than loading all records into context. \
            Each offset invocation rescans; an incomplete scan has no authoritative continuation.\n\n\
            ## Projection and delivery\n\nUnprojected `id` is the computed path and `frontmatter_conflicts.id` preserves an authored ID; \
            `--project '$id' --project id` selects these separately in projection records. \
            Machine consumers can pass `--guidance off` or configure `guidance.display.json: off`; \
            require both supported operation envelopes and successful process exit, not just a valid trailer when present."
        }
        "search" => {
            "## Choose filters\n\nThe positional argument is the bundle, never query text. Text requires `--text`; \
            structured filters work without it. No filters means inventory. Text-search JSON \
            adds `search.score` and bounded `search.matches` to metadata records, not full bodies. \
            Structured-only search has no text-match evidence. `--in title,description` narrows \
            the default fields; adding `frontmatter` broadens them.\n\n## Read and paginate results\n\nEmpty results exit successfully \
            and establish only that this query found no matches. Check query-summary and warning records: \
            after a complete scan, repeat with the returned `next_offset` while `has_more` is true. Keep scope, filters, sort, revisions and interpretation consistent across pages. Incomplete scans cannot establish absence, exact totals, or globally ordered pages. \
            --limit does not reduce scan work; offset requests rescan without shared query caches.\n\n\
            ## Interpret relationships and facets\n\nSeparate nested filters may match different list records; inspect concrete occurrences \
            before attributing their combined conditions to one relationship. Expansion completeness \
            and facet truncation are independent of primary scan completeness."
        }
        "artifact list" => {
            "The positional path selects a bundle root relative to the current directory. \
            To filter within the selected bundle, use `--directory contracts/x`; printed paths remain \
            relative to the bundle root. Use `--directory .` to inventory bundle content outside the root support namespace and \
            `--exclude-concepts` to retain only opaque artifacts and reserved files."
        }
        "artifact put" => {
            "Write bytes from `@file` to a bundle-relative opaque or reserved artifact. \
            The default (and `--create-only`) refuses an existing destination; `--replace` permits \
            replacement. Parent directories are created as needed. Concept and configuration files \
            are protected, and paths must remain inside the bundle. Recorded source fingerprints \
            are preserved so `stale` detects changes; review citing concepts before `refresh`."
        }
        "stale" => {
            "Sources with fingerprint kinds but no recorded fingerprint are reported as \
            `unrecorded`; unreadable sources are reported even without a baseline. Standard sources \
            without a fingerprint kind are provenance only. Use `--fail-on any` for a failing exit status \
            when findings exist. `validate` checks conformance, not source health."
        }
        "lint" => {
            "## Source health\n\nFor sources with a fingerprint kind, `source-unrecorded` warns when no baseline exists. \
            `source-missing` errors when file, line-range, or markdown-heading sources cannot be \
            fingerprinted, even without a baseline. These source-health rules skip URL fetching and Git fingerprint checks. \
            Configure `source_unrecorded: off` (or `info`, `warn`, `error`; default `warn`) under \
            `settings.lint` in `okf-bundle.yaml`. Legacy TOML bundle settings remain compatibility input. \
            Disabling this rule leaves `source-missing` and `stale` checks active.\n\n\
            ## Rule severities\n\nMost lint rules accept `off`, `info`, `warn`, or `error`. Defaults: `broken_link` \
            and `source_missing` are `error`; `missing_title`, `spec_v02` (finding rule `okf-v02`), \
            `ontology_violation`, `source_unrecorded`, `invalid_reference`, and `index_coverage` are `warn`; \
            `missing_description` and `orphan` are `info`. Omitted settings keep these defaults. \
            `off` suppresses the selected lint rule only; validation and stale checks remain independent.\n\n\
            ## Optional checks and limits\n\n`index_exclude` controls index coverage exclusions and `finding_budget` limits ontology \
            findings (positive, default 1,000 per concept). \
            `heading_reference` defaults to `off`. In manifest v2, set it to `warn` or `error` to check heading references. \
            The size rules `body_max_lines`, `frontmatter_max_lines`, and `max_line_length` default to `off` \
            and each requires its corresponding positive `_limit` when enabled. CI can select a partial \
            YAML `settings.lint` mapping with `OKF_SETTINGS_OVERRIDES`. \
            Ontology lint reports incompatible top-level `status` declarations once per type, even in empty bundles.\n\n\
            ## CI baselines\n\nUse `--fail-on warn` to fail on warnings as well as errors. With `--baseline` or `--baseline-ref`, \
            that threshold applies to introduced or worsened findings. `--write-baseline` captures all enabled severities."
        }
        "doctor" => {
            "Inspect migration findings without changing files by default. \
            --selection is incompatible with --migrate-config and --migration-apply because configuration migration \
            has its own targets and guards. Catalog-aware source checks require \
            explicit `--scope-bundle` or `--catalog-scope` for other registered bundles.\n\n\
            `--normalize-relative-links` explicitly chooses current document-relative semantics for bare body links \
            and previews exact mappings and diffs; add `--yes` to publish, while `--dry-run` always previews. \
            It does not infer original author intent and is separate from `--fix-safe`. Only checked existing local \
            targets are normalized; missing, blocked, and unrecognized or ambiguous destination syntax remain for review. \
            Destination-only rewrites preserve frontmatter, source entries, labels, titles, and query/fragment suffixes. \
            Normalization is published before any requested safe repairs, in a separate transaction; the two are not \
            one atomic operation. Review completion evidence if later checks or repairs fail."
        }
        "artifact resolve" => {
            "## Resolution result\n\nUse the same `--from` when reading the resolved resource with `artifact show`.\n\n\
             | JSON field | Meaning |\n| --- | --- |\n\
             | `artifact_kind` | Classification: concept, artifact, reserved, support, external, scope, missing, or blocked. |\n\
             | `path` | Resolved location, when available. |\n\
             | `exists`, `size` | Availability and size, when known. |\n\
             | `message` | Explanation of the resolution outcome. |\n\n\
             Missing or blocked targets return exit 1. A scope descriptor records provenance."
        }
        "artifact show" => {
            "For document-relative paths, pass the same `--from` used during resolution. \
            For bundle-root-relative file/line-range/markdown-heading source resources, omit `--from`; \
            this generic reader does not infer the source kind. \
            JSON includes `text`, `binary`, `truncated`, `size`, `sha256`, and `path`. Binary files \
            provide metadata only. Inspect `truncated` before treating a read as complete; human \
            output alone does not expose this flag. Use bounded line windows and a sufficient byte \
            budget for the needed range; do not infer absence from a truncated result. Use `show` \
            for concepts and this command for opaque or reserved files.\n\n\
            Local artifact reads remain inside the resolved target bundle and requested examination scope. For an HTTP(S) URL, \
            `--fetch` requires a network-enabled build and authorization covering that source. \
            A user request to inspect a named source can supply that authorization; no separate \
            OKF policy file is specified by this command. If unavailable, use an authorized external \
            retrieval tool or report the evidence gap. Do not send ambient credentials. \
            Reading computation, executor, or attester code never authorizes execution."
        }
        "docs" => {
            "`--format index` writes indexes throughout the bundle, replacing their bodies; \
            it does not merge curated prose. Use it only when all affected index bodies are generated \
            or replacement is already authorized. Preserve curated indexes and edit only necessary \
            links otherwise. Validate after writes. Other formats emit output rather than updating \
            indexes; the default is `md`."
        }
        "ontology add" | "ontology update" => {
            "## Field declarations\n\nBuilt-in field types: `string`, `text`, `int`, `bool`, \
            `date`, `datetime`, `uri`, `enum`, `list`, `object`; custom type names must resolve in \
            the existing sidecar's `field_types`.\n\n## Reference declarations\n\nReference cardinalities are `0..1` (optional one), \
            `1..1` (exactly one), `0..n` (optional many), and `1..n` (at least one). For example, \
            `--field \"stage:enum:draft|active\"` declares choices and \
            `--ref \"depends_on:Service:0..n\"` permits zero or more Service links. Observed \
            presence alone does not justify a required rule.\n\n## Update declarations\n\nStructured `--field-yaml`, `--ref-yaml`, \
            and `--relationship-yaml` inputs replace complete named declarations. `--from` merges \
            supplied declarations, retaining omitted ones; overlaps with flags fail. `--remove-relationship` \
            deletes a named rule. YAML inputs accept inline values, `@file`, or `-`; JSON syntax works. \
            Preview with `--dry-run`. These are advisory local rules, not conformance requirements."
        }
        "ontology field-type add" | "ontology field-type update" | "ontology field-type remove" => {
            "Reusable field types are ontology-wide definitions. Add/update `--from` accepts a whole \
            definition; update replaces it completely. Inspect consumers before removal or tightening. \
            `--dry-run` validates the proposed ontology without publishing the sidecar; coordination state may be created."
        }
        "ontology apply" => {
            "`--from` accepts a change document (inline or `@ontology-changes.yaml`). Omit the sidecar version header. Supply `field_types` and `concepts` maps, merging named \
            declarations and preserving omitted ones. Top-level `remove` has `field_types` and \
            `concepts` lists; per-concept `remove` has `fields`, `references`, and `relationships` \
            lists. Conflicting operations fail. The complete result validates before a single write. \
            Use `--dry-run` for a preview; null and omission do not request deletion."
        }
        "add" => {
            "## Create the concept\n\nCreation scaffolds a concept; `--body @file` supplies Markdown in the same write \
            (literal text and `-` for stdin also work). `--set-yaml key=value` sets structured YAML/JSON \
            values, with `@file` or `-` input; `--set-path path=value` sets an object property and creates \
            missing maps. Existing `--set` remains literal/scalar. `--dry-run` previews without writes. \
            Input failures leave no skeleton concept.\n\n\
            ## Generation history\n\n`--generated-by` records the supplied actor and the CLI's current timestamp. Do not \
            invent a historical generation time or actor.\n\n## Attested Computations\n\nFor a requested computation only, \
            `--attested --runtime <runtime>` selects exact `Attested Computation`; declare actual \
            parameters with repeatable `--parameter name:type:required` (omit `:required` when optional). \
            Choose `--computation <resource>` or `--inline-computation @file`, then add reviewed \
            executor/receipt/attester fields as needed. These describe a contract and authorize no execution."
        }
        "format" => {
            "Presentation-only formatting preserves verification and generation metadata. \
            `--check` does not publish and exits 1 for formatting drift; `--dry-run` previews the diff. \
            Omit the concept ID for the whole selected bundle. YAML uses `settings.formatting.yaml` \
            (readable by default, target width 100; legacy retains the previous serializer). Markdown \
            wrapping is disabled by default and runs only here when `settings.formatting.markdown.wrap_prose` \
            is true. A width of 0 disables wrapping. Unsupported Markdown structures remain unchanged. \
            YAML comments and scalar styles may normalize; file fingerprints may change. \
            Formatting is not conformance repair, fingerprint refresh, or claim verification."
        }
        "edit" => {
            "## Edit frontmatter\n\n`--set` keeps literal scalar keys; a dotted key is not traversal. `--set-yaml` \
            replaces a complete named value. `--set-path` parses YAML and creates intermediate maps \
            for object-only paths; `--unset-path` removes an object property. `--patch` accepts an \
            RFC 6902 array with concrete JSON Pointer paths, including list edits and `test` guards.\n\n\
            ## Input forms\n\nInputs accept inline YAML/JSON, `@file`, or `-`; only one stdin consumer is permitted. \
            Duplicate/non-string keys, tags, anchors, aliases, merge keys, nonfinite numbers and multiple documents fail. `--dry-run` previews \
            without writes.\n\n## Provenance\n\nUse `--add-source-json @file` for source mappings. Do not fabricate verification. Meaningful edits remove active `verified` events and update \
            existing `generated.at`; preserve needed historical evidence separately.\n\n## Edit Markdown\n\nBody files \
            contain Markdown only, without frontmatter. Section flags take heading and text as \
            separate values. `--replace OLD NEW` replaces exactly one literal body match; `--all` \
            replaces every match and still fails if none exist. `--rename-section OLD NEW` \
            changes a uniquely matched heading without replacing its content. Malformed YAML \
            must be repaired before this command can load it."
        }
        "refresh" => {
            "Refresh updates supported source fingerprints across the concept, not content or \
            standard source modification dates. Review those sources against the final content first, \
            whether or not the content needed rewriting. JSON reports `updated`/`unchanged` counts and \
            `skipped` entries with reasons. Missing, unavailable, unsupported, or malformed \
            required sources block the entire refresh before publication. `--fail-on skipped` \
            rejects provenance-only skips before publication as well. Report unresolved \
            sources instead of treating refresh as proof of complete synchronization."
        }
        "computation check" => {
            "Inspect-only: `execution: not-run` is not a passing runtime attestation. \
            Document verification and inspection of executable resources never establish a run verdict."
        }
        _ => "",
    }
}

/// Refresh the table (or the no-arguments line) and preserve the surrounding authored Markdown.
fn replace_argument_table(body: &str, table: &str) -> String {
    let (before, section) = body
        .split_once("\n## Arguments\n\n")
        .expect("command arguments heading");
    let (_, after) = section
        .split_once("\n\n")
        .expect("content after command arguments");
    let after = after
        .strip_prefix("**Aliases** ")
        .and_then(|rest| rest.split_once("\n\n"))
        .map_or(after, |(_, tail)| tail);
    format!("{before}\n## Arguments\n\n{table}\n\n{after}")
}

/// Validate canonical skill metadata and every backticked `okf ...` command against the schema.
/// This deliberately checks executable snippets rather than prose wording.
fn run_skill_checks() {
    let root = repo_root();
    let mut records = schema_records(&root);
    let globals = records
        .iter()
        .find(|record| record["kind"] == "schema")
        .and_then(|header| header["global_args"].as_array())
        .cloned()
        .unwrap_or_default();
    for record in records
        .iter_mut()
        .filter(|record| record["kind"] == "command")
    {
        if let Some(args) = record["args"].as_array_mut() {
            for arg in &globals {
                if !args.iter().any(|existing| existing["name"] == arg["name"]) {
                    args.push(arg.clone());
                }
            }
        }
    }
    let commands: Vec<&Value> = records.iter().filter(|r| r["kind"] == "command").collect();
    let scenarios = skill_scenarios();
    let mut errors = Vec::new();
    let dirs = skill_dirs(&root);

    for cmd in &commands {
        let name = cmd["name"].as_str().unwrap();
        let page = root
            .join("plugins/okf/references/commands")
            .join(format!("{}.md", name.replace(' ', "-")));
        validate_command(
            &format!("okf {name} {}", command_example(name)),
            &commands,
            &rel(&root, &page),
            &mut errors,
        );
        check_reference_links(&page, &root.join("plugins/okf"), &mut errors);
    }
    for dir in &dirs {
        let path = dir.join("SKILL.md");
        let body = std::fs::read_to_string(&path).expect("read skill");
        let rel_path = rel(&root, &path);
        validate_frontmatter(dir, &body, &rel_path, &mut errors);

        let name = dir
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("");
        let reference_commands = match commands_for_skill(name, &scenarios, &commands) {
            Ok(selected) => selected
                .iter()
                .filter_map(|command| command["name"].as_str())
                .collect::<Vec<_>>(),
            Err(error) => {
                errors.push(error);
                Vec::new()
            }
        };

        for snippet in inline_code(&body).into_iter().filter(|code| {
            let mut words = code.split_whitespace();
            words.next() == Some("okf") && words.next().is_some()
        }) {
            validate_command(&snippet, &commands, &rel_path, &mut errors);
            if let Some(command) = command_name(&snippet, &commands)
                && !reference_commands.contains(&command)
            {
                errors.push(format!(
                    "{rel_path}: command `{command}` is not included in reference_commands"
                ));
            }
        }

        if body.contains("review-attest") {
            errors.push(format!(
                "{rel_path}: uses retired review-attest terminology"
            ));
        }
        if !body.contains("`references/`") {
            errors.push(format!(
                "{rel_path}: must state how the optional references/ convention is handled"
            ));
        }
        if !body.contains("../../references/bundle-context.md") {
            errors.push(format!(
                "{rel_path}: must load the shared bundle context protocol"
            ));
        }
        if !body.contains("](references/cli.md)") || !body.contains("](../../references/commands/")
        {
            errors.push(format!(
                "{rel_path}: link the skill index and task-specific command pages"
            ));
        }
        for doc in [&path, &dir.join("references/cli.md")] {
            check_reference_links(doc, &root.join("plugins/okf"), &mut errors);
        }
        if dir.join("okf-cli-reference.md").exists() {
            errors.push(format!(
                "{rel_path}: legacy full-copy okf-cli-reference.md must be removed"
            ));
        }
    }

    if !root
        .join("plugins/okf/references/bundle-context.md")
        .is_file()
    {
        errors.push("missing shared bundle context protocol".into());
    }

    // Shared operational instructions are maintained once, but their examples must
    // remain checked against the same runtime schema as skill entrypoints.
    let shared = root.join("plugins/okf/references/bundle-context.md");
    if let Ok(body) = std::fs::read_to_string(&shared) {
        for snippet in inline_code(&body).into_iter().filter(|code| {
            let mut words = code.split_whitespace();
            words.next() == Some("okf") && words.next().is_some()
        }) {
            validate_command(&snippet, &commands, &rel(&root, &shared), &mut errors);
        }
    }

    let required = ["repair", "review-verify"];
    for name in required {
        if !root
            .join("plugins/okf/skills")
            .join(name)
            .join("SKILL.md")
            .exists()
        {
            errors.push(format!("missing canonical {name} skill"));
        }
    }
    if root
        .join("plugins/okf/skills/review-attest/SKILL.md")
        .exists()
    {
        errors.push("retired review-attest skill still exists".into());
    }
    validate_scenario_checklists(&root, &dirs, &scenarios, &mut errors);

    if errors.is_empty() {
        println!(
            "skills: valid ({} skills; command snippets match okf schema)",
            dirs.len()
        );
    } else {
        eprintln!("skills: {} error(s)", errors.len());
        for error in errors {
            eprintln!("  {error}");
        }
        std::process::exit(1);
    }
}

fn check_reference_links(doc: &Path, plugin: &Path, errors: &mut Vec<String>) {
    let Ok(body) = std::fs::read_to_string(doc) else {
        errors.push(format!("missing {}", doc.display()));
        return;
    };
    for suffix in body.split("](").skip(1) {
        let Some((target, _)) = suffix.split_once(')') else {
            continue;
        };
        let target = target.split('#').next().unwrap_or("");
        if target.ends_with(".md")
            && !target.contains("://")
            && !doc
                .parent()
                .unwrap()
                .join(target)
                .canonicalize()
                .is_ok_and(|p| p.starts_with(plugin) && p.is_file())
        {
            errors.push(format!("{}: invalid plugin link {target}", doc.display()));
        }
    }
}

/// Check teaching across explicitly linked authored resources rather than requiring
/// the same operational prose to be copied into every skill entrypoint.
fn linked_skill_material(path: &Path, plugin: &Path) -> String {
    fn read(
        path: &Path,
        plugin: &Path,
        seen: &mut std::collections::BTreeSet<PathBuf>,
        out: &mut String,
    ) {
        let Ok(path) = path.canonicalize() else {
            return;
        };
        if !path.starts_with(plugin)
            || path.starts_with(plugin.join("references/commands"))
            || path.file_name().is_some_and(|n| n == "cli.md")
            || !seen.insert(path.clone())
        {
            return;
        }
        let Ok(body) = std::fs::read_to_string(&path) else {
            return;
        };
        out.push_str(&body);
        out.push('\n');
        for suffix in body.split("](").skip(1) {
            let Some((target, _)) = suffix.split_once(')') else {
                continue;
            };
            let target = target.split('#').next().unwrap_or("");
            if target.ends_with(".md") && !target.contains("://") {
                read(&path.parent().unwrap().join(target), plugin, seen, out);
            }
        }
    }
    let plugin = plugin
        .canonicalize()
        .unwrap_or_else(|_| plugin.to_path_buf());
    let mut out = String::new();
    read(path, &plugin, &mut Default::default(), &mut out);
    out
}

fn validate_scenario_checklists(
    root: &Path,
    dirs: &[PathBuf],
    scenarios: &Value,
    errors: &mut Vec<String>,
) {
    let entries = scenarios.as_array().expect("skill scenarios are an array");
    let mut seen = Vec::new();

    for entry in entries {
        let name = entry["skill"].as_str().unwrap_or("");
        if name.is_empty() || seen.contains(&name) {
            errors.push(format!(
                "skill scenario has empty or duplicate name `{name}`"
            ));
            continue;
        }
        seen.push(name);
        let path = root.join("plugins/okf/skills").join(name).join("SKILL.md");
        let Ok(body) = std::fs::read_to_string(&path) else {
            errors.push(format!("skill scenario references missing skill `{name}`"));
            continue;
        };

        let expected = entry["expected_commands"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        if expected.is_empty() {
            errors.push(format!("{name}: scenario has no expected commands"));
        }
        let material = linked_skill_material(&path, &root.join("plugins/okf"));
        let normalized_body = material.split_whitespace().collect::<Vec<_>>().join(" ");
        for command in expected.iter().filter_map(Value::as_str) {
            if !normalized_body.contains(command) {
                errors.push(format!(
                    "{name}: scenario expects command `{command}` to be taught"
                ));
            }
        }

        let prohibited = entry["prohibited_claims"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        if prohibited.is_empty() {
            errors.push(format!("{name}: scenario has no prohibited claims"));
        }
        for claim in prohibited.iter().filter_map(Value::as_str) {
            if body.to_lowercase().contains(&claim.to_lowercase()) {
                errors.push(format!("{name}: contains prohibited claim `{claim}`"));
            }
        }

        if entry["mutation_boundary"]
            .as_str()
            .is_none_or(str::is_empty)
        {
            errors.push(format!("{name}: scenario lacks a mutation boundary"));
        }
        if entry["report_contains"]
            .as_array()
            .is_none_or(Vec::is_empty)
        {
            errors.push(format!("{name}: scenario lacks report requirements"));
        }
    }

    if entries.len() != dirs.len() {
        errors.push(format!(
            "skill scenarios cover {} entries but {} canonical skills exist",
            entries.len(),
            dirs.len()
        ));
    }
    for dir in dirs {
        let name = dir
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("");
        if !seen.contains(&name) {
            errors.push(format!("{name}: missing skill scenario checklist"));
        }
    }
}

fn validate_frontmatter(dir: &Path, body: &str, path: &str, errors: &mut Vec<String>) {
    let mut lines = body.lines();
    if lines.next() != Some("---") {
        errors.push(format!("{path}: missing opening frontmatter delimiter"));
        return;
    }
    let mut frontmatter = Vec::new();
    let mut closed = false;
    for line in lines.by_ref() {
        if line == "---" {
            closed = true;
            break;
        }
        frontmatter.push(line);
    }
    if !closed {
        errors.push(format!("{path}: missing closing frontmatter delimiter"));
        return;
    }
    let name = frontmatter
        .iter()
        .find_map(|line| line.strip_prefix("name:").map(str::trim));
    let description = frontmatter
        .iter()
        .find_map(|line| line.strip_prefix("description:").map(str::trim));
    let expected = dir.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if name != Some(expected) {
        errors.push(format!(
            "{path}: frontmatter name {name:?} does not match directory {expected}"
        ));
    }
    if description.is_none_or(str::is_empty) {
        errors.push(format!("{path}: missing non-empty description"));
    }
}

fn inline_code(markdown: &str) -> Vec<String> {
    let mut code = Vec::new();
    let mut rest = markdown;
    while let Some(start) = rest.find('`') {
        rest = &rest[start + 1..];
        if rest.starts_with("``") {
            // Skills currently use no fenced command examples; skip fence markers defensively.
            rest = &rest[2..];
            continue;
        }
        let Some(end) = rest.find('`') else { break };
        code.push(rest[..end].to_string());
        rest = &rest[end + 1..];
    }
    code
}

fn validate_command(snippet: &str, commands: &[&Value], path: &str, errors: &mut Vec<String>) {
    let Some(words) = shlex::split(snippet) else {
        errors.push(format!("{path}: invalid quoting in `{snippet}`"));
        return;
    };
    let tokens: Vec<&str> = words.iter().map(String::as_str).collect();
    if tokens.first() != Some(&"okf") {
        return;
    }

    let Some((command, part_count)) = match_command(&tokens, commands) else {
        errors.push(format!("{path}: unknown command snippet `{snippet}`"));
        return;
    };

    // A bare command name is a prose mention. Once arguments appear, the snippet is
    // an invocation and must provide all required positionals, flags, and values.
    if tokens.len() == 1 + part_count {
        return;
    }

    let args = command["args"].as_array().cloned().unwrap_or_default();
    let positionals: Vec<&Value> = args
        .iter()
        .filter(|arg| arg["kind"] == "positional")
        .collect();
    let required_positionals = positionals
        .iter()
        .filter(|arg| arg["required"].as_bool().unwrap_or(false))
        .count();
    let mut positional_tokens = Vec::new();
    let mut seen_flags = Vec::new();
    let mut index = 1 + part_count;

    while index < tokens.len() {
        let token = tokens[index];
        if token.starts_with("--") {
            let flag = token
                .trim_start_matches("--")
                .split('=')
                .next()
                .unwrap_or("");
            if flag == "json" {
                index += 1;
                continue;
            }
            let arg = args.iter().find(|arg| arg["name"] == flag);
            let Some(arg) = arg else {
                errors.push(format!("{path}: unknown flag `{token}` in `{snippet}`"));
                index += 1;
                continue;
            };
            seen_flags.push(flag);
            if arg["type"] != "bool" {
                let arity = arg["value_names"]
                    .as_array()
                    .map_or(1, |names| names.len().max(1));
                let mut supplied = usize::from(token.contains('='));
                while supplied < arity {
                    match tokens.get(index + 1) {
                        Some(value) if !value.starts_with("--") => {
                            index += 1;
                            supplied += 1;
                        }
                        _ => break,
                    }
                }
                if supplied < arity {
                    errors.push(format!(
                        "{path}: missing value for --{flag} (expected {arity}) in `{snippet}`"
                    ));
                }
            }
        } else {
            positional_tokens.push(token);
        }
        index += 1;
    }

    for arg in &args {
        if arg["kind"] != "positional" && arg["required"].as_bool().unwrap_or(false) {
            let flag = arg["name"].as_str().unwrap_or("");
            if !seen_flags.contains(&flag) {
                errors.push(format!(
                    "{path}: missing required flag --{flag} in `{snippet}`"
                ));
            }
        }
    }
    if positional_tokens.len() < required_positionals {
        errors.push(format!(
            "{path}: too few positional arguments in `{snippet}`"
        ));
    }
    for (position, token) in positional_tokens.iter().enumerate() {
        if position >= positionals.len() {
            errors.push(format!(
                "{path}: too many positional arguments in `{snippet}`"
            ));
            break;
        }
        let Some(placeholder) = placeholder_name(token) else {
            continue;
        };
        let expected = positionals[position]["name"].as_str().unwrap_or("");
        if placeholder != expected {
            errors.push(format!(
                "{path}: positional `{token}` is in slot {}, expected <{expected}> in `{snippet}`",
                position + 1
            ));
        }
    }
}

/// Match both canonical command paths and their visible aliases against one argument contract.
fn match_command<'a>(tokens: &[&str], commands: &[&'a Value]) -> Option<(&'a Value, usize)> {
    if tokens.first() != Some(&"okf") {
        return None;
    }
    commands
        .iter()
        .flat_map(|&command| {
            std::iter::once(&command["name"])
                .chain(command["aliases"].as_array().into_iter().flatten())
                .filter_map(move |spelling| {
                    let parts: Vec<_> = spelling.as_str()?.split_whitespace().collect();
                    tokens[1..]
                        .starts_with(&parts)
                        .then_some((command, parts.len()))
                })
        })
        .max_by_key(|(_, len)| *len)
}

fn command_name<'a>(snippet: &str, commands: &[&'a Value]) -> Option<&'a str> {
    let tokens: Vec<_> = snippet.split_whitespace().collect();
    match_command(&tokens, commands)?.0["name"].as_str()
}

fn placeholder_name(token: &str) -> Option<&str> {
    let inner = token
        .strip_prefix('<')
        .and_then(|value| value.strip_suffix('>'))
        .or_else(|| {
            token
                .strip_prefix('[')
                .and_then(|value| value.strip_suffix(']'))
        })?;
    Some(match inner {
        "concept-id" => "concept",
        "git-ref" => "git_ref",
        "old-id" => "old",
        "new-id" => "new",
        "source-directory" => "directory",
        other => other,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenario_material_follows_authored_links_without_using_unrelated_or_generated_manuals() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("okf-skill-material-{}-{nonce}", std::process::id()));
        std::fs::create_dir_all(root.join("skills/demo/references")).unwrap();
        std::fs::create_dir_all(root.join("references")).unwrap();
        let skill = root.join("skills/demo/SKILL.md");
        std::fs::write(
            &skill,
            "Read [shared](../../references/shared.md) and [CLI](references/cli.md).\n",
        )
        .unwrap();
        std::fs::write(
            root.join("references/shared.md"),
            "Shared task instructions. [cycle](../skills/demo/SKILL.md)\n",
        )
        .unwrap();
        std::fs::write(
            root.join("skills/demo/references/cli.md"),
            "Generated catalogue cannot teach task choice.\n",
        )
        .unwrap();
        std::fs::write(
            root.join("references/unlinked.md"),
            "Unlinked instructions are not loaded.\n",
        )
        .unwrap();
        let material = linked_skill_material(&skill, &root);
        assert!(material.contains("Shared task instructions"));
        assert!(!material.contains("Generated catalogue cannot"));
        assert!(!material.contains("Unlinked instructions"));
        assert_eq!(material.matches("Shared task instructions").count(), 1);
        std::fs::remove_dir_all(root).unwrap();
    }
    use serde_json::json;

    fn command(name: &str, group: &str) -> Value {
        json!({
            "kind": "command",
            "name": name,
            "group": group,
            "summary": format!("Run {name}"),
            "args": [],
            "mutates": false,
            "mutates_when": null,
            "output": {"stream": "test"}
        })
    }

    #[test]
    fn argument_tables_preserve_literal_pipes_in_field_syntax() {
        let command = json!({"args": [{"name":"field","help":"Format: `stage:enum:open|closed`"}]});
        let table = args_table(&command);
        assert!(table.contains(r"`stage:enum:open\|closed`"));
    }

    fn backlinks() -> Value {
        json!({
            "kind": "command",
            "name": "backlinks",
            "args": [
                {"name": "concept", "kind": "positional", "required": true},
                {"name": "bundle", "kind": "positional", "required": false}
            ]
        })
    }

    #[test]
    fn skill_command_check_accepts_schema_order() {
        let command = backlinks();
        let mut errors = Vec::new();
        validate_command(
            "okf backlinks <concept-id> <bundle>",
            &[&command],
            "skill",
            &mut errors,
        );
        assert!(errors.is_empty());
    }

    #[test]
    fn skill_command_check_rejects_bundle_first_order() {
        let command = backlinks();
        let mut errors = Vec::new();
        validate_command(
            "okf backlinks <bundle> <concept-id>",
            &[&command],
            "skill",
            &mut errors,
        );
        assert!(errors.iter().any(|error| error.contains("slot 1")));
    }

    #[test]
    fn skill_command_check_rejects_unknown_flags() {
        let command = backlinks();
        let mut errors = Vec::new();
        validate_command(
            "okf backlinks <concept-id> --not-real",
            &[&command],
            "skill",
            &mut errors,
        );
        assert!(errors.iter().any(|error| error.contains("unknown flag")));
    }

    #[test]
    fn skill_command_mentions_are_not_invocations() {
        let command = backlinks();
        let mut errors = Vec::new();
        validate_command("okf backlinks", &[&command], "skill", &mut errors);
        assert!(errors.is_empty());
        validate_command("okf backlinks --json", &[&command], "skill", &mut errors);
        assert!(
            errors
                .iter()
                .any(|error| error.contains("too few positional"))
        );
    }

    #[test]
    fn skill_command_check_requires_flags_and_their_values() {
        let command = json!({
            "name": "verify",
            "args": [
                {"name": "concept", "kind": "positional", "required": true},
                {"name": "by", "kind": "flag", "type": "string", "required": true}
            ]
        });
        for (snippet, expected) in [
            ("okf verify notes/test", "missing required flag --by"),
            ("okf verify notes/test --by", "missing value"),
            ("okf verify notes/test --by --json", "missing value"),
        ] {
            let mut errors = Vec::new();
            validate_command(snippet, &[&command], "skill", &mut errors);
            assert!(
                errors.iter().any(|error| error.contains(expected)),
                "{errors:?}"
            );
        }
        for snippet in [
            "okf verify notes/test --by process:ci",
            "okf verify notes/test --by=process:ci",
        ] {
            let mut errors = Vec::new();
            validate_command(snippet, &[&command], "skill", &mut errors);
            assert!(errors.is_empty(), "{errors:?}");
        }
    }

    #[test]
    fn skill_command_check_handles_quoted_multi_value_flags() {
        let command = json!({
            "name": "edit",
            "args": [
                {"name": "concept", "kind": "positional", "required": true},
                {"name": "set-section", "kind": "flag", "type": "list<string>",
                 "value_names": ["HEADING", "TEXT"]}
            ]
        });
        for snippet in [
            "okf edit notes/test --set-section \"Next steps\" '@/tmp/section body.md'",
            "okf edit notes/test --set-section='Next steps' 'Updated text'",
        ] {
            let mut errors = Vec::new();
            validate_command(snippet, &[&command], "skill", &mut errors);
            assert!(errors.is_empty(), "{errors:?}");
        }
        for (snippet, expected) in [
            (
                "okf edit notes/test --set-section 'Next steps'",
                "missing value",
            ),
            (
                "okf edit notes/test --set-section 'Next steps' --json",
                "missing value",
            ),
            (
                "okf edit notes/test --set-section 'Next steps",
                "invalid quoting",
            ),
        ] {
            let mut errors = Vec::new();
            validate_command(snippet, &[&command], "skill", &mut errors);
            assert!(
                errors.iter().any(|error| error.contains(expected)),
                "{errors:?}"
            );
        }
    }

    #[test]
    fn focused_reference_contains_only_mapped_commands() {
        let show = command("show", "query");
        let add = command("add", "mutate");
        let scenarios = json!([{
            "skill": "retrieval",
            "reference_commands": ["show"]
        }]);
        let commands = [&show, &add];
        let selected = commands_for_skill("retrieval", &scenarios, &commands).unwrap();
        let reference = skill_index("retrieval", &selected);
        assert!(reference.contains("[show](../../../references/commands/show.md)"));
        assert!(!reference.contains("/add.md"));
    }

    #[test]
    fn focused_reference_rejects_duplicate_or_unknown_commands() {
        let show = command("show", "query");
        let commands = [&show];
        let duplicate = json!([{
            "skill": "retrieval",
            "reference_commands": ["show", "show"]
        }]);
        let unknown = json!([{
            "skill": "retrieval",
            "reference_commands": ["missing"]
        }]);

        assert!(
            commands_for_skill("retrieval", &duplicate, &commands)
                .unwrap_err()
                .contains("duplicate")
        );
        assert!(
            commands_for_skill("retrieval", &unknown, &commands)
                .unwrap_err()
                .contains("unknown")
        );
    }

    #[test]
    fn command_aliases_reuse_the_canonical_contract() {
        let mut transfer = command("transfer plan", "query");
        transfer["aliases"] = serde_json::json!(["pull plan"]);
        assert_eq!(
            command_name("okf pull plan", &[&transfer]),
            Some("transfer plan")
        );
        let mut errors = Vec::new();
        validate_command("okf pull plan --typo", &[&transfer], "example", &mut errors);
        assert!(errors.iter().any(|e| e.contains("--typo")));
    }

    #[test]
    fn command_name_prefers_the_longest_subcommand_match() {
        let ontology_add = command("ontology add", "mutate");
        let ontology = command("ontology", "query");
        let commands = [&ontology, &ontology_add];

        assert_eq!(
            command_name("okf ontology add <name>", &commands),
            Some("ontology add")
        );
    }
}
