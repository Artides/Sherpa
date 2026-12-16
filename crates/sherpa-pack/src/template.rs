//! Templates: rendered strictly and purely, reading only their scope, the pack's filters and the pack's
//! own templates (FS-PACK-07, FS-PACK-11).

use std::collections::BTreeMap;
use std::sync::Arc;

use minijinja::syntax::SyntaxConfig;
use minijinja::value::{Serde, Value};
use minijinja::{AutoEscape, Environment, Error, ErrorKind, State, UndefinedBehavior};
use sherpa_base::{Diagnostic, RuleId, Span};
use sherpa_text::LineIndex;

use crate::spell::{self, Spellings};

/// The pack's templates and filters, ready to render.
pub struct Templates {
    env: Environment<'static>,
    sources: Arc<BTreeMap<String, String>>,
}

impl std::fmt::Debug for Templates {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Templates")
            .field("templates", &self.sources.keys().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

fn type_error(message: impl Into<String>) -> Error {
    Error::new(ErrorKind::InvalidOperation, message.into())
}

/// The alias → provider ID map and the ID of the file in the scope, for `native`.
fn modules_of(state: &State<'_, '_>) -> (String, BTreeMap<String, String>) {
    let Some(file) = state.lookup("file") else {
        return (String::new(), BTreeMap::new());
    };
    let own = file
        .get_attr("id")
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default();
    let mut modules = BTreeMap::new();
    if let Ok(requires) = file.get_attr("requires")
        && let Ok(items) = requires.try_iter()
    {
        for r in items {
            let alias = r
                .get_attr("alias")
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned));
            let ir = r
                .get_attr("ir")
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned));
            if let (Some(alias), Some(ir)) = (alias, ir) {
                modules.insert(alias, ir);
            }
        }
    }
    (own, modules)
}

fn add_filters(env: &mut Environment<'static>, spellings: &Arc<Spellings>) {
    env.add_filter("pascal", |t: &str| spell::pascal(t));
    env.add_filter("camel", |t: &str| spell::camel(t));
    env.add_filter("kebab", |t: &str| spell::kebab(t));
    env.add_filter("segments", |t: &str, sep: &str| spell::segments(t, sep));
    env.add_filter("xml", |t: &str| spell::xml(t));
    env.add_filter("regex_escape", |t: &str| regex::escape(t));
    env.add_filter("json", |v: Value| -> Result<String, Error> {
        let json = serde_json::to_value(&v).map_err(|e| type_error(e.to_string()))?;
        let bytes =
            sherpa_base::to_canonical_bytes(&json).map_err(|e| type_error(e.to_string()))?;
        String::from_utf8(bytes).map_err(|e| type_error(e.to_string()))
    });
    let s = Arc::clone(spellings);
    env.add_filter("escape", move |t: &str| s.escape(t));
    let s = Arc::clone(spellings);
    env.add_filter("literal", move |t: &str| s.literal(t));
    let s = Arc::clone(spellings);
    env.add_filter("placeholder", move |n: u64| s.placeholder(n));
    let s = Arc::clone(spellings);
    env.add_filter(
        "stable_id",
        move |v: Value, n: usize| -> Result<String, Error> {
            let json = serde_json::to_value(&v).map_err(|e| type_error(e.to_string()))?;
            Ok(s.stable_id(&json, n))
        },
    );
    let s = Arc::clone(spellings);
    env.add_filter(
        "native",
        move |state: &State<'_, '_>, t: &str| -> Result<String, Error> {
            let (own, modules) = modules_of(state);
            s.native(t, &own, &modules)
                .map_err(|e| type_error(e.to_string()))
        },
    );
}

/// What went wrong rendering, located in the template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderError {
    /// `pack/template-undefined`, `pack/template-type`, `pack/template-syntax` or
    /// `pack/template-output`.
    pub rule: &'static str,
    /// The template's name (a pack path, or `pack.yaml#<pointer>` for an inline template).
    pub template: String,
    /// Its line, from 1.
    pub line: Option<usize>,
    /// The expression's text, when known.
    pub expression: Option<String>,
    /// The library's own account.
    pub detail: String,
}

impl RenderError {
    /// The error as a diagnostic, at the template's file when it is a pack file.
    #[must_use]
    pub fn diagnostic(&self, source: Option<&str>) -> Diagnostic {
        let (file, pointer) = match self.template.split_once('#') {
            Some((f, p)) => (f.to_owned(), Some(p.to_owned())),
            None => (self.template.clone(), None),
        };
        let span = match (source, self.line) {
            (Some(text), Some(line)) if pointer.is_none() => {
                let index = LineIndex::new(text);
                let start = index.pos(line, 1);
                Some(Span { start, end: start })
            }
            _ => None,
        };
        let mut d = Diagnostic::error(RuleId::new(self.rule))
            .at(file, span)
            .with("template", self.template.clone());
        if let Some(p) = pointer {
            d = d.pointer(p);
        }
        if let Some(line) = self.line {
            d = d.with("line", line.to_string());
        }
        if let Some(e) = &self.expression {
            d = d.with("expression", e.clone());
        }
        d
    }
}

