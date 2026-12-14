use super::{Budget, FrameKind, Result, Source, Token, lex, line_begin, line_end, skip_newline};
use crate::NodeKind;
use std::ops::Range;

/// Find a line boundary in byte blocks. CR and LF can never be inside
/// a multi-byte scalar, so the result is always a valid string index.
pub(super) fn line_len(text: &str) -> usize {
    let bytes = text.as_bytes();
    let mut start = 0;
    for block in bytes.chunks_exact(32) {
        let found = block
            .iter()
            .fold(0u8, |mask, &b| mask | u8::from(super::newline(b)));
        if found != 0 {
            break;
        }
        start += 32;
    }
    start
        + bytes[start..]
            .iter()
            .position(|&b| super::newline(b))
            .unwrap_or(bytes.len() - start)
}

/// Last scanned region for one state-independent terminator. Repeated
/// unclosed openers inside the region can reuse its end.
#[derive(Default)]
struct Scan(Range<usize>);

impl Scan {
    fn until(
        &mut self,
        text: &str,
        from: usize,
        budget: &mut Budget,
        find: impl FnOnce(&str) -> Option<usize>,
    ) -> Result<usize> {
        if self.0.start <= from && from <= self.0.end && self.0.end != 0 {
            return Ok(self.0.end);
        }
        let end = find(&text[from..]).map_or(text.len(), |i| from + i);
        budget.work(end - from)?;
        self.0 = from..end;
        Ok(end)
    }
}

#[derive(Default)]
pub(super) struct Scans {
    plain: Scan,
    code: Scan,
    math: Scan,
    formula: Scan,
    angle: Scan,
}

fn trim_newline(text: &str) -> usize {
    if text.ends_with("\r\n") {
        text.len() - 2
    } else if text.ends_with(['\r', '\n']) {
        text.len() - 1
    } else {
        text.len()
    }
}

impl Scans {
    pub fn plain<'a>(
        &mut self,
        src: &Source<'a>,
        at: usize,
        budget: &mut Budget,
    ) -> Result<Option<Token<'a>>> {
        let text = src.text.as_ref();
        let start = skip_newline(text, at + "<plain>".len());
        let close = self
            .plain
            .until(text, start, budget, |s| s.find("</plain>"))?;
        if close == text.len() {
            return Ok(None);
        }
        let end = start + trim_newline(&text[start..close]);
        if end == start {
            return Ok(None);
        }
        let children = super::literal_child(src, start, end, budget)?;
        Ok(Some(Token::Node(
            NodeKind::Plain(children),
            close + "</plain>".len(),
        )))
    }

    pub fn math_block<'a>(
        &mut self,
        src: &Source<'a>,
        at: usize,
        budget: &mut Budget,
    ) -> Result<Option<Token<'a>>> {
        let text = src.text.as_ref();
        let start = skip_newline(text, at + 2);
        let close = self.math.until(text, start, budget, |s| s.find("\\]"))?;
        if close == text.len() || !line_end(text, close + 2) {
            return Ok(None);
        }
        let end = start + trim_newline(&text[start..close]);
        if end == start {
            return Ok(None);
        }
        Ok(Some(Token::Node(
            NodeKind::MathBlock(src.slice(start, end)),
            skip_newline(text, close + 2),
        )))
    }

    pub fn math_inline<'a>(
        &mut self,
        src: &Source<'a>,
        at: usize,
        budget: &mut Budget,
    ) -> Result<Option<Token<'a>>> {
        let start = at + 2;
        let end = self.formula.until(&src.text, start, budget, |s| {
            s.match_indices(['\r', '\n', '\\'])
                .find_map(|(i, c)| (c != "\\" || s[i..].starts_with("\\)")).then_some(i))
        })?;
        if end == start || !src.text[end..].starts_with("\\)") {
            return Ok(None);
        }
        Ok(Some(Token::Node(
            NodeKind::MathInline(src.token(start, end)),
            end + 2,
        )))
    }

    pub fn code_block<'a>(
        &mut self,
        src: &Source<'a>,
        at: usize,
        budget: &mut Budget,
    ) -> Result<Option<Token<'a>>> {
        let text = src.text.as_ref();
        let lang_start = at + 3;
        let lang_end = lang_start + line_len(&text[lang_start..]);
        budget.work(lang_end - at)?;
        if lang_end == text.len() {
            return Ok(None);
        }
        let start = skip_newline(text, lang_end);
        let end = self.code.until(text, start, budget, |s| {
            // The closing fence requires its own preceding newline and EOL.
            s.match_indices("```").find_map(|(i, _)| {
                if i > 0 && line_begin(s, i) && line_end(s, i + 3) {
                    Some(trim_newline(&s[..i]))
                } else {
                    None
                }
            })
        })?;
        if end == start || end == text.len() {
            return Ok(None);
        }
        let lang = src
            .token(lang_start, lang_end)
            .trim_matches(|ch: char| ch == '\u{feff}' || (ch.is_whitespace() && ch != '\u{85}'));
        let kind = NodeKind::CodeBlock {
            code: src.slice(start, end),
            lang: (!lang.is_empty()).then_some(lang),
        };
        Ok(Some(Token::Node(
            kind,
            skip_newline(text, skip_newline(text, end) + 3),
        )))
    }

    pub fn angle_url<'a>(
        &mut self,
        src: &Source<'a>,
        at: usize,
        budget: &mut Budget,
    ) -> Result<Option<Token<'a>>> {
        let text = src.text.as_ref();
        let Some(scheme) = lex::scheme(&text[at + 1..]) else {
            return Ok(None);
        };
        let start = at + 1 + scheme;
        let end = self
            .angle
            .until(text, start, budget, |s| s.find(['>', ' ', '\t', '　']))?;
        if start == end || text.as_bytes().get(end) != Some(&b'>') {
            return Ok(None);
        }
        let url = src.slice(at + 1, end);
        Ok(Some(Token::Node(
            NodeKind::Url {
                url,
                brackets: true,
            },
            end + 1,
        )))
    }

    pub fn after_label<'a>(
        &mut self,
        src: &Source<'a>,
        at: usize,
        depth: usize,
        budget: &mut Budget,
    ) -> Result<Option<(std::borrow::Cow<'a, str>, usize)>> {
        if !src.text[at..].starts_with("](") {
            return Ok(None);
        }
        let target = if src.text[at + 2..].starts_with('<') {
            self.angle_url(src, at + 2, budget)?
        } else {
            lex::url(src, at + 2, depth, budget)?
        };
        if let Some(Token::Node(NodeKind::Url { url, .. }, end)) = target {
            if src.text.as_bytes().get(end) == Some(&b')') {
                return Ok(Some((url, end + 1)));
            }
        }
        Ok(None)
    }
}

