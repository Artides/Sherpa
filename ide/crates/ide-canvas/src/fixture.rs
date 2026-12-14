//! A synthetic story for the I7 criterion (10 features, 50 screens) and for measuring the canvas in the window
//! (`SHERPA_IDE_CANVAS_BENCH=10x5`). Never read from a project.

use crate::model::{AppLink, Feature, Route, Screen, Story, ViewNode};

fn screen(id: &str) -> Screen {
    Screen {
        id: id.into(),
        title: id.into(),
        states: vec!["shown".into()],
        // As busy as a real screen: every kind of node, one nested.
        view: [
            ("text", 0, false),
            ("input", 0, false),
            ("message", 0, true),
            ("action", 1, true),
            ("list", 0, false),
            ("action", 1, false),
            ("progress", 0, true),
            ("action", 0, false),
        ]
        .iter()
        .enumerate()
        .map(|(i, (kind, depth, conditional))| ViewNode {
            id: format!("n{i}"),
            kind: kind.to_string(),
            label: format!("{kind} {i}"),
            depth: *depth,
            conditional: *conditional,
        })
        .collect(),
        address: format!("screens/{id}"),
    }
}

fn route(id: &str, from: &str, to: &str, kind: &str) -> Route {
    Route {
        id: id.into(),
        from: from.into(),
        to: to.into(),
        kind: kind.into(),
        title: id.into(),
        address: format!("navigation/routes/{id}"),
    }
}

/// `features` features of `screens` screens each, chained, with a back link and parallel links.
pub fn synthetic(features: usize, screens: usize) -> Story {
    let mut story = Story { composition: Some("big.app".into()), app: Some("Big".into()), ..Default::default() };
    for f in 0..features {
        let ir = format!("f{f}.feature");
        let ids: Vec<String> = (0..screens).map(|s| format!("S{f}x{s}")).collect();
        let mut routes = Vec::new();
        for s in 1..screens {
            routes.push(route(&format!("r{s}"), &ids[s - 1], &ids[s], "push"));
            routes.push(route(&format!("b{s}"), &ids[s], &ids[s - 1], "back"));
        }
        if screens > 2 {
            routes.push(route("skip", &ids[0], &ids[2], "push"));
            routes.push(route("skip2", &ids[0], &ids[2], "modal"));
        }
        story.features.push(Feature {
            ir: ir.clone(),
            composed_as: Some(format!("f{f}")),
            title: format!("Feature {f}"),
            screens: ids.iter().map(|i| screen(i)).collect(),
            routes,
            entries: vec![ids[0].clone()],
            address: Some(format!("features/f{f}")),
        });
        story.links.push(AppLink {
            from: if f == 0 { None } else { Some(format!("f{}.feature", f - 1)) },
            to: ir,
            title: "to".into(),
            address: if f == 0 { "entry".into() } else { format!("navigation/n{f}") },
        });
    }
    story
}
