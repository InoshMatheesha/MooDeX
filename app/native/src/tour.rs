// tour.rs - Development only: walks through every screen on made-up data, saving pictures and frame times.
// Needs MOODEX_TOUR (where to write) and a LOCALAPPDATA inside a folder called "tour-data".

use crate::app::{App, Page};
use crate::engine::Find;
use crate::sheets::{Kind, V1Sheet};
use egui::{
    pos2, Context, Event, Modifiers, MouseWheelUnit, PointerButton, Pos2, RawInput, ViewportBuilder, ViewportCommand,
};
use moodex_core::{CoverRef, Game, GameId, Rating, SessionSource, Status};
use serde_json::json;
use std::fmt::Write as _;
use std::sync::Mutex;
use time::{Duration, OffsetDateTime};

// Pointer and wheel events for the next frame; real input is ignored during a tour.
static INPUT: Mutex<Vec<Event>> = Mutex::new(Vec::new());

type Act = fn(&mut App, &Context);

struct Stop {
    name: &'static str,
    // Seconds to stay before the picture is taken.
    wait: f64,
    act: Act,
}

#[derive(Default)]
pub struct Tour {
    at: usize,
    begun: bool,
    since: f64,
    frames: Vec<(f32, f32)>,
    log: String,
    asked: bool,
    // Frames drawn after everyone left.
    rest: u32,
    seeded: bool,
    last: Option<std::time::Instant>,
}

pub fn allowed() -> bool {
    std::env::var("LOCALAPPDATA").is_ok_and(|d| d.contains("tour-data")) && std::env::var("MOODEX_TOUR").is_ok()
}

fn number(name: &str) -> Option<f32> {
    std::env::var(name).ok()?.parse().ok()
}

pub fn window(v: ViewportBuilder) -> ViewportBuilder {
    let size = std::env::var("MOODEX_TOUR_SIZE").ok().and_then(|s| {
        let (w, h) = s.split_once('x')?;
        Some([w.parse::<f32>().ok()?, h.parse::<f32>().ok()?])
    });
    let v =
        v.with_active(false).with_taskbar(false).with_position(pos2(number("MOODEX_TOUR_X").unwrap_or(-6000.0), 60.0));
    size.map_or(v.clone(), |s| v.with_inner_size(s))
}

fn push(e: Event) {
    if let Ok(mut q) = INPUT.lock() {
        q.push(e);
    }
}

fn point(x: f32, y: f32) {
    push(Event::PointerMoved(pos2(x, y)));
}

fn click(x: f32, y: f32) {
    let pos: Pos2 = pos2(x, y);
    push(Event::PointerMoved(pos));
    for pressed in [true, false] {
        push(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
    }
}

fn key(key: egui::Key, modifiers: Modifiers) {
    for pressed in [true, false] {
        push(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers });
    }
}

fn wheel(dy: f32) {
    push(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: egui::vec2(0.0, dy),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    });
}

pub fn feed(raw: &mut RawInput) {
    raw.focused = true;
    raw.events.retain(|e| matches!(e, Event::WindowFocused(_)));
    raw.events.clear();
    if let Ok(mut q) = INPUT.lock() {
        // A press and its release arrive in different frames, as from a real mouse.
        let n =
            q.iter().position(|e| matches!(e, Event::PointerButton { pressed: true, .. })).map_or(q.len(), |i| i + 1);
        raw.events.extend(q.drain(..n));
    }
}

fn shelf(a: &mut App, p: Page) {
    a.sheets.clear();
    a.go(p);
}

fn named(a: &App, part: &str) -> Option<GameId> {
    a.games.values().filter(|g| g.title.contains(part)).max_by(|x, y| x.minutes.total_cmp(&y.minutes)).map(|g| g.id)
}

fn look(a: &mut App, look: &str, theme: &str) {
    a.set_setting("look", json!(look));
    a.set_setting("theme", json!(theme));
}

fn finds(a: &mut App) {
    // Discover without the network: the library's own covers as results.
    let mut v: Vec<Find> = vec![];
    for (i, g) in a.games.values().enumerate() {
        let game = moodex_core::RawgGame {
            id: 900 + i as i64,
            name: g.title.clone(),
            released: g.release_date.clone(),
            metacritic: Some(48 + (i as i64 * 7) % 50),
            genres: g.genres.clone(),
            ..Default::default()
        };
        v.push(Find { game, cover: g.cover_key.clone(), owned: None });
    }
    v.sort_by(|a, b| a.game.name.cmp(&b.game.name));
    a.disc.demo(v);
}

