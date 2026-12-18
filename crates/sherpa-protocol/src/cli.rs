//! The command line's grammar and usage text, derived from the method table (FS-PROTO-30 to
//! FS-PROTO-32): `sherpa <group> <verb-in-kebab-case> <operands> --<option> <value>`.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use serde_json::{Map, Value};

use crate::table::{self, METHODS, Method, Param, Ty, camel};

/// The options every command takes (FS-PROTO-31).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Globals {
    /// `--root <folder>`.
    pub root: Option<String>,
    /// `--json`.
    pub json: bool,
    /// `--now <time>`.
    pub now: Option<String>,
    /// `--flow <id>`.
    pub flow: Option<String>,
    /// `--allow-env`.
    pub allow_env: bool,
}

/// What a command line asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum Parsed {
    /// Run `method` with `params`.
    Call {
        /// The method.
        method: &'static Method,
        /// Its parameters, named as on the wire.
        params: Value,
        /// The global options.
        globals: Globals,
    },
    /// Print this help on standard output and exit 0.
    Help(String),
    /// Print the version and exit 0.
    Version,
    /// The words that remain after `serve`, for the CLI to read.
    Serve(Vec<String>),
    /// Print `why` and this usage on standard error and exit 2.
    Usage {
        /// What was wrong.
        why: String,
        /// The usage to print.
        usage: String,
    },
}

/// The method a command's words name, and how many words they took.
fn find(args: &[String]) -> Option<(&'static Method, usize)> {
    let first = args.first()?;
    if let Some(second) = args.get(1).filter(|s| !s.starts_with('-')) {
        let name = format!("{first}.{}", camel(second));
        if let Some(m) = table::method(&name).filter(|m| !m.is_rpc()) {
            return Some((m, 2));
        }
    }
    table::method(first).filter(|m| !m.is_rpc()).map(|m| (m, 1))
}

fn groups() -> BTreeSet<&'static str> {
    METHODS
        .iter()
        .filter(|m| !m.is_rpc())
        .filter_map(|m| m.name.split_once('.').map(|(g, _)| g))
        .collect()
}

/// Reads a command line (the words after `sherpa`).
#[must_use]
pub fn parse(args: &[String]) -> Parsed {
    match args.first().map(String::as_str) {
        None | Some("--help") => return Parsed::Help(help_top()),
        Some("--version") if args.len() == 1 => return Parsed::Version,
        Some("serve") => return Parsed::Serve(args[1..].to_vec()),
        _ => {}
    }
    let Some((method, taken)) = find(args) else {
        let first = args.first().map_or("", String::as_str);
        if groups().contains(first) {
            if args.get(1).is_some_and(|a| a == "--help") {
                return Parsed::Help(help_group(first));
            }
            return Parsed::Usage {
                why: format!("no command `{}`", args.join(" ")),
                usage: help_group(first),
            };
        }
        return Parsed::Usage {
            why: format!("no command `{first}`"),
            usage: help_top(),
        };
    };
    if args[taken..].iter().any(|a| a == "--help") {
        return Parsed::Help(usage(method));
    }
    match options(method, &args[taken..]) {
        Ok((params, globals)) => Parsed::Call {
            method,
            params,
            globals,
        },
        Err(why) => Parsed::Usage {
            why,
            usage: usage(method),
        },
    }
}

fn value_of(p: &Param, text: &str) -> Result<Value, String> {
    match p.ty {
        Ty::Bool => match text {
            "true" => Ok(Value::Bool(true)),
            "false" => Ok(Value::Bool(false)),
            _ => Err(format!("--{} takes true or false", table::kebab(p.name))),
        },
        Ty::Count => text
            .parse::<u64>()
            .map(Value::from)
            .map_err(|_| format!("--{} takes a count", table::kebab(p.name))),
        Ty::Json => serde_json::from_str(text)
            .map_err(|_| format!("--{} takes one JSON value", table::kebab(p.name))),
        Ty::OneOf(values) if !values.contains(&text) => Err(format!(
            "--{} takes one of {}",
            table::kebab(p.name),
            values.join(", ")
        )),
        _ => Ok(Value::String(text.to_owned())),
    }
}

