//! Pure rendering of a previously acquired context query result.
use crate::error::{FailureReason, OkfError, Result};
use crate::query::evidence::{Coverage, Inclusion, QueryResult, ReadStatus};
use serde::Serialize;
use std::{collections::BTreeMap, ops::Range};

#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum RenderFormat {
    Agent,
    #[serde(rename = "md")]
    Markdown,
    Html,
}

#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum RenderProfile {
    Full,
    Summary,
}

#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Representation {
    Full,
    Summary,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RenderLimits {
    max_bytes: usize,
}

impl Default for RenderLimits {
    fn default() -> Self {
        Self {
            max_bytes: 32 * 1024 * 1024,
        }
    }
}

impl RenderLimits {
    pub fn new(max_bytes: usize) -> Result<Self> {
        if max_bytes == 0 {
            return Err(OkfError::usage("render byte limit must be positive"));
        }
        Ok(Self { max_bytes })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RenderOptions {
    format: RenderFormat,
    profile: RenderProfile,
    source_map: bool,
    limits: RenderLimits,
}

impl RenderOptions {
    pub fn new(format: RenderFormat, profile: RenderProfile) -> Self {
        Self {
            format,
            profile,
            source_map: false,
            limits: RenderLimits::default(),
        }
    }

    pub fn with_source_map(mut self, enabled: bool) -> Self {
        self.source_map = enabled;
        self
    }
    pub fn with_limits(mut self, limits: RenderLimits) -> Self {
        self.limits = limits;
        self
    }
}

/// The UTF-8 output range of an emitted passage, projection, or reference.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct SourceMapEntry {
    byte_start: usize,
    byte_end: usize,
    passage_id: Option<String>,
    projection_id: Option<String>,
    inclusion_ids: Vec<String>,
    transformation: &'static str,
}

impl SourceMapEntry {
    pub fn bytes(&self) -> Range<usize> {
        self.byte_start..self.byte_end
    }
    pub fn passage_id(&self) -> Option<&str> {
        self.passage_id.as_deref()
    }
    pub fn projection_id(&self) -> Option<&str> {
        self.projection_id.as_deref()
    }
    pub fn inclusion_ids(&self) -> &[String] {
        &self.inclusion_ids
    }
    /// The rendering transformation represented by this output range.
    pub fn transformation(&self) -> &str {
        self.transformation
    }
}

/// A pure rendering and the coverage of the selected presentation profile.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct RenderedQuery {
    content: String,
    media_type: &'static str,
    representation: Representation,
    delivery: Coverage,
    full_text_delivered: bool,
    diagnostics: Vec<String>,
    source_map: Option<Vec<SourceMapEntry>>,
}

impl RenderedQuery {
    pub fn content(&self) -> &str {
        &self.content
    }
    pub fn media_type(&self) -> &str {
        self.media_type
    }
    pub fn representation(&self) -> Representation {
        self.representation
    }
    pub fn delivery(&self) -> Coverage {
        self.delivery
    }
    pub fn full_text_delivered(&self) -> bool {
        self.full_text_delivered
    }
    pub fn diagnostics(&self) -> &[String] {
        &self.diagnostics
    }
    pub fn source_map(&self) -> Option<&[SourceMapEntry]> {
        self.source_map.as_deref()
    }
}

