use super::super::context_predicate::{
    DocumentFields, Evaluation, Fields, PredicateEvaluation, Truth,
};
use super::super::definition::{Direction, Predicate, QualifiedType, QueryStep};
use super::super::engine::{CapturedDocument, DocumentObservation, LocalFailure, ReadSession};
use super::super::evidence::{
    Coverage, DecodeLimits, Explanation, Membership, ReadStatus, ScopeObservation, SourceIdentity,
    encoded_size, semantic_sha256,
};
use super::super::metadata::strict_json_value_with_depth;
use super::super::selector::Selector;
use super::observation::{Cause, Causes, Uses};
use super::plan::{self, Preset, TypeKey};
use crate::bundle::catalog::{CatalogEntry, normalize};
use crate::bundle::loader::Bundle;
use crate::error::Result;
use crate::graph::catalog::{
    BundleRef, SnapshotRequest, entry_with_rel, resolution_entries, source_dependency_path,
};
use crate::graph::relationships::{reference_selector, relationships};
use crate::model::concept::{Concept, ConceptId};
use crate::model::link::{LinkKind, LogicalReference, classify};
use crate::query::search::{SearchFilter, search};
use indexmap::IndexMap;
use serde::Serialize;
use serde_json::{Value as Json, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use yaml_serde::Value;

pub(super) type Locator = SourceIdentity;

#[derive(Debug, Clone)]
pub(super) struct Gap {
    pub status: ReadStatus,
    pub failure: LocalFailure,
}

impl Gap {
    pub fn new(status: ReadStatus, code: &str, message: impl Into<String>) -> Self {
        Self {
            status,
            failure: LocalFailure {
                code: code.into(),
                message: message.into(),
                retryable: false,
            },
        }
    }
    pub fn unknown(code: &str, message: impl Into<String>) -> Self {
        Self::new(ReadStatus::Unknown, code, message)
    }
    pub fn failed(code: &str, message: impl Into<String>) -> Self {
        Self::new(ReadStatus::Failed, code, message)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub(super) struct OccurrenceKey {
    source: Locator,
    source_version: Option<String>,
    interpretation: Option<String>,
    location: String,
    rule: Option<String>,
    raw: String,
}

#[derive(Clone, Debug)]
pub(super) struct Occurrence {
    pub key: OccurrenceKey,
    pub target: Option<Locator>,
    pub reference: Option<String>,
    pub attributes: IndexMap<String, Value>,
    kind: Option<String>,
    inverse: Option<String>,
    unknown_kind: bool,
    target_gap: Option<Gap>,
    kind_targets: Option<Vec<String>>,
    snapshot: Option<SnapshotRequest>,
}

impl Occurrence {
    pub fn raw(&self) -> &str {
        &self.key.raw
    }
    pub(super) fn source(&self) -> &Locator {
        &self.key.source
    }
    fn rule(&self) -> Option<&str> {
        self.key.rule.as_deref()
    }
}

#[derive(Clone, Debug)]
pub(super) struct Terminal {
    pub occurrence: Arc<Occurrence>,
    pub incoming: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct CandidateKey {
    pub locator: Option<Locator>,
    occurrence: Option<OccurrenceKey>,
    incoming: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub(super) struct Origin {
    pub branch: String,
    pub source: Locator,
}

#[derive(Clone)]
pub(super) struct Candidate {
    pub locator: Option<Locator>,
    pub terminal: Option<Terminal>,
    pub gap: Option<Gap>,
    pub causes: Causes,
    pub attribute_causes: Causes,
    pub membership: Truth,
    pub origins: BTreeMap<Origin, Truth>,
    pub occurrence_membership: Truth,
    pub occurrence_origins: BTreeMap<Origin, Truth>,
    pub derivation: Option<String>,
}

impl Candidate {
    pub fn seed(locator: Locator, membership: Truth, gap: Option<Gap>) -> Self {
        let causes = gap
            .iter()
            .filter(|gap| gap.status == ReadStatus::Unknown)
            .map(|gap| Cause::source(&gap.failure, &locator))
            .collect();
        Self {
            locator: Some(locator),
            terminal: None,
            gap,
            causes,
            attribute_causes: Causes::new(),
            membership,
            origins: BTreeMap::new(),
            occurrence_membership: Truth::False,
            occurrence_origins: BTreeMap::new(),
            derivation: None,
        }
    }
    fn key(&self) -> CandidateKey {
        CandidateKey {
            locator: self.locator.clone(),
            occurrence: self.terminal.as_ref().map(|t| t.occurrence.key.clone()),
            incoming: self.terminal.as_ref().is_some_and(|t| t.incoming),
        }
    }
    fn mark_origin(&mut self, branch: &str) {
        if self.membership != Truth::False
            && let Some(locator) = &self.locator
        {
            self.origins.insert(
                Origin {
                    branch: branch.into(),
                    source: locator.clone(),
                },
                self.membership,
            );
        }
    }
    fn restrict(&mut self, result: Truth) {
        self.restrict_concept(result);
        self.occurrence_membership = self.occurrence_membership.and(result);
        for truth in self.occurrence_origins.values_mut() {
            *truth = truth.and(result);
        }
    }
    fn restrict_concept(&mut self, result: Truth) {
        self.membership = self.membership.and(result);
        for truth in self.origins.values_mut() {
            *truth = truth.and(result);
        }
    }
}

#[derive(Clone, Default)]
struct AffectedOrigins {
    independent: bool,
    origins: BTreeSet<Origin>,
}

impl AffectedOrigins {
    fn applies(&self, origin: Option<&Origin>) -> bool {
        origin.map_or(self.independent || !self.origins.is_empty(), |origin| {
            self.origins.contains(origin)
        })
    }

    fn extend(&mut self, other: &Self) {
        self.independent |= other.independent;
        self.origins.extend(other.origins.iter().cloned());
    }

    fn from_origins(origins: Option<&BTreeMap<Origin, Truth>>) -> Self {
        match origins {
            Some(origins) => Self {
                independent: origins.is_empty(),
                origins: origins
                    .iter()
                    .filter(|(_, truth)| **truth != Truth::False)
                    .map(|(origin, _)| origin.clone())
                    .collect(),
            },
            None => Self {
                independent: true,
                origins: BTreeSet::new(),
            },
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct Remainder {
    causes: BTreeMap<Cause, AffectedOrigins>,
    pub reasons: BTreeSet<String>,
}

impl Remainder {
    pub fn unknown(&mut self, reason: &str, origins: Option<&BTreeMap<Origin, Truth>>) {
        self.with_cause(Cause::generic(reason), origins);
    }

    pub fn with_cause(&mut self, cause: Cause, origins: Option<&BTreeMap<Origin, Truth>>) {
        self.reasons.insert(cause.code.clone());
        self.causes
            .entry(cause)
            .or_default()
            .extend(&AffectedOrigins::from_origins(origins));
    }

    fn extend(&mut self, other: &Self) {
        for (cause, affected) in &other.causes {
            self.causes
                .entry(cause.clone())
                .or_default()
                .extend(affected);
        }
        self.reasons.extend(other.reasons.iter().cloned());
    }

    pub fn is_partial(&self, origin: Option<&Origin>) -> bool {
        self.causes
            .values()
            .any(|affected| affected.applies(origin))
    }

    pub fn causes(&self, origin: Option<&Origin>) -> Causes {
        self.causes
            .iter()
            .filter(|(_, affected)| affected.applies(origin))
            .map(|(cause, _)| cause.clone())
            .collect()
    }
}

#[derive(Clone, Default)]
pub(super) struct Population {
    pub candidates: BTreeMap<CandidateKey, Candidate>,
    pub remainder: Remainder,
}

impl Population {
    fn insert(&mut self, candidate: Candidate) {
        self.candidates
            .entry(candidate.key())
            .and_modify(|old| {
                old.membership = old.membership.or(candidate.membership);
                old.causes.extend(candidate.causes.iter().cloned());
                old.attribute_causes
                    .extend(candidate.attribute_causes.iter().cloned());
                old.occurrence_membership = old
                    .occurrence_membership
                    .or(candidate.occurrence_membership);
                merge_origins(&mut old.origins, &candidate.origins);
                merge_origins(&mut old.occurrence_origins, &candidate.occurrence_origins);
                if candidate
                    .gap
                    .as_ref()
                    .is_some_and(|gap| gap.status == ReadStatus::Failed)
                {
                    old.gap = candidate.gap.clone();
                }
            })
            .or_insert(candidate);
    }

    pub fn extend(&mut self, other: &Self) {
        for candidate in other.candidates.values() {
            self.insert(candidate.clone());
        }
        self.remainder.extend(&other.remainder);
    }

    pub fn mark_origins(&mut self, branch: &str) {
        for candidate in self.candidates.values_mut() {
            candidate.mark_origin(branch);
        }
        if self.remainder.is_partial(None) {
            self.remainder
                .reasons
                .insert("population-unexamined".into());
        }
    }

    pub fn is_partial(&self) -> bool {
        self.remainder.is_partial(None)
            || self
                .candidates
                .values()
                .any(|candidate| candidate.membership == Truth::Unknown)
    }
}

fn merge_origins(target: &mut BTreeMap<Origin, Truth>, source: &BTreeMap<Origin, Truth>) {
    for (origin, &truth) in source {
        target
            .entry(origin.clone())
            .and_modify(|old| *old = old.or(truth))
            .or_insert(truth);
    }
}

pub(super) type Inventories = BTreeMap<Option<String>, BTreeSet<String>>;

pub(super) struct InventoryRechecks {
    recorded: Inventories,
    changed: BTreeMap<Option<String>, BTreeSet<String>>,
}

impl InventoryRechecks {
    pub fn collect(
        session: &ReadSession,
        recorded: Inventories,
        scope: &[ScopeObservation],
    ) -> Self {
        let mut changed = BTreeMap::new();
        for (bundle, initial) in &recorded {
            if scope
                .iter()
                .any(|scope| scope.bundle == *bundle && scope.available)
                && let Ok(ids) = session.inventory(bundle.as_deref())
            {
                let actual: BTreeSet<_> = ids.into_iter().map(|id| id.0).collect();
                if actual != *initial {
                    changed.insert(
                        bundle.clone(),
                        initial.difference(&actual).cloned().collect(),
                    );
                }
            } else {
                // Previously observed documents may still be independently valid.
                changed.insert(bundle.clone(), BTreeSet::new());
            }
        }
        Self { recorded, changed }
    }

    pub fn changed(&self) -> bool {
        !self.changed.is_empty()
    }
}

struct Scanned {
    docs: Vec<(Locator, Arc<CapturedDocument>)>,
    sha256: Option<String>,
    attempted: Vec<Locator>,
    reasons: BTreeSet<String>,
    causes: Causes,
}

#[derive(Clone, Copy)]
pub(super) struct Limits {
    pub edges: usize,
    pub derivations: usize,
    pub trace: Option<usize>,
}

pub(super) struct Graph<'a> {
    pub session: &'a mut ReadSession,
    entries: BTreeMap<String, CatalogEntry>,
    pub predicates: PredicateEvaluation<'a>,
    pub uses: Uses,
    limits: Limits,
    raw_edges: BTreeMap<Locator, Vec<Arc<Occurrence>>>,
    seen_edges: BTreeSet<OccurrenceKey>,
    scans: BTreeMap<Option<String>, Scanned>,
    pub inventories: Inventories,
    inventory_rechecks: Option<&'a InventoryRechecks>,
    pub derivations: Vec<Json>,
    pub memberships: Vec<Membership>,
    trace: Vec<Json>,
    trace_truncated: bool,
}

impl<'a> Graph<'a> {
    pub fn new(
        session: &'a mut ReadSession,
        predicates: PredicateEvaluation<'a>,
        limits: Limits,
        inventory_rechecks: Option<&'a InventoryRechecks>,
    ) -> Self {
        let entries = resolution_entries(
            session
                .context()
                .catalog
                .as_ref()
                .map(|catalog| catalog.entries.clone())
                .unwrap_or_default(),
        );
        Self {
            session,
            entries,
            predicates,
            uses: Uses::default(),
            limits,
            raw_edges: BTreeMap::new(),
            seen_edges: BTreeSet::new(),
            scans: BTreeMap::new(),
            inventories: BTreeMap::new(),
            inventory_rechecks,
            derivations: Vec::new(),
            memberships: Vec::new(),
            trace: Vec::new(),
            trace_truncated: false,
        }
    }

    pub fn explanation(&mut self) -> Explanation {
        let Some(_) = self.limits.trace else {
            return Explanation::default();
        };
        Explanation {
            coverage: if self.trace_truncated {
                Coverage::Partial
            } else {
                Coverage::Complete
            },
            entries: std::mem::take(&mut self.trace),
            reasons: if self.trace_truncated {
                vec!["trace-entry-limit".into()]
            } else {
                Vec::new()
            },
        }
    }

    pub fn explain(&mut self, entry: impl FnOnce() -> Json) {
        if let Some(limit) = self.limits.trace {
            if self.trace.len() < limit {
                self.trace.push(entry());
            } else {
                self.trace_truncated = true;
            }
        }
    }

    pub fn read(&mut self, locator: &Locator) -> std::result::Result<Arc<CapturedDocument>, Gap> {
        self.uses.document(locator);
        match self
            .session
            .read_document(locator.bundle.as_deref(), &ConceptId(locator.id.clone()))
        {
            DocumentObservation::Present(document) => Ok(document),
            DocumentObservation::Missing => Err(Gap::failed(
                "missing-concept",
                format!("concept {} is missing", locator.locator()),
            )),
            DocumentObservation::Unknown(failure) => Err(Gap {
                status: ReadStatus::Unknown,
                failure,
            }),
        }
    }

    pub fn evaluate_document(
        &mut self,
        predicate: &[Predicate],
        locator: &Locator,
    ) -> (Evaluation, Causes) {
        match self.read(locator) {
            Ok(document) => {
                let evaluation = self.evaluate_observed(predicate, locator, &document);
                let causes = predicate_causes(&evaluation, locator);
                (evaluation, causes)
            }
            Err(gap) => {
                let cause = Cause::source(&gap.failure, locator);
                (
                    Evaluation {
                        truth: Truth::Unknown,
                        reasons: [("unavailable-concept", gap.failure.code)].into(),
                    },
                    [cause].into(),
                )
            }
        }
    }

    fn bundle_cause(&self, owner: Option<&str>) -> Option<Cause> {
        let error = self.session.bundle_for(owner)?.unavailable()?;
        let failure = LocalFailure::from_environment(error, "source-unavailable");
        Some(Cause::scoped(&failure, owner.unwrap_or("primary").into()))
    }

    fn evaluate_observed(
        &mut self,
        predicate: &[Predicate],
        locator: &Locator,
        document: &CapturedDocument,
    ) -> Evaluation {
        if !predicate.is_empty() {
            self.uses.ontology(locator.bundle());
        }
        let ty = type_key(locator, &document.concept);
        self.predicates.document(
            predicate,
            Fields::Concept(
                ty.as_ref()
                    .and_then(|ty| plan::declaration(self.session, ty)),
            ),
            &DocumentFields {
                concept: &document.concept,
                bundle: locator.bundle.as_deref().unwrap_or(""),
                version: &document.version,
            },
        )
    }

    fn derive(
        &mut self,
        branch: &str,
        step: Option<usize>,
        depth: usize,
        parent: Option<&Candidate>,
        candidate: &mut Candidate,
    ) -> bool {
        if self.derivations.len() == self.limits.derivations {
            return false;
        }
        let id = format!("derivation-{}", self.derivations.len() + 1);
        let endpoint_version = candidate.locator.as_ref().and_then(|locator| {
            self.session
                .bundle_for(locator.bundle())
                .and_then(|bundle| bundle.version())
        });
        let mut record = json!({
            "id":id,
            "branch":branch,
            "step":step,
            "depth":depth,
            "endpoint":candidate.locator,
            "endpoint_version":endpoint_version,
            "membership":candidate.membership,
            "occurrence_membership":candidate.occurrence_membership,
            "origins":candidate.origins.iter().map(|(origin, truth)| json!({"origin":origin,"membership":truth})).collect::<Vec<_>>(),
        });
        if let Some(predecessor) = parent.and_then(|candidate| candidate.derivation.as_ref()) {
            record["predecessor"] = json!(predecessor);
        }
        if let Some(terminal) = &candidate.terminal {
            let edge = &terminal.occurrence;
            let mut attributes = serde_json::Map::new();
            let mut unavailable = BTreeMap::new();
            // Artifact root, derivations, derivation, terminal, and attribute map enclose each value.
            let codec = DecodeLimits::default();
            let attribute_depth = codec.max_depth() - 5;
            let bytes = self
                .session
                .limits()
                .encoded_result_bytes()
                .min(codec.max_bytes());
            for (name, value) in &edge.attributes {
                let converted =
                    strict_json_value_with_depth(value, attribute_depth).and_then(|value| {
                        let size = encoded_size(&(name, &value))
                            .map_err(|_| "cannot measure encoded edge attribute")?;
                        if size <= bytes {
                            Ok(value)
                        } else {
                            Err("encoded result byte limit")
                        }
                    });
                match converted {
                    Ok(value) => {
                        attributes.insert(name.clone(), value);
                    }
                    Err(reason) => {
                        unavailable.insert(name, reason);
                        candidate.attribute_causes.insert(Cause::attribute(
                            name,
                            &edge.key.location,
                            reason,
                            edge.source().locator(),
                        ));
                    }
                }
            }
            let mut occurrence = json!({
                "source":edge.source(), "source_version":edge.key.source_version,
                "target":edge.target, "location":edge.key.location, "interpretation":edge.key.interpretation,
                "rule":edge.rule(), "reference_rule":edge.reference, "locator":edge.raw(),
                "incoming":terminal.incoming, "attributes":attributes,
            });
            if !unavailable.is_empty() {
                occurrence["unavailable_attributes"] = json!(unavailable);
            }
            record["terminal"] = occurrence;
        }
        if let Some(gap) = &candidate.gap {
            record["reason"] = json!(gap.failure.code);
        }
        self.derivations.push(record);
        candidate.derivation = Some(id);
        true
    }

    pub fn seed(&mut self, branch: &str, locator: Locator) -> Population {
        let mut result = Population::default();
        let (truth, gap) = match self.read(&locator) {
            Ok(_) => (Truth::True, None),
            Err(gap) if gap.status == ReadStatus::Failed => (Truth::False, Some(gap)),
            Err(gap) => (Truth::Unknown, Some(gap)),
        };
        let mut candidate = Candidate::seed(locator, truth, gap);
        candidate.mark_origin(branch);
        if self.derive(branch, None, 0, None, &mut candidate) {
            result.insert(candidate);
        } else {
            result.remainder.unknown("derivation-limit", None);
        }
        result
    }

    pub fn preset(
        &mut self,
        branch: &str,
        owner: Option<&str>,
        name: &str,
        preset: Option<&Preset>,
    ) -> Result<Population> {
        let mut result = Population::default();
        self.uses.manifest(owner);
        let Some(preset) = preset else {
            result.remainder.unknown("preset-owner-unavailable", None);
            if let Some(cause) = self.bundle_cause(owner) {
                result.remainder.with_cause(cause, None);
            }
            self.record_inventory(
                branch,
                owner,
                json!({"preset":name}),
                None,
                &result.remainder.reasons,
            );
            return Ok(result);
        };
        let owner = preset.bundle.as_deref();
        self.scan(owner)?;
        let scanned = &self.scans[&preset.bundle];
        let documents = scanned.docs.clone();
        let inventory = scanned.sha256.clone();
        for cause in &scanned.causes {
            result.remainder.with_cause(cause.clone(), None);
        }
        for reason in &scanned.reasons {
            if !scanned.causes.iter().any(|cause| cause.code == *reason) {
                result.remainder.unknown(reason, None);
            }
        }
        let filter = SearchFilter {
            type_: preset.query.type_.clone(),
            tag: preset.query.tag.clone(),
            text: if preset.search {
                preset.query.text.clone()
            } else {
                Vec::new()
            },
            ..SearchFilter::default()
        };
        for (locator, document) in documents {
            if self.session.cancellation().is_cancelled() {
                result.remainder.unknown("cancelled", None);
                break;
            }
            let bundle = Bundle {
                root: PathBuf::new(),
                concepts: vec![document.concept.clone()],
            };
            if search(&bundle, &filter).is_empty() {
                self.explain(|| json!({"branch":branch,"endpoint":locator,"reason":"preset-structure-excluded","membership":Truth::False}));
                continue;
            }
            let mut evaluation = self.evaluate_observed(&preset.predicates, &locator, &document);
            if !preset.field_filters.is_empty() {
                self.uses.ontology(locator.bundle());
            }
            let ty = type_key(&locator, &document.concept);
            self.predicates.preset_fields(
                &preset.field_filters,
                Fields::Concept(
                    ty.as_ref()
                        .and_then(|ty| plan::declaration(self.session, ty)),
                ),
                &DocumentFields {
                    concept: &document.concept,
                    bundle: locator.bundle.as_deref().unwrap_or(""),
                    version: &document.version,
                },
                &mut evaluation,
            );
            self.explain(|| {
                json!({
                    "branch":branch,"endpoint":locator,"membership":evaluation.truth,
                    "reason":"preset-predicate","details":evaluation.reasons,
                })
            });
            if evaluation.truth == Truth::False {
                continue;
            }
            let causes = predicate_causes(&evaluation, &locator);
            let mut candidate = Candidate::seed(locator, evaluation.truth, None);
            candidate.causes = causes;
            candidate.mark_origin(branch);
            if !self.derive(branch, None, 0, None, &mut candidate) {
                result.remainder.unknown("derivation-limit", None);
                break;
            }
            result.insert(candidate);
        }
        self.record_inventory(
            branch,
            owner,
            json!({"preset":preset.name, "operation":if preset.search {"search"} else {"list"}, "profile":"okf-markdown"}),
            inventory,
            &result.remainder.reasons,
        );
        Ok(result)
    }

    fn scan(&mut self, bundle: Option<&str>) -> Result<()> {
        let key = bundle.map(str::to_owned);
        if let Some(scan) = self.scans.get(&key) {
            for locator in &scan.attempted {
                self.uses.document(locator);
            }
            return Ok(());
        }
        let mut scan = Scanned {
            docs: Vec::new(),
            sha256: None,
            attempted: Vec::new(),
            reasons: BTreeSet::new(),
            causes: Causes::new(),
        };
        let eligible = if let Some(rechecks) = self.inventory_rechecks {
            if let Some(removed) = rechecks.changed.get(&key) {
                scan.reasons.insert("inventory-changed".into());
                rechecks
                    .recorded
                    .get(&key)
                    .map(|initial| initial.difference(removed).cloned().collect())
            } else {
                rechecks.recorded.get(&key).cloned()
            }
        } else {
            self.session
                .inventory(bundle)
                .ok()
                .map(|ids| ids.into_iter().map(|id| id.0).collect())
        };
        match eligible {
            Some(ids) => {
                self.inventories.insert(key.clone(), ids.clone());
                let mut observed = Vec::with_capacity(ids.len());
                for id in ids {
                    let locator = Locator {
                        bundle: key.clone(),
                        id,
                    };
                    scan.attempted.push(locator.clone());
                    match self.read(&locator) {
                        Ok(document) => {
                            observed.push(
                                json!({"source":locator,"raw_sha256":document.source_sha256}),
                            );
                            scan.docs.push((locator, document));
                        }
                        Err(gap) => {
                            scan.causes.insert(Cause::source(&gap.failure, &locator));
                            scan.reasons.insert(gap.failure.code);
                            if self.session.resource_stop.is_some()
                                || self.session.cancellation().is_cancelled()
                            {
                                break;
                            }
                        }
                    }
                }
                if scan.reasons.is_empty() {
                    scan.sha256 = Some(semantic_sha256(
                        "okf-query-inventory:2",
                        &json!({
                            "bundle":key,
                            "version":self.session.bundle_for(bundle).and_then(|bundle| bundle.version()),
                            "profile":"okf-markdown",
                            "documents":observed,
                        }),
                    )?);
                }
            }
            None => {
                scan.reasons.insert("inventory-unavailable".into());
                if let Some(cause) = self.bundle_cause(bundle) {
                    scan.reasons.insert(cause.code.clone());
                    scan.causes.insert(cause);
                }
            }
        }
        self.scans.insert(key, scan);
        Ok(())
    }

    fn record_inventory(
        &mut self,
        branch: &str,
        bundle: Option<&str>,
        selector: Json,
        inventory_sha256: Option<String>,
        reasons: &BTreeSet<String>,
    ) {
        let id = format!("membership-{}", self.memberships.len() + 1);
        self.uses.scope(bundle);
        self.uses.inventory(id.clone());
        self.memberships.push(Membership {
            id,
            population: json!({"branch":branch}),
            bundle: bundle.map(str::to_owned),
            selector,
            coverage: if inventory_sha256.is_some() {
                Coverage::Complete
            } else {
                Coverage::Partial
            },
            inventory_sha256,
            reasons: reasons.iter().cloned().collect(),
            consumers: Vec::new(),
        });
    }

    pub fn filter(
        &mut self,
        branch: &str,
        population: &mut Population,
        qualifier: Option<&QualifiedType>,
        predicates: &[Predicate],
    ) {
        if qualifier.is_none() && predicates.is_empty() {
            return;
        }
        population.candidates.retain(|_, candidate| {
            let Some(locator) = &candidate.locator else {
                return true;
            };
            let truth = if let Some(qualifier) = qualifier {
                if locator.bundle.as_deref() != Some(&qualifier.bundle) {
                    Truth::False
                } else {
                    self.read(locator).map_or(Truth::Unknown, |doc| {
                        doc.concept
                            .concept_type()
                            .map_or(Truth::Unknown, |ty| (ty == qualifier.concept).into())
                    })
                }
            } else {
                Truth::True
            };
            let (evaluation, causes) = if truth == Truth::False || predicates.is_empty() {
                (Evaluation::from(truth), Causes::new())
            } else {
                self.evaluate_document(predicates, locator)
            };
            let decision = truth.and(evaluation.truth);
            self.explain(|| {
                json!({
                    "branch":branch,"endpoint":locator,"membership":decision,
                    "reason":"branch-filter","details":evaluation.reasons,
                })
            });
            if decision == Truth::False {
                return false;
            }
            candidate.restrict(decision);
            candidate.causes.extend(causes);
            true
        });
    }

    pub fn step(
        &mut self,
        branch: &str,
        index: usize,
        step: &QueryStep,
        input: &Population,
    ) -> Result<Population> {
        let mut result = Population {
            candidates: BTreeMap::new(),
            remainder: input.remainder.clone(),
        };
        let incoming = matches!(step.direction, Direction::Backlinks);
        let mut input_origins = BTreeMap::new();
        for candidate in input.candidates.values() {
            merge_origins(&mut input_origins, &candidate.origins);
        }
        let incoming_index = if incoming
            && input
                .candidates
                .values()
                .any(|candidate| candidate.membership != Truth::False)
        {
            self.incoming_index(branch, index, step, &mut result.remainder, &input_origins)?
        } else {
            BTreeMap::new()
        };
        let max_depth = step.repeat.map_or(1, |repeat| repeat.max_depth);
        let mut frontier = input.clone();
        let mut visiting = BTreeMap::<Locator, (Truth, BTreeMap<Origin, Truth>)>::new();
        for depth in 1..=max_depth.saturating_add(usize::from(step.repeat.is_some())) {
            if frontier.candidates.is_empty() {
                break;
            }
            let mut next = Population::default();
            for mut current in frontier.candidates.into_values() {
                let Some(locator) = current.locator.clone() else {
                    result
                        .remainder
                        .unknown("endpoint-unavailable", Some(&current.origins));
                    for cause in &current.causes {
                        result
                            .remainder
                            .with_cause(cause.clone(), Some(&current.origins));
                    }
                    continue;
                };
                if current.membership == Truth::False {
                    continue;
                }
                if !contribute_visit(&mut current, &mut visiting) {
                    continue;
                }
                if self.session.cancellation().is_cancelled() {
                    result
                        .remainder
                        .unknown("cancelled", Some(&current.origins));
                    continue;
                }
                let edges = if incoming {
                    incoming_index.get(&locator).cloned().unwrap_or_default()
                } else {
                    match self.outgoing(&locator, step) {
                        Ok(edges) => edges,
                        Err(gap) => {
                            result.remainder.with_cause(
                                Cause::source(&gap.failure, &locator),
                                Some(&current.origins),
                            );
                            for cause in &current.causes {
                                result
                                    .remainder
                                    .with_cause(cause.clone(), Some(&current.origins));
                            }
                            continue;
                        }
                    }
                };
                let producing = if incoming { &step.target } else { &step.source };
                if producing
                    .as_ref()
                    .is_some_and(|qualifier| locator.bundle.as_deref() != Some(&qualifier.bundle))
                {
                    continue;
                }
                for edge in edges {
                    if !categorical(step, &edge) {
                        continue;
                    }
                    if depth > max_depth {
                        // This frontier is still expandable for this origin. Its authored edge
                        // may contribute even when it leads back to a previously visited node.
                        result
                            .remainder
                            .unknown("repeat-depth-limit", Some(&current.origins));
                        break;
                    }
                    if !self.admit_edge(&edge) {
                        result
                            .remainder
                            .unknown("edge-limit", Some(&current.origins));
                        break;
                    }
                    if let Some(mut reached) = self.follow(step, &current, &edge, incoming)? {
                        if !self.derive(branch, Some(index), depth, Some(&current), &mut reached) {
                            result
                                .remainder
                                .unknown("derivation-limit", Some(&current.origins));
                            break;
                        }
                        if reached.membership != Truth::False {
                            next.insert(reached.clone());
                        }
                        result.insert(reached);
                    }
                }
            }
            frontier = next;
        }
        Ok(result)
    }

    fn admit_edge(&mut self, edge: &Occurrence) -> bool {
        if self.seen_edges.contains(&edge.key) {
            true
        } else if self.seen_edges.len() < self.limits.edges {
            self.seen_edges.insert(edge.key.clone());
            true
        } else {
            false
        }
    }

    fn incoming_index(
        &mut self,
        branch: &str,
        step: usize,
        definition: &QueryStep,
        remainder: &mut Remainder,
        origins: &BTreeMap<Origin, Truth>,
    ) -> Result<BTreeMap<Locator, Vec<Arc<Occurrence>>>> {
        let mut index = BTreeMap::<Locator, Vec<Arc<Occurrence>>>::new();
        let bundles: Vec<_> = match &definition.source {
            Some(qualifier) => vec![Some(qualifier.bundle.clone())],
            None => self
                .session
                .bundles()
                .iter()
                .map(|bundle| bundle.id().map(str::to_owned))
                .collect(),
        };
        for bundle in bundles {
            self.scan(bundle.as_deref())?;
            let scanned = &self.scans[&bundle];
            let mut reasons = scanned.reasons.clone();
            let causes = scanned.causes.clone();
            let inventory = scanned.sha256.clone();
            let documents = scanned.docs.clone();
            'sources: for (locator, document) in documents {
                if self.session.cancellation().is_cancelled() {
                    reasons.insert("cancelled".into());
                    break;
                }
                if definition.source.as_ref().is_some_and(|qualifier| {
                    document
                        .concept
                        .concept_type()
                        .is_some_and(|actual| actual != qualifier.concept)
                }) {
                    continue;
                }
                if plan::needs_relationship(definition)
                    && type_key(&locator, &document.concept)
                        .is_none_or(|ty| plan::declaration(self.session, &ty).is_none())
                {
                    reasons.insert("unavailable-interpretation".into());
                }
                for edge in self.cached_edges(&locator, &document.concept) {
                    if !categorical(definition, &edge) {
                        continue;
                    }
                    if !self.admit_edge(&edge) {
                        reasons.insert("edge-limit".into());
                        break 'sources;
                    }
                    if let Some(target) = &edge.target {
                        index.entry(target.clone()).or_default().push(edge.clone());
                    } else if edge
                        .target_gap
                        .as_ref()
                        .is_some_and(|gap| gap.status == ReadStatus::Unknown)
                    {
                        reasons.insert("target-unavailable".into());
                    }
                }
            }
            for reason in &reasons {
                if !causes.iter().any(|cause| cause.code == *reason) {
                    remainder.unknown(reason, Some(origins));
                }
            }
            for cause in causes {
                remainder.with_cause(cause, Some(origins));
            }
            self.record_inventory(
                branch,
                bundle.as_deref(),
                json!({"backlinks_step":step, "profile":"okf-markdown"}),
                if reasons.is_empty() { inventory } else { None },
                &reasons,
            );
        }
        for edges in index.values_mut() {
            edges.sort_by(|a, b| a.key.cmp(&b.key));
        }
        Ok(index)
    }

    fn outgoing(
        &mut self,
        source: &Locator,
        step: &QueryStep,
    ) -> std::result::Result<Vec<Arc<Occurrence>>, Gap> {
        let document = self.read(source)?;
        if plan::needs_relationship(step)
            && type_key(source, &document.concept)
                .is_none_or(|ty| plan::declaration(self.session, &ty).is_none())
        {
            return Err(Gap::unknown("unavailable-interpretation", source.locator()));
        }
        Ok(self.cached_edges(source, &document.concept))
    }

    fn cached_edges(&mut self, source: &Locator, concept: &Concept) -> Vec<Arc<Occurrence>> {
        self.uses.ontology(source.bundle());
        if let Some(edges) = self.raw_edges.get(source) {
            return edges.clone();
        }
        let mut edges = authored_edges(self.session, &self.entries, source, concept);
        edges.sort_by(|a, b| a.key.cmp(&b.key));
        let edges: Vec<_> = edges.into_iter().map(Arc::new).collect();
        self.raw_edges.insert(source.clone(), edges.clone());
        edges
    }

    fn follow(
        &mut self,
        step: &QueryStep,
        current: &Candidate,
        edge: &Arc<Occurrence>,
        incoming: bool,
    ) -> Result<Option<Candidate>> {
        let filter = &step.filters;
        let target = edge.target.as_ref();
        let authored_source = self.read(edge.source()).ok();
        let source_type = authored_source
            .as_ref()
            .and_then(|doc| type_key(edge.source(), &doc.concept));
        if step
            .source
            .as_ref()
            .zip(source_type.as_ref())
            .is_some_and(|(q, ty)| q.concept != ty.name)
        {
            return Ok(None);
        }
        let declared = source_type
            .as_ref()
            .and_then(|ty| {
                edge.reference.as_ref().map(|reference| {
                    if let Some(targets) = &edge.kind_targets {
                        targets
                            .iter()
                            .map(|target| plan::reference_target(ty, target))
                            .collect()
                    } else {
                        plan::reference_targets(self.session, ty, reference)
                    }
                })
            })
            .unwrap_or_default();
        let target_document = target.map(|locator| self.read(locator));
        let target_type = target_document
            .as_ref()
            .and_then(|result| result.as_ref().ok())
            .and_then(|doc| type_key(target.unwrap(), &doc.concept));
        let mut gap = edge.target_gap.clone().or_else(|| {
            target_document
                .as_ref()
                .and_then(|result| result.as_ref().err().cloned())
        });
        if !declared.is_empty() {
            if let Some(target) = target {
                self.uses.ontology(target.bundle());
            }
            let compatible = target_type
                .as_ref()
                .and_then(|ty| plan::target_compatibility(self.session, ty, &declared));
            if compatible == Some(false) {
                gap = Some(Gap::failed(
                    "target-type-mismatch",
                    format!(
                        "reference {} resolves outside its declared target types",
                        edge.raw()
                    ),
                ));
            } else if compatible.is_none() && gap.is_none() {
                gap = Some(Gap::unknown(
                    "target-interpretation-unavailable",
                    format!(
                        "reference {} has unavailable target interpretation",
                        edge.raw()
                    ),
                ));
            }
        }
        if gap.is_none()
            && let (Some(snapshot), Some(target), Some(Ok(document))) =
                (&edge.snapshot, target, &target_document)
        {
            gap = check_source_snapshot(self.session, snapshot, target, document);
        }
        let mismatch = gap.as_ref().is_some_and(|gap| {
            matches!(
                gap.failure.code.as_str(),
                "target-type-mismatch" | "source-snapshot-mismatch"
            )
        });
        if !mismatch && let Some(qualifier) = &step.target {
            if target.is_some_and(|target| target.bundle.as_deref() != Some(&qualifier.bundle))
                || target_type
                    .as_ref()
                    .is_some_and(|ty| ty.name != qualifier.concept)
            {
                return Ok(None);
            }
            if target_type.is_none() && gap.is_none() {
                gap = Some(Gap::unknown(
                    "target-interpretation-unavailable",
                    "qualified target type is unavailable",
                ));
            }
        }
        let related = if incoming {
            Some(edge.source())
        } else {
            target
        };
        let related_type = if incoming {
            source_type.as_ref()
        } else {
            target_type.as_ref()
        };
        let mut truth =
            if edge.unknown_kind && (!filter.kind.is_empty() || !filter.inverse_kind.is_empty()) {
                Truth::Unknown
            } else {
                Truth::True
            };
        if !filter.related_type.is_empty() && !mismatch {
            truth = truth.and(related_type.map_or(Truth::Unknown, |ty| {
                category(&filter.related_type, Some(&ty.name)).into()
            }));
        }
        let mut causes = current.causes.clone();
        if !filter.edge.is_empty() {
            let fields = source_type
                .as_ref()
                .and_then(|ty| plan::declaration(self.session, ty))
                .and_then(|(ontology, kind)| {
                    kind.relationships
                        .get(edge.rule()?)
                        .map(|rule| Fields::Edge(ontology, kind, rule))
                })
                .unwrap_or(Fields::Unavailable);
            let evaluation = self.predicates.edge(&filter.edge, fields, &edge.attributes);
            truth = truth.and(evaluation.truth);
            causes.extend(predicate_causes(&evaluation, edge.source()));
            self.explain(|| json!({"edge":edge.key,"reason":"edge-predicate","membership":evaluation.truth,"details":evaluation.reasons}));
        }
        if !filter.related.is_empty() && !mismatch {
            let evaluation =
                related.map(|locator| self.evaluate_document(&filter.related, locator));
            truth = truth.and(
                evaluation
                    .as_ref()
                    .map_or(Truth::Unknown, |(result, _)| result.truth),
            );
            self.explain(|| {
                json!({"edge":edge.key,"reason":"related-predicate","membership":truth,
                "details":evaluation.as_ref().map(|(result, _)| &result.reasons)})
            });
            if let Some((_, detail)) = evaluation {
                causes.extend(detail);
            }
        }
        if truth == Truth::False {
            return Ok(None);
        }
        if source_type.is_none() && step.source.is_some() {
            truth = truth.and(Truth::Unknown);
        }
        if let Some(gap) = &gap
            && gap.status == ReadStatus::Unknown
        {
            causes.insert(Cause::source(&gap.failure, target.unwrap_or(edge.source())));
        }
        let mut candidate = Candidate {
            locator: related.cloned(),
            terminal: Some(Terminal {
                occurrence: edge.clone(),
                incoming,
            }),
            gap,
            causes,
            attribute_causes: Causes::new(),
            membership: current.membership,
            origins: current.origins.clone(),
            occurrence_membership: current.membership,
            occurrence_origins: current.origins.clone(),
            derivation: current.derivation.clone(),
        };
        candidate.restrict(truth);
        if let Some(gap) = &candidate.gap {
            // A bad locator remains an authored occurrence without a definite concept member.
            let concept_membership = if gap.status == ReadStatus::Failed {
                Truth::False
            } else {
                Truth::Unknown
            };
            candidate.restrict_concept(concept_membership);
        }
        // A failing locator from an uncertain origin cannot establish a definite acquisition failure.
        if candidate.occurrence_membership == Truth::Unknown
            && let Some(gap) = &mut candidate.gap
        {
            gap.status = ReadStatus::Unknown;
        }
        if let Some(ty) = &source_type {
            self.explain(|| json!({
                "edge":edge.key,"reason":"relationship-interpretation","source_type":ty,
                "target_type":target_type,"declared_targets":declared,"membership":candidate.membership,
            }));
        }
        Ok(Some(candidate))
    }
}

fn predicate_causes(evaluation: &Evaluation, subject: &Locator) -> Causes {
    if evaluation.truth == Truth::Unknown {
        evaluation
            .reasons
            .iter()
            .map(|(code, field)| Cause::predicate(code, field, subject))
            .collect()
    } else {
        Causes::new()
    }
}

fn category(values: &[String], actual: Option<&str>) -> bool {
    values.is_empty() || actual.is_some_and(|actual| values.iter().any(|value| value == actual))
}

fn categorical(step: &QueryStep, edge: &Occurrence) -> bool {
    let filter = &step.filters;
    (edge.rule().is_some() || !plan::needs_relationship(step))
        && category(&filter.rule, edge.rule())
        && (edge.unknown_kind
            || (category(&filter.kind, edge.kind.as_deref())
                && category(&filter.inverse_kind, edge.inverse.as_deref())))
        && step
            .source
            .as_ref()
            .is_none_or(|q| edge.source().bundle.as_deref() == Some(&q.bundle))
}

fn contribute_visit(
    candidate: &mut Candidate,
    visited: &mut BTreeMap<Locator, (Truth, BTreeMap<Origin, Truth>)>,
) -> bool {
    let Some(locator) = &candidate.locator else {
        return false;
    };
    let (known, origins) = visited.entry(locator.clone()).or_default();
    let improves = candidate.membership > *known;
    *known = known.or(candidate.membership);
    candidate.origins.retain(|origin, truth| {
        let entry = origins.entry(origin.clone()).or_default();
        if *truth > *entry {
            *entry = *truth;
            true
        } else {
            false
        }
    });
    improves || !candidate.origins.is_empty()
}

pub(super) fn type_key(locator: &Locator, concept: &Concept) -> Option<TypeKey> {
    Some(TypeKey {
        bundle: locator.bundle.clone(),
        name: concept.concept_type()?.into(),
    })
}

fn authored_edges(
    session: &ReadSession,
    entries: &BTreeMap<String, CatalogEntry>,
    source: &Locator,
    concept: &Concept,
) -> Vec<Occurrence> {
    let mut output = Vec::new();
    let ordinary = |raw: &str, location: String, reference: Option<String>, source_link: bool| {
        let (target, target_gap) = resolve(session, entries, source, raw, source_link);
        occurrence(
            session, source, raw, location, reference, target, target_gap,
        )
    };
    if let Some(sources) = concept
        .frontmatter
        .get("sources")
        .and_then(Value::as_sequence)
    {
        for (index, entry) in sources.iter().enumerate() {
            let Some(resource) = entry.get("resource").and_then(Value::as_str) else {
                continue;
            };
            let kind = entry.get("kind").and_then(Value::as_str);
            let file_resource = matches!(kind, Some("file" | "line-range" | "markdown-heading"));
            let git_resource = matches!(kind, Some("git-path" | "git-commit"));
            let location = format!("sources[{index}].resource");
            if let Some(mapping) = entry.get("bundle_ref") {
                output.push(mapped_source(
                    session,
                    entries,
                    source,
                    resource,
                    location,
                    mapping,
                    file_resource,
                    git_resource,
                ));
            } else if crate::model::link::is_logical_reference(resource)
                || (classify(resource) != LinkKind::External
                    && !git_resource
                    && resource
                        .split(['#', '?'])
                        .next()
                        .is_some_and(|path| path.ends_with(".md")))
            {
                output.push(ordinary(resource, location, None, file_resource));
            }
        }
    }
    for (event, range) in pulldown_cmark::Parser::new(&concept.body).into_offset_iter() {
        if let pulldown_cmark::Event::Start(pulldown_cmark::Tag::Link { dest_url, .. }) = event
            && (classify(&dest_url) != LinkKind::External
                || crate::model::link::is_logical_reference(&dest_url))
        {
            output.push(ordinary(
                &dest_url,
                format!("body:byte:{}", range.start),
                None,
                false,
            ));
        }
    }
    let Some(ty) = type_key(source, concept) else {
        return output;
    };
    let Some((ontology, kind)) = plan::declaration(session, &ty) else {
        return output;
    };
    let root = yaml_serde::to_value(&concept.frontmatter.map).unwrap_or_default();
    for (key, reference) in &kind.references {
        let Ok(selector) = reference_selector(key, reference.selector.as_deref()) else {
            continue;
        };
        for occurrence in selector.select(&root).leaves {
            if reference.selector.is_none()
                && let Some(items) = occurrence.value.as_sequence()
            {
                for (index, value) in items.iter().enumerate() {
                    if let Some(raw) = value.as_str() {
                        output.push(ordinary(
                            raw,
                            format!("{}[{index}]", occurrence.path),
                            Some(key.clone()),
                            false,
                        ));
                    }
                }
            } else if let Some(raw) = occurrence.value.as_str() {
                output.push(ordinary(raw, occurrence.path, Some(key.clone()), false));
            }
        }
    }
    let mut references: BTreeMap<_, _> = output
        .iter()
        .enumerate()
        .filter_map(|(index, edge)| {
            Some((
                (
                    edge.key.raw.clone(),
                    edge.key.location.clone(),
                    edge.reference.clone()?,
                ),
                index,
            ))
        })
        .collect();
    for relationship in relationships(concept, ontology) {
        let rule = &kind.relationships[&relationship.rule];
        let kind_targets = relationship
            .authored_kind
            .as_ref()
            .and_then(|kind| rule.kinds.get(kind))
            .and_then(|rule| rule.target.as_ref())
            .map(|targets| targets.types().into_iter().map(str::to_owned).collect());
        let matching = references.remove(&(
            relationship.raw_reference.clone(),
            relationship.field_path.clone(),
            rule.reference.clone(),
        ));
        let index = matching.unwrap_or_else(|| {
            output.push(ordinary(
                &relationship.raw_reference,
                relationship.field_path.clone(),
                Some(rule.reference.clone()),
                false,
            ));
            output.len() - 1
        });
        let edge = &mut output[index];
        edge.key.rule = Some(relationship.rule);
        edge.attributes = relationship.attributes;
        edge.kind = relationship.authored_kind;
        edge.inverse = relationship.inverse;
        edge.unknown_kind = rule.kind_selector.is_some() && edge.inverse.is_none();
        edge.kind_targets = kind_targets;
    }
    output
}

fn occurrence(
    session: &ReadSession,
    source: &Locator,
    raw: &str,
    location: String,
    reference: Option<String>,
    target: Option<Locator>,
    target_gap: Option<Gap>,
) -> Occurrence {
    Occurrence {
        key: OccurrenceKey {
            source: source.clone(),
            source_version: session
                .bundle_for(source.bundle())
                .and_then(|bundle| bundle.version())
                .map(str::to_owned),
            interpretation: reference
                .as_ref()
                .and_then(|_| session.interpretation(source.bundle()))
                .and_then(|(settings, _)| settings.ontology_digest.clone()),
            location,
            raw: raw.into(),
            rule: None,
        },
        target,
        reference,
        attributes: IndexMap::new(),
        kind: None,
        inverse: None,
        unknown_kind: false,
        target_gap,
        kind_targets: None,
        snapshot: None,
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "single call site; the arguments are independent parts of one source mapping"
)]
fn mapped_source(
    session: &ReadSession,
    entries: &BTreeMap<String, CatalogEntry>,
    source: &Locator,
    resource: &str,
    location: String,
    mapping: &Value,
    file_resource: bool,
    git_resource: bool,
) -> Occurrence {
    let mapped = yaml_serde::from_value::<BundleRef>(mapping.clone());
    let (target, gap) = match &mapped {
        Ok(mapped)
            if crate::bundle::catalog::valid_id(&mapped.id)
                && !Path::new(&mapped.path).is_absolute() =>
        {
            let (target, mut gap) = from_path(Some(mapped.id.clone()), &mapped.path);
            let ordinary_locator = match LogicalReference::parse(resource) {
                Ok(Some(reference)) => Some(from_path(Some(reference.bundle), &reference.path).0),
                Ok(None) if classify(resource) != LinkKind::External => {
                    if git_resource {
                        let path = session.root_for(source.bundle()).and_then(|root| {
                            source_dependency_path(root, source.id(), resource, Some("git-path"))
                        });
                        if let Some(path) = path {
                            Some(owned_path(session, entries, source, &path).0)
                        } else {
                            gap = Some(Gap::unknown(
                                "source-equivalence-unavailable",
                                "repository-relative source path is unavailable in the selected state",
                            ));
                            None
                        }
                    } else {
                        Some(resolve(session, entries, source, resource, file_resource).0)
                    }
                }
                Err(error) => {
                    gap = Some(Gap::failed("invalid-reference", error.to_string()));
                    None
                }
                _ => None,
            };
            if ordinary_locator.is_some_and(|ordinary| ordinary != target) {
                gap = Some(Gap::failed(
                    "source-reference-mismatch",
                    "source resource and bundle_ref address different concepts",
                ));
            }
            (target, gap)
        }
        _ => (
            None,
            Some(Gap::failed(
                "invalid-bundle-ref",
                "source bundle_ref requires a registered bundle ID and relative concept path",
            )),
        ),
    };
    let mut edge = occurrence(session, source, resource, location, None, target, gap);
    edge.snapshot = mapped.ok().and_then(|mapping| mapping.snapshot);
    edge
}

fn check_source_snapshot(
    session: &ReadSession,
    snapshot: &SnapshotRequest,
    target: &Locator,
    document: &CapturedDocument,
) -> Option<Gap> {
    if let Some(digest) = &snapshot.digest {
        let digest = digest.strip_prefix("sha256:").unwrap_or(digest);
        if !digest.eq_ignore_ascii_case(&document.source_sha256) {
            return Some(Gap::failed(
                "source-snapshot-mismatch",
                "source bundle_ref digest differs from the captured document",
            ));
        }
    }
    if let Some(commit) = &snapshot.commit {
        if !matches!(commit.len(), 40 | 64) || !commit.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Some(Gap::failed(
                "source-snapshot-mismatch",
                "source bundle_ref requires a full immutable commit ID",
            ));
        }
        if document.version == "working-tree" {
            return Some(Gap::unknown(
                "source-snapshot-unavailable",
                "source bundle_ref identifies a commit outside the selected source state",
            ));
        }
        if !commit.eq_ignore_ascii_case(document.version.trim_start_matches("git:")) {
            return Some(Gap::failed(
                "source-snapshot-mismatch",
                "source bundle_ref commit differs from the selected revision",
            ));
        }
    }
    if let Some(reference) = &snapshot.ref_
        && session
            .bundle_for(target.bundle.as_deref())
            .and_then(|bundle| bundle.requested_version.as_deref())
            != Some(reference)
        && snapshot.commit.is_none()
    {
        return Some(Gap::unknown(
            "source-snapshot-unavailable",
            "source bundle_ref names a revision outside the selected source state",
        ));
    }
    None
}

fn resolve(
    session: &ReadSession,
    entries: &BTreeMap<String, CatalogEntry>,
    source: &Locator,
    raw: &str,
    from_bundle_root: bool,
) -> (Option<Locator>, Option<Gap>) {
    let raw = raw.trim();
    match LogicalReference::parse(raw) {
        Ok(Some(qualified)) => return from_path(Some(qualified.bundle), &qualified.path),
        Err(error) => {
            return (
                None,
                Some(Gap::failed("invalid-reference", error.to_string())),
            );
        }
        Ok(None) => {}
    }
    if classify(raw) == LinkKind::External {
        return (
            None,
            Some(Gap::failed(
                "unsupported-reference",
                format!("unsupported concept locator {raw:?}"),
            )),
        );
    }
    let Some(root) = session.root_for(source.bundle.as_deref()) else {
        return (
            None,
            Some(Gap::unknown("source-unavailable", source.locator())),
        );
    };
    let clean = raw.split(['#', '?']).next().unwrap_or(raw);
    let path = if from_bundle_root && Path::new(clean).is_absolute() {
        PathBuf::from(clean)
    } else if clean.starts_with('/') || from_bundle_root {
        root.join(clean.trim_start_matches('/'))
    } else {
        root.join(source.id.trim_start_matches('/'))
            .parent()
            .unwrap_or(root)
            .join(clean)
    };
    owned_path(session, entries, source, &normalize(&path))
}

fn owned_path(
    session: &ReadSession,
    entries: &BTreeMap<String, CatalogEntry>,
    source: &Locator,
    path: &Path,
) -> (Option<Locator>, Option<Gap>) {
    if let Some((entry, relative)) = entry_with_rel(entries, path) {
        return from_path(Some(entry.id.clone()), &relative.to_string_lossy());
    }
    if let Some(root) = session.root_for(source.bundle())
        && let Ok(relative) = path.strip_prefix(root)
    {
        return from_path(source.bundle.clone(), &relative.to_string_lossy());
    }
    (
        None,
        Some(Gap::failed(
            "invalid-reference",
            "concept locator has no bundle owner",
        )),
    )
}

fn from_path(bundle: Option<String>, path: &str) -> (Option<Locator>, Option<Gap>) {
    if Path::new(path).extension().is_some_and(|ext| ext != "md") {
        return (
            None,
            Some(Gap::failed(
                "unsupported-reference",
                format!("locator {path:?} is not a concept document"),
            )),
        );
    }
    match ConceptId::parse(path) {
        Ok(id) => (Some(Locator { bundle, id: id.0 }), None),
        Err(error) => (
            None,
            Some(Gap::failed("invalid-reference", error.to_string())),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::standard::parse_timestamp;
    use crate::query::engine::{SelectionInput, SessionOptions, evaluate_reads};

    #[test]
    fn completion_invalidates_only_changed_inventory_and_keeps_prior_checked_members() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("a.md"), "---\ntype: Record\n---\n").unwrap();
        let mut session = ReadSession::open(SessionOptions::new(
            SelectionInput::new(root.path().to_owned())
                .with_path(root.path().to_string_lossy().into_owned()),
        ))
        .unwrap();
        let inputs = BTreeMap::new();
        let now = parse_timestamp("2026-11-30T12:00:00Z").unwrap();
        let limits = Limits {
            edges: 100,
            derivations: 100,
            trace: None,
        };
        let prior = {
            let mut graph = Graph::new(
                &mut session,
                PredicateEvaluation {
                    inputs: &inputs,
                    now,
                },
                limits,
                None,
            );
            graph.scan(None).unwrap();
            assert!(graph.scans[&None].sha256.is_some());
            graph.inventories
        };
        let completed = evaluate_reads(&mut session, Vec::new()).unwrap();
        std::fs::write(root.path().join("b.md"), "---\ntype: Record\n---\n").unwrap();
        let rechecks = InventoryRechecks::collect(&session, prior, &completed.baseline.scope);
        assert!(rechecks.changed());
        let mut graph = Graph::new(
            &mut session,
            PredicateEvaluation {
                inputs: &inputs,
                now,
            },
            limits,
            Some(&rechecks),
        );
        graph.scan(None).unwrap();
        let scan = &graph.scans[&None];
        assert_eq!(
            scan.docs
                .iter()
                .map(|(locator, _)| locator.id())
                .collect::<Vec<_>>(),
            ["/a"]
        );
        assert!(scan.sha256.is_none());
        assert!(scan.reasons.contains("inventory-changed"));
    }
}