const STOPS: &[Stop] = &[
    Stop { name: "warm-up", wait: 3.0, act: |_, _| point(700.0, 90.0) },
    Stop { name: "dash", wait: 1.6, act: |_, _| point(900.0, 300.0) },
    Stop {
        name: "goat",
        wait: 2.6,
        act: |_, _| {
            point(980.0, 420.0);
            (0..14).for_each(|_| wheel(-36.0));
        },
    },
    Stop { name: "goat-turned", wait: 1.2, act: |_, _| point(1180.0, 300.0) },
    Stop {
        name: "dash-rows",
        wait: 1.2,
        act: |_, _| {
            point(300.0, 420.0);
            (0..16).for_each(|_| wheel(-60.0));
        },
    },
    Stop { name: "library", wait: 1.4, act: |a, _| shelf(a, Page::Library) },
    Stop { name: "library-hover", wait: 0.9, act: |_, _| point(560.0, 380.0) },
    Stop {
        name: "library-sorted",
        wait: 0.15,
        act: |a, _| {
            a.library.view.sort = moodex_core::SortOrder::Playtime;
            a.load_shelf(false);
        },
    },
    Stop { name: "library-scroll", wait: 1.0, act: |_, _| (0..20).for_each(|_| wheel(-50.0)) },
    Stop {
        name: "game-opening",
        wait: 0.1,
        act: |a, _| {
            if let Some(id) = named(a, "Red Dead") {
                a.open_game(id, Some(egui::Rect::from_min_size(pos2(500.0, 260.0), egui::vec2(190.0, 250.0))));
            }
        },
    },
    Stop { name: "game", wait: 1.0, act: |_, _| point(20.0, 700.0) },
    Stop {
        name: "game-long",
        wait: 0.8,
        act: |a, _| {
            a.sheets.clear();
            if let Some(id) = named(a, "Shadows") {
                a.open_game(id, None);
            }
        },
    },
    Stop {
        name: "find",
        wait: 0.8,
        act: |a, _| {
            a.sheets.clear();
            a.open(Kind::find());
        },
    },
    Stop {
        name: "find-typed",
        wait: 0.8,
        act: |a, _| {
            a.sheets.clear();
            let mut k = Kind::find();
            if let Kind::Pick(p) = &mut k {
                p.q = "assassin".into();
            }
            a.open(k);
        },
    },
    Stop {
        name: "crown",
        wait: 0.8,
        act: |a, _| {
            a.sheets.clear();
            a.open(Kind::goat());
        },
    },
    Stop {
        name: "add",
        wait: 1.0,
        act: |a, _| {
            a.sheets.clear();
            finds(a);
            a.open(Kind::add());
        },
    },
    Stop { name: "dash-again", wait: 1.4, act: |a, _| shelf(a, Page::Dash) },
    Stop {
        name: "add-pc",
        wait: 0.8,
        act: |a, _| {
            a.sheets.clear();
            a.open(Kind::add_pc());
        },
    },
    Stop {
        name: "add-hand",
        wait: 0.8,
        act: |a, _| {
            a.sheets.clear();
            a.open(Kind::Add(crate::add_sheet::AddSheet::show(2, "Hollow Knight")));
        },
    },
    Stop {
        name: "add-match",
        wait: 1.2,
        act: |a, _| {
            a.sheets.clear();
            let mut p = crate::add_sheet::PcSheet::new("D:\\Games\\Alan Wake 2\\AlanWake2.exe".into());
            p.look.list = a.disc.list.iter().filter(|f| f.game.name.starts_with("Alan")).take(5).cloned().collect();
            p.look.chosen = Some(0);
            p.title = "Alan Wake 2".into();
            a.open(Kind::AddPc(p));
        },
    },
    Stop {
        name: "twins",
        wait: 1.0,
        act: |a, _| {
            a.sheets.clear();
            a.open(Kind::Twins(None));
        },
    },
    Stop {
        name: "v1",
        wait: 0.8,
        act: |a, _| {
            a.sheets.clear();
            a.open(Kind::V1(V1Sheet::default()));
        },
    },
    Stop { name: "pc", wait: 1.2, act: |a, _| shelf(a, Page::Pc) },
    Stop {
        name: "discover",
        wait: 1.6,
        act: |a, _| {
            finds(a);
            shelf(a, Page::Discover);
        },
    },
    Stop {
        name: "set-look",
        wait: 1.0,
        act: |a, _| {
            shelf(a, Page::Settings);
            a.settings_tab(0);
        },
    },
    Stop { name: "set-general", wait: 0.7, act: |a, _| a.settings_tab(1) },
    Stop { name: "set-folders", wait: 0.7, act: |a, _| a.settings_tab(2) },
    Stop { name: "set-tracking", wait: 0.7, act: |a, _| a.settings_tab(3) },
    Stop { name: "set-discover", wait: 0.7, act: |a, _| a.settings_tab(4) },
    Stop { name: "set-data", wait: 0.7, act: |a, _| a.settings_tab(5) },
    Stop { name: "set-updates", wait: 0.7, act: |a, _| a.settings_tab(6) },
    Stop {
        name: "update-found",
        wait: 0.5,
        act: |a, _| {
            a.go(Page::Settings);
            a.settings_tab(6);
            a.demo_update(None);
        },
    },
    Stop { name: "update-loading", wait: 0.5, act: |a, _| a.demo_update(Some(3_900_000)) },
    Stop { name: "set-about", wait: 0.7, act: |a, _| a.settings_tab(7) },
    Stop {
        name: "old-dash",
        wait: 1.8,
        act: |a, _| {
            look(a, "original", "classic");
            shelf(a, Page::Dash);
        },
    },
    Stop {
        name: "old-library",
        wait: 1.4,
        act: |a, _| {
            shelf(a, Page::Library);
            point(560.0, 300.0);
        },
    },
    Stop {
        name: "old-set",
        wait: 1.0,
        act: |a, _| {
            shelf(a, Page::Settings);
            a.settings_tab(0);
        },
    },
    Stop { name: "old-set-pc", wait: 0.8, act: |a, _| a.settings_tab(3) },
    Stop { name: "old-set-about", wait: 0.8, act: |a, _| a.settings_tab(7) },
    Stop {
        name: "key-focus",
        wait: 0.5,
        act: |a, _| {
            shelf(a, Page::Pc);
            key(egui::Key::K, Modifiers::CTRL);
        },
    },
    Stop { name: "key-type", wait: 0.7, act: |_, _| push(Event::Text("red".into())) },
    Stop { name: "key-clear", wait: 0.7, act: |_, _| key(egui::Key::Escape, Modifiers::NONE) },
    Stop {
        name: "key-find",
        wait: 0.7,
        act: |a, _| {
            shelf(a, Page::Dash);
            key(egui::Key::K, Modifiers::CTRL);
        },
    },
    Stop { name: "key-find-type", wait: 0.7, act: |_, _| push(Event::Text("red dead".into())) },
    Stop { name: "key-open", wait: 1.0, act: |_, _| key(egui::Key::Enter, Modifiers::NONE) },
    Stop {
        name: "key-crown",
        wait: 0.6,
        act: |a, _| {
            a.sheets.clear();
            a.open(Kind::goat());
        },
    },
    Stop { name: "key-crown-type", wait: 0.6, act: |_, _| push(Event::Text("shadows".into())) },
    Stop { name: "key-crowned", wait: 1.0, act: |_, _| key(egui::Key::Enter, Modifiers::NONE) },
    Stop { name: "old-pc", wait: 1.0, act: |a, _| shelf(a, Page::Pc) },
    Stop {
        name: "old-typed",
        wait: 1.0,
        act: |a, _| {
            shelf(a, Page::Library);
            a.library.query = "creed".into();
            a.find_focus = true;
            a.load_shelf(false);
        },
    },
    Stop {
        name: "old-discover",
        wait: 1.0,
        act: |a, _| {
            a.library.query.clear();
            a.load_shelf(false);
            finds(a);
            shelf(a, Page::Discover);
        },
    },
    Stop {
        name: "light-library",
        wait: 1.4,
        act: |a, _| {
            look(a, "marquee", "light");
            shelf(a, Page::Library);
        },
    },
    Stop { name: "light-dash", wait: 1.6, act: |a, _| shelf(a, Page::Dash) },
    Stop {
        name: "light-game",
        wait: 1.0,
        act: |a, _| {
            if let Some(id) = named(a, "Bond").or(named(a, "007")) {
                a.open_game(id, None);
            }
        },
    },
    Stop {
        name: "no-goat",
        wait: 1.4,
        act: |a, _| {
            look(a, "marquee", "classic");
            shelf(a, Page::Library);
            a.go(Page::Dash);
            a.set_goat(None);
            point(900.0, 420.0);
            (0..14).for_each(|_| wheel(-46.0));
        },
    },
    Stop { name: "nav-click", wait: 0.9, act: |_, _| click(330.0, 38.0) },
    Stop {
        name: "idle",
        wait: 24.0,
        act: |a, _| {
            look(a, "marquee", "classic");
            shelf(a, Page::Dash);
            a.calmed_at = a.now;
        },
    },
];

