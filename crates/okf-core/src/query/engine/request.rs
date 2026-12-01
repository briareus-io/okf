//! Exact request validation and routing into an explicit session.
use serde::Deserialize;

use crate::bundle::catalog::valid_id;
use crate::error::{OkfError, Result};
use crate::model::concept::ConceptId;
use crate::query::{definition::QueryDefinition, metadata::validate_projection_field};

use super::{
    ContextQueryRequest, ExplainOptions, LocalFailure, QueryBaseline, QueryInputs, QueryStart,
};
use crate::query::evidence::ReadStatus;

/// One caller-keyed request for a body, section, and/or metadata.
#[derive(Debug, Clone)]
pub struct ExactRead {
    pub(crate) key: String,
    pub(crate) bundle: Option<String>,
    pub(crate) id: ConceptId,
    pub(crate) body: bool,
    pub(crate) section: Option<Vec<String>>,
    pub(crate) fragment: Option<String>,
    pub(crate) project: Vec<String>,
    pub(crate) purpose: Option<String>,
    pub(crate) required: bool,
    pub(crate) context_projection: bool,
    pub(crate) preserve_cached: bool,
    pub(crate) override_failure: Option<(ReadStatus, LocalFailure)>,
}

impl ExactRead {
    pub fn new(key: String, id: &str) -> Result<Self> {
        if key.trim().is_empty() {
            return Err(OkfError::usage("exact read key must be nonempty"));
        }
        if id.contains(['#', '?']) || id.contains("://") || id.chars().any(char::is_control) {
            return Err(OkfError::usage(
                "exact read id must be a concept ID without a fragment or query",
            ));
        }
        Ok(Self {
            key,
            bundle: None,
            id: ConceptId::parse(id)?,
            body: false,
            section: None,
            fragment: None,
            project: Vec::new(),
            purpose: None,
            required: true,
            context_projection: false,
            preserve_cached: false,
            override_failure: None,
        })
    }
    pub fn with_bundle(mut self, bundle: String) -> Result<Self> {
        if !valid_id(&bundle) {
            return Err(OkfError::usage(format!(
                "invalid exact read bundle ID {bundle:?}"
            )));
        }
        self.bundle = Some(bundle);
        Ok(self)
    }
    pub fn with_body(mut self) -> Self {
        self.body = true;
        self
    }
    pub fn with_section(mut self, section: Vec<String>) -> Result<Self> {
        if section.is_empty()
            || section
                .iter()
                .any(|title| title.trim().is_empty() || title.contains(['\r', '\n', '\0']))
        {
            return Err(OkfError::usage(
                "exact read section must be a nonempty heading path",
            ));
        }
        self.section = Some(section);
        Ok(self)
    }
    pub fn with_project(mut self, fields: Vec<String>) -> Result<Self> {
        if fields.is_empty() {
            return Err(OkfError::usage(
                "exact read project must be a nonempty selector list",
            ));
        }
        for field in &fields {
            validate_projection_field(field)?;
        }
        self.project = fields;
        Ok(self)
    }
    pub fn with_purpose(mut self, purpose: String) -> Self {
        self.purpose = Some(purpose);
        self
    }
    pub fn with_required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    pub fn key(&self) -> &str {
        &self.key
    }
    pub fn bundle(&self) -> Option<&str> {
        self.bundle.as_deref()
    }
    pub fn id(&self) -> &ConceptId {
        &self.id
    }
    pub fn section(&self) -> Option<&[String]> {
        self.section.as_deref()
    }
    pub fn project(&self) -> &[String] {
        &self.project
    }
    pub fn purpose(&self) -> Option<&str> {
        self.purpose.as_deref()
    }
    pub fn required(&self) -> bool {
        self.required
    }
    pub fn body(&self) -> bool {
        self.body
    }
}

