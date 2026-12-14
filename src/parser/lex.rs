use super::{Budget, FrameKind, Result, Source, Token, space};
use crate::{Argument, NodeKind};
use std::collections::BTreeMap;

#[inline]
fn ascii_len(text: &str, predicate: fn(u8) -> bool) -> usize {
    text.as_bytes()
        .iter()
        .position(|&b| !predicate(b))
        .unwrap_or(text.len())
}

#[inline]
fn word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

#[inline]
fn part(b: u8) -> bool {
    word(b) || matches!(b, b'-' | b'.')
}

fn after_alnum(text: &str, at: usize) -> bool {
    at > 0 && text.as_bytes()[at - 1].is_ascii_alphanumeric()
}

pub(super) fn emoji_code<'a>(
    src: &Source<'a>,
    at: usize,
    budget: &mut Budget,
) -> Result<Option<Token<'a>>> {
    // The upstream left-side lookahead is positioned on the colon itself.
    let text = &src.text;
    let end = at + 1 + ascii_len(&text[at + 1..], |b| word(b) || matches!(b, b'+' | b'-'));
    budget.work(end - at)?;
    if end == at + 1
        || text.as_bytes().get(end) != Some(&b':')
        || text
            .as_bytes()
            .get(end + 1)
            .is_some_and(u8::is_ascii_alphanumeric)
    {
        return Ok(None);
    }
    Ok(Some(Token::Node(
        NodeKind::EmojiCode(src.token(at + 1, end)),
        end + 1,
    )))
}

pub(super) fn emphasis<'a>(
    src: &Source<'a>,
    at: usize,
    bold: bool,
    budget: &mut Budget,
) -> Result<Option<Token<'a>>> {
    let text = &src.text;
    if !bold && after_alnum(text, at) {
        return Ok(None);
    }
    let width = if bold { 2 } else { 1 };
    let start = at + width;
    let mut end = start;
    while let Some(&b) = text.as_bytes().get(end) {
        if b.is_ascii_alphanumeric() {
            end += 1;
        } else {
            let n = space(&text[end..]);
            if n == 0 {
                break;
            }
            end += n;
        }
    }
    budget.work(end - at)?;
    if start == end || !text[end..].starts_with(&text[at..start]) {
        return Ok(None);
    }
    let children = super::literal_child(src, start, end, budget)?;
    Ok(Some(Token::Node(
        if bold {
            NodeKind::Bold(children)
        } else {
            NodeKind::Italic(children)
        },
        end + width,
    )))
}

pub(super) fn mention<'a>(
    src: &Source<'a>,
    at: usize,
    budget: &mut Budget,
) -> Result<Option<Token<'a>>> {
    let text = &src.text;
    if after_alnum(text, at) {
        return Ok(None);
    }
    let user_end = at + 1 + ascii_len(&text[at + 1..], part);
    if user_end == at + 1 {
        return Ok(None);
    }
    let mut end = user_end;
    let mut host = None;
    if text.as_bytes().get(end) == Some(&b'@') {
        let len = ascii_len(&text[end + 1..], part);
        if len != 0 {
            end += len + 1;
            host = Some(src.token(user_end + 1, end).trim_end_matches(['.', '-']));
        }
    }
    budget.work(end - at)?;
    let name = src.token(at + 1, user_end);
    let username = name.trim_end_matches(['.', '-']);
    if username.is_empty()
        || username.starts_with(['.', '-'])
        || host.is_some_and(|h| {
            h.is_empty() || h.starts_with(['.', '-']) || username.len() != name.len()
        })
    {
        return Ok(Some(Token::Text(end)));
    }
    let end = at + 1 + username.len() + host.map_or(0, |h| h.len() + 1);
    let acct = src.token(at, end);
    Ok(Some(Token::Node(
        NodeKind::Mention {
            username,
            host,
            acct,
        },
        end,
    )))
}

pub(super) fn hashtag<'a>(
    src: &Source<'a>,
    at: usize,
    depth: usize,
    budget: &mut Budget,
) -> Result<Option<Token<'a>>> {
    let end = balanced::<true>(&src.text, at + 1, depth, budget)?;
    if end == at + 1 || after_alnum(&src.text, at) {
        return Ok(None);
    }
    let body = src.token(at + 1, end);
    if body.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(None);
    }
    Ok(Some(Token::Node(NodeKind::Hashtag(body), end)))
}

pub(super) fn scheme(text: &str) -> Option<usize> {
    if text.starts_with("https://") {
        Some(8)
    } else if text.starts_with("http://") {
        Some(7)
    } else {
        None
    }
}

#[inline]
fn url_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric()
        || matches!(
            b,
            b'.' | b','
                | b'_'
                | b'/'
                | b':'
                | b'%'
                | b'#'
                | b'@'
                | b'$'
                | b'&'
                | b'?'
                | b'!'
                | b'~'
                | b'='
                | b'+'
                | b'-'
        )
}

