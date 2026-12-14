use mfm_rs::{
    Node, NodeKind, ParseError, Parser, parse, parse_simple, to_plain_text, to_string, walk,
};
use proptest::prelude::*;

fn invariants(input: &str, nodes: &[Node<'_>], start: usize, end: usize, root: bool) -> usize {
    let mut next = start;
    let mut previous_text = false;
    let mut count = 0;
    for n in nodes {
        let s = n.span;
        if root {
            assert_eq!(next, s.start, "gap in root spans");
        }
        assert!(s.start >= next && s.start < s.end && s.end <= end);
        let raw = s.slice(input).expect("UTF-8 boundaries");
        let is_text = matches!(n.kind, NodeKind::Text(_));
        assert!(!is_text || !previous_text);
        if let NodeKind::Text(ref t) = n.kind {
            assert!(!t.is_empty());
            if root {
                assert_eq!(raw, t);
            }
        }
        previous_text = is_text;
        count += 1 + invariants(input, n.children(), s.start, s.end, false);
        next = s.end;
    }
    if root {
        assert_eq!(next, end);
    }
    count
}

fn check(input: &str, tree: &[Node<'_>]) {
    let count = invariants(input, tree, 0, input.len(), true);
    assert_eq!(walk(tree).count(), count);
    assert!(to_plain_text(tree).len() <= input.len());
    let mfm = to_string(tree);
    assert!(parse(&mfm).is_ok());
}

fn markup() -> impl Strategy<Value = String> {
    let tokens = prop::sample::select(vec![
        "\n",
        "\r",
        "\r\n",
        " ",
        "　",
        ">",
        "> ",
        ">>",
        "<plain>",
        "</plain>",
        "<center>",
        "</center>",
        "```",
        "`",
        "´",
        "\\[",
        "\\]",
        "\\(",
        "\\)",
        "**",
        "***",
        "_",
        "__",
        "<i>",
        "</i>",
        "<b>",
        "</b>",
        "<s>",
        "</s>",
        "~~",
        "@a",
        "#",
        "「",
        "」",
        "（",
        "）",
        "(",
        ")",
        "<https://",
        "http://",
        "?",
        "[",
        "](",
        "](https://a)",
        "$[x ",
        "$[ruby ",
        "$[x.a=9,b.a ",
        "]",
        ":a:",
        " Search",
        "　[検索]",
        "a",
        "猫",
        "한글",
        "🤝🏽",
        "\u{fe0f}",
        "‍",
        "#️⃣",
        "1",
        "\0",
    ]);
    prop::collection::vec(tokens, 0..128).prop_map(|parts| parts.concat())
}

proptest! {
    #[test]
    fn arbitrary_unicode_is_deterministic(input in prop::collection::vec(any::<char>(), 0..256)) {
        let input: String = input.into_iter().collect();
        let full = parse(&input).unwrap();
        let simple = parse_simple(&input).unwrap();
        for tree in [&full, &simple] {
            check(&input, tree);
        }
        prop_assert_eq!(parse(&input).unwrap(), full);
        prop_assert_eq!(parse_simple(&input).unwrap(), simple);
    }

    #[test]
    fn broken_markup_preserves_source_and_obeys_limits(
        input in markup(), depth in 0usize..100, max_nodes in 0usize..100, work in 0usize..2048,
    ) {
        let parser = Parser::default().nest_limit(depth);
        let full = parser.parse(&input).unwrap();
        let simple = parser.parse_simple(&input).unwrap();
        check(&input, &full);
        check(&input, &simple);
        let bounded = parser.max_nodes(max_nodes).max_work(work);
        for (result, expected) in [(bounded.parse(&input), full), (bounded.parse_simple(&input), simple)] {
            match result {
                Ok(tree) => {
                    prop_assert!(walk(&tree).count() <= max_nodes);
                    prop_assert_eq!(tree, expected);
                }
                Err(ParseError::TooManyNodes | ParseError::WorkLimit) => {}
                Err(error) => prop_assert!(false, "unexpected {error}"),
            }
        }
    }

    #[test]
    fn stable_canonical_subset_roundtrips(
        body in "[a-zA-Z一-龥ぁ-ん가-힣0-9 ]{1,64}",
        wrappers in prop::collection::vec(0u8..4, 0..12)
    ) {
        let mut source = body.clone();
        for kind in wrappers {
            source = match kind {
                0 => format!("$[x2 {source}]"),
                1 => format!("<i>{source}</i>"),
                2 => format!("$[spin.speed=2s {source}]"),
                _ => format!("<small>{source}</small>"),
            };
        }
        let tree = parse(&source).unwrap();
        prop_assert_eq!(to_plain_text(&tree), body);
        let normalized = to_string(&tree);
        let again = parse(&normalized).unwrap();
        prop_assert_eq!(to_string(&again), normalized.as_str());
        prop_assert_eq!(to_plain_text(&again), to_plain_text(&tree));
    }
}
