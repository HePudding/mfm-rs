use super::{Budget, Result, Source, skip_newline};
use crate::{Argument, Node, NodeKind};
use std::ops::Range;

pub(super) enum FrameKind<'a> {
    Root,
    Quote(usize),
    Center,
    Big,
    Bold,
    BoldTag,
    Small,
    Italic,
    Strike,
    StrikeTag,
    Function(&'a str, Vec<Argument<'a>>),
    Label(bool),
}

impl FrameKind<'_> {
    pub fn full(&self) -> bool {
        matches!(self, Self::Root | Self::Quote(_))
    }

    pub fn closing(&self) -> &'static str {
        match self {
            Self::Root | Self::Quote(_) => "",
            Self::Center => "</center>",
            Self::Big => "***",
            Self::Bold => "**",
            Self::BoldTag => "</b>",
            Self::Small => "</small>",
            Self::Italic => "</i>",
            Self::Strike => "~~",
            Self::StrikeTag => "</s>",
            Self::Function(..) | Self::Label(_) => "]",
        }
    }

    #[inline]
    pub fn stops(&self, text: &str, pos: usize) -> bool {
        if pos == text.len() {
            return true;
        }
        match self {
            Self::Root | Self::Quote(_) => false,
            Self::Center => text[skip_newline(text, pos)..].starts_with("</center>"),
            Self::Function(..) => text.as_bytes()[pos] == b']',
            Self::Label(_) => matches!(text.as_bytes()[pos], b']' | b'\n' | b'\r'),
            Self::Strike if super::newline(text.as_bytes()[pos]) => true,
            _ => text[pos..].starts_with(self.closing()),
        }
    }

    fn memo_index(&self, depth: usize) -> Option<usize> {
        match self {
            Self::Center => Some(depth * 2),
            Self::Label(_) => Some(depth * 2 + 1),
            _ => None,
        }
    }
}

/// Only link labels and centered blocks can rewind after reading children.
/// Cache failed item boundaries separately for each grammar state. A skipped
/// range is the interior of an already consumed token, never a valid boundary.
#[derive(Default)]
pub(super) struct Failures(Vec<(usize, Vec<u64>)>);

impl Failures {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn word(&self, kind: &FrameKind<'_>, depth: usize, pos: usize) -> Option<u64> {
        kind.memo_index(depth)
            .and_then(|index| self.0.iter().find(|(key, _)| *key == index))
            .and_then(|(_, bits)| bits.get(pos / 64))
            .copied()
    }

    pub fn contains(&self, kind: &FrameKind<'_>, depth: usize, pos: usize) -> bool {
        self.word(kind, depth, pos)
            .is_some_and(|word| word & (1 << (pos % 64)) != 0)
    }

    pub fn may_revisit(&self, frame: &Frame<'_>, depth: usize, pos: usize) -> bool {
        !self.is_empty() && self.word(&frame.kind, depth, pos).is_some()
    }

    pub fn remember(&mut self, frame: &Frame<'_>, depth: usize, pos: usize) {
        let Some(index) = frame.kind.memo_index(depth) else {
            return;
        };
        let slot = self
            .0
            .iter()
            .position(|(key, _)| *key == index)
            .unwrap_or_else(|| {
                self.0.push((index, Vec::new()));
                self.0.len() - 1
            });
        let bits = &mut self.0[slot].1;
        if bits.len() <= pos / 64 {
            bits.resize(pos / 64 + 1, 0);
        }
        let mut next = frame.body;
        for gap in &frame.gaps {
            for i in next..gap.start {
                bits[i / 64] |= 1 << (i % 64);
            }
            next = gap.end;
        }
        for i in next..=pos {
            bits[i / 64] |= 1 << (i % 64);
        }
    }
}

pub(super) struct Frame<'a> {
    pub kind: FrameKind<'a>,
    pub start: usize,
    pub body: usize,
    pub in_label: bool,
    pub quota: usize,
    pub children: Vec<Node<'a>>,
    pending: usize,
    pub gaps: Vec<Range<usize>>,
}

impl<'a> Frame<'a> {
    pub fn new(
        kind: FrameKind<'a>,
        start: usize,
        body: usize,
        in_label: bool,
        budget: &Budget,
    ) -> Self {
        Self {
            kind,
            start,
            body,
            in_label,
            quota: budget.nodes_left,
            children: Vec::new(),
            pending: body,
            gaps: Vec::new(),
        }
    }

    pub fn consumed(&mut self, start: usize, end: usize) {
        if end > start + 1 && matches!(self.kind, FrameKind::Label(_) | FrameKind::Center) {
            self.gaps.push(start + 1..end);
        }
    }

    pub fn flush(&mut self, src: &Source<'a>, end: usize, budget: &mut Budget) -> Result<()> {
        if self.pending < end {
            budget.node()?;
            self.reserve_single(src, end);
            self.children.push(Node {
                span: src.span(self.pending, end),
                kind: NodeKind::Text(src.slice(self.pending, end)),
            });
            self.pending = end;
        }
        Ok(())
    }

    // Vec::push normally reserves four elements. Most short bodies have
    // exactly one child, and the delimiter tells us that before the push.
    fn reserve_single(&mut self, src: &Source<'a>, end: usize) {
        if self.children.is_empty() && self.kind.stops(&src.text, end) {
            self.children.reserve_exact(1);
        }
    }

    pub fn push(
        &mut self,
        src: &Source<'a>,
        start: usize,
        end: usize,
        kind: NodeKind<'a>,
        budget: &mut Budget,
    ) -> Result<()> {
        self.flush(src, start, budget)?;
        budget.node()?;
        self.reserve_single(src, end);
        self.children.push(Node {
            span: src.span(start, end),
            kind,
        });
        self.pending = end;
        self.consumed(start, end);
        Ok(())
    }
}
