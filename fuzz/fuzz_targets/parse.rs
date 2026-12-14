#![no_main]
use libfuzzer_sys::fuzz_target;
use mfm_rs::Parser;
mod support;

fuzz_target!(|data: &[u8]| {
    let input = String::from_utf8_lossy(data);
    support::check(&input, Parser::default());
    if let [depth, nodes, work, ..] = data {
        let parser = Parser::default()
            .nest_limit(usize::from(*depth))
            .max_nodes(usize::from(*nodes))
            .max_work(usize::from(*work) * 128);
        support::check(&input, parser);
    }
});