/// Render only retained evidence. Authored text and reference locators are quoted as data, so
/// relative links retain their declaring source and are never rebound to the renderer's cwd.
pub fn render_query(result: &QueryResult, options: RenderOptions) -> Result<RenderedQuery> {
    let mut out = Output {
        text: String::new(),
        format: options.format,
        limits: options.limits,
    };
    let mut source_map = options.source_map.then(Vec::new);
    let outcome = result.outcome();
    let full = options.profile == RenderProfile::Full;
    let delivery = if full
        && (outcome.acquisition() == Coverage::Partial
            || result
                .inclusions()
                .iter()
                .any(|inclusion| inclusion.status() != ReadStatus::Acquired))
    {
        Coverage::Partial
    } else {
        Coverage::Complete
    };
    let representation = if full {
        Representation::Full
    } else {
        Representation::Summary
    };
    let full_text_delivered = full && delivery == Coverage::Complete;

    out.open()?;
    out.heading(1, "Query result")?;
    out.paragraph(&format!("Evaluated at {}", result.evaluated_at()))?;
    out.paragraph(&format!(
        "Execution {} · Examination {} · Acquisition {} · Satisfaction {}",
        label(outcome.execution())?,
        label(outcome.examination())?,
        label(outcome.acquisition())?,
        label(outcome.satisfaction())?
    ))?;
    out.paragraph(&format!(
        "{} delivery {} · Full text {}",
        label(representation)?,
        label(delivery)?,
        if full_text_delivered {
            "delivered"
        } else {
            "incomplete or omitted"
        }
    ))?;
    if !result.baseline().scope().is_empty() {
        out.heading(2, "Source observations")?;
        for scope in result.baseline().scope() {
            out.paragraph(&format!(
                "{} · Requested {} · Observed {} · {}",
                scope.bundle().unwrap_or("Primary bundle"),
                scope.requested_version().unwrap_or("current"),
                scope.observed_version().unwrap_or(if scope.available() {
                    "working tree"
                } else {
                    "unavailable"
                }),
                if scope.available() {
                    "available"
                } else {
                    "unavailable"
                }
            ))?;
        }
    }
    if let Some(comparison) = result.baseline_comparison() {
        out.heading(2, "Baseline comparison")?;
        out.paragraph(&format!("Comparison {}", label(comparison.status())?))?;
        out.data(comparison.components())?;
    }

    if !result.requirements().is_empty() {
        out.heading(2, "Requirements")?;
        for requirement in result.requirements() {
            out.paragraph(&format!(
                "{} · {}",
                requirement.rule(),
                label(requirement.status())?
            ))?;
            out.data(requirement.evidence())?;
        }
    }

    let mut passage_inclusions = BTreeMap::<&str, Vec<&Inclusion>>::new();
    let mut projection_inclusions = BTreeMap::<&str, Vec<&Inclusion>>::new();
    if !result.inclusions().is_empty() {
        out.heading(2, "Selections")?;
    }
    for inclusion in result.inclusions() {
        if let Some(passage) = inclusion.passage_id() {
            passage_inclusions
                .entry(passage)
                .or_default()
                .push(inclusion);
        }
        if let Some(projection) = inclusion.projection_id() {
            projection_inclusions
                .entry(projection)
                .or_default()
                .push(inclusion);
        }
        let start = out.text.len();
        out.paragraph(&format!(
            "{} · {} · {} · {}",
            inclusion.caller_key().unwrap_or_else(|| inclusion.rule()),
            inclusion.source().locator(),
            label(inclusion.status())?,
            if inclusion.required() {
                "required"
            } else {
                "optional"
            }
        ))?;
        out.data(inclusion.selector())?;
        if let Some(purpose) = inclusion.purpose() {
            out.paragraph(purpose)?;
        }
        if let Some(passage) = inclusion.passage_id() {
            out.paragraph(&format!("Passage {passage}"))?;
        }
        if let Some(projection) = inclusion.projection_id() {
            out.paragraph(&format!("Projection {projection}"))?;
        }
        if let Some(source_map) = source_map.as_mut() {
            source_map.push(SourceMapEntry {
                byte_start: start,
                byte_end: out.text.len(),
                passage_id: inclusion.passage_id().map(str::to_owned),
                projection_id: inclusion.projection_id().map(str::to_owned),
                inclusion_ids: vec![inclusion.id().to_owned()],
                transformation: "selection-reference",
            });
        }
    }

    if !result.passages().is_empty() {
        out.heading(2, "Passages")?;
    }
    for passage in result.passages() {
        let start = out.text.len();
        out.paragraph(&format!(
            "{} · {} · {} UTF-8 bytes",
            passage.id(),
            passage.source().locator(),
            passage.bytes()
        ))?;
        out.data(passage.selector())?;
        if full {
            out.literal(passage.text())?;
        }
        if let Some(source_map) = source_map.as_mut() {
            source_map.push(SourceMapEntry {
                byte_start: start,
                byte_end: out.text.len(),
                passage_id: Some(passage.id().into()),
                projection_id: None,
                inclusion_ids: inclusion_ids(passage_inclusions.get(passage.id())),
                transformation: if full {
                    "quoted-passage"
                } else {
                    "passage-reference"
                },
            });
        }
    }

    if !result.projections().is_empty() {
        out.heading(2, "Metadata")?;
    }
    for projection in result.projections() {
        let start = out.text.len();
        out.paragraph(&format!(
            "{} · {}",
            projection.id(),
            projection.source().locator()
        ))?;
        out.data(projection.cells())?;
        if let Some(source_map) = source_map.as_mut() {
            source_map.push(SourceMapEntry {
                byte_start: start,
                byte_end: out.text.len(),
                passage_id: None,
                projection_id: Some(projection.id().into()),
                inclusion_ids: inclusion_ids(projection_inclusions.get(projection.id())),
                transformation: "metadata-projection",
            });
        }
    }

    if !result.diagnostics().is_empty() {
        out.heading(2, "Diagnostics")?;
    }
    for diagnostic in result.diagnostics() {
        out.paragraph(&format!(
            "{} · {} · {}",
            diagnostic.id(),
            diagnostic.code(),
            diagnostic.message()
        ))?;
    }
    let explanation = result.explanation();
    if explanation.coverage() != Coverage::NotRequested {
        out.heading(2, "Explanation")?;
        out.paragraph(&format!(
            "Explanation coverage {}",
            label(explanation.coverage())?
        ))?;
        for reason in explanation.reasons() {
            out.paragraph(reason)?;
        }
        for entry in explanation.entries() {
            out.data(entry)?;
        }
    }
    out.close()?;

    let media_type = match options.format {
        RenderFormat::Agent => "text/plain; charset=utf-8",
        RenderFormat::Markdown => "text/markdown; charset=utf-8",
        RenderFormat::Html => "text/html; charset=utf-8",
    };
    Ok(RenderedQuery {
        content: out.text,
        media_type,
        representation,
        delivery,
        full_text_delivered,
        diagnostics: result
            .diagnostics()
            .iter()
            .map(|diagnostic| diagnostic.code().to_owned())
            .collect(),
        source_map,
    })
}