fn sample() -> Vec<(&'static str, &'static str, f64, Status, u8, bool)> {
    use Status::{Backlog, Completed, Dropped, Playing};
    vec![
        ("crimson", "Crimson Desert", 12960.0, Completed, 5, true),
        ("delta", "Delta Force: Hawk Ops", 7490.0, Completed, 4, true),
        ("division", "Tom Clancy's The Division 2", 5628.0, Dropped, 3, false),
        ("shadows", "Assassin's Creed Shadows", 5066.0, Completed, 4, true),
        ("rdr2", "Red Dead Redemption 2", 4320.0, Completed, 5, true),
        ("origins", "Assassin's Creed Origins", 1790.0, Completed, 4, false),
        ("bond", "007 First Light", 1250.0, Completed, 4, true),
        ("aliens", "Aliens: Fireteam Elite", 1093.0, Completed, 3, false),
        ("unity", "Assassin's Creed Unity", 639.0, Dropped, 0, false),
        ("pbz", "Phantom Blade Zero", 357.0, Playing, 0, true),
        ("apex", "Apex Legends", 216.0, Dropped, 2, true),
        ("alan", "Alan Wake 2", 0.0, Dropped, 0, false),
        ("odyssey", "Assassin's Creed Odyssey", 0.0, Backlog, 0, false),
        ("among", "Among Us", 0.0, Dropped, 0, false),
        ("syndicate", "Assassin's Creed Syndicate", 0.0, Backlog, 0, false),
    ]
}

