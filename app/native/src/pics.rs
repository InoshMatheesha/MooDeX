// pics.rs - Cover pictures: decoded and cut to size on background threads, kept on the graphics card while in use.

use crate::engine::Engine;
use crate::gfx::{corner, UV};
use egui::{vec2, Color32, ColorImage, Context, Rect, TextureHandle, TextureId, TextureOptions, Vec2};
use image::imageops::{self, FilterType};
use image::RgbImage;
use moodex_images::Variant;
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use tokio::sync::Semaphore;

// How a cover is cut for one use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Cut {
    // 3:4, cropped around the busiest part of the art, rounded corners.
    Poster,
    // 16:9 card picture.
    Wide,
    // The whole picture, as large as it comes.
    Full,
    // Small list picture.
    Row,
    // Heavily blurred, for backdrops.
    Wash,
    // 16:9 with rounded corners, for the G.O.A.T. showcase.
    Show,
    // The same from the small download, for Discover.
    Small,
}

pub struct Pic {
    tex: TextureHandle,
    pub size: Vec2,
    // The art's own strongest colour.
    pub tone: Color32,
    born: f64,
    used: u64,
}

#[derive(Clone, Copy)]
pub struct Shot {
    pub id: TextureId,
    pub size: Vec2,
    pub tone: Color32,
    // 0 to 1 as the picture fades in after loading.
    pub k: f32,
}

enum Slot {
    Wait,
    Ready(Pic),
    Failed(f64),
}

type Key = (String, Cut);

pub struct Pics {
    slots: HashMap<Key, Slot>,
    done: VecDeque<(Key, Option<(ColorImage, Color32)>)>,
    frame: u64,
    now: f64,
    scale: f32,
    eng: Engine,
    gate: Arc<Semaphore>,
}

// Most pixels sent to the graphics card per frame, so scrolling stays smooth while covers stream in.
const UPLOAD_PX: usize = 700_000;
const KEEP: usize = 170;
const RETRY_SECS: f64 = 30.0;

impl Pics {
    pub fn new(eng: Engine) -> Self {
        let lanes = std::thread::available_parallelism().map_or(2, |n| (n.get() / 3).clamp(2, 5));
        Self {
            slots: HashMap::new(),
            done: VecDeque::new(),
            frame: 0,
            now: 0.0,
            scale: 1.0,
            eng,
            gate: Arc::new(Semaphore::new(lanes)),
        }
    }

    pub fn get(&mut self, key: Option<&str>, cut: Cut) -> Option<Shot> {
        let k = (key?.to_string(), cut);
        match self.slots.get_mut(&k) {
            Some(Slot::Ready(p)) => {
                p.used = self.frame;
                let t = if crate::gfx::calm() { 1.0 } else { ((self.now - p.born) / 0.28).clamp(0.0, 1.0) as f32 };
                if t < 1.0 {
                    if let Some(c) = self.eng.ctx.get() {
                        c.request_repaint();
                    }
                }
                Some(Shot { id: p.tex.id(), size: p.size, tone: p.tone, k: crate::gfx::ease(t) })
            }
            Some(Slot::Wait) => None,
            Some(Slot::Failed(at)) if self.now - *at < RETRY_SECS => None,
            _ => {
                self.start(k);
                None
            }
        }
    }

    // True when nothing is still loading.
    #[cfg(feature = "tour")]
    pub fn idle(&self) -> bool {
        self.done.is_empty() && !self.slots.values().any(|s| matches!(s, Slot::Wait))
    }

    // A cover that arrived later replaces an earlier failure.
    pub fn retry(&mut self, hash: &str) {
        self.slots.retain(|(k, _), s| k != hash || !matches!(s, Slot::Failed(_)));
    }

    fn start(&mut self, k: Key) {
        self.slots.insert(k.clone(), Slot::Wait);
        let (images, gate, scale) = (self.eng.images.clone(), Arc::clone(&self.gate), self.scale);
        let (hash, cut) = k.clone();
        let work = async move {
            let small = matches!(cut, Cut::Row | Cut::Wash | Cut::Small);
            let bytes = images.load(&hash, if small { Variant::Thumb } else { Variant::Hero }).await.ok()?;
            let _slot = gate.acquire_owned().await.ok()?;
            tokio::task::spawn_blocking(move || cut_picture(&bytes, cut, scale)).await.ok()?
        };
        self.eng.run(work, move |a, _, r| a.pics.done.push_back((k, r)));
    }

