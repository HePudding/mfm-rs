use crate::{Node, NodeKind};
use std::fmt::{self, Write};

/// Serialize to canonical MFM using the delimiter and spacing rules of mfm-js.
///
/// For example, `__bold__` becomes `**bold**`. Use [`crate::Span::slice`]
/// for the original spelling. Serialization does not escape user edits.
pub fn to_string(nodes: &[Node<'_>]) -> String {
    let mut s = buffer(nodes);
    write_mfm(&mut s, nodes).expect("formatting into a String is infallible");
    s
}

/// Return readable text with markup removed.
///
/// Blocks are separated by one LF. Links retain their label, search blocks
/// their query, and functions their body (including ruby readings).
/// Account names, hashtags, emoji codes, bare URLs, code and math are kept.
/// The result is unescaped text and can itself contain markup.
pub fn to_plain_text(nodes: &[Node<'_>]) -> String {
    let mut s = buffer(nodes);
    write_plain_text(&mut s, nodes).expect("formatting into a String is infallible");
    s
}

fn buffer(nodes: &[Node<'_>]) -> String {
    let hint = match (nodes.first(), nodes.last()) {
        (Some(first), Some(last)) => last.span.end.saturating_sub(first.span.start),
        _ => 0,
    };
    String::with_capacity(hint.min(1 << 20))
}

/// Stream canonical MFM into a reusable buffer or formatter.
pub fn write_mfm(out: &mut impl Write, nodes: &[Node<'_>]) -> fmt::Result {
    Writer { out, quotes: 0 }.tree::<false>(nodes)
}

/// Write [`to_plain_text`] output into a reusable buffer or formatter.
pub fn write_plain_text(out: &mut impl Write, nodes: &[Node<'_>]) -> fmt::Result {
    Writer { out, quotes: 0 }.tree::<true>(nodes)
}

impl fmt::Display for Node<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_mfm(f, std::slice::from_ref(self))
    }
}

// Prefix lines as we emit them, including newlines inside code and text.
// Nested quotes need no intermediate strings or second pass.
struct Writer<'w, W> {
    out: &'w mut W,
    quotes: usize,
}

enum End<'n> {
    Mark(&'static str),
    Quote,
    Link(&'n str),
}

impl<W: Write> Writer<'_, W> {
    fn emit(&mut self, mut text: &str) -> fmt::Result {
        if self.quotes != 0 {
            while let Some((line, rest)) = text.split_once('\n') {
                self.out.write_str(line)?;
                self.out.write_char('\n')?;
                for _ in 0..self.quotes {
                    self.out.write_str("> ")?;
                }
                text = rest;
            }
        }
        self.out.write_str(text)
    }

    fn tree<const PLAIN: bool>(&mut self, nodes: &[Node<'_>]) -> fmt::Result {
        let mut prev_block = false;
        for (index, node) in nodes.iter().enumerate() {
            let block = node.is_block();
            if index != 0 && (block || prev_block) {
                self.emit("\n")?;
            }
            // Keep formatting temporaries out of the bounded recursive frame.
            if let Some(end) = self.begin::<PLAIN>(node)? {
                self.tree::<PLAIN>(node.children())?;
                match end {
                    End::Mark(mark) => self.emit(mark)?,
                    End::Quote => self.quotes -= 1,
                    End::Link(url) => {
                        self.emit("](")?;
                        self.emit(url)?;
                        self.emit(")")?;
                    }
                }
            }
            prev_block = block;
        }
        Ok(())
    }

    fn begin<'n, const PLAIN: bool>(
        &mut self,
        node: &'n Node<'_>,
    ) -> Result<Option<End<'n>>, fmt::Error> {
        use NodeKind::*;
        match &node.kind {
            Text(text) => self.emit(text)?,
            UnicodeEmoji(value) | Mention { acct: value, .. } => self.emit(value)?,
            EmojiCode(name) => write!(self.out, ":{name}:")?,
            Hashtag(tag) => write!(self.out, "#{tag}")?,
            Url { url, brackets } => {
                if !PLAIN && *brackets {
                    self.emit("<")?;
                }
                self.emit(url)?;
                if !PLAIN && *brackets {
                    self.emit(">")?;
                }
            }
            Search { query, content } => self.emit(if PLAIN { query } else { content })?,
            CodeBlock { code, lang } => {
                if !PLAIN {
                    self.emit("```")?;
                    self.emit(lang.unwrap_or_default())?;
                    self.emit("\n")?;
                }
                self.emit(code)?;
                if !PLAIN {
                    self.emit("\n```")?;
                }
            }
            MathBlock(formula) => {
                if !PLAIN {
                    self.emit("\\[\n")?;
                }
                self.emit(formula)?;
                if !PLAIN {
                    self.emit("\n\\]")?;
                }
            }
            MathInline(value) | InlineCode(value) if PLAIN => self.emit(value)?,
            MathInline(formula) => write!(self.out, "\\({formula}\\)")?,
            InlineCode(code) => write!(self.out, "`{code}`")?,
            _ if PLAIN => return Ok(Some(End::Mark(""))),
            Quote(_) => {
                self.emit("> ")?;
                self.quotes += 1;
                return Ok(Some(End::Quote));
            }
            Link { silent, url, .. } => {
                self.emit(if *silent { "?[" } else { "[" })?;
                return Ok(Some(End::Link(url)));
            }
            Fn { name, args, .. } => {
                write!(self.out, "$[{name}")?;
                for (i, arg) in args.iter().enumerate() {
                    self.out.write_char(if i == 0 { '.' } else { ',' })?;
                    self.out.write_str(arg.key)?;
                    if let Some(value) = arg.value {
                        write!(self.out, "={value}")?;
                    }
                }
                self.emit(" ")?;
                return Ok(Some(End::Mark("]")));
            }
            Center(_) => return self.wrap("<center>\n", "\n</center>"),
            Plain(_) => return self.wrap("<plain>\n", "\n</plain>"),
            Bold(_) => return self.wrap("**", "**"),
            Small(_) => return self.wrap("<small>", "</small>"),
            Italic(_) => return self.wrap("<i>", "</i>"),
            Strike(_) => return self.wrap("~~", "~~"),
        }
        Ok(None)
    }

    fn wrap(
        &mut self,
        open: &str,
        close: &'static str,
    ) -> Result<Option<End<'static>>, fmt::Error> {
        self.emit(open)?;
        Ok(Some(End::Mark(close)))
    }
}
