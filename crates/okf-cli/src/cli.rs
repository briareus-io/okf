//! clap command tree, groups, global `--json`. `okf schema` is derived from this tree.
use clap::{Args, CommandFactory, Parser, Subcommand, ValueEnum};
pub use okf_core::operation::{
    supports_bundle, supports_catalog, supports_context, supports_guidance, supports_revision,
    supports_scope, supports_selection,
};

/// Open Knowledge Format harness — deterministic hands over markdown + YAML bundles.
#[derive(Debug, Parser)]
#[command(name = "okf", version, about, long_about = None)]
pub struct Cli {
    /// Emit NDJSON instead of human text or a bare artifact; schema is always NDJSON.
    #[arg(long, global = true)]
    pub json: bool,

    /// Bind execution to a previously issued bundle selection token (@file supported).
    #[arg(long, global = true)]
    pub selection: Option<String>,

    /// Select an explicitly registered bundle identity (paths keep separate meanings).
    #[arg(long, global = true)]
    pub bundle_id: Option<String>,
    /// Add a registered bundle to the examination scope (repeatable).
    #[arg(long = "scope-bundle", global = true)]
    pub scope_bundle: Vec<String>,
    /// Examine every locally available registered bundle.
    #[arg(long, global = true, conflicts_with = "scope_bundle")]
    pub catalog_scope: bool,
    /// Inspect a locally available Git revision; never fetches missing objects.
    #[arg(long, global = true)]
    pub revision: Option<String>,
    /// Select a catalog explicitly; relative paths are resolved from the invocation directory.
    #[arg(long, global = true)]
    pub catalog: Option<String>,
    /// Incidental guidance delivery; explicit context requests always return selected instructions.
    #[arg(long, global = true, value_enum)]
    pub guidance: Option<GuidanceArg>,
    /// Check a previously loaded context token before execution (repeat per scoped bundle; @file supported).
    #[arg(long, global = true)]
    pub context: Vec<String>,
    /// Inspect the consumer repository and its catalog/lock at this revision.
    #[arg(long, global = true, conflicts_with = "revision")]
    pub workspace_revision: Option<String>,
    /// Inspect a registered bundle at an exact local commit, ID=COMMIT (repeatable).
    #[arg(long, global = true, conflicts_with = "revision")]
    pub bundle_revision: Vec<String>,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    // ---- META ----
    /// Manage private local feedback, aggregate reports, and reviewed exports.
    #[command(subcommand)]
    Learn(crate::learn::LearnCmd),
    /// Print machine-readable CLI metadata (all commands, args, output shapes) as NDJSON.
    Schema,
    /// List effective catalog registrations, locations, and availability.
    Catalog(CatalogArgs),
    /// Inspect portable bundle configuration, guidance, and support resources.
    #[command(subcommand)]
    Bundle(BundleCmd),
    /// Print the CLI and OKF specification versions. JSON also lists supported formats and capabilities.
    Version,

    // ---- QUERY ----
    /// List concepts within the selected scope and scan budget.
    List(SearchArgs),
    /// Search concepts by type, tag, text, and/or frontmatter field.
    Search(SearchArgs),
    /// Run a saved read chain or a versioned context query.
    Query(SavedQueryArgs),
    /// Acquire a keyed batch of explicitly requested concept passages and metadata.
    Read(ExactReadArgs),
    /// Show one concept's content, heading outline, or selected line range.
    Show(ShowArgs),
    /// Show a directory's index.md, synthesizing it when absent.
    Browse(BrowseArgs),
    /// Concepts that link to a given concept.
    Backlinks {
        #[command(flatten)]
        args: RelationshipArgs,
        /// Render concept tables with tab-separated cells and no padding.
        #[arg(long)]
        no_align: bool,
    },
    /// List the direct concept links defined by one concept.
    Links(RelationshipArgs),
    /// Render the link graph (or a bounded rooted neighborhood) as mermaid/dot/graphml.
    Graph(GraphArgs),
    /// Resolve a link/concept-id to a concrete bundle-relative file path.
    Resolve(ResolveArgs),
    /// List, resolve, retrieve, or write path-valued bundle artifacts without executing them.
    #[command(subcommand)]
    Artifact(ArtifactCmd),
    /// Inspect Attested Computation contracts without executing them.
    #[command(subcommand)]
    Computation(ComputationCmd),

    // ---- CHECK ----
    /// Walk a bundle and report the candidate files that would be analyzed.
    Scan(FailOnArgs),
    /// Inventory every regular source file without parsing it as an OKF concept.
    SourceScan(SourceScanArgs),
    /// Conformance validation — the spec's three hard rules only.
    Validate(ValidateArgs),
    /// Advisory checks (broken links, missing fields, orphans, ontology violations).
    Lint(LintArgs),
    /// Drift detection: recorded vs. recomputed source fingerprints (+ `stale_after`).
    Stale(StaleArgs),
    /// Impact query: concepts needing review given a set of changed links.
    Affected(AffectedArgs),
    /// Concept-level diff of the working tree vs a git ref.
    Diff(DiffArgs),
    /// Bundle summary: counts by type, trust distribution, orphans.
    Stats(FailOnArgs),
    /// Diagnose compatibility and safely repair an existing bundle for OKF v0.2.
    Doctor(DoctorArgs),

    // ---- MUTATE ----
    /// Create a new empty OKF bundle.
    Init(InitArgs),
    /// Add a new concept document, scaffolded from the ontology.
    Add(AddArgs),
    /// Edit a concept losslessly and invalidate its prior verification.
    Edit(EditArgs),
    /// Format YAML and opt-in Markdown prose without changing verification.
    Format(FormatArgs),
    /// Move/rename a concept and rewrite every inbound link.
    Mv(MvArgs),
    /// Remove a concept; refuse if backlinks would dangle unless `--force`.
    Rm(RmArgs),
    /// Append a `verified` entry (the write-side of trust).
    Verify(VerifyArgs),
    /// Re-record source fingerprints after a change is acknowledged.
    Refresh(RefreshArgs),

    // ---- MUTATE / QUERY: ontology ----
    /// Inspect or edit the tool-local `ontology.yaml`.
    #[command(subcommand)]
    Ontology(OntologyCmd),

    /// Preview, apply, or recover coordinated single-bundle changes.
    #[command(subcommand)]
    Changeset(ChangeSetCmd),

    /// Copy and transform selected knowledge between bundles, preserving the source.
    #[command(subcommand, visible_aliases = ["push", "pull", "publish"])]
    Transfer(TransferCmd),

    // ---- RENDER ----
    /// Generate documentation from a bundle.
    Docs(DocsArgs),
    /// Render a saved context compiler result without accessing its source bundles.
    Render(RenderQueryArgs),
}

#[derive(Debug, Subcommand)]
pub enum OntologyCmd {
    /// List the defined concept types.
    List(BundleArgs),
    /// Show one concept type and its rules.
    Show(OntShowArgs),
    /// Define a new concept type with structured fields, references, and relationships.
    Add(OntEditArgs),
    /// Modify an existing concept type and its named declarations.
    Update(OntEditArgs),
    /// Remove a concept type.
    Remove(OntRemoveArgs),
    /// Add, replace, or remove reusable field-type definitions.
    #[command(subcommand)]
    FieldType(OntFieldTypeCmd),
    /// Apply coordinated concept and reusable field-type changes atomically.
    Apply(OntApplyArgs),
}

#[derive(Debug, Subcommand)]
pub enum OntFieldTypeCmd {
    /// List reusable field-type definitions.
    List(BundleArgs),
    /// Show a reusable field-type definition and its effective fields.
    Show(OntShowArgs),
    /// Define a new reusable field type.
    Add(OntFieldTypeEditArgs),
    /// Replace an existing reusable field type completely.
    Update(OntFieldTypeEditArgs),
    /// Remove a reusable field type if the resulting ontology remains valid.
    Remove(OntRemoveArgs),
}

