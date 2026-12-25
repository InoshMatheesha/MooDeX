// gfx.rs - Drawing toolkit: fonts, text, icons, gradients, soft shadows, motion and real 3D card faces.

use crate::icons;
use crate::theme::{mix, white};
use egui::epaint::{Mesh, RectShape, Vertex};
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{
    pos2, vec2, Align, Align2, Color32, ColorImage, Context, CornerRadius, FontData, FontDefinitions, FontFamily,
    FontId, Galley, Id, Painter, Pos2, Rect, Stroke, StrokeKind, TextureHandle, TextureId, TextureOptions, Vec2,
};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Arc;

pub const UV: Rect = Rect { min: Pos2::ZERO, max: Pos2 { x: 1.0, y: 1.0 } };

pub fn rr(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}

thread_local! {
    static ICONS: RefCell<HashMap<(String, u32), TextureHandle>> = RefCell::new(HashMap::new());
    static GRADS: RefCell<HashMap<String, TextureHandle>> = RefCell::new(HashMap::new());
    static MARQUEE: Cell<bool> = const { Cell::new(true) };
    static CALM: Cell<bool> = const { Cell::new(false) };
}

// Which look is drawn (it picks the typeface) and whether motion is switched off.
pub fn set_mode(marquee: bool, calm: bool) {
    MARQUEE.with(|c| c.set(marquee));
    CALM.with(|c| c.set(calm));
}

pub fn calm() -> bool {
    CALM.with(Cell::get)
}

// ---------- fonts ----------

macro_rules! face {
    ($n:literal) => {
        (
            $n,
            include_bytes!(concat!("../assets/fonts/", $n, ".ttf")).as_slice(),
            include_bytes!(concat!("../assets/fonts/", $n, "-ext.ttf")).as_slice(),
        )
    };
}

// Archivo for Marquee, Segoe UI for the original look. Other scripts come from Windows on demand.
pub fn install_fonts(ctx: &Context) {
    let mut f = FontDefinitions::empty();
    let windows = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    for (name, file) in
        [("s400", "segoeui.ttf"), ("s600", "seguisb.ttf"), ("s700", "segoeuib.ttf"), ("sym", "seguisym.ttf")]
    {
        if let Ok(b) = std::fs::read(format!("{windows}\\Fonts\\{file}")) {
            f.font_data.insert(name.into(), Arc::new(FontData::from_owned(b)));
        }
    }
    let have = |f: &FontDefinitions, n: &str| f.font_data.contains_key(n);
    for (name, latin, ext) in [
        face!("Archivo-400"),
        face!("Archivo-500"),
        face!("Archivo-600"),
        face!("Archivo-700"),
        face!("ArchivoWide-600"),
        face!("ArchivoWide-800"),
    ] {
        let more = format!("{name}-ext");
        f.font_data.insert(name.into(), Arc::new(FontData::from_static(latin)));
        f.font_data.insert(more.clone(), Arc::new(FontData::from_static(ext)));
        let mut fam = vec![name.to_string(), more];
        let back = if name.ends_with("400") || name.ends_with("500") { "s400" } else { "s700" };
        fam.extend([back, "sym"].into_iter().filter(|n| have(&f, n)).map(String::from));
        f.families.insert(FontFamily::Name(name.into()), fam);
    }
    for name in ["s400", "s600", "s700"] {
        let mut fam: Vec<String> =
            [name, "s400", "sym"].into_iter().filter(|n| have(&f, n)).map(String::from).collect();
        fam.push("Archivo-400".into());
        fam.push("Archivo-400-ext".into());
        f.families.insert(FontFamily::Name(name.into()), fam);
    }
    let base = f.families.get(&FontFamily::Name("Archivo-400".into())).cloned().unwrap_or_default();
    f.families.insert(FontFamily::Proportional, base.clone());
    f.families.insert(FontFamily::Monospace, base);
    ctx.set_fonts(f);
}

// Text weights. The wide pair is the display face of the Marquee look.
pub const REG: u16 = 400;
pub const MED: u16 = 500;
pub const SEMI: u16 = 600;
pub const BOLD: u16 = 700;
pub const WIDE: u16 = 1600;
pub const HEAVY: u16 = 1800;

