//! Pure NUL-delimited Git numstat parser shared by application and standalone UI tests.
use std::collections::HashMap;
pub type NumstatMap = HashMap<String, (Option<u32>, Option<u32>)>;

pub(crate) fn parse_numstat_paths<'a>(
    bytes: &'a [u8],
    project_path: impl Fn(&'a str) -> Option<&'a str>,
) -> NumstatMap {
    let mut map = NumstatMap::new();
    let mut records = bytes.split(|&b| b == 0);
    while let Some(rec) = records.next() {
        if rec.is_empty() {
            continue;
        }
        let Ok(rec_str) = std::str::from_utf8(rec) else {
            continue;
        };
        let mut parts = rec_str.splitn(3, '\t');
        let Some(added_raw) = parts.next() else {
            continue;
        };
        let Some(removed_raw) = parts.next() else {
            continue;
        };
        let Some(path_part) = parts.next() else {
            continue;
        };
        let added = if added_raw == "-" {
            None
        } else {
            added_raw.parse::<u32>().ok()
        };
        let removed = if removed_raw == "-" {
            None
        } else {
            removed_raw.parse::<u32>().ok()
        };
        let repo_path = if path_part.is_empty() {
            // Rename/copy in `-z` mode: `<added>\t<removed>\t\0<old_path>\0<new_path>\0`
            let _old = records.next();
            let Some(new_bytes) = records.next() else {
                break;
            };
            let Ok(new_str) = std::str::from_utf8(new_bytes) else {
                continue;
            };
            new_str
        } else {
            path_part
        };
        if let Some(rel) = project_path(repo_path) {
            map.insert(rel.to_owned(), (added, removed));
        }
    }
    map
}
