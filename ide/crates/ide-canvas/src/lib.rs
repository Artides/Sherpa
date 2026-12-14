//! The storyboard (plan 7.7, 5.1.8–5.1.9): a read-only map of the app drawn from the IR. Three levels of semantic zoom,
//! App → Feature → Screen. This crate holds the model, the layout (layered graph per feature, orthogonal routing,
//! parallel links aggregated), the camera, the shapes to draw and what a click hits, and the positions a person adjusts
//! (kept in the IDE's data folder, never the project). It knows no toolkit: the window draws [`Shape`]s.

pub mod fixture;
pub mod layout;
pub mod model;
pub mod positions;
pub mod scene;

pub use layout::{Layout, Placed, Routed};
pub use model::{Feature, Problem, Route, Screen, Story, ViewNode};
pub use scene::{Camera, Hit, Level, Scene, Shape, Target, Tone};

/// A point or a size in canvas units (one unit is one logical pixel at scale 1).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pt {
    pub x: f32,
    pub y: f32,
}

impl Pt {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn center(&self) -> Pt {
        Pt::new(self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    pub fn contains(&self, p: Pt) -> bool {
        p.x >= self.x && p.x <= self.right() && p.y >= self.y && p.y <= self.bottom()
    }

    /// Whether two rectangles share any area (touching edges do not count).
    pub fn overlaps(&self, o: &Rect) -> bool {
        self.x < o.right() && o.x < self.right() && self.y < o.bottom() && o.y < self.bottom()
    }

    pub fn union(&self, o: &Rect) -> Rect {
        let (x, y) = (self.x.min(o.x), self.y.min(o.y));
        Rect::new(x, y, self.right().max(o.right()) - x, self.bottom().max(o.bottom()) - y)
    }

    pub fn inflate(&self, by: f32) -> Rect {
        Rect::new(self.x - by, self.y - by, self.w + 2.0 * by, self.h + 2.0 * by)
    }

    pub fn offset(&self, d: Pt) -> Rect {
        Rect::new(self.x + d.x, self.y + d.y, self.w, self.h)
    }
}
