//! Spike S1, egui 0.38 (eframe, wgpu, AccessKit on by default). The same three probes as s1-gpui, with tree-sitter
//! highlighting computed once per text change. `--auto` drives the probe and prints one JSON line.

use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, FontId, Galley, Pos2, Rect, Stroke, TextFormat, Vec2, text::LayoutJob};
use tree_sitter_highlight::{HighlightConfiguration, HighlightEvent, Highlighter};

const AUTO_SECONDS: u64 = 5;

/// CPU seconds this process has used (user + system), from `ps`.
fn cpu_seconds() -> f64 {
    let out = std::process::Command::new("ps").args(["-o", "time=", "-p", &std::process::id().to_string()]).output();
    let text = out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    // [[hh:]mm:]ss.cc
    text.split(':').fold(0.0, |acc, part| acc * 60.0 + part.parse::<f64>().unwrap_or(0.0))
}


fn c(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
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

const NAMES: &[&str] = &["keyword", "string", "comment", "type", "function", "number", "property", "operator", "variable"];
const COLOURS: &[u32] = &[0x8B4C72, 0x176B3F, 0x5C6560, 0x0A6496, 0x94491A, 0x5944C6, 0x454E49, 0x1A1F1C, 0x1A1F1C];

/// Highlight spans `(start, end, colour index)` of a Swift text.
fn highlight(config: &HighlightConfiguration, text: &str) -> Vec<(usize, usize, usize)> {
    let mut highlighter = Highlighter::new();
    let mut spans = Vec::new();
    let mut stack: Vec<usize> = Vec::new();
    let Ok(events) = highlighter.highlight(config, text.as_bytes(), None, None, |_| None) else { return spans };
    for event in events.flatten() {
        match event {
            HighlightEvent::HighlightStart(h) => stack.push(h.0),
            HighlightEvent::HighlightEnd => {
                stack.pop();
            }
            HighlightEvent::Source { start, end } => spans.push((start, end, stack.last().copied().unwrap_or(8))),
        }
    }
    spans
}

struct Meter {
    process_start: Instant,
    started: Instant,
    first_frame: Option<Duration>,
    last: Option<Instant>,
    intervals: Vec<f64>,
    cpu_at_start: f64,
    auto: bool,
    probe: &'static str,
}

impl Meter {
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
        let rss = std::process::Command::new("ps")
            .args(["-o", "rss=", "-p", &std::process::id().to_string()])
            .output()
            .ok()
            .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<u64>().ok())
            .unwrap_or(0);
        println!(
            "{{\"toolkit\":\"egui\",\"probe\":\"{}\",\"first_frame_ms\":{:.0},\"frames\":{},\"fps\":{:.1},\"p50_ms\":{:.2},\"p95_ms\":{:.2},\"p99_ms\":{:.2},\"max_ms\":{:.2},\"over_16_7ms\":{},\"rss_mb\":{:.0},\"cpu_ms_per_frame\":{:.2},\"cpu_percent\":{:.1}}}",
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

struct Probe {
    meter: Meter,
    which: &'static str,
    text: String,
    config: HighlightConfiguration,
    cached: Option<(u64, Vec<(usize, usize, usize)>)>,
    drawer_open: bool,
    drawer_changed: Instant,
    idle: Option<(Instant, f64)>,
    idle_mode: bool,
}

fn hash(text: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}

impl Probe {
    fn editor(&mut self, root: &mut egui::Ui) {
        let auto = self.meter.auto;
        let y = (self.meter.elapsed() * 2400.0) % 60000.0;
        let config = &self.config;
        let cached = &mut self.cached;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(c(0xFFFFFF))).show(root, |ui| {
            let mut layouter = |ui: &egui::Ui, buffer: &dyn egui::TextBuffer, wrap: f32| -> Arc<Galley> {
                let text = buffer.as_str();
                let key = hash(text);
                if cached.as_ref().is_none_or(|(k, _)| *k != key) {
                    *cached = Some((key, highlight(config, text)));
                }
                let mut job = LayoutJob::default();
                job.wrap.max_width = wrap;
                for (start, end, colour) in &cached.as_ref().unwrap().1 {
                    job.append(&text[*start..*end], 0.0, TextFormat::simple(FontId::monospace(12.0), c(COLOURS[(*colour).min(8)])));
                }
                ui.fonts_mut(|f| f.layout_job(job))
            };
            let mut area = egui::ScrollArea::vertical().auto_shrink(false);
            if auto {
                area = area.vertical_scroll_offset(y);
            }
            area.show(ui, |ui| {
                ui.add(egui::TextEdit::multiline(&mut self.text).code_editor().desired_width(f32::INFINITY).layouter(&mut layouter));
            });
        });
    }

    fn shell(&mut self, root: &mut egui::Ui) {
        let t = (self.drawer_changed.elapsed().as_secs_f32() / 0.28).min(1.0);
        let eased = 1.0 - (1.0 - t).powi(3);
        let width = if self.drawer_open { 336.0 * eased } else { 336.0 * (1.0 - eased) };
        if self.meter.auto && self.drawer_changed.elapsed() > Duration::from_millis(600) {
            self.drawer_open = !self.drawer_open;
            self.drawer_changed = Instant::now();
        }
        if t < 1.0 {
            root.ctx().request_repaint();
        }
        let row = ((self.meter.elapsed() * 120.0) as usize) % 2000;
        let auto = self.meter.auto;
        egui::Panel::top("toolbar").exact_size(40.0).frame(egui::Frame::new().fill(c(0xE8EBE8)).inner_margin(8.0)).show(root, |ui| {
            ui.horizontal(|ui| {
                ui.label("notes");
                for i in 0..6 {
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(48.0, 6.0), egui::Sense::hover());
                    ui.painter().rect_filled(rect, 2.0, c(if i < 3 { 0x176B3F } else if i == 3 { 0x805800 } else { 0x727C76 }));
                }
                if ui.button("needs you · 2").clicked() {
                    self.drawer_open = !self.drawer_open;
                    self.drawer_changed = Instant::now();
                }
            });
        });
        egui::Panel::bottom("status").exact_size(24.0).show(root, |ui| ui.label("engine 0.0.0 · protocol 1.1.0 · signing local"));
        egui::Panel::left("tree").exact_size(260.0).frame(egui::Frame::new().fill(c(0xF6F7F5))).show(root, |ui| {
            let mut area = egui::ScrollArea::vertical().auto_shrink(false);
            if auto {
                area = area.vertical_scroll_offset(row as f32 * 28.0);
            }
            area.show_rows(ui, 28.0, 2000, |ui, range| {
                for i in range {
                    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.0), egui::Sense::click());
                    if response.hovered() {
                        ui.painter().rect_filled(rect, 0.0, c(0xEDF0ED));
                    }
                    ui.painter().text(rect.left_center() + Vec2::new(12.0 + 12.0 * (i % 4) as f32, 0.0), egui::Align2::LEFT_CENTER, format!("notes.feature · element {i}"), FontId::proportional(13.0), c(0x454E49));
                }
            });
        });
        if width > 0.5 {
            egui::Panel::right("drawer").exact_size(width).resizable(false).frame(egui::Frame::new().fill(c(0xFFFFFF)).inner_margin(12.0)).show(root, |ui| {
                ui.label("Sign the Result packet");
                let _ = ui.add(egui::Button::new(egui::RichText::new("Sign").color(Color32::WHITE)).fill(c(0x0A6496)));
            });
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(c(0xFFFFFF)).inner_margin(12.0)).show(root, |ui| ui.label("Editor area"));
    }

    fn canvas(&mut self, root: &mut egui::Ui) {
        let t = self.meter.elapsed();
        let (zoom, pan_x, pan_y) = if self.meter.auto { (0.6 + 0.4 * (t * 1.3).sin().abs(), 200.0 * (t * 0.7).sin(), 120.0 * (t * 0.9).cos()) } else { (1.0, 0.0, 0.0) };
        egui::CentralPanel::default().frame(egui::Frame::new().fill(c(0xFFFFFF))).show(root, |ui| {
            let painter = ui.painter();
            let origin = ui.max_rect().min;
            for i in 0..50 {
                let (col, row) = ((i % 10) as f32, (i / 10) as f32);
                let min = origin + Vec2::new(pan_x + (40.0 + col * 220.0) * zoom, pan_y + (40.0 + row * 360.0) * zoom);
                let rect = Rect::from_min_size(min, Vec2::new(180.0 * zoom, 320.0 * zoom));
                painter.rect(rect, 12.0 * zoom, c(0xF6F7F5), Stroke::new(1.0, c(0x737D77)), egui::StrokeKind::Inside);
                painter.text(min + Vec2::splat(8.0 * zoom), egui::Align2::LEFT_TOP, format!("Screen {i}"), FontId::proportional(11.0 * zoom), c(0x454E49));
                for k in 0..5 {
                    let top = min + Vec2::new(8.0 * zoom, (30.0 + 24.0 * k as f32) * zoom);
                    painter.rect_filled(Rect::from_min_size(Pos2::new(top.x, top.y), Vec2::new((150.0 - 18.0 * k as f32) * zoom, 18.0 * zoom)), 2.0, c(0xDFE5E1));
                }
            }
        });
    }
}

