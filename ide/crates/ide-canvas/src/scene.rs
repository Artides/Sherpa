//! What the window draws for one level and camera: [`Shape`]s in view coordinates, culled to the viewport, and the
//! [`Hit`] areas a click is tested against (in canvas coordinates). Wireframes are neutral paper, marked as not the native
//! render (plan 5.1.8); text below a readable size is not drawn.

use crate::layout::{self, Layout};
use crate::model::{Feature, Screen, Story};
use crate::{Pt, Rect};

/// The level of the semantic zoom (plan 5.1.9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Level {
    App,
    /// A feature's IR id.
    Feature(String),
    /// A feature's IR id and a screen.
    Screen(String, String),
}

impl Level {
    pub fn tag(&self) -> &'static str {
        match self {
            Level::App => "App",
            Level::Feature(_) => "Feature",
            Level::Screen(..) => "Screen",
        }
    }
}

/// The theme's roles; the window maps them to its tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Paper,
    Ground,
    Line,
    LineStrong,
    Ink,
    Ink2,
    Ink3,
    Accent,
    Human,
    Bad,
    Island,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    Rect { rect: Rect, fill: Option<Tone>, stroke: Option<Tone>, radius: f32, dashed: bool },
    Text { at: Pt, text: String, size: f32, tone: Tone, bold: bool, max_width: f32 },
    Path { points: Vec<Pt>, tone: Tone, width: f32, dashed: bool, arrow: bool },
}

/// What a click can land on; each names the IR element the IR view reveals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Feature { ir: String, address: Option<String> },
    Screen { ir: String, screen: String, address: String },
    Link { ir: String, routes: Vec<String>, address: String },
    AppLink { ir: String, address: String },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub rect: Rect,
    pub target: Target,
}

/// The view onto the canvas: the canvas point at the view's top-left corner, and the scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    pub origin: Pt,
    pub scale: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self { origin: Pt::default(), scale: 1.0 }
    }
}

pub const MIN_SCALE: f32 = 0.1;
pub const MAX_SCALE: f32 = 3.0;

impl Camera {
    pub fn to_view(&self, p: Pt) -> Pt {
        Pt::new((p.x - self.origin.x) * self.scale, (p.y - self.origin.y) * self.scale)
    }

    pub fn to_canvas(&self, p: Pt) -> Pt {
        Pt::new(p.x / self.scale + self.origin.x, p.y / self.scale + self.origin.y)
    }

    pub fn rect_to_view(&self, r: Rect) -> Rect {
        let a = self.to_view(Pt::new(r.x, r.y));
        Rect::new(a.x, a.y, r.w * self.scale, r.h * self.scale)
    }

    /// The canvas area the view shows.
    pub fn visible(&self, view: Pt) -> Rect {
        Rect::new(self.origin.x, self.origin.y, view.x / self.scale, view.y / self.scale)
    }

    /// Shows all of `bounds` in a view of `view` size, with a margin, at no more than scale 1.
    pub fn fit(bounds: Rect, view: Pt) -> Self {
        let b = bounds.inflate(40.0);
        let scale = (view.x / b.w.max(1.0)).min(view.y / b.h.max(1.0)).clamp(MIN_SCALE, 1.0);
        let origin = Pt::new(b.center().x - view.x / scale / 2.0, b.center().y - view.y / scale / 2.0);
        Self { origin, scale }
    }

    /// Moves by a drag of `d` view pixels.
    pub fn pan(&mut self, d: Pt) {
        self.origin = Pt::new(self.origin.x - d.x / self.scale, self.origin.y - d.y / self.scale);
    }

    /// Zooms by `factor` keeping the canvas point under `at` (view pixels) where it is.
    pub fn zoom_at(&mut self, at: Pt, factor: f32) {
        let before = self.to_canvas(at);
        self.scale = (self.scale * factor).clamp(MIN_SCALE, MAX_SCALE);
        let after = self.to_canvas(at);
        self.origin = Pt::new(self.origin.x + before.x - after.x, self.origin.y + before.y - after.y);
    }

    /// Centres the canvas point `p` in a view of `view` size.
    pub fn center_on(&mut self, p: Pt, view: Pt) {
        self.origin = Pt::new(p.x - view.x / self.scale / 2.0, p.y - view.y / self.scale / 2.0);
    }
}

