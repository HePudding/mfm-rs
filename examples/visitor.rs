//! Traverse a tree in source order and exclude quotations from a count.
use mfm_rs::{Node, NodeKind, ParseError, Visitor, parse, visit_mut, write_mfm};

#[derive(Default)]
struct EmojiCount(usize);

impl Visitor<'_> for EmojiCount {
    fn enter(&mut self, node: &Node<'_>) -> bool {
        match node.kind {
            NodeKind::Quote(_) => return false,
            NodeKind::UnicodeEmoji(_) | NodeKind::EmojiCode(_) => self.0 += 1,
            _ => {}
        }
        true
    }
}

fn main() -> Result<(), ParseError> {
    let mut tree = parse("**:wave:** 👋\n> :quoted:")?;
    let mut count = EmojiCount::default();
    count.visit(&tree);
    assert_eq!(count.0, 2);

    visit_mut(&mut tree, |n| {
        if let NodeKind::EmojiCode("wave") = n.kind {
            n.kind = NodeKind::EmojiCode("hello");
        }
    });
    let mut output = String::new();
    write_mfm(&mut output, &tree).unwrap();
    assert_eq!(output, "**:hello:** 👋\n> :quoted:");
    println!("{output}");
    Ok(())
}