pub(super) fn url<'a>(
    src: &Source<'a>,
    at: usize,
    depth: usize,
    budget: &mut Budget,
) -> Result<Option<Token<'a>>> {
    let Some(len) = scheme(&src.text[at..]) else {
        return Ok(None);
    };
    let start = at + len;
    // Only switch to the balanced scanner when an opening bracket appears.
    let prefix = ascii_len(&src.text[start..], url_byte);
    budget.work(prefix)?;
    let mut end = start + prefix;
    if matches!(src.text.as_bytes().get(end), Some(b'(' | b'[')) {
        end = balanced::<false>(&src.text, end, depth, budget)?;
    }
    if end == start {
        return Ok(None);
    }
    let trimmed = src.token(at, end).trim_end_matches(['.', ',']);
    if trimmed.len() == len {
        return Ok(Some(Token::Text(end)));
    }
    Ok(Some(Token::Node(
        NodeKind::Url {
            url: trimmed.into(),
            brackets: false,
        },
        at + trimmed.len(),
    )))
}

// Stop at the last complete top-level item. An unclosed pair rolls back to
// its opener. Only nested items spend the mfm-js grammar budget.
fn balanced<const TAG: bool>(
    text: &str,
    start: usize,
    depth: usize,
    budget: &mut Budget,
) -> Result<usize> {
    let mut ends = ['\0'; 65];
    let mut level = 0;
    let mut at = start;
    let mut complete = at;
    for ch in text[start..].chars() {
        let nesting = level == 0 || budget.nest(depth + level);
        if level != 0 && ends[level - 1] == ch {
            level -= 1;
        } else {
            let pair = match ch {
                '(' => Some(')'),
                '[' => Some(']'),
                '「' if TAG => Some('」'),
                '（' if TAG => Some('）'),
                _ => None,
            };
            if let Some(close) = pair {
                if !nesting || level == ends.len() {
                    break;
                }
                ends[level] = close;
                level += 1;
            } else if TAG {
                if matches!(
                    ch,
                    ' ' | '　'
                        | '\t'
                        | '\r'
                        | '\n'
                        | '.'
                        | ','
                        | '!'
                        | '?'
                        | '\''
                        | '"'
                        | '#'
                        | ':'
                        | '/'
                        | ']'
                        | '【'
                        | '】'
                        | ')'
                        | '」'
                        | '）'
                        | '<'
                        | '>'
                ) {
                    break;
                }
                if level != 0 && ch.len_utf16() == 2 {
                    budget.nest(depth + level);
                }
            } else if !ch.is_ascii() || !url_byte(ch as u8) {
                break;
            }
        }
        at += ch.len_utf8();
        if level == 0 {
            complete = at;
        }
    }
    budget.work(at - start)?;
    Ok(complete)
}

#[inline]
pub(super) fn function<'a>(src: &Source<'a>, at: usize, budget: &mut Budget) -> Result<Token<'a>> {
    let text = &src.text;
    let end = at + 2 + ascii_len(&text[at + 2..], word);
    if end == at + 2 {
        return Ok(Token::Text(end));
    }
    budget.work(end - at)?;
    let name = src.token(at + 2, end);
    match text.as_bytes().get(end) {
        Some(b' ') => Ok(Token::Open(FrameKind::Function(name, Vec::new()), end + 1)),
        Some(b'.') => function_with_args(src, name, end, budget),
        _ => Ok(Token::Text(end)),
    }
}

fn function_with_args<'a>(
    src: &Source<'a>,
    name: &'a str,
    mut end: usize,
    budget: &mut Budget,
) -> Result<Token<'a>> {
    let text = &src.text;
    let mut args = Vec::new();
    let mut positions = BTreeMap::new();
    let mut numeric = false;
    let mut separator = b'.';
    while text.as_bytes().get(end) == Some(&separator) {
        separator = b',';
        let begin = end + 1;
        let key_end = begin + ascii_len(&text[begin..], word);
        if key_end == begin {
            break;
        }
        let key = src.token(begin, key_end);
        end = key_end;
        let mut value = None;
        if text.as_bytes().get(end) == Some(&b'=') {
            let len = ascii_len(&text[end + 1..], part);
            if len != 0 {
                value = Some(src.token(end + 1, end + 1 + len));
                end += 1 + len;
            }
        }
        budget.work(end - begin + 1)?;
        // Assignment to this inherited JS accessor with a primitive value
        // creates no enumerable own property in mfm-js.
        if key == "__proto__" {
            continue;
        }
        let pair = Argument { key, value };
        let index = if args.len() < 8 {
            args.iter().position(|arg: &Argument<'_>| arg.key == key)
        } else {
            if positions.is_empty() {
                positions.extend(args.iter().enumerate().map(|(i, a)| (a.key, i)));
            }
            Some(*positions.entry(key).or_insert(args.len()))
        };
        if let Some(i) = index.filter(|&i| i < args.len()) {
            args[i] = pair;
        } else {
            numeric |= key.as_bytes()[0].is_ascii_digit();
            args.push(pair);
        }
    }
    if text.as_bytes().get(end) != Some(&b' ') {
        return Ok(Token::Text(end));
    }
    if numeric && args.len() > 1 {
        // JS enumerates canonical array indices first, in increasing order.
        args.sort_by_key(|a| {
            if a.key.len() > 1 && a.key.starts_with('0') {
                return u32::MAX;
            }
            a.key.parse::<u32>().unwrap_or(u32::MAX)
        });
    }
    Ok(Token::Open(FrameKind::Function(name, args), end + 1))
}
