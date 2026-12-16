//! The Markdown view of an IR file (src/core/projections/markdown.ts), and `ladderCount` (graph.ts). The view is written at
//! freeze and read by G2's implementer probe, so it must be the same text, byte for byte. Values are read as JavaScript reads
//! them: a missing value is `undefined`, a template writes any value with `String()`, and reading a key of `undefined` or
//! `null` throws with JavaScript's message (0205).

use crate::graph::{R, V, arr, entries, get, keys, project_file, s, same, to_mermaid, truthy};
use crate::js::text;
use crate::link::ir_hash;
use crate::scopes::walk_nodes;
use crate::workspace::IrFile;
use serde_json::Value as Json;

/// JavaScript's whitespace for `trim`: Rust's, without U+0085, with U+FEFF.
fn js_ws(c: char) -> bool {
    c != '\u{85}' && (c.is_whitespace() || c == '\u{FEFF}')
}

fn trim(t: &str) -> &str {
    t.trim_matches(js_ws)
}

fn trim_end(t: &str) -> &str {
    t.trim_end_matches(js_ws)
}

/// `value ?? fallback` for an object fallback: `undefined` and `null` give an empty object.
fn or_empty(v: V) -> V {
    match v {
        None | Some(Json::Null) => Some(Json::Object(Default::default())),
        x => x,
    }
}

/// `x !== undefined`.
fn defined(v: &V) -> bool {
    v.is_some()
}

/// `asArray(x).join(sep)`: `null` and `undefined` elements are empty.
fn join(v: &V, sep: &str) -> String {
    arr(v)
        .iter()
        .map(|x| match x {
            None | Some(Json::Null) => String::new(),
            other => s(other),
        })
        .collect::<Vec<_>>()
        .join(sep)
}

/// `cell`.
fn cell(v: &V) -> String {
    match v {
        None | Some(Json::Null) => String::new(),
        other => s(other),
    }
    .replace('|', "\\|")
    .replace('\n', " ")
}

/// `code`.
fn code(v: &V) -> String {
    match v {
        None => String::new(),
        Some(Json::String(t)) if t.is_empty() => String::new(),
        other => format!("`{}`", s(other)),
    }
}

fn st(t: impl Into<String>) -> V {
    Some(Json::String(t.into()))
}

fn table(headers: &[&str], rows: Vec<Vec<V>>) -> String {
    if rows.is_empty() {
        return String::new();
    }
    let mut out = vec![
        format!("| {} |", headers.join(" | ")),
        format!(
            "| {} |",
            headers
                .iter()
                .map(|_| "---")
                .collect::<Vec<_>>()
                .join(" | ")
        ),
    ];
    for r in rows {
        out.push(format!(
            "| {} |",
            r.iter().map(cell).collect::<Vec<_>>().join(" | ")
        ));
    }
    out.join("\n") + "\n"
}

fn origin(element: &V) -> R<String> {
    let o = get(element, "origin")?;
    if !truthy(&o) {
        return Ok(String::new());
    }
    Ok(if same(&get(&o, "type")?, &st("inference")) {
        format!("inference from {}", join(&get(&o, "premises")?, ", "))
    } else {
        format!("{} {}", s(&get(&o, "type")?), s(&get(&o, "ref")?))
    })
}

fn section(title: &str, body: &str) -> String {
    if trim(body).is_empty() {
        String::new()
    } else {
        format!("## {title}\n\n{}\n\n", trim(body))
    }
}

type Extra<'a> = (&'a str, &'a dyn Fn(&V) -> R<V>);

fn elements(list: &V, extra: &[Extra]) -> R<String> {
    let mut headers = vec!["ID", "Title", "Description"];
    headers.extend(extra.iter().map(|e| e.0));
    headers.push("Origin");
    let mut rows = Vec::new();
    for e in arr(list) {
        let mut r = vec![
            st(code(&get(&e, "id")?)),
            get(&e, "title")?,
            get(&e, "description")?,
        ];
        for x in extra {
            r.push((x.1)(&e)?);
        }
        r.push(st(origin(&e)?));
        rows.push(r);
    }
    Ok(table(&headers, rows))
}

fn fields(list: &V) -> R<String> {
    let mut out = Vec::new();
    for f in arr(list) {
        out.push(format!("{}: {}", s(&get(&f, "id")?), s(&get(&f, "type")?)));
    }
    Ok(out.join(", "))
}

/// A CEL map as `name = expr` pairs.
fn cel_map(map: &V) -> String {
    entries(&or_empty(map.clone()))
        .iter()
        .map(|(k, v)| format!("{k} = {}", code(v)))
        .collect::<Vec<_>>()
        .join("; ")
}

/// `"run" in e`: a TypeError on anything that is not an object.
fn has(e: &V, key: &str) -> R<bool> {
    match e {
        Some(Json::Object(o)) => Ok(o.contains_key(key)),
        Some(Json::Array(_)) => Ok(false),
        other => Err(format!(
            "Cannot use 'in' operator to search for '{key}' in {}",
            text(other.as_ref())
        )),
    }
}

