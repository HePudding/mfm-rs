use mfm_rs::{NodeKind, ParseError, Parser, parse, to_plain_text, to_string, walk};

#[test]
fn byte_limits_precede_all_scans() {
    let p = Parser::default().max_bytes(3);
    assert!(p.parse("日").is_ok());
    assert_eq!(p.parse("🍮"), Err(ParseError::InputTooLong));
    assert_eq!(p.parse_simple("🍮"), Err(ParseError::InputTooLong));
    let p = p.max_work(0).max_nodes(0);
    assert_eq!(p.parse(""), Ok(vec![]));
    assert_eq!(p.parse("x"), Err(ParseError::WorkLimit));
    assert_eq!(p.parse_simple("x"), Err(ParseError::WorkLimit));
    assert_eq!(p.parse("abcd"), Err(ParseError::InputTooLong));
    assert_eq!(
        parse(&"a".repeat((1 << 20) + 1)),
        Err(ParseError::InputTooLong)
    );
}

#[test]
fn node_limit_counts_children_and_rolls_back_speculation() {
    let one = Parser::default().max_nodes(1);
    assert_eq!(one.parse("**x**"), Err(ParseError::TooManyNodes));
    assert_eq!(
        one.parse_simple("<plain>x</plain>"),
        Err(ParseError::TooManyNodes)
    );
    assert_eq!(one.parse("> a"), Err(ParseError::TooManyNodes));
    assert_eq!(one.parse("__a__"), Err(ParseError::TooManyNodes));
    assert_eq!(one.parse(":x::y:"), Err(ParseError::TooManyNodes));
    assert_eq!(one.parse("<b>:x:").unwrap().len(), 1);
    let input = "[**x**](bad)";
    let n = parse(input).unwrap();
    let count = walk(&n).count();
    assert_eq!(one.max_nodes(count).parse(input).unwrap(), n);
    assert_eq!(
        one.max_nodes(count - 1).parse(input),
        Err(ParseError::TooManyNodes)
    );
}

#[test]
fn nested_and_speculative_scans_spend_work() {
    let input = "[<b>message</b>](invalid)";
    assert_eq!(
        Parser::default().max_work(input.len()).parse(input),
        Err(ParseError::WorkLimit)
    );
    let input = format!("{}abc{}", ">".repeat(24), "猫".repeat(512));
    assert_eq!(
        Parser::default().max_work(input.len() * 3).parse(&input),
        Err(ParseError::WorkLimit)
    );
    assert!(parse(&input).is_ok());
}

#[test]
fn grammar_nesting_falls_back_to_text() {
    let n = Parser::default().nest_limit(1).parse("**:x:**").unwrap();
    assert!(matches!(n[0].children()[0].kind, NodeKind::Text(_)));
    let n = Parser::default().nest_limit(2).parse("**:x:**").unwrap();
    assert!(matches!(n[0].children()[0].kind, NodeKind::EmojiCode("x")));
    let n = Parser::default().nest_limit(0).parse("> **a**").unwrap();
    assert_eq!(to_plain_text(&n), "**a**");
}

#[test]
fn malicious_nesting_is_bounded_even_with_a_large_requested_limit() {
    let parser = Parser::default().nest_limit(usize::MAX);
    for (prefix, suffix) in [("<b>", "</b>"), ("$[x ", "]"), (">", "")] {
        let s = format!("{}猫{}", prefix.repeat(20_000), suffix.repeat(20_000));
        let n = parser.parse(&s).unwrap();
        assert!(walk(&n).count() <= 66);
        assert!(to_plain_text(&n).contains('猫'));
        assert!(!to_string(&n).is_empty());
    }
    let deep = "#a".to_owned() + &"(".repeat(100_000) + &")".repeat(100_000);
    assert_eq!(to_plain_text(&parser.parse(&deep).unwrap()), deep);
}

#[test]
fn large_unclosed_runs_fit_a_linear_work_budget() {
    for prefix in [
        "[x ",
        "<plain>",
        "\\(",
        "<https://",
        "$[fn ",
        "<center>\n",
        "\\[\n",
    ] {
        let input = prefix.repeat(8192);
        let nodes = Parser::default()
            .max_work(32 * input.len())
            .parse(&input)
            .unwrap();
        assert_eq!(to_string(&nodes), input, "{prefix:?}");
    }
    let many = ":a:".repeat(100_001);
    assert_eq!(parse(&many), Err(ParseError::TooManyNodes));
}

#[test]
fn large_argument_sets_preserve_order_and_replace_duplicates() {
    let fields = (0..10_000)
        .map(|i| format!("k{i}"))
        .collect::<Vec<_>>()
        .join(",");
    let input = format!("$[fn.{fields},k8=last x]");
    let tree = parse(&input).unwrap();
    let NodeKind::Fn { args, .. } = &tree[0].kind else {
        panic!("function")
    };
    assert_eq!(args.len(), 10_000);
    assert_eq!(args[8].value, Some("last"));
    assert_eq!(args[9_999].key, "k9999");
}