// Fill an empty scratch library: a few real-looking games and a long tail for scrolling.
fn seed(a: &mut App) {
    let art = std::env::var("MOODEX_TOUR_ART").unwrap_or_default();
    let now = OffsetDateTime::now_utc();
    let covers = a.eng.dirs.covers.clone();
    let mut games = vec![];
    let base = sample();
    for i in 0..146usize {
        let (file, title, minutes, status, stars, installed) = base[i % base.len()];
        let extra = i / base.len();
        let title = if extra == 0 { title.to_string() } else { format!("{title}: Part {}", extra + 1) };
        let url = format!("https://tour.invalid/{file}-{}.webp", extra % 3);
        let hash = moodex_images::hash_url(&url).0;
        let dir = covers.join(&hash[..2]);
        std::fs::create_dir_all(&dir).unwrap_or_default();
        for v in ["thumb", "hero"] {
            let _ = std::fs::copy(format!("{art}/{file}.webp"), dir.join(format!("{hash}-{v}.webp")));
        }
        let long = if extra == 0 { minutes } else { 0.0 };
        let path = format!("C:\\Games\\{file}\\{file}.exe");
        let game = Game {
            id: GameId::new(),
            rawg_id: None,
            title,
            cover: CoverRef::Remote { url },
            release_date: time::Date::from_calendar_date(2014 + (i % 12) as i32, time::Month::October, 26).ok(),
            status,
            rating: if extra == 0 { Rating::new(i64::from(stars)).ok() } else { None },
            notes: if i == 4 { "Stopped at the camp in Horseshoe Overlook.".into() } else { String::new() },
            is_goat: i == 4,
            install: (installed && extra == 0).then(|| moodex_core::Install {
                launch: moodex_core::LaunchTarget::Exe { path: path.into(), args: vec![], working_dir: None },
                detect_exe: None,
            }),
            genres: vec!["Action".into(), "Adventure".into()],
            added_at: now - Duration::days(200 - i as i64),
            updated_at: now,
        };
        let mut sessions = vec![];
        let parts = 6;
        for k in 0..if long > 0.0 { parts } else { 0 } {
            let start =
                now - Duration::days(((i * 7) % 60 + k * 9) as i64 + if i == 9 { 0 } else { 2 }) - Duration::hours(30);
            let end = start + Duration::seconds_f64(long * 60.0 / parts as f64 * (0.7 + 0.12 * k as f64));
            sessions.push(json!({
                "started_at": start.format(&time::format_description::well_known::Rfc3339).unwrap_or_default(),
                "ended_at": end.format(&time::format_description::well_known::Rfc3339).unwrap_or_default(),
                "source": SessionSource::JobObject,
            }));
        }
        games.push(json!({ "game": game, "sessions": sessions }));
    }
    let doc = json!({
        "format": "moodex-library", "version": 1, "app_version": "tour", "games": games,
        "exported_at": now.format(&time::format_description::well_known::Rfc3339).unwrap_or_default(),
    });
    let file = a.eng.dirs.root.join("seed.json");
    std::fs::write(&file, doc.to_string()).unwrap_or_default();
    let e = a.eng.clone();
    a.eng.run(async move { e.import(file).await }, |a, _, r| {
        a.report(r, "");
        // Imports leave the crown alone, so it is given here.
        let lib = a.eng.library.clone();
        let find = async move {
            let all = lib.list_games(Default::default(), moodex_core::SortOrder::Title).await.unwrap_or_default();
            if let Some(g) = all.iter().find(|g| g.title == "Red Dead Redemption 2") {
                let _ = lib.set_goat(Some(g.id)).await;
            }
        };
        a.eng.run(find, |a, _, ()| a.reload_all());
    });
}