/// The screen level's wireframe: one screen, large.
pub const SCREEN_NODE: Pt = Pt::new(360.0, 640.0);

/// One level's layout, shapes and hits.
pub struct Scene {
    pub level: Level,
    pub layout: Layout,
    pub hits: Vec<Hit>,
    /// The caption the canvas strip shows beside "Read-only preview · click to navigate".
    pub caption: String,
}

impl Scene {
    /// Lays out a level. `moved` is the person's moves for the feature level; `only` filters the app level.
    pub fn new(story: &Story, level: Level, moved: &std::collections::BTreeMap<String, Pt>, only: Option<&[String]>) -> Self {
        let mut hits = Vec::new();
        let (layout, caption) = match &level {
            Level::App => {
                let l = layout::of_app(story, only);
                for c in &l.clusters {
                    let address = story.feature(&c.feature).and_then(|f| f.address.clone());
                    hits.push(Hit {
                        rect: Rect::new(c.rect.x, c.rect.y, c.rect.w, layout::CLUSTER_HEAD),
                        target: Target::Feature { ir: c.feature.clone(), address },
                    });
                }
                let n = l.clusters.len();
                (l, format!("{n} feature(s), {} screen(s)", story.screens()))
            }
            Level::Feature(ir) => match story.feature(ir) {
                Some(f) => {
                    let l = layout::of_feature(f, moved);
                    (l, format!("{}: {} screen(s), {} route(s)", f.title, f.screens.len(), f.routes.len()))
                }
                None => (Layout::default(), format!("{ir} is not in the story")),
            },
            Level::Screen(ir, id) => {
                let mut l = Layout::default();
                if story.feature(ir).and_then(|f| f.screen(id)).is_some() {
                    l.screens.push(layout::Placed {
                        feature: ir.clone(),
                        screen: id.clone(),
                        rect: Rect::new(0.0, 0.0, SCREEN_NODE.x, SCREEN_NODE.y),
                    });
                    l.bounds = Rect::new(0.0, 0.0, SCREEN_NODE.x, SCREEN_NODE.y);
                }
                (l, format!("{id} in {ir}"))
            }
        };
        for p in &layout.screens {
            if let Some(s) = story.feature(&p.feature).and_then(|f| f.screen(&p.screen)) {
                hits.push(Hit {
                    rect: p.rect,
                    target: Target::Screen { ir: p.feature.clone(), screen: s.id.clone(), address: s.address.clone() },
                });
            }
        }
        for r in &layout.links {
            // A link is hit on its label and along each segment.
            hits.push(Hit { rect: Rect::new(r.label_at.x - 50.0, r.label_at.y - 10.0, 100.0, 20.0), target: link_target(r) });
            for w in r.points.windows(2) {
                let seg = Rect::new(
                    w[0].x.min(w[1].x) - 4.0,
                    w[0].y.min(w[1].y) - 4.0,
                    (w[0].x - w[1].x).abs() + 8.0,
                    (w[0].y - w[1].y).abs() + 8.0,
                );
                hits.push(Hit { rect: seg, target: link_target(r) });
            }
        }
        for l in &layout.app_links {
            for w in l.points.windows(2) {
                let seg = Rect::new(
                    w[0].x.min(w[1].x) - 4.0,
                    w[0].y.min(w[1].y) - 4.0,
                    (w[0].x - w[1].x).abs() + 8.0,
                    (w[0].y - w[1].y).abs() + 8.0,
                );
                let ir = story.composition.clone().unwrap_or_default();
                hits.push(Hit { rect: seg, target: Target::AppLink { ir, address: l.address.clone() } });
            }
        }
        Self { level, layout, hits, caption }
    }

    /// What a click at a canvas point lands on: the smallest area that holds it (a screen over its cluster).
    pub fn hit(&self, p: Pt) -> Option<&Target> {
        self.hits
            .iter()
            .filter(|h| h.rect.contains(p))
            .min_by(|a, b| (a.rect.w * a.rect.h).total_cmp(&(b.rect.w * b.rect.h)))
            .map(|h| &h.target)
    }

