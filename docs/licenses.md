# Source and dependency inventory

Reviewed against the checked-in Cargo and npm lockfiles on 2026-12-14.
The Rust library is [MIT licensed](../LICENSE). The normal dependency tree
consists only of `mfm-rs`. There are no build scripts or runtime data downloads.

## Distributed material

| Material | Origin and terms | Use |
| --- | --- | --- |
| Grammar behavior, serialization rules and public test fixtures | [mfm-js v0.28.0](https://github.com/misskey-dev/mfm.js/tree/v0.28.0), [MIT notice](../licenses/mfm-js-MIT.txt) | Independent Rust implementation and port of upstream public tests |
| Additional parser examples in the differential harness | [mfm-js v0.29.0](https://github.com/misskey-dev/mfm.js/tree/v0.29.0), same MIT notice | Tests only |
| Generated emoji lookup tables | `@misskey-dev/emoji-data` 17.0.3, [Misskey MIT notice](../licenses/emoji-misskey.txt) and [Twemoji parser MIT notice](../licenses/emoji-twemoji-parser.txt) | Tables derived from the finite emoji pattern |

The upstream [license inventory](https://github.com/misskey-dev/emojis/blob/main/LICENSE)
assigns the regex to the MIT-licensed Twemoji parser. The full npm package
declares MIT, CC-BY-4.0 and Unicode-3.0 for 17.0.3 and MIT and Unicode-3.0
for 17.1.0. Its catalog is read by tests. The Rust distribution includes the
generated pattern tables and all three MIT notices. It contains no image
assets, emoji keyword lists, CLDR annotations or JavaScript dependencies.

## Development tools

The [root lockfile](../Cargo.lock) resolves 65 external packages, including
target-specific packages. Criterion, proptest, serde_json and stats_alloc
are dev-dependencies. The reviewed license expressions offer MIT or Apache-2.0
for most packages. Additional alternatives include BSD-2-Clause, Unlicense,
LLVM-exception and LGPL-2.1-or-later. `ciborium`, `ciborium-io` and
`ciborium-ll` use Apache-2.0. `unicode-ident` also requires Unicode-3.0.

The separate [fuzz lockfile](../fuzz/Cargo.lock) uses `libfuzzer-sys`
under (MIT OR Apache-2.0) AND NCSA, with dependencies offering MIT or
Apache-2.0. The fuzz package is unpublished. The
[compatibility tools](../tools/compat/package-lock.json) and
[emoji generator](../tools/emoji/package-lock.json) pin development-only
npm packages and their integrity checks.

Repeat the review whenever versions, generators or distributed files change.

```sh
cargo tree --locked --edges normal,build
cargo metadata --locked --format-version 1
cargo metadata --locked --manifest-path fuzz/Cargo.toml --format-version 1
cargo package --locked --list
```