#[derive(Debug, Subcommand)]
pub enum ArtifactCmd {
    /// List local artifacts and concepts under a bundle directory.
    List(ArtifactListArgs),
    /// Resolve any OKF path-valued resource with document context.
    Resolve(ArtifactResolveArgs),
    /// Retrieve a bounded local text artifact; binary files return metadata only.
    Show(ArtifactShowArgs),
    /// Create or replace a local artifact; citing source fingerprints remain unchanged.
    Put(ArtifactPutArgs),
}

#[derive(Debug, Subcommand)]
pub enum ComputationCmd {
    /// Check and display a computation contract; never executes code.
    Check(IdArgs),
}

#[derive(Debug, Args)]
pub struct CatalogArgs {
    #[command(subcommand)]
    pub command: Option<CatalogCmd>,
}
#[derive(Debug, Subcommand)]
pub enum CatalogCmd {
    /// Materialize exact accepted revisions; --check performs offline verification only.
    Sync(CatalogSyncArgs),
    /// Plan an upstream update, or explicitly apply a saved reviewed plan.
    Update(CatalogUpdateArgs),
}
#[derive(Debug, Args)]
pub struct CatalogSyncArgs {
    /// Check offline whether the accepted revisions are available locally, without fetching or rebuilding them.
    #[arg(long, conflicts_with = "rebuild")]
    pub check: bool,
    /// Quarantine damaged cache entries and rematerialize the selected dependencies at their accepted revisions.
    #[arg(long, conflicts_with = "check")]
    pub rebuild: bool,
}
#[derive(Debug, Args)]
pub struct CatalogUpdateArgs {
    /// Write the proposed dependency revisions and impact report to a new plan file. The catalog lock stays unchanged. Omit to save the plan in the cache.
    #[arg(long, conflicts_with = "apply")]
    pub plan: Option<String>,
    /// Read a reviewed plan file, recheck its inputs, and update the catalog lock to the exact revisions in the plan.
    #[arg(long, conflicts_with = "plan")]
    pub apply: Option<String>,
    /// With --apply, accept the update even if some consumer impact could not be examined. Compatibility, integrity, and stale-plan checks still apply.
    #[arg(long, requires = "apply")]
    pub allow_incomplete_impact: bool,
}
#[derive(Debug, Subcommand)]
pub enum BundleCmd {
    /// Select a bundle without reading transactional bundle contents.
    Select(BundleArgs),
    /// Return effective settings and selected agent guidance without running a workflow.
    Context(BundleContextArgs),
    /// Validate the manifest and explicitly declared local resources.
    Validate(BundleArgs),
    /// Explicitly inspect support resources hidden from knowledge discovery.
    #[command(subcommand)]
    Resource(BundleResourceCmd),
}
#[derive(Debug, Args)]
pub struct BundleContextArgs {
    /// Path to the bundle directory. Omit to use the selected bundle.
    pub bundle: Option<String>,
    /// Load the guidance applicable to this CLI operation, e.g. query. Repeat for a task that uses several operations.
    #[arg(long)]
    pub operation: Vec<String>,
    /// Expand a guidance rule for inspection, including optional reference material (repeatable).
    #[arg(long)]
    pub rule: Vec<String>,
    /// Load the named manifest workflow’s instructions, resources, and declared outputs for inspection.
    #[arg(long)]
    pub workflow: Vec<String>,
    /// Show every declared rule and workflow for inspection, including those outside a particular task.
    #[arg(long, conflicts_with_all = ["operation", "workflow", "rule", "token", "check_token"])]
    pub all: bool,
    /// Render concise guidance, workflow resources, outputs, and saved queries. Conflicts with --json, --settings-detail, and --check-token.
    #[arg(long, value_enum, conflicts_with_all = ["json", "settings_detail", "check_token"])]
    pub format: Option<BundleFormatArg>,
    /// Settings projection; full preserves the complete JSON contract, compact shows relevant values.
    #[arg(long, value_enum, default_value = "full")]
    pub settings_detail: SettingsDetailArg,
    /// Show delivered instruction bytes per section and totals (not estimated tokens).
    #[arg(long)]
    pub stats: bool,
    /// Advisory byte budget for delivered mandatory instructions; never truncates instructions.
    #[arg(long)]
    pub guidance_budget: Option<usize>,
    /// Issue a stateless context token after complete applicable instruction delivery.
    #[arg(long)]
    pub token: bool,
    /// Check a token without executing an operation; optional --operation checks coverage too.
    #[arg(long, conflicts_with_all = ["token", "workflow", "rule", "inputs", "query"])]
    pub check_token: Option<String>,
    /// JSON input object or @file; values remain typed data.
    #[arg(long)]
    pub inputs: Option<String>,
    /// JSON query object or @file; resolve without executing the query.
    #[arg(long)]
    pub query: Option<String>,
}
#[derive(Debug, Subcommand)]
pub enum BundleResourceCmd {
    /// Inventory support files and the manifest without loading instruction bodies.
    List(BundleArgs),
    /// Read a bounded support file without executing it.
    Show(BundleResourceShowArgs),
}
#[derive(Debug, Args)]
pub struct BundleResourceShowArgs {
    /// Bundle-relative path to okf-bundle.yaml or a file under .okf-bundle/.
    pub resource: String,
    /// Path to the bundle directory. Omit to use the selected bundle.
    pub bundle: Option<String>,
    /// Read at most this many bytes from the start of the file, before selecting lines. Larger resources are marked truncated.
    #[arg(long, default_value_t = 65536)]
    pub max_bytes: usize,
    /// Show an inclusive, one-based line range from the text read, e.g. 3:7.
    #[arg(long)]
    pub lines: Option<String>,
}
#[derive(Debug, Args)]
pub struct ValidateArgs {
    /// Path to the bundle directory. Omit to use the selected bundle.
    pub bundle: Option<String>,
    /// Core preserves OKF v0.2 file boundaries; bundle excludes the support namespace.
    #[arg(long, value_enum, default_value = "core")]
    pub profile: ValidationProfileArg,
}
#[derive(Debug, Args, Clone, Default)]
pub struct EdgeFilterArgs {
    /// Match the relationship label authored on the source, e.g. uses. This label stays the same when following an edge backwards.
    #[arg(long)]
    pub kind: Vec<String>,
    /// Match the inverse label declared in the ontology, e.g. used-by for an authored uses relationship.
    #[arg(long)]
    pub inverse_kind: Vec<String>,
    /// Match the exact concept type at the other end of the edge: the target when following outgoing links, the source for incoming links.
    #[arg(long)]
    pub related_type: Vec<String>,
    /// Match the name of the relationship rule in the source concept’s ontology.
    #[arg(long)]
    pub rule: Vec<String>,
    /// Require a condition on attributes of the same relationship occurrence, e.g. 'required=true'. Repeat to require all conditions.
    #[arg(long)]
    pub edge_filter: Vec<String>,
    /// Require a metadata condition on the concept at the other end, e.g. 'audience=user'. Repeat to require all conditions.
    #[arg(long)]
    pub related_filter: Vec<String>,
    /// Load a named relationship-filter preset from the bundle manifest. Explicit filters replace the corresponding preset categories.
    #[arg(long)]
    pub preset: Option<String>,
    /// Drop an inherited preset category: kind, inverse-kind, related-type, rule, edge, or related. Repeat for additional categories.
    #[arg(long, value_parser=["kind","inverse-kind","related-type","rule","edge","related"])]
    pub clear_filter: Vec<String>,
}
#[derive(Debug, Args)]
pub struct RelationshipArgs {
    /// Concept ID whose outgoing links or incoming backlinks to inspect.
    pub concept: String,
    /// Path to the bundle directory. Omit to use the selected bundle.
    pub bundle: Option<String>,
    /// Include individual relationship occurrences with their labels, field paths, and attributes.
    #[arg(long)]
    pub details: bool,
    #[command(flatten)]
    pub filters: EdgeFilterArgs,
    /// Return at most this many results after filtering. Use a positive count.
    #[arg(long)]
    pub limit: Option<usize>,
    /// Skip this many filtered results before returning the page. Requires --limit.
    #[arg(long, default_value_t = 0, requires = "limit")]
    pub offset: usize,
    /// Examine at most this many concept documents. A partial scan can leave additional matches unknown.
    #[arg(long, conflicts_with = "full_scan")]
    pub scan_limit: Option<usize>,
    /// Examine every eligible document in the selected scope. A result limit still controls the returned page.
    #[arg(long)]
    pub full_scan: bool,
}

