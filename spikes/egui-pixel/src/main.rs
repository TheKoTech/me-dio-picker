//! Throwaway spike (feat-003): can egui draw the pixel UI from bleps-design-lab and keep an
//! animated masonry grid smooth? Not app code; see docs/DECISIONS.md for the outcome.
//!
//! Units: the app is zoomed 2x, so 1 egui point = 1 font-pixel ("L") = 2x2 screen pixels.
//! Every position and size below is a whole number of points, which keeps all drawing on the pixel grid.
//!
//! Usage: egui-pixel-spike --dir PATH [--dir PATH]... [--tiles N] [--col POINTS] [--bench SECS]

use eframe::egui::{
    self, Align2, Color32, ColorImage, FontData, FontDefinitions, FontFamily, FontId, Key, Painter,
    Pos2, Rect, Sense, TextureHandle, TextureOptions, pos2, vec2,
};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

const BG: Color32 = Color32::from_rgb(0x03, 0x03, 0x05);
const C: Color32 = Color32::from_rgb(0x8c, 0x66, 0xff);
const DIM: Color32 = Color32::from_rgb(59, 37, 126); // hsl(255 55% 32%)
const ZOOM: f32 = 2.0;
const FONT: f32 = 11.0; // Departure Mono's native size: 1 glyph pixel = 1 point
const GAP: f32 = 6.0;
const STILL: f32 = 8.0; // bench: seconds without scrolling before the scroll phase

// ── Pixel primitives (all in points = font-pixels) ──────────────────────────

fn px(p: &Painter, x: f32, y: f32, w: f32, h: f32, c: Color32) {
    p.rect_filled(Rect::from_min_size(pos2(x, y), vec2(w, h)), 0.0, c);
}

/// 1-px outline with stair-stepped corners of `n` steps (CSS stepClip(n) outline).
fn stepped_frame(p: &Painter, r: Rect, n: f32, c: Color32) {
    let (x0, y0, x1, y1) = (r.min.x, r.min.y, r.max.x, r.max.y);
    px(p, x0 + n, y0, x1 - x0 - 2.0 * n, 1.0, c);
    px(p, x0 + n, y1 - 1.0, x1 - x0 - 2.0 * n, 1.0, c);
    px(p, x0, y0 + n, 1.0, y1 - y0 - 2.0 * n, c);
    px(p, x1 - 1.0, y0 + n, 1.0, y1 - y0 - 2.0 * n, c);
    for k in 1..n as i32 {
        let k = k as f32;
        for (x, y) in [
            (x0 + k, y0 + n - k),
            (x1 - 1.0 - k, y0 + n - k),
            (x0 + k, y1 - 1.0 - (n - k)),
            (x1 - 1.0 - k, y1 - 1.0 - (n - k)),
        ] {
            px(p, x, y, 1.0, 1.0, c);
        }
    }
}

/// Solid fill matching `stepped_frame` (used for inversion).
fn stepped_fill(p: &Painter, r: Rect, n: f32, c: Color32) {
    let (x0, y0, x1, y1) = (r.min.x, r.min.y, r.max.x, r.max.y);
    for row in 0..n as i32 {
        let inset = n - row as f32;
        px(p, x0 + inset, y0 + row as f32, x1 - x0 - 2.0 * inset, 1.0, c);
        px(p, x0 + inset, y1 - 1.0 - row as f32, x1 - x0 - 2.0 * inset, 1.0, c);
    }
    px(p, x0, y0 + n, x1 - x0, y1 - y0 - 2.0 * n, c);
}

/// Corner brackets just outside `r` (focus indicator).
fn brackets(p: &Painter, r: Rect, arm: f32, c: Color32) {
    let r = r.expand(2.0);
    let (x0, y0, x1, y1) = (r.min.x, r.min.y, r.max.x, r.max.y);
    px(p, x0, y0, arm, 1.0, c);
    px(p, x0, y0, 1.0, arm, c);
    px(p, x1 - arm, y0, arm, 1.0, c);
    px(p, x1 - 1.0, y0, 1.0, arm, c);
    px(p, x0, y1 - 1.0, arm, 1.0, c);
    px(p, x0, y1 - arm, 1.0, arm, c);
    px(p, x1 - arm, y1 - 1.0, arm, 1.0, c);
    px(p, x1 - 1.0, y1 - arm, 1.0, arm, c);
}

