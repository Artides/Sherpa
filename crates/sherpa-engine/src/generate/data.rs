//! The bytes of data units (FS-PACK-17, FS-GEN-08): the stored oracles of the frozen version
//! without their provenance, and bound assets as they are.

use std::path::Path;

use serde_json::{Map, Value};
use sherpa_base::{Diagnostic, RuleId};
use sherpa_ir::project::Snapshot;
use sherpa_pack::model::DataSet;
use sherpa_pack::scope::Item;
use sherpa_pack::units::Unit;
use sherpa_sem::oracle::Oracle;

/// The name of a data set, as the key records it.
#[must_use]
pub const fn kind(set: DataSet) -> &'static str {
    match set {
        DataSet::Vectors => "vectors",
        DataSet::Walks => "walks",
        DataSet::FeatureVectors => "featureVectors",
        DataSet::ContractCases => "contractCases",
        DataSet::Views => "views",
        DataSet::Api => "api",
        DataSet::Asset => "asset",
    }
}

fn missing(unit: &Unit, what: &str) -> Box<Diagnostic> {
    Box::new(
        Diagnostic::error(RuleId::new("gen/data"))
            .with("unit", unit.id.clone())
            .with("missing", what.to_owned()),
    )
}

/// A stored oracle of `id` at `version`, without `version` and `hash` (FS-GEN-08).
fn stored(root: &Path, id: &str, version: &str, oracle: Oracle) -> Option<Map<String, Value>> {
    let path = root.join(".sherpa").join(oracle.path(id, version));
    let text = std::fs::read_to_string(path).ok()?;
    let Value::Object(mut map) = serde_json::from_str(&text).ok()? else {
        return None;
    };
    map.remove("version");
    map.remove("hash");
    Some(map)
}

/// The `view` of every record of `runs`, each run kept with its ID when it has one.
fn views_of(runs: Option<&Value>) -> Value {
    let Some(Value::Array(runs)) = runs else {
        return Value::Array(Vec::new());
    };
    Value::Array(
        runs.iter()
            .map(|run| {
                let views: Vec<Value> =
                    run.get("records")
                        .and_then(Value::as_array)
                        .map_or_else(Vec::new, |rs| {
                            rs.iter()
                                .map(|r| r.get("view").cloned().unwrap_or(Value::Null))
                                .collect()
                        });
                let mut out = Map::new();
                if let Some(id) = run.get("id") {
                    out.insert("id".to_owned(), id.clone());
                }
                out.insert("views".to_owned(), Value::Array(views));
                Value::Object(out)
            })
            .collect(),
    )
}

fn canonical(value: &Value, unit: &Unit) -> Result<Vec<u8>, Box<Diagnostic>> {
    sherpa_base::to_canonical_file(value)
        .map(String::into_bytes)
        .map_err(|e| missing(unit, &e.to_string()))
}

/// The bytes of the data unit `unit`, read from the project at `root` and the frozen `view`.
///
/// # Errors
///
/// `gen/data` naming what is missing: a stored oracle, an asset, or a data set this engine does
/// not compute yet.
pub fn bytes(root: &Path, view: &Snapshot, unit: &Unit) -> Result<Vec<u8>, Box<Diagnostic>> {
    let set = unit.decl.data.ok_or_else(|| missing(unit, "data"))?;
    let (id, version) = unit.ir.clone().ok_or_else(|| missing(unit, "ir"))?;
    let oracle = |id: &str, version: &str, o: Oracle| {
        stored(root, id, version, o)
            .ok_or_else(|| missing(unit, &format!(".sherpa/{}", o.path(id, version))))
    };
    match set {
        DataSet::Vectors => canonical(
            &Value::Object(oracle(&id, &version, Oracle::Vectors)?),
            unit,
        ),
        DataSet::Walks => canonical(&Value::Object(oracle(&id, &version, Oracle::Walks)?), unit),
        DataSet::FeatureVectors => {
            let Some(Item::Feature { ir, .. }) = &unit.scope.item else {
                return Err(missing(unit, "item"));
            };
            let v = view
                .working
                .get(ir)
                .map(|e| e.ir.header().version.to_string())
                .ok_or_else(|| missing(unit, ir))?;
            canonical(&Value::Object(oracle(ir, &v, Oracle::Vectors)?), unit)
        }
        DataSet::ContractCases => {
            let vectors = oracle(&id, &version, Oracle::Vectors)?;
            let mut out = Map::new();
            for k in ["oracle", "ir", "cases"] {
                out.insert(k.to_owned(), vectors.get(k).cloned().unwrap_or(Value::Null));
            }
            canonical(&Value::Object(out), unit)
        }
        DataSet::Views => {
            let vectors = oracle(&id, &version, Oracle::Vectors)?;
            let walks = oracle(&id, &version, Oracle::Walks)?;
            let mut out = Map::new();
            out.insert("ir".to_owned(), Value::String(id.clone()));
            out.insert("scenarios".to_owned(), views_of(vectors.get("scenarios")));
            out.insert("walks".to_owned(), views_of(walks.get("walks")));
            canonical(&Value::Object(out), unit)
        }
        DataSet::Api => Err(missing(unit, "the library surface (13-targets-release)")),
        DataSet::Asset => {
            let Some(Item::Icon { asset, .. }) = &unit.scope.item else {
                return Err(missing(unit, "item"));
            };
            let entry = view.working.get(&id).ok_or_else(|| missing(unit, &id))?;
            let path = entry
                .ir
                .header()
                .assets
                .iter()
                .find(|a| &a.meta.id == asset)
                .map(|a| a.path.clone())
                .ok_or_else(|| missing(unit, asset))?;
            std::fs::read(root.join(&path)).map_err(|_| missing(unit, &path))
        }
    }
}
