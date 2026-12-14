//! Iterative parser. Grammar order follows misskey-dev/mfm.js v0.28.0
//! (MIT, see licenses/mfm-js-MIT.txt). No byte offset points into a UTF-8
//! continuation byte, even when a syntactic prefix fails partway through.

mod frame;
mod lex;
mod limits;
mod scan;
mod source;

use crate::{Node, NodeKind, emoji};
use frame::{Failures, Frame, FrameKind};
use limits::Budget;
pub use limits::{ParseError, Parser};
use scan::Scans;
use source::Source;
use std::borrow::Cow;
use std::collections::BTreeMap;

type Result<T> = std::result::Result<T, ParseError>;

/// Parse the full MFM grammar with the default [`Parser`] limits.
pub fn parse(input: &str) -> Result<Vec<Node<'_>>> {
    Parser::default().parse(input)
}

/// Parse only emoji, custom emoji, `<plain>` regions and text.
pub fn parse_simple(input: &str) -> Result<Vec<Node<'_>>> {
    Parser::default().parse_simple(input)
}

#[inline]
fn newline(b: u8) -> bool {
    matches!(b, b'\r' | b'\n')
}

#[inline]
fn line_begin(text: &str, at: usize) -> bool {
    at == 0 || newline(text.as_bytes()[at - 1])
}

#[inline]
fn line_end(text: &str, at: usize) -> bool {
    at == text.len() || newline(text.as_bytes()[at])
}

#[inline]
fn skip_newline(text: &str, at: usize) -> usize {
    match text.as_bytes().get(at) {
        Some(b'\n') => at + 1,
        Some(b'\r') => at + 1 + usize::from(text.as_bytes().get(at + 1) == Some(&b'\n')),
        _ => at,
    }
}

#[inline]
fn space(text: &str) -> usize {
    match text.as_bytes().first() {
        Some(b' ' | b'\t') => 1,
        Some(0xe3) if text.starts_with('　') => 3,
        _ => 0,
    }
}

fn literal_child<'a>(
    src: &Source<'a>,
    start: usize,
    end: usize,
    budget: &mut Budget,
) -> Result<Vec<Node<'a>>> {
    budget.node()?;
    Ok(vec![Node {
        span: src.span(start, end),
        kind: NodeKind::Text(src.slice(start, end)),
    }])
}