/// A bare bundle positional, shared by commands that take no other argument.
#[derive(Debug, Args)]
pub struct BundleArgs {
    /// Bundle directory.
    pub bundle: Option<String>,
}

#[derive(Debug, Args)]
pub struct ExactReadArgs {
    /// Primary bundle directory.
    pub bundle: Option<String>,
    /// Version 1 exact request document: inline YAML/JSON, @file, or stdin (-).
    #[arg(long)]
    pub from: String,
    /// Positive retained passage byte limit.
    #[arg(long, value_parser = parse_positive_usize)]
    pub passage_bytes: Option<usize>,
    /// Require the evaluation to match a saved exact result stream (@file or stdin).
    #[arg(long)]
    pub expect: Option<String>,
}

fn parse_positive_usize(value: &str) -> Result<usize, String> {
    value
        .parse::<usize>()
        .ok()
        .filter(|value| *value > 0)
        .ok_or_else(|| "expected a positive integer".into())
}

#[derive(Debug, Args)]
pub struct SourceScanArgs {
    /// Source directory to inventory; it need not be an OKF bundle.
    pub directory: String,
}

#[derive(Debug, Args)]
pub struct SearchArgs {
    /// Apply a named list or search preset from the bundle manifest before command-line filters.
    #[arg(long)]
    pub preset: Option<String>,
    /// Drop an inherited query filter: type, tag, text, field, or facet-filter. Repeat for additional categories.
    #[arg(long, value_parser=["type","tag","text","field","facet-filter"])]
    pub clear_filter: Vec<String>,
    /// During relationship expansion, keep edges with this authored relationship label.
    #[arg(long)]
    pub expand_kind: Vec<String>,
    /// During expansion, keep edges with this inverse label in the ontology.
    #[arg(long)]
    pub expand_inverse_kind: Vec<String>,
    /// During expansion, keep related concepts with this exact type.
    #[arg(long)]
    pub expand_related_type: Vec<String>,
    /// During expansion, require a condition on the relationship’s attributes, e.g. 'required=true'.
    #[arg(long)]
    pub expand_edge_filter: Vec<String>,
    /// During expansion, require a condition on the related concept’s metadata, e.g. 'audience=user'.
    #[arg(long)]
    pub expand_related_filter: Vec<String>,
    /// Bundle directory.
    pub bundle: Option<String>,
    /// Filter by exact concept `type`.
    #[arg(long = "type")]
    pub type_: Option<String>,
    /// Filter by membership in the concept's `tags`.
    #[arg(long = "tag")]
    pub tag: Option<String>,
    /// Text query (repeatable). Repeated phrases use AND semantics by default.
    #[arg(long = "text")]
    pub text: Vec<String>,
    /// Text matching: phrase, all tokens, any token, or literal source text.
    #[arg(long = "match", value_enum, default_value_t = SearchMatchArg::Phrase)]
    pub match_mode: SearchMatchArg,
    /// Text fields to search (comma-separated or repeatable).
    #[arg(
        long = "in",
        value_enum,
        value_delimiter = ',',
        default_value = "id,title,description,body"
    )]
    pub in_: Vec<SearchFieldArg>,
    /// Result order: deterministic relevance or concept id.
    #[arg(long, value_enum, default_value_t = SearchSortArg::Relevance)]
    pub sort: SearchSortArg,
    /// Return at most this many results after all filters and sorting.
    #[arg(long)]
    pub limit: Option<usize>,
    /// Filter by a frontmatter field, `key=value` (repeatable; AND).
    #[arg(long = "field")]
    pub field: Vec<String>,
    /// Typed selector condition: =, !=, [not] in, exists, absent, is [not] null; join with OR (repeatable; AND).
    #[arg(long)]
    pub facet_filter: Vec<String>,
    /// Emit JSON facets over all matches, before pagination.
    #[arg(long)]
    pub facets: bool,
    /// Facet selector (repeatable); does not bypass high cardinality guard.
    #[arg(long)]
    pub facet: Vec<String>,
    /// Start page at this nonnegative offset; requires a positive limit.
    #[arg(long, requires = "limit")]
    pub offset: Option<usize>,
    /// Maximum examined documents across scope (positive).
    #[arg(long, conflicts_with = "full_scan")]
    pub scan_limit: Option<usize>,
    /// Examine the entire selected scope without a document scan budget.
    #[arg(long, conflicts_with = "scan_limit")]
    pub full_scan: bool,
    /// Explicit metadata projection selector (repeatable). Computed fields: $id, $bundle, $version, $trust_tier, $effective_status.
    #[arg(long)]
    pub project: Vec<String>,
    /// Render concept tables with tab-separated cells and no padding.
    #[arg(long)]
    pub no_align: bool,
    /// Human output column selector (repeatable).
    #[arg(long = "columns", alias = "column", value_delimiter = ',')]
    pub column: Vec<String>,
    /// Named bundle display view.
    #[arg(long)]
    pub view: Option<String>,
    /// Expand selected outbound relationship rule (repeatable).
    #[arg(long, conflicts_with = "no_expand")]
    pub expand: Vec<String>,
    /// Disable configured human view expansion.
    #[arg(long)]
    pub no_expand: bool,
    /// Metadata selector for related targets (repeatable).
    #[arg(long)]
    pub target_field: Vec<String>,
    /// Maximum edge occurrences per primary hit (1..100).
    #[arg(long, default_value_t = 10)]
    pub expansion_edges: usize,
    /// Maximum distinct target payloads per query (1..1000).
    #[arg(long, default_value_t = 100)]
    pub expansion_targets: usize,
    /// Maximum serialized expansion bytes (1..1048576).
    #[arg(long, default_value_t = 262144)]
    pub expansion_bytes: usize,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum SearchMatchArg {
    Phrase,
    All,
    Any,
    Literal,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum SearchFieldArg {
    Id,
    Title,
    Description,
    Body,
    Frontmatter,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum SearchSortArg {
    Relevance,
    Id,
}

#[derive(Debug, Args)]
pub struct IdArgs {
    /// Attested Computation concept ID, e.g. computations/monthly-total.
    pub concept: String,
    /// Bundle directory.
    pub bundle: Option<String>,
    /// Show individual semantic relationship occurrences and configured inverse labels.
    #[arg(long)]
    pub details: bool,
}

#[derive(Debug, Args)]
pub struct SavedQueryArgs {
    /// Saved query name in the primary bundle manifest.
    pub name: String,
    /// Starting concept for a concept-start query.
    pub concept: Option<String>,
    /// Path to the primary bundle.
    #[arg(long)]
    pub bundle: Option<String>,
    /// Filter by exact concept `type`.
    #[arg(long = "type")]
    pub type_: Option<String>,
    /// Filter by membership in the concept's `tags`.
    #[arg(long = "tag")]
    pub tag: Option<String>,
    /// Text query (repeatable). Repeated phrases use AND semantics by default.
    #[arg(long = "text")]
    pub text: Vec<String>,
    /// Text matching: phrase, all tokens, any token, or literal source text.
    #[arg(long = "match", value_enum, default_value_t = SearchMatchArg::Phrase)]
    pub match_mode: SearchMatchArg,
    /// Text fields to search (comma-separated or repeatable).
    #[arg(
        long = "in",
        value_enum,
        value_delimiter = ',',
        default_value = "id,title,description,body"
    )]
    pub in_: Vec<SearchFieldArg>,
    /// Result order: deterministic relevance or concept id.
    #[arg(long, value_enum, default_value_t = SearchSortArg::Relevance)]
    pub sort: SearchSortArg,
    /// Return at most this many results after all filters and sorting.
    #[arg(long)]
    pub limit: Option<usize>,
    /// Filter by a frontmatter field, `key=value` (repeatable; AND).
    #[arg(long = "field")]
    pub field: Vec<String>,
    /// Typed selector condition: =, !=, [not] in, exists, absent, is [not] null; join with OR (repeatable; AND).
    #[arg(long)]
    pub facet_filter: Vec<String>,
    /// Start page at this nonnegative offset; requires a positive limit.
    #[arg(long, requires = "limit")]
    pub offset: Option<usize>,
    /// Maximum examined documents across scope (positive).
    #[arg(long, conflicts_with = "full_scan")]
    pub scan_limit: Option<usize>,
    /// Examine the entire selected scope without a document scan budget.
    #[arg(long, conflicts_with = "scan_limit")]
    pub full_scan: bool,
    /// Explicit metadata projection selector (repeatable). Computed fields: $id, $bundle, $version, $trust_tier, $effective_status.
    #[arg(long)]
    pub project: Vec<String>,
    /// Read the body of each matching concept.
    #[arg(long, conflicts_with_all=["outline","section","project"])]
    pub body: bool,
    /// Read the heading outline of each matching concept.
    #[arg(long, conflicts_with_all=["section","project"])]
    pub outline: bool,
    /// Full heading path as a JSON array of titles.
    #[arg(long, conflicts_with="project", value_parser=parse_heading_path)]
    pub section: Option<HeadingPath>,
    /// V2 only. Declared parameter values as YAML/JSON, inline, @file, or stdin (-).
    #[arg(long)]
    pub inputs: Option<String>,
    /// V2 only. Timezone-aware RFC3339 evaluation instant, for selected sources.
    #[arg(long)]
    pub at: Option<String>,
    /// V2 only. Positive retained passage byte limit.
    #[arg(long, value_parser = parse_positive_usize)]
    pub passage_bytes: Option<usize>,
    /// V2 only. Include bounded evaluation explanation in the acquired result.
    #[arg(long)]
    pub explain: bool,
    /// V2 only. Compare to an earlier acquired result stream (@file or stdin).
    #[arg(long)]
    pub expect: Option<String>,
    /// V2 only. Render the acquired result for an agent or as Markdown.
    #[arg(long, value_enum, conflicts_with = "json")]
    pub format: Option<QueryFormatArg>,
}

