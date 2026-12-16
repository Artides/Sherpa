//! Spellings a pack's data drives: names, escapes, literals and types (FS-PACK-11, FS-PACK-12). Each
//! is a plain function of its input and the pack's data; none knows a language.

use std::collections::BTreeMap;

use serde::Serialize;
use sherpa_base::{Hashed, hash_of};
use sherpa_expr::{TypeExpr, TypeName, TypePlace};

use crate::model::{Manifest, Quoting, Types};

/// The parts of a text split at every character that is not an ASCII letter or digit.
fn parts(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|p| !p.is_empty())
}

fn upper_first(part: &str) -> String {
    let mut chars = part.chars();
    chars.next().map_or_else(String::new, |c| {
        c.to_ascii_uppercase().to_string() + chars.as_str()
    })
}

/// `lend.loan-store` → `LendLoanStore`, `saveTapped` → `SaveTapped`.
#[must_use]
pub fn pascal(text: &str) -> String {
    parts(text).map(upper_first).collect()
}

/// `pascal` with its first letter lower-cased.
#[must_use]
pub fn camel(text: &str) -> String {
    let p = pascal(text);
    let mut chars = p.chars();
    chars.next().map_or_else(String::new, |c| {
        c.to_ascii_lowercase().to_string() + chars.as_str()
    })
}

/// Each run of characters that are not ASCII letters or digits replaced by `-`, lower-cased.
#[must_use]
pub fn kebab(text: &str) -> String {
    parts(text)
        .map(str::to_ascii_lowercase)
        .collect::<Vec<_>>()
        .join("-")
}

/// Each dot-separated segment with its non-alphanumerics removed and lower-cased, joined by `sep`.
#[must_use]
pub fn segments(text: &str, sep: &str) -> String {
    text.split('.')
        .map(|s| {
            s.chars()
                .filter(char::is_ascii_alphanumeric)
                .collect::<String>()
                .to_ascii_lowercase()
        })
        .collect::<Vec<_>>()
        .join(sep)
}

/// `{name}` in `form` replaced by `value`.
fn fill(form: &str, name: &str, value: &str) -> String {
    form.replace(&format!("{{{name}}}"), value)
}

/// The pack data the spellings read.
#[derive(Debug, Clone)]
pub struct Spellings {
    target: String,
    reserved: Vec<String>,
    escape: String,
    quoting: Quoting,
    placeholder: String,
    types: Types,
}

/// Why a type cannot be spelled.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SpellError {
    /// It is not a type expression.
    #[error("`{0}` is not a type of the IR")]
    Type(String),
    /// The pack has no spelling for this form (`pack/type-missing`).
    #[error("the pack spells no `{0}`")]
    Missing(&'static str),
    /// A named type's alias is not a requirement of the file.
    #[error("`{0}` is not an alias of the file")]
    Alias(String),
}

impl Spellings {
    /// The spellings of `manifest`.
    #[must_use]
    pub fn new(manifest: &Manifest) -> Self {
        Self {
            target: manifest.target.clone(),
            reserved: manifest.reserved.clone(),
            escape: manifest.escape.clone(),
            quoting: manifest.quoting.clone(),
            placeholder: manifest.placeholder.clone(),
            types: manifest.types.clone(),
        }
    }

    /// The text in the escape form when it is a reserved word, else the text.
    #[must_use]
    pub fn escape(&self, text: &str) -> String {
        if self.reserved.iter().any(|r| r == text) {
            fill(&self.escape, "0", text)
        } else {
            text.to_owned()
        }
    }

    /// The text as a string literal of the target.
    #[must_use]
    pub fn literal(&self, text: &str) -> String {
        let mut out = self.quoting.open.clone();
        for c in text.chars() {
            let mut buf = [0u8; 4];
            let key: &str = c.encode_utf8(&mut buf);
            match self.quoting.escapes.get(key) {
                Some(escaped) => out.push_str(escaped),
                None => out.push(c),
            }
        }
        out.push_str(&self.quoting.close);
        out
    }

    /// The placeholder of argument `n` of a text.
    #[must_use]
    pub fn placeholder(&self, n: u64) -> String {
        fill(&self.placeholder, "n", &n.to_string())
    }