enum Token<'a> {
    Text(usize),
    Node(NodeKind<'a>, usize),
    Open(FrameKind<'a>, usize),
    Quote(Source<'a>, usize),
}

struct Document<'a> {
    src: Source<'a>,
    scans: Scans,
    failures: Failures,
}

impl<'a> Document<'a> {
    fn new(src: Source<'a>) -> Self {
        Self {
            src,
            scans: Scans::default(),
            failures: Failures::default(),
        }
    }

    fn token(
        &mut self,
        frame: &Frame<'a>,
        at: usize,
        depth: usize,
        simple: bool,
        budget: &mut Budget,
    ) -> Result<Option<Token<'a>>> {
        let src = &self.src;
        let rest = &src.text[at..];
        let first = rest.as_bytes()[0];
        if emoji::possible_start(first) {
            let len = emoji::match_len(rest);
            if len > 0 {
                return Ok(Some(Token::Node(
                    NodeKind::UnicodeEmoji(src.token(at, at + len)),
                    at + len,
                )));
            }
        }
        if rest.starts_with('\u{fe0f}') {
            return Ok(Some(Token::Text(at + 3)));
        }
        if first == b':' {
            return lex::emoji_code(src, at, budget);
        }
        if rest.starts_with("<plain>") {
            return self.scans.plain(src, at, budget);
        }
        if simple {
            return Ok(None);
        }
        if frame.kind.full() && matches!(first, b'\r' | b'\n' | b'<' | b'`' | b'>' | b'\\') {
            if let Some(token) = scan::block(src, &mut self.scans, at, budget)? {
                return Ok(Some(token));
            }
        }
        use FrameKind::*;
        let enabled = !frame.in_label;
        let (kind, width) = match first {
            b'<' if rest.starts_with("<small>") => (Small, 7),
            b'<' if rest.starts_with("<b>") => (BoldTag, 3),
            b'<' if rest.starts_with("<i>") => (Italic, 3),
            b'<' if rest.starts_with("<s>") => (StrikeTag, 3),
            b'<' if enabled => return self.scans.angle_url(src, at, budget),
            b'*' if rest.starts_with("***") => (Big, 3),
            b'*' if rest.starts_with("**") => (Bold, 2),
            b'*' | b'_' => return lex::emphasis(src, at, rest.starts_with("__"), budget),
            b'`' => return scan::inline_code(src, at, budget),
            b'\\' if rest.starts_with("\\(") => return self.scans.math_inline(src, at, budget),
            b'~' if rest.starts_with("~~") => (Strike, 2),
            b'$' if rest.starts_with("$[") => return lex::function(src, at, budget).map(Some),
            b'@' if enabled => return lex::mention(src, at, budget),
            b'#' if enabled => return lex::hashtag(src, at, depth, budget),
            b'[' if enabled => (Label(false), 1),
            b'?' if enabled && rest.starts_with("?[") => (Label(true), 2),
            b'h' if enabled => return lex::url(src, at, depth, budget),
            _ => return Ok(None),
        };
        Ok(Some(Token::Open(kind, at + width)))
    }

    fn close(
        &mut self,
        frame: &Frame<'a>,
        pos: usize,
        depth: usize,
        budget: &mut Budget,
    ) -> Result<Option<(usize, Cow<'a, str>)>> {
        if pos == frame.body || self.failures.contains(frame, depth, pos) {
            return Ok(None);
        }
        let text = &self.src.text;
        let end = match frame.kind {
            FrameKind::Label(_) => {
                let target = self.scans.after_label(&self.src, pos, depth - 1, budget)?;
                return Ok(target.map(|(url, end)| (end, url)));
            }
            FrameKind::Center => {
                let before = skip_newline(text, pos);
                if before == text.len() {
                    return Ok(None);
                }
                let after = before + "</center>".len();
                if !line_end(text, after) {
                    return Ok(None);
                }
                skip_newline(text, after)
            }
            _ if pos == text.len() || newline(text.as_bytes()[pos]) => return Ok(None),
            _ => pos + frame.kind.closing().len(),
        };
        Ok(Some((end, Cow::Borrowed(""))))
    }
}

// Always consume the first character after a miss. Subsequent bytes can be
// scanned without decoding until a grammar lead, delimiter or line boundary.
fn literal_end(text: &str, pos: usize, simple: bool) -> usize {
    let bytes = text.as_bytes();
    if !simple && newline(bytes[pos]) {
        return pos + 1;
    }
    let mut end = pos + 1;
    while end < bytes.len() {
        let b = bytes[end];
        if emoji::possible_start(b)
            || matches!(b, b'<' | b':')
            || (!simple
                && (matches!(
                    b,
                    b'\r' | b'\n' | b'_' | b'`' | b'\\' | b'~' | b'$' | b'@' | b'[' | b']' | b'?'
                ) || (b == b'h' && bytes.get(end + 1) == Some(&b't'))))
        {
            break;
        }
        end += 1;
    }
    end
}

