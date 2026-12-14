# Changelog

This project follows [Semantic Versioning](https://semver.org/).
Upstream compatibility targets are recorded separately from crate versions.

## 0.1.0 · Experimental · 2026-12-14

First experimental release. The public API may change in future minor releases.

### Added

- Full and simple parsing for mfm-js 0.28.0, with all 20 AST variants,
  UTF-8 byte spans and borrowed text.
- Canonical MFM serialization, plain-text extraction, streaming writers,
  depth-first iteration, a structured visitor and in-place traversal.
- Configurable byte, node, work and grammar nesting limits.
- Offline upstream fixtures, live AST and serialization comparisons,
  Unicode emoji table verification, property tests and two fuzz targets.
- Windows, macOS and Linux CI, a WebAssembly build check, Criterion
  workloads, latency percentiles and allocation reporting.
- English and Chinese guides, API documentation and runnable examples.
