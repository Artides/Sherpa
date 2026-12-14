//! I7 in the window: the storyboard canvas (plan 7.7, 5.1.8–5.1.9). Read-only, with the strip "Read-only preview · click
//! to navigate". Three levels of semantic zoom with a clickable breadcrumb and a level tag; filters by feature at the app
//! level; a minimap; Fit. A click selects and says the element and its connections beside the canvas, with Reveal in IR
//! view; a double click goes down a level. At the feature level a person may drag a screen: its place is kept in the
//! IDE's data folder, never the project. The model, layout, shapes and hits are `ide_canvas`; this file only draws them.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use gpui_kit::prelude::*;
use gpui_kit::*;
use ide_canvas::positions::Positions;
use ide_canvas::{Camera, Level, Pt, Scene, Shape, Story, Target, Tone};
use ide_core::acts::{ActError, Acts};
use ide_core::theme::{Token, size};

use crate::colors::Colors;
use crate::shell::{Center, Pressable, Shell, button};

#[derive(Clone, Copy)]
enum Drag {
    Pan {
        last: Pt,
    },
    /// A screen moved at the feature level: where the drag started, and the screen's corner then.
    Move {
        from: Pt,
        corner: Pt,
        moved: bool,
    },
}

#[derive(Default)]
pub(crate) struct StoryUi {
    story: Option<Story>,
    scene: Option<Scene>,
    level: Option<Level>,
    camera: Camera,
    /// The canvas's bounds in the window, as last painted.
    bounds: Rc<Cell<(f32, f32, f32, f32)>>,
    /// Fit on the next frame (a new level, or Fit).
    fit: bool,
    drag: Option<Drag>,
    dragged_screen: Option<String>,
    selected: Option<Target>,
    only: Option<Vec<String>>,
    moved: BTreeMap<String, Pt>,
    scenarios: Vec<String>,
    loading: bool,
    error: Option<String>,
    /// `SHERPA_IDE_CANVAS_BENCH`: pan every frame and report frame times (plan I7, 60 fps).
    bench: Option<(Instant, Vec<f32>, Instant)>,
    /// Shapes drawn per frame during the bench.
    bench_shapes: Vec<usize>,
    /// A deep link's level to open once the story is read.
    pub(crate) link: Option<String>,
}

fn tone(c: Colors, t: Tone) -> Hsla {
    c.get(match t {
        Tone::Paper => Token::Canvas,
        Tone::Ground => Token::Island,
        Tone::Line => Token::Line,
        Tone::LineStrong => Token::LineStrong,
        Tone::Ink => Token::Ink,
        Tone::Ink2 => Token::Ink2,
        Tone::Ink3 => Token::Ink3,
        Tone::Accent => Token::Accent,
        Tone::Human => Token::Human,
        Tone::Bad => Token::Bad,
        Tone::Island => Token::Sel,
    })
}

fn small(c: Colors, t: Token, text: impl Into<SharedString>) -> Div {
    div().text_size(px(size::SMALL_TEXT)).text_color(c.get(t)).child(text.into())
}

impl Shell {
    fn story_acts(&mut self) -> Option<Arc<Acts>> {
        self.work_acts()
    }

    fn story_positions(&self) -> Positions {
        Positions::new(&self.settings_folder, &self.launch.root)
    }

