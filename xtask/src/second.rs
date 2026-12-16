//! The second oracle of CEL (S7-R2, SR-3, 0201): the property suite's `cel.eval` requests evaluated by the `cel` crate 0.16
//! and compared with the TypeScript oracle's answers. Informational, never a gate: the port follows cel-js (0194), and this
//! counts where cel-js departs from CEL as another implementation reads it.
use base64::Engine;
use cel::objects::{Key, Map};
use cel::{Context, Program, Value};
use serde_json::{Value as J, json};
use std::collections::HashMap;
use std::sync::Arc;

fn conv(t: &str, v: &J) -> Option<Value> {
    Some(match (t, v) {
        (_, J::Null) => Value::Null,
        ("int", J::Number(n)) => match n.as_i64() {
            Some(i) => Value::Int(i),
            None => Value::Float(n.as_f64()?),
        },
        ("double", J::Number(n)) => Value::Float(n.as_f64()?),
        (_, J::String(s)) if t == "bytes" => Value::Bytes(Arc::new(
            base64::engine::general_purpose::STANDARD.decode(s).ok()?,
        )),
        (_, J::String(s)) if t == "timestamp" => {
            Value::Timestamp(chrono::DateTime::parse_from_rfc3339(s).ok()?)
        }
        (_, J::String(s)) if t == "duration" => {
            let secs: f64 = s.strip_suffix('s')?.parse().ok()?;
            Value::Duration(chrono::Duration::nanoseconds((secs * 1e9).round() as i64))
        }
        (_, J::String(s)) => Value::String(Arc::new(s.clone())),
        (_, J::Bool(b)) => Value::Bool(*b),
        (_, J::Number(n)) => Value::Float(n.as_f64()?),
        (_, J::Array(a)) => {
            let inner = t
                .strip_prefix("list<")
                .and_then(|x| x.strip_suffix('>'))
                .unwrap_or("unit");
            Value::List(Arc::new(
                a.iter()
                    .map(|x| conv(inner, x))
                    .collect::<Option<Vec<_>>>()?,
            ))
        }
        (_, J::Object(o)) => {
            let inner = t
                .strip_prefix("map<string, ")
                .and_then(|x| x.strip_suffix('>'))
                .unwrap_or("unit");
            let mut m = HashMap::new();
            for (k, x) in o {
                m.insert(Key::String(Arc::new(k.clone())), conv(inner, x)?);
            }
            Value::Map(Map { map: Arc::new(m) })
        }
    })
}

fn out(v: &Value) -> Option<J> {
    Some(match v {
        Value::Null => J::Null,
        Value::Bool(b) => json!(b),
        Value::Int(i) => json!(i),
        Value::UInt(_) => json!({}),
        Value::Float(f) => {
            if f.is_finite() {
                serde_json::from_str(&format!("{f:?}")).ok()?
            } else {
                J::Null
            }
        }
        Value::String(s) => json!(s.as_str()),
        Value::Bytes(b) => json!(base64::engine::general_purpose::STANDARD.encode(&**b)),
        Value::List(l) => J::Array(l.iter().map(out).collect::<Option<_>>()?),
        Value::Map(m) => {
            let mut o = serde_json::Map::new();
            for (k, x) in m.map.iter() {
                let key = match k {
                    Key::String(s) => s.to_string(),
                    Key::Int(i) => i.to_string(),
                    Key::Uint(u) => u.to_string(),
                    Key::Bool(b) => b.to_string(),
                };
                o.insert(key, out(x)?);
            }
            J::Object(o)
        }
        Value::Timestamp(t) => json!(
            t.with_timezone(&chrono::Utc)
                .to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
                .replace(".000Z", "Z")
        ),
        Value::Duration(d) => {
            let ns = d.num_nanoseconds()? as i128;
            let abs = ns.abs();
            let frac = format!("{:09}", abs % 1_000_000_000);
            let frac = frac.trim_end_matches('0');
            json!(format!(
                "{}{}{}s",
                if ns < 0 { "-" } else { "" },
                abs / 1_000_000_000,
                if frac.is_empty() {
                    String::new()
                } else {
                    format!(".{frac}")
                }
            ))
        }
        _ => return None,
    })
}

/// Counts how the oracle's answers and `cel` 0.16's compare, and prints a few of each kind of difference.
pub fn compare(requests: &[J], answers: &HashMap<String, J>) {
    let mut counts: std::collections::BTreeMap<&str, usize> = Default::default();
    let mut shown: HashMap<&str, usize> = HashMap::new();
    for r in requests {
        let Some(a) = answers.get(&r["id"].to_string()) else {
            continue;
        };
        let mut ctx = Context::default();
        let mut ok = true;
        for (name, t) in r["scope"].as_object().into_iter().flatten() {
            match r["values"]
                .get(name)
                .and_then(|v| conv(t.as_str().unwrap_or("unit"), v))
            {
                Some(v) => ctx.add_variable_from_value(name.clone(), v),
                None => ok = false,
            }
        }
        if !ok {
            *counts
                .entry("skipped (a value cel 0.16 is not given)")
                .or_default() += 1;
            continue;
        }
        let expr = r["expr"].as_str().unwrap_or_default().to_string();
        let got = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            Program::compile(&expr)
                .ok()
                .map(|p| p.execute(&ctx).ok().and_then(|v| out(&v)))
        }));
        let got = got.ok().flatten().flatten();
        let kind = match (a["ok"] == J::Bool(true), &got) {
            (true, Some(v)) if *v == a["result"] => "same value",
            (true, Some(_)) => "different values",
            (false, None) => "both refuse",
            (true, None) => "cel-js answers, cel 0.16 refuses",
            (false, Some(_)) => "cel-js refuses, cel 0.16 answers",
        };
        *counts.entry(kind).or_default() += 1;
        let n = shown.entry(kind).or_default();
        if kind != "same value" && kind != "both refuse" && *n < 4 {
            *n += 1;
            println!(
                "[{kind}] {}\n    cel-js: {}\n    cel:    {}",
                expr.chars().take(110).collect::<String>(),
                a,
                got.map(|g| g.to_string()).unwrap_or("error".into())
            );
        }
    }
    for (k, v) in counts {
        println!("{k}: {v}");
    }
}