pub fn step(a: &mut App, ctx: &Context, frame: &eframe::Frame) {
    if !a.loaded {
        return;
    }
    if a.games.is_empty() {
        if !a.tour.seeded {
            a.tour.seeded = true;
            seed(a);
        }
        return;
    }
    let now = a.now;
    // Only the resting test must see how often the app itself wants to draw.
    let rest = STOPS.get(a.tour.at).is_some_and(|s| s.name == "idle") && a.tour.begun;
    if !rest {
        ctx.request_repaint();
    } else if now - a.tour.since > 14.5 {
        a.tour.rest += 1;
    }
    let last = a.tour.last.replace(std::time::Instant::now());
    let Some(stop) = STOPS.get(a.tour.at) else {
        ctx.send_viewport_cmd(ViewportCommand::Close);
        return;
    };
    // MOODEX_TOUR_ONLY names the stops to make, separated by commas.
    if !a.tour.begun && std::env::var("MOODEX_TOUR_ONLY").is_ok_and(|o| !o.split(',').any(|n| n == stop.name)) {
        a.tour.at += 1;
        return;
    }
    if !a.tour.begun {
        a.tour.begun = true;
        a.tour.since = now;
        a.tour.asked = false;
        a.tour.frames.clear();
        (stop.act)(a, ctx);
        return;
    }
    if let (Some(l), Some(c)) = (last, frame.info().cpu_usage) {
        a.tour.frames.push((l.elapsed().as_secs_f32() * 1000.0, c * 1000.0));
    }
    let settled = a.pics.idle() || stop.wait < 0.5;
    if now - a.tour.since < stop.wait || !settled && now - a.tour.since < stop.wait + 6.0 {
        return;
    }
    if a.tour.asked {
        return;
    }
    a.tour.asked = true;
    let dir = std::env::var("MOODEX_TOUR").unwrap_or_else(|_| ".".into());
    let file = format!("{dir}/{:02}-{}.png", a.tour.at, stop.name);
    let mut cpu: Vec<f32> = a.tour.frames.iter().map(|f| f.1).collect();
    cpu.sort_by(f32::total_cmp);
    let pick =
        |k: f32| cpu.get(((cpu.len() as f32 * k) as usize).min(cpu.len().saturating_sub(1))).copied().unwrap_or(0.0);
    let secs = now - a.tour.since;
    let _ = writeln!(
        a.tour.log,
        "{:<16} {:>4} frames in {secs:>5.1}s  work per frame: middle {:>5.2} ms, slow 5% {:>5.2} ms, worst {:>5.2} ms",
        stop.name,
        cpu.len(),
        pick(0.5),
        pick(0.95),
        pick(1.0)
    );
    if stop.name == "idle" {
        let _ = writeln!(a.tour.log, "frames in the last seconds of rest: {}", a.tour.rest);
    }
    let _ = std::fs::write(format!("{dir}/times.txt"), &a.tour.log);
    let eng = a.eng.clone();
    ctx.request_screenshot(move |img| {
        // Move on only once the picture is taken; saving it happens on another thread.
        let [w, h] = [img.width() as u32, img.height() as u32];
        std::thread::spawn(move || {
            let px: Vec<u8> = img.pixels.iter().flat_map(|c| [c.r(), c.g(), c.b()]).collect();
            if let Some(i) = image::RgbImage::from_raw(w, h, px) {
                let _ = i.save(file);
            }
        });
        eng.post(|a, _| {
            a.tour.at += 1;
            a.tour.begun = false;
        });
    });
    ctx.request_repaint();
}
