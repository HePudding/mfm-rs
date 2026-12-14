//! An experimental borrowing parser for Misskey Flavored Markdown (MFM).
//!
//! **Experimental.** The public API may change in future minor releases.
//!
//! [`parse`] recognizes the full grammar. [`parse_simple`] recognizes emoji,
//! literal `<plain>` sections and text. Both keep byte offsets into the original
//! UTF-8 input. Malformed markup is text. Resource exhaustion is a [`ParseError`].
//!
//! ```
//! use mfm_rs::{parse, to_plain_text, to_string, walk, NodeKind};
//!
//! let input = "**你好** $[ruby 東京 とうきょう] :wave:";
//! let tree = parse(input)?;
//! let emoji = walk(&tree).find(|node| matches!(node.kind, NodeKind::EmojiCode(_))).unwrap();
//! assert_eq!(emoji.span.slice(input), Some(":wave:"));
//! assert_eq!(to_plain_text(&tree), "你好 東京 とうきょう :wave:");
//! assert_eq!(to_string(&tree), input);
//! # Ok::<(), mfm_rs::ParseError>(())
//! ```
//!
//! [`Parser`] configures the limits. Use [`walk`] to search a tree, [`Visitor`]
//! for structured traversal, and [`visit_mut`] to edit it. [`to_string`] emits
//! canonical MFM. It can normalize delimiters and block spacing. Retain the
//! input for exact source recovery. This crate never evaluates MFM functions,
//! fetches URLs or renders HTML.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod ast;
mod emoji;
mod parser;
mod serialize;
mod visit;

pub use ast::{Argument, Node, NodeKind, Span};
pub use parser::{ParseError, Parser, parse, parse_simple};
pub use serialize::{to_plain_text, to_string, write_mfm, write_plain_text};
pub use visit::{Visitor, visit_mut, walk};