/// Big-pixel dotted horizontal rule: 1 on, 1 off.
fn dotted_rule(p: &Painter, x0: f32, x1: f32, y: f32, c: Color32) {
    let mut x = x0;
    while x < x1 {
        px(p, x, y, 1.0, 1.0, c);
        x += 2.0;
    }
}

fn font() -> FontId {
    FontId::new(FONT, FontFamily::Monospace)
}

fn text_width(p: &Painter, s: &str) -> f32 {
    p.layout_no_wrap(s.to_owned(), font(), C).size().x.round()
}

/// Text with a hard 1-font-pixel halo on all four sides.
fn halo_text(p: &Painter, pos: Pos2, s: &str, c: Color32, halo: Color32) {
    for d in [vec2(1.0, 0.0), vec2(-1.0, 0.0), vec2(0.0, 1.0), vec2(0.0, -1.0)] {
        p.text(pos + d, Align2::LEFT_TOP, s, font(), halo);
    }
    p.text(pos, Align2::LEFT_TOP, s, font(), c);
}

/// `<kbd>`-like key: frame with a solid down-right offset frame behind it. Returns its width.
fn kbd(p: &Painter, pos: Pos2, s: &str) -> f32 {
    let size = p.layout_no_wrap(s.to_owned(), font(), C).size();
    let w = size.x.round() + 8.0;
    let r = Rect::from_min_size(pos, vec2(w, size.y.round() + 4.0));
    stepped_frame(p, r.translate(vec2(1.0, 1.0)), 2.0, C);
    stepped_fill(p, r, 2.0, BG);
    stepped_frame(p, r, 2.0, C);
    p.text(pos + vec2(4.0, 2.0), Align2::LEFT_TOP, s, font(), C);
    w + 1.0
}

// ── Media loading ───────────────────────────────────────────────────────────

struct Item {
    path: PathBuf,
    name: String,
    size: [u32; 2],
}

struct Decoded {
    tile: usize,
    frames: Vec<(ColorImage, Duration)>,
}

struct Anim {
    frames: Vec<(TextureHandle, Duration)>,
    total: Duration,
    bytes: usize,
}

enum Slot {
    Pending,
    Ready(Anim),
}

fn gif_size(path: &Path) -> Option<[u32; 2]> {
    use image::ImageDecoder;
    let f = std::io::BufReader::new(std::fs::File::open(path).ok()?);
    let (w, h) = image::codecs::gif::GifDecoder::new(f).ok()?.dimensions();
    Some([w, h])
}

/// Decode every frame, downscaled to the tile's on-screen pixel size.
fn decode_gif(path: &Path, w: u32, h: u32) -> Option<Vec<(ColorImage, Duration)>> {
    use image::AnimationDecoder;
    let f = std::io::BufReader::new(std::fs::File::open(path).ok()?);
    let frames = image::codecs::gif::GifDecoder::new(f).ok()?.into_frames();
    let mut out = Vec::new();
    for frame in frames {
        let frame = frame.ok()?;
        let (num, den) = frame.delay().numer_denom_ms();
        let mut ms = num / den.max(1);
        if ms <= 10 {
            ms = 100; // browsers treat 0-10 ms delays as 100 ms
        }
        let small = image::imageops::resize(frame.buffer(), w, h, image::imageops::FilterType::Triangle);
        let img = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], small.as_raw());
        out.push((img, Duration::from_millis(ms as u64)));
    }
    Some(out)
}

/// Disk cache of downscaled preview frames (QOI per frame), keyed by path, mtime and pixel size.
/// File: u32 frame count, then per frame u32 delay ms, u32 byte length, QOI bytes.
fn cache_path(path: &Path, w: u32, h: u32) -> Option<PathBuf> {
    use std::hash::{Hash, Hasher};
    let mtime = std::fs::metadata(path).ok()?.modified().ok()?;
    let mut hs = std::collections::hash_map::DefaultHasher::new();
    (path, mtime, w, h).hash(&mut hs);
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap()).join(".cache"));
    Some(base.join("mdp-spike").join(format!("{:016x}.bin", hs.finish())))
}

