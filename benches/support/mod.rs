use mfm_rs::{parse, parse_simple, to_plain_text, to_string};
use std::hint::black_box;

pub fn corpus() -> [(&'static str, String); 15] {
    [
        (
            "post",
            concat!(
                "Good morning, @aki@example.org! ☀️\n",
                "今天去了 $[ruby 京都 きょうと]，**桜がきれい！** :sakura:\n",
                "사진은 [여기](https://example.org/photos/42) #春の旅",
            )
            .into(),
        ),
        (
            "ascii",
            "The river runs past the old mill and out to the open sea. ".repeat(128),
        ),
        (
            "multilingual",
            "下午好。お茶にしましょう。차 한 잔 할까요? Tea for two. ".repeat(96),
        ),
        ("emoji", "👩🏽‍💻🏳️‍🌈🇯🇵1️⃣❤️ :cat_ears: :wave: ".repeat(64)),
        (
            "nested",
            format!("{}**中<i>心</i>**{}", "$[x ".repeat(16), "]".repeat(16)).repeat(8),
        ),
        (
            "functions",
            "$[spin.speed=1.5s,alternate $[fg.color=ff6600 :cake:]] $[ruby 東京 とうきょう] "
                .repeat(32),
        ),
        (
            "quotes",
            "> **Meeting notes**\r\n>> @fox What about Friday?\r\n> :ok:\r\n\r\n".repeat(32),
        ),
        (
            "urls",
            concat!(
                "https://example.org/a(b[c]d)?q=rust#z, <https://例え.テスト/記事> ",
                "?[**docs**](https://example.org/rust/guide_(en)) ",
            )
            .repeat(48),
        ),
        (
            "blocks",
            concat!(
                "<center>***hello***</center>\n",
                "```rust\nlet n = 1;\n```\n",
                "\\[a^2+b^2=c^2\\]\n",
                "<plain>:skip_me:</plain>\nMFM [検索]\n",
            )
            .repeat(24),
        ),
        ("open_links_64", "[word ".repeat(64)),
        ("open_links_256", "[word ".repeat(256)),
        ("open_links_1024", "[word ".repeat(1024)),
        ("open_tags", "<plain>abc".repeat(256)),
        ("open_functions", "$[x ".repeat(512)),
        (
            "url_tail",
            format!("https://example.org/{0}!{0}", ".,".repeat(2048)),
        ),
    ]
}

// The harness controls timing. Every operation includes dropping its result.
pub fn operations(input: &str, mut run: impl FnMut(&str, &dyn Fn())) {
    let tree = parse(input).expect("corpus must fit the default parser limits");
    run("parse", &|| {
        drop(black_box(parse(black_box(input)).unwrap()))
    });
    run("simple", &|| {
        drop(black_box(parse_simple(black_box(input)).unwrap()))
    });
    run("serialize", &|| {
        drop(black_box(to_string(black_box(&tree))))
    });
    run("plain_text", &|| {
        drop(black_box(to_plain_text(black_box(&tree))))
    });
}