fn options(method: &Method, args: &[String]) -> Result<(Value, Globals), String> {
    let declared = method.params();
    let operands: Vec<Param> = declared.iter().copied().filter(|p| p.operand).collect();
    let mut given = Map::new();
    let mut globals = Globals::default();
    let mut next_operand = 0;
    let mut it = args.iter().peekable();
    while let Some(word) = it.next() {
        let Some(name) = word.strip_prefix("--") else {
            let Some(p) = operands.get(next_operand) else {
                return Err(format!("unexpected operand `{word}`"));
            };
            next_operand += 1;
            given.insert(p.name.to_owned(), value_of(p, word)?);
            continue;
        };
        let mut take = |what: &str| {
            it.next()
                .cloned()
                .ok_or_else(|| format!("--{what} needs a value"))
        };
        match name {
            "root" => {
                globals.root = Some(take(name)?);
                continue;
            }
            "json" => {
                globals.json = true;
                continue;
            }
            "now" => {
                globals.now = Some(take(name)?);
                continue;
            }
            "allow-env" => {
                globals.allow_env = true;
                continue;
            }
            "flow" if method.is_flow() => {
                globals.flow = Some(take(name)?);
                continue;
            }
            _ => {}
        }
        let camel_name = camel(name);
        let Some(p) = declared.iter().find(|p| p.name == camel_name) else {
            return Err(format!("unknown option --{name}"));
        };
        match p.ty {
            Ty::Bool => {
                if given.contains_key(p.name) {
                    return Err(format!("--{name} given twice"));
                }
                given.insert(p.name.to_owned(), Value::Bool(true));
            }
            Ty::List => {
                let text = take(name)?;
                let list = given
                    .entry(p.name.to_owned())
                    .or_insert_with(|| Value::Array(Vec::new()));
                if let Value::Array(a) = list {
                    a.extend(
                        text.split(',')
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(|s| Value::String(s.to_owned())),
                    );
                }
            }
            _ => {
                if given.contains_key(p.name) {
                    return Err(format!("--{name} given twice"));
                }
                let text = take(name)?;
                given.insert(p.name.to_owned(), value_of(p, &text)?);
            }
        }
    }
    if let Some(missing) = operands.get(next_operand).filter(|p| p.required) {
        return Err(format!("missing operand <{}>", table::kebab(missing.name)));
    }
    if let Some(missing) = declared
        .iter()
        .find(|p| p.required && !given.contains_key(p.name))
    {
        return Err(format!("missing option --{}", table::kebab(missing.name)));
    }
    Ok((Value::Object(given), globals))
}

fn placeholder(p: &Param) -> String {
    match p.ty {
        Ty::OneOf(values) => values.join("|"),
        ty => ty.name(),
    }
}

/// The usage of one command (FS-PROTO-32): operands, options, exits, read or write.
#[must_use]
pub fn usage(method: &Method) -> String {
    let params = method.params();
    let mut line = format!("usage: sherpa {}", method.command().join(" "));
    for p in params.iter().filter(|p| p.operand) {
        if p.required {
            let _ = write!(line, " <{}>", table::kebab(p.name));
        } else {
            let _ = write!(line, " [<{}>]", table::kebab(p.name));
        }
    }
    for p in params.iter().filter(|p| !p.operand) {
        let option = match p.ty {
            Ty::Bool => format!("--{}", table::kebab(p.name)),
            _ => format!("--{} <{}>", table::kebab(p.name), placeholder(p)),
        };
        if p.required {
            let _ = write!(line, " {option}");
        } else {
            let _ = write!(line, " [{option}]");
        }
    }
    let kind = match method.kind {
        table::Kind::Read => "a read: it changes nothing",
        table::Kind::Write => "a write",
    };
    let mut out = format!(
        "{line}\n\n{}\n\nMethod {}, {kind}",
        method.summary, method.name
    );
    if method.long {
        out.push_str(", long (cancellable)");
    }
    if method.act {
        out.push_str(", records a person's act");
    }
    out.push_str(".\n");
    let exits: Vec<String> = method.exits.iter().map(u8::to_string).collect();
    let _ = writeln!(out, "Exits: 0, {}.", exits.join(", "));
    if !params.is_empty() {
        out.push_str("\nParameters:\n");
        for p in &params {
            let shown = if p.operand {
                format!("<{}>", table::kebab(p.name))
            } else {
                format!("--{}", table::kebab(p.name))
            };
            let _ = writeln!(out, "  {shown:<22} {} ({})", p.doc, placeholder(p));
        }
    }
    out.push_str(
        "\nGlobal options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.\n",
    );
    out
}

/// `sherpa <group> --help`: the group's commands.
#[must_use]
pub fn help_group(group: &str) -> String {
    let mut out = format!("usage: sherpa {group} <command> …\n\nCommands:\n");
    for m in METHODS
        .iter()
        .filter(|m| !m.is_rpc() && m.name.split_once('.').is_some_and(|(g, _)| g == group))
    {
        let _ = writeln!(out, "  {:<28} {}", m.command().join(" "), m.summary);
    }
    out
}

/// `sherpa --help`: the groups and one-word commands.
#[must_use]
pub fn help_top() -> String {
    let mut out = String::from(
        "usage: sherpa <command> [operands] [options]\n       sherpa serve [--stdio] [--watch <seconds>]\n       sherpa --version\n\nGroups (sherpa <group> --help lists their commands):\n",
    );
    for g in groups() {
        let _ = writeln!(out, "  {g}");
    }
    out.push_str("\nCommands:\n");
    for m in METHODS
        .iter()
        .filter(|m| !m.is_rpc() && !m.name.contains('.'))
    {
        let _ = writeln!(out, "  {:<28} {}", m.name, m.summary);
    }
    out
}

/// Every help text the table renders, in a fixed order (FS-PROTO-32's snapshot).
#[must_use]
pub fn every_help() -> String {
    let mut out = help_top();
    for g in groups() {
        out.push('\n');
        out.push_str(&help_group(g));
    }
    for m in METHODS.iter().filter(|m| !m.is_rpc()) {
        out.push('\n');
        out.push_str(&usage(m));
    }
    out
}
