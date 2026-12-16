//! FS-IR-07: every value valid against a kind's schema deserializes into the typed model, and its
//! serialization is valid again. Values are generated at random from the generated schemas.
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration-test helpers fail the test by panicking"
)]

use proptest::strategy::{Strategy, ValueTree};
use proptest::test_runner::{RngAlgorithm, TestRng, TestRunner};
use serde_json::{Map, Value, json};
use sherpa_ir::load::validate;
use sherpa_ir::schema::schema;
use sherpa_ir::{IrFile, Kind};

const DEPTH: usize = 7;

struct Gen<'a> {
    root: &'a Value,
    runner: TestRunner,
}

impl Gen<'_> {
    fn rng(&mut self) -> &mut TestRng {
        self.runner.rng()
    }

    fn below(&mut self, n: usize) -> usize {
        use proptest::prelude::Rng as _;
        self.rng().next_u32() as usize % n.max(1)
    }

    fn coin(&mut self) -> bool {
        self.below(2) == 0
    }

    fn resolve<'s>(&'s self, s: &'s Value) -> &'s Value {
        match s.get("$ref").and_then(Value::as_str) {
            Some(r) => {
                let name = r.trim_start_matches("#/$defs/");
                &self.root["$defs"][name]
            }
            None => s,
        }
    }

    fn string(&mut self, s: &Value) -> Value {
        let max = s.get("maxLength").and_then(Value::as_u64);
        let min = s.get("minLength").and_then(Value::as_u64).unwrap_or(1);
        let pattern = s.get("pattern").and_then(Value::as_str).map_or_else(
            || format!("[a-z]{{{min},{}}}", max.unwrap_or(8).min(12)),
            |p| {
                let p = p.trim_start_matches('^').trim_end_matches('$');
                match (p.strip_suffix('+'), max) {
                    (Some(base), Some(max)) => format!("{base}{{{min},{}}}", max.min(40)),
                    (Some(base), None) => format!("{base}{{1,20}}"),
                    _ => p.to_owned(),
                }
            },
        );
        let strategy =
            proptest::string::string_regex(&pattern).unwrap_or_else(|e| panic!("{pattern}: {e}"));
        Value::String(strategy.new_tree(&mut self.runner).unwrap().current())
    }

    fn value(&mut self, s: &Value, depth: usize) -> Value {
        let s = self.resolve(s).clone();
        if let Some(c) = s.get("const") {
            return c.clone();
        }
        if let Some(Value::Array(options)) = s.get("enum") {
            let i = self.below(options.len());
            return options[i].clone();
        }
        for key in ["oneOf", "anyOf"] {
            if let Some(Value::Array(branches)) = s.get(key) {
                let i = self.below(branches.len());
                let mut branch = branches[i].clone();
                // Sibling keywords apply to every branch.
                if let (Value::Object(b), Value::Object(outer)) = (&mut branch, &s) {
                    for (k, v) in outer {
                        if k != key && k != "description" {
                            b.entry(k.clone()).or_insert_with(|| v.clone());
                        }
                    }
                }
                return self.value(&branch, depth);
            }
        }
        let ty = match s.get("type") {
            Some(Value::Array(types)) => {
                let i = self.below(types.len());
                types[i].as_str().unwrap_or("null").to_owned()
            }
            Some(Value::String(t)) => t.clone(),
            _ if s.get("properties").is_some() => "object".into(),
            _ => "string".into(),
        };
        match ty.as_str() {
            "null" => Value::Null,
            "boolean" => Value::Bool(self.coin()),
            "integer" => json!(self.below(1000)),
            "number" => json!(f64::from(u32::try_from(self.below(1000)).unwrap_or(0)) / 4.0),
            "string" => self.string(&s),
            "array" => {
                let min = s
                    .get("minItems")
                    .and_then(Value::as_u64)
                    .and_then(|m| usize::try_from(m).ok())
                    .unwrap_or(0);
                let extra = if depth >= DEPTH { 0 } else { self.below(3) };
                let items = s.get("items").cloned().unwrap_or(json!({}));
                Value::Array(
                    (0..min + extra)
                        .map(|_| self.value(&items, depth + 1))
                        .collect(),
                )
            }
            "object" => self.object(&s, depth),
            other => panic!("type {other}"),
        }
    }

    fn object(&mut self, s: &Value, depth: usize) -> Value {
        let mut out = Map::new();
        let required: Vec<String> =
            s.get("required")
                .and_then(Value::as_array)
                .map_or_else(Vec::new, |r| {
                    r.iter()
                        .filter_map(|x| x.as_str().map(str::to_owned))
                        .collect()
                });
        if let Some(Value::Object(props)) = s.get("properties") {
            for (name, p) in props {
                let wanted = required.contains(name) || (depth < DEPTH && self.coin());
                if wanted {
                    let v = self.value(p, depth + 1);
                    out.insert(name.clone(), v);
                }
            }
        } else if let Some(extra) = s.get("additionalProperties").filter(|a| a.is_object()) {
            let n = if depth >= DEPTH { 0 } else { self.below(3) };
            for i in 0..n {
                let v = self.value(extra, depth + 1);
                out.insert(format!("k{i}"), v);
            }
        }
        Value::Object(out)
    }
}

// spec: FS-IR-07
#[test]
fn fs_ir_07_schema_valid_values_deserialize() {
    for kind in [Kind::Domain, Kind::Port, Kind::Feature, Kind::Composition] {
        let root = schema(kind);
        let mut generator = Gen {
            root: &root,
            runner: TestRunner::new_with_rng(
                proptest::test_runner::Config::default(),
                TestRng::deterministic_rng(RngAlgorithm::ChaCha),
            ),
        };
        let mut valid = 0;
        for _ in 0..300 {
            let value = generator.value(&root, 0);
            if !validate(kind, &value).is_empty() {
                continue;
            }
            valid += 1;
            let file = IrFile::from_json(kind, value.clone())
                .unwrap_or_else(|e| panic!("{}: {e}\n{value:#}", kind.name()));
            let back = file.to_json().unwrap();
            let failures = validate(kind, &back);
            if !failures.is_empty() {
                let at = &failures[0].0;
                panic!(
                    "{}: {failures:?}\nin:  {}\nout: {}",
                    kind.name(),
                    value.pointer(at).map_or_else(String::new, Value::to_string),
                    back.pointer(at).map_or_else(String::new, Value::to_string)
                );
            }
        }
        assert!(
            valid >= 30,
            "{}: only {valid} of 300 generated values were valid",
            kind.name()
        );
    }
}
