//! CLI transport and guidance for the context compiler.
use super::bundle;
use crate::cli::{Cli, ExactReadArgs, QueryFormatArg, RenderQueryArgs, SavedQueryArgs};
use crate::{output, structured::InputReader};
use okf_core::bundle::{manifest, snapshot_context::SnapshotSelection};
use okf_core::error::{FailureReason, OkfError, Result};
use okf_core::model::standard::parse_timestamp;
use okf_core::query::definition::{QueryStart as DeclaredStart, SourceMode};
use okf_core::query::engine::{
    CheckedReceipts, EvaluationLimits, ExaminationScope, ExplainOptions, QueryContract,
    QueryRequest, QueryStart, ReadSession, SelectionInput, SessionOptions,
};
use okf_core::query::evidence::{
    Coverage, Execution, QueryBaseline, QueryResult, Satisfaction, encode_result,
};
use okf_core::render::query::{RenderFormat, RenderOptions, RenderProfile, render_query};
use serde_json::json;
use std::collections::BTreeMap;

mod transport;

pub(super) fn read(cli: &Cli, args: &ExactReadArgs) -> Result<i32> {
    one_stdin(Some(&args.from), args.expect.as_deref())?;
    let mut input = InputReader::default();
    let request = bind_expected(
        QueryRequest::parse_exact(&input.read(&args.from)?)?,
        &mut input,
        args.expect.as_deref(),
    )?;
    let limits = limits(args.passage_bytes, None);
    let session = open_session(
        cli,
        args.bundle.as_deref(),
        limits,
        None,
        cli.revision.as_deref(),
    )?;
    guidance(cli, &session, &["read", "show"])?;
    let result = session.evaluate(request)?;
    deliver(&result, cli.json, RenderFormat::Agent, false)
}

pub(crate) struct NamedQuery {
    session: Result<Option<ReadSession>>,
    contract: QueryContract,
}

impl NamedQuery {
    pub(crate) fn version(&self) -> u8 {
        if self.contract.version() == 2 { 2 } else { 1 }
    }

    pub(crate) fn prepare(cli: &Cli, args: &SavedQueryArgs) -> Result<Option<Self>> {
        let limits = limits(
            args.passage_bytes,
            if args.full_scan {
                Some(usize::MAX)
            } else {
                args.scan_limit.filter(|limit| *limit > 0)
            },
        );
        // A malformed instant is an invocation error after the saved contract is known.
        let instant = args
            .at
            .as_deref()
            .filter(|at| parse_timestamp(at).is_some());
        if let Some(revision) = &cli.revision {
            // Unversioned query history reads local Git objects directly and does not require
            // a materialized snapshot. Select that contract before opening the compiler.
            let Ok((contract, commit)) = historical_contract(cli, args, revision) else {
                // The contract could not be established. Use the existing v1 route
                // to retain its scope and error records for unavailable revisions.
                return Ok(None);
            };
            let session = match contract.definition() {
                Some(definition)
                    if cli.scope_bundle.is_empty()
                        && !cli.catalog_scope
                        && definition.source().mode() != SourceMode::Current =>
                {
                    open_session(cli, args.bundle.as_deref(), limits, instant, Some(&commit))
                        .and_then(|session| {
                            let bound = session.query_contract(&args.name)?;
                            if bound
                                .definition()
                                .map(okf_core::query::definition::QueryDefinition::authored_value)
                                != Some(definition.authored_value())
                            {
                                return Err(OkfError::usage(
                                    "the saved query definition changed after preflight",
                                ));
                            }
                            Ok(Some(session))
                        })
                }
                _ => Ok(None),
            };
            return Ok(Some(Self { session, contract }));
        }
        let session = open_session(cli, args.bundle.as_deref(), limits, instant, None)?;
        let contract = session.query_contract(&args.name)?;
        Ok(Some(Self {
            session: Ok(Some(session)),
            contract,
        }))
    }