    /// The canvas rectangle of a screen in this level, to centre on it.
    pub fn screen_rect(&self, ir: &str, screen: &str) -> Option<Rect> {
        self.layout.placed(ir, screen).map(|p| p.rect)
    }

    /// The shapes for a camera and a view of `view` size, culled to what is visible.
    pub fn shapes(&self, story: &Story, camera: &Camera, view: Pt) -> Vec<Shape> {
        let visible = camera.visible(view).inflate(20.0);
        let mut out = Vec::new();
        let s = camera.scale;
        let text = |out: &mut Vec<Shape>, at: Pt, t: &str, size: f32, tone: Tone, bold: bool, max: f32| {
            if let Some(size) = readable(size * s, max * s, bold) {
                out.push(Shape::Text { at: camera.to_view(at), text: t.to_string(), size, tone, bold, max_width: max * s });
            }
        };
        if let Some(r) = self.layout.start.filter(|r| r.overlaps(&visible)) {
            out.push(Shape::Rect {
                rect: camera.rect_to_view(r),
                fill: Some(Tone::Island),
                stroke: Some(Tone::Accent),
                radius: 8.0 * s,
                dashed: false,
            });
            text(&mut out, Pt::new(r.x + 12.0, r.y + 10.0), "Start", 13.0, Tone::Ink, true, r.w - 24.0);
            text(&mut out, Pt::new(r.x + 12.0, r.y + 30.0), story.app.as_deref().unwrap_or("the app"), 11.0, Tone::Ink2, false, r.w - 24.0);
        }
        for c in self.layout.clusters.iter().filter(|c| c.rect.overlaps(&visible)) {
            out.push(Shape::Rect {
                rect: camera.rect_to_view(c.rect),
                fill: Some(Tone::Ground),
                stroke: Some(Tone::LineStrong),
                radius: 10.0 * s,
                dashed: false,
            });
            let f = story.feature(&c.feature);
            text(&mut out, Pt::new(c.rect.x + 14.0, c.rect.y + 10.0), &c.title, 14.0, Tone::Ink, true, c.rect.w - 28.0);
            let n = f.map_or(0, |f| f.screens.len());
            let detail = if n == 0 { format!("{} · no screens", c.feature) } else { format!("{} · {n} screen(s)", c.feature) };
            text(
                &mut out,
                Pt::new(c.rect.x + 14.0, c.rect.y + 26.0),
                &detail,
                10.0,
                if n == 0 { Tone::Human } else { Tone::Ink3 },
                false,
                c.rect.w - 28.0,
            );
        }
        for l in &self.layout.app_links {
            out.push(Shape::Path {
                points: l.points.iter().map(|p| camera.to_view(*p)).collect(),
                tone: Tone::Accent,
                width: 1.5,
                dashed: false,
                arrow: true,
            });
            let m = Pt::new((l.points[1].x + l.points[2].x) / 2.0 + 4.0, (l.points[1].y + l.points[2].y) / 2.0 - 14.0);
            text(&mut out, m, &l.title, 10.0, Tone::Accent, false, 160.0);
        }
        for r in &self.layout.links {
            let b = r.points.iter().fold(Rect::new(r.points[0].x, r.points[0].y, 0.0, 0.0), |a, p| a.union(&Rect::new(p.x, p.y, 0.0, 0.0)));
            if !b.inflate(10.0).overlaps(&visible) {
                continue;
            }
            let back = r.kind == "back";
            out.push(Shape::Path {
                points: r.points.iter().map(|p| camera.to_view(*p)).collect(),
                tone: if back { Tone::Ink3 } else { Tone::Ink2 },
                width: 1.25,
                dashed: back,
                arrow: true,
            });
            text(&mut out, Pt::new(r.label_at.x + 4.0, r.label_at.y - 13.0), &r.label, 10.0, Tone::Ink2, r.routes.len() > 1, 150.0);
        }
        let detail = !matches!(self.level, Level::App) || s >= 0.9;
        for p in self.layout.screens.iter().filter(|p| p.rect.overlaps(&visible)) {
            let Some(f) = story.feature(&p.feature) else { continue };
            let Some(screen) = f.screen(&p.screen) else { continue };
            wireframe(&mut out, camera, p.rect, f, screen, detail, matches!(self.level, Level::Screen(..)));
        }
        out
    }
}