fn inclusion_ids(inclusions: Option<&Vec<&Inclusion>>) -> Vec<String> {
    inclusions
        .into_iter()
        .flatten()
        .map(|inclusion| inclusion.id().to_owned())
        .collect()
}

fn label(value: impl Serialize) -> Result<String> {
    serde_json::to_value(value)
        .map_err(|error| render_encoding_error(&error))?
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| OkfError::Internal("query status has no string label".into()))
}

fn render_encoding_error(error: &serde_json::Error) -> OkfError {
    OkfError::Internal(format!("could not render query evidence: {error}"))
}

struct Output {
    text: String,
    format: RenderFormat,
    limits: RenderLimits,
}

impl Output {
    fn byte_limit(&self) -> OkfError {
        OkfError::classified(
            FailureReason::ResourceLimit,
            format!("rendered query exceeds {} bytes", self.limits.max_bytes),
        )
    }

    fn append(&mut self, text: &str) -> Result<()> {
        if text.len() > self.limits.max_bytes - self.text.len() {
            return Err(self.byte_limit());
        }
        self.text.push_str(text);
        Ok(())
    }

    fn escaped(&mut self, text: &str) -> Result<()> {
        // Paragraph values stay on one line. Leading indentation would turn even plain text
        // into a code block, so drop it before identifying possible block markers.
        let text = if self.format == RenderFormat::Markdown {
            text.trim_start_matches([' ', '\t', '\n', '\r'])
        } else {
            text
        };
        let ordered_marker = text.bytes().take_while(u8::is_ascii_digit).count();
        let mut start = 0;
        for (at, character) in text.char_indices() {
            let replacement = match (self.format, character) {
                (RenderFormat::Html | RenderFormat::Markdown, '&') => "&amp;",
                (RenderFormat::Html | RenderFormat::Markdown, '<') => "&lt;",
                (RenderFormat::Html | RenderFormat::Markdown, '>') => "&gt;",
                (RenderFormat::Html, '"') => "&quot;",
                (RenderFormat::Html, '\'') => "&#39;",
                (RenderFormat::Markdown, punctuation)
                    if matches!(
                        punctuation,
                        '\\' | '`' | '*' | '_' | '[' | ']' | '#' | '!' | '~'
                    ) || (at == 0 && punctuation.is_ascii_punctuation())
                        || (at == ordered_marker && matches!(punctuation, '.' | ')')) =>
                {
                    self.append(&text[start..at])?;
                    self.append("\\")?;
                    start = at;
                    continue;
                }
                (RenderFormat::Markdown, '\t')
                | (RenderFormat::Markdown | RenderFormat::Agent, '\n' | '\r') => " ",
                _ => continue,
            };
            self.append(&text[start..at])?;
            self.append(replacement)?;
            start = at + character.len_utf8();
        }
        self.append(&text[start..])
    }