fn read_cache(file: &Path) -> Option<Vec<(ColorImage, Duration)>> {
    let b = std::fs::read(file).ok()?;
    let u32_at = |i: usize| -> Option<u32> { Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?)) };
    let (mut i, n) = (4, u32_at(0)?);
    let mut out = Vec::with_capacity(n as usize);
    for _ in 0..n {
        let (ms, len) = (u32_at(i)?, u32_at(i + 4)? as usize);
        let (hdr, px) = qoi::decode_to_vec(b.get(i + 8..i + 8 + len)?).ok()?;
        out.push((ColorImage::from_rgba_unmultiplied([hdr.width as usize, hdr.height as usize], &px), Duration::from_millis(ms as u64)));
        i += 8 + len;
    }
    Some(out)
}

fn write_cache(file: &Path, frames: &[(ColorImage, Duration)]) {
    let mut b = (frames.len() as u32).to_le_bytes().to_vec();
    for (img, d) in frames {
        let raw: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
        let Ok(q) = qoi::encode_to_vec(&raw, img.size[0] as u32, img.size[1] as u32) else { return };
        b.extend((d.as_millis() as u32).to_le_bytes());
        b.extend((q.len() as u32).to_le_bytes());
        b.extend(q);
    }
    let _ = std::fs::create_dir_all(file.parent().unwrap());
    let tmp = file.with_extension("tmp");
    if std::fs::write(&tmp, b).is_ok() {
        let _ = std::fs::rename(tmp, file);
    }
}

fn load_preview(path: &Path, w: u32, h: u32) -> Option<Vec<(ColorImage, Duration)>> {
    let cache = cache_path(path, w, h);
    if let Some(frames) = cache.as_deref().and_then(read_cache) {
        return Some(frames);
    }
    let frames = decode_gif(path, w, h)?;
    if let Some(c) = cache {
        write_cache(&c, &frames);
    }
    Some(frames)
}

struct Loader {
    tx: mpsc::Sender<(usize, PathBuf, u32, u32)>,
    rx: mpsc::Receiver<Decoded>,
    wanted: Arc<Mutex<HashSet<usize>>>,
}

impl Loader {
    fn new(ctx: egui::Context) -> Self {
        let (tx, job_rx) = mpsc::channel::<(usize, PathBuf, u32, u32)>();
        let (done_tx, rx) = mpsc::channel();
        let job_rx = Arc::new(Mutex::new(job_rx));
        let wanted = Arc::new(Mutex::new(HashSet::new()));
        for _ in 0..2 {
            let (job_rx, done_tx, wanted, ctx) = (job_rx.clone(), done_tx.clone(), wanted.clone(), ctx.clone());
            std::thread::spawn(move || {
                // Lowest priority: decoding must never compete with the UI or other apps.
                unsafe { libc::setpriority(libc::PRIO_PROCESS, libc::gettid() as u32, 19) };
                loop {
                    let Ok((tile, path, w, h)) = job_rx.lock().unwrap().recv() else { return };
                    if !wanted.lock().unwrap().contains(&tile) {
                        continue; // scrolled away before we got to it
                    }
                    let t0 = Instant::now();
                    let frames = load_preview(&path, w, h).unwrap_or_default();
                    if std::env::var_os("SPIKE_DEBUG").is_some() {
                        eprintln!("job tile {tile} {} frames {:?} {}", frames.len(), t0.elapsed(), path.file_name().unwrap().to_string_lossy().len());
                    }
                    if done_tx.send(Decoded { tile, frames }).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            });
        }
        Self { tx, rx, wanted }
    }
}

// ── Stats ───────────────────────────────────────────────────────────────────

fn rss_mb() -> f64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    s.lines()
        .find(|l| l.starts_with("VmRSS:"))
        .and_then(|l| l.split_whitespace().nth(1)?.parse::<f64>().ok())
        .map_or(0.0, |kb| kb / 1024.0)
}