pub fn font(size: f32, w: u16) -> FontId {
    let name: &'static str = if MARQUEE.with(Cell::get) {
        match w {
            0..=450 => "Archivo-400",
            451..=550 => "Archivo-500",
            551..=650 => "Archivo-600",
            651..=999 => "Archivo-700",
            1000..=1700 => "ArchivoWide-600",
            _ => "ArchivoWide-800",
        }
    } else {
        match w {
            0..=550 => "s400",
            551..=650 => "s600",
            _ => "s700",
        }
    };
    FontId::new(size, FontFamily::Name(name.into()))
}

// ---------- text ----------

// How a piece of text looks: size, weight, colour.
#[derive(Clone, Copy)]
pub struct St(pub f32, pub u16, pub Color32);

pub fn lay(p: &Painter, s: &str, f: St, width: f32, rows: usize, line: Option<f32>) -> Arc<Galley> {
    let fmt = TextFormat { font_id: font(f.0, f.1), color: f.2, line_height: line, ..Default::default() };
    let mut job = LayoutJob::single_section(s.to_string(), fmt);
    job.wrap = TextWrapping {
        max_width: width,
        max_rows: if rows == 0 { usize::MAX } else { rows },
        break_anywhere: rows == 1,
        overflow_character: Some('\u{2026}'),
    };
    p.layout_job(job)
}

pub fn width_of(p: &Painter, s: &str, f: St) -> f32 {
    lay(p, s, f, f32::INFINITY, 0, None).size().x
}

// One line anchored at `at`; returns where it landed.
pub fn text(p: &Painter, at: Pos2, a: Align2, s: &str, f: St) -> Rect {
    let g = lay(p, s, f, f32::INFINITY, 0, None);
    let r = a.anchor_size(at, g.size());
    p.galley(r.min, g, f.2);
    r
}

// Up to `rows` lines in `width`, ending in an ellipsis when the text is longer.
pub fn block(p: &Painter, at: Pos2, width: f32, rows: usize, s: &str, f: St) -> Rect {
    let g = lay(p, s, f, width, rows, if rows == 1 { None } else { Some((f.0 * 1.45).round()) });
    let r = Rect::from_min_size(at, g.size());
    p.galley(at, g, f.2);
    r
}

// Paint laid-out text with a colour chosen per position (gradients on letters).
pub fn galley_paint(p: &Painter, g: &Galley, at: Pos2, paint: &dyn Fn(Pos2) -> Color32) {
    let [tw, th] = p.ctx().fonts(|f| f.font_image_size());
    let k = vec2(1.0 / tw as f32, 1.0 / th as f32);
    let mut m = Mesh::with_texture(TextureId::default());
    for row in &g.rows {
        let off = at.to_vec2() + row.pos.to_vec2();
        let base = m.vertices.len() as u32;
        m.indices.extend(row.visuals.mesh.indices.iter().map(|i| i + base));
        m.vertices.extend(row.visuals.mesh.vertices.iter().map(|v| {
            let pos = v.pos + off;
            Vertex { pos, uv: pos2(v.uv.x * k.x, v.uv.y * k.y), color: paint(pos) }
        }));
    }
    if !m.is_empty() {
        p.add(m);
    }
}

// ---------- shapes ----------

pub fn cr(r: f32) -> CornerRadius {
    CornerRadius::same(r.round().clamp(0.0, 255.0) as u8)
}

pub fn fill(p: &Painter, r: Rect, round: f32, c: Color32) {
    if c.a() > 0 {
        p.rect_filled(r, cr(round), c);
    }
}

pub fn stroke(p: &Painter, r: Rect, round: f32, w: f32, c: Color32) {
    p.rect_stroke(r, cr(round), Stroke::new(w, c), StrokeKind::Inside);
}

pub fn tex(p: &Painter, id: TextureId, r: Rect, round: f32, uv: Rect, c: Color32) {
    p.add(RectShape::filled(r, cr(round), c).with_texture(id, uv));
}

