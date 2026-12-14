//! The storyboard's model from the IR (plan 7.7): the composition (features, entry, navigation between features) and each
//! feature (screens with their states and semantic view, routes, entries), read with `ir.read` and the problems `ir.check`
//! reports. The engine serves no structure of an IR (F-17, F-23), so the IDE reads the YAML it was served; every datum
//! derived that way is listed in F-23. What cannot be drawn is said, never guessed: a route to a screen that does not
//! exist is dropped and named, a composed feature the project does not hold is an empty cluster and named.

use std::collections::BTreeMap;

use ide_canvas::model::{AppLink, Feature, Problem, Route, Screen, Story, ViewNode};
use serde_json::{Value, json};

use crate::acts::{ActError, Acts};
use crate::ir::Diagnostic;
use crate::yaml;

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn items(v: &Value, path: &[&str]) -> Vec<Value> {
    let mut at = v;
    for k in path {
        match at.get(*k) {
            Some(n) => at = n,
            None => return Vec::new(),
        }
    }
    at.as_array().cloned().unwrap_or_default()
}

/// The nodes of a semantic view, flattened in reading order.
fn view_nodes(nodes: &[Value], depth: usize, out: &mut Vec<ViewNode>) {
    for n in nodes {
        let label = ["text", "title", "value", "id"].iter().map(|k| s(n, k)).find(|t| !t.is_empty()).unwrap_or_default();
        out.push(ViewNode { id: s(n, "id"), kind: s(n, "kind"), label, depth, conditional: n.get("visibleWhen").is_some() });
        view_nodes(&items(n, &["children"]), depth + 1, out);
    }
}

/// One feature from its IR as JSON; routes and entries that name no screen are dropped and become problems.
pub fn feature(ir: &str, doc: &Value, problems: &mut Vec<Problem>) -> Feature {
    let screens: Vec<Screen> = items(doc, &["screens"])
        .iter()
        .map(|sc| {
            let id = s(sc, "id");
            let mut view = Vec::new();
            view_nodes(&items(sc, &["view", "nodes"]), 0, &mut view);
            Screen {
                title: Some(s(sc, "title")).filter(|t| !t.is_empty()).unwrap_or_else(|| id.clone()),
                states: items(sc, &["viewState", "states"]).iter().map(|st| s(st, "id")).collect(),
                view,
                address: format!("screens/{id}"),
                id,
            }
        })
        .collect();
    let known = |id: &str| screens.iter().any(|sc| sc.id == id);
    let mut routes = Vec::new();
    for r in items(doc, &["navigation", "routes"]) {
        let route = Route {
            id: s(&r, "id"),
            from: s(&r, "from"),
            to: s(&r, "to"),
            kind: s(&r, "kind"),
            title: Some(s(&r, "title")).filter(|t| !t.is_empty()).unwrap_or_else(|| s(&r, "id")),
            address: format!("navigation/routes/{}", s(&r, "id")),
        };
        let missing: Vec<&str> = [route.from.as_str(), route.to.as_str()].into_iter().filter(|x| !known(x)).collect();
        if missing.is_empty() {
            routes.push(route);
        } else {
            problems.push(Problem {
                ir: ir.into(),
                address: Some(route.address.clone()),
                message: format!("The route {} names {}, which is no screen of {ir}: it is not drawn.", route.id, missing.join(" and ")),
            });
        }
    }
    let mut entries = Vec::new();
    for e in items(doc, &["navigation", "entries"]) {
        let screen = s(&e, "screen");
        if known(&screen) {
            entries.push(screen);
        } else {
            problems.push(Problem {
                ir: ir.into(),
                address: Some(format!("navigation/entries/{}", s(&e, "id"))),
                message: format!("The entry {} opens on {screen}, which is no screen of {ir}.", s(&e, "id")),
            });
        }
    }
    if screens.is_empty() {
        problems.push(Problem { ir: ir.into(), address: None, message: format!("{ir} has no screens: its cluster is empty.") });
    }
    Feature {
        ir: ir.into(),
        composed_as: None,
        title: Some(s(doc, "title")).filter(|t| !t.is_empty()).unwrap_or_else(|| ir.into()),
        screens,
        routes,
        entries,
        address: None,
    }
}