fn cpu_secs() -> f64 {
    // utime + stime from /proc/self/stat, in clock ticks (100 Hz on Linux)
    let s = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let after = s.rsplit(')').next().unwrap_or("");
    let f: Vec<&str> = after.split_whitespace().collect();
    let t = |i: usize| f.get(i).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
    (t(11) + t(12)) / 100.0
}

#[derive(Default)]
struct Window {
    frames: Vec<f64>, // ms spent building each frame
    gaps: Vec<f64>,   // ms between frames
}

struct Stats {
    started: Instant,
    window_start: Instant,
    cpu_start: f64,
    last_frame: Option<Instant>,
    w: Window,
}

impl Stats {
    fn report(&mut self, label: &str, ready: usize, tex_mb: f64) {
        let wall = self.window_start.elapsed().as_secs_f64();
        let cpu = cpu_secs();
        let mut f = std::mem::take(&mut self.w.frames);
        let g = std::mem::take(&mut self.w.gaps);
        f.sort_by(f64::total_cmp);
        let pct = |v: &[f64], q: f64| v.get(((v.len() as f64 - 1.0) * q) as usize).copied().unwrap_or(0.0);
        println!(
            "[{label:>6} t={:5.1}s] fps {:5.1} | build ms avg {:.2} p99 {:.2} max {:.2} | worst gap {:.0} ms | cpu {:4.0}% | rss {:6.1} MB | anims {ready:3} ({tex_mb:.0} MB pixels)",
            self.started.elapsed().as_secs_f64(),
            f.len() as f64 / wall,
            f.iter().sum::<f64>() / f.len().max(1) as f64,
            pct(&f, 0.99),
            f.last().copied().unwrap_or(0.0),
            g.iter().copied().fold(0.0, f64::max),
            (cpu - self.cpu_start) / wall * 100.0,
            rss_mb(),
        );
        self.window_start = Instant::now();
        self.cpu_start = cpu;
    }
}

// ── App ─────────────────────────────────────────────────────────────────────

struct App {
    items: Vec<Item>,
    tiles: usize,
    col: f32,
    query: String,
    layout: Vec<(usize, Rect)>, // (tile index, rect in content coords); item = tile % items.len()
    layout_key: (f32, String),
    content_h: f32,
    slots: HashMap<usize, Slot>,
    loader: Loader,
    clock: Instant,
    focus: Option<usize>,
    copied: Option<(usize, Instant)>,
    first_frame: bool,
    bench: Option<f32>,
    stats: Stats,
}

impl App {
    fn new(cc: &eframe::CreationContext, items: Vec<Item>, tiles: usize, col: f32, bench: Option<f32>) -> Self {
        let ctx = &cc.egui_ctx;
        let mut fonts = FontDefinitions::default();
        fonts.font_data.insert(
            "departure".into(),
            Arc::new(FontData::from_static(include_bytes!("../assets/DepartureMono-Regular.otf"))),
        );
        for fam in [FontFamily::Monospace, FontFamily::Proportional] {
            fonts.families.get_mut(&fam).unwrap().insert(0, "departure".into());
        }
        ctx.set_fonts(fonts);
        ctx.set_zoom_factor(ZOOM);
        ctx.all_styles_mut(|s| {
            s.visuals = egui::Visuals::dark();
            s.visuals.panel_fill = BG;
            s.visuals.extreme_bg_color = BG;
            s.visuals.override_text_color = Some(C);
            s.visuals.selection.bg_fill = DIM;
            s.visuals.text_cursor.stroke = egui::Stroke::new(1.0, C);
            s.visuals.text_cursor.blink = false;
            s.text_styles.iter_mut().for_each(|(_, f)| *f = font());
        });
        let now = Instant::now();
        Self {
            items,
            tiles,
            col,
            query: String::new(),
            layout: vec![],
            layout_key: (0.0, "\0".into()),
            content_h: 0.0,
            slots: HashMap::new(),
            loader: Loader::new(ctx.clone()),
            clock: now,
            focus: None,
            copied: None,
            first_frame: true,
            bench,
            stats: Stats { started: now, window_start: now, cpu_start: cpu_secs(), last_frame: None, w: Window::default() },
        }
    }