    /// The first `n` hexadecimal digits, upper-cased, of the value hash of `value` and the target.
    #[must_use]
    pub fn stable_id(&self, value: &serde_json::Value, n: usize) -> String {
        #[derive(Serialize)]
        struct Input<'a> {
            value: &'a serde_json::Value,
            target: &'a str,
        }
        impl Hashed for Input<'_> {
            const PURPOSE: &'static str = "pack-id/1";
        }
        let hex = hash_of(&Input {
            value,
            target: &self.target,
        })
        .map_or_else(|_| String::new(), |h| h.short(64));
        hex.chars().take(n).collect::<String>().to_ascii_uppercase()
    }

    /// The type `text` spelled by the pack. `modules` maps a requirement's alias to its provider's
    /// IR ID; `own` is the ID of the file the type is written in.
    ///
    /// # Errors
    ///
    /// [`SpellError`] when the text is no type, an alias is unknown or a form has no spelling.
    pub fn native(
        &self,
        text: &str,
        own: &str,
        modules: &BTreeMap<String, String>,
    ) -> Result<String, SpellError> {
        let ty =
            TypeExpr::parse(text, TypePlace::Output).map_err(|_| SpellError::Type(text.into()))?;
        self.spell(&ty, own, modules)
    }

    fn form(&self, name: &'static str) -> Result<&str, SpellError> {
        let t = &self.types;
        let found = match name {
            "string" => &t.string,
            "int" => &t.int,
            "double" => &t.double,
            "bool" => &t.bool,
            "bytes" => &t.bytes,
            "timestamp" => &t.timestamp,
            "duration" => &t.duration,
            "unit" => &t.unit,
            "list" => &t.list,
            "optional" => &t.optional,
            "map" => &t.map,
            _ => &None,
        };
        found.as_deref().ok_or(SpellError::Missing(name))
    }

    fn spell(
        &self,
        ty: &TypeExpr,
        own: &str,
        modules: &BTreeMap<String, String>,
    ) -> Result<String, SpellError> {
        Ok(match ty {
            TypeExpr::Primitive(p) => self.form(p.name())?.to_owned(),
            TypeExpr::Unit => self.form("unit")?.to_owned(),
            TypeExpr::List(item) => fill(self.form("list")?, "0", &self.spell(item, own, modules)?),
            TypeExpr::Optional(item) => fill(
                self.form("optional")?,
                "0",
                &self.spell(item, own, modules)?,
            ),
            TypeExpr::Map(k, v) => {
                let form = fill(self.form("map")?, "0", &self.spell(k, own, modules)?);
                fill(&form, "1", &self.spell(v, own, modules)?)
            }
            TypeExpr::Named(TypeName { alias, name }) => {
                let module = match alias {
                    Some(a) => modules.get(a).ok_or_else(|| SpellError::Alias(a.clone()))?,
                    None => own,
                };
                let form = self.types.named.as_deref().unwrap_or("{Name}");
                fill(
                    &fill(form, "Name", &pascal(name)),
                    "Module",
                    &pascal(module),
                )
            }
        })
    }
}

/// The type forms a manifest must spell (FS-PACK-12).
pub const TYPE_FORMS: [&str; 11] = [
    "string",
    "int",
    "double",
    "bool",
    "bytes",
    "timestamp",
    "duration",
    "unit",
    "list",
    "optional",
    "map",
];

/// The forms `types` lacks, in the order of [`TYPE_FORMS`].
#[must_use]
pub fn missing_forms(types: &Types) -> Vec<&'static str> {
    let spellings = Spellings {
        target: String::new(),
        reserved: Vec::new(),
        escape: String::new(),
        quoting: Quoting {
            open: String::new(),
            close: String::new(),
            escapes: BTreeMap::new(),
        },
        placeholder: String::new(),
        types: types.clone(),
    };
    TYPE_FORMS
        .into_iter()
        .filter(|f| spellings.form(f).is_err())
        .collect()
}

/// The text with `&`, `<`, `>`, `"` and `'` escaped as XML entities.
#[must_use]
pub fn xml(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}