#[derive(Debug, Args)]
pub struct RenderQueryArgs {
    /// Complete stream from a v2 query or exact read, from @file or stdin (-).
    #[arg(long)]
    pub from: String,
    /// Render for an agent or as Markdown.
    #[arg(long, value_enum, default_value_t = QueryFormatArg::Agent)]
    pub format: QueryFormatArg,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum QueryFormatArg {
    Agent,
    Md,
}

#[derive(Clone, Debug)]
pub struct HeadingPath(pub Vec<String>);
fn parse_heading_path(raw: &str) -> Result<HeadingPath, String> {
    let path: Vec<String> =
        serde_json::from_str(raw).map_err(|_| "expected a JSON array of heading titles")?;
    if path.is_empty() || path.iter().any(|s| s.trim().is_empty()) {
        return Err("heading path must contain nonempty titles".into());
    }
    Ok(HeadingPath(path))
}

#[derive(Debug, Args)]
pub struct ShowArgs {
    /// Select a Markdown section by its full JSON heading path.
    #[arg(long, conflicts_with_all=["project","outline","lines","numbered","body"],value_parser=parse_heading_path)]
    pub section: Option<HeadingPath>,
    /// Concept id (leading slash optional), e.g. `tables/customers`.
    pub concept: String,
    /// Bundle directory.
    pub bundle: Option<String>,
    /// Show only the Markdown heading outline with 1-based document line numbers.
    #[arg(long, conflicts_with = "lines")]
    pub outline: bool,
    /// Show only an inclusive 1-based document line range, `START:END` (or one line, `N`).
    #[arg(long, value_name = "START:END", conflicts_with = "outline")]
    pub lines: Option<String>,
    /// Print document line numbers (including frontmatter); excludes the display header.
    #[arg(short = 'n', long, conflicts_with_all = ["outline", "body"])]
    pub numbered: bool,
    /// Print only the raw Markdown body, without frontmatter or display headers.
    #[arg(long, conflicts_with_all = ["outline", "lines", "numbered"])]
    pub body: bool,
    /// Explicit metadata projection selector (repeatable). Computed fields: $id, $bundle, $version, $trust_tier, $effective_status.
    #[arg(long, conflicts_with_all = ["body", "outline", "lines", "numbered"])]
    pub project: Vec<String>,
}

#[derive(Debug, Args)]
pub struct BrowseArgs {
    /// Bundle directory.
    pub bundle: Option<String>,
    /// Directory within the bundle to browse. Use / for its root.
    #[arg(long, default_value = "/")]
    pub directory: String,
}

#[derive(Debug, Args)]
pub struct GraphArgs {
    #[command(flatten)]
    pub filters: EdgeFilterArgs,
    /// Bundle directory.
    pub bundle: Option<String>,
    /// Optional concept at the neighborhood root; without one, render the entire graph.
    #[arg(long = "root")]
    pub concept: Option<String>,
    /// Choose the graph encoding: mermaid, dot, or graphml.
    #[arg(long, value_enum, default_value = "mermaid")]
    pub format: GraphFormatArg,
    /// Follow links to their targets (outgoing), back to their sources (incoming), or in both directions (both).
    #[arg(long, value_enum, default_value = "outgoing")]
    pub direction: GraphDirectionArg,
    /// Stop after this many hops from --root. Use 0 for the root alone or 1 for direct neighbors. Omit for unlimited depth.
    #[arg(long, requires = "concept")]
    pub depth: Option<usize>,
}

#[derive(Debug, Args)]
pub struct ResolveArgs {
    /// Link or concept id to resolve.
    pub link: String,
    /// Bundle directory.
    pub bundle: Option<String>,
    /// Resolve a relative link against this containing concept id.
    #[arg(long)]
    pub from: Option<String>,
}

#[derive(Debug, Args)]
pub struct ArtifactListArgs {
    /// Bundle root directory; use --directory to select a directory within the bundle.
    pub bundle: Option<String>,
    /// Bundle-relative directory to inventory.
    #[arg(long, default_value = "references")]
    pub directory: String,
    /// Exclude concepts, retaining opaque artifacts and reserved files.
    #[arg(long)]
    pub exclude_concepts: bool,
    /// Compute SHA-256 digests (reads each file).
    #[arg(long)]
    pub digest: bool,
}

#[derive(Debug, Args)]
pub struct ArtifactResolveArgs {
    /// Resource path, URL, or scope descriptor.
    pub resource: String,
    /// Bundle directory.
    pub bundle: Option<String>,
    /// Resolve a relative resource against this declaring concept id.
    #[arg(long)]
    pub from: Option<String>,
}

#[derive(Debug, Args)]
pub struct ArtifactShowArgs {
    /// Artifact path relative to the bundle root, or to --from when provided.
    pub resource: String,
    /// Bundle directory.
    pub bundle: Option<String>,
    /// Resolve a relative resource against this declaring concept id.
    #[arg(long)]
    pub from: Option<String>,
    /// Retrieve only an inclusive, one-based START:END line range.
    #[arg(long, value_name = "START:END")]
    pub lines: Option<String>,
    /// Maximum bytes read into output.
    #[arg(long, default_value_t = 65_536)]
    pub max_bytes: usize,
    /// Request remote retrieval; unavailable unless built with url-sources and allowed by policy.
    #[arg(long)]
    pub fetch: bool,
}

#[derive(Debug, Args)]
pub struct ArtifactPutArgs {
    /// Destination path relative to the bundle root (opaque or reserved artifacts only).
    pub resource: String,
    /// Read artifact bytes from @file (file path is relative to the current directory).
    #[arg(value_name = "@FILE")]
    pub input: String,
    /// Bundle directory.
    pub bundle: Option<String>,
    /// Require a new destination file.
    #[arg(long, conflicts_with = "replace")]
    pub create_only: bool,
    /// Allow replacement of an existing artifact, leaving source fingerprints for drift checks.
    #[arg(long, conflicts_with = "create_only")]
    pub replace: bool,
}

#[derive(Debug, Args)]
pub struct LintArgs {
    /// Bundle directory.
    pub bundle: Option<String>,
    /// Compare findings with a saved lint baseline.
    #[arg(long, conflicts_with_all = ["write_baseline", "baseline_ref", "fix"])]
    pub baseline: Option<std::path::PathBuf>,
    /// Atomically save all findings from a complete lint run.
    #[arg(long, conflicts_with_all = ["baseline_ref", "fix"])]
    pub write_baseline: Option<std::path::PathBuf>,
    /// Compare with the workspace catalog, lock and bundles at this exact local Git revision.
    #[arg(long, conflicts_with = "fix")]
    pub baseline_ref: Option<String>,
    /// Reorder frontmatter in the selected bundle when the frontmatter-order rule is enabled.
    #[arg(long)]
    pub fix: bool,
    /// Severity threshold that makes the run fail (exit 1): never|info|warn|error|any.
    #[arg(long = "fail-on", value_enum, default_value = "error")]
    pub fail_on: Option<FailOnArg>,
}

#[derive(Debug, Args)]
pub struct FailOnArgs {
    /// Bundle directory.
    pub bundle: Option<String>,
    /// Fail on any result: never or any; info/warn/error are compatibility aliases.
    #[arg(long = "fail-on", value_enum, default_value = "never")]
    pub fail_on: Option<FailOnArg>,
}

#[derive(Debug, Args)]
pub struct StaleArgs {
    /// Bundle directory.
    pub bundle: Option<String>,
    /// Existing discovery failure threshold; state policy is separate.
    #[arg(
        long = "fail-on",
        value_enum,
        default_value = "never",
        conflicts_with = "fail_on_state"
    )]
    pub fail_on: Option<FailOnArg>,
    /// Display only these source-health states (comma-separated or repeatable).
    #[arg(long, value_enum, value_delimiter = ',')]
    pub only: Vec<SourceState>,
    /// Emit a count of examined, displayed, and omitted findings.
    #[arg(long)]
    pub summary: bool,
    /// Exit 1 when an examined finding matches a listed state, including findings hidden by --only.
    #[arg(long = "fail-on-state", value_enum, value_delimiter = ',')]
    pub fail_on_state: Vec<SourceState>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, ValueEnum)]