fn render_error(e: &Error, template: &str, source: Option<&str>) -> RenderError {
    let rule = match e.kind() {
        ErrorKind::UndefinedError => "pack/template-undefined",
        ErrorKind::SyntaxError | ErrorKind::TemplateNotFound | ErrorKind::UnknownFilter => {
            "pack/template-syntax"
        }
        _ => "pack/template-type",
    };
    let expression = match (e.range(), source) {
        (Some(r), Some(text)) => text.get(r).map(|s| s.trim().to_owned()),
        _ => None,
    };
    RenderError {
        rule,
        template: e.name().unwrap_or(template).to_owned(),
        line: e.line(),
        expression,
        detail: e.detail().unwrap_or_default().to_owned(),
    }
}

impl Templates {
    /// The environment of a pack whose template files are `sources` (pack path → text), with the
    /// filters `spellings` drives.
    ///
    /// # Errors
    ///
    /// Never in practice: the syntax configuration is fixed.
    pub fn new(sources: BTreeMap<String, String>, spellings: Spellings) -> Result<Self, Error> {
        let mut env = Environment::new();
        env.set_syntax(
            SyntaxConfig::builder()
                .trim_blocks(true)
                .lstrip_blocks(true)
                .keep_trailing_newline(true)
                .build()?,
        );
        env.set_undefined_behavior(UndefinedBehavior::Strict);
        env.set_auto_escape_callback(|_| AutoEscape::None);
        let sources = Arc::new(sources);
        let loaded = Arc::clone(&sources);
        env.set_loader(move |name| Ok(loaded.get(name).cloned()));
        add_filters(&mut env, &Arc::new(spellings));
        Ok(Self { env, sources })
    }

    /// The text of the template file `name`.
    #[must_use]
    pub fn source(&self, name: &str) -> Option<&str> {
        self.sources.get(name).map(String::as_str)
    }

    /// Parses the template file `name` (FS-PACK-03).
    ///
    /// # Errors
    ///
    /// Its syntax error, located.
    pub fn check_file(&self, name: &str) -> Result<(), RenderError> {
        self.env
            .get_template(name)
            .map(|_| ())
            .map_err(|e| render_error(&e, name, self.source(name)))
    }

    /// Parses the inline template `source` named `name`.
    ///
    /// # Errors
    ///
    /// Its syntax error, located.
    pub fn check_inline(&self, name: &str, source: &str) -> Result<(), RenderError> {
        self.env
            .template_from_named_str(name, source)
            .map(|_| ())
            .map_err(|e| render_error(&e, name, Some(source)))
    }

    /// Renders the template file `name` with `scope` (FS-PACK-07).
    ///
    /// # Errors
    ///
    /// A missing value, a filter on the wrong type, or a carriage return in the output.
    pub fn render_file(
        &self,
        name: &str,
        scope: &serde_json::Value,
    ) -> Result<String, RenderError> {
        let source = self.source(name);
        let out = self
            .env
            .get_template(name)
            .and_then(|t| t.render(Value::from(Serde(scope))))
            .map_err(|e| render_error(&e, name, source))?;
        checked_output(out, name)
    }

    /// Renders the inline template `source`, named `name`, with `scope`.
    ///
    /// # Errors
    ///
    /// As [`Templates::render_file`].
    pub fn render_inline(
        &self,
        name: &str,
        source: &str,
        scope: &serde_json::Value,
    ) -> Result<String, RenderError> {
        let out = self
            .env
            .template_from_named_str(name, source)
            .and_then(|t| t.render(Value::from(Serde(scope))))
            .map_err(|e| render_error(&e, name, Some(source)))?;
        checked_output(out, name)
    }
}

fn checked_output(out: String, name: &str) -> Result<String, RenderError> {
    if out.contains('\r') {
        return Err(RenderError {
            rule: "pack/template-output",
            template: name.to_owned(),
            line: None,
            expression: None,
            detail: "the output holds a carriage return".to_owned(),
        });
    }
    Ok(out)
}

/// The names a template includes, imports or extends, as written: each must be a template of the
/// same pack (FS-PACK-07).
#[must_use]
pub fn references(source: &str) -> Vec<String> {
    static PATTERN: std::sync::OnceLock<Option<regex::Regex>> = std::sync::OnceLock::new();
    let Some(re) = PATTERN
        .get_or_init(|| {
            regex::Regex::new(
                r#"\{%-?\s*(?:include|import|from|extends)\s+(?:"([^"]*)"|'([^']*)'|(\S+))"#,
            )
            .ok()
        })
        .as_ref()
    else {
        return Vec::new();
    };
    re.captures_iter(source)
        .filter_map(|c| c.get(1).or_else(|| c.get(2)).or_else(|| c.get(3)))
        .map(|m| m.as_str().to_owned())
        .collect()
}
