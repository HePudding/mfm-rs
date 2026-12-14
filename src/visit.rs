use crate::Node;

/// Iterate in depth-first pre-order, including children of `<plain>` nodes.
///
/// ```
/// use mfm_rs::{parse, walk, NodeKind};
/// let nodes = parse("**@ai** #news")?;
/// let accounts: Vec<_> = walk(&nodes).filter_map(|n| match n.kind {
///     NodeKind::Mention { acct, .. } => Some(acct),
///     _ => None,
/// }).collect();
/// assert_eq!(accounts, ["@ai"]);
/// # Ok::<(), mfm_rs::ParseError>(())
/// ```
pub fn walk<'n, 'a: 'n>(nodes: &'n [Node<'a>]) -> impl Iterator<Item = &'n Node<'a>> {
    let mut rest = nodes;
    let mut parents = Vec::new();
    std::iter::from_fn(move || {
        while rest.is_empty() {
            rest = parents.pop()?;
        }
        let (node, siblings) = rest.split_first()?;
        rest = node.children();
        if rest.is_empty() {
            rest = siblings;
        } else if !siblings.is_empty() {
            parents.push(siblings);
        }
        Some(node)
    })
}

/// A structured visitor. Override [`enter`](Visitor::enter) to skip subtrees
/// or [`exit`](Visitor::exit) to handle a node after its children.
///
/// ```
/// use mfm_rs::{parse, Node, NodeKind, Visitor};
/// struct Count(usize);
/// impl Visitor<'_> for Count {
///     fn enter(&mut self, node: &Node<'_>) -> bool {
///         if matches!(node.kind, NodeKind::EmojiCode(_)) { self.0 += 1; }
///         !matches!(node.kind, NodeKind::Quote(_))
///     }
/// }
/// let mut count = Count(0);
/// count.visit(&parse(":hello:\n> :outside:")?);
/// assert_eq!(count.0, 1);
/// # Ok::<(), mfm_rs::ParseError>(())
/// ```
pub trait Visitor<'a> {
    /// Called before the children. Return `false` to skip them.
    fn enter(&mut self, _node: &Node<'a>) -> bool {
        true
    }

    /// Called for every entered node, including ones whose children were skipped.
    fn exit(&mut self, _node: &Node<'a>) {}

    /// Visit a forest in source order.
    fn visit(&mut self, nodes: &[Node<'a>]) {
        for node in nodes {
            if self.enter(node) {
                self.visit(node.children());
            }
            self.exit(node);
        }
    }
}

/// Edit nodes in pre-order. Traversal continues into the replacement's children.
///
/// ```
/// use mfm_rs::{parse, to_string, visit_mut, NodeKind};
/// let mut nodes = parse("**cat**")?;
/// visit_mut(&mut nodes, |n| {
///     if let NodeKind::Text(text) = &mut n.kind { text.to_mut().make_ascii_uppercase(); }
/// });
/// assert_eq!(to_string(&nodes), "**CAT**");
/// # Ok::<(), mfm_rs::ParseError>(())
/// ```
pub fn visit_mut<'a>(nodes: &mut [Node<'a>], mut action: impl FnMut(&mut Node<'a>)) {
    fn visit<'a>(nodes: &mut [Node<'a>], action: &mut impl FnMut(&mut Node<'a>)) {
        for node in nodes {
            action(node);
            visit(node.children_mut(), action);
        }
    }
    visit(nodes, &mut action);
}
