# Parser measurements on Windows, 2026-12-14

The two revisions are the first complete Rust implementation
[`faf5ad4`](https://github.com/HePudding/mfm-rs/commit/faf5ad4c0c0d)
and the optimized parser
[`bae4b66`](https://github.com/HePudding/mfm-rs/commit/bae4b66d357f).
Both use the same [synthetic inputs](../../benches/support/mod.rs).
These results describe one machine and one run. They do not estimate
application latency or compare Rust to JavaScript.

## Full parse

Time is Criterion's slope estimate in microseconds per operation, including
dropping the AST. Heap bytes count requested allocation sizes and positive
resize deltas. The last column gives fresh allocations plus resize calls on
the optimized revision. Each metric uses a separate executable.

| Input | UTF-8 bytes | Baseline µs | Optimized µs | Criterion | Baseline heap B | Optimized heap B | Alloc + resize |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| post | 174 | 1.195 | 1.081 | inconclusive | 2752 | 1520 | 4 + 2 |
| ascii | 7424 | 10.692 | 5.892 | improved | 320 | 80 | 1 + 0 |
| multilingual | 7200 | 16.201 | 9.590 | improved | 320 | 80 | 1 + 0 |
| emoji | 4416 | 18.741 | 18.232 | noise | 81920 | 81920 | 1 + 8 |
| nested | 776 | 13.232 | 11.896 | improved | 50816 | 18176 | 146 + 4 |
| functions | 2752 | 17.896 | 14.616 | improved | 49664 | 26624 | 162 + 5 |
| quotes | 1888 | 21.656 | 18.978 | improved | 38720 | 30905 | 163 + 3 |
| urls | 5856 | 28.391 | 20.351 | improved | 75264 | 49216 | 99 + 7 |
| blocks | 2544 | 11.808 | 10.784 | improved | 29568 | 16576 | 75 + 5 |
| open_links_1024 | 6144 | 60.718 | 29.109 | improved | 1736 | 984 | 3 + 0 |
| open_tags | 2560 | 7.245 | 5.808 | improved | 320 | 80 | 1 + 0 |
| open_functions | 2048 | 8.187 | 1.010 | improved | 4416 | 4176 | 2 + 3 |
| url_tail | 8213 | 16.778 | 16.741 | inconclusive | 320 | 320 | 1 + 0 |

Criterion reported improvements on ten workloads. Its estimated change was
inside the configured noise threshold on `emoji`. No statistically significant
change was detected for `post` or `url_tail`. The
[Criterion estimates](criterion-bae4b66.csv) include 95% confidence intervals
for both slopes and for the relative change of the means. The change of the
means is a separate statistic from the ratio of slopes.

The parser reserves one node when the first child ends at a delimiter,
keeps the first suspended frame on the stack, and reuses failure metadata.
In the nested workload the allocation count stayed constant while requested
heap bytes fell by 64%. Reserving room for a continuation in a multiline
quote reduced its workload from 67 resize requests to three. The emoji-heavy
input still needs 81,920 bytes for the flat vector of nodes.

The text scanner filters possible token starts by byte, and the URL scanner
skips ordinary bytes before checking nested brackets. Once a function hits
the nesting threshold its literal body can be scanned to its closing bracket.
The time measurements compare the combined changes across revisions.

## Latency and throughput

The following independent single-call timings use 10,000 samples per row,
without outlier removal. Throughput comes from a separate loop. See
[all 60 rows](latency-bae4b66.csv) and the allocation counters for
[the baseline](allocations-faf5ad4.csv) and
[the optimized revision](allocations-bae4b66.csv).

| Input and operation | P50 µs | P95 µs | P99 µs | MiB/s |
| --- | ---: | ---: | ---: | ---: |
| post / parse | 1.0 | 1.1 | 2.0 | 160.27 |
| post / simple | 0.3 | 0.5 | 0.6 | 562.81 |
| post / serialize | 0.2 | 0.2 | 0.2 | 1217.01 |
| post / plain text | 0.1 | 0.2 | 0.2 | 1540.33 |
| multilingual / parse | 10.0 | 11.4 | 16.4 | 596.66 |
| nested / parse | 11.3 | 11.7 | 19.8 | 64.23 |
| open_links_64 / parse | 2.2 | 2.4 | 4.1 | 167.57 |
| open_links_256 / parse | 8.2 | 8.6 | 14.3 | 177.99 |
| open_links_1024 / parse | 33.6 | 36.4 | 51.1 | 154.95 |

The three unclosed-link inputs grow by a factor of four per row.
Median time grew by factors of 3.7 and 4.1 in this range. Very short
operations are sensitive to the observed 100 ns timer granularity.

## Reproduction

* AMD Ryzen 7 7800X3D, Windows 11 Pro for Workstations build 26300,
  Ultimate Performance power plan, process affinity mask `0x100`.
* `rustc 1.100.0 (0ef1bc386 2026-11-09)`, `x86_64-pc-windows-gnu`,
  default Cargo bench profile, no custom `RUSTFLAGS`.
* Two independent build directories with a shared absolute `CRITERION_HOME`.
  Set `$base` to `--save-baseline` in the first checkout and `--baseline`
  in the second. Use a separate output path for each checkout.

```powershell
$process = Get-Process -Id $PID
$process.ProcessorAffinity = [intptr]256
$filter = '^(post|ascii|multilingual|emoji|nested|functions|quotes|urls|blocks|open_links_1024|open_tags|open_functions|url_tail)/parse$'
cargo bench --locked --bench mfm -- $filter --warm-up-time 1 --measurement-time 2 --sample-size 40 --noplot $base original
cargo bench --locked --bench allocations > target/allocations.csv
cargo bench --locked --bench metrics > target/latency.csv
```

See the [benchmark guide](../benchmarking.md) for input definitions,
measurement boundaries and platform-independent commands.
