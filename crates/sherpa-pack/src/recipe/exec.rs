//! Running checked steps, one after the other (FS-PACK-30 to FS-PACK-35, FS-PACK-37).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use sherpa_base::{Cancel, Diagnostic};
use sherpa_expr::{Checked, ExprEnv, Ty, Val};
use sherpa_tools::{Exit, Places, ToolCall, ToolError, ToolOutcome, ToolRunner};

use super::compile::{Action, At, Step};
use super::{Artifact, Call, RoleResult, RunEntry, fsops, parse};
use crate::model::{self, Arg, EnvValue, Stream};

/// Why the steps stopped.
pub(super) enum Stop {
    Failed(Box<Diagnostic>),
    Cancelled,
}

impl From<Box<Diagnostic>> for Stop {
    fn from(d: Box<Diagnostic>) -> Self {
        Self::Failed(d)
    }
}

type Res<T> = Result<T, Stop>;

/// A program's time limit when its step gives none (FS-PACK-30).
const TIMEOUT: u64 = 900;

/// What a secret's value is replaced by in everything the engine keeps.
const REDACTED: &str = "****";

pub(super) struct Exec<'c> {
    call: &'c Call<'c>,
    tools: &'c dyn ToolRunner,
    cancel: &'c Cancel,
    env: &'c ExprEnv,
    places: Places,
    roots: [PathBuf; 4],
    vars: Vec<(String, Val)>,
    result: RoleResult,
    output: String,
    runs: Vec<RunEntry>,
}

impl<'c> Exec<'c> {
    pub fn new(
        call: &'c Call<'c>,
        tools: &'c dyn ToolRunner,
        cancel: &'c Cancel,
        env: &'c ExprEnv,
        vars: Vec<(String, Val)>,
        result: RoleResult,
    ) -> Self {
        let r = call.roots;
        let mut places = Places::default()
            .with(Places::ROOT, &r.root)
            .with(Places::WORK, &r.work);
        if let Some(cache) = &r.cache {
            places = places.with(Places::CACHE, cache);
        }
        let norm = |p: &Path| fsops::normalize(p, "");
        let cache = r.cache.as_deref().map_or_else(|| norm(&r.work), norm);
        Self {
            call,
            tools,
            cancel,
            env,
            places,
            roots: [norm(&r.root), norm(&r.work), norm(&r.pack), cache],
            vars,
            result,
            output: String::new(),
            runs: Vec::new(),
        }
    }

    pub fn into_parts(self) -> (RoleResult, String, Vec<RunEntry>) {
        (self.result, self.output, self.runs)
    }

