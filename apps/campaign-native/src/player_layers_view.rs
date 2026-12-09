//! Read-only player directory and presentation-layer rendering. This module
//! owns only allowlisted public wire values (never campaign IDs/selectors) and
//! never loads an image from its URL. The worker supplies bounded validated
//! public pixels; unavailable or unsupported images use explicit placeholders.

use crate::player_link_editor::Summary;
use crate::public_card_images::{ImageSlot, PublicCardImages};
use rune::{El, ScrollSpec, TextStyle, col, color::hex, el, row, text};
use serde::{Deserialize, Deserializer, Serialize, de};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum DirectoryKind {
    Characters,
    Locations,
    Factions,
}

impl DirectoryKind {
    fn title(self) -> &'static str {
        match self {
            Self::Characters => "Characters",
            Self::Locations => "Locations",
            Self::Factions => "Factions",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct DirectoryEntry {
    pub name: String,
    pub description: String,
    pub image_url: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "crate::player_link_editor::directory_summaries"
    )]
    pub links: Vec<Summary>,
}

/// Only explicitly public cards can occupy a spotlight. A base
/// map, inventory, nested composition or directory is not accepted here.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(crate) enum Spotlight {
    Image {
        image_url: String,
        width: u32,
        height: u32,
    },
    Npc {
        name: String,
        description: String,
        portrait_url: Option<String>,
    },
    Location {
        name: String,
        description: String,
        image_url: Option<String>,
    },
    Faction {
        name: String,
        description: String,
        image_url: Option<String>,
    },
    Item {
        #[serde(deserialize_with = "crate::public_card_editor::title")]
        title: String,
        #[serde(deserialize_with = "crate::public_card_editor::description")]
        description: String,
    },
    Thread {
        #[serde(deserialize_with = "crate::public_card_editor::title")]
        title: String,
        #[serde(deserialize_with = "crate::public_card_editor::description")]
        description: String,
    },
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum PresencePlacement {
    Bottom,
    Left,
    Right,
}

