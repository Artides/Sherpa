//! Machine paths written as placeholders, so one recording answers in any copy of a project
//! (FS-PACK-37).

use std::path::Path;

use crate::ToolCall;

/// The machine paths a portable call names by placeholder: the project's root (`{root}`), the work
/// folder (`{work}`) and the person's cache (`{cache}`).
#[derive(Debug, Clone, Default)]
pub struct Places {
    /// `(placeholder, path)`, the longest path first, so a path inside another is named by its own
    /// placeholder.
    places: Vec<(&'static str, String)>,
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
    pub fn with(mut self, placeholder: &'static str, path: &Path) -> Self {
        let path = path.to_string_lossy().trim_end_matches('/').to_owned();
        self.places.retain(|(p, _)| *p != placeholder);
        if !path.is_empty() {
            self.places.push((placeholder, path));
            self.places
                .sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(b.0)));
        }
        self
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
                    out.push_str(name);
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
        self.places
            .iter()
            .fold(text.to_owned(), |t, (name, path)| t.replace(name, path))
    }

    /// The portable form of `call`: its program, arguments, folder and environment.
    #[must_use]
    pub fn portable_call(&self, call: &ToolCall) -> ToolCall {
        self.map_call(call, |t| self.portable(t))
    }

    /// `call` with its placeholders written as paths.
    #[must_use]
    pub fn expand_call(&self, call: &ToolCall) -> ToolCall {
        self.map_call(call, |t| self.expand(t))
    }

    fn map_call(&self, call: &ToolCall, f: impl Fn(&str) -> String) -> ToolCall {
        let _ = self;
        ToolCall {
            program: f(&call.program),
            args: call.args.iter().map(|a| f(a)).collect(),
            cwd: f(&call.cwd),
            env: call.env.iter().map(|(k, v)| (k.clone(), f(v))).collect(),
            secrets: call.secrets.clone(),
            timeout: call.timeout,
        }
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
