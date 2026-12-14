mod support;

use criterion::{Criterion, Throughput, criterion_group, criterion_main};

fn benchmarks(c: &mut Criterion) {
    for (name, input) in support::corpus() {
        let mut group = c.benchmark_group(name);
        group.throughput(Throughput::Bytes(input.len() as u64));
        support::operations(&input, |operation, run| {
            group.bench_function(operation, |b| b.iter(run));
        });
        group.finish();
    }
}

criterion_group!(benches, benchmarks);
criterion_main!(benches);
