# Benchmarking mfm-rs

The [Windows measurements](benchmarks/README.md) compare the first complete
parser with the optimized implementation and include CSV data for each workload.

Run from a repository checkout. Record the revision, `rustc -Vv`, target triple,
OS, CPU, power settings and any `RUSTFLAGS`. Use the same machine and release
profile for both revisions. Avoid simultaneous builds and other CPU-heavy work.

## Commands

```sh
cargo test --locked --benches
cargo bench --locked --bench mfm
cargo bench --locked --bench metrics > target/latency.csv
cargo bench --locked --bench allocations > target/allocations.csv
```

The first command exercises the workloads once per harness. In CI, setting
`CRITERION_HOME=target/criterion` skips Criterion's extra Cargo metadata query.
The last two commands emit CSV with matching `id` and `input_bytes` columns.
Each accepts a single substring filter.
For example, `cargo bench --locked --bench metrics -- /parse` measures full
parsing across all inputs. Use `-- post/` to select all operations on one post.

The `mfm` benchmark uses
[Criterion](https://criterion-rs.github.io/book/user_guide/command_line_options.html)
with regular expression filters. Save a baseline before a change, then run the
comparison with the same Criterion data directory, corpus and flags. If
testing two checkouts, use separate Cargo target directories and set
`CRITERION_HOME` to one shared absolute path for both runs.

```sh
cargo bench --locked --bench mfm -- '^post/parse$' --save-baseline before
cargo bench --locked --bench mfm -- '^post/parse$' --baseline before
```

For CPU profiling, select a single benchmark and use a fixed sampling window,
for example `cargo bench --locked --bench mfm -- '^urls/parse$' --profile-time 15`.
Attach a sampling profiler to the benchmark executable during that window.

## Workloads

All three binaries share the [deterministic corpus](../benches/support/mod.rs).
Inputs are synthetic. No file access or random generation occurs inside an
operation.

| Input | Contents |
| --- | --- |
| `post` | A short multilingual post with a remote mention, ruby, bold, emoji, a link and a hashtag |
| `ascii`, `multilingual` | Plain English and mixed Chinese, Japanese, Korean and English |
| `emoji` | Skin tones, ZWJ sequences, flags, keycaps, variation selectors and custom emoji |
| `nested`, `functions` | Sixteen nested functions, formatting, flags, named arguments and ruby |
| `quotes` | Nested multi-line quotes with CRLF and inline markup |
| `urls` | Balanced delimiters, query strings, Unicode angle URLs and silent links |
| `blocks` | Centers, fenced code, math, literal text and search buttons |
| `open_links_64`, `open_links_256`, `open_links_1024` | Unclosed link labels at three sizes for checking scaling |
| `open_tags`, `open_functions`, `url_tail` | Missing closing delimiters and long punctuation runs |

Each input runs through `parse` and `simple` (`parse_simple`). The `serialize`
and `plain_text` operations reuse a full AST built before measurement. All four
operations include dropping the returned tree or string. Throughput uses the
original UTF-8 input size for every operation, including conversions whose
output length changes.

## Reading the CSV files

The single-threaded `metrics` harness warms each operation for 50 ms, times a
loop of 10,000 calls for operations per second and MiB/s, then records 10,000
individual calls with `std::time::Instant`. Set the environment variable
`MFM_SAMPLES` to change both call counts (minimum 100). Latencies are raw
nanoseconds at nearest ranks `ceil(p × N)` for p = 0.50, 0.95 and 0.99, with no
outlier filtering. Clock reads, timer granularity and scheduling affect short
measurements. Use Criterion estimates for comparisons and repeat the CSV run
to assess tail variability.

The separate `allocations` executable wraps the system allocator with
[stats_alloc](https://docs.rs/stats_alloc/0.1.10/src/stats_alloc/lib.rs.html).
Keeping it separate avoids counter overhead in both timing harnesses. Each row
covers one warmed operation from entry through result drop. The harness checks
that both allocation counts and bytes balance after dropping the result.

| Field | Per-operation meaning |
| --- | --- |
| `allocations` | Fresh allocations including zeroed allocations |
| `reallocations` | Resize calls, including in-place resizes |
| `allocated_bytes` | Initial allocation sizes plus positive growth from each resize |
| `realloc_delta_bytes` | Signed sum of new sizes minus old sizes across resizes |

Add `allocations` and `reallocations` for total requests. A vector that grows
from 64 to 128 bytes contributes one allocation, one resize, 128 allocated
bytes and a resize delta of 64. These counters describe heap requests.
Allocator metadata, process RSS, stack space and peak live memory are outside
their scope.
