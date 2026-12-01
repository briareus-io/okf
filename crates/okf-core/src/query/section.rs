//! Exact selection of ATX Markdown sections, independent of file I/O and rendering.

use crate::parse::markdown::{parse_atx, slugify};
use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum SectionError {
    #[error("heading is missing")]
    Missing,
    #[error("heading selector is ambiguous")]
    Ambiguous,
    #[error("fragment must be a nonempty, valid percent-encoded UTF-8 anchor")]
    InvalidFragment,
    #[error("selector uses an unsupported heading or anchor form")]
    UnsupportedSelector,
    #[error("fragment and full title path resolve to different sections")]
    Conflict,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionSpan {
    titles: Vec<String>,
    bytes: Range<usize>,
    start_line: usize,
    end_line: usize,
}
impl SectionSpan {
    pub fn titles(&self) -> &[String] {
        &self.titles
    }
    pub fn bytes(&self) -> Range<usize> {
        self.bytes.clone()
    }
    pub fn start_line(&self) -> usize {
        self.start_line
    }
    pub fn end_line(&self) -> usize {
        self.end_line
    }
}

#[derive(Debug)]
struct Heading<'a> {
    level: usize,
    title: &'a str,
    line: usize,
    offset: usize,
}

/// An index into the caller's original body. Byte offsets are zero-based, end-exclusive.
/// Line numbers are one-based and inclusive, relative to the start of that body.
#[derive(Debug)]
pub struct SectionIndex<'a> {
    body: &'a str,
    headings: Vec<Heading<'a>>,
    unsupported_titles: Vec<&'a str>,
    unsupported_anchors: Vec<&'a str>,
    lines: usize,
}

impl<'a> SectionIndex<'a> {
    pub fn new(body: &'a str) -> Self {
        let mut headings = Vec::new();
        let mut unsupported_titles = Vec::new();
        let mut unsupported_anchors = Vec::new();
        let mut offset = 0;
        let mut fence: Option<(char, usize)> = None;
        let mut previous = None;
        let mut lines = 0;
        for (i, raw) in body.split_inclusive('\n').enumerate() {
            let start = offset;
            offset += raw.len();
            lines = i + 1;
            let line = raw.trim_end_matches(['\r', '\n']);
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
                    previous = None;
                    continue;
                }
            }
            if let Some((level, title)) = parse_atx(line) {
                headings.push(Heading {
                    level,
                    title,
                    line: lines,
                    offset: start,
                });
                previous = None;
                continue;
            }
            let line = line.trim();
            if let Some(title) = previous
                && (line.starts_with('=') && line.bytes().all(|b| b == b'=')
                    || line.starts_with('-') && line.bytes().all(|b| b == b'-'))
            {
                unsupported_titles.push(title);
            }
            if line.starts_with('<') {
                static ANCHOR: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
                    regex::Regex::new(
                        r#"(?i)\s(?:id|name)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'=<>`]+))"#,
                    )
                    .expect("valid HTML anchor attribute pattern")
                });
                for attributes in ANCHOR.captures_iter(line.split('>').next().unwrap_or(line)) {
                    if let Some(anchor) = (1..=3).find_map(|index| attributes.get(index)) {
                        unsupported_anchors.push(anchor.as_str());
                    }
                }
            }
            previous = (!line.is_empty()).then_some(line);
        }
        Self {
            body,
            headings,
            unsupported_titles,
            unsupported_anchors,
            lines,
        }
    }

    pub fn by_path(&self, path: &[String]) -> Result<SectionSpan, SectionError> {
        let mut indices = Vec::new();
        let mut matched = None;
        for (i, heading) in self.headings.iter().enumerate() {
            self.push_ancestor(&mut indices, i);
            if indices
                .iter()
                .map(|&at| self.headings[at].title)
                .eq(path.iter().map(String::as_str))
                && matched.replace(i).is_some()
            {
                return Err(SectionError::Ambiguous);
            }
        }
        if let Some(i) = matched {
            return Ok(self.span(i, path.to_vec()));
        }
        if path
            .last()
            .is_some_and(|title| self.unsupported_titles.contains(&title.as_str()))
        {
            return Err(SectionError::UnsupportedSelector);
        }
        Err(SectionError::Missing)
    }

    /// Compare the decoded anchor to the supported ATX heading slugs.
    pub fn by_fragment(&self, fragment: &str) -> Result<SectionSpan, SectionError> {
        let anchor = decode_fragment(fragment)?;
        let mut matches = self
            .headings
            .iter()
            .enumerate()
            .filter(|(_, heading)| slugify(heading.title) == anchor);
        if let Some((matched, _)) = matches.next() {
            if matches.next().is_some() {
                return Err(SectionError::Ambiguous);
            }
            let mut indices = Vec::new();
            for i in 0..=matched {
                self.push_ancestor(&mut indices, i);
            }
            return Ok(self.span(
                matched,
                indices
                    .iter()
                    .map(|&i| self.headings[i].title.into())
                    .collect(),
            ));
        }
        if self
            .unsupported_titles
            .iter()
            .any(|title| slugify(title) == anchor)
            || self.unsupported_anchors.contains(&anchor.as_str())
            || crate::fingerprint::parse_line_range(&anchor).is_ok()
        {
            return Err(SectionError::UnsupportedSelector);
        }
        Err(SectionError::Missing)
    }

    /// Resolve both supplied forms and require both to identify the same section.
    pub fn by_reference(
        &self,
        fragment: Option<&str>,
        titles: Option<&[String]>,
    ) -> Result<SectionSpan, SectionError> {
        match (fragment, titles) {
            (Some(fragment), Some(titles)) => {
                let anchor = self.by_fragment(fragment)?;
                let path = self.by_path(titles)?;
                if anchor.bytes != path.bytes {
                    return Err(SectionError::Conflict);
                }
                Ok(path)
            }
            (Some(fragment), None) => self.by_fragment(fragment),
            (None, Some(titles)) => self.by_path(titles),
            (None, None) => Err(SectionError::Missing),
        }
    }

    fn push_ancestor(&self, indices: &mut Vec<usize>, at: usize) {
        while indices
            .last()
            .is_some_and(|&i| self.headings[i].level >= self.headings[at].level)
        {
            indices.pop();
        }
        indices.push(at);
    }

    fn span(&self, index: usize, titles: Vec<String>) -> SectionSpan {
        let heading = &self.headings[index];
        let next = self.headings[index + 1..]
            .iter()
            .find(|next| next.level <= heading.level);
        SectionSpan {
            titles,
            bytes: heading.offset..next.map_or(self.body.len(), |next| next.offset),
            start_line: heading.line,
            end_line: next.map_or(self.lines, |next| next.line - 1),
        }
    }
}