    /// Masonry: each tile goes into the currently shortest column. Widths are whole points.
    fn relayout(&mut self, width: f32) {
        let key = (width, self.query.to_lowercase());
        if key == self.layout_key {
            return;
        }
        let cols = ((width + GAP) / (self.col + GAP)).floor().max(1.0) as usize;
        let mut heights = vec![0.0f32; cols];
        self.layout.clear();
        for t in 0..self.tiles {
            let item = &self.items[t % self.items.len()];
            if !key.1.is_empty() && !item.name.to_lowercase().contains(&key.1) {
                continue;
            }
            let h = (self.col * item.size[1] as f32 / item.size[0] as f32).round().max(8.0);
            let c = (0..cols).min_by(|a, b| heights[*a].total_cmp(&heights[*b])).unwrap();
            let r = Rect::from_min_size(pos2(c as f32 * (self.col + GAP), heights[c]), vec2(self.col, h));
            heights[c] += h + GAP;
            self.layout.push((t, r));
        }
        self.content_h = heights.iter().copied().fold(0.0, f32::max);
        self.layout_key = key;
    }

    fn receive(&mut self, ctx: &egui::Context) {
        // Upload a bounded number of decoded anims per frame so a burst can't stall a frame.
        for _ in 0..6 {
            let Ok(d) = self.loader.rx.try_recv() else { break };
            if std::env::var_os("SPIKE_DEBUG").is_some() {
                let st = match self.slots.get(&d.tile) { None => "none", Some(Slot::Pending) => "pending", Some(Slot::Ready(_)) => "ready" };
                eprintln!("recv tile {} frames {} slot {st}", d.tile, d.frames.len());
            }
            if !matches!(self.slots.get(&d.tile), Some(Slot::Pending)) || d.frames.is_empty() {
                continue;
            }
            let bytes = d.frames.iter().map(|(i, _)| i.pixels.len() * 4).sum();
            let frames: Vec<_> = d
                .frames
                .into_iter()
                .enumerate()
                .map(|(n, (img, delay))| (ctx.load_texture(format!("t{}-{n}", d.tile), img, TextureOptions::NEAREST), delay))
                .collect();
            let total = frames.iter().map(|f| f.1).sum();
            self.slots.insert(d.tile, Slot::Ready(Anim { frames, total, bytes }));
        }
    }

    fn sync_wanted(&mut self, visible: &[(usize, Rect)]) {
        let keep: HashSet<usize> = visible.iter().map(|v| v.0).collect();
        self.slots.retain(|t, _| keep.contains(t)); // dropping TextureHandles frees GPU memory
        *self.loader.wanted.lock().unwrap() = keep; // before sending, or workers skip new jobs
        for (t, r) in visible {
            if !self.slots.contains_key(t) {
                let item = &self.items[t % self.items.len()];
                let (w, h) = ((r.width() * ZOOM) as u32, (r.height() * ZOOM) as u32);
                self.slots.insert(*t, Slot::Pending);
                let _ = self.loader.tx.send((*t, item.path.clone(), w, h));
            }
        }
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        let x0 = ui.min_rect().left().round();
        let y0 = ui.min_rect().top().round();
        let p = ui.painter().clone();
        halo_text(&p, pos2(x0 + 1.0, y0 + 1.0), "me·dio picker", C, DIM);

        // Inverted chip: reverse video, stair-stepped corners.
        let chip = "spike";
        let cx = x0 + text_width(&p, "me·dio picker") + 8.0;
        let cr = Rect::from_min_size(pos2(cx, y0), vec2(text_width(&p, chip) + 8.0, 13.0));
        stepped_fill(&p, cr, 2.0, C);
        p.text(cr.min + vec2(4.0, 1.0), Align2::LEFT_TOP, chip, font(), BG);

        // Search box: stepped frame around a frameless TextEdit.
        let sr = Rect::from_min_size(pos2(x0, y0 + 20.0), vec2((ui.available_width() - 2.0).round(), 19.0));
        stepped_frame(&p, sr, 3.0, C);
        let edit = egui::TextEdit::singleline(&mut self.query)
            .frame(egui::Frame::NONE)
            .hint_text(egui::RichText::new("Query").color(DIM))
            .font(font())
            .desired_width(sr.width() - 16.0);
        let resp = ui.put(Rect::from_min_size(sr.min + vec2(6.0, 4.0), vec2(sr.width() - 12.0, 11.0)), edit);
        if self.first_frame {
            resp.request_focus();
        }

        // Keyboard legend.
        let mut x = x0;
        let ky = sr.max.y + 6.0;
        for (k, label) in [("Enter", "copy"), ("Shift+Enter", "url"), ("E", "edit"), ("Tab", "focus")] {
            x += kbd(&p, pos2(x, ky), k) + 3.0;
            p.text(pos2(x, ky + 2.0), Align2::LEFT_TOP, label, font(), DIM);
            x += text_width(&p, label) + 10.0;
        }
        let rule_y = ky + 24.0;
        p.text(pos2(x0, rule_y - 5.0), Align2::LEFT_TOP, "gallery", font(), C);
        dotted_rule(&p, x0 + text_width(&p, "gallery") + 4.0, sr.max.x, rule_y, DIM);
        ui.allocate_rect(Rect::from_min_max(pos2(x0, y0), pos2(sr.max.x, rule_y + 6.0)), Sense::hover());
    }

