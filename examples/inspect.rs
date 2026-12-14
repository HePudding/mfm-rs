//! Inspect a post without copying its text into an application-specific model.
use mfm_rs::{NodeKind, ParseError, Parser, to_plain_text, to_string, walk};

fn main() -> Result<(), ParseError> {
    let input = "Hello @ai! $[ruby 東京 とうきょう] :wave: #散歩";
    let nodes = Parser::default()
        .max_bytes(16 * 1024)
        .max_nodes(2_000)
        .max_work(512 * 1024)
        .parse(input)?;

    for n in walk(&nodes) {
        match &n.kind {
            NodeKind::Mention { acct, .. } => println!("Account {acct} at {:?}", n.span.range()),
            NodeKind::Fn { name, children, .. } => {
                println!("Function {name} with body {}", to_plain_text(children));
            }
            NodeKind::Hashtag(tag) => println!("Tag {tag}"),
            _ => {}
        }
    }
    println!("{}", to_plain_text(&nodes));
    assert_eq!(to_string(&nodes), input);
    Ok(())
}
