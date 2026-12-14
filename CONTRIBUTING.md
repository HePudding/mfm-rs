# Contributing to mfm-rs

## Build and test

Use stable Rust, Cargo, rustfmt and Clippy. The minimum supported version
for the library is Rust 1.86. Development dependencies include a small
native C component for Criterion. Install a C toolchain appropriate for
the Rust target if the host does not provide one.

```sh
cargo fmt --all --check
cargo fmt --manifest-path fuzz/Cargo.toml --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
cargo test --locked --doc
cargo doc --locked --no-deps
cargo run --locked --example inspect
cargo run --locked --example visitor
```

CI tests the Rust targets on Linux, Windows and macOS. Additional jobs check
the MSRV, the package, rustdoc warnings, compatibility and fuzzing. Verify the
WebAssembly library target locally with the following commands.

```sh
rustup target add wasm32-unknown-unknown
cargo build --locked --release --lib --target wasm32-unknown-unknown
```

## Grammar changes

Use a minimal input, the expected AST, the mfm-js version and any
`nestLimit` setting in a bug report. Preserve meaningful whitespace, line
endings and Unicode selectors. Add a Rust regression test that checks
the relevant node values and source ranges. For observable behavior,
include a targeted case in [the live oracle](tools/compat/oracle.mjs).

```sh
npm ci --prefix tools/compat --ignore-scripts
cargo test --release --locked --test compat -- --ignored --nocapture
npm run --prefix tools/compat drift
npm ci --prefix tools/emoji --ignore-scripts
npm test --prefix tools/emoji
```

Use Node.js 22 or later for the development scripts. The
[compatibility guide](docs/compatibility.md) explains the pinned fixtures,
the random seed and larger runs. The [emoji guide](docs/emoji.md) explains
how to regenerate tables. Commit generated files alongside generator or
reference changes. Keep the Rust parser independent of JavaScript,
renderers and application-specific data.

## Property tests and fuzzing

`cargo test --locked --test properties` exercises arbitrary Unicode, malformed
nested syntax, source ranges and resource limits. Set `PROPTEST_CASES=8192`
for a longer run. Reduce any failure to a deterministic input before
submitting a fix.

The separate fuzz package uses cargo-fuzz on Linux with nightly Rust.
Run from the repository root. The raw target feeds UTF-8 and lossy decoded
inputs into both parsers with default and variable limits. The structured
target maps bytes to tokens to reach deeper grammar states. Both validate
spans, traversal, plain text and serialization.

```sh
rustup toolchain install nightly --profile minimal
cargo install cargo-fuzz --version 0.13.2 --locked
mkdir -p fuzz/corpus/parse
cp fuzz/seeds/* fuzz/corpus/parse/
cargo +nightly fuzz run parse -- -runs=100000 -timeout=10 -max_len=8192
cargo +nightly fuzz run structured -- -runs=100000 -timeout=10 -max_len=8192
```

Keep generated corpora and crash artifacts local. Add a portable, minimized
regression case to `tests/`. For performance-sensitive changes, record the
revision, machine, input mix and before/after measurements from the
[benchmark suite](docs/benchmarking.md).

## Pull requests

Keep each change focused. Document public APIs and any changed limits or
normalization behavior, and update both language guides. Explain new
dependencies and record their licenses in the [inventory](docs/licenses.md).
Submit contributions under the project's [MIT license](LICENSE).

Report a reproducible crash or resource-exhaustion issue privately to the
maintainer before sharing the input publicly. Include the crate version,
target triple, active limits and a minimized reproducer.