    pub(crate) fn execute(self, cli: Cli, unversioned_override: Option<String>) -> Result<i32> {
        let crate::cli::Command::Query(args) = &cli.command else {
            return Err(OkfError::Internal(
                "saved query dispatch requires query command".into(),
            ));
        };
        let Self { session, contract } = self;
        let Some(definition) = contract.definition() else {
            validate_unversioned_options(args)?;
            // Retain the primary read barrier until the unversioned query adapter has finished.
            let result = super::run(cli, Some(&contract));
            drop(session);
            return result;
        };
        if cli.revision.is_some() && (!cli.scope_bundle.is_empty() || cli.catalog_scope) {
            return Err(OkfError::usage(
                "--revision with multiple bundles is ambiguous for a version 2 query; use --workspace-revision or --bundle-revision",
            ));
        }
        if definition.source().mode() == SourceMode::Current
            && (cli.revision.is_some()
                || cli.workspace_revision.is_some()
                || !cli.bundle_revision.is_empty())
        {
            return Err(OkfError::usage(
                "historical revisions require source.mode: selected",
            ));
        }
        let session = session?.ok_or_else(|| {
            OkfError::Internal("version 2 execution requires a guarded compiler session".into())
        })?;
        if let Some(flag) = unversioned_override {
            return Err(OkfError::usage(format!(
                "--{flag} cannot override a version 2 query; use its declared --inputs",
            )));
        }
        if args.scan_limit == Some(0) {
            return Err(OkfError::usage("--scan-limit must be positive"));
        }
        if let Some(at) = &args.at {
            if parse_timestamp(at).is_none() {
                return Err(OkfError::usage(
                    "--at requires a timezone-aware RFC3339 instant",
                ));
            }
            if definition.source().mode() == SourceMode::Current {
                return Err(OkfError::usage("--at requires source.mode: selected"));
            }
        }
        let start = match (definition.from(), &args.concept) {
            (DeclaredStart::Concept, Some(id)) => QueryStart::parse_concept(id)?,
            (DeclaredStart::Concept, None) => {
                return Err(OkfError::usage("this query requires a starting concept"));
            }
            (_, None) => QueryStart::Preset,
            (_, Some(_)) => {
                return Err(OkfError::usage(
                    "preset-start queries do not accept a starting concept",
                ));
            }
        };
        one_stdin(args.inputs.as_deref(), args.expect.as_deref())?;
        let mut input = InputReader::default();
        let inputs = match &args.inputs {
            Some(raw) => {
                let values = crate::structured::parse_yaml(&input.read(raw)?)?;
                let values = serde_json::to_value(values)
                    .map_err(|error| OkfError::usage(error.to_string()))?;
                serde_json::from_value(values)
                    .map_err(|_| OkfError::usage("--inputs requires one mapping"))?
            }
            None => BTreeMap::new(),
        };
        let mut request = bind_expected(
            QueryRequest::named(args.name.clone(), start, inputs),
            &mut input,
            args.expect.as_deref(),
        )?;
        if args.explain {
            request = request.with_explain(ExplainOptions::default());
        }
        guidance(&cli, &session, &["query"])?;
        let result = session.evaluate(request)?;
        deliver(
            &result,
            cli.json,
            format(args.format.unwrap_or(QueryFormatArg::Agent)),
            true,
        )
    }
}

pub(super) fn validate_unversioned_options(args: &SavedQueryArgs) -> Result<()> {
    if args.inputs.is_some()
        || args.at.is_some()
        || args.passage_bytes.is_some()
        || args.explain
        || args.expect.is_some()
        || args.format.is_some()
    {
        return Err(OkfError::usage(
            "these query options require a query_version: 2 definition",
        ));
    }
    Ok(())
}

fn historical_contract(
    cli: &Cli,
    args: &SavedQueryArgs,
    revision: &str,
) -> Result<(QueryContract, String)> {
    historical_receipt_check(cli)?;
    let _registry = manifest::command_registry(bundle::command_names());
    let cwd = std::env::current_dir()?;
    let catalog = cli
        .catalog
        .clone()
        .or_else(|| std::env::var("OKF_CATALOG").ok());
    let selected = okf_core::bundle::context::resolve_context_with(
        args.bundle.as_deref(),
        cli.bundle_id.as_deref(),
        std::env::var("OKF_BUNDLE").ok().as_deref(),
        &cwd,
        catalog.as_deref(),
        std::env::var("OKF_CATALOG_OVERRIDES").ok().as_deref(),
    )?;
    let scope = okf_core::graph::catalog::resolve_scope_at(&selected, &[], false, Some(revision))?;
    let primary = scope
        .examined
        .first()
        .ok_or_else(|| OkfError::Environment("primary bundle revision is unavailable".into()))?;
    let query = primary
        .interpretation
        .settings
        .saved_queries
        .get(&args.name)
        .ok_or_else(|| OkfError::usage(format!("unknown saved query {:?}", args.name)))?;
    let commit = primary
        .version
        .strip_prefix("git:")
        .ok_or_else(|| OkfError::Internal("historical query preflight has no commit".into()))?;
    Ok((QueryContract::for_saved_query(query)?, commit.to_owned()))
}