fn effect(e: &V) -> R<String> {
    if !has(e, "run")? {
        return Ok(format!("navigate {}", s(&get(e, "navigate")?)));
    }
    let mut parts = vec![format!("run {}", s(&get(e, "run")?))];
    if truthy(&get(e, "with")?) {
        parts.push(format!("with {}", cel_map(&get(e, "with")?)));
    }
    if truthy(&get(e, "onSuccess")?) {
        parts.push(format!("on success send {}", s(&get(e, "onSuccess")?)));
    }
    if truthy(&get(e, "onFailure")?) {
        parts.push(format!("on failure send {}", s(&get(e, "onFailure")?)));
    }
    Ok(parts.join(", "))
}

fn effects(list: &V) -> R<String> {
    Ok(arr(list)
        .iter()
        .map(effect)
        .collect::<R<Vec<_>>>()?
        .join("; "))
}

fn machine(m: &V) -> R<String> {
    let mut rows = Vec::new();
    for st_ in arr(&get(m, "states")?) {
        let id = code(&get(&st_, "id")?)
            + if truthy(&get(&st_, "terminal")?) {
                " (terminal)"
            } else {
                ""
            };
        rows.push(vec![
            st(id),
            get(&st_, "title")?,
            st(effects(&get(&st_, "entry")?)?),
            get(&st_, "description")?,
        ]);
    }
    let mut out = table(&["State", "Title", "On entry", "Description"], rows);
    let mut rows = Vec::new();
    for e in arr(&get(m, "events")?) {
        rows.push(vec![
            st(code(&get(&e, "id")?)),
            st(fields(&get(&e, "params")?)?),
            get(&e, "description")?,
        ]);
    }
    out += &format!("\n{}", table(&["Event", "Parameters", "Description"], rows));
    let mut rows = Vec::new();
    for t in arr(&get(m, "transitions")?) {
        let from = get(&t, "from")?;
        let from = if matches!(from, Some(Json::Array(_))) {
            from
        } else {
            Some(Json::Array(vec![from.unwrap_or(Json::Null)]))
        };
        // `[undefined].join` writes nothing, as `[null]` does.
        rows.push(vec![
            st(code(&get(&t, "id")?)),
            st(join(&from, ", ")),
            get(&t, "event")?,
            st(code(&get(&t, "guard")?)),
            get(&t, "to")?,
            st(cel_map(&get(&t, "assign")?)),
            st(effects(&get(&t, "effects")?)?),
        ]);
    }
    out += &format!(
        "\n{}",
        table(
            &[
                "Transition",
                "From",
                "Event",
                "Guard",
                "To",
                "Assigns",
                "Effects"
            ],
            rows
        )
    );
    let mut rows = Vec::new();
    for i in arr(&get(m, "ignored")?) {
        rows.push(vec![
            st(join(&get(&i, "states")?, ", ")),
            st(join(&get(&i, "events")?, ", ")),
            get(&i, "rationale")?,
        ]);
    }
    out += &format!("\n{}", table(&["Ignored in", "Events", "Why"], rows));
    Ok(out)
}

/// The preconditions and postconditions of an operation or a use case.
fn conditions(e: &V) -> R<String> {
    let mut rows = Vec::new();
    for (list, when) in [("preconditions", "before"), ("postconditions", "after")] {
        for c in arr(&get(e, list)?) {
            rows.push(vec![
                st(code(&get(&c, "id")?)),
                st(when),
                st(code(&get(&c, "expr")?)),
                get(&c, "description")?,
                st(origin(&c)?),
            ]);
        }
    }
    Ok(table(
        &["Condition", "When", "Expression", "Description", "Origin"],
        rows,
    ))
}

fn num(n: usize) -> V {
    Some(Json::from(n))
}

