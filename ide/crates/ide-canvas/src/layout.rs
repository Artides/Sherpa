//! The layout the IDE computes (plan 7.7): a layered graph per feature (layers by distance from the entries, order inside a
//! layer by the barycentre of the screens that lead to it), orthogonal routing, parallel links aggregated as "3 links".
//! At the app level each feature is a cluster of its screens, and clusters are packed in rows. Nodes never overlap by
//! construction; a position the person moved is taken as given.

use std::collections::{BTreeMap, HashMap, VecDeque};

use crate::model::{Feature, Story};
use crate::{Pt, Rect};

/// Node sizes and gaps of one level.
#[derive(Debug, Clone, Copy)]
pub struct Metrics {
    pub node: Pt,
    pub gap: Pt,
}

/// The feature level: wireframes large enough to read their nodes.
pub const FEATURE: Metrics = Metrics { node: Pt::new(180.0, 320.0), gap: Pt::new(130.0, 56.0) };
/// The app level: each screen a small card inside its feature's cluster.
pub const APP: Metrics = Metrics { node: Pt::new(96.0, 150.0), gap: Pt::new(64.0, 28.0) };
/// The title bar and padding of a cluster at the app level.
pub const CLUSTER_HEAD: f32 = 36.0;
pub const CLUSTER_PAD: f32 = 20.0;
const CLUSTER_GAP: f32 = 80.0;
/// The app's start node, at the app level.
pub const START: Pt = Pt::new(120.0, 56.0);

#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    /// The feature's IR id.
    pub feature: String,
    pub screen: String,
    pub rect: Rect,
}

/// One drawn link: the routes it stands for (more than one when parallel), and its orthogonal path.
#[derive(Debug, Clone, PartialEq)]
pub struct Routed {
    pub feature: String,
    pub from: String,
    pub to: String,
    pub routes: Vec<String>,
    pub addresses: Vec<String>,
    pub kind: String,
    pub points: Vec<Pt>,
    pub label: String,
    /// Where the label sits.
    pub label_at: Pt,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cluster {
    pub feature: String,
    pub title: String,
    pub rect: Rect,
}

/// A link at the app level, from the start node or a cluster to a cluster.
#[derive(Debug, Clone, PartialEq)]
pub struct AppRouted {
    pub from: Option<String>,
    pub to: String,
    pub title: String,
    pub address: String,
    pub points: Vec<Pt>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Layout {
    pub screens: Vec<Placed>,
    pub links: Vec<Routed>,
    pub clusters: Vec<Cluster>,
    pub start: Option<Rect>,
    pub app_links: Vec<AppRouted>,
    pub bounds: Rect,
}

impl Layout {
    pub fn placed(&self, feature: &str, screen: &str) -> Option<&Placed> {
        self.screens.iter().find(|p| p.feature == feature && p.screen == screen)
    }

    /// Pairs of screens whose rectangles overlap (the criterion of I7: none, unless a person moved one).
    pub fn overlaps(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for (i, a) in self.screens.iter().enumerate() {
            for b in &self.screens[i + 1..] {
                if a.rect.overlaps(&b.rect) {
                    out.push((format!("{}/{}", a.feature, a.screen), format!("{}/{}", b.feature, b.screen)));
                }
            }
        }
        for (i, a) in self.clusters.iter().enumerate() {
            for b in &self.clusters[i + 1..] {
                if a.rect.overlaps(&b.rect) {
                    out.push((a.feature.clone(), b.feature.clone()));
                }
            }
        }
        out
    }
}

/// The layers of a feature's screens: distance from the entries along the routes; screens no entry reaches start new
/// searches from layer 0. Each layer is ordered by the barycentre of its predecessors, two sweeps.
fn layers(feature: &Feature) -> Vec<Vec<String>> {
    let ids: Vec<&str> = feature.screens.iter().map(|s| s.id.as_str()).collect();
    let mut next: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut prev: HashMap<&str, Vec<&str>> = HashMap::new();
    for r in &feature.routes {
        if ids.contains(&r.from.as_str()) && ids.contains(&r.to.as_str()) && r.from != r.to {
            next.entry(r.from.as_str()).or_default().push(r.to.as_str());
            prev.entry(r.to.as_str()).or_default().push(r.from.as_str());
        }
    }
    let mut layer: HashMap<&str, usize> = HashMap::new();
    let mut queue: VecDeque<&str> = VecDeque::new();
    let roots: Vec<&str> = feature.entries.iter().map(String::as_str).filter(|e| ids.contains(e)).chain(ids.iter().copied()).collect();
    for root in roots {
        if layer.contains_key(root) {
            continue;
        }
        layer.insert(root, 0);
        queue.push_back(root);
        while let Some(at) = queue.pop_front() {
            let l = layer[at];
            for &n in next.get(at).map(Vec::as_slice).unwrap_or(&[]) {
                if !layer.contains_key(n) {
                    layer.insert(n, l + 1);
                    queue.push_back(n);
                }
            }
        }
    }
    let depth = layer.values().copied().max().map_or(0, |m| m + 1);
    let mut out: Vec<Vec<String>> = vec![Vec::new(); depth];
    for id in &ids {
        out[layer[id]].push(id.to_string());
    }
    for _ in 0..2 {
        for l in 1..out.len() {
            let index: HashMap<String, usize> = out[l - 1].iter().enumerate().map(|(i, s)| (s.clone(), i)).collect();
            let mut keyed: Vec<(f32, usize, String)> = out[l]
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    let ps: Vec<usize> = prev.get(s.as_str()).into_iter().flatten().filter_map(|p| index.get(*p).copied()).collect();
                    let bary = if ps.is_empty() { i as f32 } else { ps.iter().sum::<usize>() as f32 / ps.len() as f32 };
                    (bary, i, s.clone())
                })
                .collect();
            keyed.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            out[l] = keyed.into_iter().map(|k| k.2).collect();
        }
    }
    out
}