pub enum SourceState {
    Drifted,
    Unrecorded,
    Missing,
    Unavailable,
    Unsupported,
    Expired,
}
impl SourceState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Drifted => "drifted",
            Self::Unrecorded => "unrecorded",
            Self::Missing => "missing",
            Self::Unavailable => "unavailable",
            Self::Unsupported => "unsupported",
            Self::Expired => "expired",
        }
    }
}

#[derive(Debug, Args)]
pub struct AffectedArgs {
    /// Bundle directory.
    pub bundle: Option<String>,
    /// A changed link/concept-id/resource (repeatable; use - to read stdin).
    #[arg(long = "changed", allow_hyphen_values = true)]
    pub changed: Vec<String>,
    /// Choose the base for changed paths: bundle (bundle root), repo (Git worktree root), or filesystem (current directory for relative paths).
    #[arg(long = "changed-base", value_enum, default_value_t = ChangedBase::Bundle)]
    pub changed_base: ChangedBase,
    /// Follow the cascade past direct dependents.
    #[arg(long)]
    pub transitive: bool,
    /// Cap hops with --transitive.
    #[arg(long, requires = "transitive")]
    pub depth: Option<usize>,
    /// Include exact heading reference and saved-query section consumers.
    #[arg(long)]
    pub heading_consumers: bool,
    /// Evaluate concept-start saved queries at this anchor (repeatable).
    #[arg(long, requires = "heading_consumers")]
    pub consumer_start: Vec<String>,
    /// Fail (exit 1) on any affected consumer: never | info | warn | error | any.
    #[arg(long = "fail-on", value_enum, default_value = "never")]
    pub fail_on: Option<FailOnArg>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, ValueEnum)]
pub enum ChangedBase {
    Bundle,
    Repo,
    Filesystem,
}

#[derive(Debug, Args)]
pub struct DiffArgs {
    /// Git ref to diff against (e.g. `HEAD`, a branch, or a commit).
    pub git_ref: String,
    /// Bundle directory.
    pub bundle: Option<String>,
    /// Fail (exit 1) on any change: never | info | warn | error | any.
    #[arg(long = "fail-on", value_enum, default_value = "never")]
    pub fail_on: Option<FailOnArg>,
}

#[derive(Debug, Args)]
#[command(group(clap::ArgGroup::new("doctor_repairs").args(["fix_safe", "normalize_relative_links"]).multiple(true)))]
pub struct DoctorArgs {
    /// During --migrate-config, map the legacy default bundle path to this catalog registration ID.
    #[arg(long, requires = "migrate_config")]
    pub default_bundle_id: Option<String>,
    /// Plan legacy TOML migration from this exact configuration file.
    #[arg(long, conflicts_with_all=["migration_apply", "fix_safe", "normalize_relative_links"])]
    pub migrate_config: Option<String>,
    /// Save a migration plan to this path.
    #[arg(long, requires = "migrate_config")]
    pub migration_plan: Option<String>,
    /// Explicitly apply a saved configuration migration plan.
    #[arg(long, conflicts_with_all=["migrate_config", "fix_safe", "normalize_relative_links"])]
    pub migration_apply: Option<String>,
    /// Bundle directory.
    pub bundle: Option<String>,
    /// Target OKF version.
    #[arg(long, default_value = "0.2", value_parser = ["0.2"])]
    pub target: String,
    /// Enable the allow-listed safe repair set.
    #[arg(long = "fix-safe")]
    pub fix_safe: bool,
    /// Explicitly normalize bare body links to their current document-relative targets; preview unless --yes.
    #[arg(long)]
    pub normalize_relative_links: bool,
    /// Show requested repairs without writing (the default without --yes).
    #[arg(long)]
    pub dry_run: bool,
    /// Confirm applying --fix-safe or --normalize-relative-links changes non-interactively.
    #[arg(long, requires = "doctor_repairs")]
    pub yes: bool,
}

