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

/// A named ref retains its identity independently of its abbreviated label.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Badge {
    pub id: String,
    pub name: String,
    pub category: &'static str,
    pub color: Option<Color>,
}
impl Badge {
    pub fn tooltip(&self) -> String {
        format!("{} ({})", self.name, self.category)
    }
}

pub fn badges(refs: &[String], context: &Context) -> Vec<Badge> {
    let all: Vec<_> = refs
        .iter()
        .filter_map(|reference| {
            let id = identity(reference);
            let (name, category) = if let Some(name) = id.strip_prefix("refs/heads/") {
                (name, "branches")
            } else if let Some(name) = id.strip_prefix("refs/remotes/") {
                (name, "remote branches")
            } else {
                let name = id.strip_prefix("refs/tags/")?;
                (name, "tags")
            };
            let color = if id == context.current {
                Some(Color::Current)
            } else if id == context.upstream {
                Some(Color::Remote)
            } else if context.base.as_deref() == Some(id) {
                Some(Color::Base)
            } else {
                None
            };
            Some(Badge {
                id: id.into(),
                name: name.into(),
                category,
                color,
            })
        })
        .collect();
    // Vue keeps ambiguous nested remote names, multiple remote matches and the
    // comparison base. Only one unambiguous tracking alias is redundant.
    all.iter()
        .filter(|badge| {
            if badge.category != "remote branches" || context.base.as_deref() == Some(&badge.id) {
                return true;
            }
            let parts: Vec<_> = badge.name.split('/').collect();
            if parts.len() != 2 || parts.iter().any(|p| p.is_empty()) {
                return true;
            }
            if !all
                .iter()
                .any(|local| local.category == "branches" && local.name == parts[1])
            {
                return true;
            }
            all.iter()
                .filter(|remote| {
                    remote.category == "remote branches"
                        && remote.name.split('/').count() == 2
                        && remote
                            .name
                            .split_once('/')
                            .is_some_and(|(r, branch)| !r.is_empty() && branch == parts[1])
                })
                .count()
                != 1
        })
        .cloned()
        .collect()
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
            let badges = badges(&node.refs, context);
            node.refs = node.refs.iter().map(|r| short(r)).collect();
            CommitHistoryRow {
                node,
                graph,
                badges,
            }
        })
        .collect()
}

/// Vue resolveCompareBase order: remote HEAD, main, master, then upstream.
/// Reads local refs only; never fetches or changes repository configuration.
pub fn resolve_base(
    current: &str,
    upstream: &str,
    mut run: impl FnMut(&[&str]) -> Result<String, String>,
) -> Option<String> {
    let configured = current
        .strip_prefix("refs/heads/")
        .and_then(|branch| run(&["config", "--get", &format!("branch.{branch}.remote")]).ok())
        .unwrap_or_default();
    let configured = configured.trim();
    let remote = if configured != "." && valid_name(configured) {
        configured
    } else {
        "origin"
    };
    let symbolic = run(&[
        "symbolic-ref",
        "--quiet",
        &format!("refs/remotes/{remote}/HEAD"),
    ])
    .unwrap_or_default();
    let mut candidates = Vec::new();
    if let Some(name) = symbolic.trim().strip_prefix("refs/remotes/")
        && valid_name(name)
    {
        candidates.push(format!("refs/remotes/{name}"));
    }
    candidates.push(format!("refs/remotes/{remote}/main"));
    candidates.push(format!("refs/remotes/{remote}/master"));
    if valid_ref(upstream) {
        candidates.push(upstream.to_owned());
    }
    candidates.into_iter().find(|candidate| {
        run(&[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{candidate}^{{commit}}"),
        ])
        .is_ok_and(|s| {
            let id = s.trim();
            matches!(id.len(), 40 | 64) && id.bytes().all(|b| b.is_ascii_hexdigit())
        })
    })
}
fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 200
        && !name.starts_with('-')
        && !name.contains(['\0', '~', '^', ':', '?', '*', '[', '\\'])
        && !name.chars().any(char::is_whitespace)
}

/// The same resolution for a POSIX SSH session (variables are always quoted).
pub const RESOLVE_BASE_SH: &str = r#"
valid_name() {
    [ -n "$1" ] && [ "${#1}" -le 200 ] || return 1
    case "$1" in -*|*[[:space:]]*|*'~'*|*'^'*|*':'*|*'?'*|*'*'*|*'['*|*'\'*) return 1;; esac
    return 0
}
remote=
case "$current" in refs/heads/*) remote=$(git config --get "branch.${current#refs/heads/}.remote") || remote=;; esac
if [ "$remote" = . ] || ! valid_name "$remote"; then remote=origin; fi
symbolic=$(git symbolic-ref --quiet "refs/remotes/$remote/HEAD") || symbolic=
base=
set --
case "$symbolic" in refs/remotes/*) if valid_name "${symbolic#refs/remotes/}"; then set -- "$symbolic"; fi;; esac
set -- "$@" "refs/remotes/$remote/main" "refs/remotes/$remote/master"
if [ -n "$upstream" ]; then set -- "$@" "$upstream"; fi
for candidate do
    if git rev-parse --verify --quiet "$candidate^{commit}" >/dev/null; then base=$candidate; break; fi
done
"#;