    pub fn steps(&mut self, steps: &[Step<'_>]) -> Res<()> {
        for s in steps {
            if self.cancel.is_cancelled() {
                return Err(Stop::Cancelled);
            }
            self.step(s)?;
        }
        Ok(())
    }

    /// Checks the result against its role's type (FS-PACK-35).
    pub fn finish(&self) -> Res<()> {
        let missing = |field: &str| {
            Stop::Failed(Box::new(
                Diagnostic::error(sherpa_base::RuleId::new("recipe/result"))
                    .with("field", field)
                    .with("reason", "missing"),
            ))
        };
        match &self.result {
            RoleResult::Check(c) if c.ok.is_none() => Err(missing("ok")),
            RoleResult::Package { artifact: None } => Err(missing("artifact")),
            _ => Ok(()),
        }
    }

    fn step(&mut self, s: &Step<'_>) -> Res<()> {
        let at = &s.at;
        if let Some(w) = &s.when
            && !self.boolean(at, w)?
        {
            return Ok(());
        }
        match &s.action {
            Action::Run { run, spreads } => self.run(at, run, spreads),
            Action::Read(r) => self.read(at, r),
            Action::Let(values) => {
                let mut bound = Vec::with_capacity(values.len());
                for (name, c) in values {
                    bound.push((name.clone(), self.eval(at, c)?));
                }
                self.vars.extend(bound);
                Ok(())
            }
            Action::Require { that, message } => {
                if self.boolean(at, that)? {
                    Ok(())
                } else {
                    Err(Box::new(at.error("recipe/require").with("message", *message)).into())
                }
            }
            Action::Each { list, name, steps } => self.each(at, list, name, steps),
            Action::Fact { kind, value } => {
                let fact = model::Fact {
                    kind: self.string(at, kind)?,
                    value: self.string(at, value)?,
                };
                if let RoleResult::Facts { facts } = &mut self.result {
                    facts.insert(fact);
                }
                Ok(())
            }
            Action::Check(fields) => self.check(at, fields),
            Action::Artifact {
                path,
                kind,
                checksum,
            } => self.artifact(at, path, kind, checksum.as_ref()),
            Action::Files(f) => self.files(at, f),
            Action::Scan { scan, literals } => self.scan(at, scan, literals),
            Action::Copy(c) => self.copy(at, c),
            Action::Remove(r) => {
                let path = self.writable(at, &self.render(at, "remove/path", &r.path)?)?;
                fsops::remove(&path).map_err(|e| self.io(at, &path, &e))
            }
            Action::Write(w) => self.write(at, w),
            Action::Call(steps) => self.steps(steps),
            Action::Fail(f) => {
                let message = self.render(at, "fail/message", &f.message)?;
                Err(Box::new(at.error("recipe/fail").with("message", message)).into())
            }
        }
    }

    // ---- values ----

    /// The scope as a template sees it.
    fn scope(&self) -> serde_json::Value {
        serde_json::Value::Object(
            self.vars
                .iter()
                .filter_map(|(n, v)| v.to_json().map(|j| (n.clone(), j)))
                .collect(),
        )
    }

    /// Renders a text template of the step at `field` (FS-PACK-07).
    fn render(&self, at: &At, field: &str, text: &str) -> Res<String> {
        let name = format!("{}#{}/{field}", crate::load::MANIFEST, at.pointer);
        self.call
            .pack
            .templates
            .render_inline(&name, text, &self.scope())
            .map_err(|e| Stop::Failed(Box::new(e.diagnostic(Some(text)))))
    }

    fn eval(&self, at: &At, c: &Checked) -> Res<Val> {
        let value = self.env.eval(c, self.vars.iter().cloned()).map_err(|e| {
            Box::new(
                at.error("recipe/eval")
                    .with("kind", e.kind.rule())
                    .with("span", format!("{}..{}", e.span.start, e.span.end)),
            )
        })?;
        if fits(&value, &c.ty) || !c.dynamic {
            Ok(value)
        } else {
            Err(type_error(at))
        }
    }

    fn boolean(&self, at: &At, c: &Checked) -> Res<bool> {
        match self.eval(at, c)? {
            Val::Bool(b) => Ok(b),
            _ => Err(type_error(at)),
        }
    }

    fn string(&self, at: &At, c: &Checked) -> Res<String> {
        match self.eval(at, c)? {
            Val::String(s) => Ok(s),
            _ => Err(type_error(at)),
        }
    }

    fn strings(&self, at: &At, c: &Checked) -> Res<Vec<String>> {
        match self.eval(at, c)? {
            Val::List(items) => items
                .into_iter()
                .map(|v| match v {
                    Val::String(s) => Ok(s),
                    _ => Err(type_error(at)),
                })
                .collect(),
            _ => Err(type_error(at)),
        }
    }

    // ---- run (FS-PACK-30, FS-PACK-37) ----

    fn run(&mut self, at: &At, run: &model::Run, spreads: &BTreeMap<usize, Checked>) -> Res<()> {
        let call = self.tool_call(at, run, spreads)?;
        let started = Instant::now();
        let outcome = match self.tools.run(&call, self.cancel) {
            Ok(o) => o,
            Err(ToolError::Unrecorded(c)) => {
                return Err(Box::new(at.error("tool/unrecorded").with("call", c)).into());
            }
            Err(e) => {
                let reason = self.places.portable(&e.to_string());
                return Err(Box::new(at.error("recipe/start").with("reason", reason)).into());
            }
        };
        let millis = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        self.place(at, &outcome)?;
        let stdout = self.redact(&outcome.stdout);
        let stderr = self.redact(&outcome.stderr);
        self.runs.push(RunEntry {
            step: at.label.clone(),
            call,
            exit: outcome.exit,
            millis,
        });
        self.output.push_str(&stdout);
        self.output.push_str(&stderr);
        let ok = run.ok.as_deref().unwrap_or(&[0]);
        match outcome.exit {
            Exit::Code(c) if ok.contains(&c) => {}
            Exit::Code(c) => {
                return Err(Box::new(at.error("recipe/exit").with("code", c.to_string())).into());
            }
            Exit::Signal(s) => {
                return Err(Box::new(at.error("recipe/exit").with("signal", s.to_string())).into());
            }
            Exit::TimedOut => {
                let seconds = run.timeout_seconds.unwrap_or(TIMEOUT).to_string();
                return Err(Box::new(at.error("recipe/timeout").with("seconds", seconds)).into());
            }
            Exit::Cancelled => return Err(Stop::Cancelled),
        }
        if let Some(c) = &run.capture {
            let text = match c.from {
                Stream::Stdout => stdout,
                Stream::Stderr => stderr,
                Stream::Both => stdout + &stderr,
            };
            let value = parse::parse(
                text.as_bytes(),
                c.parse,
                c.pattern.as_deref(),
                c.elements.as_deref(),
            )
            .map_err(|reason| Box::new(at.error("recipe/parse").with("reason", reason)))?;
            self.vars.push((c.name.clone(), value));
        }
        Ok(())
    }

    /// The portable call of a run step: its texts rendered, its spreads evaluated, its secrets
    /// resolved into the environment only, and its machine paths written as placeholders.
    fn tool_call(
        &self,
        at: &At,
        run: &model::Run,
        spreads: &BTreeMap<usize, Checked>,
    ) -> Res<ToolCall> {
        let program = self.render(at, "run/program", &run.program)?;
        let mut args = Vec::with_capacity(run.args.len());
        for (i, arg) in run.args.iter().enumerate() {
            match (arg, spreads.get(&i)) {
                (Arg::Text(t), _) => args.push(self.render(at, &format!("run/args/{i}"), t)?),
                (Arg::Spread { .. }, Some(c)) => args.extend(self.strings(at, c)?),
                (Arg::Spread { .. }, None) => return Err(at.error("pack/step").into()),
            }
        }
        let timeout = Duration::from_secs(run.timeout_seconds.unwrap_or(TIMEOUT));
        let mut call = ToolCall::new(program, args, timeout);
        if let Some(cwd) = &run.cwd {
            call = call.in_folder(self.render(at, "run/cwd", cwd)?);
        }
        for (name, value) in &run.env {
            call = match value {
                EnvValue::Text(t) => {
                    call.with_env(name, self.render(at, &format!("run/env/{name}"), t)?)
                }
                EnvValue::Secret { secret } => {
                    let Some(v) = self.call.secrets.get(secret) else {
                        return Err(
                            Box::new(at.error("recipe/secret").with("setting", secret)).into()
                        );
                    };
                    call.with_secret(name, v)
                }
            };
        }
        Ok(self.places.portable_call(&call))
    }

    /// Puts back the files a recorded run wrote, before the step's capture reads them (FS-PACK-37).
    fn place(&self, at: &At, outcome: &ToolOutcome) -> Res<()> {
        for (written, bytes) in &outcome.files {
            let placed = [Places::ROOT, Places::WORK, Places::CACHE]
                .iter()
                .any(|p| written.starts_with(p));
            let path = fsops::normalize(&self.roots[0], &self.places.expand(written));
            let inside = self.roots.iter().any(|r| path.starts_with(r));
            if !(placed && inside) {
                return Err(
                    Box::new(at.error("recipe/outside").with("path", written.clone())).into(),
                );
            }
            fsops::write(&path, bytes).map_err(|e| self.io(at, &path, &e))?;
        }
        Ok(())
    }

    fn redact(&self, text: &str) -> String {
        self.call
            .secrets
            .values()
            .filter(|s| !s.is_empty())
            .fold(text.to_owned(), |t, s| t.replace(s.as_str(), REDACTED))
    }

    // ---- logic (FS-PACK-32, FS-PACK-35) ----

    fn each(&mut self, at: &At, list: &Checked, name: &str, steps: &[Step<'_>]) -> Res<()> {
        let Val::List(items) = self.eval(at, list)? else {
            return Err(type_error(at));
        };
        for item in items {
            let mark = self.vars.len();
            self.vars.push((name.to_owned(), item));
            let done = self.steps(steps);
            self.vars.truncate(mark);
            done?;
        }
        Ok(())
    }

    fn check(&mut self, at: &At, fields: &[(String, Checked)]) -> Res<()> {
        let mut values = Vec::with_capacity(fields.len());
        for (field, c) in fields {
            let value = self.eval(at, c)?;
            if field == "expires"
                && let Val::String(s) = &value
                && !rfc3339_date(s)
            {
                return Err(Box::new(at.error("recipe/result").with("field", "expires")).into());
            }
            values.push((field.as_str(), value));
        }
        let RoleResult::Check(result) = &mut self.result else {
            return Ok(());
        };
        for (field, value) in values {
            let twice = || {
                Box::new(
                    at.error("recipe/result")
                        .with("field", field)
                        .with("reason", "twice"),
                )
            };
            let set_text = |slot: &mut Option<String>, v: Val| match (slot.is_some(), v) {
                (true, _) => Err(twice()),
                (false, Val::String(s)) => {
                    *slot = Some(s);
                    Ok(())
                }
                (false, _) => Err(type_error_box(at)),
            };
            match (field, value) {
                ("ok", _) if result.ok.is_some() => return Err(twice().into()),
                ("ok", Val::Bool(b)) => result.ok = Some(b),
                ("message", v) => set_text(&mut result.message, v)?,
                ("value", v) => set_text(&mut result.value, v)?,
                ("fingerprint", v) => set_text(&mut result.fingerprint, v)?,
                ("expires", v) => set_text(&mut result.expires, v)?,
                _ => return Err(type_error(at)),
            }
        }
        Ok(())
    }

    fn artifact(
        &mut self,
        at: &At,
        path: &Checked,
        kind: &Checked,
        checksum: Option<&Checked>,
    ) -> Res<()> {
        let artifact = Artifact {
            path: self.string(at, path)?,
            kind: self.string(at, kind)?,
            checksum: checksum.map(|c| self.string(at, c)).transpose()?,
        };
        if let RoleResult::Package { artifact: slot } = &mut self.result {
            if slot.is_some() {
                return Err(Box::new(
                    at.error("recipe/result")
                        .with("field", "artifact")
                        .with("reason", "twice"),
                )
                .into());
            }
            *slot = Some(artifact);
        }
        Ok(())
    }

    // ---- files (FS-PACK-31, FS-PACK-33) ----

    /// The path a rendered text names: relative to the root when not absolute, and inside a root a
    /// recipe may read.
    fn readable(&self, at: &At, text: &str) -> Res<PathBuf> {
        let path = fsops::normalize(&self.roots[0], text);
        if self.roots[..3].iter().any(|r| path.starts_with(r)) {
            Ok(path)
        } else {
            Err(self.outside(at, &path))
        }
    }

    /// The path a rendered text names, inside the work folder.
    fn writable(&self, at: &At, text: &str) -> Res<PathBuf> {
        let path = fsops::normalize(&self.roots[0], text);
        if path.starts_with(&self.roots[1]) {
            Ok(path)
        } else {
            Err(self.outside(at, &path))
        }
    }

    fn outside(&self, at: &At, path: &Path) -> Stop {
        let shown = self.places.portable(&path.to_string_lossy());
        Box::new(at.error("recipe/outside").with("path", shown)).into()
    }

    fn io(&self, at: &At, path: &Path, e: &std::io::Error) -> Stop {
        let shown = self.places.portable(&path.to_string_lossy());
        let d = if e.kind() == std::io::ErrorKind::NotFound {
            at.error("recipe/missing-file").with("path", shown)
        } else {
            at.error("recipe/io")
                .with("path", shown)
                .with("reason", e.to_string())
        };
        Box::new(d).into()
    }

    fn read(&mut self, at: &At, r: &model::Read) -> Res<()> {
        let path = self.readable(at, &self.render(at, "read/path", &r.path)?)?;
        let value = match std::fs::read(&path) {
            Ok(bytes) => parse::parse(&bytes, r.parse, r.pattern.as_deref(), r.elements.as_deref())
                .map_err(|reason| Box::new(at.error("recipe/parse").with("reason", reason)))?,
            // A missing optional file binds an empty map, so `has(name.field)` is false.
            Err(e) if r.optional && e.kind() == std::io::ErrorKind::NotFound => {
                Val::Map(BTreeMap::new())
            }
            Err(e) => return Err(self.io(at, &path, &e)),
        };
        self.vars.push((r.name.clone(), value));
        Ok(())
    }

    fn files(&mut self, at: &At, f: &model::Files) -> Res<()> {
        let folder = self.readable(at, &self.render(at, "files/in", &f.folder)?)?;
        let glob = globset::GlobBuilder::new(&f.glob)
            .literal_separator(true)
            .build()
            .map_err(|e| Box::new(at.error("pack/glob").with("reason", e.to_string())))?
            .compile_matcher();
        let found = fsops::walk(&folder).map_err(|e| self.io(at, &folder, &e))?;
        let mut paths: Vec<String> = found
            .iter()
            .filter(|p| p.strip_prefix(&folder).is_ok_and(|rel| glob.is_match(rel)))
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        paths.sort();
        self.vars.push((f.name.clone(), strings_val(paths)));
        Ok(())
    }

    fn scan(&mut self, at: &At, scan: &model::Scan, literals: &Checked) -> Res<()> {
        let folder = self.readable(at, &self.render(at, "scan/in", &scan.folder)?)?;
        let mut wanted = self.strings(at, literals)?;
        wanted.sort();
        wanted.dedup();
        let mut found = Vec::new();
        for file in fsops::walk(&folder).map_err(|e| self.io(at, &folder, &e))? {
            let bytes = std::fs::read(&file).map_err(|e| self.io(at, &file, &e))?;
            wanted.retain(|w| {
                let hit = fsops::contains(&bytes, w.as_bytes());
                if hit {
                    found.push(w.clone());
                }
                !hit
            });
        }
        found.sort();
        self.vars.push((scan.name.clone(), strings_val(found)));
        Ok(())
    }

    fn copy(&self, at: &At, c: &model::Copy) -> Res<()> {
        let from = self.readable(at, &self.render(at, "copy/from", &c.from)?)?;
        let to = self.writable(at, &self.render(at, "copy/to", &c.to)?)?;
        fsops::copy(&from, &to).map_err(|e| self.io(at, &from, &e))
    }

    fn write(&self, at: &At, w: &model::Write) -> Res<()> {
        let path = self.writable(at, &self.render(at, "write/path", &w.path)?)?;
        let text = match (&w.text, &w.file) {
            (Some(t), None) => self.render(at, "write/text", t)?,
            (None, Some(f)) => {
                let Some(source) = self.call.pack.text(f) else {
                    return Err(
                        Box::new(at.error("pack/missing-file").with("path", f.clone())).into(),
                    );
                };
                self.call
                    .pack
                    .templates
                    .render_inline(f, source, &self.scope())
                    .map_err(|e| Stop::Failed(Box::new(e.diagnostic(Some(source)))))?
            }
            _ => return Err(at.error("pack/step").into()),
        };
        fsops::write(&path, text.as_bytes()).map_err(|e| self.io(at, &path, &e))
    }
}

fn strings_val(items: Vec<String>) -> Val {
    Val::List(items.into_iter().map(Val::String).collect())
}

fn type_error_box(at: &At) -> Box<Diagnostic> {
    Box::new(at.error("recipe/eval").with("kind", "expr/eval-type"))
}

fn type_error(at: &At) -> Stop {
    Stop::Failed(type_error_box(at))
}

/// Whether a value of a `json` expression has the kind its place expects (FS-PACK-32).
fn fits(v: &Val, ty: &Ty) -> bool {
    match (ty, v) {
        (Ty::List(item), Val::List(items)) => items.iter().all(|i| fits(i, item)),
        (Ty::Map(_, value), Val::Map(m)) => m.values().all(|i| fits(i, value)),
        (Ty::List(_) | Ty::Map(..), _) => false,
        (t, v) if *t == Ty::STRING => matches!(v, Val::String(_)),
        (t, v) if *t == Ty::BOOL => matches!(v, Val::Bool(_)),
        _ => true,
    }
}

/// Whether `s` is an RFC 3339 date or date-time.
fn rfc3339_date(s: &str) -> bool {
    static DATE: std::sync::LazyLock<Option<regex::Regex>> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"^\d{4}-\d{2}-\d{2}(T\d{2}:\d{2}:\d{2}(\.\d+)?(Z|[+-]\d{2}:\d{2}))?$")
            .ok()
    });
    DATE.as_ref().is_some_and(|r| r.is_match(s))
}