// The same with rounded top corners only.
pub fn tex_top(p: &Painter, id: TextureId, r: Rect, nw: f32, ne: f32, uv: Rect, c: Color32) {
    let round = CornerRadius { nw: nw as u8, ne: ne as u8, sw: 0, se: 0 };
    p.add(RectShape::filled(r, round, c).with_texture(id, uv));
}

// The part of a picture that fills `r` without stretching it.
pub fn cover_uv(size: Vec2, r: Rect) -> Rect {
    let (pic, want) = (size.x / size.y.max(1.0), r.width() / r.height().max(1.0));
    let k = if pic > want { vec2(want / pic, 1.0) } else { vec2(1.0, pic / want) };
    Rect::from_center_size(pos2(0.5, 0.5), k)
}

fn stop(s: &[(f32, Color32)], t: f32) -> Color32 {
    let Some(first) = s.first() else { return Color32::TRANSPARENT };
    if t <= first.0 {
        return first.1;
    }
    for w in s.windows(2) {
        if t <= w[1].0 {
            return mix(w[0].1, w[1].1, (t - w[0].0) / (w[1].0 - w[0].0).max(1e-6));
        }
    }
    s.last().map_or(first.1, |l| l.1)
}

// A gradient across `r` through the given stops; `down` runs it top to bottom.
pub fn grad(p: &Painter, r: Rect, down: bool, stops: &[(f32, Color32)]) {
    let mut m = Mesh::default();
    let n = 24u32;
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let c = stop(stops, t);
        let (a, b) = if down {
            let y = r.top() + r.height() * t;
            (pos2(r.left(), y), pos2(r.right(), y))
        } else {
            let x = r.left() + r.width() * t;
            (pos2(x, r.top()), pos2(x, r.bottom()))
        };
        m.colored_vertex(a, c);
        m.colored_vertex(b, c);
        if i > 0 {
            let k = i * 2;
            m.add_triangle(k - 2, k - 1, k);
            m.add_triangle(k - 1, k, k + 1);
        }
    }
    p.add(m);
}

fn cached(ctx: &Context, key: &str, w: usize, h: usize, f: impl Fn(f32, f32) -> Color32) -> TextureId {
    GRADS.with(|g| {
        let mut g = g.borrow_mut();
        if g.len() > 200 {
            g.clear();
        }
        g.entry(key.to_string())
            .or_insert_with(|| {
                let mut px = Vec::with_capacity(w * h);
                for y in 0..h {
                    for x in 0..w {
                        px.push(f((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32));
                    }
                }
                ctx.load_texture("shape", ColorImage::new([w, h], px), TextureOptions::LINEAR)
            })
            .id()
    })
}

// A soft round light that fades to nothing at the edge of `r`.
pub fn soft(ctx: &Context) -> TextureId {
    cached(ctx, "soft", 96, 96, |x, y| {
        let d = (vec2(x, y) - vec2(0.5, 0.5)).length() * 2.0;
        let k = (1.0 - d).clamp(0.0, 1.0);
        white(k * k * (3.0 - 2.0 * k))
    })
}

pub fn light(p: &Painter, r: Rect, c: Color32) {
    p.image(soft(p.ctx()), r, UV, c);
}

// Blurred shadow under a rounded box, drawn from one small cached picture per shape.
pub fn shadow(p: &Painter, r: Rect, dy: f32, blur: f32, c: Color32) {
    let outer = r.translate(vec2(0.0, dy)).expand(blur);
    if c.a() == 0 || !outer.intersects(p.clip_rect()) {
        return;
    }
    // Sizes are stepped so an animated box reuses the same picture.
    let (w, h, b) = ((r.width() / 24.0).ceil() * 24.0, (r.height() / 24.0).ceil() * 24.0, blur.max(1.0));
    let id = cached(p.ctx(), &format!("sh{w}x{h}b{b:.0}"), 64, 64, move |x, y| {
        let edge = |t: f32, len: f32| {
            let d = (0.5 - (t - 0.5).abs()) * (len + 2.0 * b);
            let k = (d / (2.0 * b)).clamp(0.0, 1.0);
            k * k * (3.0 - 2.0 * k)
        };
        white(edge(x, w) * edge(y, h))
    });
    p.image(id, outer, UV, c);
}

// ---------- icons ----------

fn raster(svg: &str, px: u32) -> Option<ColorImage> {
    let tree = resvg::usvg::Tree::from_str(svg, &resvg::usvg::Options::default()).ok()?;
    let mut pm = resvg::tiny_skia::Pixmap::new(px, px)?;
    let k = px as f32 / tree.size().width();
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(k, k), &mut pm.as_mut());
    let out =
        pm.pixels().iter().map(|p| Color32::from_rgba_premultiplied(p.red(), p.green(), p.blue(), p.alpha())).collect();
    Some(ColorImage::new([px as usize, px as usize], out))
}