    /// Opens the storyboard and reads the story.
    pub(crate) fn open_story(&mut self, cx: &mut Context<Self>) {
        self.center = Center::Story;
        if self.story.bench.is_none()
            && let Some(spec) = std::env::var("SHERPA_IDE_CANVAS_BENCH").ok()
        {
            // `<features>x<screens>`: a synthetic story, never the project's, to measure the canvas (plan I7).
            self.story.bench = Some((Instant::now(), Vec::new(), Instant::now()));
            if let Some((f, s)) = spec.trim_end_matches("@fit").split_once('x').and_then(|(f, s)| Some((f.parse().ok()?, s.parse().ok()?)))
            {
                self.story.story = Some(ide_canvas::fixture::synthetic(f, s));
                let level = self.story.link.take().map(|l| story_level(&l)).unwrap_or(Level::App);
                self.story_go(level, cx);
                return;
            }
        }
        let Some(acts) = self.story_acts() else {
            self.story.error = Some("The engine is not connected: the IR cannot be read.".into());
            cx.notify();
            return;
        };
        let irs: Vec<(String, String, String)> =
            self.snapshot.project.state.irs.iter().map(|i| (i.id.clone(), i.kind.clone(), i.path.clone())).collect();
        self.story.loading = true;
        self.story.error = None;
        let task = self.runtime.spawn(async move { acts.story(&irs).await });
        cx.spawn(async move |this, cx| {
            let answer = task.await.unwrap_or_else(|e| Err(ActError::Connection(e.to_string())));
            let _ = this.update(cx, |this, cx| {
                this.story.loading = false;
                match answer {
                    Ok(story) => {
                        this.story.story = Some(story);
                        let level = match this.story.link.take() {
                            Some(l) => story_level(&l),
                            None => this.story.level.clone().unwrap_or(Level::App),
                        };
                        this.story_go(level, cx);
                    }
                    Err(e) => this.story.error = Some(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn story_go(&mut self, level: Level, cx: &mut Context<Self>) {
        let Some(story) = &self.story.story else { return };
        self.story.moved = match &level {
            Level::Feature(ir) => self.story_positions().get(ir),
            _ => BTreeMap::new(),
        };
        self.story.scene = Some(Scene::new(story, level.clone(), &self.story.moved, self.story.only.as_deref()));
        self.story.scenarios.clear();
        if let Level::Screen(ir, screen) = &level
            && let Some(acts) = self.story_acts()
        {
            let (ir, screen) = (ir.clone(), screen.clone());
            let task = self.runtime.spawn(async move { acts.screen_scenarios(&ir, &screen).await });
            cx.spawn(async move |this, cx| {
                let Ok(Ok(list)) = task.await else { return };
                let _ = this.update(cx, |this, cx| {
                    this.story.scenarios = list;
                    cx.notify();
                });
            })
            .detach();
        }
        self.story.level = Some(level);
        self.story.selected = None;
        self.story.fit = true;
        cx.notify();
    }

    fn story_rebuild(&mut self) {
        if let (Some(story), Some(level)) = (&self.story.story, &self.story.level) {
            self.story.scene = Some(Scene::new(story, level.clone(), &self.story.moved, self.story.only.as_deref()));
        }
    }

    fn story_view_point(&self, p: Point<Pixels>) -> Pt {
        let (x, y, ..) = self.story.bounds.get();
        Pt::new(f32::from(p.x) - x, f32::from(p.y) - y)
    }

    fn story_view_size(&self) -> Pt {
        let (.., w, h) = self.story.bounds.get();
        Pt::new(w.max(1.0), h.max(1.0))
    }

    /// Opens the selected element in the IR view, on its line.
    fn story_reveal(&mut self, cx: &mut Context<Self>) {
        let Some(t) = self.story.selected.clone() else { return };
        let (ir, address) = match t {
            Target::Feature { ir, address } => match (address, self.story.story.as_ref().and_then(|s| s.composition.clone())) {
                (Some(a), Some(c)) => (c, a),
                _ => (ir, String::new()),
            },
            Target::Screen { ir, address, .. } | Target::Link { ir, address, .. } | Target::AppLink { ir, address } => (ir, address),
        };
        self.open_ir(ir, cx);
        if !address.is_empty() {
            self.ir.link = Some(("reveal".into(), Some(address)));
        }
    }

    fn story_down(&mut self, t: &Target, cx: &mut Context<Self>) {
        match (t, self.story.level.clone()) {
            (Target::Feature { ir, .. }, _) => self.story_go(Level::Feature(ir.clone()), cx),
            (Target::Screen { ir, screen, .. }, Some(Level::App)) => {
                let (ir, screen) = (ir.clone(), screen.clone());
                self.story_go(Level::Feature(ir.clone()), cx);
                self.story.selected = Some(Target::Screen { ir: ir.clone(), screen: screen.clone(), address: format!("screens/{screen}") });
            }
            (Target::Screen { ir, screen, .. }, _) => self.story_go(Level::Screen(ir.clone(), screen.clone()), cx),
            _ => {}
        }
    }

    fn story_mouse_down(&mut self, e: &MouseDownEvent, cx: &mut Context<Self>) {
        let v = self.story_view_point(e.position);
        let Some(scene) = &self.story.scene else { return };
        let at = self.story.camera.to_canvas(v);
        let hit = scene.hit(at).cloned();
        if e.click_count >= 2 {
            if let Some(t) = hit {
                self.story_down(&t, cx);
            }
            return;
        }
        self.story.selected = hit.clone();
        self.story.drag = Some(match (&hit, &self.story.level) {
            (Some(Target::Screen { ir, screen, .. }), Some(Level::Feature(_))) => {
                let corner = scene.screen_rect(ir, screen).map(|r| Pt::new(r.x, r.y)).unwrap_or_default();
                self.story.dragged_screen = Some(screen.clone());
                Drag::Move { from: at, corner, moved: false }
            }
            _ => Drag::Pan { last: v },
        });
        cx.notify();
    }

    fn story_mouse_move(&mut self, e: &MouseMoveEvent, cx: &mut Context<Self>) {
        if e.pressed_button != Some(MouseButton::Left) {
            return;
        }
        let v = self.story_view_point(e.position);
        match self.story.drag {
            Some(Drag::Pan { last }) => {
                self.story.camera.pan(Pt::new(v.x - last.x, v.y - last.y));
                self.story.drag = Some(Drag::Pan { last: v });
                cx.notify();
            }
            Some(Drag::Move { from, corner, .. }) => {
                let at = self.story.camera.to_canvas(v);
                if let Some(screen) = self.story.dragged_screen.clone() {
                    self.story.moved.insert(screen, Pt::new(corner.x + at.x - from.x, corner.y + at.y - from.y));
                    self.story.drag = Some(Drag::Move { from, corner, moved: true });
                    self.story_rebuild();
                    cx.notify();
                }
            }
            None => {}
        }
    }

    fn story_mouse_up(&mut self, cx: &mut Context<Self>) {
        if let (Some(Drag::Move { moved: true, .. }), Some(screen), Some(Level::Feature(ir))) =
            (self.story.drag, self.story.dragged_screen.clone(), self.story.level.clone())
            && let Some(p) = self.story.moved.get(&screen).copied()
            && let Err(e) = self.story_positions().set(&ir, &screen, p)
        {
            self.story.error = Some(format!("The new place of {screen} could not be kept: {e}"));
        }
        self.story.drag = None;
        self.story.dragged_screen = None;
        cx.notify();
    }

    fn story_scroll(&mut self, e: &ScrollEvent, cx: &mut Context<Self>) {
        let v = self.story_view_point(e.position);
        let d = e.delta.pixel_delta(px(16.));
        if e.modifiers.platform || e.modifiers.control {
            self.story.camera.zoom_at(v, (1.0 - f32::from(d.y) / 400.0).clamp(0.5, 2.0));
        } else {
            self.story.camera.pan(Pt::new(f32::from(d.x), f32::from(d.y)));
        }
        cx.notify();
    }

    // ---- drawing ----

    pub(crate) fn render_story(&mut self, c: Colors, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let view = self.story_view_size();
        if self.story.fit && view.x <= 1.0 {
            // The canvas's size is known once it is painted: fit on the next frame.
            window.request_animation_frame();
        }
        if self.story.fit
            && view.x > 1.0
            && let Some(scene) = &self.story.scene
        {
            self.story.camera = Camera::fit(scene.layout.bounds, view);
            if let Some(Target::Screen { ir, screen, .. }) = &self.story.selected
                && let Some(r) = scene.screen_rect(ir, screen)
            {
                self.story.camera.center_on(r.center(), view);
            }
            self.story.fit = false;
            if self.story.bench.is_some() && !std::env::var("SHERPA_IDE_CANVAS_BENCH").unwrap_or_default().ends_with("@fit") {
                // Measure the hardest case: wireframes drawn whole and filling the view.
                self.story.camera.scale = 1.0;
                if let Some(first) = scene.layout.screens.first() {
                    self.story.camera.origin = Pt::new(first.rect.x - 40.0, first.rect.y - 60.0);
                }
            }
        }
        if let Some((start, frames, last)) = self.story.bench.as_mut() {
            let now = Instant::now();
            frames.push(now.duration_since(*last).as_secs_f32() * 1000.0);
            *last = now;
            let t = now.duration_since(*start).as_secs_f32();
            // Sway around where the bench started (±60 px), so the view stays on the wireframes.
            let (a, b) = (60.0 * (t * 2.0).sin(), 40.0 * (t * 1.5).sin());
            let (pa, pb) = (60.0 * ((t - 0.016) * 2.0).sin(), 40.0 * ((t - 0.016) * 1.5).sin());
            self.story.camera.pan(Pt::new(a - pa, b - pb));
            if t > 6.0 {
                let mut f: Vec<f32> = frames.iter().skip(30).copied().collect();
                f.sort_by(f32::total_cmp);
                if !f.is_empty() {
                    let mean = f.iter().sum::<f32>() / f.len() as f32;
                    let shapes = &self.story.bench_shapes;
                    eprintln!(
                        "canvas bench: {} frames, mean {:.1} ms ({:.0} fps), p95 {:.1} ms, max {:.1} ms; shapes drawn per frame: min {}, mean {}, max {}",
                        f.len(),
                        mean,
                        1000.0 / mean,
                        f[f.len() * 95 / 100],
                        f[f.len() - 1],
                        shapes.iter().min().unwrap_or(&0),
                        shapes.iter().sum::<usize>() / shapes.len().max(1),
                        shapes.iter().max().unwrap_or(&0)
                    );
                }
                self.story.bench = None;
            } else {
                window.request_animation_frame();
            }
        }
        let mut col = div().size_full().flex().flex_col().bg(c.get(Token::Canvas));
        col = col.child(self.render_story_strip(c, cx));
        if let Some(e) = &self.story.error {
            col = col.child(div().px(px(12.)).py(px(5.)).text_color(c.get(Token::Bad)).child(e.clone()));
        }
        let Some(story) = self.story.story.clone() else {
            let text = if self.story.loading { "Reading the composition and the features…" } else { "No story yet." };
            return col.child(div().p(px(16.)).text_color(c.get(Token::Ink3)).child(text)).into_any_element();
        };
        if story.features.is_empty() {
            return col
                .child(div().p(px(16.)).text_color(c.get(Token::Ink3)).child("The project holds no feature: there is nothing to draw yet."))
                .into_any_element();
        }
        let shapes = self.story.scene.as_ref().map(|s| s.shapes(&story, &self.story.camera, view)).unwrap_or_default();
        if self.story.bench.is_some() {
            self.story.bench_shapes.push(shapes.len());
        }
        let bounds = self.story.bounds.clone();
        let canvas_area = div()
            .id("story-canvas")
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .bg(c.get(Token::Canvas))
            .cursor(if self.story.drag.is_some() { CursorStyle::ClosedHand } else { CursorStyle::Arrow })
            .on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _, cx| this.story_mouse_down(e, cx)))
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| this.story_mouse_move(e, cx)))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _: &MouseUpEvent, _, cx| this.story_mouse_up(cx)))
            .on_scroll(cx.listener(|this, e: &ScrollEvent, _, cx| this.story_scroll(e, cx)))
            .child(
                canvas(
                    move |b, _, _| {
                        bounds.set((f32::from(b.origin.x), f32::from(b.origin.y), f32::from(b.size.width), f32::from(b.size.height)));
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .children(shapes.into_iter().flat_map(|s| draw(c, s)))
            .children(self.render_minimap(c, &story, view));
        col.child(div().flex_1().min_h_0().flex().child(canvas_area).child(self.render_story_side(c, &story, cx))).into_any_element()
    }

    fn render_story_strip(&mut self, c: Colors, cx: &mut Context<Self>) -> impl IntoElement {
        let level = self.story.level.clone().unwrap_or(Level::App);
        let mut crumbs = div().flex().items_center().gap(px(6.));
        let app = self.story.story.as_ref().and_then(|s| s.app.clone()).unwrap_or_else(|| "App".into());
        crumbs = crumbs.child(
            crumb("crumb-app", app, !matches!(level, Level::App), c).on_click(cx.listener(|this, _, _, cx| this.story_go(Level::App, cx))),
        );
        if let Level::Feature(ir) | Level::Screen(ir, _) = &level {
            let title = self.story.story.as_ref().and_then(|s| s.feature(ir)).map(|f| f.title.clone()).unwrap_or_else(|| ir.clone());
            let ir2 = ir.clone();
            crumbs = crumbs.child(small(c, Token::Ink3, "›")).child(
                crumb("crumb-feature", title, matches!(level, Level::Screen(..)), c)
                    .on_click(cx.listener(move |this, _, _, cx| this.story_go(Level::Feature(ir2.clone()), cx))),
            );
        }
        if let Level::Screen(_, screen) = &level {
            crumbs = crumbs.child(small(c, Token::Ink3, "›")).child(crumb("crumb-screen", screen.clone(), false, c));
        }
        div()
            .px(px(12.))
            .py(px(5.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(10.))
            .bg(c.get(Token::Island))
            .border_b_1()
            .border_color(c.get(Token::Line))
            .child(div().text_color(c.get(Token::Ink3)).child("▣"))
            .child(div().text_color(c.get(Token::Ink2)).child("Read-only map · draft wireframes, not the native render"))
            .child(
                div()
                    .px(px(6.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(c.get(Token::LineStrong))
                    .text_size(px(size::SMALL_TEXT))
                    .text_color(c.get(Token::Ink2))
                    .child(level.tag()),
            )
            .child(crumbs)
            .child(div().flex_1())
            .children(self.story.scene.as_ref().map(|s| small(c, Token::Ink3, s.caption.clone())))
            .child(button("story-fit", "Fit", false, c).on_click(cx.listener(|this, _, _, cx| {
                this.story.fit = true;
                cx.notify();
            })))
            .when(matches!(level, Level::Feature(_)) && !self.story.moved.is_empty(), |d| {
                d.child(button("story-reset", "Reset layout", false, c).on_click(cx.listener(|this, _, _, cx| {
                    if let Some(Level::Feature(ir)) = this.story.level.clone() {
                        let _ = this.story_positions().reset(&ir);
                        this.story_go(Level::Feature(ir), cx);
                    }
                })))
            })
            .child(button("story-reload", "Refresh", false, c).on_click(cx.listener(|this, _, _, cx| this.open_story(cx))))
    }

    fn render_minimap(&self, c: Colors, story: &Story, view: Pt) -> Option<AnyElement> {
        let scene = self.story.scene.as_ref()?;
        let b = scene.layout.bounds;
        if b.w <= 0.0 || matches!(scene.level, Level::Screen(..)) {
            return None;
        }
        let (mw, mh) = (180.0f32, 120.0f32);
        let k = (mw / b.w).min(mh / b.h);
        let map = |r: ide_canvas::Rect| (px((r.x - b.x) * k), px((r.y - b.y) * k), px((r.w * k).max(1.5)), px((r.h * k).max(1.5)));
        let mut d = div()
            .absolute()
            .right(px(12.))
            .bottom(px(12.))
            .w(px(mw + 8.0))
            .h(px(mh + 8.0))
            .p(px(4.))
            .rounded(px(8.))
            // A light minimap (brief section 5): the island ground, quiet screens, a clear viewport frame.
            .bg(c.get(Token::Island))
            .border_1()
            .border_color(c.get(Token::Line))
            .shadow_sm()
            .child(
                div()
                    .relative()
                    .size_full()
                    .children(scene.layout.clusters.iter().map(|cl| {
                        let (x, y, w, h) = map(cl.rect);
                        div().absolute().left(x).top(y).w(w).h(h).rounded(px(2.)).border_1().border_color(c.get(Token::Line))
                    }))
                    .children(scene.layout.screens.iter().map(|p| {
                        let (x, y, w, h) = map(p.rect);
                        let empty = story.feature(&p.feature).is_none();
                        div()
                            .absolute()
                            .left(x)
                            .top(y)
                            .w(w)
                            .h(h)
                            .rounded(px(1.))
                            .bg(c.get(if empty { Token::Human } else { Token::Sel }))
                            .border_1()
                            .border_color(c.get(Token::Line))
                    })),
            );
        // The part of the map the view shows, clipped to the map.
        let vis = self.story.camera.visible(view);
        let (x0, y0) = (((vis.x - b.x) * k).clamp(0.0, mw), ((vis.y - b.y) * k).clamp(0.0, mh));
        let (x1, y1) = (((vis.right() - b.x) * k).clamp(0.0, mw), ((vis.bottom() - b.y) * k).clamp(0.0, mh));
        {
            d = d.child(
                div()
                    .absolute()
                    .left(px(x0 + 4.0))
                    .top(px(y0 + 4.0))
                    .w(px((x1 - x0).max(2.0)))
                    .h(px((y1 - y0).max(2.0)))
                    .rounded(px(2.))
                    .border_2()
                    .border_color(c.get(Token::Accent))
                    .bg(c.get(Token::Accent).opacity(0.06)),
            );
        }
        Some(d.into_any_element())
    }

    fn render_story_side(&mut self, c: Colors, story: &Story, cx: &mut Context<Self>) -> impl IntoElement {
        let mut side = div()
            .id("story-side")
            .w(px(280.))
            .h_full()
            .flex_shrink_0()
            .overflow_y_scroll()
            .border_l_1()
            .border_color(c.get(Token::Line))
            .bg(c.get(Token::Island))
            .p(px(12.))
            .flex()
            .flex_col()
            .gap(px(8.));
        // The selection and its connections.
        match self.story.selected.clone() {
            Some(t) => {
                let (title, lines) = describe(story, &t);
                side = side.child(div().font_weight(FontWeight::SEMIBOLD).text_color(c.get(Token::Ink)).child(title));
                for l in lines {
                    side = side.child(small(c, Token::Ink2, l));
                }
                side = side.child(
                    button("story-reveal", "Reveal in IR view", true, c).on_click(cx.listener(|this, _, _, cx| this.story_reveal(cx))),
                );
                if matches!(t, Target::Feature { .. } | Target::Screen { .. }) {
                    let t2 = t.clone();
                    side = side.child(
                        button("story-down", "Open the next level", false, c)
                            .on_click(cx.listener(move |this, _, _, cx| this.story_down(&t2, cx))),
                    );
                }
            }
            None => {
                side = side.child(small(
                    c,
                    Token::Ink3,
                    "Click a feature, a screen or a link to see it here; double-click to go down a level; drag to pan, ⌘-scroll to zoom.",
                ));
            }
        }
        if let Some(Level::Screen(_, screen)) = &self.story.level {
            side = side
                .child(div().pt(px(6.)).font_weight(FontWeight::SEMIBOLD).text_color(c.get(Token::Ink)).child("Scenarios that show it"));
            if self.story.scenarios.is_empty() {
                side = side.child(small(c, Token::Ink3, format!("No scenario step shows {screen}.")));
            }
            for s in &self.story.scenarios {
                side = side.child(small(c, Token::Ink2, s.clone()));
            }
        }
        if matches!(self.story.level, Some(Level::App)) {
            side = side.child(div().pt(px(6.)).font_weight(FontWeight::SEMIBOLD).text_color(c.get(Token::Ink)).child("Features"));
            for (i, f) in story.features.iter().enumerate() {
                let shown = self.story.only.as_ref().is_none_or(|o| o.contains(&f.ir));
                let ir = f.ir.clone();
                side = side.child(
                    div()
                        .id(("story-filter", i))
                        .aria_label(format!("{} {}, {} screen(s)", if shown { "Hide" } else { "Show" }, f.title, f.screens.len()))
                        .flex()
                        .gap(px(6.))
                        .cursor_pointer()
                        .pressable(c)
                        .child(small(c, if shown { Token::Accent } else { Token::Ink3 }, if shown { "☑" } else { "☐" }))
                        .child(small(c, Token::Ink2, format!("{} ({})", f.title, f.screens.len())))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let all: Vec<String> =
                                this.story.story.as_ref().map(|s| s.features.iter().map(|f| f.ir.clone()).collect()).unwrap_or_default();
                            let mut only = this.story.only.clone().unwrap_or_else(|| all.clone());
                            if only.contains(&ir) {
                                only.retain(|x| *x != ir);
                            } else {
                                only.push(ir.clone());
                            }
                            this.story.only = if only.len() == all.len() { None } else { Some(only) };
                            this.story_rebuild();
                            this.story.fit = true;
                            cx.notify();
                        })),
                );
            }
        }
        if !story.problems.is_empty() {
            side = side.child(
                div()
                    .pt(px(6.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c.get(Token::Human))
                    .child(format!("What cannot be drawn ({})", story.problems.len())),
            );
            for p in &story.problems {
                side = side.child(small(c, Token::Ink2, p.message.clone()));
            }
        }
        side
    }
}

fn crumb(id: &'static str, text: String, link: bool, c: Colors) -> Stateful<Div> {
    div()
        .id(id)
        .aria_label(text.clone())
        .text_color(c.get(if link { Token::Accent } else { Token::Ink }))
        .when(link, |d| d.cursor_pointer().pressable(c))
        .child(text)
}

/// A deep link's level: `story:`, `story:<feature>`, `story:<feature>:<screen>`.
fn story_level(arg: &str) -> Level {
    match arg.split_once(':') {
        Some((f, s)) => Level::Screen(f.into(), s.into()),
        None if !arg.is_empty() => Level::Feature(arg.into()),
        None => Level::App,
    }
}

/// The selection in words: what it is, and its connections (routes in and out, links of the app).
fn describe(story: &Story, t: &Target) -> (String, Vec<String>) {
    match t {
        Target::Feature { ir, .. } => {
            let f = story.feature(ir);
            let n = f.map_or(0, |f| f.screens.len());
            let mut lines = vec![format!("{ir} · {n} screen(s), {} route(s)", f.map_or(0, |f| f.routes.len()))];
            for l in story.links.iter().filter(|l| &l.to == ir) {
                lines.push(format!("← {} ({})", l.from.clone().unwrap_or_else(|| "the app's start".into()), l.title));
            }
            for l in story.links.iter().filter(|l| l.from.as_deref() == Some(ir.as_str())) {
                lines.push(format!("→ {} ({})", l.to, l.title));
            }
            (f.map(|f| f.title.clone()).unwrap_or_else(|| ir.clone()), lines)
        }
        Target::Screen { ir, screen, .. } => {
            let f = story.feature(ir);
            let s = f.and_then(|f| f.screen(screen));
            let mut lines = vec![format!("{screen} in {ir}")];
            if let Some(s) = s {
                lines.push(format!("States: {}", if s.states.is_empty() { "none".into() } else { s.states.join(", ") }));
                lines.push(format!("{} node(s) in its semantic view", s.view.len()));
            }
            if let Some(f) = f {
                if f.entries.contains(screen) {
                    lines.push("An entry of the feature opens on it.".into());
                }
                for r in f.routes.iter().filter(|r| &r.to == screen) {
                    lines.push(format!("← {} from {} ({})", r.id, r.from, r.kind));
                }
                for r in f.routes.iter().filter(|r| &r.from == screen) {
                    lines.push(format!("→ {} to {} ({})", r.id, r.to, r.kind));
                }
            }
            (s.map(|s| s.title.clone()).unwrap_or_else(|| screen.clone()), lines)
        }
        Target::Link { ir, routes, .. } => {
            let f = story.feature(ir);
            let lines = routes
                .iter()
                .filter_map(|id| f.and_then(|f| f.routes.iter().find(|r| &r.id == id)))
                .map(|r| format!("{}: {} → {} ({}), {}", r.id, r.from, r.to, r.kind, r.title))
                .collect();
            (if routes.len() > 1 { format!("{} links", routes.len()) } else { "Route".into() }, lines)
        }
        Target::AppLink { address, .. } => {
            let l = story.links.iter().find(|l| &l.address == address);
            (
                "Link between features".into(),
                l.map(|l| vec![format!("{} → {}: {}", l.from.clone().unwrap_or_else(|| "start".into()), l.to, l.title)])
                    .unwrap_or_default(),
            )
        }
    }
}

/// One shape as positioned elements. Paths are orthogonal, so each segment is a thin bar; the arrow is a glyph.
fn draw(c: Colors, s: Shape) -> Vec<AnyElement> {
    match s {
        Shape::Rect { rect, fill, stroke, radius, dashed } => {
            let mut d = div().absolute().left(px(rect.x)).top(px(rect.y)).w(px(rect.w)).h(px(rect.h)).rounded(px(radius));
            if let Some(f) = fill {
                d = d.bg(tone(c, f));
            }
            if let Some(st) = stroke {
                d = d.border_1().border_color(tone(c, st));
                if dashed {
                    d = d.border_dashed();
                }
            }
            vec![d.into_any_element()]
        }
        Shape::Text { at, text, size, tone: t, bold, max_width } => vec![
            div()
                .absolute()
                .left(px(at.x))
                .top(px(at.y))
                .max_w(px(max_width.max(10.0)))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(size))
                .line_height(px(size * 1.25))
                .text_color(tone(c, t))
                .when(bold, |d| d.font_weight(FontWeight::SEMIBOLD))
                .child(text)
                .into_any_element(),
        ],
        Shape::Path { points, tone: t, width, dashed, arrow } => {
            let color = tone(c, t);
            let mut out: Vec<AnyElement> = points
                .windows(2)
                .map(|w| {
                    let (x, y) = (w[0].x.min(w[1].x), w[0].y.min(w[1].y));
                    let (dx, dy) = ((w[0].x - w[1].x).abs(), (w[0].y - w[1].y).abs());
                    let bar = div().absolute().left(px(x - width / 2.0)).top(px(y - width / 2.0)).w(px(dx + width)).h(px(dy + width));
                    if dashed {
                        let b = if dx >= dy { bar.border_t_1() } else { bar.border_l_1() };
                        b.border_dashed().border_color(color).into_any_element()
                    } else {
                        bar.bg(color).into_any_element()
                    }
                })
                .collect();
            if arrow && points.len() >= 2 {
                let (a, b) = (points[points.len() - 2], points[points.len() - 1]);
                let glyph = if b.x > a.x {
                    "▶"
                } else if b.x < a.x {
                    "◀"
                } else if b.y > a.y {
                    "▼"
                } else {
                    "▲"
                };
                out.push(
                    div()
                        .absolute()
                        .left(px(b.x - 5.0))
                        .top(px(b.y - 7.0))
                        .text_size(px(10.))
                        .line_height(px(14.))
                        .text_color(color)
                        .child(glyph)
                        .into_any_element(),
                );
            }
            out
        }
    }
}
