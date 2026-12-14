# Compatibility with mfm-js

The reference is [mfm-js 0.28.0](https://github.com/misskey-dev/mfm.js/tree/v0.28.0)
at `e1d12a5f1d2bdc7887677c74f203d12a0d35fa13`. Both public grammars
and the canonical serializer are compared against the published npm package.
Only the development tools require Node.js.

## Run the tests

From the repository root, run the offline Rust corpus with
`cargo test --locked --test compat`. To include a live comparison, install
the locked reference packages with Node.js 22 or newer and run the ignored test.

```sh
npm ci --prefix tools/compat --ignore-scripts
cargo test --release --locked --test compat -- --ignored --nocapture
```

The live test streams cases, comparing the full recursive AST, all properties,
child order and `toString` output. Rust byte spans have no JavaScript equivalent.
The harness checks their UTF-8 boundaries, parent containment and sibling order
separately. The JSON adapter lives exclusively in the test suite.

The `live_differential` stream contains 9,028 comparisons by default.

| Source | Cases |
| --- | ---: |
| Official parser and API fixtures | 213 |
| 89 targeted examples in simple mode and full mode with six nesting settings | 623 |
| 4,096 generated inputs in simple and full mode | 8,192 |

The generator alternates nested constructs with broken tokens, mixing languages,
line endings, emoji sequences and punctuation. It uses a deterministic xorshift32
stream. Set `MFM_DIFF_SEED` (nonzero unsigned 32-bit integer, default `5064269`)
and `MFM_DIFF_CASES` (number of generated inputs) to replay or extend a run.
The failure report includes the seed, index, input and nesting setting.

The second test, `live_token_boundaries`, uses a
[fixed set of 105 tokens](../tools/compat/boundaries.mjs). It compares
1,157,625 three-token combinations, 617,400 pairs in 14 surrounding
contexts with four nesting settings, and 4,032 malformed examples near
the upstream grammar budget. This gives 1,779,057 comparisons independent
of the random seed. Both tests run in CI. To select just the smaller
stream, append `live_differential` to the command above.

On 2026-12-14 the parser from `bae4b66` matched all 2,779,893 ASTs and
canonical strings with `MFM_DIFF_CASES=500000` and the default seed.
The [emoji prefix suite](emoji.md) separately matched 3,376,917 cases.

## Resource tests

The same parser passed 8,192 cases for each of the
[three properties](../tests/properties.rs) with `PROPTEST_CASES=8192`.
Two Linux x86-64 libFuzzer runs with AddressSanitizer completed without
crashes or timeouts. Each ran 500,000 iterations with `-max_len=8192`,
`-timeout=10` and `-rss_limit_mb=1500` using cargo-fuzz 0.13.2 and Rust
nightly `a27f10be2`. The raw parser seed was `619900766` and the structured
seed was `646149541`. Both runs started with local evolving corpora.
The [fuzzing instructions](../CONTRIBUTING.md#property-tests-and-fuzzing)
describe how to start fresh runs from the checked-in seeds.

## Rebuild the official corpus

[tests/compat/official.jsonl](../tests/compat/official.jsonl) derives from
[test/parser.ts](https://github.com/misskey-dev/mfm.js/blob/v0.28.0/test/parser.ts)
and [test/api.ts](https://github.com/misskey-dev/mfm.js/blob/v0.28.0/test/api.ts).
The importer executes the tests from the pinned Git object with npm's 0.28.0
exports and checks each original expectation before writing a fixture. It
also checks the input and expected tree in the
[nested link-label test](https://github.com/misskey-dev/mfm.js/blob/v0.28.0/test/parser.ts#L1242-L1253),
whose body omits the final assertion. This gives 213 cases across 207 upstream
tests, including the `inspect` and `extract` examples. The three grammar-budget
cases from [test/core.ts](https://github.com/misskey-dev/mfm.js/blob/v0.28.0/test/core.ts)
also run as a [Rust unit test](../src/parser/limits.rs). The remaining tests
in that file exercise private TypeScript combinators.

```sh
git clone --depth 1 --branch v0.28.0 https://github.com/misskey-dev/mfm.js.git target/mfm.js
node tools/compat/import.mjs target/mfm.js --check
```

Omit `--check` to regenerate the file. The script reads the pinned commit
using `git show`, so a local clone containing that commit works as well.

The upstream tests are copyright © 2020–2022 Marihachi and other contributors
and distributed under the [MIT license](../licenses/mfm-js-MIT.txt).

## Upstream changes

The [0.29.0 release](https://github.com/misskey-dev/mfm.js/blob/v0.29.0/CHANGELOG.md)
optimizes parsing and updates emoji data from 17.0.3 to 17.1.0.
It adds no public AST variants. Run `npm run --prefix tools/compat drift`
to compare both pinned npm versions on the same input stream.

With `MFM_DIFF_CASES=100000` and the default seed, 37 of 200,836 ASTs
changed. Five [emoji sequences](emoji.md) each differed in seven configurations.
These 35 comparisons produced identical strings. The table uses hex Unicode
code points to make variation selectors visible.

| Sequence | 0.28.0 node types | 0.29.0 node types |
| --- | --- | --- |
| `1F441 FE0F 200D 1F5E8 FE0F` | emoji, text, emoji | emoji |
| `1F441 FE0F 200D 1F5E8` | emoji, text, emoji | emoji |
| `1F441 200D 1F5E8 FE0F` | emoji, text | emoji |
| `267E FE0E` | emoji, text | text |
| `267E FE0F` | emoji, text | emoji |

The other two changes come from malformed nested labels and center blocks.
The [0.28.0 parser](https://github.com/misskey-dev/mfm.js/blob/v0.28.0/src/internal/index.ts)
budgets nested attempts by UTF-16 input length. In 0.29.0,
[batching plain text](https://github.com/misskey-dev/mfm.js/commit/fda6e9a13ed6eda1da544f56b0ec8eb6acf531f2)
spends fewer attempts. The same inputs kept a final custom emoji as text in
0.28.0 and parsed it as an emoji in 0.29.0. One also changed the number of
recognized bold spans and the canonical serialization.

In the separate boundary stream, 433 of 1,779,057 ASTs and 405 canonical
strings changed between the two upstream versions. All these changes were
in the 4,032 cases designed to exhaust the nesting budget. The three-token
and wrapped-pair groups were unchanged. Run
`node tools/compat/oracle.mjs --drift --boundaries` to compare these cases.

Canonical serialization normalizes some spellings. For example, `***abc***`
becomes `$[tada abc]` and `_abc_` becomes `<i>abc</i>`.
Keep the original source for lossless editing.
