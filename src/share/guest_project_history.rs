//! Shared project history: metadata only, through the same hardened Git runner.
use super::*;

fn oid(value: &str) -> bool {
    matches!(value.len(), 40 | 64) && value.bytes().all(|b| b.is_ascii_hexdigit())
}

fn valid_ref(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 200
        && !value.starts_with('-')
        && !value
            .chars()
            .any(|c| c.is_whitespace() || "\0~^:?*[\\".contains(c))
}

fn capture(git: &mut dyn GitRun, prefix: &[String], tail: &[&str]) -> Result<String> {
    let mut args = prefix.to_vec();
    args.extend(tail.iter().map(|s| s.to_string()));
    let out = git.run(&borrow(&args), None)?;
    if out.truncated {
        return Err("Incomplete shared Git history.".into());
    }
    String::from_utf8(out.bytes).map_err(|_| "Unsupported Git history encoding.".into())
}

fn reference(id: &str, revision: &str) -> Value {
    let (name, category) = if let Some(name) = id.strip_prefix("refs/heads/") {
        (name, "branches")
    } else if let Some(name) = id.strip_prefix("refs/remotes/") {
        (name, "remote branches")
    } else if let Some(name) = id.strip_prefix("refs/tags/") {
        (name, "tags")
    } else {
        (&revision[..7], "commits")
    };
    json!({"id":id,"name":name,"revision":revision,"category":category})
}

fn commit(git: &mut dyn GitRun, prefix: &[String], name: &str) -> Result<Option<String>> {
    let value = capture(
        git,
        prefix,
        &["rev-parse", "--revs-only", &format!("{name}^{{commit}}")],
    )?;
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    if !oid(value) {
        return Err("Invalid shared Git revision.".into());
    }
    Ok(Some(value.to_string()))
}

pub(super) fn load(
    git: &mut dyn GitRun,
    prefix: &[String],
    root: &Path,
    shared_roots: &[PathBuf],
    req: &Value,
) -> Result<Value> {
    let limit = match req.get("limit") {
        None => 50,
        Some(n) => n
            .as_u64()
            .filter(|n| (1..=200).contains(n))
            .ok_or("Invalid history limit.")?,
    };
    let base = match req.get("base") {
        None | Some(Value::Null) => None,
        Some(Value::String(name)) if valid_ref(name) => Some(name.as_str()),
        _ => return Err("Invalid history base.".into()),
    };
    // Validate the shared folder's repository boundary even for an unborn branch.
    let project = project_prefix(git, prefix).map_err(|e| bounded_err(root, &e))?;
    let head = commit(git, prefix, "HEAD").map_err(|e| bounded_err(root, &e))?;
    let Some(head) = head else {
        return Ok(json!({"items":[],"hasMore":false,"limit":limit}));
    };
    let branch = capture(git, prefix, &["symbolic-ref", "--quiet", "HEAD"]).unwrap_or_default();
    let branch = branch.trim();
    let current = if branch.starts_with("refs/heads/") && valid_ref(branch) {
        reference(branch, &head)
    } else {
        reference(&head, &head)
    };
    let mut remote = None;
    if current["category"] == "branches" {
        let upstream = capture(
            git,
            prefix,
            &["for-each-ref", "--format=%(upstream)", branch],
        )
        .map_err(|e| bounded_err(root, &e))?;
        let upstream = upstream.trim();
        if upstream.starts_with("refs/remotes/")
            && valid_ref(upstream)
            && let Some(id) = commit(git, prefix, upstream).map_err(|e| bounded_err(root, &e))?
        {
            remote = Some(reference(upstream, &id));
        }
    }
    let mut base_ref = None;
    if let Some(base) = base {
        let name = format!("refs/remotes/{base}");
        if let Some(id) = commit(git, prefix, &name).map_err(|e| bounded_err(root, &e))?
            && remote.as_ref().is_none_or(|r| r["id"] != name)
        {
            base_ref = Some(reference(&name, &id));
        }
    }
    let mut merge_base = None;
    if let Some(remote) = &remote
        && let Some(id) = remote["revision"].as_str()
        && id != head
    {
        // Unrelated histories have no merge base, which is not a history failure.
        if let Ok(raw) = capture(git, prefix, &["merge-base", &head, id])
            && oid(raw.trim())
        {
            merge_base = Some(raw.trim().to_string());
        }
    }
    let count = format!("-n{}", limit + 1);
    let mut args = vec![
        "log",
        "--no-show-signature",
        "--no-notes",
        "--no-color",
        "--no-ext-diff",
        "--no-textconv",
        "-z",
        "--topo-order",
        "--decorate=full",
        &count,
        "--format=%H%n%aN%n%at%n%P%n%(decorate:prefix=,suffix=,separator=%x1f)%n%D%n%B",
        &head,
    ];
    // Git runs in the shared directory: literal `.` is this project, never its siblings.
    if !project.is_empty() {
        args.extend(["--", "."]);
    }
    let raw = capture(git, prefix, &args).map_err(|e| bounded_err(root, &e))?;
    let mut page = parse(&raw, shared_roots, limit as usize)?;
    page["currentRef"] = current;
    if let Some(value) = remote {
        page["remoteRef"] = value;
    }
    if let Some(value) = base_ref {
        page["baseRef"] = value;
    }
    if let Some(value) = merge_base {
        page["mergeBase"] = json!(value);
    }
    Ok(page)
}