/// Reject an unexpected label rather than treating arbitrary text on an
/// anonymous silhouette as safe. This matches the fixed backend wire label.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub(crate) enum UnknownLabel {
    Unknown,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(
    tag = "identity",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(crate) enum PresenceEntry {
    Unknown {
        label: UnknownLabel,
        speaking: bool,
    },
    Public {
        name: String,
        portrait_url: Option<String>,
        speaking: bool,
    },
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Presence {
    pub placement: PresencePlacement,
    #[serde(deserialize_with = "presence_entries")]
    pub entries: Vec<PresenceEntry>,
}

fn presence_entries<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<PresenceEntry>, D::Error> {
    let entries = Vec::<PresenceEntry>::deserialize(d)?;
    if entries.is_empty() || entries.len() > 16 {
        return Err(de::Error::custom(
            "Active presence must contain 1–16 entries.",
        ));
    }
    Ok(entries)
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub(crate) enum AvailableView {
    Inventory,
    Maps,
    Characters,
    Factions,
    Locations,
    Scenes,
}

impl AvailableView {
    fn label(self) -> &'static str {
        match self {
            Self::Inventory => "Inventory",
            Self::Maps => "Maps",
            Self::Characters => "Characters",
            Self::Factions => "Factions",
            Self::Locations => "Locations",
            Self::Scenes => "Scenes",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ViewHint {
    pub views: Vec<AvailableView>,
    pub current: Option<AvailableView>,
}

impl<'de> Deserialize<'de> for ViewHint {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Wire {
            views: Vec<AvailableView>,
            current: Option<AvailableView>,
        }
        let wire = Wire::deserialize(d)?;
        let mut seen = std::collections::HashSet::new();
        if wire.views.is_empty()
            || wire.views.len() > 6
            || !wire.views.iter().all(|v| seen.insert(v))
            || wire.current.is_some_and(|v| !wire.views.contains(&v))
        {
            return Err(de::Error::custom("Invalid public available-views hint."));
        }
        Ok(Self {
            views: wire.views,
            current: wire.current,
        })
    }
}

/// The caller supplies its closed *non-composition* base-frame enum as B.
/// This module introduces no generic Value, selectors or GM record lookup.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Composition<B> {
    pub base: B,
    pub spotlight: Option<Spotlight>,
    pub presence: Option<Presence>,
    pub hint: Option<ViewHint>,
    #[serde(default)]
    pub viewport: Option<crate::presenter_tabs::Viewport>,
}

fn tint(code: &str) -> rune::Color {
    hex(code).expect("static player color")
}

fn title(label: &str, size: f32) -> El {
    text(label)
        .font(TextStyle::new(size, 600.0))
        .color(tint("#f2e5cd"))
        .wrap()
}

fn body(label: impl Into<String>, size: f32) -> El {
    text(label)
        .font(TextStyle::new(size, 400.0))
        .color(tint("#e5ebe9"))
        .wrap()
}

fn muted(label: &str, size: f32) -> El {
    text(label)
        .font(TextStyle::new(size, 400.0))
        .color(tint("#a9b9bd"))
        .wrap()
}

fn image_placeholder(label: &str, full: bool) -> El {
    col()
        .w_full()
        .min_w(0.0)
        .min_h(if full { 44.0 } else { 26.0 })
        .padding(6.0)
        .center()
        .radius(6.0)
        .fill(tint("#33434b"))
        .child(muted(label, if full { 12.0 } else { 10.0 }))
}

pub(crate) fn card_image(images: &PublicCardImages, slot: ImageSlot, key: &str, full: bool) -> El {
    let Some(pixels) = images.get(slot) else {
        return image_placeholder("Image preview unavailable", full)
            .key(format!("{key}-placeholder"));
    };
    let (w, h) = pixels.size();
    let max_w = if full { 180.0 } else { 96.0 };
    let max_h = if full { 100.0 } else { 60.0 };
    let scale = (max_w / w as f32).min(max_h / h as f32);
    col().w_full().center().child(
        el().key(key)
            .size(w as f32 * scale, h as f32 * scale)
            .pixels(pixels),
    )
}

pub(crate) fn directory_view(
    kind: DirectoryKind,
    entries: &[DirectoryEntry],
    images: &PublicCardImages,
    key: &str,
    full: bool,
) -> El {
    let mut list = col()
        .key(format!("{key}-directory-list"))
        .w_full()
        .min_w(0.0)
        .min_h(0.0)
        .gap(8.0);
    if entries.is_empty() {
        list = list.child(muted("No known entries.", if full { 16.0 } else { 12.0 }));
    }
    // The backend owns membership. We render its ordering, never infer or
    // fetch additional records. Bound mounted nodes, indicate skipped content.
    const MAX_MOUNTED: usize = 256;
    for (index, entry) in entries.iter().take(MAX_MOUNTED).enumerate() {
        let mut card = col()
            .key(format!("{key}-entry-{index}"))
            .w_full()
            .min_w(0.0)
            .padding(10.0)
            .gap(4.0)
            .radius(8.0)
            .fill(tint("#26363e"))
            .child(title(&entry.name, if full { 18.0 } else { 14.0 }));
        if entry.image_url.is_some() {
            card = card.child(card_image(
                images,
                ImageSlot::Directory(index),
                &format!("{key}-directory-image-{index}"),
                full,
            ));
        }
        if !entry.description.is_empty() {
            card = card.child(body(&entry.description, if full { 15.0 } else { 12.0 }));
        }
        if !entry.links.is_empty() {
            card = card.child(crate::player_link_editor::summary_view(
                &entry.links,
                &format!("{key}-directory-links-{index}"),
                full,
            ));
        }
        list = list.child(card);
    }
    if entries.len() > MAX_MOUNTED {
        list = list.child(body(
            format!(
                "{} additional known entries not displayed.",
                entries.len() - MAX_MOUNTED
            ),
            12.0,
        ));
    }
    col()
        .key(format!("{key}-directory"))
        .w_full()
        .min_w(0.0)
        .min_h(0.0)
        .padding(if full { 20.0 } else { 10.0 })
        .gap(8.0)
        .radius(10.0)
        .fill(tint("#202d34"))
        .child(title(kind.title(), if full { 26.0 } else { 17.0 }))
        .child(list)
}

fn spotlight_view(spotlight: &Spotlight, images: &PublicCardImages, key: &str, full: bool) -> El {
    if let Spotlight::Image { width, height, .. } = spotlight {
        let card = col()
            .key(format!("{key}-spotlight"))
            .w_full()
            .min_w(0.)
            .padding(8.)
            .radius(10.)
            .fill(tint("#1a2931"))
            .border(1., tint("#d9bc7d"));
        if let Some(pixels) = images
            .get(ImageSlot::Spotlight)
            .filter(|p| p.size() == (*width, *height))
        {
            return card.child(
                el().key(format!("{key}-spotlight-image"))
                    .label("Temporary projected image")
                    .role("image")
                    .w_full()
                    .min_w(0.)
                    .aspect_ratio(*width as f32 / *height as f32)
                    .max_h(if full { 300. } else { 140. })
                    .pixels_fit(pixels, rune::SurfaceFit::Fit),
            );
        }
        return card.child(image_placeholder("Image preview unavailable", full));
    }
    let (kind, name, description, has_image) = match spotlight {
        Spotlight::Npc {
            name,
            description,
            portrait_url,
        } => ("CHARACTER", name, description, portrait_url.is_some()),
        Spotlight::Location {
            name,
            description,
            image_url,
        } => ("LOCATION", name, description, image_url.is_some()),
        Spotlight::Faction {
            name,
            description,
            image_url,
        } => ("FACTION", name, description, image_url.is_some()),
        Spotlight::Item { title, description } => ("ITEM", title, description, false),
        Spotlight::Thread { title, description } => ("STORY", title, description, false),
        Spotlight::Image { .. } => unreachable!("image handled above"),
    };
    let mut card = col()
        .key(format!("{key}-spotlight"))
        .w_full()
        .min_w(0.0)
        .padding(if full { 16.0 } else { 9.0 })
        .gap(7.0)
        .radius(10.0)
        .fill(tint("#1a2931"))
        .border(1.0, tint("#d9bc7d"))
        .child(
            text(kind)
                .font(TextStyle::new(11.0, 600.0))
                .color(tint("#edcf94")),
        )
        .child(title(name, if full { 24.0 } else { 17.0 }));
    if has_image {
        card = card.child(card_image(
            images,
            ImageSlot::Spotlight,
            &format!("{key}-spotlight-image"),
            full,
        ));
    }
    if !description.is_empty() {
        card = card.child(body(description, if full { 15.0 } else { 12.0 }));
    }
    card.max_h(if full { 230.0 } else { 160.0 })
        .scroll(ScrollSpec::default())
}

fn silhouette(anonymous: bool, speaking: bool) -> El {
    let color = tint(if speaking { "#e9d8b0" } else { "#adb9b9" });
    let mut icon = col()
        .size(36.0, 38.0)
        .gap(1.0)
        .center()
        .child(el().size(14.0, 14.0).radius(7.0).fill(color))
        .child(el().size(26.0, 17.0).radius(7.0).fill(color));
    if anonymous {
        icon = icon.child(
            text("?")
                .font(TextStyle::new(17.0, 700.0))
                .color(tint("#1a2931"))
                .absolute(14.0, 10.0),
        );
    }
    icon
}

fn presence_card(
    entry: &PresenceEntry,
    images: &PublicCardImages,
    key: &str,
    index: usize,
    full: bool,
) -> El {
    let (name, speaking, unknown, has_image) = match entry {
        PresenceEntry::Unknown { speaking, .. } => ("Unknown", *speaking, true, false),
        PresenceEntry::Public {
            name,
            speaking,
            portrait_url,
        } => (name.as_str(), *speaking, false, portrait_url.is_some()),
    };
    let mut labels = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(2.0)
        .child(title(name, if full { 14.0 } else { 11.0 }));
    let portrait = images
        .get(ImageSlot::Presence(index))
        .filter(|_| !unknown && has_image);
    if has_image && portrait.is_none() {
        labels = labels.child(muted("Portrait unavailable", 10.0));
    }
    labels = labels.child(
        text(if speaking { "●  Speaking" } else { "Present" })
            .font(TextStyle::new(10.0, if speaking { 700.0 } else { 400.0 }))
            .color(tint(if speaking { "#f6e2b3" } else { "#a9b9bd" }))
            .wrap(),
    );
    row()
        .key(format!("{key}-presence-{index}"))
        .w(if full { 140.0 } else { 110.0 })
        .min_w(0.0)
        .padding(5.0)
        .gap(4.0)
        .items_center()
        .radius(6.0)
        .fill(tint(if speaking { "#36444b" } else { "#202b32" }))
        .border(
            if speaking { 2.0 } else { 1.0 },
            tint(if speaking { "#efca80" } else { "#54646a" }),
        )
        .child(if let Some(pixels) = portrait {
            let (w, h) = pixels.size();
            let scale = (36.0 / w as f32).min(38.0 / h as f32);
            el().key(format!("{key}-presence-image-{index}"))
                .size(w as f32 * scale, h as f32 * scale)
                .pixels(pixels)
                .opacity(if speaking { 1.0 } else { 0.65 })
        } else {
            silhouette(unknown, speaking).key(format!("{key}-presence-silhouette-{index}"))
        })
        .child(labels)
}

fn presence_view(presence: &Presence, images: &PublicCardImages, key: &str, full: bool) -> El {
    let bottom = presence.placement == PresencePlacement::Bottom;
    let mut strip = if bottom {
        row().w_full().flex_wrap().gap(5.0)
    } else {
        col().w(if full { 154.0 } else { 124.0 }).gap(5.0)
    };
    for (index, entry) in presence.entries.iter().enumerate() {
        strip = strip.child(presence_card(entry, images, key, index, full));
    }
    strip
        .key(format!("{key}-presence"))
        .min_h(0.0)
        .padding(6.0)
        .radius(9.0)
        .fill(tint("#17242b"))
        .border(1.0, tint("#50666d"))
        .max_h(if bottom {
            if full { 175.0 } else { 100.0 }
        } else if full {
            420.0
        } else {
            210.0
        })
        .scroll(ScrollSpec::default())
}

fn hint_view(hint: &ViewHint, key: &str, full: bool, opacity: f32) -> El {
    let mut cue = col()
        .key(format!("{key}-hint"))
        .opacity(opacity)
        .opacity_motion(rune::Anim::INSTANT)
        .transition_motion(rune::Anim::INSTANT, rune::Anim::INSTANT)
        .instant_changes()
        .instant_entrances()
        .w_full()
        .min_w(0.0)
        .gap(3.0)
        .padding(9.0)
        .radius(8.0)
        .fill(tint("#17242b"))
        .border(1.0, tint("#738486"))
        .child(muted("Available views", if full { 13.0 } else { 11.0 }));
    for view in &hint.views {
        let active = Some(*view) == hint.current;
        cue = cue.child(
            text(if active {
                format!("›  {}", view.label())
            } else {
                format!("   {}", view.label())
            })
            .key(format!("{key}-hint-{}", view.label()))
            .font(TextStyle::new(
                if full { 14.0 } else { 12.0 },
                if active { 700.0 } else { 400.0 },
            ))
            .color(tint(if active { "#f4d69b" } else { "#bcc9c9" })),
        );
    }
    cue
}

/// Render over the supplied public base view without replacing it. Presence
/// occupies a reserved edge so it does not cover the map; spotlight/hint
/// are layered over the upper-right base region. No controls or RPC hooks.
pub(crate) fn composition_view<B>(
    base: El,
    layers: &Composition<B>,
    images: &PublicCardImages,
    key: &str,
    full: bool,
    hint_opacity: f32,
) -> El {
    let mut stage = col()
        .key(format!("{key}-stage"))
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(if full { 260.0 } else { 180.0 })
        .child(base);
    let hint = layers.hint.as_ref().filter(|_| hint_opacity > 0.);
    if layers.spotlight.is_some() || hint.is_some() {
        let mut overlay = col()
            .key(format!("{key}-overlays"))
            .instant_changes()
            .transition_motion(rune::Anim::INSTANT, rune::Anim::INSTANT)
            .w_frac(if layers.spotlight.is_some() {
                0.65
            } else {
                0.42
            })
            .max_w(
                if full && matches!(layers.spotlight.as_ref(), Some(Spotlight::Image { .. })) {
                    600.0
                } else if full {
                    420.0
                } else {
                    250.0
                },
            )
            .gap(6.0)
            .pin(None, Some(8.0), Some(8.0), None);
        if let Some(spotlight) = &layers.spotlight {
            overlay = overlay.child(spotlight_view(spotlight, images, key, full));
        }
        if let Some(hint) = hint {
            overlay = overlay.child(hint_view(hint, key, full, hint_opacity.clamp(0., 1.)));
        }
        stage = stage.child(overlay);
    }
    let Some(presence) = &layers.presence else {
        return stage;
    };
    let strip = presence_view(presence, images, key, full);
    let layout = match presence.placement {
        PresencePlacement::Bottom => col()
            .w_full()
            .min_w(0.0)
            .min_h(0.0)
            .gap(5.0)
            .child(stage)
            .child(strip),
        PresencePlacement::Left => row()
            .w_full()
            .min_w(0.0)
            .min_h(0.0)
            .gap(5.0)
            .child(strip)
            .child(stage),
        PresencePlacement::Right => row()
            .w_full()
            .min_w(0.0)
            .min_h(0.0)
            .gap(5.0)
            .child(stage)
            .child(strip),
    };
    if full { layout.grow(1.0) } else { layout }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Runtime};
    use serde_json::{Value, json};

    #[derive(Clone, Debug, Deserialize, PartialEq)]
    #[serde(
        tag = "kind",
        rename_all = "camelCase",
        rename_all_fields = "camelCase",
        deny_unknown_fields
    )]
    enum Base {
        Directory {
            directory_kind: DirectoryKind,
            entries: Vec<DirectoryEntry>,
        },
    }

    fn fixture() -> Value {
        json!({
            "base":{"kind":"directory","directoryKind":"characters","entries":[
                {"name":"Guide","description":"A familiar face.","imageUrl":"data:image/png;base64,fixture"},
                {"name":"Archivist","description":"Keeps the old records.","imageUrl":null}
            ]},
            "spotlight":{"kind":"location","name":"Harbor","description":"A quiet quay.","imageUrl":null},
            "presence":{"placement":"bottom","entries":[
                {"identity":"unknown","label":"Unknown","speaking":true},
                {"identity":"public","name":"Guide","portraitUrl":"data:image/png;base64,fixture","speaking":false}
            ]},
            "hint":{"views":["maps","characters","locations"],"current":"characters"}
        })
    }

    #[test]
    fn strict_dtos_reject_private_and_nested_shapes() {
        let valid: Composition<Base> = serde_json::from_value(fixture()).unwrap();
        assert!(matches!(
            valid.presence.unwrap().entries[0],
            PresenceEntry::Unknown { speaking: true, .. }
        ));
        for (path, value) in [
            ("/presence/entries/0/label", json!("Private name")),
            ("/presence/entries/0/npcId", json!("private-id")),
            ("/presence/entries/0/portraitUrl", json!("private-url")),
            ("/presence/entries/1/privateNotes", json!("secret")),
            ("/spotlight/npcId", json!("private-id")),
            ("/spotlight/kind", json!("map")),
            ("/base/entries/0/id", json!("private-id")),
            ("/base/entries/0/gmNotes", json!("private-notes")),
            ("/base/kind", json!("composition")),
            ("/hint/views", json!(["private GM tab"])),
            ("/hint/views", json!(["maps", "maps"])),
            ("/hint/current", json!("inventory")),
            ("/hint/elapsedMs", json!(100)),
        ] {
            let mut malformed = fixture();
            let (parent, field) = path.rsplit_once('/').unwrap();
            malformed.pointer_mut(parent).unwrap()[field] = value;
            assert!(
                serde_json::from_value::<Composition<Base>>(malformed).is_err(),
                "{path}"
            );
        }
    }

    #[test]
    fn directory_relationships_are_typed_and_old_frames_decode() {
        let old: Base = serde_json::from_value(json!({
            "kind":"directory","directoryKind":"factions","entries":[
                {"name":"A","description":"","imageUrl":null}
            ]
        }))
        .unwrap();
        let Base::Directory { entries, .. } = old;
        assert!(entries[0].links.is_empty());

        let public: Base = serde_json::from_value(json!({
            "kind":"directory","directoryKind":"factions","entries":[
                {"name":"A","description":"","imageUrl":null,"links":[
                    {"kind":"ally","name":"B"},
                    {"kind":"member","name":"Guide"}
                ]}
            ]
        }))
        .unwrap();
        let Base::Directory { entries, .. } = public;
        assert_eq!(entries[0].links.len(), 2);
        assert_eq!(entries[0].links[0].name, "B");
        for canary in ["id", "role", "label", "privateNotes"] {
            let mut malformed = json!({
                "kind":"directory","directoryKind":"factions","entries":[
                    {"name":"A","description":"","imageUrl":null,"links":[
                        {"kind":"member","name":"Guide"}
                    ]}
                ]
            });
            malformed["entries"][0]["links"][0][canary] = json!("PRIVATE");
            assert!(
                serde_json::from_value::<Base>(malformed).is_err(),
                "{canary}"
            );
        }
        let wrong_kind = json!({
            "kind":"directory","directoryKind":"factions","entries":[
                {"name":"A","description":"","imageUrl":null,"links":[
                    {"kind":"mapOf","name":"Map"}
                ]}
            ]
        });
        // DirectoryEntry is shared by all three directory kinds. The actual
        // public envelope enforces the cross-field kind constraint.
        assert!(serde_json::from_value::<crate::client::PublicFrame>(wrong_kind).is_err());
    }

    fn view(state: &Composition<Base>, _: &mut Cx<Composition<Base>>) -> El {
        let Base::Directory {
            directory_kind,
            entries,
        } = &state.base;
        col()
            .w_full()
            .h_full()
            .padding(12.0)
            .fill(tint("#131b20"))
            .child(composition_view(
                directory_view(
                    *directory_kind,
                    entries,
                    &PublicCardImages::default(),
                    "fixture",
                    true,
                ),
                state,
                &PublicCardImages::default(),
                "fixture",
                true,
                1.,
            ))
    }

    #[test]
    fn real_runtime_mounts_layers_and_preserves_underlying_directory() {
        let state: Composition<Base> = serde_json::from_value(fixture()).unwrap();
        let mut runtime = Runtime::new(state, view, (900.0, 700.0), Env::new(true, 1.0));
        for _ in 0..30 {
            runtime.frame(1.0 / 60.0);
        }
        assert!(runtime.find("fixture-entry-0").is_some());
        assert!(runtime.find("fixture-spotlight").is_some());
        assert!(runtime.find("fixture-presence-0").is_some());
        assert!(runtime.find("fixture-presence-1").is_some());
        assert!(runtime.find("fixture-hint-Characters").is_some());
        let (stage_x, _) = runtime.find("fixture-stage").unwrap();
        let (presence_x, _) = runtime.find("fixture-presence").unwrap();
        // Bottom strip and stage both span the available width.
        assert!((stage_x - presence_x).abs() < 2.0);
        runtime.state.presence.as_mut().unwrap().placement = PresencePlacement::Left;
        runtime.invalidate();
        for _ in 0..30 {
            runtime.frame(1.0 / 60.0);
        }
        let (stage_x, _) = runtime.find("fixture-stage").unwrap();
        let (presence_x, _) = runtime.find("fixture-presence").unwrap();
        assert!(presence_x < stage_x);
        runtime.state.presence.as_mut().unwrap().placement = PresencePlacement::Right;
        runtime.invalidate();
        for _ in 0..30 {
            runtime.frame(1.0 / 60.0);
        }
        let (stage_x, _) = runtime.find("fixture-stage").unwrap();
        let (presence_x, _) = runtime.find("fixture-presence").unwrap();
        assert!(presence_x > stage_x);
        runtime.state.spotlight = None;
        runtime.invalidate();
        for _ in 0..30 {
            runtime.frame(1.0 / 60.0);
        }
        assert!(runtime.find("fixture-spotlight").is_none());
        assert!(runtime.find("fixture-entry-0").is_some());
        assert!(runtime.find("fixture-presence-0").is_some());
        assert!(runtime.find("fixture-hint-Characters").is_some());
    }

    #[test]
    fn faction_directory_renders_public_relationship_summary() {
        let mut value = fixture();
        value["base"]["directoryKind"] = serde_json::json!("factions");
        value["base"]["entries"][0]["links"] = serde_json::json!([
            {"kind":"ally","name":"Public Ally"}
        ]);
        let state: Composition<Base> = serde_json::from_value(value).unwrap();
        let mut runtime = Runtime::new(state, view, (900.0, 700.0), Env::new(true, 1.0));
        for _ in 0..30 {
            runtime.frame(1.0 / 60.0);
        }
        assert!(runtime.find("fixture-directory-links-0-link-0").is_some());
    }
}
