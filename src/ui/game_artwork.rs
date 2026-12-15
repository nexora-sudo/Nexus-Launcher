use crate::format::{asset_card_url, asset_file_url, asset_thumb_url, initials_from_title};
use crate::models::Game;
use dioxus::prelude::*;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtworkVariant {
    Cover,
    Hero,
    Header,
    Thumb,
}

#[component]
pub fn GameArtwork(
    game: Arc<Game>,
    variant: ArtworkVariant,
    #[props(default = String::new())] class: String,
) -> Element {
    let preferred_path = match variant {
        ArtworkVariant::Hero => game
            .hero_path
            .as_deref()
            .or(game.header_path.as_deref())
            .or(game.cover_path.as_deref()),
        ArtworkVariant::Header => game
            .header_path
            .as_deref()
            .or(game.hero_path.as_deref())
            .or(game.cover_path.as_deref()),
        ArtworkVariant::Cover | ArtworkVariant::Thumb => game
            .cover_path
            .as_deref()
            .or(game.header_path.as_deref())
            .or(game.hero_path.as_deref()),
    };

    let cache_bust = format!(
        "{}x{}-{}",
        game.cover_width.unwrap_or(0),
        game.cover_height.unwrap_or(0),
        if game.manual_cover { "m" } else { "a" }
    );

    let mut failed_src = use_signal(|| Option::<String>::None);
    let url = preferred_path.map(|p| match variant {
        ArtworkVariant::Thumb => asset_thumb_url(p, &cache_bust),
        ArtworkVariant::Cover => asset_card_url(p, &cache_bust),
        ArtworkVariant::Hero | ArtworkVariant::Header => asset_file_url(p, &cache_bust),
    });

    if let Some(src) = url {
        let is_errored = failed_src.read().as_deref() == Some(src.as_str());
        if !is_errored {
            let src_err = src.clone();
            let loading_mode = if variant == ArtworkVariant::Hero {
                "eager"
            } else {
                "lazy"
            };
            return rsx! {
                img {
                    src: "{src}",
                    alt: "{game.title}",
                    class: "artwork-img {class}",
                    draggable: "false",
                    loading: "{loading_mode}",
                    decoding: "async",
                    onerror: move |_| failed_src.set(Some(src_err.clone())),
                }
            };
        }
    }

    let initials = initials_from_title(&game.title);

    if variant == ArtworkVariant::Hero {
        return rsx! {
            div { class: "artwork-fallback artwork-hero-stage {class}",
                div { class: "artwork-hero-crest",
                    if let Some(ref icon_url) = game.icon_data_url {
                        img {
                            src: "{icon_url}",
                            alt: "",
                            class: "artwork-exe-icon hero-lg",
                            draggable: "false",
                        }
                    } else {
                        div { class: "artwork-monogram hero-lg", "{initials}" }
                    }
                }
            }
        };
    }

    let compact_cls = if variant == ArtworkVariant::Thumb {
        "compact"
    } else {
        ""
    };

    rsx! {
        div { class: "artwork-fallback artwork-elegant-fallback {class}",
            div { class: "artwork-fallback-frame",
                if let Some(ref icon_url) = game.icon_data_url {
                    img {
                        src: "{icon_url}",
                        alt: "",
                        class: "artwork-exe-icon {compact_cls}",
                        draggable: "false",
                    }
                } else {
                    div { class: "artwork-monogram", "{initials}" }
                }
            }
        }
    }
}