fn link_target(r: &crate::layout::Routed) -> Target {
    Target::Link { ir: r.feature.clone(), routes: r.routes.clone(), address: r.addresses.first().cloned().unwrap_or_default() }
}

/// The size a text is drawn at: never below 12 px. A title (bold) that would be smaller is drawn at 12 px when it has
/// room for a few letters; other small text is left out until the person zooms in.
pub fn readable(size: f32, room: f32, title: bool) -> Option<f32> {
    if size >= MIN_TEXT {
        Some(size)
    } else if title && room >= 40.0 && size >= 4.0 {
        Some(MIN_TEXT)
    } else {
        None
    }
}

/// The smallest text a canvas draws (brief 1.10).
pub const MIN_TEXT: f32 = 12.0;

/// One screen as a flat wireframe: title bar, the semantic view's nodes in reading order, the states under it.
fn wireframe(out: &mut Vec<Shape>, camera: &Camera, r: Rect, f: &Feature, screen: &Screen, detail: bool, large: bool) {
    let s = camera.scale;
    let v = camera.rect_to_view(r);
    out.push(Shape::Rect { rect: v, fill: Some(Tone::Paper), stroke: Some(Tone::LineStrong), radius: 10.0 * s, dashed: false });
    let unit = r.w / 180.0;
    let text = |out: &mut Vec<Shape>, at: Pt, t: &str, size: f32, tone: Tone, bold: bool, max: f32| {
        // Canvases never draw text below 12 px (design alignment brief 1.10): smaller text is drawn at 12 px when
        // there is room for a few letters, else left out; zooming in shows it.
        if let Some(size) = readable(size * s, max * s, bold) {
            out.push(Shape::Text { at: camera.to_view(at), text: t.to_string(), size, tone, bold, max_width: max * s });
        }
    };
    let pad = 10.0 * unit;
    text(out, Pt::new(r.x + pad, r.y + pad), &screen.title, 12.0 * unit, Tone::Ink, true, r.w - 2.0 * pad);
    if f.entries.contains(&screen.id) {
        text(out, Pt::new(r.right() - 46.0 * unit, r.y + pad + 1.0), "▶ entry", 9.0 * unit, Tone::Accent, false, 40.0 * unit);
    }
    out.push(Shape::Path {
        points: vec![camera.to_view(Pt::new(r.x, r.y + 32.0 * unit)), camera.to_view(Pt::new(r.right(), r.y + 32.0 * unit))],
        tone: Tone::Line,
        width: 1.0,
        dashed: false,
        arrow: false,
    });
    if !detail {
        return;
    }
    let mut y = r.y + 42.0 * unit;
    let bottom = r.bottom() - 48.0 * unit;
    let row = 22.0 * unit;
    for n in &screen.view {
        if y + row > bottom {
            text(out, Pt::new(r.x + pad, y), "…", 10.0 * unit, Tone::Ink3, false, 20.0);
            break;
        }
        let x = r.x + pad + n.depth as f32 * 10.0 * unit;
        let w = r.right() - pad - x;
        let tone = if n.conditional { Tone::Ink3 } else { Tone::Ink2 };
        let dashed = n.conditional;
        match n.kind.as_str() {
            "action" => {
                out.push(Shape::Rect {
                    rect: camera.rect_to_view(Rect::new(x, y, w.min(120.0 * unit), row - 6.0 * unit)),
                    fill: None,
                    stroke: Some(Tone::Accent),
                    radius: 9.0 * s * unit,
                    dashed,
                });
                text(
                    out,
                    Pt::new(x + 8.0 * unit, y + 3.0 * unit),
                    &n.label,
                    9.0 * unit,
                    Tone::Accent,
                    false,
                    w.min(120.0 * unit) - 12.0 * unit,
                );
            }
            "input" => {
                out.push(Shape::Rect {
                    rect: camera.rect_to_view(Rect::new(x, y, w, row - 4.0 * unit)),
                    fill: None,
                    stroke: Some(Tone::LineStrong),
                    radius: 3.0 * s * unit,
                    dashed,
                });
                text(out, Pt::new(x + 6.0 * unit, y + 4.0 * unit), &n.label, 9.0 * unit, Tone::Ink3, false, w - 10.0 * unit);
            }
            "message" => {
                out.push(Shape::Rect {
                    rect: camera.rect_to_view(Rect::new(x, y, w, row - 4.0 * unit)),
                    fill: Some(Tone::Island),
                    stroke: None,
                    radius: 3.0 * s * unit,
                    dashed: false,
                });
                text(out, Pt::new(x + 6.0 * unit, y + 4.0 * unit), &format!("ⓘ {}", n.label), 9.0 * unit, tone, false, w - 10.0 * unit);
            }
            "progress" => {
                out.push(Shape::Rect {
                    rect: camera.rect_to_view(Rect::new(x, y + 2.0 * unit, 12.0 * unit, 12.0 * unit)),
                    fill: None,
                    stroke: Some(Tone::Ink3),
                    radius: 6.0 * s * unit,
                    dashed,
                });
                text(out, Pt::new(x + 18.0 * unit, y + 2.0 * unit), &n.label, 9.0 * unit, tone, false, w - 20.0 * unit);
            }
            "list" | "group" => {
                out.push(Shape::Rect {
                    rect: camera.rect_to_view(Rect::new(x, y, w, row - 4.0 * unit)),
                    fill: None,
                    stroke: Some(Tone::Line),
                    radius: 2.0 * s * unit,
                    dashed: true,
                });
                text(
                    out,
                    Pt::new(x + 6.0 * unit, y + 4.0 * unit),
                    &format!("{} {}", if n.kind == "list" { "☰" } else { "▢" }, n.label),
                    9.0 * unit,
                    tone,
                    false,
                    w - 10.0 * unit,
                );
            }
            _ => text(out, Pt::new(x, y + 3.0 * unit), &n.label, 10.0 * unit, tone, n.kind == "text" && n.depth == 0 && large, w),
        }
        y += row;
    }
    let states = if screen.states.is_empty() { "no states".to_string() } else { screen.states.join(" · ") };
    text(out, Pt::new(r.x + pad, r.bottom() - 30.0 * unit), &states, 8.5 * unit, Tone::Ink3, false, r.w - 2.0 * pad);
    // Always said once the wireframe's nodes are drawn, at the smallest readable size.
    let mark = (8.0 * unit).max(7.0 / s);
    text(out, Pt::new(r.x + pad, r.bottom() - 16.0 * unit), "wireframe · not the native render", mark, Tone::Ink3, false, r.w - 2.0 * pad);
}

