use mfm_rs::{Node, NodeKind, Parser, to_plain_text, to_string, walk};

fn check_level(
    nodes: &[Node<'_>],
    input: &str,
    mut cursor: usize,
    end: usize,
    root: bool,
) -> usize {
    let mut count = 0;
    let mut previous_text = false;
    for node in nodes {
        let span = node.span;
        if root {
            assert_eq!(cursor, span.start);
        }
        assert!(cursor <= span.start && span.start < span.end && span.end <= end);
        assert!(span.slice(input).is_some());
        let text = matches!(node.kind, NodeKind::Text(_));
        assert!(!previous_text || !text);
        previous_text = text;
        count += 1 + check_level(node.children(), input, span.start, span.end, false);
        cursor = span.end;
    }
    if root {
        assert_eq!(cursor, end);
    }
    count
}

pub fn check(input: &str, parser: Parser) {
    for nodes in [parser.parse(input), parser.parse_simple(input)]
        .into_iter()
        .flatten()
    {
        let count = check_level(&nodes, input, 0, input.len(), true);
        assert_eq!(walk(&nodes).count(), count);
        let canonical = to_string(&nodes);
        let _ = parser.parse(&canonical);
        assert!(to_plain_text(&nodes).len() <= input.len());
    }
}
