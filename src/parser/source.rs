use super::{Budget, Result, skip_newline, space};
use crate::Span;
use std::borrow::Cow;

// One entry per logical line, only for multi-line quotes. Absolute offsets
// refer directly to the caller's input, even inside a quote of a quote.
struct Line {
    local: usize,
    absolute: usize,
}

pub(super) struct Source<'a> {
    original: &'a str,
    pub text: Cow<'a, str>,
    base: usize,
    lines: Vec<Line>,
}

impl<'a> Source<'a> {
    pub fn new(original: &'a str) -> Self {
        Self {
            original,
            text: Cow::Borrowed(original),
            base: 0,
            lines: Vec::new(),
        }
    }

    fn offset(&self, pos: usize) -> usize {
        if self.lines.is_empty() {
            return self.base + pos;
        }
        let next = self.lines.partition_point(|line| line.local <= pos);
        let line = &self.lines[next - 1];
        line.absolute + (pos - line.local)
    }

    pub fn span(&self, start: usize, end: usize) -> Span {
        if self.lines.is_empty() {
            return Span {
                start: self.base + start,
                end: self.base + end,
            };
        }
        // End just after a logical LF belongs before the next quote prefix.
        let absolute_end = if end > start && self.text.as_bytes()[end - 1] == b'\n' {
            skip_newline(self.original, self.offset(end - 1))
        } else {
            self.offset(end)
        };
        Span {
            start: self.offset(start),
            end: absolute_end,
        }
    }

    /// For tokens whose grammar excludes line breaks.
    pub fn token(&self, start: usize, end: usize) -> &'a str {
        let absolute = self.offset(start);
        &self.original[absolute..absolute + (end - start)]
    }

    pub fn slice(&self, start: usize, end: usize) -> Cow<'a, str> {
        if self.lines.is_empty() {
            return Cow::Borrowed(&self.original[self.base + start..self.base + end]);
        }
        let logical = &self.text[start..end];
        let absolute = self.offset(start);
        let contiguous = &self.original.as_bytes()[absolute..absolute + logical.len()];
        if logical.as_bytes() == contiguous {
            Cow::Borrowed(&self.original[absolute..absolute + logical.len()])
        } else {
            Cow::Owned(logical.to_owned())
        }
    }

    /// Parse adjacent quote lines. Single-line quotes stay entirely borrowed.
    pub fn quote(&self, marker: usize, budget: &mut Budget) -> Result<Option<(Self, usize)>> {
        let text = self.text.as_ref();
        let mut at = marker;
        let mut lines = Vec::new();
        let mut normalized = String::new();
        loop {
            let start = at + 1 + space(&text[at + 1..]);
            let end = start + super::scan::line_len(&text[start..]);
            budget.work(end - at)?;
            let next = skip_newline(text, end);
            let more = text.as_bytes().get(next) == Some(&b'>');
            let absolute = self.offset(start);
            if !more && lines.is_empty() {
                if start == end {
                    return Ok(None);
                }
                let source = Self {
                    original: self.original,
                    text: Cow::Borrowed(&self.original[absolute..absolute + (end - start)]),
                    base: absolute,
                    lines,
                };
                return Ok(Some((source, skip_newline(text, next))));
            }
            if lines.is_empty() {
                // The second line is already known to exist. Leave room
                // for a short continuation without copying the first line.
                normalized.reserve((end - start + 1).max(64).min(text.len() - start));
            } else {
                normalized.push('\n');
            }
            lines.push(Line {
                local: normalized.len(),
                absolute,
            });
            normalized.push_str(&text[start..end]);
            if !more {
                let source = Self {
                    original: self.original,
                    text: Cow::Owned(normalized),
                    base: 0,
                    lines,
                };
                return Ok(Some((source, skip_newline(text, next))));
            }
            at = next;
        }
    }
}
