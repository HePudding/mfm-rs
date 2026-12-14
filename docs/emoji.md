# Unicode emoji

The parser follows the [mfm-js 0.28.0 Unicode emoji rule](https://github.com/misskey-dev/mfm.js/blob/v0.28.0/src/internal/parser.ts#L479-L485).
Its input is UTF-8 and the matcher returns a byte length. It recognizes 5,452
prefixes, including keycaps, tagged flags, skin tones and zero-width joiner
(ZWJ) sequences. A lone U+FE0F remains text. A trailing U+FE0E suppresses
emoji presentation for 245 specific bases.

## Version differences

The following inputs were checked against both npm releases. VS15 is U+FE0E,
VS16 is U+FE0F, and ZWJ is U+200D. The eye is U+1F441, the speech bubble is
U+1F5E8 and the infinity sign is U+267E.

| Input | 0.28.0 and mfm-rs | 0.29.0 |
| --- | --- | --- |
| Eye + ZWJ + bubble | One emoji | One emoji |
| Eye + ZWJ + bubble + VS16 | One emoji, then VS16 text | One emoji |
| Eye + VS16 + ZWJ + bubble, with or without a final VS16 | Eye emoji, ZWJ text, bubble emoji | One emoji |
| Infinity + VS16 | Infinity emoji, VS16 text | One emoji |
| Infinity + VS15 | Infinity emoji, VS15 text | One text node |

[Upstream 0.29.0](https://github.com/misskey-dev/mfm.js/compare/v0.28.0...v0.29.0)
uses emoji-data 17.1.0. Upgrading that dependency changes the AST for these
inputs. Keep the grammar and its tests pinned to the same release.

## Implementation

The Rust recognizer reads immutable tables in
[table.rs](../src/emoji/table.rs). The tables contain 6,947 bytes of values
before alignment. Matching allocates no heap memory and takes at most ten
Unicode scalar steps. A first-byte lookup and a mask on the second byte
exclude common misses such as ordinary digits before decoding.

The generator expands the finite pattern in
[@misskey-dev/emoji-data 17.0.3](https://www.npmjs.com/package/@misskey-dev/emoji-data/v/17.0.3)
and asks the original JavaScript expression which prefixes it accepts. It
merges identical suffixes of the resulting trie and groups characters with
equivalent transitions. Shared Unicode pages and overlapping sparse rows
keep the encoded automaton small. A transition records its symbol and
destination, so a lookup can reject entries belonging to other rows.

## Reproduction

Run from the repository root with Node.js 22 or newer, npm and stable Rust.
The normal Cargo build uses the checked-in table without running Node.js.

```sh
npm ci --prefix tools/emoji --ignore-scripts
npm test --prefix tools/emoji
```

The test checks for stale generated output, compiles the Rust matcher with
`rustc` and compares prefix lengths against the pinned expression. It covers
every Unicode scalar alone and with each variation selector, all 1,915
catalog entries, pattern alternatives, interrupted sequences and variants.
To regenerate the table after a deliberate grammar change, run
`npm run generate --prefix tools/emoji` and repeat the test.

## Attribution

The [upstream license inventory](https://github.com/misskey-dev/emojis/blob/main/LICENSE)
identifies the emoji pattern as MIT-licensed Twemoji parser code. The
generated table is derived from that pattern. The crate includes the
[Twemoji parser](../licenses/emoji-twemoji-parser.txt) and
[Misskey Project](../licenses/emoji-misskey.txt) MIT notices.
The complete npm package declares MIT, CC-BY-4.0 and Unicode-3.0. Catalog
data is read locally by the differential test. The Rust tables contain
no artwork, annotations, keywords or search indexes.