#[cfg(test)]
mod tests {
    /// Brief 1.10: no canvas text below 12 px.
    #[test]
    fn canvas_text_is_never_below_twelve_pixels() {
        assert_eq!(readable(16.0, 100.0, false), Some(16.0));
        assert_eq!(readable(8.0, 100.0, true), Some(MIN_TEXT));
        assert_eq!(readable(8.0, 100.0, false), None);
        assert_eq!(readable(8.0, 20.0, true), None);
        let story = synthetic(10, 5);
        let scene = Scene::new(&story, Level::App, &BTreeMap::new(), None);
        let camera = Camera::fit(scene.layout.bounds, Pt::new(800.0, 500.0));
        for shape in scene.shapes(&story, &camera, Pt::new(800.0, 500.0)) {
            if let Shape::Text { size, .. } = shape {
                assert!(size >= MIN_TEXT, "{size}");
            }
        }
    }

    use super::*;
    use crate::fixture::synthetic;
    use std::collections::BTreeMap;

    #[test]
    fn ten_features_and_fifty_screens_lay_out_with_no_overlap() {
        let story = synthetic(10, 5);
        assert_eq!(story.screens(), 50);
        let app = Scene::new(&story, Level::App, &BTreeMap::new(), None);
        assert_eq!(app.layout.screens.len(), 50);
        assert!(app.layout.overlaps().is_empty(), "{:?}", app.layout.overlaps());
        // Every screen sits inside its feature's cluster.
        for p in &app.layout.screens {
            let c = app.layout.clusters.iter().find(|c| c.feature == p.feature).unwrap();
            assert!(c.rect.contains(Pt::new(p.rect.x, p.rect.y)) && c.rect.contains(Pt::new(p.rect.right(), p.rect.bottom())));
        }
        for f in &story.features {
            let l = Scene::new(&story, Level::Feature(f.ir.clone()), &BTreeMap::new(), None);
            assert!(l.layout.overlaps().is_empty());
        }
    }

