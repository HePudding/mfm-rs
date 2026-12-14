#[path = "support/report.rs"]
mod report;
mod support;

use std::time::{Duration, Instant};

fn main() {
    let samples = std::env::var("MFM_SAMPLES")
        .map_or(10_000, |n| n.parse::<usize>().expect("integer MFM_SAMPLES"));
    assert!(samples >= 100, "MFM_SAMPLES must be at least 100");

    report::report(
        "samples,p50_ns,p95_ns,p99_ns,ops_per_s,mib_per_s",
        |id, bytes, run| {
            let warmup = Instant::now();
            while warmup.elapsed() < Duration::from_millis(50) {
                run();
            }

            // Measure sustained throughput without per-operation clock reads.
            let start = Instant::now();
            for _ in 0..samples {
                run();
            }
            let rate = samples as f64 / start.elapsed().as_secs_f64();
            let throughput = rate * bytes as f64 / 1_048_576.0;

            let mut times = Vec::with_capacity(samples);
            for _ in 0..samples {
                let start = Instant::now();
                run();
                times.push(start.elapsed().as_nanos());
            }
            times.sort_unstable();
            let percentile = |p: usize| times[(p * samples).div_ceil(100) - 1];
            println!(
                "{id},{bytes},{samples},{},{},{},{rate:.2},{throughput:.2}",
                percentile(50),
                percentile(95),
                percentile(99)
            );
        },
    );
}