pub(super) fn render(cli: &Cli, args: &RenderQueryArgs) -> Result<i32> {
    if cli.bundle_id.is_some()
        || cli.catalog.is_some()
        || cli.selection.is_some()
        || !cli.scope_bundle.is_empty()
        || cli.catalog_scope
        || !cli.context.is_empty()
        || cli.guidance.is_some()
        || cli.revision.is_some()
        || cli.workspace_revision.is_some()
        || !cli.bundle_revision.is_empty()
    {
        return Err(OkfError::usage(
            "render accepts only the --json global option",
        ));
    }
    let mut input = InputReader::default();
    let result = transport::read(&mut input, &args.from)?;
    let rendered = render_query(
        &result,
        RenderOptions::new(format(args.format), RenderProfile::Full),
    )?;
    if cli.json {
        output::compiler_coverage(
            "not-applicable",
            "not-applicable",
            "not-applicable",
            coverage(rendered.delivery()),
        );
        output::print_line(&json!({
            "kind":"query-render",
            "schema_version":1,
            "format":match args.format { QueryFormatArg::Agent => "agent", QueryFormatArg::Md => "md" },
            "profile":"full",
            "media_type":rendered.media_type(),
            "content":rendered.content(),
            "source_result_sha256":result.result_sha256(),
            "representation":rendered.representation(),
            "delivery":rendered.delivery(),
            "full_text_delivered":rendered.full_text_delivered(),
            "source_outcome":result.outcome(),
        }))?;
    } else {
        output::print_text(format_args!("{}", rendered.content()))?;
    }
    Ok(0)
}

fn format(arg: QueryFormatArg) -> RenderFormat {
    match arg {
        QueryFormatArg::Agent => RenderFormat::Agent,
        QueryFormatArg::Md => RenderFormat::Markdown,
    }
}

fn one_stdin(first: Option<&str>, second: Option<&str>) -> Result<()> {
    if first == Some("-") && second == Some("-") {
        return Err(OkfError::usage("only one input may consume stdin"));
    }
    Ok(())
}

fn bind_expected(
    request: QueryRequest,
    input: &mut InputReader,
    raw: Option<&str>,
) -> Result<QueryRequest> {
    fn baseline(result: &QueryResult) -> Result<QueryBaseline> {
        let baseline = result.baseline();
        if !baseline.is_usable() {
            return Err(OkfError::usage(
                "expected result has no complete evaluation baseline",
            ));
        }
        Ok(baseline.clone())
    }
    match raw {
        Some(raw) => Ok(request.with_expected(baseline(&transport::read(input, raw)?)?)),
        None => Ok(request),
    }
}

fn limits(passage_bytes: Option<usize>, documents: Option<usize>) -> EvaluationLimits {
    let mut limits = EvaluationLimits::default();
    if let Some(bytes) = passage_bytes {
        limits = limits.with_passage_bytes(bytes);
    }
    if let Some(documents) = documents {
        limits = limits.with_documents(documents);
    }
    limits
}

fn scope(cli: &Cli) -> ExaminationScope {
    if cli.catalog_scope {
        ExaminationScope::Catalog
    } else if cli.scope_bundle.is_empty() {
        ExaminationScope::Primary
    } else {
        ExaminationScope::Explicit(cli.scope_bundle.clone())
    }
}

fn open_session(
    cli: &Cli,
    path: Option<&str>,
    limits: EvaluationLimits,
    at: Option<&str>,
    revision: Option<&str>,
) -> Result<ReadSession> {
    historical_receipt_check(cli)?;
    if path.is_some() && cli.bundle_id.is_some() {
        return Err(OkfError::usage(
            "bundle path and --bundle-id are conflicting selectors",
        ));
    }
    let cwd = std::env::current_dir()?;
    let mut selection = SelectionInput::new(cwd.clone()).with_environment(
        std::env::var("OKF_BUNDLE").ok(),
        cli.catalog
            .clone()
            .or_else(|| std::env::var("OKF_CATALOG").ok()),
        std::env::var("OKF_CATALOG_OVERRIDES").ok(),
        std::env::var_os("OKF_SETTINGS_OVERRIDES").map(|path| cwd.join(path)),
    );
    if let Some(raw) = &cli.selection {
        let receipt =
            bundle::checked_selection(raw, cli.catalog.as_deref(), path, cli.bundle_id.as_deref())?;
        selection = selection.with_selection_receipt(receipt);
    } else if let Some(path) = path {
        selection = selection.with_path(path.to_owned());
    } else if let Some(id) = &cli.bundle_id {
        selection = selection.with_bundle_id(id.clone());
    }
    let mut options = SessionOptions::new(selection)
        .with_commands(bundle::command_names())
        .with_scope(scope(cli))
        .with_limits(limits)
        .with_sources(SnapshotSelection::parse(
            cli.workspace_revision.clone(),
            &cli.bundle_revision,
        )?);
    if let Some(revision) = revision {
        options = options.with_primary_revision(revision.to_owned());
    }
    if let Some(instant) = at {
        options = options.with_evaluation_time(instant.to_owned());
    }
    ReadSession::open(options)
}

