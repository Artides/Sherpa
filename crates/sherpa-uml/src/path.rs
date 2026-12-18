//! ID paths (FS-UML-03): an element's path in its file with every list position replaced by the
//! item's ID, or by the key the IR declares for an item with no ID. Source references keep JSON
//! Pointers for spans; node and member IDs use ID paths, so they survive unrelated edits.

use serde_json::Value;

/// One token of a JSON Pointer, unescaped (RFC 6901).
fn unescape(token: &str) -> String {
    token.replace("~1", "/").replace("~0", "~")
}

/// One token of a path, escaped (RFC 6901).
#[must_use]
pub fn escape(token: &str) -> String {
    token.replace('~', "~0").replace('/', "~1")
}

/// The tokens of a pointer or an ID path, unescaped; the empty path has none.
fn tokens(path: &str) -> Vec<String> {
    path.strip_prefix('/')
        .map_or_default(|rest| rest.split('/').map(unescape).collect())
}

fn text<'v>(value: &'v Value, key: &str) -> Option<&'v str> {
    value.get(key).and_then(Value::as_str)
}

fn joined(value: &Value, key: &str) -> Option<String> {
    let items = value.get(key)?.as_array()?;
    let words: Option<Vec<&str>> = items.iter().map(Value::as_str).collect();
    Some(words?.join(","))
}

/// The key of a list item, and the tag of an externally tagged item whose inner value holds the ID
/// (`{entity: {id: Loan}}`, `{call: {id: storeIt}}`): that tag is not part of the ID path.
#[must_use]
pub fn item_key(item: &Value) -> Option<(String, Option<String>)> {
    match item {
        Value::String(s) => Some((s.clone(), None)),
        Value::Object(map) => {
            if let Some(id) = text(item, "id") {
                return Some((id.to_owned(), None));
            }
            if map.len() == 1
                && let Some((tag, inner)) = map.iter().next()
            {
                if let Some(id) = text(inner, "id") {
                    return Some((id.to_owned(), Some(tag.clone())));
                }
                if let Some(s) = inner.as_str() {
                    return Some((format!("{tag}:{s}"), None));
                }
                if let Some(u) = text(inner, "useCase") {
                    return Some((format!("{tag}:{u}"), None));
                }
            }
            // The keys the IR declares for items with no ID: a requirement's alias, an ignored
            // pair's states and events, a raised error, a capability, a data use, a ladder rung,
            // an origin's citation.
            if let Some(alias) = text(item, "as") {
                return Some((alias.to_owned(), None));
            }
            if let (Some(states), Some(events)) = (joined(item, "states"), joined(item, "events")) {
                return Some((format!("{states}:{events}"), None));
            }
            for key in [
                "error",
                "capability",
                "kind",
                "element",
                "rung",
                "brief",
                "decision",
                "rule",
            ] {
                if let Some(k) = text(item, key) {
                    return Some((k.to_owned(), None));
                }
            }
            None
        }
        _ => None,
    }
}

/// The ID path of `pointer` in `data`. A list token that is not a position is taken as an item key
/// already, so an ID path maps to itself. Items with neither an ID nor a declared key keep their
/// position (the IR has no such element that a diagram draws as a node).
#[must_use]
pub fn id_path(data: &Value, pointer: &str) -> String {
    let mut out = String::new();
    let mut cur = Some(data);
    let mut skip: Option<String> = None;
    for token in tokens(pointer) {
        if skip.take().as_deref() == Some(token.as_str()) {
            cur = cur.and_then(|v| v.get(&token));
            continue;
        }
        match cur {
            Some(Value::Array(items)) => {
                let item = token
                    .parse::<usize>()
                    .ok()
                    .and_then(|i| items.get(i))
                    .or_else(|| {
                        items
                            .iter()
                            .find(|it| item_key(it).is_some_and(|(k, _)| k == token))
                    });
                if let Some((it, (key, tag))) = item.and_then(|it| item_key(it).map(|k| (it, k))) {
                    out.push('/');
                    out.push_str(&escape(&key));
                    skip = tag;
                    cur = Some(it);
                } else {
                    out.push('/');
                    out.push_str(&escape(&token));
                    cur = item;
                }
            }
            Some(v) => {
                out.push('/');
                out.push_str(&escape(&token));
                cur = v.get(&token);
            }
            None => {
                out.push('/');
                out.push_str(&escape(&token));
            }
        }
    }
    out
}

/// The JSON Pointer of the element at `path` (an ID path, or a pointer) in `data`, when it exists.
#[must_use]
pub fn pointer_of(data: &Value, path: &str) -> Option<String> {
    let mut out = String::new();
    let mut cur = data;
    let mut skip: Option<String> = None;
    for token in tokens(path) {
        if let Some(tag) = skip.take()
            && tag != token
        {
            out.push('/');
            out.push_str(&escape(&tag));
            cur = cur.get(&tag)?;
        }
        match cur {
            Value::Array(items) => {
                let (i, item, tag) = items.iter().enumerate().find_map(|(i, it)| {
                    let (key, tag) = item_key(it)?;
                    (key == token).then_some((i, it, tag))
                })?;
                out.push('/');
                out.push_str(&i.to_string());
                cur = item;
                skip = tag;
            }
            Value::Object(_) => {
                out.push('/');
                out.push_str(&escape(&token));
                cur = cur.get(&token)?;
            }
            _ => return None,
        }
    }
    if let Some(tag) = skip {
        out.push('/');
        out.push_str(&escape(&tag));
    }
    Some(out)
}

/// `path` relative to `base`, without a leading `/`; the whole path when it is not under `base`.
#[must_use]
pub fn relative<'p>(base: &str, path: &'p str) -> &'p str {
    path.strip_prefix(base)
        .and_then(|r| r.strip_prefix('/'))
        .unwrap_or_else(|| path.strip_prefix('/').unwrap_or(path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn data() -> Value {
        json!({
            "types": [
                {"entity": {"id": "Loan", "fields": [{"id": "thing"}, {"id": "friend"}]}},
            ],
            "requires": [{"ir": "lend.domain", "as": "domain"}],
            "ignored": [{"states": ["due"], "events": ["reachDue"], "rationale": "x"}],
            "from": ["lent", "due"],
        })
    }

    #[test]
    fn positions_become_ids() {
        let d = data();
        assert_eq!(id_path(&d, "/types/0/entity"), "/types/Loan");
        assert_eq!(
            id_path(&d, "/types/0/entity/fields/1"),
            "/types/Loan/fields/friend"
        );
        assert_eq!(id_path(&d, "/requires/0"), "/requires/domain");
        assert_eq!(id_path(&d, "/ignored/0"), "/ignored/due:reachDue");
        assert_eq!(id_path(&d, "/from/1"), "/from/due");
        assert_eq!(id_path(&d, ""), "");
    }

    #[test]
    fn id_paths_map_to_themselves_and_back() {
        let d = data();
        let p = "/types/0/entity/fields/1";
        let ip = id_path(&d, p);
        assert_eq!(id_path(&d, &ip), ip);
        assert_eq!(pointer_of(&d, &ip).as_deref(), Some(p));
        assert_eq!(
            pointer_of(&d, "/types/Loan").as_deref(),
            Some("/types/0/entity")
        );
        assert_eq!(pointer_of(&d, "/types/Nobody"), None);
    }
}