/// A scenario in full: where it starts, what the ports answer, and each step.
fn scenario(sc: &V) -> R<String> {
    let start = or_empty(get(sc, "start")?);
    let at = if truthy(&get(&start, "entry")?) {
        format!("entry {}", s(&get(&start, "entry")?))
    } else {
        format!("screen {}", s(&get(&start, "screen")?))
    };
    let with = if truthy(&get(&start, "with")?) {
        format!(" with {}", cel_map(&get(&start, "with")?))
    } else {
        String::new()
    };
    let mut out = format!(
        "### Scenario {}\n\nStarts at {at}{with}.\n\n",
        code(&get(sc, "id")?)
    );
    let mut rows = Vec::new();
    for p in arr(&get(sc, "ports")?) {
        let operation = get(&p, "operation")?;
        let answers = if defined(&get(&p, "fails")?) {
            format!("fails {}", s(&get(&p, "fails")?))
        } else if defined(&get(&p, "returns")?) {
            format!("returns {}", code(&get(&p, "returns")?))
        } else {
            String::new()
        };
        let expect = arr(&get(&p, "expect")?)
            .iter()
            .map(code)
            .collect::<Vec<_>>()
            .join(", ");
        rows.push(vec![operation, st(answers), st(expect)]);
    }
    out += &table(&["Port call", "Answers", "Expected arguments"], rows);
    let mut rows = Vec::new();
    for (i, step) in arr(&get(sc, "steps")?).iter().enumerate() {
        if defined(&get(step, "send")?) {
            let with = if truthy(&get(step, "with")?) {
                format!(" with {}", cel_map(&get(step, "with")?))
            } else {
                String::new()
            };
            rows.push(vec![
                num(i + 1),
                st(format!("send {}{with}", s(&get(step, "send")?))),
            ]);
            continue;
        }
        let e = or_empty(get(step, "expect")?);
        let list = |key: &str, sep: &str, f: &dyn Fn(&V) -> String| -> R<String> {
            let v = get(&e, key)?;
            Ok(if arr(&v).is_empty() {
                String::new()
            } else {
                format!(
                    "{key} {}",
                    arr(&v).iter().map(f).collect::<Vec<_>>().join(sep)
                )
            })
        };
        let plain = |x: &V| match x {
            None | Some(Json::Null) => String::new(),
            o => s(o),
        };
        let parts = [
            if truthy(&get(&e, "screen")?) {
                format!("screen {}", s(&get(&e, "screen")?))
            } else {
                String::new()
            },
            if truthy(&get(&e, "state")?) {
                format!("state {}", s(&get(&e, "state")?))
            } else {
                String::new()
            },
            list("visible", ", ", &plain)?,
            list("hidden", ", ", &plain)?,
            list("where", ", ", &code)?,
        ];
        let does = parts
            .into_iter()
            .filter(|p| !p.is_empty())
            .collect::<Vec<_>>()
            .join("; ");
        rows.push(vec![num(i + 1), st(format!("expect {does}"))]);
    }
    out += &format!("\n{}", table(&["Step", "Does"], rows));
    Ok(out)
}

