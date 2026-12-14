# Release procedure

Releases are manual. CI builds and checks packages without a publishing token.
A push, merge or tag does not publish a crate.

## Prepare a candidate

1. Decide the crate version and the supported mfm-js version independently.
   Review public API, normalization, default limits, MSRV and upstream changes.
2. Update `Cargo.toml`, both lockfiles as needed, the English and Chinese
   guides and `CHANGELOG.md`. Move the selected changes to a dated version
   heading when preparing the release.
3. Review [distributed licenses](licenses.md), run the
   [contributor checks](../CONTRIBUTING.md), confirm the
   [differential suite](compatibility.md) and compare
   [benchmarks](benchmarking.md). Verify all OS jobs on the candidate commit.
4. Run the commands below in a clean checkout. Inspect the file list and the
   generated package. Include source, examples, Rust tests and their fixtures,
   benchmarks, notices and user guides. Exclude development checkouts,
   JavaScript tools, generated reports and fuzz output.

```sh
git status --short
cargo package --locked --list
cargo package --locked
cargo publish --dry-run --locked --registry crates-io
```

The [Cargo publish reference](https://doc.rust-lang.org/cargo/commands/cargo-publish.html)
documents the dry run. A dry run does not reserve a registry name. Before the
first release, recheck `mfm-rs` and the equivalent `mfm_rs` spelling on crates.io.
For later releases, verify the package owners and the intended version.

## Approval and publication

Get explicit owner approval for the public repository and the specific
crates.io release before making either public. Verify the destination is
[HePudding/mfm-rs](https://github.com/HePudding/mfm-rs) and confirm the
candidate commit. For the first release, make the repository public only
after approval, then check that its documentation and source links work
for an anonymous reader.

Authenticate locally with the intended crates.io account. Keep credentials
out of source control and logs. Run the following command once for the
approved commit.

```sh
cargo publish --locked --registry crates-io
```

If the index update times out, check the registry before retrying. Confirm
the crate version and owner, the docs.rs build, and a clean consumer build.
Create an annotated `vX.Y.Z` tag at that commit and attach release notes
summarizing API changes and the exact compatibility target. Switch the
installation instructions to the released version in both guides.
Published versions are immutable. Use a new version for corrections.