pub fn icon(p: &Painter, name: &str, center: Pos2, size: f32, c: Color32) {
    let ppp = p.ctx().pixels_per_point();
    let px = (size * ppp).round().max(1.0);
    let id = ICONS.with(|l| {
        let mut l = l.borrow_mut();
        let k = (name.to_string(), px as u32);
        if let Some(t) = l.get(&k) {
            return Some(t.id());
        }
        let t = p.ctx().load_texture(name, raster(&icons::svg(name)?, px as u32)?, TextureOptions::LINEAR);
        let id = t.id();
        l.insert(k, t);
        Some(id)
    });
    let Some(id) = id else { return };
    // Whole pixels keep thin lines sharp.
    let s = px / ppp;
    let min = center - Vec2::splat(s / 2.0);
    let min = pos2((min.x * ppp).round() / ppp, (min.y * ppp).round() / ppp);
    p.image(id, Rect::from_min_size(min, Vec2::splat(s)), UV, c);
}

// Five stars, `n` of them lit.
pub fn stars(p: &Painter, at: Pos2, size: f32, n: u8, on: Color32, off: Color32) {
    for i in 0..5u8 {
        let c = pos2(at.x + size / 2.0 + f32::from(i) * (size + 3.0), at.y);
        icon(p, "star", c, size, if i < n { on } else { off });
    }
}

// ---------- motion ----------

pub fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

// Starts and ends gently.
pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// Overshoots a little before settling.
pub fn spring(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.2 * t * t * t + 1.2 * t * t
}

// 0 to 1 over `dur` seconds after `start` (plus `delay`); asks for frames only while it moves.
pub fn since(ctx: &Context, start: f64, delay: f32, dur: f32) -> f32 {
    if calm() {
        return 1.0;
    }
    let t = ((ctx.input(|i| i.time) - start) as f32 - delay) / dur;
    if t < 1.0 {
        ctx.request_repaint();
    }
    t.clamp(0.0, 1.0)
}

// Glide a remembered value toward `goal`; `speed` is how quickly it closes the gap.
pub fn glide(ctx: &Context, id: Id, goal: f32, speed: f32) -> f32 {
    if calm() {
        return goal;
    }
    let dt = ctx.input(|i| i.stable_dt).min(0.05);
    let now: f32 = ctx.data_mut(|d| d.get_temp(id)).unwrap_or(goal);
    let next = now + (goal - now) * (1.0 - (-dt * speed).exp());
    let done = (goal - next).abs() < 0.0015 * goal.abs().max(1.0);
    ctx.data_mut(|d| d.insert_temp(id, if done { goal } else { next }));
    if done {
        goal
    } else {
        ctx.request_repaint();
        next
    }
}

pub fn switch(ctx: &Context, id: Id, on: bool, secs: f32) -> f32 {
    smooth(ctx.animate_bool_with_time(id, on, if calm() { 0.0 } else { secs }))
}

// ---------- 3D ----------

// A flat card in space: turned around both axes and seen through a camera `dist` away.
#[derive(Clone, Copy)]
pub struct Pose {
    pub c: Pos2,
    pub size: Vec2,
    pub rx: f32,
    pub ry: f32,
    pub lift: f32,
    pub dist: f32,
}

impl Pose {
    pub fn flat(r: Rect) -> Self {
        Self { c: r.center(), size: r.size(), rx: 0.0, ry: 0.0, lift: 0.0, dist: 900.0 }
    }

