//! Spike S1, GPUI (through gpui-kit 0.13, which pins the gpui-pre 0.3.16 snapshot). Three probes of docs/ide/plan.md 8.2:
//!   editor  a 5,000-line Swift file in the code editor, tree-sitter highlighting
//!   shell   the shell of 7.1 with the tokens of section 6, a tree of 2,000 rows, the 336 px drawer animated
//!   canvas  50 wireframes, pan and zoom
//! `--auto` drives the probe for a few seconds (scroll, drawer, pan and zoom every frame), prints one JSON line with the
//! measurements, and quits.

use std::time::{Duration, Instant};

use gpui_kit::component::input::{Editor, EditorState};
use gpui_kit::*;

const AUTO_SECONDS: u64 = 5;

/// CPU seconds this process has used (user + system), from `ps`.
fn cpu_seconds() -> f64 {
    let out = std::process::Command::new("ps").args(["-o", "time=", "-p", &std::process::id().to_string()]).output();
    let text = out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    // [[hh:]mm:]ss.cc
    text.split(':').fold(0.0, |acc, part| acc * 60.0 + part.parse::<f64>().unwrap_or(0.0))
}


fn swift_text() -> String {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/notes/generated/ios");
    let mut sources = Vec::new();
    collect(&root, &mut sources);
    sources.sort();
    let mut text = String::new();
    let mut lines = 0;
    'outer: loop {
        for path in &sources {
            for line in std::fs::read_to_string(path).unwrap_or_default().lines() {
                text.push_str(line);
                text.push('\n');
                lines += 1;
                if lines == 5000 {
                    break 'outer;
                }
            }
        }
    }
    text
}

fn collect(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, out);
        } else if path.extension().is_some_and(|e| e == "swift") {
            out.push(path);
        }
    }
}

/// Frame intervals, measured between renders.
struct Meter {
    started: Instant,
    process_start: Instant,
    first_frame: Option<Duration>,
    last: Option<Instant>,
    intervals: Vec<f64>,
    cpu_at_start: f64,
    auto: bool,
    probe: &'static str,
}

impl Meter {
    fn new(probe: &'static str, auto: bool, process_start: Instant) -> Self {
        Self { started: Instant::now(), process_start, first_frame: None, last: None, intervals: Vec::new(), cpu_at_start: 0.0, auto, probe }
    }

    /// Records a frame; true when the auto run is over.
    fn frame(&mut self) -> bool {
        let now = Instant::now();
        if self.first_frame.is_none() {
            self.first_frame = Some(now - self.process_start);
            self.started = now;
            self.cpu_at_start = cpu_seconds();
        }
        if let Some(last) = self.last {
            self.intervals.push((now - last).as_secs_f64() * 1000.0);
        }
        self.last = Some(now);
        self.auto && now - self.started > Duration::from_secs(AUTO_SECONDS)
    }

    fn elapsed(&self) -> f32 {
        self.started.elapsed().as_secs_f32()
    }

    fn report(&self) {
        let mut sorted = self.intervals.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let pick = |q: f64| sorted.get(((sorted.len() as f64 - 1.0) * q) as usize).copied().unwrap_or(0.0);
        let secs = self.intervals.iter().sum::<f64>() / 1000.0;
        let rss = rss_kb();
        println!(
            "{{\"toolkit\":\"gpui\",\"probe\":\"{}\",\"first_frame_ms\":{:.0},\"frames\":{},\"fps\":{:.1},\"p50_ms\":{:.2},\"p95_ms\":{:.2},\"p99_ms\":{:.2},\"max_ms\":{:.2},\"over_16_7ms\":{},\"rss_mb\":{:.0},\"cpu_ms_per_frame\":{:.2},\"cpu_percent\":{:.1}}}",
            self.probe,
            self.first_frame.unwrap_or_default().as_secs_f64() * 1000.0,
            self.intervals.len(),
            self.intervals.len() as f64 / secs.max(0.001),
            pick(0.5),
            pick(0.95),
            pick(0.99),
            sorted.last().copied().unwrap_or(0.0),
            self.intervals.iter().filter(|i| **i > 16.7).count(),
            rss as f64 / 1024.0,
            (cpu_seconds() - self.cpu_at_start) * 1000.0 / (self.intervals.len().max(1) as f64),
            (cpu_seconds() - self.cpu_at_start) * 100.0 / self.started.elapsed().as_secs_f64()
        );
    }
}

fn rss_kb() -> u64 {
    std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .ok()
        .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse().ok())
        .unwrap_or(0)
}