fn parse(raw: &str, shared_roots: &[PathBuf], limit: usize) -> Result<Value> {
    if !raw.is_empty() && !raw.ends_with('\0') {
        return Err("Incomplete shared history records.".into());
    }
    static EMAIL: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"[\w.+-]+@[\w-]+(?:\.[\w-]+)+").unwrap());
    let names: Vec<_> = shared_roots.iter().map(|p| p.to_string_lossy()).collect();
    let roots: Vec<_> = names.iter().map(|p| p.as_ref()).collect();
    let clean = |text: &str, max| {
        EMAIL
            .replace_all(&guest_text::guest_text(text, &roots, max), "…")
            .into_owned()
    };
    let mut items = Vec::new();
    for record in raw.split_terminator('\0') {
        let fields: Vec<_> = record.trim_start_matches('\n').splitn(7, '\n').collect();
        let [id, author, time, parents, decorated, legacy, message] = fields.as_slice() else {
            return Err("Incomplete shared history record.".into());
        };
        if !oid(id) || parents.split_whitespace().any(|p| !oid(p)) {
            return Err("Invalid shared history commit.".into());
        }
        let time = time
            .parse::<i64>()
            .ok()
            .and_then(|n| n.checked_mul(1000))
            .ok_or("Invalid shared history timestamp.")?;
        let (decorations, separator) = if decorated.starts_with("%(decorate:") {
            (*legacy, ',')
        } else {
            (*decorated, '\x1f')
        };
        let mut refs: Vec<_> = decorations
            .split(separator)
            .filter_map(|r| {
                let r = r
                    .trim()
                    .trim_start_matches("HEAD -> ")
                    .trim_start_matches("tag: ");
                if !r.starts_with("refs/")
                    || !valid_ref(r)
                    || r.starts_with("refs/remotes/") && r.ends_with("/HEAD")
                {
                    return None;
                }
                let value = reference(r, id);
                (value["category"] != "commits").then_some(value)
            })
            .take(50)
            .collect();
        refs.sort_by_key(|r| {
            (
                match r["category"].as_str() {
                    Some("branches") => 0,
                    Some("remote branches") => 1,
                    _ => 2,
                },
                r["name"].as_str().unwrap_or("").to_string(),
            )
        });
        let message = message.trim_end_matches('\n');
        items.push(
            json!({"id":id,"displayId":&id[..7],"author":clean(author,200),
            "parentIds":parents.split_whitespace().take(16).collect::<Vec<_>>(),
            "timestamp":time,"subject":clean(message.lines().next().unwrap_or("").trim(),1000),
            "message":clean(message,20000),"references":refs}),
        );
        if items.len() > limit {
            break;
        }
    }
    let more = items.len() > limit;
    items.truncate(limit);
    Ok(json!({"items":items,"hasMore":more,"limit":limit}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guest_project_history_rejects_incomplete_or_invalid_records() {
        let hash = "a1".repeat(20);
        let record = format!("{hash}\nAuthor\n1\n\n\n\nMessage\0");
        assert_eq!(
            parse(&record, &[], 50).unwrap()["items"][0]["timestamp"],
            1000
        );
        for bad in [
            record.trim_end_matches('\0').to_string(),
            record.replace(&hash, "HEAD"),
            record.replace("\n1\n", "\n9223372036854775807\n"),
            format!("{hash}\nAuthor\n1\ninvalid-parent\n\n\nMessage\0"),
        ] {
            assert!(parse(&bad, &[], 50).is_err());
        }
    }

    #[test]
    fn guest_project_history_masks_host_paths_and_message_emails() {
        let hash = "b2".repeat(20);
        let root = PathBuf::from("/synthetic/host/private");
        let record = format!(
            "{hash}\nName <author@example.invalid>\n1\n\n\n\nRead /synthetic/host/private/file for name@example.invalid\0"
        );
        let result = parse(&record, &[root], 50).unwrap().to_string();
        assert!(!result.contains("/synthetic/host/private"));
        assert!(!result.contains("@example.invalid"));
    }
}
