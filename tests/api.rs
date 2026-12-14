use mfm_rs::{
    Argument, Node, NodeKind, Parser, Span, Visitor, parse, parse_simple, to_plain_text, to_string,
    visit_mut, walk, write_mfm, write_plain_text,
};
use std::borrow::Cow;
use std::fmt;

#[test]
fn source_ranges_are_byte_offsets_in_the_original_buffer() {
    let s = "旅人 👩🏽‍💻 **旅** :hi:";
    let n = parse(s).unwrap();
    assert_eq!(n[0].span, Span { start: 0, end: 7 });
    assert!(matches!(n[0].kind, NodeKind::Text(Cow::Borrowed("旅人 "))));
    assert_eq!(n[1].span.slice(s), Some("👩🏽‍💻"));
    assert_eq!(&s[n[3].span.range()], "**旅**");
    assert_eq!(n[3].children()[0].span.slice(s), Some("旅"));
    assert_eq!(n[5].span.slice(s), Some(":hi:"));
    assert_eq!(Span { start: 1, end: 3 }.slice(s), None);
    assert_eq!(
        Span {
            start: 1,
            end: usize::MAX
        }
        .slice(s),
        None
    );
}

#[test]
fn nested_quote_spans_cross_discontiguous_lines() {
    let s = "a\r\n\r\n> > **一\r\n> > 二**\r\n> > @fox\r\n\r\nb";
    let n = parse(s).unwrap();
    assert_eq!(n.len(), 3);
    let outer = &n[1];
    assert_eq!(
        outer.span.slice(s),
        Some("\r\n\r\n> > **一\r\n> > 二**\r\n> > @fox\r\n\r\n")
    );
    let inner = &outer.children()[0];
    assert_eq!(inner.span.slice(s), Some("> **一\r\n> > 二**\r\n> > @fox"));
    let body = inner.children();
    assert_eq!(body[0].span.slice(s), Some("**一\r\n> > 二**"));
    let text = &body[0].children()[0];
    assert_eq!(text.span.slice(s), Some("一\r\n> > 二"));
    assert!(matches!(&text.kind, NodeKind::Text(Cow::Owned(t)) if t == "一\n二"));
    assert_eq!(body[1].span.slice(s), Some("\r\n"));
    assert_eq!(body[2].span.slice(s), Some("@fox"));
    assert_eq!(to_string(&n), "a\n> > **一\n> > 二**\n> > @fox\nb");
    assert_eq!(to_plain_text(&n), "a\n一\n二\n@fox\nb");
}

#[test]
fn multiline_literals_in_quotes_keep_values_and_provenance() {
    let input = "> ``` rs  \r> あ\r> い\r> ```\r> <plain>:code:\r> raw</plain>";
    let nodes = parse(input).unwrap();
    let children = nodes[0].children();
    assert!(matches!(&children[0].kind,
        NodeKind::CodeBlock { code: Cow::Owned(code), lang: Some("rs") } if code == "あ\nい"));
    assert_eq!(
        children[0].span.slice(input),
        Some("``` rs  \r> あ\r> い\r> ```\r")
    );
    assert_eq!(
        children[1].children()[0].span.slice(input),
        Some(":code:\r> raw")
    );
    assert_eq!(to_plain_text(&nodes), "あ\nい\n:code:\nraw");
}

#[test]
fn borrowed_text_code_and_url_stay_in_the_input() {
    let s = String::from("字\n```rs\nlet v = 1;\n```\n<https://例.测试>");
    let nodes = parse(&s).unwrap();
    assert!(matches!(nodes[0].kind, NodeKind::Text(Cow::Borrowed("字"))));
    assert!(matches!(
        nodes[1].kind,
        NodeKind::CodeBlock {
            code: Cow::Borrowed("let v = 1;"),
            ..
        }
    ));
    assert!(matches!(
        nodes[2].kind,
        NodeKind::Url {
            url: Cow::Borrowed("https://例.测试"),
            brackets: true
        }
    ));
    assert_eq!(to_string(&nodes), s);
}

