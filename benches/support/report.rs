use crate::support::{corpus, operations};
use std::env;

pub fn report(columns: &str, mut row: impl FnMut(&str, usize, &dyn Fn())) {
    // Only parse benchmark arguments in measurement mode. Cargo may pass
    // libtest flags such as --nocapture to every target during a test run.
    if !env::args().any(|arg| arg == "--bench") || env::args().any(|arg| arg == "--test") {
        for (_, input) in corpus() {
            operations(&input, |_, run| run());
        }
        return;
    }

    let mut filter = String::new();
    for arg in env::args().skip(1) {
        match arg.as_str() {
            "--bench" => {}
            _ if !arg.starts_with('-') && filter.is_empty() => filter = arg,
            _ => panic!("expected one optional substring filter, got {arg:?}"),
        }
    }

    println!("id,input_bytes,{columns}");
    let mut matched = false;
    for (name, input) in corpus() {
        operations(&input, |op, run| {
            let id = format!("{name}/{op}");
            if id.contains(&filter) {
                matched = true;
                run(); // Warm lazy initialization outside the measurement.
                row(&id, input.len(), run);
            }
        });
    }
    assert!(matched, "no benchmark matched {filter:?}");
}