// ---- the tokens of plan section 6.1 (light) ----

fn hex(v: u32) -> Hsla {
    rgb(v).into()
}
struct Tokens;
impl Tokens {
    const FRAME: u32 = 0xE8EBE8;
    const ISLAND: u32 = 0xF6F7F5;
    const CANVAS: u32 = 0xFFFFFF;
    const RAISED: u32 = 0xFFFFFF;
    const LINE: u32 = 0xD6DCD7;
    const INK: u32 = 0x1A1F1C;
    const INK2: u32 = 0x454E49;
    const ACCENT: u32 = 0x0A6496;
    const HUMAN: u32 = 0x805800;
    const HUMAN_TINT: u32 = 0xE8E4D8;
}

// ---- probe a: the editor ----

struct EditorProbe {
    state: Entity<EditorState>,
    meter: Meter,
}

impl Render for EditorProbe {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.meter.frame() {
            self.meter.report();
            cx.quit();
        }
        if self.meter.auto {
            // Scroll down at 2,400 px/s, then back up: smooth scrolling through the whole file.
            let t = self.meter.elapsed();
            let y = -((t * 2400.0) % 60000.0) as f64;
            self.state.update(cx, |s, cx| s.set_scroll_y_f64(y, cx));
            window.request_animation_frame();
        }
        div().size_full().bg(hex(Tokens::CANVAS)).child(Editor::new(&self.state).h_full())
    }
}

// ---- probe b: the shell ----

struct ShellProbe {
    meter: Meter,
    drawer_open: bool,
    drawer_changed: Instant,
    list: UniformListScrollHandle,
}