    // Once a frame: hand finished pictures to the graphics card and drop the ones not seen for longest.
    pub fn pump(&mut self, ctx: &Context) {
        self.frame += 1;
        self.now = ctx.input(|i| i.time);
        self.scale = ctx.pixels_per_point().clamp(1.0, 2.0);
        let mut room = UPLOAD_PX;
        while let Some((k, r)) = self.done.pop_front() {
            let slot = match r {
                Some((img, tone)) => {
                    let n = img.width() * img.height();
                    room = room.saturating_sub(n);
                    let size = vec2(img.width() as f32, img.height() as f32);
                    let tex = ctx.load_texture("cover", img, TextureOptions::LINEAR);
                    Slot::Ready(Pic { tex, size, tone, born: self.now, used: self.frame })
                }
                None => Slot::Failed(self.now),
            };
            self.slots.insert(k, slot);
            ctx.request_repaint();
            if room == 0 {
                break;
            }
        }
        if self.slots.len() > KEEP && self.frame.is_multiple_of(30) {
            let mut old: Vec<(u64, Key)> = self
                .slots
                .iter()
                .filter_map(|(k, s)| match s {
                    Slot::Ready(p) if p.used + 60 < self.frame => Some((p.used, k.clone())),
                    _ => None,
                })
                .collect();
            old.sort_by_key(|o| o.0);
            for (_, k) in old.into_iter().take(self.slots.len() - KEEP) {
                self.slots.remove(&k);
            }
        }
    }
}

fn cut_picture(bytes: &[u8], cut: Cut, scale: f32) -> Option<(ColorImage, Color32)> {
    let raw = webp::Decoder::new(bytes).decode()?;
    let (w, h) = (raw.width(), raw.height());
    let img = if raw.is_alpha() {
        image::DynamicImage::ImageRgba8(image::RgbaImage::from_raw(w, h, raw.to_vec())?).to_rgb8()
    } else {
        RgbImage::from_raw(w, h, raw.to_vec())?
    };
    if w < 2 || h < 2 {
        return None;
    }
    let px = |v: f32| (v * scale).round().max(1.0) as u32;
    let tone = tone_of(&img);
    let (img, round) = match cut {
        Cut::Full => (img, false),
        Cut::Poster => {
            let (cw, ch) = if w * 4 > h * 3 { (h * 3 / 4, h) } else { (w, (w * 4 / 3).min(h)) };
            let x = busiest(&img, cw);
            (fit(&imageops::crop_imm(&img, x, (h - ch) / 2, cw, ch).to_image(), px(230.0)), true)
        }
        Cut::Wide => (fit(&wide(&img), px(430.0)), false),
        Cut::Show => (fit(&wide(&img), px(760.0)), true),
        Cut::Small => (fit(&wide(&img), px(400.0)), true),
        Cut::Row => (fit(&wide(&img), px(110.0)), false),
        Cut::Wash => {
            let s = imageops::resize(&img, 48, 27, FilterType::Triangle);
            (imageops::blur(&s, 3.2), false)
        }
    };
    let (w, h) = img.dimensions();
    let mut out = Vec::with_capacity((w * h) as usize);
    for (x, y, p) in img.enumerate_pixels() {
        let a = if round { corner(x as f32 + 0.5, y as f32 + 0.5, w as f32, h as f32) } else { 1.0 };
        out.push(see_through(p.0, a));
    }
    Some((ColorImage::new([w as usize, h as usize], out), tone))
}

fn see_through(p: [u8; 3], a: f32) -> Color32 {
    let f = |v: u8| (f32::from(v) * a).round() as u8;
    Color32::from_rgba_premultiplied(f(p[0]), f(p[1]), f(p[2]), (255.0 * a).round() as u8)
}

fn wide(img: &RgbImage) -> RgbImage {
    let (w, h) = img.dimensions();
    let (cw, ch) = if w * 9 > h * 16 { (h * 16 / 9, h) } else { (w, w * 9 / 16) };
    imageops::crop_imm(img, (w - cw) / 2, (h - ch) / 3, cw, ch).to_image()
}

// Shrink to `w` pixels across; pictures are never enlarged.
fn fit(img: &RgbImage, w: u32) -> RgbImage {
    if img.width() <= w {
        return img.clone();
    }
    let h = (img.height() * w / img.width()).max(1);
    imageops::resize(img, w, h, FilterType::Triangle)
}

// Left edge of the `cw`-wide strip holding the most detail and colour, leaning toward the middle.
fn busiest(img: &RgbImage, cw: u32) -> u32 {
    const W: u32 = 64;
    const H: u32 = 36;
    let s = imageops::resize(img, W, H, FilterType::Triangle);
    let mut col = [0f32; W as usize];
    for y in 1..H {
        for x in 1..W {
            let (p, l, u) = (s.get_pixel(x, y), s.get_pixel(x - 1, y), s.get_pixel(x, y - 1));
            let d =
                |a: &image::Rgb<u8>, b: &image::Rgb<u8>| (0..3).map(|i| f32::from(a[i].abs_diff(b[i]))).sum::<f32>();
            let sat = f32::from(p.0.iter().max().copied().unwrap_or(0) - p.0.iter().min().copied().unwrap_or(0));
            col[x as usize] += d(p, l) + d(p, u) + sat * 0.35;
        }
    }
    let span = ((cw * W) / img.width()).clamp(1, W);
    let all: f32 = col.iter().sum::<f32>().max(1.0);
    let mut best = (f32::MIN, 0);
    for x in 0..=(W - span) {
        let sum: f32 = col[x as usize..(x + span) as usize].iter().sum();
        let off = (x as f32 + span as f32 / 2.0 - W as f32 / 2.0).abs() / W as f32;
        let score = sum / all - off * 0.55;
        if score > best.0 {
            best = (score, x);
        }
    }
    (best.1 * img.width() / W).min(img.width() - cw)
}