pub(super) fn validate_reads(reads: &[ExactRead]) -> Result<()> {
    use std::collections::BTreeSet;
    if reads.is_empty() {
        return Err(OkfError::usage("exact reads must be a nonempty array"));
    }
    let mut keys = BTreeSet::new();
    for read in reads {
        if !keys.insert(&read.key) {
            return Err(OkfError::usage(format!(
                "duplicate exact read key {:?}",
                read.key
            )));
        }
        if read.body && read.section.is_some() {
            return Err(OkfError::usage(format!(
                "exact read {:?} has conflicting body and section selectors",
                read.key
            )));
        }
        if !read.body && read.section.is_none() && read.project.is_empty() {
            return Err(OkfError::usage(format!(
                "exact read {:?} must select body, section, or project",
                read.key
            )));
        }
    }
    Ok(())
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RequestDocument {
    request_version: u32,
    reads: Vec<RequestRow>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RequestRow {
    key: String,
    id: String,
    #[serde(default, deserialize_with = "nonnull")]
    bundle: Option<String>,
    #[serde(default, deserialize_with = "nonnull")]
    body: Option<bool>,
    #[serde(default, deserialize_with = "nonnull")]
    section: Option<Vec<String>>,
    #[serde(default, deserialize_with = "nonnull")]
    project: Option<Vec<String>>,
    #[serde(default, deserialize_with = "nonnull")]
    purpose: Option<String>,
    #[serde(default, deserialize_with = "nonnull")]
    required: Option<bool>,
}

fn nonnull<'de, D, T>(de: D) -> std::result::Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(de).map(Some)
}

impl RequestRow {
    fn into_read(self) -> Result<ExactRead> {
        let mut read = ExactRead::new(self.key, &self.id)?;
        if self.body == Some(false) {
            return Err(OkfError::usage(format!(
                "exact read {:?} body must be literal true when present",
                read.key
            )));
        }
        read.body = self.body.unwrap_or(false);
        if let Some(bundle) = self.bundle {
            read = read.with_bundle(bundle)?;
        }
        if let Some(section) = self.section {
            read = read.with_section(section)?;
        }
        if let Some(project) = self.project {
            read = read.with_project(project)?;
        }
        read.purpose = self.purpose;
        read.required = self.required.unwrap_or(true);
        Ok(read)
    }
}

#[derive(Debug)]
pub(super) enum RequestKind {
    Exact(Vec<ExactRead>),
    Context(Box<ContextQueryRequest>),
}

/// A typed exact, named, or inline query invocation.
#[derive(Debug)]
pub struct QueryRequest {
    pub(super) kind: RequestKind,
    pub(super) expected: Option<QueryBaseline>,
}

impl QueryRequest {
    pub fn named(name: String, start: QueryStart, inputs: QueryInputs) -> Self {
        Self {
            kind: RequestKind::Context(Box::new(ContextQueryRequest::named(name, start, inputs))),
            expected: None,
        }
    }
    pub fn inline(definition: QueryDefinition, start: QueryStart, inputs: QueryInputs) -> Self {
        Self {
            kind: RequestKind::Context(Box::new(ContextQueryRequest::inline(
                definition, start, inputs,
            ))),
            expected: None,
        }
    }
    pub fn exact(reads: Vec<ExactRead>) -> Self {
        Self {
            kind: RequestKind::Exact(reads),
            expected: None,
        }
    }
    /// Parse and validate one YAML or JSON document before opening a session.
    pub fn parse_exact(source: &str) -> Result<Self> {
        let yaml = crate::ports::structured::parse_yaml(source)?;
        let document: RequestDocument = yaml_serde::from_value(yaml)
            .map_err(|error| OkfError::usage(format!("invalid exact request: {error}")))?;
        if document.request_version != 1 {
            return Err(OkfError::usage(format!(
                "unsupported exact request_version {}; supported: 1",
                document.request_version
            )));
        }
        let reads = document
            .reads
            .into_iter()
            .map(RequestRow::into_read)
            .collect::<Result<Vec<_>>>()?;
        validate_reads(&reads)?;
        Ok(Self::exact(reads))
    }
    pub fn with_expected(mut self, baseline: QueryBaseline) -> Self {
        match self.kind {
            RequestKind::Context(request) => {
                self.kind = RequestKind::Context(Box::new(request.with_expected(baseline)));
            }
            RequestKind::Exact(_) => self.expected = Some(baseline),
        }
        self
    }
    pub fn with_explain(mut self, options: ExplainOptions) -> Self {
        if let RequestKind::Context(request) = self.kind {
            self.kind = RequestKind::Context(Box::new(request.with_explain(options)));
        }
        self
    }
}