    fn grid(&mut self, ui: &mut egui::Ui) {
        let width = (ui.available_width() - 4.0).floor();
        self.relayout(width);

        // Arrow keys move the focus brackets through the layout order.
        let (right, left, enter) = ui.input(|i| (i.key_pressed(Key::ArrowRight), i.key_pressed(Key::ArrowLeft), i.key_pressed(Key::Enter)));
        if !self.layout.is_empty() {
            let max = self.layout.len() - 1;
            if right {
                self.focus = Some(self.focus.map_or(0, |f| (f + 1).min(max)));
            }
            if left {
                self.focus = Some(self.focus.map_or(0, |f| f.saturating_sub(1)));
            }
            if enter {
                if let Some(f) = self.focus {
                    self.copied = Some((self.layout[f].0, Instant::now()));
                }
            }
        }

        let mut area = egui::ScrollArea::vertical().auto_shrink(false);
        if let Some(secs) = self.bench {
            // Bench: STILL seconds without input (repaints only on GIF frame changes), then scroll at constant speed.
            let t = (self.stats.started.elapsed().as_secs_f32() - STILL).max(0.0);
            let off = (self.content_h - ui.available_height()).max(0.0) * (t / (secs - STILL)).min(1.0);
            area = area.vertical_scroll_offset(off.round());
        }
        area.show_viewport(ui, |ui, viewport| {
            let origin = ui.min_rect().min.round() + vec2(2.0, 2.0);
            ui.set_height(self.content_h + 4.0);
            let margin = viewport.height() * 0.5; // preload half a screen above and below
            let visible: Vec<(usize, Rect)> = self
                .layout
                .iter()
                .copied()
                .filter(|(_, r)| r.max.y >= viewport.min.y - margin && r.min.y <= viewport.max.y + margin)
                .collect();
            self.sync_wanted(&visible);

            let now = self.clock.elapsed();
            let mut next_change = Duration::from_secs(1);
            let p = ui.painter().clone();
            for (t, r) in &visible {
                let r = r.translate(origin.to_vec2());
                let resp = ui.interact(r, ui.scope_id().with(t), Sense::click());
                if resp.clicked() {
                    self.copied = Some((*t, Instant::now()));
                }
                let focused = self.focus.is_some_and(|f| self.layout.get(f).is_some_and(|l| l.0 == *t));
                if resp.hovered() {
                    stepped_frame(&p, r.expand(4.0), 3.0, DIM); // pixel halo
                    stepped_fill(&p, r.expand(3.0), 3.0, C); // inversion
                }
                match self.slots.get(t) {
                    Some(Slot::Ready(a)) => {
                        let mut at = Duration::from_nanos((now.as_nanos() % a.total.as_nanos().max(1)) as u64);
                        let mut frame = &a.frames[0];
                        for f in &a.frames {
                            frame = f;
                            if at < f.1 {
                                break;
                            }
                            at -= f.1;
                        }
                        if a.frames.len() > 1 {
                            next_change = next_change.min(frame.1.saturating_sub(at));
                        }
                        p.image(frame.0.id(), r, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
                    }
                    _ => stepped_frame(&p, r, 2.0, DIM),
                }
                if focused {
                    brackets(&p, r, 4.0, C);
                }
                if let Some((ct, at)) = self.copied {
                    if ct == *t && at.elapsed() < Duration::from_secs(1) {
                        let w = text_width(&p, "Copied") + 8.0;
                        let lr = Rect::from_min_size(pos2((r.center().x - w / 2.0).round(), (r.center().y - 7.0).round()), vec2(w, 13.0));
                        stepped_fill(&p, lr, 2.0, C);
                        p.text(lr.min + vec2(4.0, 1.0), Align2::LEFT_TOP, "Copied", font(), BG);
                        next_change = next_change.min(Duration::from_millis(50));
                    }
                }
            }
            ui.ctx().request_repaint_after(next_change);
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = &root.ctx().clone();
        let t0 = Instant::now();
        if let Some(last) = self.stats.last_frame.replace(t0) {
            self.stats.w.gaps.push((t0 - last).as_secs_f64() * 1000.0);
        }
        self.receive(ctx);
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(BG).inner_margin(8)).show(root, |ui| {
            self.header(ui);
            self.grid(ui);
        });
        self.first_frame = false;
        self.stats.w.frames.push(t0.elapsed().as_secs_f64() * 1000.0);

        let ready: Vec<&Anim> = self.slots.values().filter_map(|s| if let Slot::Ready(a) = s { Some(a) } else { None }).collect();
        let tex_mb = ready.iter().map(|a| a.bytes).sum::<usize>() as f64 / 1_048_576.0;
        let n = ready.len();
        if let Some(secs) = self.bench {
            let el = self.stats.started.elapsed().as_secs_f32();
            let phase = if el < STILL { "still" } else { "scroll" };
            if self.stats.window_start.elapsed() >= Duration::from_secs(1) {
                self.stats.report(phase, n, tex_mb);
            }
            if el >= secs {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            if el >= STILL {
                ctx.request_repaint(); // scrolling repaints every frame, as real scrolling does
            }
        } else if self.stats.window_start.elapsed() >= Duration::from_secs(2) {
            self.stats.report("live", n, tex_mb);
        }
    }
}

fn main() -> eframe::Result {
    let mut dirs: Vec<PathBuf> = vec![];
    let (mut tiles, mut col, mut bench) = (200usize, 64.0f32, None);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut v = || args.next().expect("missing value");
        match a.as_str() {
            "--dir" => dirs.push(PathBuf::from(v())),
            "--tiles" => tiles = v().parse().unwrap(),
            "--col" => col = v().parse::<f32>().unwrap().round(),
            "--bench" => bench = Some(v().parse::<f32>().unwrap().max(STILL + 1.0)),
            _ => panic!("unknown arg {a}"),
        }
    }
    assert!(!dirs.is_empty(), "pass at least one --dir with GIFs");
    let mut items = vec![];
    for d in &dirs {
        let mut stack = vec![d.clone()];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("gif")) {
                    if let Some(size) = gif_size(&p) {
                        let name = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                        items.push(Item { path: p, name, size });
                    }
                }
            }
        }
    }
    items.sort_by(|a, b| a.path.cmp(&b.path));
    assert!(!items.is_empty(), "no GIFs found in {dirs:?}");
    println!("{} GIFs, {} tiles, column {} pt", items.len(), tiles, col);

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_app_id("mdp-spike")
            .with_title("me-dio-picker spike"),
        ..Default::default()
    };
    eframe::run_native("mdp-spike", options, Box::new(move |cc| Ok(Box::new(App::new(cc, items, tiles, col, bench)))))
}
