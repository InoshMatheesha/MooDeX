// words.rs - Labels for statuses, dates, durations and sort orders.

use moodex_core::{LaunchTarget, SessionSource, SortOrder, Status};
use time::format_description::well_known::Rfc3339;
use time::{OffsetDateTime, UtcOffset};

pub const STATUSES: [Status; 4] = Status::ALL;

pub fn status(s: Status) -> &'static str {
    match s {
        Status::Playing => "Playing",
        Status::Completed => "Completed",
        Status::Backlog => "Want to Play",
        Status::Dropped => "Stopped",
    }
}

pub fn status_icon(s: Status) -> &'static str {
    match s {
        Status::Playing => "play-circle",
        Status::Completed => "trophy",
        Status::Backlog => "heart",
        Status::Dropped => "stop-circle",
    }
}

pub const SORTS: [(SortOrder, &str); 6] = [
    (SortOrder::Title, "A to Z"),
    (SortOrder::RecentlyAdded, "Recently added"),
    (SortOrder::Playtime, "Most played"),
    (SortOrder::LastPlayed, "Last played"),
    (SortOrder::Rating, "Rating"),
    (SortOrder::ReleaseDate, "Release date"),
];

pub fn source(s: SessionSource) -> &'static str {
    match s {
        SessionSource::JobObject => "launched",
        SessionSource::Wmi => "detected",
        SessionSource::Manual => "imported estimate",
    }
}

fn local(t: OffsetDateTime) -> OffsetDateTime {
    t.to_offset(UtcOffset::current_local_offset().unwrap_or(UtcOffset::UTC))
}

pub fn now() -> OffsetDateTime {
    local(OffsetDateTime::now_utc())
}

pub fn parse(iso: &str) -> Option<OffsetDateTime> {
    OffsetDateTime::parse(iso, &Rfc3339).ok()
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

fn day(d: time::Date) -> String {
    format!("{} {} {}", d.day(), MONTHS[usize::from(u8::from(d.month())) - 1], d.year())
}

// "4 Dec 2026" from a full timestamp or a plain date.
pub fn date(iso: Option<&str>) -> String {
    let Some(iso) = iso else { return "Never".into() };
    if let Some(t) = parse(iso) {
        return day(local(t).date());
    }
    crate::engine::release(Some(iso)).map_or_else(|| iso.to_string(), day)
}

pub fn date_time(t: OffsetDateTime) -> String {
    let t = local(t);
    format!("{}, {:02}:{:02}", day(t.date()), t.hour(), t.minute())
}

pub fn ago(iso: Option<&str>) -> String {
    let Some(t) = iso.and_then(parse) else { return "Never".into() };
    let days = (now().date() - local(t).date()).whole_days();
    let many = |n: i64, unit: &str| format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" });
    match days {
        ..=0 => "Today".into(),
        1 => "Yesterday".into(),
        2..=29 => many(days, "day"),
        30..=359 => many(days / 30, "month"),
        _ => many((days / 365).max(1), "year"),
    }
}

// Elapsed time since a moment, as h:mm:ss.
pub fn clock(iso: Option<&str>) -> String {
    let s = iso.and_then(parse).map_or(0, |t| (OffsetDateTime::now_utc() - t).whole_seconds().max(0));
    format!("{}:{:02}:{:02}", s / 3600, s % 3600 / 60, s % 60)
}

pub fn minutes(m: f64) -> String {
    let t = if m.is_finite() && m > 0.0 { m.round() as u64 } else { 0 };
    match (t / 60, t % 60) {
        (0, m) => format!("{m}m"),
        (h, 0) => format!("{h}h"),
        (h, m) => format!("{h}h {m}m"),
    }
}

// 2139 becomes "2,139".
pub fn number(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub fn count(n: usize, one: &str) -> String {
    format!("{} {one}{}", number(n as u64), if n == 1 { "" } else { "s" })
}

pub fn greeting() -> &'static str {
    match now().hour() {
        0..=4 => "Late-night session?",
        5..=11 => "Good morning.",
        12..=17 => "Good afternoon.",
        18..=21 => "Good evening.",
        _ => "Gaming late tonight?",
    }
}

pub fn initials(title: &str) -> String {
    let s: String = title.split_whitespace().take(2).filter_map(|w| w.chars().next()).collect();
    if s.is_empty() {
        "?".into()
    } else {
        s.to_uppercase()
    }
}

pub fn launch(l: &LaunchTarget) -> String {
    match l {
        LaunchTarget::Exe { path, args, .. } if args.is_empty() => path.to_string(),
        LaunchTarget::Exe { path, args, .. } => format!("{path} {}", args.join(" ")),
        LaunchTarget::Uri { uri } => uri.clone(),
        LaunchTarget::Shortcut { path } => path.to_string(),
    }
}

// Split on spaces, keeping "quoted parts" together.
pub fn split_args(s: &str) -> Vec<String> {
    let (mut out, mut cur, mut quoted, mut any) = (vec![], String::new(), false, false);
    for c in s.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                any = true;
            }
            c if c.is_whitespace() && !quoted => {
                if any || !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                any = false;
            }
            c => cur.push(c),
        }
    }
    if any || !cur.is_empty() {
        out.push(cur);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_read_naturally() {
        assert_eq!(minutes(0.0), "0m");
        assert_eq!(minutes(357.0), "5h 57m");
        assert_eq!(minutes(120.0), "2h");
        assert_eq!(number(2139), "2,139");
        assert_eq!(number(12), "12");
        assert_eq!(count(1, "game"), "1 game");
        assert_eq!(date(Some("2018-10-26")), "26 Oct 2018");
        assert_eq!(date(None), "Never");
        assert_eq!(ago(None), "Never");
        assert_eq!(initials("Red Dead Redemption 2"), "RD");
        assert_eq!(initials(""), "?");
    }

    #[test]
    fn arguments_keep_quoted_parts() {
        assert_eq!(split_args(r#"-w "C:\My Games\x" -v"#), ["-w", r"C:\My Games\x", "-v"]);
        assert_eq!(split_args("  "), Vec::<String>::new());
        assert_eq!(split_args(r#""""#), [""]);
    }
}
