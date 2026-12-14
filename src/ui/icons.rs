use dioxus::prelude::*;

/// Pure-Rust crisp 24x24 stroke SVG icon system (consistent 2px geometry, zero JS libraries).
#[component]
pub fn Icon(
    name: &'static str,
    #[props(default = 16)] size: u32,
    #[props(default = String::new())] class: String,
    #[props(default = String::from("none"))] fill: String,
    #[props(default = String::from("currentColor"))] color: String,
    #[props(default = 2.0)] stroke_width: f32,
) -> Element {
    let sz = size.to_string();
    let sw = format!("{:.1}", stroke_width);
    rsx! {
        svg {
            width: "{sz}",
            height: "{sz}",
            view_box: "0 0 24 24",
            fill: "{fill}",
            stroke: "{color}",
            stroke_width: "{sw}",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            class: "{class}",
            "aria-hidden": "true",
            match name {
                "home" => rsx! {
                    path { d: "M15 21v-8a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v8" }
                    path { d: "M3 10a2 2 0 0 1 .709-1.528l7-5.999a2 2 0 0 1 2.582 0l7 5.999A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" }
                },
                "grid" => rsx! {
                    rect { width: "7", height: "7", x: "3", y: "3", rx: "1" }
                    rect { width: "7", height: "7", x: "14", y: "3", rx: "1" }
                    rect { width: "7", height: "7", x: "14", y: "14", rx: "1" }
                    rect { width: "7", height: "7", x: "3", y: "14", rx: "1" }
                },
                "list" => rsx! {
                    path { d: "M3 12h.01" }
                    path { d: "M3 18h.01" }
                    path { d: "M3 6h.01" }
                    path { d: "M8 12h13" }
                    path { d: "M8 18h13" }
                    path { d: "M8 6h13" }
                },
                "download" => rsx! {
                    path { d: "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" }
                    polyline { points: "7 10 12 15 17 10" }
                    line { x1: "12", x2: "12", y1: "15", y2: "3" }
                },
                "star" => rsx! {
                    polygon { points: "12 2 15.09 8.26 22 9.27 17 14.14 18.18 21.02 12 17.77 5.82 21.02 7 14.14 2 9.27 8.91 8.26 12 2" }
                },
                "hard-drive" => rsx! {
                    line { x1: "22", x2: "2", y1: "12", y2: "12" }
                    path { d: "M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z" }
                    line { x1: "6", x2: "6.01", y1: "16", y2: "16" }
                    line { x1: "10", x2: "10.01", y1: "16", y2: "16" }
                },
                "refresh" => rsx! {
                    path { d: "M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8" }
                    path { d: "M21 3v5h-5" }
                    path { d: "M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16" }
                    path { d: "M8 16H3v5" }
                },
                "settings" => rsx! {
                    path { d: "M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z" }
                    circle { cx: "12", cy: "12", r: "3" }
                },
                "search" => rsx! {
                    circle { cx: "11", cy: "11", r: "8" }
                    path { d: "m21 21-4.3-4.3" }
                },
                "plus" => rsx! {
                    path { d: "M5 12h14" }
                    path { d: "M12 5v14" }
                },
                "x" => rsx! {
                    path { d: "M18 6 6 18" }
                    path { d: "m6 6 12 12" }
                },
                "minus" => rsx! {
                    path { d: "M5 12h14" }
                },
                "square" => rsx! {
                    rect { width: "18", height: "18", x: "3", y: "3", rx: "2" }
                },
                "copy" => rsx! {
                    rect { width: "14", height: "14", x: "8", y: "8", rx: "2", ry: "2" }
                    path { d: "M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2" }
                },
                "sun" => rsx! {
                    circle { cx: "12", cy: "12", r: "4" }
                    path { d: "M12 2v2" }
                    path { d: "M12 20v2" }
                    path { d: "m4.93 4.93 1.41 1.41" }
                    path { d: "m17.66 17.66 1.41 1.41" }
                    path { d: "M2 12h2" }
                    path { d: "M20 12h2" }
                    path { d: "m6.34 17.66-1.41 1.41" }
                    path { d: "m19.07 4.93-1.41 1.41" }
                },
                "moon" => rsx! {
                    path { d: "M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z" }
                },
                "monitor" => rsx! {
                    rect { width: "20", height: "14", x: "2", y: "3", rx: "2" }
                    line { x1: "8", x2: "16", y1: "21", y2: "21" }
                    line { x1: "12", x2: "12", y1: "17", y2: "21" }
                },
                "activity" => rsx! {
                    path { d: "M22 12h-2.48a2 2 0 0 0-1.93 1.46l-2.35 8.36a.25.25 0 0 1-.48 0L9.24 2.18a.25.25 0 0 0-.48 0l-2.35 8.36A2 2 0 0 1 4.49 12H2" }
                },
                "play" => rsx! {
                    polygon { points: "6 3 20 12 6 21 6 3" }
                },
                "clock" => rsx! {
                    circle { cx: "12", cy: "12", r: "10" }
                    polyline { points: "12 6 12 12 16 14" }
                },
                "arrow-right" => rsx! {
                    path { d: "M5 12h14" }
                    path { d: "m12 5 7 7-7 7" }
                },
                "gamepad" => rsx! {
                    line { x1: "6", x2: "10", y1: "11", y2: "11" }
                    line { x1: "8", x2: "8", y1: "9", y2: "13" }
                    line { x1: "15", x2: "15.01", y1: "12", y2: "12" }
                    line { x1: "18", x2: "18.01", y1: "10", y2: "10" }
                    path { d: "M17.32 5H6.68a4 4 0 0 0-3.978 3.59c-.006.052-.01.101-.017.152C2.604 9.416 2 14.456 2 16a3 3 0 0 0 3 3c1 0 1.5-.5 2-1l1.414-1.414A2 2 0 0 1 9.828 16h4.344a2 2 0 0 1 1.414.586L17 18c.5.5 1 1 2 1a3 3 0 0 0 3-3c0-1.545-.604-6.584-.685-7.258-.007-.05-.011-.1-.017-.151A4 4 0 0 0 17.32 5z" }
                },
                "radar" => rsx! {
                    path { d: "M19.07 4.93A10 10 0 0 0 6.99 3.34" }
                    path { d: "M4 6h.01" }
                    path { d: "M2.29 9.62A10 10 0 1 0 21.31 8.35" }
                    path { d: "M16.24 7.76A6 6 0 1 0 8.23 16.67" }
                    path { d: "M12 18h.01" }
                    path { d: "M17.99 11.66A6 6 0 0 1 15.77 16.67" }
                    circle { cx: "12", cy: "12", r: "2" }
                    path { d: "m13.41 10.59 5.66-5.66" }
                },
                "folder-search" => rsx! {
                    path { d: "M10.7 20H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H20a2 2 0 0 1 2 2v4.1" }
                    path { d: "m21 21-1.9-1.9" }
                    circle { cx: "17", cy: "17", r: "3" }
                },
                "folder-open" => rsx! {
                    path { d: "m6 14 1.5-2.9A2 2 0 0 1 9.24 10H20a2 2 0 0 1 1.94 2.5l-1.54 6a2 2 0 0 1-1.95 1.5H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H18a2 2 0 0 1 2 2v2" }
                },
                "folder-plus" => rsx! {
                    path { d: "M12 10v6" }
                    path { d: "M9 13h6" }
                    path { d: "M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z" }
                },
                "more" => rsx! {
                    circle { cx: "12", cy: "12", r: "1" }
                    circle { cx: "19", cy: "12", r: "1" }
                    circle { cx: "5", cy: "12", r: "1" }
                },
                "pencil" => rsx! {
                    path { d: "M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z" }
                },
                "trash" => rsx! {
                    path { d: "M3 6h18" }
                    path { d: "M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6" }
                    path { d: "M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2" }
                },
                "globe" => rsx! {
                    circle { cx: "12", cy: "12", r: "10" }
                    path { d: "M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20" }
                    path { d: "M2 12h20" }
                },
                "image" => rsx! {
                    rect { width: "18", height: "18", x: "3", y: "3", rx: "2", ry: "2" }
                    circle { cx: "9", cy: "9", r: "2" }
                    path { d: "m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21" }
                },
                "rotate-ccw" => rsx! {
                    path { d: "M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8" }
                    path { d: "M3 3v5h5" }
                },
                "undo" => rsx! {
                    path { d: "M9 14 4 9l5-5" }
                    path { d: "M4 9h10.5a5.5 5.5 0 0 1 5.5 5.5a5.5 5.5 0 0 1-5.5 5.5H11" }
                },
                "save" => rsx! {
                    path { d: "M15.2 3a2 2 0 0 1 1.4.6l3.8 3.8a2 2 0 0 1 .6 1.4V19a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z" }
                    path { d: "M17 21v-7a1 1 0 0 0-1-1H8a1 1 0 0 0-1 1v7" }
                    path { d: "M7 3v4a1 1 0 0 0 1 1h7" }
                },
                "sliders" => rsx! {
                    line { x1: "21", x2: "14", y1: "4", y2: "4" }
                    line { x1: "10", x2: "3", y1: "4", y2: "4" }
                    line { x1: "21", x2: "12", y1: "12", y2: "12" }
                    line { x1: "8", x2: "3", y1: "12", y2: "12" }
                    line { x1: "21", x2: "16", y1: "20", y2: "20" }
                    line { x1: "12", x2: "3", y1: "20", y2: "20" }
                    line { x1: "14", x2: "14", y1: "2", y2: "6" }
                    line { x1: "8", x2: "8", y1: "10", y2: "14" }
                    line { x1: "16", x2: "16", y1: "18", y2: "22" }
                },
                "palette" => rsx! {
                    circle { cx: "13.5", cy: "6.5", r: ".5", fill: "currentColor" }
                    circle { cx: "17.5", cy: "10.5", r: ".5", fill: "currentColor" }
                    circle { cx: "8.5", cy: "7.5", r: ".5", fill: "currentColor" }
                    circle { cx: "6.5", cy: "12.5", r: ".5", fill: "currentColor" }
                    path { d: "M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.926 0 1.648-.746 1.648-1.688 0-.437-.18-.835-.437-1.125-.29-.289-.438-.652-.438-1.125a1.64 1.64 0 0 1 1.668-1.668h1.996c3.051 0 5.555-2.503 5.555-5.554C21.965 6.012 17.461 2 12 2z" }
                },
                "info" => rsx! {
                    circle { cx: "12", cy: "12", r: "10" }
                    path { d: "M12 16v-4" }
                    path { d: "M12 8h.01" }
                },
                "key" => rsx! {
                    path { d: "M2.586 17.414A2 2 0 0 0 2 18.828V21a1 1 0 0 0 1 1h3a1 1 0 0 0 1-1v-1a1 1 0 0 1 1-1h1a1 1 0 0 0 1-1v-1a1 1 0 0 1 1-1h.172a2 2 0 0 0 1.414-.586l.814-.814a6.5 6.5 0 1 0-4-4z" }
                    circle { cx: "16.5", cy: "7.5", r: ".5", fill: "currentColor" }
                },
                "check" => rsx! {
                    path { d: "M20 6 9 17l-5-5" }
                },
                "external-link" => rsx! {
                    path { d: "M15 3h6v6" }
                    path { d: "M10 14 21 3" }
                    path { d: "M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6" }
                },
                "sparkles" => rsx! {
                    path { d: "M9.937 15.5A2 2 0 0 0 8.5 14.063l-6.135-1.582a.5.5 0 0 1 0-.962L8.5 9.936A2 2 0 0 0 9.937 8.5l1.582-6.135a.5.5 0 0 1 .963 0L14.063 8.5A2 2 0 0 0 15.5 9.937l6.135 1.581a.5.5 0 0 1 0 .964L15.5 14.063a2 2 0 0 0-1.437 1.437l-1.582 6.135a.5.5 0 0 1-.963 0z" }
                },
                "flask" => rsx! {
                    path { d: "M10 2v7.527a2 2 0 0 1-.211.896L4.72 20.55a1 1 0 0 0 .9 1.45h12.76a1 1 0 0 0 .9-1.45l-5.069-10.127A2 2 0 0 1 14 9.527V2" }
                    path { d: "M8.5 2h7" }
                    path { d: "M7 16h10" }
                },
                _ => rsx! {
                    circle { cx: "12", cy: "12", r: "8" }
                },
            }
        }
    }
}