    // Where the point (u, v) of the card lands on screen; `z` is height above its face.
    pub fn at(&self, u: f32, v: f32, z: f32) -> Pos2 {
        let (x, y) = ((u - 0.5) * self.size.x, (v - 0.5) * self.size.y);
        let (sy, cy) = self.ry.sin_cos();
        let (sx, cx) = self.rx.sin_cos();
        let (x1, z1) = (x * cy + z * sy, z * cy - x * sy);
        let (y1, z2) = (y * cx - z1 * sx, y * sx + z1 * cx);
        let k = self.dist / (self.dist - z2 - self.lift).max(1.0);
        self.c + vec2(x1, y1) * k
    }
}

// Draw a picture over a grid of points, so perspective and curves stay true; `col` shades each point.
pub fn sheet(p: &Painter, id: TextureId, uv: Rect, at: impl Fn(f32, f32) -> Pos2, col: impl Fn(f32, f32) -> Color32) {
    const N: u32 = 10;
    let mut m = Mesh::with_texture(id);
    m.reserve_vertices(((N + 1) * (N + 1)) as usize);
    for j in 0..=N {
        for i in 0..=N {
            let (u, v) = (i as f32 / N as f32, j as f32 / N as f32);
            m.vertices.push(Vertex { pos: at(u, v), uv: uv.lerp_inside(vec2(u, v)), color: col(u, v) });
            if i < N && j < N {
                let a = j * (N + 1) + i;
                m.add_triangle(a, a + 1, a + N + 1);
                m.add_triangle(a + 1, a + N + 1, a + N + 2);
            }
        }
    }
    p.add(m);
}

// Draw a picture on a posed card, `z` above its face.
pub fn face(p: &Painter, id: TextureId, uv: Rect, pose: &Pose, z: f32, col: impl Fn(f32, f32) -> Color32) {
    sheet(p, id, uv, |u, v| pose.at(u, v, z), col);
}

// A solid rounded card shape, used for the sides, backs and shine of 3D cards.
pub fn plate(ctx: &Context, aspect: f32) -> TextureId {
    let (w, h) = (256usize, (256.0 / aspect) as usize);
    cached(ctx, &format!("plate{h}"), w, h, move |x, y| white(corner(x * w as f32, y * h as f32, w as f32, h as f32)))
}

// Coverage of a rounded card at a pixel, with soft edges; the corner is 4% of the longer side.
pub fn corner(x: f32, y: f32, w: f32, h: f32) -> f32 {
    let r = w.max(h) * 0.032;
    let (dx, dy) = ((r - x.min(w - x)).max(0.0), (r - y.min(h - y)).max(0.0));
    let d = if dx > 0.0 && dy > 0.0 { r - (dx * dx + dy * dy).sqrt() } else { x.min(w - x).min(y).min(h - y) };
    (d - 0.35).clamp(0.0, 1.0)
}

// The largest size at which a title fits in two lines without breaking a word.
pub fn title_fit(p: &Painter, s: &str, w: u16, c: Color32, width: f32, max: f32, min: f32) -> (Arc<Galley>, f32) {
    // Words are measured once and scaled: trying each size for real would draw every letter again.
    let st = St(max, w, c);
    let words: Vec<f32> = s.split_whitespace().map(|x| width_of(p, x, st) / max).collect();
    let size = fit_size(&words, width_of(p, " ", st).max(1.0) / max, width, max, min);
    (lay(p, s, St(size, w, c), width, 2, Some((size * 1.02).round())), size)
}

// `words` and `space` are widths at size 1.
fn fit_size(words: &[f32], space: f32, width: f32, max: f32, min: f32) -> f32 {
    let mut size = max;
    while size > min {
        // A little spare room, since letters land on whole pixels.
        let room = width / size * 0.985;
        let (mut rows, mut x) = (1, 0.0);
        for w in words {
            if x > 0.0 && x + space + w > room {
                (rows, x) = (rows + 1, *w);
            } else {
                x += if x > 0.0 { space + w } else { *w };
            }
        }
        if rows <= 2 && words.iter().all(|w| *w <= room) {
            break;
        }
        size = (size * 0.94).max(min);
    }
    size.round()
}

