//! Adapter from the scoped guest protocol to the shared graph geometry.
use super::History;
use crate::git_history_graph::Color;
pub use crate::git_history_graph::Row;

pub fn build(history: &History) -> Vec<Row> {
    let mut colors = std::collections::HashMap::new();
    for (reference, color) in [
        (&history.current_ref, Color::Current),
        (&history.remote_ref, Color::Remote),
        (&history.base_ref, Color::Base),
    ] {
        if let Some(reference) = reference {
            colors.insert(reference.id.as_str(), color);
        }
    }
    let items: Vec<_> = history
        .items
        .iter()
        .map(|item| crate::git_history_graph::Commit {
            id: item.id.clone(),
            parent_ids: item.parent_ids.clone(),
            color: item
                .references
                .iter()
                .find_map(|r| colors.get(r.id.as_str()).copied()),
            head: history
                .current_ref
                .as_ref()
                .is_some_and(|r| r.revision == item.id),
        })
        .collect();
    crate::git_history_graph::build(&items)
}