impl eframe::App for Probe {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.meter.frame() {
            self.meter.report();
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        match self.which {
            "shell" => self.shell(ui),
            "canvas" => self.canvas(ui),
            _ => self.editor(ui),
        }
        if self.meter.auto {
            ctx.request_repaint();
        }
        if self.idle_mode {
            // Idle: CPU over five seconds from two seconds after the first frame, with no repaint asked in between.
            match self.idle {
                None if self.meter.started.elapsed() >= Duration::from_secs(2) => {
                    self.idle = Some((Instant::now(), cpu_seconds()));
                    ctx.request_repaint_after(Duration::from_secs(5));
                }
                None => ctx.request_repaint_after(Duration::from_secs(2)),
                Some((at, c0)) if at.elapsed() >= Duration::from_secs(5) => {
                    let rss = std::process::Command::new("ps").args(["-o", "rss=", "-p", &std::process::id().to_string()]).output().ok().and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<u64>().ok()).unwrap_or(0);
                    println!("{{\"toolkit\":\"egui\",\"probe\":\"{}\",\"idle_cpu_percent\":{:.2},\"idle_rss_mb\":{:.0}}}", self.which, (cpu_seconds() - c0) * 100.0 / at.elapsed().as_secs_f64(), rss as f64 / 1024.0);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                Some(_) => {}
            }
        }
    }
}

