//! Machine paths and values written as placeholders, so one recording answers in any copy of a
//! project (FS-PACK-37) and on any machine (the record mode of a host, 10-packs.md FS-PACK-37's
//! reading of 2026-12-18).

use std::path::Path;

use crate::ToolCall;

/// The machine paths a portable call names by placeholder: the project's root (`{root}`), the work
/// folder (`{work}`) and the person's cache (`{cache}`); for a recording made on a machine, also
/// that machine's values (`{home}`, `{settings}`, `{machine:<target>.<field>}`, `{env:<NAME>}`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Places {
    /// `(placeholder, path)`, the longest path first, so a path inside another is named by its own
    /// placeholder.
    places: Vec<(String, String)>,
}

impl Places {
    /// The placeholder of the project's root.
    pub const ROOT: &'static str = "{root}";
    /// The placeholder of the work folder.
    pub const WORK: &'static str = "{work}";
    /// The placeholder of the person's cache.
    pub const CACHE: &'static str = "{cache}";

    /// The same places with `placeholder` standing for `path`.
    #[must_use]
    pub fn with(self, placeholder: impl Into<String>, path: &Path) -> Self {
        let path = path.to_string_lossy().trim_end_matches('/').to_owned();
        self.with_value(placeholder, &path)
    }

    /// The same places with `placeholder` standing for the text `value` (a machine's value, such
    /// as a simulator's name). An empty value stands for nothing.
    #[must_use]
    pub fn with_value(mut self, placeholder: impl Into<String>, value: &str) -> Self {
        let placeholder = placeholder.into();
        self.places.retain(|(p, _)| *p != placeholder);
        if !value.is_empty() {
            self.places.push((placeholder, value.to_owned()));
            self.places
                .sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(&b.0)));
        }
        self
    }

    /// These places and `other`'s; where both name a placeholder, `other`'s value wins.
    #[must_use]
    pub fn merged(&self, other: &Self) -> Self {
        other
            .places
            .iter()
            .fold(self.clone(), |acc, (name, value)| {
                acc.with_value(name.clone(), value)
            })
    }

    /// Whether no placeholder is known.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.places.is_empty()
    }

    /// The placeholders known, each with its value.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.places.iter().map(|(n, v)| (n.as_str(), v.as_str()))
    }

    /// `text` with every place's path written as its placeholder. A path is replaced only where it
    /// ends at a path boundary, so `/p/root` is not found in `/p/rooted`.
    #[must_use]
    pub fn portable(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        'next: while let Some(c) = rest.chars().next() {
            for (name, path) in &self.places {
                if let Some(after) = rest.strip_prefix(path.as_str())
                    && after
                        .chars()
                        .next()
                        .is_none_or(|n| !(n.is_alphanumeric() || matches!(n, '_' | '-' | '.')))
                {
                    out.push_str(name.as_str());
                    rest = after;
                    continue 'next;
                }
            }
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
        out
    }

    /// `text` with every placeholder written as its path.
    #[must_use]
    pub fn expand(&self, text: &str) -> String {
        self.places.iter().fold(text.to_owned(), |t, (name, path)| {
            t.replace(name.as_str(), path)
        })
    }

    /// The portable form of `call`: its program, arguments, folder and environment. The call
    /// carries these places, so a runner of real programs writes them back as paths before
    /// starting it.
    #[must_use]
    pub fn portable_call(&self, call: &ToolCall) -> ToolCall {
        let mut out = map_call(call, |t| self.portable(t));
        out.places = Placed(call.places.0.merged(self));
        out
    }

    /// `call` with its placeholders written as paths.
    #[must_use]
    pub fn expand_call(&self, call: &ToolCall) -> ToolCall {
        map_call(call, |t| self.expand(t))
    }
}

/// `call` with `f` applied to its program, arguments, folder and environment values.
fn map_call(call: &ToolCall, f: impl Fn(&str) -> String) -> ToolCall {
    ToolCall {
        program: f(&call.program),
        args: call.args.iter().map(|a| f(a)).collect(),
        cwd: f(&call.cwd),
        env: call.env.iter().map(|(k, v)| (k.clone(), f(v))).collect(),
        secrets: call.secrets.clone(),
        places: call.places.clone(),
        timeout: call.timeout,
    }
}

/// The places a portable call was written with. Like a call's secrets, they are not serialized
/// and take no part in comparing calls: a recording holds the placeholders only.
#[derive(Debug, Clone, Default)]
pub struct Placed(pub Places);

impl PartialEq for Placed {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Placed {}

impl Places {
    /// The places `call` carries with it: those it was made portable with, if any.
    #[must_use]
    pub fn of_call(call: &ToolCall) -> &Self {
        &call.places.0
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::Places;

    #[test]
    fn the_longest_place_wins_and_boundaries_hold() {
        let p = Places::default()
            .with(Places::ROOT, Path::new("/p/app"))
            .with(Places::WORK, Path::new("/p/app/.sherpa/cache/build/ios"));
        assert_eq!(
            p.portable("/p/app/.sherpa/cache/build/ios/Info.plist /p/app/x /p/apple"),
            "{work}/Info.plist {root}/x /p/apple"
        );
        assert_eq!(
            p.expand("{work}/a {root}"),
            "/p/app/.sherpa/cache/build/ios/a /p/app"
        );
    }
}