pub(super) fn inline_code<'a>(
    src: &Source<'a>,
    at: usize,
    budget: &mut Budget,
) -> Result<Option<Token<'a>>> {
    let rest = &src.text[at + 1..];
    let len = rest.find(['`', '´', '\r', '\n']).unwrap_or(rest.len());
    budget.work(len)?;
    if len == 0 || rest.as_bytes().get(len) != Some(&b'`') {
        return Ok(None);
    }
    let end = at + 1 + len;
    Ok(Some(Token::Node(
        NodeKind::InlineCode(src.token(at + 1, end)),
        end + 1,
    )))
}

pub(super) fn block<'a>(
    src: &Source<'a>,
    scans: &mut Scans,
    at: usize,
    budget: &mut Budget,
) -> Result<Option<Token<'a>>> {
    let text = src.text.as_ref();
    let start = skip_newline(text, at);
    if !line_begin(text, start) {
        return Ok(None);
    }
    let line = &text[start..];
    if line.starts_with("<center>") {
        let body = skip_newline(text, start + "<center>".len());
        return Ok(Some(Token::Open(FrameKind::Center, body)));
    }
    if line.starts_with("```") {
        return scans.code_block(src, start, budget);
    }
    if line.starts_with("\\[") {
        return scans.math_block(src, start, budget);
    }
    let marker = skip_newline(text, start);
    if text[marker..].starts_with('>') {
        if let Some((source, end)) = src.quote(marker, budget)? {
            return Ok(Some(Token::Quote(source, end)));
        }
    }
    Ok(None)
}

pub(super) fn search<'a>(
    src: &Source<'a>,
    at: usize,
    budget: &mut Budget,
) -> Result<Option<Token<'a>>> {
    let text = src.text.as_ref();
    let start = skip_newline(text, at);
    if !line_begin(text, start) {
        return Ok(None);
    }
    let end = start + line_len(&text[start..]);
    budget.work(end - start)?;
    let content = src.token(start, end);
    // Both Japanese and English button spellings occupy six UTF-8 bytes.
    let width = if content.ends_with(']') { 8 } else { 6 };
    if content.len() <= width {
        return Ok(None);
    }
    let button = &content.as_bytes()[content.len() - width..];
    if !button.eq_ignore_ascii_case(b"search")
        && !button.eq_ignore_ascii_case(b"[search]")
        && button != "検索".as_bytes()
        && button != "[検索]".as_bytes()
    {
        return Ok(None);
    }
    let Some(query) = content[..content.len() - width].strip_suffix([' ', '\t', '　']) else {
        return Ok(None);
    };
    if query.is_empty() {
        return Ok(None);
    }
    Ok(Some(Token::Node(
        NodeKind::Search { query, content },
        skip_newline(text, end),
    )))
}