#[derive(Debug, Args)]
pub struct InitArgs {
    /// Bundle directory to create.
    pub bundle: Option<String>,
    /// Title for the scaffolded root `index.md`.
    #[arg(long, conflicts_with = "no_index")]
    pub title: Option<String>,
    /// Do not scaffold a root `index.md`.
    #[arg(long = "no-index")]
    pub no_index: bool,
    /// Do not scaffold an `ontology.yaml`.
    #[arg(long = "no-ontology")]
    pub no_ontology: bool,
}

#[derive(Debug, Args)]
pub struct AddArgs {
    /// Bundle-relative path of the new concept (with or without `.md`).
    pub path: String,
    /// Bundle directory.
    pub bundle: Option<String>,
    /// Concept `type` (an ontology concept-type key). Optional with `--attested`.
    #[arg(long = "type")]
    pub type_: Option<String>,
    /// Concept title.
    #[arg(long)]
    pub title: Option<String>,
    /// Concept description.
    #[arg(long)]
    pub description: Option<String>,
    /// Replace the generated Markdown body. Use `@file` or `-` for stdin.
    #[arg(long)]
    pub body: Option<String>,
    /// Scaffold exact `type: Attested Computation`; requires `--runtime`.
    #[arg(long)]
    pub attested: bool,
    /// Set a custom scalar field at creation, `key=value` (repeatable).
    #[arg(long = "set")]
    pub set: Vec<String>,
    /// Replace a field with YAML: `key=value`, `key=@file`, or `key=-` (repeatable).
    #[arg(long = "set-yaml")]
    pub set_yaml: Vec<String>,
    /// Set an object path with a YAML value, e.g. `deadline.within=72` (repeatable).
    #[arg(long = "set-path")]
    pub set_path: Vec<String>,
    /// Validate and show the resulting diff without writing.
    #[arg(long)]
    pub dry_run: bool,
    /// Set a declared reference at creation, `key=link` (repeatable).
    #[arg(long = "ref")]
    pub reference: Vec<String>,
    /// Add a standard source, `resource=<path-or-uri>[,kind=<extension>][,id=...,...]`.
    #[arg(long = "add-source")]
    pub add_source: Vec<String>,
    /// Add a full source mapping as JSON/YAML or `@file` (repeatable).
    #[arg(long = "add-source-json")]
    pub add_source_json: Vec<String>,
    /// Runtime for an exact `type: Attested Computation`.
    #[arg(long)]
    pub runtime: Option<String>,
    /// Declared parameter `name:type[:required]` (repeatable).
    #[arg(long = "parameter")]
    pub parameter: Vec<String>,
    /// Path to the computation file for an Attested Computation.
    #[arg(long, conflicts_with = "inline_computation")]
    pub computation: Option<String>,
    /// Inline sanctioned computation text, literal, `@file`, or `-` for stdin.
    #[arg(long = "inline-computation", conflicts_with = "computation")]
    pub inline_computation: Option<String>,
    /// Executor instructions/code resource.
    #[arg(long = "executor-resource")]
    pub executor_resource: Option<String>,
    /// Required executor receipt field (repeatable).
    #[arg(long = "receipt")]
    pub receipt: Vec<String>,
    /// Deterministic attester code resource.
    #[arg(long = "attester-resource")]
    pub attester_resource: Option<String>,
    /// Actor that generated this content.
    #[arg(long = "generated-by")]
    pub generated_by: Option<String>,
    /// Require the ontology write gate even when bundle policy leaves it disabled.
    #[arg(long)]
    pub require_ontology_gate: bool,
}

fn parse_replace_operand(value: &str) -> Result<String, String> {
    // Keep an option such as --dry-run from becoming a missing replacement operand.
    let option = value.split_once('=').map_or(value, |(name, _)| name);
    if option == "-h" || option.starts_with("--") && !option.contains(char::is_whitespace) {
        return Err(format!(
            "expected replacement text, found option-like value {value:?}"
        ));
    }
    Ok(value.to_owned())
}

#[derive(Debug, Args)]
pub struct EditArgs {
    /// Concept id to edit.
    pub concept: String,
    /// Bundle directory.
    pub bundle: Option<String>,
    /// Set/update a scalar field, `key=value` (repeatable).
    #[arg(long = "set")]
    pub set: Vec<String>,
    /// Replace a field with YAML: `key=value`, `key=@file`, or `key=-` (repeatable).
    #[arg(long = "set-yaml")]
    pub set_yaml: Vec<String>,
    /// Set an object path with a YAML value, e.g. `deadline.within=72` (repeatable).
    #[arg(long = "set-path")]
    pub set_path: Vec<String>,
    /// Validate and show the resulting diff without writing.
    #[arg(long)]
    pub dry_run: bool,
    /// Remove a field entirely, `key` (repeatable).
    #[arg(long = "unset")]
    pub unset: Vec<String>,
    /// Delete an object path (repeatable); absent keys are a no-op.
    #[arg(long = "unset-path")]
    pub unset_path: Vec<String>,
    /// Apply an RFC 6902 JSON Patch to frontmatter, supplied as YAML, `@file`, or `-`.
    #[arg(long, allow_hyphen_values = true)]
    pub patch: Option<String>,
    /// Append an item to a list field, `key=value` (repeatable, idempotent).
    #[arg(long = "add")]
    pub add: Vec<String>,
    /// Remove matching item(s) from a list field, `key=value` (repeatable).
    #[arg(long = "remove")]
    pub remove: Vec<String>,
    /// Add a standard source, `resource=<path-or-uri>[,kind=<extension>][,id=...,...]`.
    #[arg(long = "add-source")]
    pub add_source: Vec<String>,
    /// Add a full source mapping as JSON/YAML or `@file` (repeatable).
    #[arg(long = "add-source-json")]
    pub add_source_json: Vec<String>,
    /// Remove sources matching `<path-or-uri>` or `resource=<path-or-uri>[,kind=<kind>]`
    /// (repeatable).
    #[arg(long = "remove-source")]
    pub remove_source: Vec<String>,
    /// Replace the whole body. Use `@file` to read a file or `-` for stdin.
    #[arg(long = "set-body")]
    pub set_body: Option<String>,
    /// Append a block to the body. Use `@file` or `-` (stdin).
    #[arg(long = "append-body")]
    pub append_body: Option<String>,
    /// Replace body text, `<old> <new>` (repeatable; defaults to exactly one match).
    #[arg(long = "replace", num_args = 2, value_names = ["OLD", "NEW"],
          allow_hyphen_values = true, value_parser = parse_replace_operand)]
    pub replace: Vec<String>,
    /// Replace every occurrence matched by `--replace`.
    #[arg(long, requires = "replace")]
    pub all: bool,
    /// Empty the body.
    #[arg(long = "clear-body")]
    pub clear_body: bool,
    /// Replace a section's content, `<heading> <text>` (repeatable). Text accepts `@file`/`-`.
    #[arg(long = "set-section", num_args = 2, value_names = ["HEADING", "TEXT"])]
    pub set_section: Vec<String>,
    /// Append to a section, `<heading> <text>` (repeatable). Text accepts `@file`/`-`.
    #[arg(long = "append-section", num_args = 2, value_names = ["HEADING", "TEXT"])]
    pub append_section: Vec<String>,
    /// Remove a section (heading + content), `<heading>` (repeatable).
    #[arg(long = "remove-section")]
    pub remove_section: Vec<String>,
    /// Rename a section heading, `<old> <new>` (repeatable).
    #[arg(long = "rename-section", num_args = 2, value_names = ["OLD", "NEW"])]
    pub rename_section: Vec<String>,
    /// Require the ontology write gate even when bundle policy leaves it disabled.
    #[arg(long)]
    pub require_ontology_gate: bool,
}