fn historical_receipt_check(cli: &Cli) -> Result<()> {
    let historical = cli.revision.is_some()
        || cli.workspace_revision.is_some()
        || !cli.bundle_revision.is_empty();
    if historical && cli.selection.is_some() {
        return Err(OkfError::usage(
            "--selection cannot be used for historical inspection",
        ));
    }
    if historical && !cli.context.is_empty() {
        return Err(context_invalid(
            "execution tokens cannot be used for historical inspection",
        ));
    }
    Ok(())
}

fn context_invalid(message: impl Into<String>) -> OkfError {
    OkfError::classified(FailureReason::ContextInvalid, message)
}

fn guidance(cli: &Cli, session: &ReadSession, operations: &[&str]) -> Result<()> {
    let operations = operations
        .iter()
        .map(|op| (*op).to_owned())
        .collect::<Vec<_>>();
    let mut receipts = CheckedReceipts::new();
    for raw in &cli.context {
        receipts = receipts.with_context_receipt(bundle::read_token(raw)?);
    }
    session.check_context_receipts(&receipts, &operations)?;
    let requested = session
        .bundles()
        .iter()
        .filter_map(|member| member.id())
        .collect::<Vec<_>>();
    let unavailable = session
        .bundles()
        .iter()
        .filter(|member| member.root().is_none())
        .filter_map(|member| member.id())
        .collect::<Vec<_>>();

    if cli.json && !session.snapshot_evidence().is_empty() {
        super::output_snapshot_evidence(session.snapshot_evidence())?;
    }
    if !unavailable.is_empty() {
        output::mark_partial("examination", "guidance-scope-unavailable");
        if cli.json {
            output::print_line(&json!({
                "kind": "guidance-scope",
                "requested": requested,
                "unavailable": unavailable,
                "complete": false,
            }))?;
        } else {
            eprintln!(
                "guidance unavailable for requested bundles: {}",
                unavailable.join(", ")
            );
        }
    }
    for context in session.load_guidance(&operations)? {
        let display = session
            .bundles()
            .iter()
            .find(|member| member.root() == Some(context.root.as_path()))
            .and_then(|member| member.guidance_display())
            .ok_or_else(|| {
                OkfError::Internal("guided bundle has no captured display settings".into())
            })?;
        let mode = match cli.guidance {
            Some(mode) => mode,
            None => crate::cli::GuidanceArg::from_display(if cli.json {
                &display.json
            } else {
                &display.text
            })?,
        };
        if mode != crate::cli::GuidanceArg::Off {
            bundle::print_incidental(context, mode, cli.json, true)?;
        }
    }
    Ok(())
}

fn deliver(result: &QueryResult, json: bool, format: RenderFormat, matching: bool) -> Result<i32> {
    let outcome = result.outcome();
    let examination = coverage(outcome.examination());
    let acquisition = coverage(outcome.acquisition());
    if source_consistency(result) == "immutable-revision" {
        output::mark_immutable_sources();
    }
    output::compiler_coverage(
        examination,
        if matching {
            examination
        } else {
            "not-applicable"
        },
        acquisition,
        acquisition,
    );
    for diagnostic in result.diagnostics() {
        output::mark_failure(0, diagnostic.code(), false);
    }
    let failures = failure_reasons(result);
    for reason in &failures {
        output::mark_failure(1, reason, false);
    }
    if json {
        output::print_query_result(&encode_result(result)?)?;
    } else {
        let rendered = render_query(result, RenderOptions::new(format, RenderProfile::Full))?;
        output::print_text(format_args!("{}", rendered.content()))?;
    }
    Ok(i32::from(!failures.is_empty()))
}

fn source_consistency(result: &QueryResult) -> &'static str {
    let scope = result.baseline().scope();
    if !scope.is_empty()
        && scope.iter().all(|member| {
            member
                .observed_version()
                .is_some_and(|version| version != "working-tree")
        })
    {
        "immutable-revision"
    } else {
        "working-tree"
    }
}

fn failure_reasons(result: &QueryResult) -> Vec<&'static str> {
    let mut reasons = Vec::new();
    if result.outcome().execution() == Execution::Cancelled {
        reasons.push("query-cancelled");
    }
    for (status, reason) in [
        (Satisfaction::Failed, "query-requirements-failed"),
        (Satisfaction::Unknown, "query-requirements-unknown"),
    ] {
        if result
            .requirements()
            .iter()
            .any(|requirement| requirement.status() == status)
        {
            reasons.push(reason);
        }
    }
    reasons
}

fn coverage(coverage: Coverage) -> &'static str {
    match coverage {
        Coverage::Complete => "complete",
        Coverage::Partial => "partial",
        _ => "not-applicable",
    }
}