    #[test]
    fn parallel_links_become_one_labelled_n_links_and_back_links_route_below() {
        let story = synthetic(1, 4);
        let l = Scene::new(&story, Level::Feature("f0.feature".into()), &BTreeMap::new(), None).layout;
        let skip = l.links.iter().find(|r| r.routes.len() == 2).unwrap();
        assert_eq!((skip.label.as_str(), skip.kind.as_str()), ("2 links", "mixed"));
        let back = l.links.iter().find(|r| r.kind == "back").unwrap();
        let lowest = l.screens.iter().map(|p| p.rect.bottom()).fold(0.0, f32::max);
        assert!(back.points[1].y > lowest);
        // Every path is orthogonal.
        for r in &l.links {
            for w in r.points.windows(2) {
                assert!(w[0].x == w[1].x || w[0].y == w[1].y, "{r:?}");
            }
        }
    }

    #[test]
    fn a_click_lands_on_the_screen_over_its_cluster_and_on_links() {
        let story = synthetic(2, 3);
        let app = Scene::new(&story, Level::App, &BTreeMap::new(), None);
        let p = app.layout.placed("f1.feature", "S1x2").unwrap().rect.center();
        assert_eq!(app.hit(p), Some(&Target::Screen { ir: "f1.feature".into(), screen: "S1x2".into(), address: "screens/S1x2".into() }));
        let c = app.layout.clusters[0].rect;
        assert!(matches!(app.hit(Pt::new(c.x + 5.0, c.y + 5.0)), Some(Target::Feature { .. })));
        let f = Scene::new(&story, Level::Feature("f0.feature".into()), &BTreeMap::new(), None);
        let r = f.layout.links.iter().find(|r| r.routes == vec!["r1".to_string()]).unwrap();
        assert_eq!(
            f.hit(r.label_at),
            Some(&Target::Link { ir: "f0.feature".into(), routes: vec!["r1".into()], address: "navigation/routes/r1".into() })
        );
    }

    #[test]
    fn a_moved_screen_is_taken_as_given_and_the_camera_round_trips() {
        let story = synthetic(1, 3);
        let moved: BTreeMap<String, Pt> = [("S0x1".to_string(), Pt::new(900.0, 900.0))].into();
        let l = Scene::new(&story, Level::Feature("f0.feature".into()), &moved, None).layout;
        assert_eq!(l.placed("f0.feature", "S0x1").unwrap().rect.x, 900.0);
        let mut c = Camera::fit(l.bounds, Pt::new(800.0, 600.0));
        let p = Pt::new(123.0, 456.0);
        let back = c.to_view(c.to_canvas(p));
        assert!((back.x - p.x).abs() < 0.01 && (back.y - p.y).abs() < 0.01);
        let under = c.to_canvas(Pt::new(400.0, 300.0));
        c.zoom_at(Pt::new(400.0, 300.0), 2.0);
        let still = c.to_canvas(Pt::new(400.0, 300.0));
        assert!((under.x - still.x).abs() < 0.01 && (under.y - still.y).abs() < 0.01);
    }

    #[test]
    fn shapes_are_culled_to_the_view_and_build_fast_enough_for_a_frame() {
        let story = synthetic(10, 5);
        let app = Scene::new(&story, Level::App, &BTreeMap::new(), None);
        let view = Pt::new(1400.0, 900.0);
        let all = app.shapes(&story, &Camera::fit(app.layout.bounds, view), view);
        let corner = app.shapes(&story, &Camera { origin: Pt::new(-2000.0, -2000.0), scale: 1.0 }, view);
        assert!(corner.len() < all.len() / 4, "{} vs {}", corner.len(), all.len());
        let mut camera = Camera { origin: Pt::default(), scale: 1.0 };
        let start = std::time::Instant::now();
        for _ in 0..120 {
            camera.pan(Pt::new(-12.0, -6.0));
            let _ = app.shapes(&story, &camera, view);
        }
        let per_frame = start.elapsed() / 120;
        assert!(per_frame < std::time::Duration::from_millis(4), "{per_frame:?} to build one frame's shapes");
    }
}
