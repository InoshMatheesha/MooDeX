// icons.rs - Line icons shared with the original app, as 24 x 24 path data ("|" separates strokes).

pub fn paths(name: &str) -> &'static str {
    match name {
        "dash" => "M4 13h6V4H4z|M14 20h6v-9h-6z|M14 4h6v4h-6z|M4 20h6v-3H4z",
        "lib" => "M4 5h4v15H4z|M10 5h4v15h-4z|M16.5 5.5l3.8 1-3.8 14.4-3.8-1z",
        "pc" => "M3 5h18v11H3z|M8 20h8|M12 16v4",
        "discover" => "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z|M15.5 8.5l-2 5-5 2 2-5z",
        "settings" => "M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z|M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z",
        "search" => "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14z|M20 20l-4-4",
        "plus" => "M12 5v14|M5 12h14",
        "play" => "M7 4.5v15l12-7.5z",
        "close" => "M6 6l12 12|M18 6L6 18",
        "trash" => "M4 7h16|M10 11v6|M14 11v6|M6 7l1 13h10l1-13|M9 7V4h6v3",
        "folder" => "M3 6.5A1.5 1.5 0 0 1 4.5 5H9l2 2h8.5A1.5 1.5 0 0 1 21 8.5v9a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 17.5z",
        "crown" => "M3 8l4 4 5-7 5 7 4-4-2 11H5z",
        "image" => "M4 5h16v14H4z|M4 15l4-4 5 5|M14 13l2-2 4 4|M15.5 8.5h.01",
        "link" => "M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1|M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1",
        "merge" => "M7 4v6a5 5 0 0 0 5 5h5|M17 4v16|M14 12l3 3-3 3",
        "download" => "M12 4v11|M7.5 10.5 12 15l4.5-4.5|M5 20h14",
        "upload" => "M12 20V9|M7.5 13.5 12 9l4.5 4.5|M5 4h14",
        "refresh" => "M20 11a8 8 0 1 0-2.3 5.7|M20 4v7h-7",
        "play-circle" => "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z|M10 8.5v7l5.5-3.5z",
        "trophy" => "M8 4h8v5a4 4 0 0 1-8 0z|M8 6H5v1a3 3 0 0 0 3 3|M16 6h3v1a3 3 0 0 1-3 3|M12 13v4|M8.5 20h7|M10 17h4",
        "heart" => "M12 20s-7-4.4-7-10a4 4 0 0 1 7-2.6A4 4 0 0 1 19 10c0 5.6-7 10-7 10z",
        "stop-circle" => "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z|M9.5 9.5h5v5h-5z",
        "gamepad" => "M7 8h10a4 4 0 0 1 4 4v1a3 3 0 0 1-5.4 1.8L14.5 14h-5l-1.1 1.8A3 3 0 0 1 3 13v-1a4 4 0 0 1 4-4z|M8 10.5v3|M6.5 12h3|M15.5 11.5h.01|M17.5 12.5h.01",
        "clock" => "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z|M12 7.5V12l3 2",
        "pencil" => "M4 20h4L19 9l-4-4L4 16z|M13.5 6.5l4 4",
        "up-right" => "M7 17L17 7|M8 7h9v9",
        "tag" => "M3 12V4h8l10 10-8 8z|M7.5 7.5h.01",
        "globe" => "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z|M3 12h18|M12 3c2.5 2.7 3.6 5.8 3.6 9s-1.1 6.3-3.6 9c-2.5-2.7-3.6-5.8-3.6-9S9.5 5.7 12 3z",
        "flag" => "M5 21V4|M5 4h11l-2 4 2 4H5",
        "star-circle" => "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z|M12 7.5l1.3 2.7 3 .4-2.2 2.1.5 3-2.6-1.4-2.6 1.4.5-3-2.2-2.1 3-.4z",
        "palette" => "M12 3a9 9 0 0 0 0 18c1.1 0 1.8-.8 1.8-1.8 0-.5-.2-.9-.5-1.2-.3-.3-.5-.7-.5-1.2 0-1 .8-1.8 1.8-1.8H16a5 5 0 0 0 5-5c0-3.9-4-7-9-7z|M7.5 11.5h.01|M10 7.5h.01|M14.5 7.5h.01|M17 11h.01",
        "sliders" => "M4 7h10|M18 7h2|M16 5v4|M4 17h4|M12 17h8|M10 15v4",
        "database" => "M12 4c4.4 0 8 1.3 8 3s-3.6 3-8 3-8-1.3-8-3 3.6-3 8-3z|M4 7v10c0 1.7 3.6 3 8 3s8-1.3 8-3V7|M4 12c0 1.7 3.6 3 8 3s8-1.3 8-3",
        "pulse" => "M3 12h4l2.5-6 5 12 2.5-6h4",
        "check" => "M5 12.5l4.5 4.5L19 7.5",
        "min" => "M5 12h14",
        "max" => "M5 5h14v14H5z",
        "restore" => "M8 8h11v11H8z|M5 15V5h10",
        "down" => "M6 9l6 6 6-6",
        "right" => "M9 6l6 6-6 6",
        "star" => "M12 3.6l2.6 5.3 5.8.8-4.2 4.1 1 5.8-5.2-2.7-5.2 2.7 1-5.8-4.2-4.1 5.8-.8z",
        "info" => "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z|M12 11v5|M12 8h.01",
        _ => "",
    }
}

// Shapes drawn solid rather than as outlines.
pub fn solid(name: &str) -> bool {
    matches!(name, "play" | "star" | "crown")
}

pub fn svg(name: &str) -> Option<String> {
    let d = paths(name);
    if d.is_empty() {
        return None;
    }
    let fill = if solid(name) { "#fff" } else { "none" };
    let body: String = d.split('|').map(|p| format!("<path d=\"{p}\"/>")).collect();
    Some(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"{fill}\" stroke=\"#fff\" \
         stroke-width=\"1.7\" stroke-linecap=\"round\" stroke-linejoin=\"round\">{body}</svg>"
    ))
}
