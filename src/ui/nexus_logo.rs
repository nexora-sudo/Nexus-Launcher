use dioxus::prelude::*;

/// Pure Blue/Cyan geometric Nexus infinity emblem — strictly ZERO purple/violet.
#[component]
pub fn NexusLogo(#[props(default = 38)] size: u32) -> Element {
    let sz = size.to_string();
    rsx! {
        svg {
            width: "{sz}",
            height: "{sz}",
            view_box: "0 0 48 48",
            fill: "none",
            xmlns: "http://www.w3.org/2000/svg",
            "aria-hidden": "true",
            defs {
                linearGradient {
                    id: "nexusGlassTile",
                    x1: "4",
                    y1: "4",
                    x2: "44",
                    y2: "44",
                    gradient_units: "userSpaceOnUse",
                    stop { offset: "0%", stop_color: "#0A274A" }
                    stop { offset: "100%", stop_color: "#0E447F" }
                }
                linearGradient {
                    id: "nexusBlueRibbon",
                    x1: "8",
                    y1: "24",
                    x2: "40",
                    y2: "24",
                    gradient_units: "userSpaceOnUse",
                    stop { offset: "0%", stop_color: "#38BDF8" }
                    stop { offset: "52%", stop_color: "#0EA5E9" }
                    stop { offset: "100%", stop_color: "#1D7BFF" }
                }
            }
            rect {
                x: "2",
                y: "2",
                width: "44",
                height: "44",
                rx: "13",
                fill: "url(#nexusGlassTile)",
                stroke: "rgba(147, 212, 255, 0.36)",
                stroke_width: "1.4",
            }
            path {
                d: "M15.2 17.5C11.7 17.5 9.2 20.3 9.2 24C9.2 27.7 11.7 30.5 15.2 30.5C18.6 30.5 21.1 27.8 24 24C26.9 20.2 29.4 17.5 32.8 17.5C36.3 17.5 38.8 20.3 38.8 24C38.8 27.7 36.3 30.5 32.8 30.5C29.4 30.5 26.9 27.8 24 24C21.1 20.2 18.6 17.5 15.2 17.5Z",
                stroke: "url(#nexusBlueRibbon)",
                stroke_width: "4.4",
                stroke_linecap: "round",
                stroke_linejoin: "round",
            }
            path {
                d: "M15.2 17.5C18.6 17.5 21.1 20.2 24 24",
                stroke: "#BAE6FD",
                stroke_width: "1.5",
                stroke_linecap: "round",
                opacity: "0.78",
            }
        }
    }
}
