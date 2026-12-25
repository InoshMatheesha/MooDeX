// theme.rs - Colours for both looks in every colour theme, and smooth blending between them.

use egui::Color32;

const fn hex(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

// Mix two colours; 0 gives `a`, 1 gives `b`.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgba_premultiplied(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()), f(a.a(), b.a()))
}

pub fn fade(c: Color32, a: f32) -> Color32 {
    c.gamma_multiply(a.clamp(0.0, 1.0))
}

pub fn white(a: f32) -> Color32 {
    fade(Color32::WHITE, a)
}

pub fn black(a: f32) -> Color32 {
    Color32::from_black_alpha((a.clamp(0.0, 1.0) * 255.0) as u8)
}

// Light added on top of what is already there, instead of covering it.
pub fn glow(c: Color32, a: f32) -> Color32 {
    let k = |v: u8| (f32::from(v) * a.clamp(0.0, 1.0)) as u8;
    Color32::from_rgba_premultiplied(k(c.r()), k(c.g()), k(c.b()), 0)
}

macro_rules! theme {
    ($($f:ident),*) => {
        #[derive(Clone, Copy, PartialEq, Debug)]
        pub struct T {
            pub marquee: bool,
            pub dark: bool,
            $(pub $f: Color32,)*
        }
        impl T {
            pub fn blend(a: &T, b: &T, k: f32) -> T {
                T { marquee: b.marquee, dark: b.dark, $($f: mix(a.$f, b.$f, k),)* }
            }
        }
    };
}
theme!(
    bg, bg2, surface, surface2, surface3, line, line2, ink, ink2, ink3, accent, accent_hi, ok, warn, bad, playing,
    completed, backlog, dropped, star
);

pub const GOLD: Color32 = hex(0xF4C95D);
pub const GOLD_HI: Color32 = hex(0xFFE9AE);
pub const GOLD_LO: Color32 = hex(0x9A6417);

impl T {
    // `look` and `theme` are the stored settings; `sys_light` answers for the "system" theme.
    pub fn new(look: &str, theme: &str, sys_light: bool) -> T {
        let marquee = look != "original";
        let theme = match theme {
            "system" if sys_light => "light",
            "system" => "dark",
            t => t,
        };
        // Order: bg, bg2, surface, surface2, surface3, line, line2, ink, ink2, ink3.
        let n: [u32; 10] = match theme {
            "dark" => {
                [0x13161b, 0x0f1115, 0x191d24, 0x1f242c, 0x272d37, 0x262b35, 0x323a46, 0xe9ebef, 0xa5acb8, 0x858c9a]
            }
            "black" => {
                [0x000000, 0x000000, 0x0b0b0c, 0x121214, 0x1b1b1e, 0x19191c, 0x2a2a2e, 0xfafafa, 0xa1a1aa, 0x82828c]
            }
            "grey" => {
                [0x1c1c1f, 0x17171a, 0x242428, 0x2b2b30, 0x35353b, 0x303035, 0x404047, 0xededef, 0xb0b0b9, 0x92929c]
            }
            "light" => {
                [0xf4f5f8, 0xeceef3, 0xffffff, 0xf0f2f6, 0xe4e7ee, 0xe0e3ea, 0xced3dd, 0x14161b, 0x4a505e, 0x646a78]
            }
            _ if marquee => {
                [0x080c18, 0x0b101f, 0x11182a, 0x18213a, 0x232e4d, 0x1a2238, 0x2b3654, 0xf3f5fb, 0xb4bcd4, 0x8790ae]
            }
            _ => [0x08080a, 0x0c0c0f, 0x121215, 0x17171b, 0x1e1e24, 0x212127, 0x2c2c34, 0xf2f2f4, 0x9e9ea8, 0x7f7f8a],
        };
        let light = theme == "light";
        let (accent, accent_hi) = match (marquee, light) {
            (true, false) => (0x2670f0, 0x74a9ff),
            (true, true) => (0x1d62dc, 0x174fb4),
            (false, false) => (0x7c4df0, 0xa78bfa),
            (false, true) => (0x7c3aed, 0x6d28d9),
        };
        let s: [u32; 8] = if light {
            [0x059669, 0xb45309, 0xdc2626, 0x15803d, 0xa16207, 0x7c3aed, 0xdc2626, 0xb45309]
        } else {
            [0x34d399, 0xfbbf24, 0xf87171, 0x4ade80, 0xfacc15, 0xa78bfa, 0xf87171, 0xfcd34d]
        };
        T {
            marquee,
            dark: !light,
            bg: hex(n[0]),
            bg2: hex(n[1]),
            surface: hex(n[2]),
            surface2: hex(n[3]),
            surface3: hex(n[4]),
            line: hex(n[5]),
            line2: hex(n[6]),
            ink: hex(n[7]),
            ink2: hex(n[8]),
            ink3: hex(n[9]),
            accent: hex(accent),
            accent_hi: hex(accent_hi),
            ok: hex(s[0]),
            warn: hex(s[1]),
            bad: hex(s[2]),
            playing: hex(s[3]),
            completed: hex(s[4]),
            backlog: hex(s[5]),
            dropped: hex(s[6]),
            star: hex(s[7]),
        }
    }

    pub fn status(&self, s: moodex_core::Status) -> Color32 {
        use moodex_core::Status::{Backlog, Completed, Dropped, Playing};
        match s {
            Playing => self.playing,
            Completed => self.completed,
            Backlog => self.backlog,
            Dropped => self.dropped,
        }
    }

    // Corner size of cards and panels: tighter in Marquee, softer in the original look.
    pub fn round(&self) -> f32 {
        if self.marquee {
            8.0
        } else {
            12.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lum(c: Color32) -> f32 {
        let f = |v: u8| {
            let v = f32::from(v) / 255.0;
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
    }

    fn contrast(a: Color32, b: Color32) -> f32 {
        let (x, y) = (lum(a), lum(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn text_is_readable_in_every_look_and_theme() {
        for look in moodex_library::LOOKS {
            for th in ["classic", "dark", "black", "grey", "light", "system"] {
                let t = T::new(look, th, false);
                for back in [t.bg, t.surface] {
                    assert!(contrast(t.ink, back) > 9.0, "{look} {th} ink");
                    assert!(contrast(t.ink2, back) > 4.5, "{look} {th} ink2");
                    assert!(contrast(t.ink3, back) > 4.0, "{look} {th} ink3 {}", contrast(t.ink3, back));
                }
                assert!(contrast(Color32::WHITE, t.accent) > 4.0, "{look} {th} accent");
            }
        }
    }

    #[test]
    fn blending_ends_on_the_target() {
        let (a, b) = (T::new("marquee", "classic", false), T::new("original", "light", false));
        assert_eq!(T::blend(&a, &b, 1.0), b);
    }
}