// The most saturated colour that covers a fair part of the picture.
fn tone_of(img: &RgbImage) -> Color32 {
    let s = imageops::resize(img, 32, 18, FilterType::Triangle);
    let mut bins = [[0f32; 4]; 12];
    for p in s.pixels() {
        let [r, g, b] = p.0.map(f32::from);
        let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
        let d = hi - lo;
        if d < 24.0 {
            continue;
        }
        let hue = if hi <= r {
            ((g - b) / d).rem_euclid(6.0)
        } else if hi <= g {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        };
        let w = d / 255.0;
        let bin = &mut bins[((hue * 2.0) as usize).min(11)];
        for (i, v) in [r, g, b].into_iter().enumerate() {
            bin[i] += v * w;
        }
        bin[3] += w;
    }
    let best = bins.iter().max_by(|a, b| a[3].total_cmp(&b[3])).copied().unwrap_or_default();
    if best[3] < 0.5 {
        return Color32::from_rgb(120, 132, 160);
    }
    let c = [best[0] / best[3], best[1] / best[3], best[2] / best[3]];
    // Lift dark tones so they still read as light.
    let k = (200.0 / c[0].max(c[1]).max(c[2]).max(1.0)).clamp(1.0, 3.0);
    let f = |v: f32| (v * k).min(255.0) as u8;
    Color32::from_rgb(f(c[0]), f(c[1]), f(c[2]))
}

// A slightly enlarged and shifted view of a picture, for slow drifting backdrops.
pub fn drift(uv: Rect, zoom: f32, dx: f32, dy: f32) -> Rect {
    let r = Rect::from_center_size(uv.center(), uv.size() / zoom.max(1.0));
    let room = (uv.size() - r.size()) / 2.0;
    r.translate(vec2(dx.clamp(-1.0, 1.0) * room.x, dy.clamp(-1.0, 1.0) * room.y)).intersect(UV)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use image::Rgb;

    #[test]
    fn poster_follows_the_subject() {
        // Plain art with a bright striped subject on the right.
        let mut img = RgbImage::from_pixel(1280, 720, Rgb([30, 30, 34]));
        for y in 100..620 {
            for x in 820..1140 {
                img.put_pixel(x, y, if (x / 12 + y / 12) % 2 == 0 { Rgb([230, 60, 40]) } else { Rgb([20, 20, 20]) });
            }
        }
        let x = busiest(&img, 540);
        assert!(x <= 840 && x + 540 >= 1120, "crop starts at {x}");
        let t = tone_of(&img);
        assert!(t.r() > 150 && t.r() > t.b() + 60);
    }

    #[test]
    fn flat_art_is_cut_in_the_middle() {
        let img = RgbImage::from_pixel(1280, 720, Rgb([90, 90, 90]));
        let x = busiest(&img, 540);
        assert!(x.abs_diff(370) < 40, "{x}");
    }

    #[test]
    fn cuts_have_the_right_shape() {
        let img = RgbImage::from_fn(1280, 720, |x, y| Rgb([(x % 255) as u8, (y % 255) as u8, 90]));
        let bytes = webp::Encoder::from_rgb(&img, 1280, 720).encode(80.0).to_vec();
        for (cut, aspect) in
            [(Cut::Poster, 0.75), (Cut::Wide, 16.0 / 9.0), (Cut::Show, 16.0 / 9.0), (Cut::Full, 16.0 / 9.0)]
        {
            let (c, _) = cut_picture(&bytes, cut, 1.0).unwrap();
            let a = c.width() as f32 / c.height() as f32;
            assert!((a - aspect).abs() < 0.02, "{cut:?} {a}");
        }
        // Rounded cuts are clear in the corner and solid in the middle.
        let (c, _) = cut_picture(&bytes, Cut::Poster, 1.0).unwrap();
        assert_eq!(c.pixels[0].a(), 0);
        assert_eq!(c.pixels[c.width() * c.height() / 2 + c.width() / 2].a(), 255);
        assert!(cut_picture(b"not a picture", Cut::Full, 1.0).is_none());
    }
}