#[derive(Debug, Args)]
pub struct RefreshArgs {
    /// Concept id to refresh.
    pub concept: String,
    /// Bundle directory.
    pub bundle: Option<String>,
    /// Fail (exit 1) when any source is skipped: never | skipped | any.
    #[arg(long = "fail-on", value_enum, default_value = "never")]
    pub fail_on: Option<RefreshFailOn>,
    /// Require the ontology write gate even when bundle policy leaves it disabled.
    #[arg(long)]
    pub require_ontology_gate: bool,
}

#[derive(Debug, Args)]
pub struct MvArgs {
    /// Existing concept id.
    pub old: String,
    /// New concept id.
    pub new: String,
    /// Bundle directory.
    pub bundle: Option<String>,
    /// Require the ontology write gate even when bundle policy leaves it disabled.
    #[arg(long)]
    pub require_ontology_gate: bool,
}

#[derive(Debug, Args)]
pub struct RmArgs {
    /// Concept id to remove.
    pub concept: String,
    /// Bundle directory.
    pub bundle: Option<String>,
    /// Remove even if backlinks would dangle.
    #[arg(long)]
    pub force: bool,
    /// Require the ontology write gate even when bundle policy leaves it disabled.
    #[arg(long)]
    pub require_ontology_gate: bool,
}

#[derive(Debug, Args)]
pub struct VerifyArgs {
    /// Concept id to verify.
    pub concept: String,
    /// Bundle directory.
    pub bundle: Option<String>,
    /// The reviewing actor (e.g. `human:andrey` or `process:ci`).
    #[arg(long = "by")]
    pub by: String,
    /// Require the ontology write gate even when bundle policy leaves it disabled.
    #[arg(long)]
    pub require_ontology_gate: bool,
}

#[derive(Debug, Args)]
pub struct DocsArgs {
    /// Bundle directory.
    pub bundle: Option<String>,
    /// Output format: md|html|graphml|obsidian|index; pdf is retained but unavailable.
    #[arg(long, value_enum, default_value = "md")]
    pub format: DocsFormatArg,
}

#[derive(Debug, Args)]
pub struct OntShowArgs {
    /// Name of the definition to inspect.
    pub name: String,
    /// Bundle directory.
    pub bundle: Option<String>,
}

#[derive(Debug, Args)]
pub struct OntRemoveArgs {
    /// Name of the definition to remove.
    pub name: String,
    /// Bundle directory.
    pub bundle: Option<String>,
    /// Validate and preview the change without changing ontology.yaml.
    #[arg(long)]
    pub dry_run: bool,
    /// Examine every registered consumer of a shared ontology sidecar.
    #[arg(long)]
    pub check_dependent_bundles: bool,
    /// Require the ontology write gate even when bundle policy leaves it disabled.
    #[arg(long)]
    pub require_ontology_gate: bool,
}

#[derive(Debug, Args)]
pub struct OntEditArgs {
    /// Concept type name.
    pub name: String,
    /// Bundle directory.
    pub bundle: Option<String>,
    /// Description of the concept type.
    #[arg(long)]
    pub description: Option<String>,
    /// A typed field, `key:type[:required][:v1|v2|...]` (repeatable).
    #[arg(long = "field")]
    pub field: Vec<String>,
    /// A reference rule, `key:Target[|Target2]:cardinality` (repeatable).
    #[arg(long = "ref")]
    pub reference: Vec<String>,
    /// Remove a typed field (update only; repeatable).
    #[arg(long = "remove-field")]
    pub remove_field: Vec<String>,
    /// Remove a reference rule (update only; repeatable).
    #[arg(long = "remove-ref")]
    pub remove_reference: Vec<String>,
    /// A complete field declaration, key=YAML|@file|- (repeatable).
    #[arg(long)]
    pub field_yaml: Vec<String>,
    /// A complete reference declaration, key=YAML|@file|- (repeatable).
    #[arg(long)]
    pub ref_yaml: Vec<String>,
    /// A complete relationship declaration, key=YAML|@file|- (repeatable).
    #[arg(long)]
    pub relationship_yaml: Vec<String>,
    /// Remove a relationship (update only; repeatable).
    #[arg(long)]
    pub remove_relationship: Vec<String>,
    /// Merge a concept-type definition from inline YAML, @file, a file path, or stdin (-).
    #[arg(long, allow_hyphen_values = true)]
    pub from: Option<String>,
    /// Validate and preview the change without changing ontology.yaml.
    #[arg(long)]
    pub dry_run: bool,
    /// Mark the exact `Attested Computation` type as standard attested.
    #[arg(long)]
    pub attested: bool,
    /// Examine every registered consumer of a shared ontology sidecar.
    #[arg(long)]
    pub check_dependent_bundles: bool,
    /// Require the ontology write gate even when bundle policy leaves it disabled.
    #[arg(long)]
    pub require_ontology_gate: bool,
}

#[derive(Debug, Args)]
pub struct OntFieldTypeEditArgs {
    /// Reusable field-type name.
    pub name: String,
    /// Bundle directory.
    pub bundle: Option<String>,
    /// Complete field-type definition: inline YAML, @file, a file path, or stdin (-).
    #[arg(long, allow_hyphen_values = true)]
    pub from: String,
    /// Validate and preview the change without changing ontology.yaml.
    #[arg(long)]
    pub dry_run: bool,
    /// Examine every registered consumer of a shared ontology sidecar.
    #[arg(long)]
    pub check_dependent_bundles: bool,
    /// Require the ontology write gate even when bundle policy leaves it disabled.
    #[arg(long)]
    pub require_ontology_gate: bool,
}

#[derive(Debug, Args)]
pub struct OntApplyArgs {
    /// Bundle directory.
    pub bundle: Option<String>,
    /// Coordinated change document: inline YAML, @file, a file path, or stdin (-).
    #[arg(long, allow_hyphen_values = true)]
    pub from: String,
    /// Validate and preview the change without changing ontology.yaml.
    #[arg(long)]
    pub dry_run: bool,
    /// Examine every registered consumer of a shared ontology sidecar.
    #[arg(long)]
    pub check_dependent_bundles: bool,
    /// Require the ontology write gate even when bundle policy leaves it disabled.
    #[arg(long)]
    pub require_ontology_gate: bool,
}

#[derive(Debug, Subcommand)]
pub enum TransferCmd {
    /// Check a transfer specification and its bundle mappings.
    Validate {
        /// YAML specification outside the participating bundles. Bundle paths resolve beside it.
        spec: std::path::PathBuf,
    },
    /// Report changes and conflicts since the last transfer.
    Status {
        /// YAML specification outside the participating bundles. Bundle paths resolve beside it.
        spec: std::path::PathBuf,
    },
    /// Preview destination changes and save a plan for review.
    Plan {
        /// YAML specification outside the participating bundles. Bundle paths resolve beside it.
        spec: std::path::PathBuf,
        /// New private file outside the bundles. The suffixes .ledger.json and .pending.json are reserved.
        #[arg(long)]
        output: std::path::PathBuf,
        /// JSON object mapping destination concept IDs to proposed Markdown bodies.
        #[arg(long)]
        candidates: Option<std::path::PathBuf>,
    },
    /// Apply a reviewed plan after rechecking its inputs.
    Apply {
        /// Reviewed JSON plan from transfer plan.
        plan: std::path::PathBuf,
        /// Exact digest from the reviewed, unblocked plan. Inputs are checked again before writing.
        #[arg(long)]
        expect: String,
    },
    /// Reconcile an interrupted transfer with its ledger.
    Recover {
        /// YAML specification outside the participating bundles. Bundle paths resolve beside it.
        spec: std::path::PathBuf,
    },
}

