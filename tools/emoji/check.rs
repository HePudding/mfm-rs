//! Standalone differential test driver. See generate.mjs.
use std::io::{self, Read};

#[path = "../../src/emoji.rs"]
mod emoji;

fn main() {
    let mut bytes = Vec::new();
    io::stdin().read_to_end(&mut bytes).unwrap();
    let mut records = bytes.as_slice();
    while !records.is_empty() {
        let len = usize::from(records[0]);
        let expected = usize::from(records[1]);
        let input = std::str::from_utf8(&records[2..2 + len]).unwrap();
        records = &records[2 + len..];
        assert_eq!(emoji::match_len(input), expected, "{input:?}");
        if expected > 0 {
            assert!(emoji::possible_start(input.as_bytes()[0]), "{input:?}");
        }
    }
}