impl Render for ShellProbe {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.meter.frame() {
            self.meter.report();
            cx.quit();
        }
        // The drawer: 280 ms with the enter curve cubic-bezier(.16,1,.3,1), approximated by ease-out cubic.
        let t = (self.drawer_changed.elapsed().as_secs_f32() / 0.28).min(1.0);
        let eased = 1.0 - (1.0 - t).powi(3);
        let width = if self.drawer_open { 336.0 * eased } else { 336.0 * (1.0 - eased) };
        if self.meter.auto {
            if self.drawer_changed.elapsed() > Duration::from_millis(600) {
                self.drawer_open = !self.drawer_open;
                self.drawer_changed = Instant::now();
            }
            let row = ((self.meter.elapsed() * 120.0) as usize) % 2000;
            self.list.scroll_to_item(row, ScrollStrategy::Top);
            window.request_animation_frame();
        } else if t < 1.0 {
            window.request_animation_frame();
        }
        let toggle = cx.listener(|this, _: &ClickEvent, window, _| {
            this.drawer_open = !this.drawer_open;
            this.drawer_changed = Instant::now();
            window.request_animation_frame();
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(hex(Tokens::FRAME))
            .text_color(hex(Tokens::INK))
            .text_size(px(13.))
            .child(
                div()
                    .h(px(40.))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .border_b_1()
                    .border_color(hex(Tokens::LINE))
                    .child("notes")
                    .child(div().flex().gap_1().children((0..6).map(|i| {
                        div().w(px(48.)).h(px(6.)).rounded_sm().bg(hex(if i < 3 { 0x176B3F } else if i == 3 { Tokens::HUMAN } else { 0x727C76 }))
                    })))
                    .child(
                        div()
                            .id("needs-you")
                            .px_2()
                            .rounded_md()
                            .bg(hex(Tokens::HUMAN_TINT))
                            .text_color(hex(Tokens::HUMAN))
                            .child("needs you · 2")
                            .on_click(toggle),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .flex()
                    .min_h_0()
                    .child(
                        div().w(px(260.)).h_full().bg(hex(Tokens::ISLAND)).border_r_1().border_color(hex(Tokens::LINE)).child(
                            uniform_list("tree", 2000, |range, _window, _cx| {
                                range
                                    .map(|i| {
                                        div()
                                            .id(i)
                                            .h(px(28.))
                                            .px(px(12. + 12. * (i % 4) as f32))
                                            .flex()
                                            .items_center()
                                            .text_color(hex(Tokens::INK2))
                                            .hover(|s| s.bg(hex(0xEDF0ED)))
                                            .child(format!("notes.feature · element {i}"))
                                    })
                                    .collect()
                            })
                            .track_scroll(&self.list)
                            .h_full(),
                        ),
                    )
                    .child(div().flex_1().h_full().bg(hex(Tokens::CANVAS)).p_3().child("Editor area"))
                    .child(
                        div()
                            .w(px(width))
                            .h_full()
                            .overflow_hidden()
                            .bg(hex(Tokens::RAISED))
                            .border_l_1()
                            .border_color(hex(Tokens::LINE))
                            .child(div().w(px(336.)).p_3().child("Sign the Result packet").child(
                                div().mt_2().px_3().py_1().rounded_md().bg(hex(Tokens::ACCENT)).text_color(hex(0xFFFFFF)).child("Sign"),
                            )),
                    ),
            )
            .child(div().h(px(24.)).px_3().border_t_1().border_color(hex(Tokens::LINE)).child("engine 0.0.0 · protocol 1.1.0 · signing local"))
    }
}

// ---- probe c: the canvas ----

struct CanvasProbe {
    meter: Meter,
}

impl Render for CanvasProbe {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.meter.frame() {
            self.meter.report();
            cx.quit();
        }
        let t = self.meter.elapsed();
        let (zoom, pan_x, pan_y) = if self.meter.auto { (0.6 + 0.4 * (t * 1.3).sin().abs(), 200.0 * (t * 0.7).sin(), 120.0 * (t * 0.9).cos()) } else { (1.0, 0.0, 0.0) };
        if self.meter.auto {
            window.request_animation_frame();
        }
        let _ = cx;
        div().size_full().bg(hex(Tokens::CANVAS)).overflow_hidden().relative().children((0..50).map(move |i| {
            let (col, row) = ((i % 10) as f32, (i / 10) as f32);
            let x = pan_x + (40.0 + col * 220.0) * zoom;
            let y = pan_y + (40.0 + row * 360.0) * zoom;
            div()
                .absolute()
                .left(px(x))
                .top(px(y))
                .w(px(180.0 * zoom))
                .h(px(320.0 * zoom))
                .rounded(px(12.0 * zoom))
                .border_1()
                .border_color(hex(0x737D77))
                .bg(hex(Tokens::ISLAND))
                .p(px(8.0 * zoom))
                .flex()
                .flex_col()
                .gap(px(6.0 * zoom))
                .text_size(px(11.0 * zoom))
                .text_color(hex(Tokens::INK2))
                .child(format!("Screen {i}"))
                .children((0..5).map(move |k| div().h(px(18.0 * zoom)).w(px((150.0 - 18.0 * k as f32) * zoom)).bg(hex(0xDFE5E1)).rounded_sm()))
        }))
    }
}

fn main() {
    let process_start = Instant::now();
    let args: Vec<String> = std::env::args().collect();
    let probe = args.get(1).cloned().unwrap_or_else(|| "editor".into());
    let auto = args.iter().any(|a| a == "--auto");
    let idle = args.iter().any(|a| a == "--idle");
    application().with_assets(assets::Assets).run(move |cx| {
        init(cx);
        let options = WindowOptions { window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1280.), px(800.)), cx))), ..Default::default() };
        match probe.as_str() {
            "shell" => open_window(options, cx, move |_, cx| {
                cx.new(|_| ShellProbe { meter: Meter::new("shell", auto, process_start), drawer_open: false, drawer_changed: Instant::now(), list: UniformListScrollHandle::new() })
            })
            .detach(),
            "canvas" => open_window(options, cx, move |_, cx| cx.new(|_| CanvasProbe { meter: Meter::new("canvas", auto, process_start) })).detach(),
            _ => open_window(options, cx, move |window, cx| {
                let text = swift_text();
                let state = cx.new(|cx| EditorState::new(window, cx).language("swift").default_value(text));
                cx.new(|_| EditorProbe { state, meter: Meter::new("editor", auto, process_start) })
            })
            .detach(),
        }
        cx.activate(true);
        if idle {
            // Idle: the window shown, nothing asked of it; CPU between the 2nd and the 7th second.
            cx.spawn(async move |cx| {
                cx.background_executor().timer(Duration::from_secs(2)).await;
                let c0 = cpu_seconds();
                cx.background_executor().timer(Duration::from_secs(5)).await;
                let c1 = cpu_seconds();
                println!("{{\"toolkit\":\"gpui\",\"probe\":\"{probe}\",\"idle_cpu_percent\":{:.2},\"idle_rss_mb\":{:.0}}}", (c1 - c0) * 20.0, rss_kb() as f64 / 1024.0);
                let _ = cx.update(|cx| cx.quit());
            })
            .detach();
        }
    });
}