/// The story from the composition's and the features' IR as JSON (`None` when a file could not be read) and the problems
/// the engine reports for each file.
pub fn story(
    composition: Option<(&str, Option<&Value>)>,
    features: &[(&str, Option<&Value>)],
    diagnostics: &BTreeMap<String, Vec<Diagnostic>>,
) -> Story {
    let mut story = Story::default();
    let mut problems = Vec::new();
    for (ir, doc) in features {
        match doc {
            Some(doc) => story.features.push(feature(ir, doc, &mut problems)),
            None => {
                problems.push(Problem {
                    ir: ir.to_string(),
                    address: None,
                    message: format!("{ir} could not be read as YAML: its cluster is empty."),
                });
                story.features.push(Feature {
                    ir: ir.to_string(),
                    composed_as: None,
                    title: ir.to_string(),
                    screens: vec![],
                    routes: vec![],
                    entries: vec![],
                    address: None,
                });
            }
        }
    }
    if let Some((cid, doc)) = composition {
        story.composition = Some(cid.to_string());
        match doc {
            None => problems.push(Problem {
                ir: cid.into(),
                address: None,
                message: format!("{cid} could not be read as YAML: the app level shows the features alone."),
            }),
            Some(doc) => {
                story.app = doc.get("app").map(|a| s(a, "name")).filter(|n| !n.is_empty());
                let alias: BTreeMap<String, String> = items(doc, &["requires"]).iter().map(|r| (s(r, "as"), s(r, "ir"))).collect();
                let mut order = Vec::new();
                for f in items(doc, &["features"]) {
                    let (id, a) = (s(&f, "id"), s(&f, "feature"));
                    let address = format!("features/{id}");
                    let Some(ir) = alias.get(&a) else {
                        problems.push(Problem {
                            ir: cid.into(),
                            address: Some(address),
                            message: format!("The feature {id} names {a}, which the composition does not require."),
                        });
                        continue;
                    };
                    match story.features.iter_mut().find(|x| &x.ir == ir) {
                        Some(x) => {
                            x.composed_as = Some(id.clone());
                            x.address = Some(address);
                            let t = s(&f, "title");
                            if !t.is_empty() {
                                x.title = t;
                            }
                        }
                        None => {
                            problems.push(Problem {
                                ir: cid.into(),
                                address: Some(address.clone()),
                                message: format!(
                                    "The composition composes {ir} as {id}, and the project holds no such feature: its cluster is empty."
                                ),
                            });
                            story.features.push(Feature {
                                ir: ir.clone(),
                                composed_as: Some(id.clone()),
                                title: format!("{} (missing)", s(&f, "title")),
                                screens: vec![],
                                routes: vec![],
                                entries: vec![],
                                address: Some(address),
                            });
                        }
                    }
                    order.push(ir.clone());
                }
                // Composed features first, in the composition's order; the others after.
                story.features.sort_by_key(|f| order.iter().position(|o| *o == f.ir).unwrap_or(usize::MAX));
                let feature_of = |r: &str| r.split_once('.').and_then(|(a, _)| alias.get(a).cloned());
                if let Some(entry) = doc.get("entry") {
                    match feature_of(&s(entry, "to")) {
                        Some(to) => story.links.push(AppLink {
                            from: None,
                            to,
                            title: Some(s(entry, "title")).filter(|t| !t.is_empty()).unwrap_or_else(|| "Start".into()),
                            address: "entry".into(),
                        }),
                        None => problems.push(Problem {
                            ir: cid.into(),
                            address: Some("entry".into()),
                            message: format!("The app starts at {}, which no required feature provides.", s(entry, "to")),
                        }),
                    }
                }
                for n in items(doc, &["navigation"]) {
                    let address = format!("navigation/{}", s(&n, "id"));
                    match (feature_of(&s(&n, "from")), feature_of(&s(&n, "to"))) {
                        (Some(from), Some(to)) => story.links.push(AppLink {
                            from: Some(from),
                            to,
                            title: Some(s(&n, "title")).filter(|t| !t.is_empty()).unwrap_or_else(|| s(&n, "id")),
                            address,
                        }),
                        _ => problems.push(Problem {
                            ir: cid.into(),
                            address: Some(address),
                            message: format!("The link {} names a feature the composition does not require.", s(&n, "id")),
                        }),
                    }
                }
            }
        }
    }
    // What the engine reports against each file, said once per file: the canvas draws what it can.
    for (ir, list) in diagnostics {
        let errors: Vec<&Diagnostic> = list.iter().filter(|d| d.severity == "error").collect();
        if let Some(first) = errors.first() {
            problems.push(Problem {
                ir: ir.clone(),
                address: None,
                message: format!(
                    "The engine's check fails for {ir} ({} error(s); first: {}): the canvas draws what it can read.",
                    errors.len(),
                    first.message
                ),
            });
        }
    }
    story.problems = problems;
    story
}