fn run<'a>(input: &'a str, mut budget: Budget, simple: bool) -> Result<Vec<Node<'a>>> {
    let mut doc = Document::new(Source::new(input));
    let mut quotes = Vec::new();
    // mfm-js keys failed parses by the logical input string. Repeated
    // quotations share those failures, but never share source positions.
    let mut quote_failures = BTreeMap::new();
    let mut parents = Vec::new();
    let mut frame = Frame::new(FrameKind::Root, 0, 0, false, &budget);
    let mut pos = 0;

    loop {
        let depth = parents.len();
        if frame.kind.stops(&doc.src.text, pos) || doc.failures.contains(&frame, depth, pos) {
            let Some(mut parent): Option<Frame<'a>> = parents.pop() else {
                frame.flush(&doc.src, pos, &mut budget)?;
                return Ok(frame.children);
            };
            let start = frame.start;
            if let FrameKind::Quote(end) = frame.kind {
                frame.flush(&doc.src, pos, &mut budget)?;
                if !doc.failures.is_empty() {
                    quote_failures.insert(doc.src.text, doc.failures);
                }
                doc = quotes.pop().expect("every quote saves its source");
                parent.push(
                    &doc.src,
                    start,
                    end,
                    NodeKind::Quote(frame.children),
                    &mut budget,
                )?;
                pos = end;
            } else if let Some((end, url)) = doc.close(&frame, pos, depth, &mut budget)? {
                frame.flush(&doc.src, pos, &mut budget)?;
                let children = frame.children;
                let kind = match frame.kind {
                    FrameKind::Center => NodeKind::Center(children),
                    FrameKind::Big => NodeKind::Fn {
                        name: "tada",
                        args: Vec::new(),
                        children,
                    },
                    FrameKind::Bold | FrameKind::BoldTag => NodeKind::Bold(children),
                    FrameKind::Small => NodeKind::Small(children),
                    FrameKind::Italic => NodeKind::Italic(children),
                    FrameKind::Strike | FrameKind::StrikeTag => NodeKind::Strike(children),
                    FrameKind::Function(name, args) => NodeKind::Fn {
                        name,
                        args,
                        children,
                    },
                    FrameKind::Label(silent) => NodeKind::Link {
                        silent,
                        url,
                        children,
                    },
                    FrameKind::Root | FrameKind::Quote(_) => {
                        unreachable!("full parser has no closer")
                    }
                };
                parent.push(&doc.src, start, end, kind, &mut budget)?;
                pos = end;
            } else {
                budget.nodes_left = frame.quota;
                if matches!(frame.kind, FrameKind::Label(_) | FrameKind::Center) {
                    if frame.body < pos {
                        doc.failures.remember(&frame, depth, pos);
                    }
                    // These two rules backtrack. At line start, a search
                    // button can still claim the entire line.
                    if let Some(Token::Node(kind, end)) = if parent.kind.full() {
                        scan::search(&doc.src, start, &mut budget)?
                    } else {
                        None
                    } {
                        parent.push(&doc.src, start, end, kind, &mut budget)?;
                        pos = end;
                    } else {
                        pos = start + 1;
                    }
                } else {
                    // The seqOrText rules keep the whole consumed prefix
                    // as text, including any tentatively parsed children.
                    parent.consumed(start, pos);
                }
            }
            frame = parent;
            continue;
        }

        let nested = !frame.kind.full();
        let mut token = if !nested || budget.nest(depth) {
            doc.token(&frame, pos, depth, simple, &mut budget)?
        } else {
            None
        };
        if token.is_none() && !nested && !simple {
            token = scan::search(&doc.src, pos, &mut budget)?;
        }
        match token {
            None => {
                // A failed item boundary can occur in the middle of an
                // ordinary run. Preserve the exact number of nest attempts.
                let end = if nested && doc.failures.may_revisit(&frame, depth, pos) {
                    pos + doc.src.text[pos..].chars().next().unwrap().len_utf8()
                } else {
                    literal_end(&doc.src.text, pos, simple)
                };
                if nested {
                    budget.literal_tail(&doc.src.text[pos..end]);
                    budget.work(end - pos)?;
                }
                pos = end;
            }
            Some(Token::Text(end)) => {
                frame.consumed(pos, end);
                pos = end;
            }
            Some(Token::Node(kind, end)) => {
                frame.push(&doc.src, pos, end, kind, &mut budget)?;
                pos = end;
            }
            Some(Token::Open(kind, body)) => {
                let label = frame.in_label || matches!(kind, FrameKind::Label(_));
                parents.push(frame);
                frame = Frame::new(kind, pos, body, label, &budget);
                pos = body;
            }
            Some(Token::Quote(source, end)) => {
                quotes.push(doc);
                parents.push(frame);
                doc = Document::new(source);
                if let Some(cached) = quote_failures.remove(doc.src.text.as_ref()) {
                    doc.failures = cached;
                }
                frame = Frame::new(FrameKind::Quote(end), pos, 0, false, &budget);
                pos = if budget.nest(depth + 1) {
                    0
                } else {
                    budget.literal_tail(&doc.src.text);
                    doc.src.text.len()
                };
            }
        }
    }
}
