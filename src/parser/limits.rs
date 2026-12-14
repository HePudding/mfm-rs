use super::Result;
use crate::Node;
use std::fmt;

/// A configured resource limit was exceeded. Invalid markup itself is text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ParseError {
    /// The input is longer than [`Parser::max_bytes`].
    InputTooLong,
    /// Too many AST nodes would be live, including speculative children.
    TooManyNodes,
    /// The parser exhausted [`Parser::max_work`].
    WorkLimit,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InputTooLong => "MFM input exceeds the byte limit",
            Self::TooManyNodes => "MFM node limit exceeded",
            Self::WorkLimit => "MFM parsing work limit exceeded",
        })
    }
}

impl std::error::Error for ParseError {}

/// Reusable parser configuration. Each parse has an independent budget.
///
/// Defaults are 1 MiB of UTF-8, 100,000 nodes, 64 Mi work units, and the
/// mfm-js nesting limit of 20. Smaller limits are useful for short messages.
///
/// ```
/// use mfm_rs::{ParseError, Parser};
/// let parser = Parser::default().max_bytes(64).max_nodes(2).nest_limit(4);
/// assert_eq!(parser.parse(":one: :two:"), Err(ParseError::TooManyNodes));
/// assert!(parser.parse("**ok**").is_ok());
/// ```
#[derive(Clone, Copy, Debug)]
#[must_use]
pub struct Parser {
    max_bytes: usize,
    max_nodes: usize,
    max_work: usize,
    nest_limit: usize,
}

impl Default for Parser {
    fn default() -> Self {
        Self {
            max_bytes: 1 << 20,
            max_nodes: 100_000,
            max_work: 64 << 20,
            nest_limit: 20,
        }
    }
}

impl Parser {
    /// Bound input size in UTF-8 bytes, checked before scanning.
    pub const fn max_bytes(mut self, bytes: usize) -> Self {
        self.max_bytes = bytes;
        self
    }

    /// Bound the live node count across the whole tree, including text,
    /// wrappers and speculative subtrees. Discarded subtrees return their quota.
    pub const fn max_nodes(mut self, count: usize) -> Self {
        self.max_nodes = count;
        self
    }

    /// Set a deterministic work budget. Each byte costs at least one unit.
    /// Scans, speculative parses and quote normalization cost extra units.
    /// The exact accounting may change with parser optimizations.
    pub const fn max_work(mut self, units: usize) -> Self {
        self.max_work = units;
        self
    }

    /// Set the mfm-js `nestLimit`. Nested grammar attempts at or above the
    /// limit consume literal text instead. A limit of 0 keeps top-level
    /// syntax. Values above 64 are capped at 64 to bound tree depth.
    pub fn nest_limit(mut self, depth: usize) -> Self {
        self.nest_limit = depth.min(64);
        self
    }

    /// Parse full MFM using this configuration.
    pub fn parse<'a>(&self, input: &'a str) -> Result<Vec<Node<'a>>> {
        super::run(input, Budget::new(self, input, false)?, false)
    }

    /// Parse emoji, custom emoji, plain regions and text.
    pub fn parse_simple<'a>(&self, input: &'a str) -> Result<Vec<Node<'a>>> {
        super::run(input, Budget::new(self, input, true)?, true)
    }
}

pub(super) struct Budget {
    pub nodes_left: usize,
    remaining: usize,
    limit: usize,
    nested: usize,
}

// Each leading byte represents one UTF-16 unit, with one extra unit for
// four-byte scalars. Bounded partial sums let LLVM vectorize the count.
fn utf16_len(input: &str) -> usize {
    if input.is_ascii() {
        return input.len();
    }
    input
        .as_bytes()
        .chunks(64)
        .map(|chunk| {
            let count: u8 = chunk
                .iter()
                .map(|&b| u8::from(b & 0xc0 != 0x80) + u8::from(b >= 0xf0))
                .sum();
            usize::from(count)
        })
        .sum()
}

impl Budget {
    fn new(parser: &Parser, input: &str, simple: bool) -> Result<Self> {
        if input.len() > parser.max_bytes {
            return Err(ParseError::InputTooLong);
        }
        let remaining = parser
            .max_work
            .checked_sub(input.len())
            .ok_or(ParseError::WorkLimit)?;
        let nested = if simple {
            0
        } else {
            utf16_len(input).saturating_mul(20).saturating_add(1000)
        };
        Ok(Self {
            nodes_left: parser.max_nodes,
            remaining,
            limit: parser.nest_limit,
            nested,
        })
    }

    #[inline]
    pub fn node(&mut self) -> Result<()> {
        self.nodes_left = self
            .nodes_left
            .checked_sub(1)
            .ok_or(ParseError::TooManyNodes)?;
        Ok(())
    }

    #[inline]
    pub fn work(&mut self, units: usize) -> Result<()> {
        self.remaining = self
            .remaining
            .checked_sub(units)
            .ok_or(ParseError::WorkLimit)?;
        Ok(())
    }

    // mfm-js counts attempted nested items, including failed attempts and
    // individual UTF-16 code units of fallback text. This grammar rule is
    // independent from the caller's hard resource limits.
    #[inline]
    pub fn nest(&mut self, depth: usize) -> bool {
        if self.nested == 0 {
            return false;
        }
        self.nested -= 1;
        depth < self.limit
    }

    pub fn literal_tail(&mut self, text: &str) {
        if self.nested > 0 && text.len() > 1 {
            self.nested = self
                .nested
                .saturating_sub(utf16_len(text).saturating_sub(1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Budget, Parser, utf16_len};
    use crate::{NodeKind, parser::run};

    // Port of the three nest-budget checks from mfm-js v0.28.0
    // test/core.ts (MIT, see licenses/mfm-js-MIT.txt).
    #[test]
    fn upstream_nested_attempt_budget() {
        let input = "**<i>a</i>**";
        for attempts in [0, 2, usize::MAX] {
            let mut budget = Budget::new(&Parser::default(), input, false).unwrap();
            budget.nested = attempts;
            let nodes = run(input, budget, false).unwrap();
            assert!(matches!(nodes[0].kind, NodeKind::Bold(_)));
            let child = &nodes[0].children()[0];
            if attempts == 0 {
                assert!(matches!(&child.kind, NodeKind::Text(t) if t == "<i>a</i>"));
            } else {
                assert!(matches!(child.kind, NodeKind::Italic(_)));
                assert!(matches!(&child.children()[0].kind, NodeKind::Text(t) if t == "a"));
            }
        }
    }

    #[test]
    fn utf16_counts_include_astral_scalars_across_blocks() {
        for prefix in 0..64 {
            let s = "a".repeat(prefix) + &"β漢🙂\u{fe0f}".repeat(128);
            assert_eq!(utf16_len(&s), s.encode_utf16().count());
        }
    }
}
