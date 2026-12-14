# mfm-rs

**Experimental · 0.1.0**

The public API may change in future minor releases. Pin the version if you
need reproducible parsing behavior and review the [changelog](CHANGELOG.md)
before upgrading.

[中文文档](README.zh-CN.md) · [Syntax and design](docs/design.md) · [Compatibility](docs/compatibility.md) · [Benchmarks](docs/benchmarking.md)

A pure Rust parser for **Misskey Flavored Markdown** (MFM). Parse a post,
inspect its nested structure and original byte ranges, edit its text, or
serialize the tree back to canonical MFM. The library uses the Rust standard
library, has zero runtime dependencies and forbids unsafe code.

The grammar targets [mfm-js 0.28.0](https://github.com/misskey-dev/mfm.js/tree/v0.28.0).
It covers all 20 node kinds, the full and simple parsers, and the upstream
serializer. [Differences in 0.29.0](docs/compatibility.md#upstream-changes)
include emoji sequences and the behavior of complex malformed input.

## Getting started

Rust 1.86 or later is required. Add the experimental release to `Cargo.toml`.

```toml
[dependencies]
mfm-rs = "=0.1.0"
```

For a Git dependency, use `mfm-rs = { git = "https://github.com/HePudding/mfm-rs.git", tag = "v0.1.0" }`.
Import the crate in Rust as `mfm_rs`.

```rust
use mfm_rs::{NodeKind, ParseError, parse, to_plain_text, to_string, walk};

fn main() -> Result<(), ParseError> {
    let input = "**Hello** @ai! $[ruby 東京 とうきょう] :wave:";
    let nodes = parse(input)?;

    for node in walk(&nodes) {
        if let NodeKind::Mention { username, .. } = node.kind {
            assert_eq!(username, "ai");
            assert_eq!(node.span.slice(input), Some("@ai"));
        }
    }
    assert_eq!(to_plain_text(&nodes), "Hello @ai! 東京 とうきょう :wave:");
    assert_eq!(to_string(&nodes), input);
    Ok(())
}
```

From a checkout, run `cargo run --example inspect` or
`cargo run --example visitor`. Generate the API reference with
`cargo doc --no-deps --open`.

## Choosing an entry point

| Task | API |
| --- | --- |
| Parse posts, including block syntax | `parse(input)` |
| Recognize Unicode emoji, custom emoji and literal regions only | `parse_simple(input)` |
| Configure limits per application | `Parser::default()` and its builder methods |
| Find mentions, tags or any nested nodes | `walk(&nodes)` returns a pre-order iterator |
| Track context or skip subtrees | Implement `Visitor` with `enter` and `exit` |
| Edit in pre-order | `visit_mut(&mut nodes, action)` |
| Emit canonical MFM | `to_string(&nodes)`, `write_mfm(&mut buffer, &nodes)` or `Display` on a single node |
| Extract readable text | `to_plain_text(&nodes)` or `write_plain_text(&mut buffer, &nodes)` |

Each `Node<'a>` has a `Span` and a `NodeKind<'a>`. Match the enum to read
typed properties, or use `children()` when the variant is irrelevant.
Strings borrow the input wherever possible. Multiline quotes can require
owned text when markup has been removed between lines. Keep the input
alive for as long as the tree is in use.

Spans are half-open UTF-8 **byte** ranges in the original input. They include
delimiters and line breaks consumed by the syntax. `span.slice(input)`
returns the original spelling, even after editing the node. A child span
inside a quote can include intervening quote markers. Its parsed value has
those markers stripped. See the [offset rules](docs/design.md#ownership-and-offsets).

### Syntax and output

MFM supports quotes, search buttons, code fences, math, centered blocks,
bold, small, italic, strikethrough, code spans, local and remote mentions,
hashtags, URLs, silent links, emoji, plain regions and nested functions.
The [syntax map](docs/design.md#syntax-map) lists their Rust representations.

`$[ruby 東京 とうきょう]` is a `NodeKind::Fn` named `ruby`. The body keeps the
base text and the reading. A function like `$[spin.speed=2s,alternate x]`
has one argument with `Some("2s")` and one flag with `None`. Unknown names
use the same structure. Interpreting functions and rendering the result are
left to the consumer.

Canonical output follows mfm-js. For example, `***x***` becomes `$[tada x]`
and `_x_` becomes `<i>x</i>`. Syntax normalization can change how a string
parses again. Retain the original input for lossless editing.

Plain text keeps visible labels, search queries, ruby readings, account
names, hashtags, custom emoji codes, bare URL targets, code and math.
Blocks are separated by an LF. Both output formats can contain arbitrary
user text. Apply escaping for the destination format and validate URLs
before opening or fetching them.

## Handling untrusted input

Malformed markup is handled by the grammar, usually as text. Hard resource
limits return a `ParseError` and discard the partial tree. The same parser
configuration can be reused with independent budgets for each call.

```rust
use mfm_rs::{ParseError, Parser};

let parser = Parser::default()
    .max_bytes(16_384)
    .max_nodes(2_000)
    .max_work(524_288)
    .nest_limit(12);

assert!(parser.parse("**hello**").is_ok());
assert_eq!(parser.parse_simple(&"x".repeat(16_385)), Err(ParseError::InputTooLong));
```

| Setting | Default | Effect |
| --- | ---: | --- |
| `max_bytes` | 1,048,576 | Reject longer UTF-8 inputs with `InputTooLong` before scanning |
| `max_nodes` | 100,000 | Bound live nodes, including tentative children, with `TooManyNodes` |
| `max_work` | 67,108,864 | Bound scan and parsing work with `WorkLimit` |
| `nest_limit` | 20 | Fall back to literal content at the mfm-js nesting threshold. Capped at 64. |

The grammar also follows the 0.28.0 nested-attempt budget. Lowering
`nest_limit` can therefore change the tree without producing an error.
See [control flow and limits](docs/design.md#control-flow-and-limits) for
accounting details. Set per-request limits with overall concurrency in mind.

## Performance

On a Ryzen 7 7800X3D running Windows, parsing a synthetic 174-byte multilingual
post took 1.0 µs at P50, 1.1 µs at P95 and 2.0 µs at P99 over 10,000 samples.
The same operation requested 1,520 heap bytes in four allocations and two
resizes. A separate throughput loop measured 160.27 MiB/s.
The [measurement report](docs/benchmarks/README.md) includes the input,
machine settings, before/after comparisons and CSV data for all 15 workloads.

## Development

```sh
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo bench --locked --bench mfm
rustup target add wasm32-unknown-unknown
cargo build --locked --release --lib --target wasm32-unknown-unknown
```

The checked-in corpus runs without JavaScript. Node.js is only used for
[live differential tests](docs/compatibility.md) and
[emoji table generation and verification](docs/emoji.md). See
[CONTRIBUTING.md](CONTRIBUTING.md) for property tests, fuzzing and CI,
and the [release guide](docs/releasing.md) for packaging.

## License

[MIT](LICENSE) © HePudding. Upstream notices and a review of development
dependencies are in the [license inventory](docs/licenses.md).
