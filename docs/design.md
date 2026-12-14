# Grammar and implementation notes

## Reference and ecosystem

This crate targets [mfm-js 0.28.0](https://github.com/misskey-dev/mfm.js/tree/v0.28.0).
The [Misskey guide](https://misskey-hub.net/en/docs/for-users/features/mfm/)
introduces user-visible syntax. The upstream
[syntax guide](https://github.com/misskey-dev/mfm.js/blob/v0.28.0/docs/syntax.md),
[parser](https://github.com/misskey-dev/mfm.js/blob/v0.28.0/src/internal/parser.ts),
[node definitions](https://github.com/misskey-dev/mfm.js/blob/v0.28.0/src/node.ts)
and [serializer](https://github.com/misskey-dev/mfm.js/blob/v0.28.0/src/internal/util.ts)
cover additional forms, including math, literal sections and shorthand tags.
When prose and execution differ, the published npm package determines the expected tree.

A survey on 2026-12-14 found the following Rust projects.

| Project | Observed state |
| --- | --- |
| [misskey-dev/mfm.rs](https://github.com/misskey-dev/mfm.rs) | Marked work in progress. Its [manifest](https://github.com/misskey-dev/mfm.rs/blob/master/Cargo.toml) uses `nom` and `nom-regex`. |
| [aya-0p/mfm-rs](https://github.com/aya-0p/mfm-rs) | A separate repository using the same package name locally. Its [manifest](https://github.com/aya-0p/mfm-rs/blob/main/Cargo.toml) depends on `regex`. |
| [mfm](https://crates.io/crates/mfm) | Cargo search returned a parked name at 0.0.0. Several similarly named crates concern other formats or applications. |

The Rust implementation here was written independently. Neither existing Rust
repository provided source code or fixtures. Cargo registry lookups for
`mfm-rs` and `mfm_rs` returned no registered package on the survey date.
Registry availability can change before publication.

The newer [0.29.0 release](https://github.com/misskey-dev/mfm.js/blob/v0.29.0/CHANGELOG.md)
retains the same public node types. The [differential report](compatibility.md)
documents observed changes to emoji and nested fallback behavior.

## Syntax map

| Input | Rust node | Parsing of contents |
| --- | --- | --- |
| `> line` | `Quote` | Full grammar after removing one marker and up to one space per line |
| `query Search`, `query [検索]` | `Search` | Verbatim query and complete original button line |
| Triple backticks | `CodeBlock` | Optional language and literal code |
| `\[x\]` at line boundaries | `MathBlock` | Literal display formula |
| `<center>x</center>` at line boundaries | `Center` | Inline grammar |
| `👩🏽‍💻`, `:wave:` | `UnicodeEmoji`, `EmojiCode` | One sequence or one custom name |
| `**x**`, `<b>x</b>`, `__x__` | `Bold` | Inline grammar, except restricted underscore form |
| `<small>x</small>` | `Small` | Inline grammar |
| `<i>x</i>`, `*x*`, `_x_` | `Italic` | Inline grammar for tags, restricted shorthand |
| `~~x~~`, `<s>x</s>` | `Strike` | Inline grammar, with a line stop for tildes |
| Single backticks, `\(x\)` | `InlineCode`, `MathInline` | Literal single-line input |
| `@user@host`, `#日本語（例）` | `Mention`, `Hashtag` | Account fields or a tag with balanced delimiters |
| `https://example.org`, `<https://例.jp>` | `Url` | URL and bracket flag |
| `?[label](https://example.org)` | `Link` | Inline label excluding accounts, hashtags, links and URLs |
| `$[spin.speed=2s,alternate x]`, `***x***` | `Fn` | Function name, ordered arguments and inline children. Triple stars mean `tada`. |
| `<plain>**x**</plain>` | `Plain` | One literal `Text` child |
| Ordinary or unmatched characters | `Text` | Adjacent literal runs coalesce |

The parser accepts arbitrary function names within the upstream identifier
grammar. Ruby, colors, animations and functions introduced by individual
servers share the same representation. The body of `$[ruby **東京** とうきょう]`
has a bold child and a text child beginning with the separating space. Consumers
can interpret that structure without flattening it during parsing.

## Ownership and offsets

`Node<'a>` owns its child and argument vectors. Textual values borrow the
original `&'a str` unless a logical value spans removed quote prefixes or
normalized line endings. In those cases a `Cow<'a, str>` holds an owned value.
Dropping the source before the tree is a compile-time error.

A span is a half-open byte interval. Root spans partition the input.
Delimiters and consumed block line endings belong to the outer node.
An inner span covers the range from its first original byte through its last,
so it can include intervening quote prefixes. A multi-line quote uses a
temporary normalized buffer and a table of absolute line offsets, even in
nested quotes. Child nodes never borrow a temporary buffer. Single-line
quotes keep a borrowed slice. Original spans describe the parse before edits.

## Control flow and limits

The parser uses a stack of frames and a separate stack of quote sources.
A matched container transfers its children into its parent. A malformed
function or formatting tag keeps its consumed prefix as text. Labels and
centers can rewind. Failed item boundaries are cached by logical input,
grammar rule and nesting depth. The cache excludes token interiors. This
matters when a repeated quote is close to exhausting the upstream budget.

The parser scans ordinary runs as bytes, recognizes emoji with a
[generated finite automaton](emoji.md), and caches previously searched
ranges for literal terminators. Balanced punctuation uses a fixed-size
stack. Small argument lists use a linear lookup. Larger lists use an
ordered map to avoid scanning all preceding keys for every argument.
Duplicate keys retain the last value. Canonical integer keys come first
in ascending order, matching JavaScript property enumeration.

Two policies operate independently.

* Grammar limits preserve the behavior of the
  [upstream parser](https://github.com/misskey-dev/mfm.js/blob/v0.28.0/src/internal/index.ts).
  Each nested attempt consumes a unit out of `20 × UTF-16 length + 1,000`.
  An attempted depth at or above `nest_limit` or an exhausted grammar
  budget falls back to text. The parser caps `nest_limit` at 64.
* Resource limits return a `ParseError` without a partial tree. The byte
  limit is checked first. The node counter includes wrappers, text and
  live speculative nodes. Discarded subtrees return their node allowance.
  Work accounts for the input, extra scans, nested attempts and quote
  reconstruction. Rewinding consumes work. The units are deterministic
  for a fixed implementation and input, with no wall-clock dependency.

The limits apply per parse. Size the byte and node limits for the memory
available across all concurrent requests. Work units are an algorithmic
budget. The allocator, heap usage of application visitors and time spent
in a caller's writer are outside that budget.

The library produces data and unescaped strings. Rendering, URL validation,
escaping for a destination format and interpretation of functions belong to
the consuming application.