#[test]
fn function_args_follow_object_key_order_and_keep_original_span() {
    let input = "$[custom.x=red,2=first,00,10,z,h,i,j,k,l,x=blue,2=last,__proto__=ignored,0 abc]";
    let tree = parse(input).unwrap();
    let NodeKind::Fn { name, args, .. } = &tree[0].kind else {
        panic!("function")
    };
    assert_eq!(*name, "custom");
    assert_eq!(
        args[0],
        Argument {
            key: "0",
            value: None
        }
    );
    assert_eq!(
        args[1],
        Argument {
            key: "2",
            value: Some("last")
        }
    );
    assert_eq!(
        args[3],
        Argument {
            key: "x",
            value: Some("blue")
        }
    );
    assert_eq!(tree[0].span.slice(input), Some(input));
    assert_eq!(
        to_string(&tree),
        "$[custom.0,2=last,10,x=blue,00,z,h,i,j,k,l abc]"
    );
}

#[test]
fn ruby_preserves_formatted_base_and_reading() {
    let nodes = parse("$[ruby **東京** とうきょう]에서 :wave:").unwrap();
    assert!(matches!(nodes[0].kind, NodeKind::Fn { name: "ruby", .. }));
    assert!(matches!(nodes[0].children()[0].kind, NodeKind::Bold(_)));
    assert_eq!(to_plain_text(&nodes), "東京 とうきょう에서 :wave:");
    assert_eq!(to_string(&nodes), "$[ruby **東京** とうきょう]에서 :wave:");
}

#[test]
fn plain_text_is_a_readable_projection() {
    let input = "文 [**label**](https://a) ?[silent](https://b) <https://例> #tag @u@h :blob: 😸\n\
                 <center><i>center</i></center>\n\
                 猫 [検索]\n\\[x\\]\n```rs\ncode\n```\n\
                 <plain>**raw**</plain> `a` \\(b\\) <small>c</small> ~~d~~";
    let n = parse(input).unwrap();
    assert_eq!(
        to_plain_text(&n),
        "文 label silent https://例 #tag @u@h :blob: 😸\ncenter\n猫\nx\ncode\n**raw** a b c d"
    );
    let mut buffer = "prefix ".to_owned();
    write_plain_text(&mut buffer, &n).unwrap();
    assert_eq!(buffer, format!("prefix {}", to_plain_text(&n)));
    buffer.clear();
    write_mfm(&mut buffer, &n).unwrap();
    assert_eq!(buffer, to_string(&n));
}

#[test]
fn output_propagates_writer_errors() {
    struct Full;
    impl fmt::Write for Full {
        fn write_str(&mut self, _: &str) -> fmt::Result {
            Err(fmt::Error)
        }
    }
    let n = parse("> :emoji:").unwrap();
    assert!(write_mfm(&mut Full, &n).is_err());
    assert!(write_plain_text(&mut Full, &n).is_err());
}

#[test]
fn visitor_can_prune_and_edit() {
    #[derive(Default)]
    struct Trace {
        events: Vec<(&'static str, Span)>,
    }
    impl Visitor<'_> for Trace {
        fn enter(&mut self, n: &Node<'_>) -> bool {
            self.events.push(("enter", n.span));
            !matches!(n.kind, NodeKind::Bold(_))
        }
        fn exit(&mut self, n: &Node<'_>) {
            self.events.push(("exit", n.span));
        }
    }
    let mut tree = parse("**secret**<i>ok</i>").unwrap();
    let mut t = Trace::default();
    t.visit(&tree);
    let (b, i, s) = (tree[0].span, tree[1].span, tree[1].children()[0].span);
    assert_eq!(
        t.events,
        [
            ("enter", b),
            ("exit", b),
            ("enter", i),
            ("enter", s),
            ("exit", s),
            ("exit", i)
        ]
    );
    assert_eq!(walk(&tree).count(), 4);
    visit_mut(&mut tree, |n| {
        if let NodeKind::Text(t) = &mut n.kind {
            t.to_mut().make_ascii_uppercase();
        }
    });
    assert_eq!(to_string(&tree), "**SECRET**<i>OK</i>");
    assert_eq!(tree[0].span, b);
}

#[test]
fn simple_parse_shields_plain_regions() {
    let s = "**@ai** <plain>:no: 😿</plain> :yes: 😺";
    let n = parse_simple(s).unwrap();
    assert_eq!(n.len(), 6);
    assert!(matches!(n[1].kind, NodeKind::Plain(_)));
    assert_eq!(to_plain_text(&n), "**@ai** :no: 😿 :yes: 😺");
}

#[test]
fn shared_configuration_has_no_cross_parse_state() {
    fn send_sync<T: Send + Sync>() {}
    send_sync::<Parser>();
    send_sync::<Node<'static>>();
    let config = Parser::default().max_nodes(1);
    assert!(config.parse(":a::a:").is_err());
    assert_eq!(to_string(&config.parse("hi").unwrap()), "hi");
}
