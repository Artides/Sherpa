//! Spike: JSON Schema from Rust types (`schemars`) and validation with located errors (`jsonschema`).

use schemars::{JsonSchema, schema_for};
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct UseCase {
    id: String,
    steps: Vec<Step>,
}

/// A step is one of five kinds, tagged by its key.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
enum Step {
    Check { expr: String, error: String },
    Let { name: String, expr: String },
    Call { port: String, op: String },
    Return(String),
}

#[test]
fn generated_schema_validates_with_pointers() {
    let schema = serde_json::to_value(schema_for!(UseCase)).unwrap();
    println!("{}", serde_json::to_string_pretty(&schema).unwrap());
    let validator = jsonschema::validator_for(&schema).unwrap();
    let bad = json!({"id": 3, "steps": [{"check": {"expr": "x"}}, {"call": {"port": "p", "op": "o", "extra": 1}}, {"nope": 1}], "more": true});
    for e in validator.iter_errors(&bad) {
        println!("{} at {} (schema {}): {}", e.kind().keyword(), e.instance_path(), e.schema_path(), e);
    }
    let good = json!({"id": "add", "steps": [{"let": {"name": "n", "expr": "1"}}, {"return": "n"}]});
    assert!(validator.is_valid(&good));
    let parsed: UseCase = serde_json::from_value(good).unwrap();
    assert_eq!(parsed.steps.len(), 2);
}
