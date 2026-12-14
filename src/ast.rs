use std::borrow::Cow;
use std::ops::Range;

/// A half-open range in the original UTF-8 source, measured in bytes.
///
/// A block includes the surrounding line breaks it consumed. A span inside
/// a multi-line quote may cover intervening `> ` prefixes and original CRLFs.
/// The node's value contains the logical, unquoted text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Span {
    /// Inclusive start.
    pub start: usize,
    /// Exclusive end.
    pub end: usize,
}

impl Span {
    /// Return the range for indexing the original string.
    pub const fn range(self) -> Range<usize> {
        self.start..self.end
    }

    /// Look up the source, returning `None` for invalid bounds or UTF-8 boundaries.
    pub fn slice(self, source: &str) -> Option<&str> {
        source.get(self.range())
    }
}

/// One effective function argument, in mfm-js enumeration order.
///
/// A duplicate key keeps its first position and its last value. The raw
/// header, including any duplicates, is available from the enclosing span.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Argument<'a> {
    /// Parameter name, without the dot or comma.
    pub key: &'a str,
    /// `None` denotes a flag such as `alternate` in `$[spin.alternate x]`.
    pub value: Option<&'a str>,
}

/// A syntax node. Its span is provenance and does not change on edits.
#[derive(Debug, PartialEq, Eq)]
pub struct Node<'a> {
    /// The original source range including markup.
    pub span: Span,
    /// The payload and any children.
    pub kind: NodeKind<'a>,
}

// Keep Vec::clone's generic machinery out of each recursive level. This
// also keeps cloning deep parsed trees affordable on small debug stacks.
impl Clone for Node<'_> {
    fn clone(&self) -> Self {
        let mut children = Vec::with_capacity(self.children().len());
        for child in self.children() {
            children.push(child.clone());
        }
        self.clone_with_children(children)
    }
}

/// The five block and fifteen inline kinds of mfm-js 0.28.0.
///
/// Values borrow the input wherever possible. [`Cow`] can hold an owned
/// value when quote prefixes or line endings make it discontiguous.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NodeKind<'a> {
    /// A block of quoted lines, recursively parsed as full MFM.
    Quote(Vec<Node<'a>>),
    /// A search query followed by a search button.
    Search {
        /// Query without the separator or button.
        query: &'a str,
        /// Original line including the button.
        content: &'a str,
    },
    /// Fenced code, excluding the fence lines.
    CodeBlock {
        /// Literal code.
        code: Cow<'a, str>,
        /// Trimmed language hint, if present.
        lang: Option<&'a str>,
    },
    /// Display math, without the delimiters.
    MathBlock(Cow<'a, str>),
    /// Centered inline content.
    Center(Vec<Node<'a>>),
    /// One matched Unicode emoji sequence.
    UnicodeEmoji(&'a str),
    /// A custom emoji name, without colons.
    EmojiCode(&'a str),
    /// Bold text.
    Bold(Vec<Node<'a>>),
    /// Small text.
    Small(Vec<Node<'a>>),
    /// Italic text.
    Italic(Vec<Node<'a>>),
    /// Struck-through text.
    Strike(Vec<Node<'a>>),
    /// Inline code without backticks.
    InlineCode(&'a str),
    /// Inline math without delimiters.
    MathInline(&'a str),
    /// A local or remote account.
    Mention {
        /// Local username.
        username: &'a str,
        /// Remote host, if present.
        host: Option<&'a str>,
        /// Complete mention, including the initial `@`.
        acct: &'a str,
    },
    /// Hashtag body without `#`.
    Hashtag(&'a str),
    /// A bare or angle-bracketed URL.
    Url {
        /// URL without brackets.
        url: Cow<'a, str>,
        /// Whether the source used angle brackets.
        brackets: bool,
    },
    /// A link with a formatted label.
    Link {
        /// Whether the `?` prefix was present.
        silent: bool,
        /// Link target.
        url: Cow<'a, str>,
        /// Inline label.
        children: Vec<Node<'a>>,
    },
    /// An MFM function, including `ruby` and the `***` shorthand for `tada`.
    Fn {
        /// Function name as written, or `tada` for the shorthand.
        name: &'a str,
        /// Ordered flags and key-value pairs.
        args: Vec<Argument<'a>>,
        /// Inline function body, including both parts of ruby annotations.
        children: Vec<Node<'a>>,
    },
    /// A literal `<plain>` region. The parser emits one text child.
    Plain(Vec<Node<'a>>),
    /// A maximal run of ordinary text.
    Text(Cow<'a, str>),
}

impl<'a> Node<'a> {
    fn clone_with_children(&self, children: Vec<Node<'a>>) -> Self {
        use NodeKind::*;
        let kind = match &self.kind {
            Quote(_) => Quote(children),
            Center(_) => Center(children),
            Bold(_) => Bold(children),
            Small(_) => Small(children),
            Italic(_) => Italic(children),
            Strike(_) => Strike(children),
            Plain(_) => Plain(children),
            Link { silent, url, .. } => Link {
                silent: *silent,
                url: url.clone(),
                children,
            },
            Fn { name, args, .. } => Fn {
                name,
                args: args.clone(),
                children,
            },
            leaf => leaf.clone(),
        };
        Self {
            span: self.span,
            kind,
        }
    }

    /// Whether the node participates in block separation during serialization.
    pub fn is_block(&self) -> bool {
        use NodeKind::*;
        matches!(
            self.kind,
            Quote(_) | Search { .. } | CodeBlock { .. } | MathBlock(_) | Center(_)
        )
    }

    /// Direct children in source order, empty for leaves.
    pub fn children(&self) -> &[Node<'a>] {
        use NodeKind::*;
        match &self.kind {
            Quote(nodes)
            | Center(nodes)
            | Bold(nodes)
            | Small(nodes)
            | Italic(nodes)
            | Strike(nodes)
            | Plain(nodes)
            | Link {
                children: nodes, ..
            }
            | Fn {
                children: nodes, ..
            } => nodes,
            _ => &[],
        }
    }

    /// Direct children for in-place traversal, empty for leaves.
    pub fn children_mut(&mut self) -> &mut [Node<'a>] {
        use NodeKind::*;
        match &mut self.kind {
            Quote(nodes)
            | Center(nodes)
            | Bold(nodes)
            | Small(nodes)
            | Italic(nodes)
            | Strike(nodes)
            | Plain(nodes)
            | Link {
                children: nodes, ..
            }
            | Fn {
                children: nodes, ..
            } => nodes,
            _ => &mut [],
        }
    }
}