/// The ladder annotations of the file's elements: profiles, marks and asset bindings.
fn annotations(d: &V) -> R<String> {
    fn visit(v: &V, rows: &mut Vec<Vec<V>>) -> R<()> {
        match v {
            Some(Json::Array(a)) => {
                for x in a {
                    visit(&Some(x.clone()), rows)?;
                }
                Ok(())
            }
            Some(Json::Object(_)) => {
                let a = get(v, "annotations")?;
                if truthy(&a) && truthy(&get(v, "id")?) {
                    let json = |x: &V| match x {
                        None => String::new(),
                        Some(x) => format!("`{}`", sherpa_js::stringify(x)),
                    };
                    let profiles = get(&a, "profiles")?;
                    let marks = get(&a, "marks")?;
                    rows.push(vec![
                        st(code(&get(v, "id")?)),
                        st(if truthy(&profiles) {
                            json(&profiles)
                        } else {
                            String::new()
                        }),
                        st(if truthy(&marks) {
                            json(&marks)
                        } else {
                            String::new()
                        }),
                        st(arr(&get(&a, "assets")?)
                            .iter()
                            .map(|x| {
                                code(&x.as_ref().map(|j| Json::String(sherpa_js::stringify(j))))
                            })
                            .collect::<Vec<_>>()
                            .join(", ")),
                    ]);
                }
                for (k, x) in entries(v) {
                    if k != "requires" && k != "annotations" {
                        visit(&x, rows)?;
                    }
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
    let mut rows = Vec::new();
    visit(d, &mut rows)?;
    Ok(table(&["Element", "Profiles", "Marks", "Assets"], rows))
}

/// What else a view node says: its list, its error, its lines, its severity, what assistive technology is told.
fn node_also(node: &V) -> R<String> {
    let mut out = Vec::new();
    let items = get(node, "items")?;
    if truthy(&items) {
        out.push(format!(
            "one per {} in {}, keyed by {}",
            s(&get(&items, "as")?),
            code(&get(&items, "in")?),
            code(&get(&items, "key")?)
        ));
    }
    let error = get(node, "error")?;
    if truthy(&error) {
        out.push(format!(
            "error text {} when {}",
            code(&get(&error, "text")?),
            code(&get(&error, "when")?)
        ));
    }
    if defined(&get(node, "lines")?) {
        out.push(format!("lines {}", s(&get(node, "lines")?)));
    }
    if defined(&get(node, "severity")?) {
        out.push(format!("severity {}", s(&get(node, "severity")?)));
    }
    let a = get(node, "accessibility")?;
    if truthy(&a) {
        let said: Vec<String> = [
            if defined(&get(&a, "label")?) {
                format!("label {}", code(&get(&a, "label")?))
            } else {
                String::new()
            },
            if truthy(&get(&a, "labelArgs")?) {
                format!("label args {}", cel_map(&get(&a, "labelArgs")?))
            } else {
                String::new()
            },
            if defined(&get(&a, "hint")?) {
                format!("hint {}", code(&get(&a, "hint")?))
            } else {
                String::new()
            },
            if truthy(&get(&a, "announce")?) {
                "announced when shown".to_string()
            } else {
                String::new()
            },
        ]
        .into_iter()
        .filter(|x| !x.is_empty())
        .collect();
        if !said.is_empty() {
            out.push(format!("accessibility: {}", said.join(", ")));
        }
    }
    Ok(out.join("; "))
}

/// How many elements of a file sit on each rung of the ladder.
pub fn ladder_count(file: &IrFile) -> [usize; 5] {
    fn visit(v: &V, c: &mut [usize; 5], root: bool) {
        match v {
            Some(Json::Array(a)) => a.iter().for_each(|x| visit(&Some(x.clone()), c, false)),
            Some(Json::Object(_)) => {
                let id = get(v, "id").ok().flatten();
                let title = get(v, "title").ok().flatten();
                if !root
                    && matches!(id, Some(Json::String(_)))
                    && matches!(title, Some(Json::String(_)))
                {
                    let a = or_empty(get(v, "annotations").ok().flatten());
                    let at = |k: &str| truthy(&get(&a, k).ok().flatten());
                    c[if at("marks") {
                        3
                    } else if at("assets") {
                        2
                    } else if at("profiles") {
                        1
                    } else {
                        0
                    }] += 1;
                }
                for (k, x) in entries(v) {
                    if k != "requires" && k != "annotations" {
                        visit(&x, c, false);
                    }
                }
            }
            _ => {}
        }
    }
    let mut c = [0; 5];
    let d = Some(file.data().clone());
    if file.kind == "port" {
        c[4] = 1 + arr(&get(&d, "operations").ok().flatten()).len();
    } else {
        // `{ ...data, id: undefined }`: the root is never counted, its members are visited.
        for (k, x) in entries(&d) {
            if k != "requires" && k != "annotations" && k != "id" {
                visit(&x, &mut c, false);
            }
        }
    }
    c
}

/// The Markdown view of an IR file, for people. Generated on every change and never edited.
pub fn to_markdown(file: &IrFile) -> R<String> {
    let d: V = Some(file.data().clone());
    let mut out = format!(
        "<!-- Generated by sherpa from {} ({}). Do not edit: change the IR. -->\n\n",
        file.path,
        ir_hash(file.data())
    );
    out += &format!(
        "# {}\n\n{}\n\n",
        s(&get(&d, "title")?),
        s(&get(&d, "description")?)
    );
    let risk = get(&d, "risk")?;
    let level = s(&get(&risk, "level")?);
    let reasons = get(&get(&d, "risk")?, "reasons")?;
    let risk_text = if arr(&reasons).is_empty() {
        level
    } else {
        format!("{level} ({})", join(&reasons, ", "))
    };
    out += &table(
        &["Kind", "ID", "Version", "Status", "Risk", "Origin"],
        vec![vec![
            get(&d, "kind")?,
            st(code(&get(&d, "id")?)),
            get(&d, "version")?,
            get(&d, "status")?,
            st(risk_text),
            st(origin(&d)?),
        ]],
    );
    out += "\n";

    let mut rows = Vec::new();
    for r in arr(&get(&d, "requires")?) {
        rows.push(vec![
            st(code(&get(&r, "ir")?)),
            get(&r, "version")?,
            st(code(&get(&r, "as")?)),
            st(join(&get(&r, "uses")?, ", ")),
        ]);
    }
    out += &section("Requires", &table(&["IR", "Version", "As", "Uses"], rows));
    let mut rows = Vec::new();
    for p in arr(&get(&d, "provides")?) {
        rows.push(vec![st(code(&get(&p, "element")?)), get(&p, "kind")?]);
    }
    out += &section("Provides", &table(&["Element", "Kind"], rows));

    let count = ladder_count(file);
    let mut rows = Vec::new();
    for l in arr(&get(&d, "ladder")?) {
        let mut why = Vec::new();
        for r in arr(&get(&l, "rejected")?) {
            why.push(format!(
                "{}: {}",
                s(&get(&r, "rung")?),
                s(&get(&r, "reason")?)
            ));
        }
        rows.push(vec![
            st(code(&get(&l, "element")?)),
            get(&l, "rung")?,
            get(&l, "decision")?,
            st(why.join(" ")),
        ]);
    }
    out += &section(
        "Ladder",
        &(table(
            &["L0", "L1", "L2", "L3", "L4"],
            vec![count.iter().map(|n| num(*n)).collect()],
        ) + "\n"
            + &table(
                &["Element", "Rung", "Decision", "Why the higher rungs failed"],
                rows,
            )),
    );

    let graphs = project_file(file)?;
    let diagram = |id: &str| -> R<String> {
        match graphs.iter().find(|g| g.id == id) {
            Some(g) => Ok(format!("```mermaid\n{}\n```\n\n", to_mermaid(g)?)),
            None => Ok(String::new()),
        }
    };
    let fid = &file.id;

    if truthy(&get(&d, "types")?) {
        let mut body = if file.kind == "domain" {
            diagram(&format!("{fid}/classes"))?
        } else {
            String::new()
        };
        for ty in arr(&get(&d, "types")?) {
            body += &format!(
                "### {} ({}, {})\n\n{} Origin: {}.\n\n",
                s(&get(&ty, "title")?),
                code(&get(&ty, "id")?),
                s(&get(&ty, "kind")?),
                s(&get(&ty, "description")?),
                origin(&ty)?
            );
            let mut rows = Vec::new();
            for f in arr(&get(&ty, "fields")?) {
                let id = code(&get(&f, "id")?)
                    + if same(&get(&ty, "identity")?, &get(&f, "id")?) {
                        " (identity)"
                    } else {
                        ""
                    };
                rows.push(vec![
                    st(id),
                    st(code(&get(&f, "type")?)),
                    get(&f, "description")?,
                    st(origin(&f)?),
                ]);
            }
            body += &table(&["Field", "Type", "Description", "Origin"], rows);
            let mut rows = Vec::new();
            for v in arr(&get(&ty, "values")?) {
                rows.push(vec![st(code(&get(&v, "id")?)), get(&v, "description")?]);
            }
            body += &table(&["Value", "Description"], rows);
            let mut rows = Vec::new();
            for v in arr(&get(&ty, "invariants")?) {
                rows.push(vec![
                    st(code(&get(&v, "id")?)),
                    st(code(&get(&v, "expr")?)),
                    get(&v, "description")?,
                    st(origin(&v)?),
                ]);
            }
            let invariants = table(&["Invariant", "Expression", "Description", "Origin"], rows);
            if !invariants.is_empty() {
                body += &format!("\n{invariants}");
            }
            body += "\n";
        }
        out += &section("Types", &body);
    }

    for m in arr(&get(&d, "stateMachines")?) {
        let title = format!("State machine: {}", s(&get(&m, "title")?));
        let description = s(&get(&m, "description")?);
        let subject = get(&m, "subject")?;
        let subject = format!(
            "{}.{}",
            s(&get(&subject, "type")?),
            s(&get(&get(&m, "subject")?, "field")?)
        );
        let body = format!(
            "{} Subject: {}. Origin: {}.\n\n{}{}",
            description,
            code(&st(subject)),
            origin(&m)?,
            diagram(&format!("{fid}/machine/{}", s(&get(&m, "id")?)))?,
            machine(&m)?
        );
        out += &section(&title, &body);
    }

    if file.kind == "port" {
        let head = format!(
            "Owner: {}. Approval requested in {}.\n\n{}",
            s(&get(&d, "owner")?),
            s(&get(&get(&d, "approval")?, "request")?),
            diagram(&format!("{fid}/contract"))?
        );
        let impls = get(&d, "implementations")?;
        if matches!(impls, None | Some(Json::Null)) {
            return Err("Cannot convert undefined or null to object".into());
        }
        let mut rows = Vec::new();
        for (t, i) in entries(&impls) {
            rows.push(vec![st(t), st(code(&get(&i, "module")?))]);
        }
        let body = head + &table(&["Target", "Module"], rows);
        out += &section("Contract", &body);
        let mut ops = String::new();
        for op in arr(&get(&d, "operations")?) {
            ops += &format!(
                "### {} ({})\n\n{} Origin: {}.\n\n",
                s(&get(&op, "title")?),
                code(&get(&op, "id")?),
                s(&get(&op, "description")?),
                origin(&op)?
            );
            let input = fields(&get(&op, "input")?)?;
            let output = code(&get(&op, "output")?);
            let errors = join(&get(&op, "errors")?, ", ");
            let timing = get(&op, "timing")?;
            let timing = format!(
                "{}, {} ms",
                s(&get(&timing, "mode")?),
                s(&get(&get(&op, "timing")?, "timeoutMs")?)
            );
            let th = get(&op, "threading")?;
            let threading = if truthy(&th) {
                format!(
                    "call {}, completion {}",
                    s(&get(&th, "call")?),
                    s(&get(&th, "completion")?)
                )
            } else {
                String::new()
            };
            ops += &table(
                &["Input", "Output", "Errors", "Timing", "Threading"],
                vec![vec![
                    st(input),
                    st(output),
                    st(errors),
                    st(timing),
                    st(threading),
                ]],
            );
            ops += &format!("\n{}", conditions(&op)?);
            ops += "\n";
        }
        out += &section("Operations", &ops);
        let sm = get(&d, "stateMachine")?;
        let title = format!("States: {}", s(&get(&sm, "title")?));
        let desc = match get(&sm, "description")? {
            None | Some(Json::Null) => String::new(),
            x => s(&x),
        };
        let body = format!(
            "{desc} Origin: {}.\n\n{}{}",
            origin(&sm)?,
            diagram(&format!("{fid}/machine"))?,
            machine(&sm)?
        );
        out += &section(&title, &body);
    }

    let fields_of = |e: &V| -> R<V> { Ok(st(fields(&get(e, "fields")?)?)) };
    if file.kind != "feature" {
        out += &section(
            "Errors",
            &elements(&get(&d, "errors")?, &[("Fields", &fields_of)])?,
        );
    }

    if file.kind == "feature" {
        let mut body = String::new();
        for u in arr(&get(&d, "useCases")?) {
            body += &format!(
                "### {} ({})\n\n{} Origin: {}.\n\n",
                s(&get(&u, "title")?),
                code(&get(&u, "id")?),
                s(&get(&u, "description")?),
                origin(&u)?
            );
            body += &table(
                &["Input", "Output", "Errors"],
                vec![vec![
                    st(fields(&get(&u, "input")?)?),
                    st(code(&get(&u, "output")?)),
                    st(join(&get(&u, "errors")?, ", ")),
                ]],
            );
            body += &format!(
                "\n{}",
                diagram(&format!("{fid}/flow/{}", s(&get(&u, "id")?)))?
            );
            let mut rows = Vec::new();
            for st_ in arr(&get(&u, "steps")?) {
                let id = code(&get(&st_, "id")?);
                let does = step_does(&st_)?;
                rows.push(vec![
                    st(id),
                    st(does),
                    get(&st_, "description")?,
                    st(origin(&st_)?),
                ]);
            }
            body += &table(&["Step", "Does", "Description", "Origin"], rows);
            body += &format!("\n{}", conditions(&u)?);
            body += "\n";
        }
        out += &section("Use cases", &body);
        let handling = |e: &V| get(e, "handling");
        let outcome = |e: &V| -> R<V> {
            let o = get(e, "outcome")?;
            Ok(st(format!(
                "{}: text {}",
                s(&get(&o, "surface")?),
                code(&get(&get(e, "outcome")?, "message")?)
            )))
        };
        out += &section(
            "Errors",
            &elements(
                &get(&d, "errors")?,
                &[
                    ("Fields", &fields_of),
                    ("Handling", &handling),
                    ("Outcome", &outcome),
                ],
            )?,
        );
        let nav = or_empty(get(&d, "navigation")?);
        let screen = |e: &V| get(e, "screen");
        let params = |e: &V| -> R<V> { Ok(st(fields(&get(e, "params")?)?)) };
        let from = |r: &V| get(r, "from");
        let to = |r: &V| get(r, "to");
        let kind = |r: &V| get(r, "kind");
        let route_params = |r: &V| -> R<V> { Ok(st(cel_map(&get(r, "params")?))) };
        let arrive = |r: &V| -> R<V> {
            let a = get(r, "onArrive")?;
            if !truthy(&a) {
                return Ok(st(""));
            }
            let w = get(&a, "with")?;
            let with = if truthy(&w) {
                format!(" with {}", cel_map(&w))
            } else {
                String::new()
            };
            Ok(st(format!(
                "send {}{with} to the screen shown again",
                s(&get(&a, "event")?)
            )))
        };
        let nav_body = diagram(&format!("{fid}/navigation"))?
            + &elements(
                &get(&nav, "entries")?,
                &[("Screen", &screen), ("Parameters", &params)],
            )?
            + "\n"
            + &elements(
                &get(&nav, "routes")?,
                &[
                    ("From", &from),
                    ("To", &to),
                    ("Kind", &kind),
                    ("Parameters", &route_params),
                    ("On arrival", &arrive),
                ],
            )?
            + "\n"
            + &elements(
                &get(&nav, "exits")?,
                &[("From", &from), ("Parameters", &params)],
            )?;
        out += &section("Navigation", &nav_body);

        for sc in arr(&get(&d, "screens")?) {
            let description = s(&get(&sc, "description")?);
            let org = origin(&sc)?;
            let params = fields(&get(&sc, "params")?)?;
            let view = get(&sc, "view")?;
            let shown = match &view {
                None | Some(Json::Null) => None,
                v => get(v, "title")?,
            };
            let shown = if truthy(&shown) {
                format!(" Title shown: {}.", code(&shown))
            } else {
                String::new()
            };
            let mut sb = format!(
                "{} Origin: {}. Parameters: {}.{shown}\n\n",
                description,
                org,
                if params.is_empty() {
                    "none".to_string()
                } else {
                    params
                }
            );
            let vs = get(&sc, "viewState")?;
            let mut rows = Vec::new();
            for f in arr(&get(&vs, "fields")?) {
                rows.push(vec![
                    st(code(&get(&f, "id")?)),
                    st(code(&get(&f, "type")?)),
                    st(code(&get(&f, "initial")?)),
                    get(&f, "description")?,
                ]);
            }
            sb += &table(&["Field", "Type", "Initial", "Description"], rows);
            let mut rows = Vec::new();
            for f in arr(&get(&get(&sc, "viewState")?, "derived")?) {
                rows.push(vec![
                    st(code(&get(&f, "id")?)),
                    st(code(&get(&f, "type")?)),
                    st(code(&get(&f, "expr")?)),
                    get(&f, "description")?,
                ]);
            }
            sb += &format!(
                "\n{}",
                table(&["Derived", "Type", "Expression", "Description"], rows)
            );
            sb += &format!(
                "\n{}{}",
                diagram(&format!("{fid}/screen/{}", s(&get(&sc, "id")?)))?,
                machine(&get(&sc, "viewState")?)?
            );
            let nodes = get(&get(&sc, "view")?, "nodes")?;
            let walked = walk_nodes(nodes.as_ref(), &[]);
            if walked.iter().any(|w| w.node.is_null()) {
                return Err("Cannot read properties of null (reading 'children')".into());
            }
            let mut rows = Vec::new();
            for w in walked {
                let node = Some(w.node.clone());
                let depth = (w.path.len() - 1) / 2;
                let id = code(&get(&node, "id")?);
                let kind = s(&get(&node, "kind")?)
                    + &if truthy(&get(&node, "role")?) {
                        format!(" ({})", s(&get(&node, "role")?))
                    } else {
                        String::new()
                    };
                let text_ = [
                    if defined(&get(&node, "text")?) {
                        format!("text {}", code(&get(&node, "text")?))
                    } else {
                        String::new()
                    },
                    if defined(&get(&node, "value")?) {
                        format!("value {}", code(&get(&node, "value")?))
                    } else {
                        String::new()
                    },
                    if truthy(&get(&node, "args")?) {
                        format!("args {}", cel_map(&get(&node, "args")?))
                    } else {
                        String::new()
                    },
                ]
                .into_iter()
                .filter(|x| !x.is_empty())
                .collect::<Vec<_>>()
                .join(", ");
                let send = get(&node, "send")?;
                let sends = if truthy(&send) {
                    let w = get(&send, "with")?;
                    format!(
                        "{}{}",
                        s(&get(&send, "event")?),
                        if truthy(&w) {
                            format!(" with {}", cel_map(&w))
                        } else {
                            String::new()
                        }
                    )
                } else {
                    String::new()
                };
                rows.push(vec![
                    st(format!("{}{id}", "· ".repeat(depth))),
                    st(kind),
                    st(text_),
                    st(code(&get(&node, "visibleWhen")?)),
                    st(code(&get(&node, "enabledWhen")?)),
                    st(sends),
                    st(node_also(&node)?),
                    get(&node, "description")?,
                ]);
            }
            sb += &format!(
                "\n### View\n\n{}",
                table(
                    &[
                        "Node",
                        "Kind",
                        "Text",
                        "Visible when",
                        "Enabled when",
                        "Sends",
                        "Also",
                        "Description"
                    ],
                    rows
                )
            );
            out += &section(
                &format!(
                    "Screen: {} ({})",
                    s(&get(&sc, "title")?),
                    code(&get(&sc, "id")?)
                ),
                &sb,
            );
        }

        let strings = get(&d, "strings")?;
        let head = format!(
            "Source language {}, catalog {}.\n\n",
            code(&get(&strings, "language")?),
            code(&get(&get(&d, "strings")?, "catalog")?)
        );
        let mut rows = Vec::new();
        for k in arr(&get(&get(&d, "strings")?, "keys")?) {
            rows.push(vec![
                st(code(&get(&k, "id")?)),
                st(join(&get(&k, "args")?, ", ")),
                get(&k, "description")?,
            ]);
        }
        out += &section(
            "Texts",
            &(head + &table(&["Key", "Placeholders", "Where"], rows)),
        );
        let covers = |x: &V| -> R<V> { Ok(st(join(&get(x, "covers")?, ", "))) };
        let listed = elements(&get(&d, "scenarios")?, &[("Covers", &covers)])?;
        let scenarios = arr(&get(&d, "scenarios")?)
            .iter()
            .map(scenario)
            .collect::<R<Vec<_>>>()?
            .join("\n");
        out += &section("Scenarios", &(listed + "\n" + &scenarios));
        let criterion = |n: &V| -> R<V> {
            let c = get(n, "criterion")?;
            Ok(st(format!(
                "{} {} {} {}",
                s(&get(&c, "metric")?),
                s(&get(&get(n, "criterion")?, "operator")?),
                s(&get(&get(n, "criterion")?, "value")?),
                s(&get(&get(n, "criterion")?, "unit")?)
            )))
        };
        out += &section(
            "Non-functional requirements",
            &elements(&get(&d, "nonFunctional")?, &[("Criterion", &criterion)])?,
        );
        let scope = |z: &V| -> R<V> { Ok(st(join(&get(z, "scope")?, ", "))) };
        let bounds = |z: &V| -> R<V> { Ok(st(join(&get(z, "bounds")?, "; "))) };
        out += &section(
            "Discretion",
            &elements(
                &get(&d, "discretion")?,
                &[("Scope", &scope), ("Bounds", &bounds)],
            )?,
        );
    }

    if file.kind == "composition" {
        let app = get(&d, "app")?;
        let body = format!(
            "{}, targets {}. Starts at {}.\n\n{}",
            s(&get(&app, "name")?),
            join(&get(&get(&d, "app")?, "targets")?, ", "),
            code(&get(&get(&d, "entry")?, "to")?),
            diagram(&format!("{fid}/wiring"))?
        );
        out += &section("App", &body);
        let feature = |f: &V| get(f, "feature");
        out += &section(
            "Features",
            &elements(&get(&d, "features")?, &[("Feature", &feature)])?,
        );
        let port = |w: &V| get(w, "port");
        let consumers = |w: &V| -> R<V> { Ok(st(join(&get(w, "consumers")?, ", "))) };
        let scope = |w: &V| get(w, "scope");
        out += &section(
            "Wiring",
            &elements(
                &get(&d, "wiring")?,
                &[
                    ("Port", &port),
                    ("Consumers", &consumers),
                    ("Scope", &scope),
                ],
            )?,
        );
        let from = |n: &V| get(n, "from");
        let to = |n: &V| get(n, "to");
        out += &section(
            "Navigation between features",
            &elements(&get(&d, "navigation")?, &[("From", &from), ("To", &to)])?,
        );
    }

    let mut rows = Vec::new();
    for p in arr(&get(&d, "profiles")?) {
        rows.push(vec![
            st(code(&get(&p, "id")?)),
            st(code(&get(&p, "version")?)),
        ]);
    }
    out += &section("Profiles", &table(&["Profile", "Version"], rows));
    out += &section("Annotations", &annotations(&d)?);
    let mut rows = Vec::new();
    for a in arr(&get(&d, "assets")?) {
        rows.push(vec![
            st(code(&get(&a, "id")?)),
            st(code(&get(&a, "path")?)),
            st(format!(
                "{} {}",
                s(&get(&a, "format")?),
                s(&get(&a, "formatVersion")?)
            )),
            st(code(&get(&a, "hash")?)),
            st(origin(&a)?),
        ]);
    }
    out += &section(
        "Assets",
        &table(&["ID", "Path", "Format", "Hash", "Origin"], rows),
    );
    let mut rows = Vec::new();
    for a in arr(&get(&d, "assumptions")?) {
        let approval = match get(&a, "approval")? {
            None | Some(Json::Null) => st("open"),
            x => x,
        };
        rows.push(vec![
            st(code(&get(&a, "id")?)),
            get(&a, "statement")?,
            approval,
        ]);
    }
    out += &section(
        "Assumptions",
        &table(&["ID", "Statement", "Approval"], rows),
    );
    let mut rows = Vec::new();
    for c in arr(&get(&d, "citations")?) {
        rows.push(vec![
            st(code(&get(&c, "id")?)),
            get(&c, "url")?,
            get(&c, "version")?,
            get(&c, "retrieved")?,
            get(&c, "excerpt")?,
        ]);
    }
    out += &section(
        "Citations",
        &table(&["ID", "URL", "Version", "Retrieved", "Excerpt"], rows),
    );
    Ok(trim_end(&out).to_string() + "\n")
}

/// What a use-case step does, in words.
fn step_does(st_: &V) -> R<String> {
    let check = get(st_, "check")?;
    if truthy(&check) {
        let head = if defined(&get(&check, "expr")?) {
            code(&get(&check, "expr")?)
        } else {
            format!(
                "{} is a valid {}",
                code(&get(&check, "value")?),
                s(&get(&check, "type")?)
            )
        };
        return Ok(format!("check {head} else {}", s(&get(&check, "else")?)));
    }
    let l = get(st_, "let")?;
    if truthy(&l) {
        return Ok(format!(
            "let {}: {} = {}",
            s(&get(&l, "name")?),
            s(&get(&l, "type")?),
            code(&get(&l, "value")?)
        ));
    }
    let call = get(st_, "call")?;
    if truthy(&call) {
        let w = get(&call, "with")?;
        let with = if truthy(&w) {
            format!(" with {}", cel_map(&w))
        } else {
            String::new()
        };
        let a = get(&call, "as")?;
        let as_ = if truthy(&a) {
            format!(" as {}", s(&a))
        } else {
            String::new()
        };
        let errs = or_empty(get(&call, "errors")?);
        let errors = if keys(&errs).is_empty() {
            String::new()
        } else {
            format!(
                "; its errors become {}",
                entries(&errs)
                    .iter()
                    .map(|(f, t)| format!("{f} → {}", s(t)))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        };
        return Ok(format!(
            "call {}{with}{as_}{errors}",
            s(&get(&call, "operation")?)
        ));
    }
    let apply = get(st_, "apply")?;
    if truthy(&apply) {
        return Ok(format!(
            "apply {} of {} to {} as {}, else {}",
            s(&get(&apply, "event")?),
            s(&get(&apply, "machine")?),
            code(&get(&apply, "to")?),
            s(&get(&apply, "as")?),
            s(&get(&apply, "else")?)
        ));
    }
    Ok(format!("return {}", code(&get(st_, "return")?)))
}

/// `writeViews` (gates/freeze.ts): the Markdown view of every IR file and the dependency graph, written under
/// `.sherpa/views/`; with the problems of each graph. Written at freeze and by `sherpa ir view`.
pub fn write_views(root: &std::path::Path) -> R<(Vec<String>, Vec<String>)> {
    use crate::graph::{graph_problems, project_dependencies, project_file, to_mermaid};
    let ws = crate::load(root)?;
    let paths = sherpa_store::store::Paths::new(root);
    let mut written = Vec::new();
    let mut problems = Vec::new();
    let put = |path: &std::path::Path, text: &str| {
        sherpa_store::store::write_text(path, text.as_bytes())
            .map_err(|e| format!("{}: {e}", path.display()))
    };
    for file in &ws.files {
        for g in project_file(file)? {
            problems.extend(graph_problems(&g)?);
        }
        let name = std::path::Path::new(&file.path)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let path = paths.view(&name);
        put(&path, &to_markdown(file)?)?;
        written.push(ws.rel(&path));
    }
    let dependencies = project_dependencies(&ws)?;
    problems.extend(graph_problems(&dependencies)?);
    let path = paths.dir().join("views").join("dependencies.md");
    put(
        &path,
        &format!(
            "<!-- Generated by sherpa. Do not edit: change the IR. -->\n\n# Dependencies\n\n```mermaid\n{}\n```\n",
            to_mermaid(&dependencies)?
        ),
    )?;
    written.push(ws.rel(&path));
    Ok((written, problems))
}
