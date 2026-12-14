//! Public API conformance against mfm-js v0.28.0. See docs/compatibility.md
//! and licenses/mfm-js-MIT.txt for fixture provenance and regeneration.

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

use mfm_rs::{Node, NodeKind, Parser, parse, parse_simple, to_string, visit_mut, walk};
use serde_json::{Value, json};

fn tree_json(nodes: &[Node<'_>]) -> Value {
    Value::Array(nodes.iter().map(node_json).collect())
}

// Use the reference's JSON shape only in tests. In particular, omitting
// brackets and setting host/lang to null have different meanings.
fn node_json(node: &Node<'_>) -> Value {
    use NodeKind::*;
    let container = |name: &str| {
        let mut result = json!({"type": name});
        result["children"] = tree_json(node.children());
        result
    };
    let leaf = |name: &str, props: Value| {
        let mut result = json!({"type": name});
        result["props"] = props;
        result
    };
    match &node.kind {
        Quote(_) => container("quote"),
        Center(_) => container("center"),
        Bold(_) => container("bold"),
        Small(_) => container("small"),
        Italic(_) => container("italic"),
        Strike(_) => container("strike"),
        Plain(_) => container("plain"),
        Text(text) => leaf("text", json!({"text": text})),
        UnicodeEmoji(emoji) => leaf("unicodeEmoji", json!({"emoji": emoji})),
        EmojiCode(name) => leaf("emojiCode", json!({"name": name})),
        InlineCode(code) => leaf("inlineCode", json!({"code": code})),
        MathInline(formula) => leaf("mathInline", json!({"formula": formula})),
        MathBlock(formula) => leaf("mathBlock", json!({"formula": formula})),
        Hashtag(hashtag) => leaf("hashtag", json!({"hashtag": hashtag})),
        Search { query, content } => leaf("search", json!({"query": query, "content": content})),
        CodeBlock { code, lang } => leaf("blockCode", json!({"code": code, "lang": lang})),
        Mention {
            username,
            host,
            acct,
        } => leaf(
            "mention",
            json!({"username": username, "host": host, "acct": acct}),
        ),
        Url {
            url,
            brackets: false,
        } => leaf("url", json!({"url": url})),
        Url {
            url,
            brackets: true,
        } => leaf("url", json!({"url": url, "brackets": true})),
        Link { silent, url, .. } => {
            let mut result = container("link");
            result["props"] = json!({"url": url, "silent": silent});
            result
        }
        Fn { name, args, .. } => {
            let mut fields = json!({});
            for arg in args {
                assert!(fields.get(arg.key).is_none(), "duplicate parsed argument");
                fields[arg.key] = arg.value.map_or(Value::Bool(true), Value::from);
            }
            let mut result = container("fn");
            result["props"] = json!({"name": name, "args": fields});
            result
        }
    }
}

fn check_spans(nodes: &[Node<'_>], source: &str, mut start: usize, end: usize) {
    for node in nodes {
        let span = &node.span;
        assert!(
            start <= span.start && span.end <= end && span.slice(source).is_some(),
            "invalid span {span:?} in {start}..{end} for {source:?}"
        );
        check_spans(node.children(), source, span.start, span.end);
        start = span.end;
    }
}

fn check(case: &Value) -> Result<(), String> {
    let input = case["input"].as_str().unwrap();
    let mut nodes = if case["simple"] == true {
        parse_simple(input)
    } else if let Some(limit) = case["nestLimit"].as_u64() {
        Parser::default().nest_limit(limit as usize).parse(input)
    } else {
        parse(input)
    }
    .map_err(|err| format!("parse failed: {err:?}"))?;
    check_spans(&nodes, input, 0, input.len());
    let actual = tree_json(&nodes);
    if actual != case["ast"] {
        return Err(format!("expected {}\n  actual {actual}", case["ast"]));
    }

    let text = to_string(&nodes);
    if case["serialized"] != text {
        return Err(format!(
            "expected {}\n  actual {text:?}",
            case["serialized"]
        ));
    }
    if let [node] = nodes.as_slice() {
        assert_eq!(node.to_string(), text, "single-node serialization");
    }

    if let Some(expected) = case.get("extract") {
        let selected = walk(&nodes)
            .filter(|node| match expected[0]["type"].as_str().unwrap() {
                "mention" => matches!(node.kind, NodeKind::Mention { .. }),
                "emojiCode" => matches!(node.kind, NodeKind::EmojiCode(_)),
                kind => panic!("unhandled extraction type {kind}"),
            })
            .map(node_json)
            .collect();
        assert_eq!(&Value::Array(selected), expected);
    }
    if let Some(expected) = case.get("modified") {
        let (scope, before, after) = match case["name"].as_str().unwrap() {
            "API/inspect/replace text" => (&mut nodes[..], "good morning", "hello"),
            "API/inspect/replace text (one item)" => (&mut nodes[1..2], "one", "nyan"),
            name => panic!("unhandled inspect case {name}"),
        };
        visit_mut(scope, |node| {
            if let NodeKind::Text(text) = &mut node.kind {
                *text = text.replace(before, after).into();
            }
        });
        assert_eq!(to_string(&nodes), expected.as_str().unwrap());
    }
    Ok(())
}

fn compare(reader: impl BufRead) -> usize {
    let mut total = 0;
    let mut failures = 0;
    for line in reader.lines() {
        let case: Value = serde_json::from_str(&line.unwrap()).unwrap();
        total += 1;
        if let Err(reason) = check(&case) {
            failures += 1;
            if failures <= 8 {
                eprintln!(
                    "{} {} (nestLimit={}): {reason}",
                    case["name"], case["input"], case["nestLimit"]
                );
            }
        }
    }
    assert_eq!(
        failures, 0,
        "{failures} of {total} mfm-js comparisons failed"
    );
    total
}

#[test]
fn official_public_api() {
    let fixture = include_bytes!("compat/official.jsonl");
    assert_eq!(compare(fixture.as_slice()), 213);
}

#[test]
fn repeated_quotes_share_failed_parses_by_logical_text() {
    // The final emoji in mfm-js 0.28.0 reveals whether the second quote
    // could reuse the first one's failed link and center positions.
    let first = format!(">{}{}", "\n><center>[<b>[<b>".repeat(9), "a".repeat(196));
    for (second, shared) in [
        (first.replace("\n>", "\r\n> "), true),
        (first.replace('a', "b"), false),
    ] {
        let input = format!("{first}\n\n{second}\n\n**:after:**");
        let nodes = parse(&input).unwrap();
        let last = &nodes.last().unwrap().children()[0];
        assert_eq!(matches!(last.kind, NodeKind::EmojiCode("after")), shared);
        assert_eq!(last.span.slice(&input), Some(":after:"));
    }
}

#[test]
fn text_scans_stop_at_a_known_failed_label_boundary() {
    // One extra nesting attempt here would turn :b: into a text node.
    let input = format!(
        "{}{}{} **:a:** $[x :b:]",
        "\n<center>[<b>[<b>".repeat(8),
        "a".repeat(213),
        "</b>".repeat(16)
    );
    let nodes = parse(&input).unwrap();
    let last = &nodes.last().unwrap().children()[0];
    assert!(matches!(last.kind, NodeKind::EmojiCode("b")));
}

fn compare_live(args: &[&str]) -> usize {
    let mut child = Command::new("node")
        .arg("tools/compat/oracle.mjs")
        .args(args)
        .stdout(Stdio::piped())
        .spawn()
        .expect("launch mfm-js with Node.js");
    let total = compare(BufReader::new(child.stdout.take().unwrap()));
    assert!(child.wait().unwrap().success());
    eprintln!("matched {total} ASTs and serializations against mfm-js 0.28.0");
    total
}

#[test]
#[ignore = "requires npm ci --prefix tools/compat"]
fn live_differential() {
    assert!(compare_live(&[]) > 213);
}

#[test]
#[ignore = "requires npm ci --prefix tools/compat"]
fn live_token_boundaries() {
    assert_eq!(compare_live(&["--boundaries"]), 1_779_057);
}