#[derive(Debug, Subcommand)]
pub enum ChangeSetCmd {
    /// Acquire the guarded bundle baseline token without staging changes.
    Digest(DigestArgs),
    /// Validate and preview a coordinated change document without writing bundle files.
    Plan(ChangeSetArgs),
    /// Validate then publish coordinated changes with a recoverable rollback journal.
    Apply(ChangeSetArgs),
    /// Recover an interrupted publication without overwriting intervening edits.
    Recover(BundleArgs),
}

#[derive(Debug, Args)]
pub struct DigestArgs {
    /// Bundle directory.
    pub bundle: Option<String>,
}

#[derive(Debug, Args)]
pub struct ChangeSetArgs {
    /// Bundle directory.
    pub bundle: Option<String>,
    /// Version 1 change document: inline YAML/JSON, @file, or stdin (-).
    #[arg(long, allow_hyphen_values = true)]
    pub from: String,
    /// Require the current baseline to match this digest when previewing or applying.
    #[arg(long)]
    pub expect: Option<String>,
    /// Validate and preview without publishing authored files (also the behavior of changeset plan).
    #[arg(long)]
    pub dry_run: bool,
    /// Require the ontology write gate even when bundle policy leaves it disabled.
    #[arg(long)]
    pub require_ontology_gate: bool,
}

pub fn command_tree() -> clap::Command {
    let mut command = Cli::command();
    let globals = command
        .get_arguments()
        .filter(|a| a.is_global_set())
        .cloned()
        .collect::<Vec<_>>();
    fn decorate(command: &mut clap::Command, prefix: &str, globals: &[clap::Arg]) {
        let name = if prefix.is_empty() {
            command.get_name().to_string()
        } else {
            format!("{prefix} {}", command.get_name())
        };
        if command.has_subcommands() {
            for child in command.get_subcommands_mut() {
                decorate(child, &name, globals);
            }
            // Every transfer operation selects its own roots from the specification.
            if name != "transfer" {
                return;
            }
        }
        for (arg, supported) in [
            ("revision", supports_revision(&name)),
            ("workspace_revision", supports_revision(&name)),
            ("bundle_revision", supports_revision(&name)),
            ("catalog", supports_catalog(&name)),
            ("guidance", supports_guidance(&name)),
            ("context", supports_context(&name)),
            ("selection", supports_selection(&name)),
            ("scope_bundle", supports_scope(&name)),
            ("catalog_scope", supports_scope(&name)),
            ("bundle_id", supports_bundle(&name)),
        ] {
            if !supported && let Some(global) = globals.iter().find(|a| a.get_id() == arg) {
                *command = command.clone().arg(global.clone().hide(true));
            }
        }
        if name == "ontology field-type remove" {
            *command = command.clone().mut_args(|a| {
                if a.get_id() == "name" {
                    a.help("Reusable field-type name to remove")
                } else {
                    a
                }
            });
        }
        if name == "computation check" {
            *command = command.clone().mut_arg("details", |a| {
                a.help("Accepted for compatibility. Use --json for contract details")
            });
        }
    }
    for child in command.get_subcommands_mut() {
        decorate(child, "", &globals);
    }
    command.build();
    command
}

#[derive(Debug, Args)]
pub struct FormatArgs {
    /// One concept ID; omit to format the entire bundle.
    pub concept: Option<String>,
    /// Bundle directory (otherwise use the current context).
    #[arg(long)]
    pub bundle: Option<String>,
    /// Report drift without writing; exit 1 when formatting is needed.
    #[arg(long, conflicts_with = "dry_run")]
    pub check: bool,
    /// Preview the complete diff without writing.
    #[arg(long)]
    pub dry_run: bool,
}

/// `--fail-on` threshold accepted by discovery and lint commands.
#[derive(Debug, Clone, Copy, Eq, PartialEq, ValueEnum)]
pub enum FailOnArg {
    Never,
    Info,
    Warn,
    Error,
    Any,
}

impl FailOnArg {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Never => "never",
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
            Self::Any => "any",
        }
    }
}

/// `okf refresh --fail-on` threshold.
#[derive(Debug, Clone, Copy, Eq, PartialEq, ValueEnum)]
pub enum RefreshFailOn {
    Never,
    Skipped,
    Any,
}

/// Global `--guidance` delivery mode; also the parsed form of a manifest's
/// `guidance.display` setting.
#[derive(Debug, Clone, Copy, Eq, PartialEq, ValueEnum)]
pub enum GuidanceArg {
    Full,
    Summary,
    Off,
}

impl GuidanceArg {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Summary => "summary",
            Self::Off => "off",
        }
    }

    /// Parse a manifest `guidance.display` value (validated by okf-core on load).
    pub fn from_display(value: &str) -> okf_core::error::Result<Self> {
        <Self as ValueEnum>::from_str(value, false).map_err(|_| {
            okf_core::error::OkfError::Internal(format!("invalid guidance display mode {value:?}"))
        })
    }
}

/// `okf bundle context --format` values.
#[derive(Debug, Clone, Copy, Eq, PartialEq, ValueEnum)]
pub enum BundleFormatArg {
    Agent,
}

/// `okf bundle context --settings-detail` projection.
#[derive(Debug, Clone, Copy, Eq, PartialEq, ValueEnum)]
pub enum SettingsDetailArg {
    Full,
    Compact,
}

impl SettingsDetailArg {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Compact => "compact",
        }
    }
}

/// `okf validate --profile` values.
#[derive(Debug, Clone, Copy, Eq, PartialEq, ValueEnum)]
pub enum ValidationProfileArg {
    Core,
    Bundle,
}

impl ValidationProfileArg {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Core => "core",
            Self::Bundle => "bundle",
        }
    }
}

/// `okf graph --direction` values.
#[derive(Debug, Clone, Copy, Eq, PartialEq, ValueEnum)]
pub enum GraphDirectionArg {
    Outgoing,
    Incoming,
    Both,
}

impl GraphDirectionArg {
    pub fn as_str(self) -> &'static str {
        self.core().as_str()
    }

    pub fn core(self) -> okf_core::graph::render::GraphDirection {
        use okf_core::graph::render::GraphDirection;
        match self {
            Self::Outgoing => GraphDirection::Outgoing,
            Self::Incoming => GraphDirection::Incoming,
            Self::Both => GraphDirection::Both,
        }
    }
}

/// `okf graph --format` values.
#[derive(Debug, Clone, Copy, Eq, PartialEq, ValueEnum)]
pub enum GraphFormatArg {
    Mermaid,
    Dot,
    Graphml,
}

/// `okf docs --format` values.
#[derive(Debug, Clone, Copy, Eq, PartialEq, ValueEnum)]
pub enum DocsFormatArg {
    Md,
    Html,
    Pdf,
    Graphml,
    Obsidian,
    Index,
}

impl GraphFormatArg {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mermaid => "mermaid",
            Self::Dot => "dot",
            Self::Graphml => "graphml",
        }
    }
}

impl DocsFormatArg {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Md => "md",
            Self::Html => "html",
            Self::Pdf => "pdf",
            Self::Graphml => "graphml",
            Self::Obsidian => "obsidian",
            Self::Index => "index",
        }
    }
}

#[cfg(test)]
mod documentation_examples {
    #[test]
    fn every_plugin_command_example_parses() {
        let pages = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../plugins/okf/references/commands");
        for entry in std::fs::read_dir(pages).unwrap() {
            let page = std::fs::read_to_string(entry.unwrap().path()).unwrap();
            let example = page
                .split_once("```sh\n")
                .unwrap()
                .1
                .lines()
                .next()
                .unwrap();
            let words = shlex::split(example).unwrap();
            super::command_tree()
                .try_get_matches_from(words)
                .unwrap_or_else(|error| panic!("{example}: {error}"));
        }
    }
}