impl Acts {
    /// Reads the storyboard: the composition and every feature with `ir.read`, and `ir.check` for their problems.
    /// `irs` is the project's IR list as (id, kind, path).
    pub async fn story(&self, irs: &[(String, String, String)]) -> Result<Story, ActError> {
        let read = |id: String| async move {
            let r = self.call_read("ir.read", json!({"id": id})).await?;
            Ok::<_, ActError>(yaml::to_json(r["text"].as_str().unwrap_or_default()).ok())
        };
        let mut features = Vec::new();
        let mut composition = None;
        for (id, kind, _) in irs {
            match kind.as_str() {
                "feature" => features.push((id.clone(), read(id.clone()).await?)),
                "composition" if composition.is_none() => composition = Some((id.clone(), read(id.clone()).await?)),
                _ => {}
            }
        }
        let check = self.ir_check().await?;
        let mut diagnostics: BTreeMap<String, Vec<Diagnostic>> = BTreeMap::new();
        for d in check.diagnostics {
            if let Some((id, ..)) = irs.iter().find(|(_, _, path)| *path == d.file) {
                diagnostics.entry(id.clone()).or_default().push(d);
            }
        }
        let fs: Vec<(&str, Option<&Value>)> = features.iter().map(|(i, d)| (i.as_str(), d.as_ref())).collect();
        Ok(story(composition.as_ref().map(|(i, d)| (i.as_str(), d.as_ref())), &fs, &diagnostics))
    }

    /// The scenarios whose steps show a screen (`ir.views`), for the screen level.
    pub async fn screen_scenarios(&self, feature: &str, screen: &str) -> Result<Vec<String>, ActError> {
        let v = self.call_read("ir.views", json!({"id": feature})).await?;
        Ok(items(&v, &["scenarios"])
            .iter()
            .filter(|sc| items(sc, &["steps"]).iter().any(|st| s(st, "screen") == screen))
            .map(|sc| s(sc, "id"))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(text: &str) -> Value {
        yaml::to_json(text).unwrap()
    }

    #[test]
    fn a_feature_with_no_screens_and_a_route_to_nowhere_are_said() {
        let mut problems = Vec::new();
        let f = feature(
            "x.feature",
            &doc("title: X\nscreens: []\nnavigation:\n  routes:\n    - {id: r, from: A, to: B, kind: push}\n"),
            &mut problems,
        );
        assert!(f.screens.is_empty() && f.routes.is_empty());
        assert!(problems.iter().any(|p| p.message.contains("no screens")));
        assert!(problems.iter().any(|p| p.message.contains("route r") && p.address.as_deref() == Some("navigation/routes/r")));
    }

    #[test]
    fn a_composed_feature_the_project_does_not_hold_is_an_empty_cluster() {
        let comp = doc(
            "app: {name: A}\nrequires:\n  - {ir: a.feature, as: a}\n  - {ir: gone.feature, as: g}\nfeatures:\n  - {id: fa, feature: a, title: A}\n  - {id: fg, feature: g, title: Gone}\nentry: {to: a.main}\nnavigation:\n  - {id: n1, from: a.done, to: g.main}\n",
        );
        let a = doc("title: A\nscreens:\n  - {id: S, title: S}\nnavigation:\n  entries:\n    - {id: main, screen: S}\n");
        let story = story(Some(("a.app", Some(&comp))), &[("a.feature", Some(&a))], &BTreeMap::new());
        assert_eq!(story.features.iter().map(|f| f.ir.as_str()).collect::<Vec<_>>(), vec!["a.feature", "gone.feature"]);
        assert!(story.feature("gone.feature").unwrap().screens.is_empty());
        assert!(story.problems.iter().any(|p| p.message.contains("holds no such feature")));
        assert_eq!(story.links.len(), 2);
        assert_eq!(story.app.as_deref(), Some("A"));
    }
}