/// A feature's screens placed from `origin`, with the person's moves applied (top-left corners, by screen ID).
pub fn feature_layout(feature: &Feature, m: Metrics, origin: Pt, moved: &BTreeMap<String, Pt>) -> (Vec<Placed>, Vec<Routed>) {
    let layers = layers(feature);
    let tallest = layers.iter().map(Vec::len).max().unwrap_or(0) as f32;
    let column = |n: usize| n as f32 * m.node.y + (n.saturating_sub(1)) as f32 * m.gap.y;
    let mut placed = Vec::new();
    for (l, ids) in layers.iter().enumerate() {
        // Each layer is centred on the tallest one.
        let top = origin.y + (column(tallest as usize) - column(ids.len())) / 2.0;
        for (i, id) in ids.iter().enumerate() {
            let mut rect = Rect::new(origin.x + l as f32 * (m.node.x + m.gap.x), top + i as f32 * (m.node.y + m.gap.y), m.node.x, m.node.y);
            if let Some(p) = moved.get(id) {
                rect.x = p.x;
                rect.y = p.y;
            }
            placed.push(Placed { feature: feature.ir.clone(), screen: id.clone(), rect });
        }
    }
    let links = route(feature, &placed, m);
    (placed, links)
}

/// Orthogonal routes, one per ordered pair of screens; parallel routes become one link labelled "N links".
fn route(feature: &Feature, placed: &[Placed], m: Metrics) -> Vec<Routed> {
    let at = |id: &str| placed.iter().find(|p| p.screen == id).map(|p| p.rect);
    let mut groups: BTreeMap<(String, String), Vec<usize>> = BTreeMap::new();
    for (i, r) in feature.routes.iter().enumerate() {
        groups.entry((r.from.clone(), r.to.clone())).or_default().push(i);
    }
    let bottom = placed.iter().map(|p| p.rect.bottom()).fold(f32::MIN, f32::max);
    let mut lanes_below = 0usize;
    let mut out = Vec::new();
    for ((from, to), members) in groups {
        let (Some(a), Some(b)) = (at(&from), at(&to)) else { continue };
        let routes: Vec<&crate::model::Route> = members.iter().map(|&i| &feature.routes[i]).collect();
        let points = if from == to {
            let (x, y) = (a.right(), a.y + a.h * 0.3);
            vec![Pt::new(x, y), Pt::new(x + 24.0, y), Pt::new(x + 24.0, y + 30.0), Pt::new(x, y + 30.0)]
        } else if b.x >= a.right() {
            let (y1, y2) = (a.center().y, b.center().y);
            let mid = a.right() + (b.x - a.right()) / 2.0;
            vec![Pt::new(a.right(), y1), Pt::new(mid, y1), Pt::new(mid, y2), Pt::new(b.x, y2)]
        } else if b.right() <= a.x {
            // Back to an earlier layer: below every node, one lane per link.
            lanes_below += 1;
            let y = bottom + m.gap.y * 0.5 + lanes_below as f32 * 14.0;
            let (x1, x2) = (a.center().x + 12.0, b.center().x - 12.0);
            vec![Pt::new(x1, a.bottom()), Pt::new(x1, y), Pt::new(x2, y), Pt::new(x2, b.bottom())]
        } else {
            // The same column: out on the right side.
            let x = a.right().max(b.right()) + 24.0;
            let (y1, y2) = (a.center().y, b.center().y);
            vec![Pt::new(a.right(), y1), Pt::new(x, y1), Pt::new(x, y2), Pt::new(b.right(), y2)]
        };
        let label = if routes.len() > 1 { format!("{} links", routes.len()) } else { routes[0].title.clone() };
        let label_at = Pt::new((points[1].x + points[2].x) / 2.0, (points[1].y + points[2].y) / 2.0);
        let kinds: Vec<&str> = routes.iter().map(|r| r.kind.as_str()).collect();
        out.push(Routed {
            feature: feature.ir.clone(),
            from,
            to,
            routes: routes.iter().map(|r| r.id.clone()).collect(),
            addresses: routes.iter().map(|r| r.address.clone()).collect(),
            kind: if kinds.iter().all(|k| *k == kinds[0]) { kinds[0].to_string() } else { "mixed".into() },
            points,
            label,
            label_at,
        });
    }
    out
}