pub fn dim(c: Color32, k: f32) -> Color32 {
    let f = |v: u8| (f32::from(v) * k.clamp(0.0, 1.0)) as u8;
    Color32::from_rgba_premultiplied(f(c.r()), f(c.g()), f(c.b()), c.a())
}

pub fn hairline(p: &Painter, x0: f32, x1: f32, y: f32, c: Color32) {
    p.hline(x0..=x1, y, Stroke::new(1.0, c));
}

pub fn center_text(p: &Painter, r: Rect, s: &str, f: St) {
    text(p, r.center(), Align2::CENTER_CENTER, s, f);
}

// Laid-out lines, each centred on `cx`.
pub fn galley_centred(p: &Painter, g: &Galley, cx: f32, y: f32, c: Color32) {
    for row in &g.rows {
        let mut one = g.clone();
        one.rows.clear();
        let shift = vec2(cx - row.size.x / 2.0 - row.pos.x, y);
        one.rows.push(row.clone());
        galley_paint(p, &one, pos2(shift.x, shift.y), &|_| c);
    }
}

pub fn centered(p: &Painter, cx: f32, y: f32, width: f32, s: &str, f: St) -> Rect {
    let fmt = TextFormat {
        font_id: font(f.0, f.1),
        color: f.2,
        line_height: Some((f.0 * 1.45).round()),
        ..Default::default()
    };
    let mut job = LayoutJob::single_section(s.to_string(), fmt);
    job.wrap.max_width = width;
    job.halign = Align::Center;
    let g = p.layout_job(job);
    let r = Rect::from_min_size(pos2(cx - g.size().x / 2.0, y), g.size());
    p.galley(pos2(cx, y), g, f.2);
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_titles_shrink_to_two_lines() {
        // Short: full size. Three words of 5 in a space of 11 per line at size 1: fits when two share a line.
        assert!((fit_size(&[3.0], 0.3, 400.0, 40.0, 20.0) - 40.0).abs() < 0.1);
        let s = fit_size(&[5.0, 5.0, 5.0], 0.3, 300.0, 60.0, 10.0);
        assert!(s <= 300.0 / 10.3 && s > 24.0, "{s}");
        // One very long word stops at the smallest size.
        assert!((fit_size(&[90.0], 0.3, 300.0, 60.0, 24.0) - 24.0).abs() < 0.1);
    }

    #[test]
    fn a_flat_card_lands_on_its_rect() {
        let r = rr(100.0, 50.0, 200.0, 300.0);
        let p = Pose::flat(r);
        assert!((p.at(0.0, 0.0, 0.0) - r.min).length() < 0.01);
        assert!((p.at(1.0, 1.0, 0.0) - r.max).length() < 0.01);
    }

    #[test]
    fn a_turned_card_has_a_nearer_and_a_farther_edge() {
        let p = Pose { ry: 0.3, ..Pose::flat(rr(0.0, 0.0, 400.0, 300.0)) };
        let edge = |u: f32| (p.at(u, 1.0, 0.0) - p.at(u, 0.0, 0.0)).length();
        assert!(edge(0.0) > 300.0 && edge(1.0) < 300.0);
    }

    #[test]
    fn motion_curves_start_and_end_in_place() {
        for f in [ease, smooth, spring] {
            assert!(f(0.0).abs() < 1e-5 && (f(1.0) - 1.0).abs() < 1e-5);
        }
    }

    #[test]
    fn covering_a_wide_box_trims_top_and_bottom() {
        let uv = cover_uv(vec2(100.0, 100.0), rr(0.0, 0.0, 200.0, 100.0));
        assert!((uv.width() - 1.0).abs() < 1e-5 && (uv.height() - 0.5).abs() < 1e-5);
    }

    #[test]
    fn every_icon_draws() {
        for n in ["dash", "lib", "pc", "discover", "settings", "search", "play", "crown", "star", "min", "max", "close"]
        {
            assert!(raster(&icons::svg(n).unwrap_or_default(), 24).is_some(), "{n}");
        }
    }
}
