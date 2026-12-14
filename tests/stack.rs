use mfm_rs::{Parser, Visitor, to_plain_text, to_string, visit_mut, walk};

#[test]
fn maximum_depth_fits_a_small_thread_stack() {
    std::thread::Builder::new()
        .stack_size(64 * 1024)
        .spawn(|| {
            struct Check;
            impl Visitor<'_> for Check {}
            for (open, close) in [("<b>", "</b>"), ("$[fn.x=1 ", "]"), (">", "")] {
                let s = format!("{}猫{}", open.repeat(64), close.repeat(64));
                let mut tree = Parser::default().nest_limit(64).parse(&s).unwrap();
                assert_eq!(walk(&tree).count(), 65);
                assert_eq!(to_plain_text(&tree), "猫");
                assert!(!to_string(&tree).is_empty());
                Check.visit(&tree);
                visit_mut(&mut tree, |_| {});
                let copy = tree.clone();
                assert_eq!(to_string(&tree), to_string(&copy));
            }
        })
        .unwrap()
        .join()
        .unwrap();
}
