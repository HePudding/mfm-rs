#![no_main]
use libfuzzer_sys::fuzz_target;
use mfm_rs::Parser;
mod support;

const ITEMS: &[&str] = &[
    "a",
    "\r\n",
    "\n",
    "\r",
    " ",
    "　",
    "\t",
    "\0",
    "> ",
    ">",
    "<center>",
    "</center>",
    "<plain>",
    "</plain>",
    "**",
    "***",
    "__",
    "*",
    "_",
    "<i>",
    "</i>",
    "<b>",
    "</b>",
    "<small>",
    "</small>",
    "<s>",
    "</s>",
    "~~",
    "```",
    "`",
    "´",
    "\\[",
    "\\]",
    "\\(",
    "\\)",
    "$[x ",
    "$[ruby ",
    "$[a.a=1,b ",
    "$[",
    "]",
    ":foo:",
    ":",
    "@ai",
    "@s@h.",
    "#",
    "#猫",
    "猫",
    "가",
    "👁️",
    "‍",
    "👩🏾‍💻",
    "♾",
    "️",
    "♪",
    "https://",
    "<https://",
    "a(b[c]d)",
    "[",
    "?[",
    "](",
    "(",
    ")",
    "「",
    "」",
    "（",
    "）",
    " Search",
    " [検索]",
];

fuzz_target!(|data: &[u8]| {
    let Some((&depth, body)) = data.split_first() else {
        return;
    };
    let mut s = String::new();
    for &b in body.iter().take(8192) {
        s.push_str(ITEMS[usize::from(b) % ITEMS.len()]);
    }
    support::check(&s, Parser::default().nest_limit(usize::from(depth) % 65));
});
