//! D7, a composition's components; D8, its deployment on each target; D9, the packages of the
//! project and the `requires` between them.

use std::collections::BTreeMap;

use sherpa_ir::IrFile;
use sherpa_ir::link::Links;
use sherpa_ir::model::composition::CompositionBody;
use sherpa_ir::project::{Entry, Snapshot};
use sherpa_ir::report::join;

use crate::build::{Builder, element_id, source};
use crate::class::word;
use crate::model::{Diagram, DiagramKind, EdgeEnd, EdgeKind, Label, NodeKind, Stereotype};

/// The composition's body.
const fn body(entry: &Entry) -> Option<&CompositionBody> {
    match &entry.ir {
        IrFile::Composition(c) => Some(&c.body),
        _ => None,
    }
}

/// The node of the composed feature an alias or `alias.entry` names.
fn feature_node(entry: &Entry, body: &CompositionBody, name: &str) -> Option<String> {
    let alias = name.split_once('.').map_or(name, |(a, _)| a);
    body.features
        .iter()
        .position(|f| f.feature == alias)
        .map(|i| element_id(entry, &join("/features", i)))
}

/// D7: the component diagram of a composition.
#[must_use]
pub fn components(entry: &Entry) -> Option<Diagram> {
    let body = body(entry)?;
    let mut b = Builder::new(
        entry,
        DiagramKind::Component,
        None,
        format!("{}: components", body.app.name),
    );
    let system = b.synthetic("subsystem");
    b.group(&system, &body.app.name, vec![Stereotype::Subsystem], None);
    for (i, f) in body.features.iter().enumerate() {
        b.element(
            entry,
            &join("/features", i),
            NodeKind::Component,
            &f.feature,
            &f.meta.title,
        )
        .stereotypes(&[Stereotype::Component])
        .group(&system);
    }
    for (i, w) in body.wiring.iter().enumerate() {
        let wp = join("/wiring", i);
        let port = b.synthetic(&format!("port/{}", w.port));
        if !b.has(&port) {
            b.node(port.clone(), NodeKind::Component, &w.port)
                .stereotypes(&[Stereotype::Interface]);
        }
        let iface = element_id(entry, &wp);
        let src = source(entry, &wp);
        b.node(iface.clone(), NodeKind::Interface, &w.port)
            .title(&w.meta.title)
            .source(src.clone());
        b.link(EdgeKind::Provides, &port, &iface, "provides")
            .source(src);
        for (k, consumer) in w.consumers.iter().enumerate() {
            let Some(c) = feature_node(entry, body, consumer) else {
                continue;
            };
            let cp = join(&join(&wp, "consumers"), k);
            let src = source(entry, &cp);
            b.edge(
                element_id(entry, &cp),
                EdgeKind::Assembly,
                EdgeEnd::at(c),
                EdgeEnd::at(iface.clone()),
            )
            .tag("scope", word(&w.scope))
            .source(src);
        }
    }
    let start = b.synthetic("entry");
    b.node(start.clone(), NodeKind::EntryPoint, &body.entry.meta.id)
        .title(&body.entry.meta.title);
    if let Some(to) = feature_node(entry, body, &body.entry.to) {
        let src = source(entry, "/entry");
        b.edge(
            element_id(entry, "/entry"),
            EdgeKind::Delegation,
            EdgeEnd::at(start),
            EdgeEnd::at(to),
        )
        .label(Label::text(body.entry.to.clone()))
        .source(src);
    }
    for (i, l) in body.navigation.iter().enumerate() {
        let p = join("/navigation", i);
        let (Some(from), Some(to)) = (
            feature_node(entry, body, &l.from),
            feature_node(entry, body, &l.to),
        ) else {
            continue;
        };
        let src = source(entry, &p);
        b.edge(
            element_id(entry, &p),
            EdgeKind::Dependency,
            EdgeEnd::at(from),
            EdgeEnd::at(to),
        )
        .stereotypes(&[Stereotype::Navigates])
        .label(Label::text(format!("{} → {}", l.from, l.to)))
        .source(src);
    }
    Some(b.finish())
}

/// D8: the deployment of a composition on each of its targets.
#[must_use]
pub fn deployment(entry: &Entry, links: &Links<'_>) -> Option<Diagram> {
    let body = body(entry)?;
    let mut b = Builder::new(
        entry,
        DiagramKind::Deployment,
        None,
        format!("{}: deployment", body.app.name),
    );
    let resolved = links.of(&entry.ir.header().id);
    for target in &body.app.targets {
        let node = b.synthetic(&format!("target/{target}"));
        b.node(node.clone(), NodeKind::DeploymentNode, target)
            .tag("target", target.clone());
        for f in &body.features {
            let art = b.synthetic(&format!("artifact/{target}/{}", f.feature));
            b.node(art.clone(), NodeKind::Artifact, &f.feature)
                .group(&node)
                .tag("kind", "generated");
            b.link(EdgeKind::Deployment, &art, &node, "generated");
        }
        b.group(&node, target, Vec::new(), None);
        for w in &body.wiring {
            let Some(provider) = resolved.and_then(|r| r.get(&w.port)).map(|r| r.provider) else {
                continue;
            };
            let IrFile::Port(p) = &provider.ir else {
                continue;
            };
            match p.body.implementations.get(target) {
                Some(imp) => {
                    let art = b.synthetic(&format!("artifact/{target}/{}", w.port));
                    if !b.has(&art) {
                        b.uses(provider);
                        b.node(art.clone(), NodeKind::Artifact, &imp.module)
                            .group(&node)
                            .tag("kind", "native")
                            .tag("port", w.port.clone())
                            .source(source(provider, &format!("/implementations/{target}")));
                        b.link(EdgeKind::Deployment, &art, &node, "native");
                    }
                }
                None if !p.body.optional => {
                    let params: BTreeMap<String, String> = [
                        ("port".to_owned(), w.port.clone()),
                        ("target".to_owned(), target.clone()),
                    ]
                    .into_iter()
                    .collect();
                    b.diagnostic(&node, "port/no-implementation", params);
                }
                None => {}
            }
        }
    }
    Some(b.finish())
}

/// D9: one package per IR file of the project, with an «import» per requirement.
#[must_use]
pub fn packages(entry: &Entry, snapshot: &Snapshot) -> Option<Diagram> {
    let app = body(entry)?;
    let mut b = Builder::new(
        entry,
        DiagramKind::Package,
        None,
        format!("{}: packages", app.app.name),
    );
    for file in snapshot.working.values() {
        let h = file.ir.header();
        b.uses(file);
        b.node(element_id(file, ""), NodeKind::Package, &h.id)
            .title(&h.title)
            .tag("kind", word(&h.kind))
            .tag("version", h.version.to_string())
            .source(source(file, ""));
    }
    for file in snapshot.working.values() {
        for (k, r) in file.ir.header().requires.iter().enumerate() {
            let Some(to) = snapshot.working.get(&r.ir) else {
                continue;
            };
            let p = join("/requires", k);
            let src = source(file, &p);
            b.edge(
                element_id(file, &p),
                EdgeKind::Dependency,
                EdgeEnd::at(element_id(file, "")),
                EdgeEnd::at(element_id(to, "")),
            )
            .stereotypes(&[Stereotype::Import])
            .label(Label::text(format!("{} {}", r.alias, r.version)))
            .tag("alias", r.alias.clone())
            .tag("range", r.version.to_string())
            .source(src);
        }
    }
    Some(b.finish())
}
