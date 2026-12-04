//! Full Git ref identities for history coloring; display names are never identities.
use super::{CommitHistoryRow, CommitNode};
use crate::git_history_graph::{self, Color};

#[derive(Default, Clone, Debug)]
pub struct Context {
    pub head: String,
    pub current: String,
    pub upstream: String,
    pub base: Option<String>,
}

pub fn valid_ref(value: &str) -> bool {
    value.starts_with("refs/")
        && value.len() <= 1024
        && !value.contains(['\0', '~', '^', ':', '?', '*', '[', '\\'])
        && !value.chars().any(|c| c.is_whitespace() || c.is_control())
        && !value.contains("..")
        && !value.contains("@{")
}

pub fn base_ref(base: Option<&str>) -> Result<Option<String>, String> {
    base.map(|base| {
        let full = format!("refs/remotes/{base}");
        if !base.is_empty() && valid_ref(&full) {
            Ok(full)
        } else {
            Err("Invalid history base.".into())
        }
    })
    .transpose()
}

fn identity(reference: &str) -> &str {
    reference
        .strip_prefix("HEAD -> ")
        .or_else(|| reference.strip_prefix("tag: "))
        .unwrap_or(reference)
}
fn short(reference: &str) -> String {
    let id = identity(reference);
    let name = id
        .strip_prefix("refs/heads/")
        .or_else(|| id.strip_prefix("refs/remotes/"))
        .or_else(|| id.strip_prefix("refs/tags/"))
        .unwrap_or(id);
    if reference.starts_with("HEAD -> ") {
        format!("HEAD -> {name}")
    } else if reference.starts_with("tag: ") {
        format!("tag: {name}")
    } else {
        name.into()
    }
}

pub fn build(nodes: &[CommitNode], context: &Context) -> Vec<CommitHistoryRow> {
    let mut colors = std::collections::HashMap::new();
    if valid_ref(&context.current) {
        colors.insert(context.current.as_str(), Color::Current);
    }
    if valid_ref(&context.upstream) {
        colors.insert(context.upstream.as_str(), Color::Remote);
    }
    if let Some(base) = &context.base
        && base != &context.current
        && base != &context.upstream
        && valid_ref(base)
    {
        colors.insert(base.as_str(), Color::Base);
    }
    let items: Vec<_> = nodes
        .iter()
        .map(|node| git_history_graph::Commit {
            id: node.hash.clone(),
            parent_ids: node.parents.clone(),
            head: node.hash == context.head,
            color: node
                .refs
                .iter()
                .find_map(|r| colors.get(identity(r)).copied()),
        })
        .collect();
    nodes
        .iter()
        .cloned()
        .zip(git_history_graph::build(&items))
        .map(|(mut node, graph)| {
            node.refs = node.refs.iter().map(|r| short(r)).collect();
            CommitHistoryRow { node, graph }
        })
        .collect()
}