fn bounds_of(rects: impl Iterator<Item = Rect>) -> Rect {
    rects.reduce(|a, b| a.union(&b)).unwrap_or_default()
}

/// One feature alone (the feature level).
pub fn of_feature(feature: &Feature, moved: &BTreeMap<String, Pt>) -> Layout {
    let (screens, links) = feature_layout(feature, FEATURE, Pt::new(0.0, 0.0), moved);
    let bounds =
        bounds_of(screens.iter().map(|p| p.rect).chain(links.iter().flat_map(|l| l.points.iter().map(|p| Rect::new(p.x, p.y, 1.0, 1.0)))));
    Layout { screens, links, bounds, ..Default::default() }
}

/// Every feature (the app level), filtered: each feature a cluster of its screens, clusters packed in rows about as wide
/// as they are tall, the app's start on the left.
pub fn of_app(story: &Story, only: Option<&[String]>) -> Layout {
    let features: Vec<&Feature> = story.features.iter().filter(|f| only.is_none_or(|o| o.contains(&f.ir))).collect();
    let empty = BTreeMap::new();
    let mut parts: Vec<(&Feature, Vec<Placed>, Vec<Routed>, Rect)> = features
        .iter()
        .map(|f| {
            let (s, l) = feature_layout(f, APP, Pt::new(0.0, 0.0), &empty);
            let inner =
                bounds_of(s.iter().map(|p| p.rect).chain(l.iter().flat_map(|r| r.points.iter().map(|p| Rect::new(p.x, p.y, 1.0, 1.0)))));
            let size = Rect::new(
                0.0,
                0.0,
                inner.w.max(APP.node.x * 1.6) + 2.0 * CLUSTER_PAD,
                inner.h.max(40.0) + CLUSTER_HEAD + 2.0 * CLUSTER_PAD,
            );
            (*f, s, l, size)
        })
        .collect();
    let area: f32 = parts.iter().map(|p| (p.3.w + CLUSTER_GAP) * (p.3.h + CLUSTER_GAP)).sum();
    let row_width = area.sqrt().max(parts.iter().map(|p| p.3.w).fold(0.0, f32::max));
    let left = START.x + CLUSTER_GAP;
    let (mut x, mut y, mut row_h) = (left, 0.0f32, 0.0f32);
    let mut layout = Layout::default();
    for (f, screens, links, size) in parts.drain(..) {
        if x > left && x + size.w > left + row_width {
            x = left;
            y += row_h + CLUSTER_GAP;
            row_h = 0.0;
        }
        let shift = Pt::new(x + CLUSTER_PAD, y + CLUSTER_HEAD + CLUSTER_PAD);
        layout.clusters.push(Cluster { feature: f.ir.clone(), title: f.title.clone(), rect: Rect::new(x, y, size.w, size.h) });
        layout.screens.extend(screens.into_iter().map(|mut p| {
            p.rect = p.rect.offset(shift);
            p
        }));
        layout.links.extend(links.into_iter().map(|mut r| {
            r.points.iter_mut().for_each(|p| *p = Pt::new(p.x + shift.x, p.y + shift.y));
            r.label_at = Pt::new(r.label_at.x + shift.x, r.label_at.y + shift.y);
            r
        }));
        x += size.w + CLUSTER_GAP;
        row_h = row_h.max(size.h);
    }
    let cluster = |ir: &str| layout.clusters.iter().find(|c| c.feature == ir).map(|c| c.rect);
    if story.links.iter().any(|l| l.from.is_none()) {
        let first = layout.clusters.first().map(|c| c.rect).unwrap_or_default();
        layout.start = Some(Rect::new(0.0, first.y + CLUSTER_HEAD, START.x, START.y));
    }
    let mut lane = 0.0f32;
    for l in &story.links {
        let Some(b) = cluster(&l.to) else { continue };
        let a = match &l.from {
            None => layout.start,
            Some(f) => cluster(f),
        };
        let Some(a) = a else { continue };
        let points = if b.x >= a.right() {
            let (y1, y2) = (a.center().y, b.y + CLUSTER_HEAD / 2.0);
            let mid = a.right() + (b.x - a.right()) / 2.0 + lane;
            vec![Pt::new(a.right(), y1), Pt::new(mid, y1), Pt::new(mid, y2), Pt::new(b.x, y2)]
        } else {
            let y = a.y.min(b.y) - 24.0 - lane;
            vec![Pt::new(a.center().x, a.y), Pt::new(a.center().x, y), Pt::new(b.center().x, y), Pt::new(b.center().x, b.y)]
        };
        lane += 10.0;
        layout.app_links.push(AppRouted {
            from: l.from.clone(),
            to: l.to.clone(),
            title: l.title.clone(),
            address: l.address.clone(),
            points,
        });
    }
    layout.bounds = bounds_of(
        layout
            .clusters
            .iter()
            .map(|c| c.rect)
            .chain(layout.start)
            .chain(layout.app_links.iter().flat_map(|l| l.points.iter().map(|p| Rect::new(p.x, p.y, 1.0, 1.0)))),
    );
    layout
}