fn main() -> eframe::Result {
    let process_start = Instant::now();
    let args: Vec<String> = std::env::args().collect();
    let which: &'static str = match args.get(1).map(String::as_str) {
        Some("shell") => "shell",
        Some("canvas") => "canvas",
        _ => "editor",
    };
    let auto = args.iter().any(|a| a == "--auto");
    let args_idle = args.iter().any(|a| a == "--idle");
    let options = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([1280.0, 800.0]).with_title(format!("s1-egui {which}")), ..Default::default() };
    eframe::run_native(
        "s1-egui",
        options,
        Box::new(move |cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::light());
            let mut config = HighlightConfiguration::new(tree_sitter_swift::LANGUAGE.into(), "swift", tree_sitter_swift::HIGHLIGHTS_QUERY, "", tree_sitter_swift::LOCALS_QUERY).expect("swift highlights");
            config.configure(NAMES);
            Ok(Box::new(Probe {
                meter: Meter { process_start, started: Instant::now(), first_frame: None, last: None, intervals: Vec::new(), cpu_at_start: 0.0, auto, probe: which },
                which,
                text: if which == "editor" { swift_text() } else { String::new() },
                config,
                cached: None,
                drawer_open: false,
                drawer_changed: Instant::now(),
                idle: None,
                idle_mode: args_idle,
            }))
        }),
    )
}