    fn open(&mut self) -> Result<()> {
        if self.format == RenderFormat::Html {
            self.append("<!doctype html>\n<html lang=\"en\"><meta charset=\"utf-8\"><title>Query result</title><main>\n")?;
        }
        Ok(())
    }

    fn close(&mut self) -> Result<()> {
        if self.format == RenderFormat::Html {
            self.append("</main></html>\n")?;
        }
        Ok(())
    }

    fn heading(&mut self, level: u8, text: &str) -> Result<()> {
        match (self.format, level) {
            (RenderFormat::Html, 1) => {
                self.append("<h1>")?;
                self.escaped(text)?;
                self.append("</h1>\n")
            }
            (RenderFormat::Html, _) => {
                self.append("<h2>")?;
                self.escaped(text)?;
                self.append("</h2>\n")
            }
            (RenderFormat::Markdown, 1) => {
                self.append("# ")?;
                self.paragraph(text)
            }
            (RenderFormat::Markdown, _) => {
                self.append("## ")?;
                self.paragraph(text)
            }
            (RenderFormat::Agent, _) => self.paragraph(text),
        }
    }

    fn paragraph(&mut self, text: &str) -> Result<()> {
        if self.format == RenderFormat::Html {
            self.append("<p>")?;
            self.escaped(text)?;
            self.append("</p>\n")
        } else {
            self.escaped(text)?;
            self.append("\n\n")
        }
    }

    fn literal(&mut self, text: &str) -> Result<()> {
        if self.format == RenderFormat::Html {
            self.append("<pre><code>")?;
            self.escaped(text)?;
            return self.append("</code></pre>\n");
        }
        let (marker, length) = ['`', '~']
            .into_iter()
            .map(|marker| {
                let length = text
                    .split(|character| character != marker)
                    .map(str::len)
                    .max()
                    .unwrap_or(0);
                (marker, length.saturating_add(1).max(3))
            })
            .min_by_key(|(_, length)| *length)
            .expect("two Markdown fence choices");
        if length > self.limits.max_bytes - self.text.len() {
            return Err(self.byte_limit());
        }
        let fence = marker.to_string().repeat(length);
        self.append(&fence)?;
        self.append("\n")?;
        self.append(text)?;
        if !text.is_empty() && !text.ends_with('\n') {
            self.append("\n")?;
        }
        self.append(&fence)?;
        self.append("\n\n")
    }

    fn data(&mut self, value: &(impl Serialize + ?Sized)) -> Result<()> {
        self.literal(&serde_json::to_string(value).map_err(|error| render_encoding_error(&error))?)
    }
}
