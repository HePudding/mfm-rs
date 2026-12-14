#[path = "support/report.rs"]
mod report;
mod support;

use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
use std::alloc::System;

#[global_allocator]
static ALLOCATOR: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

fn main() {
    report::report(
        "allocations,reallocations,allocated_bytes,realloc_delta_bytes",
        |id, bytes, run| {
            let region = Region::new(ALLOCATOR);
            run();
            let stats = region.change();
            assert_eq!(stats.allocations, stats.deallocations, "{id}");
            assert_eq!(stats.bytes_allocated, stats.bytes_deallocated, "{id}");
            println!(
                "{id},{bytes},{},{},{},{}",
                stats.allocations,
                stats.reallocations,
                stats.bytes_allocated,
                stats.bytes_reallocated,
            );
        },
    );
}