fn decode_fragment(fragment: &str) -> Result<String, SectionError> {
    fn hex(byte: u8) -> Option<u8> {
        char::from(byte).to_digit(16).map(|n| n as u8)
    }
    if fragment.is_empty() {
        return Err(SectionError::InvalidFragment);
    }
    let mut raw = fragment.bytes();
    let mut decoded = Vec::with_capacity(fragment.len());
    while let Some(byte) = raw.next() {
        if byte == b'%' {
            let hi = raw
                .next()
                .and_then(hex)
                .ok_or(SectionError::InvalidFragment)?;
            let lo = raw
                .next()
                .and_then(hex)
                .ok_or(SectionError::InvalidFragment)?;
            decoded.push(hi * 16 + lo);
        } else {
            decoded.push(byte);
        }
    }
    let decoded = String::from_utf8(decoded).map_err(|_| SectionError::InvalidFragment)?;
    if decoded.chars().any(char::is_control) {
        return Err(SectionError::InvalidFragment);
    }
    Ok(decoded)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn parent_includes_children_and_child_starts_at_its_own_heading() {
        let body = "# Parent\r\nQualification.\r\n\r\n## Child\r\nDetail.\r\n# Next";
        let index = SectionIndex::new(body);
        let parent = index.by_path(&titles(&["Parent"])).unwrap();
        let child = index.by_path(&titles(&["Parent", "Child"])).unwrap();
        assert_eq!(&body[parent.bytes()], &body[..body.find("# Next").unwrap()]);
        assert_eq!(&body[child.bytes()], "## Child\r\nDetail.\r\n");
        assert_eq!((child.start_line(), child.end_line()), (4, 5));
        assert_eq!(&body[index.by_fragment("next").unwrap().bytes()], "# Next");
    }

    #[test]
    fn ambiguous_anchors_and_conflicting_attributes_are_errors() {
        let index = SectionIndex::new("# North\n## Meter!\n# South\n## Meter?\n");
        assert_eq!(index.by_fragment("meter"), Err(SectionError::Ambiguous));
        assert_eq!(
            index.by_reference(Some("meter"), Some(&titles(&["North", "Meter!"]))),
            Err(SectionError::Ambiguous)
        );
        assert!(index.by_path(&titles(&["North", "Meter!"])).is_ok());
        assert_eq!(
            index.by_reference(Some("north"), Some(&titles(&["South"]))),
            Err(SectionError::Conflict)
        );
        assert_eq!(
            SectionIndex::new("# Same\n# Same").by_path(&titles(&["Same"])),
            Err(SectionError::Ambiguous)
        );
    }

    #[test]
    fn fragments_decode_once_and_exclude_unsupported_and_fenced_headings() {
        let index = SectionIndex::new(
            "# Mètre_A-B!\n~~~\n# Hidden\n~~~\nSetext\n======\n<a id=\"explicit\"></a>\n<a NAME = plain></a>\n",
        );
        assert_eq!(index.by_fragment("m%C3%A8tre-a-b").unwrap().start_line(), 1);
        for anchor in ["m%25C3%25A8tre-a-b", "hidden"] {
            assert_eq!(index.by_fragment(anchor), Err(SectionError::Missing));
        }
        for anchor in ["", "%A", "%ZZ", "%FF"] {
            assert_eq!(
                index.by_fragment(anchor),
                Err(SectionError::InvalidFragment)
            );
        }
        for anchor in ["explicit", "plain", "setext", "L1-L7", "L1-7", "40"] {
            assert_eq!(
                index.by_fragment(anchor),
                Err(SectionError::UnsupportedSelector)
            );
        }
    }
}
