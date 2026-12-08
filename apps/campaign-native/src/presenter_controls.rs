//! GM-only composition controls for the v17 Presenter contract.
//!
//! The view never publishes or edits campaign records. Every control emits an
//! owned, explicitly guarded request from the last accepted Next settings.
//! The adapter supplies saved (not merely working) active source identities,
//! checks the request against current campaign/presentation revision, submits
//! via the host worker, and replaces these settings only on acknowledgement.
//! Never include these selectors in PlayerWindow or its renderer.

use rune::{El, TextEdit, TextStyle, col, color::hex, row, text, text_input};
use rune_kit::{Button, ButtonVariant, Kit};
use serde::{Deserialize, Deserializer, Serialize, de};
use std::{collections::HashSet, rc::Rc};

const MAX_PRESENCE: usize = 16;
const MAX_ID_BYTES: usize = 1024;
const MAX_SOURCE_ROWS: usize = 128;

fn valid_id(id: &str) -> bool {
    !id.trim().is_empty() && id.len() <= MAX_ID_BYTES
}

fn bounded_id<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let id = String::deserialize(d)?;
    if !valid_id(&id) {
        return Err(de::Error::custom("Invalid saved Presenter source ID."));
    }
    Ok(id)
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(crate) enum SpotlightSelection {
    Npc {
        #[serde(deserialize_with = "bounded_id")]
        npc_id: String,
    },
    Location {
        #[serde(deserialize_with = "bounded_id")]
        location_id: String,
    },
    Faction {
        #[serde(deserialize_with = "bounded_id")]
        faction_id: String,
    },
    Item {
        #[serde(deserialize_with = "bounded_id")]
        item_id: String,
    },
    Thread {
        #[serde(deserialize_with = "bounded_id")]
        thread_id: String,
    },
}

impl SpotlightSelection {
    fn id(&self) -> &str {
        match self {
            Self::Npc { npc_id } => npc_id,
            Self::Location { location_id } => location_id,
            Self::Faction { faction_id } => faction_id,
            Self::Item { item_id } => item_id,
            Self::Thread { thread_id } => thread_id,
        }
    }

    fn kind_label(&self) -> &'static str {
        match self {
            Self::Npc { .. } => "NPC",
            Self::Location { .. } => "Location",
            Self::Faction { .. } => "Faction",
            Self::Item { .. } => "Item card",
            Self::Thread { .. } => "Story card",
        }
    }

    fn npc_id(&self) -> Option<&str> {
        match self {
            Self::Npc { npc_id } => Some(npc_id),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum PresenceIdentity {
    #[default]
    Unknown,
    Public,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum PresencePlacement {
    #[default]
    Bottom,
    Left,
    Right,
}

impl PresencePlacement {
    fn label(self) -> &'static str {
        match self {
            Self::Bottom => "Bottom",
            Self::Left => "Left",
            Self::Right => "Right",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PresenceSelector {
    #[serde(deserialize_with = "bounded_id")]
    pub npc_id: String,
    #[serde(default)]
    pub identity: PresenceIdentity,
    #[serde(default)]
    pub speaking: bool,
}

fn presence_entries<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<PresenceSelector>, D::Error> {
    let entries = Vec::<PresenceSelector>::deserialize(d)?;
    let mut ids = HashSet::new();
    if entries.len() > MAX_PRESENCE || !entries.iter().all(|entry| ids.insert(&entry.npc_id)) {
        return Err(de::Error::custom(
            "Presence requires at most 16 unique saved NPC IDs.",
        ));
    }
    Ok(entries)
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PresenceSettings {
    #[serde(default)]
    pub visible: bool,
    #[serde(default)]
    pub placement: PresencePlacement,
    #[serde(default, deserialize_with = "presence_entries")]
    pub entries: Vec<PresenceSelector>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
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
    const ALL: [Self; 6] = [
        Self::Inventory,
        Self::Maps,
        Self::Characters,
        Self::Factions,
        Self::Locations,
        Self::Scenes,
    ];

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

fn enabled_views<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<AvailableView>, D::Error> {
    let views = Vec::<AvailableView>::deserialize(d)?;
    let mut seen = HashSet::new();
    if views.len() > AvailableView::ALL.len() || !views.iter().all(|view| seen.insert(*view)) {
        return Err(de::Error::custom(
            "Available-view categories must be unique.",
        ));
    }
    Ok(views)
}

/// Actual v17 GM status field shape. The enclosing status may omit these
/// controls while both Live/Next are default; use serde(default) at the
/// adapter boundary. This is intentionally not a public frame.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct LayerControls {
    pub spotlight_selection: Option<SpotlightSelection>,
    #[serde(default)]
    pub temporary_image_spotlight: bool,
    #[serde(default)]
    pub presence: PresenceSettings,
    #[serde(default, deserialize_with = "enabled_views")]
    pub enabled_views: Vec<AvailableView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(crate) enum LayerAction {
    SetSpotlight {
        selection: SpotlightSelection,
    },
    SetNoteImageSpotlight {
        source: crate::note_spotlight_ui::Source,
        expected_sha256: String,
        expected_revision: u64,
        confirmed: bool,
    },
    DismissSpotlight {},
    SetPresence {
        settings: PresenceSettings,
    },
    ConfigureHint {
        #[serde(deserialize_with = "enabled_views")]
        enabled_views: Vec<AvailableView>,
    },
    ShowHint {},
    DismissHint {},
    TickHint {},
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LayerGuard {
    pub campaign_id: String,
    pub presentation_revision: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct LayerRequest {
    pub campaign_id: String,
    pub expected_presentation_revision: u64,
    pub action: LayerAction,
}

impl LayerRequest {
    pub(crate) const METHOD: &'static str = "presentation.layers.apply";

    pub(crate) fn new(guard: &LayerGuard, action: LayerAction) -> Self {
        Self {
            campaign_id: guard.campaign_id.clone(),
            expected_presentation_revision: guard.presentation_revision,
            action,
        }
    }

    pub(crate) fn matches(&self, guard: &LayerGuard) -> bool {
        self.campaign_id == guard.campaign_id
            && self.expected_presentation_revision == guard.presentation_revision
    }

    /// Timer integration invokes this only after the host-reported live
    /// countdown is due; the core still validates active/unpaused/deadline.
    pub(crate) fn tick(guard: &LayerGuard) -> Self {
        Self::new(guard, LayerAction::TickHint {})
    }
}

/// Adapter-provided saved active identity and display name. This type contains
/// no portrait, notes, dossier or working-only record data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SavedSource {
    pub selection: SpotlightSelection,
    pub name: String,
}

impl SavedSource {
    pub(crate) fn new(
        selection: SpotlightSelection,
        name: impl Into<String>,
    ) -> Result<Self, String> {
        if !valid_id(selection.id()) {
            return Err("Invalid saved Presenter source ID.".into());
        }
        Ok(Self {
            selection,
            name: name.into(),
        })
    }
}

/// A small identity-only cache proven by an acknowledged clean saved/open
/// snapshot. Keep it across unsaved authoring changes for the same campaign;
/// clear it on an uncertain host outcome or campaign switch. Reconcile may
/// rebuild it only from an authoritative clean, saved snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SavedSourceCatalog {
    campaign_id: String,
    entries: Vec<SavedSource>,
}

impl SavedSourceCatalog {
    pub(crate) fn from_acknowledged_snapshot(
        campaign_id: &str,
        has_saved_path: bool,
        dirty: bool,
        mut entries: Vec<SavedSource>,
    ) -> Option<Self> {
        if campaign_id.trim().is_empty() || !has_saved_path || dirty {
            return None;
        }
        let mut seen = HashSet::new();
        entries.retain(|source| {
            valid_id(source.selection.id()) && seen.insert(source.selection.clone())
        });
        Some(Self {
            campaign_id: campaign_id.into(),
            entries,
        })
    }

    pub(crate) fn for_campaign(&self, campaign_id: &str) -> Option<&[SavedSource]> {
        (self.campaign_id == campaign_id).then_some(self.entries.as_slice())
    }
}

fn tint(code: &str) -> rune::Color {
    hex(code).expect("static GM color")
}

fn muted(label: impl Into<String>) -> El {
    text(label)
        .font(TextStyle::new(12.0, 400.0))
        .color(tint("#9daeb4"))
        .wrap()
}

fn heading(label: &str) -> El {
    text(label)
        .font(TextStyle::new(17.0, 600.0))
        .color(tint("#eee6d8"))
        .wrap()
}

fn bounded_display(value: &str, max_chars: usize) -> String {
    let mut chars = value.chars();
    let mut output: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        output.push('…');
    }
    output
}

fn display_source(source: &SavedSource) -> String {
    format!(
        "{} · {}",
        bounded_display(&source.name, 96),
        source.selection.kind_label()
    )
}

fn source_name(selection: &SpotlightSelection, sources: Option<&[SavedSource]>) -> String {
    let Some(sources) = sources else {
        return format!("Saved {} status unavailable", selection.kind_label());
    };
    sources
        .iter()
        .find(|source| source.selection == *selection)
        .map(display_source)
        .unwrap_or_else(|| {
            format!(
                "Unavailable {} · {}",
                selection.kind_label(),
                bounded_display(selection.id(), 80)
            )
        })
}

type Emit<S> = Rc<dyn Fn(&mut S, LayerRequest)>;

struct Controls<'a, S> {
    guard: &'a LayerGuard,
    kit: &'a Kit,
    prefix: &'a str,
    blocked: bool,
    emit: Emit<S>,
}

impl<S: 'static> Controls<'_, S> {
    fn button(
        &self,
        key: &str,
        label: &str,
        primary: bool,
        disabled: bool,
        action: LayerAction,
    ) -> El {
        let request = LayerRequest::new(self.guard, action);
        let emit = Rc::clone(&self.emit);
        Button::new(label)
            .variant(if primary {
                ButtonVariant::Contrast
            } else {
                ButtonVariant::Ghost
            })
            .disabled(disabled || self.blocked)
            .on_press(move |state: &mut S| emit(state, request.clone()))
            .build(self.kit)
            .key(format!("{}-{key}", self.prefix))
    }

    fn presence_button(
        &self,
        key: &str,
        label: &str,
        primary: bool,
        disabled: bool,
        settings: &PresenceSettings,
        edit: impl FnOnce(&mut PresenceSettings),
    ) -> El {
        let mut settings = settings.clone();
        edit(&mut settings);
        self.button(
            key,
            label,
            primary,
            disabled,
            LayerAction::SetPresence { settings },
        )
    }
}

fn section() -> El {
    col()
        .w_full()
        .min_w(0.0)
        .gap(6.0)
        .padding(8.0)
        .radius(7.0)
        .fill(tint("#223139"))
        .border(1.0, tint("#42565d"))
}

/// The adapter owns source-filter text, accepted settings, status and request
/// dispatch. A filter edit is UI-local; every semantic control awaits an
/// authoritative response before changing the represented layer settings.
pub(crate) struct ViewProps<'a> {
    pub guard: &'a LayerGuard,
    pub next: &'a LayerControls,
    /// None means no authoritative saved source catalog, not an empty campaign.
    pub saved_sources: Option<&'a [SavedSource]>,
    pub filter: &'a TextEdit,
    pub hint_remaining_ms: Option<u64>,
    pub blocked: bool,
    pub prefix: &'a str,
    pub kit: &'a Kit,
}

pub(crate) fn presenter_controls_view<S: 'static>(
    props: ViewProps<'_>,
    filter_lens: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static,
    emit: impl Fn(&mut S, LayerRequest) + 'static,
) -> El {
    let ViewProps {
        guard,
        next,
        saved_sources,
        filter,
        hint_remaining_ms,
        blocked,
        prefix,
        kit,
    } = props;
    let controls = Controls {
        guard,
        kit,
        prefix,
        blocked,
        emit: Rc::new(emit),
    };
    let presence = &next.presence;
    let catalog_known = saved_sources.is_some();
    let available_npcs: HashSet<_> = saved_sources
        .unwrap_or_default()
        .iter()
        .filter_map(|source| source.selection.npc_id())
        .filter(|id| valid_id(id))
        .collect();
    let unavailable_count = if catalog_known {
        presence
            .entries
            .iter()
            .filter(|entry| !available_npcs.contains(entry.npc_id.as_str()))
            .count()
    } else {
        0
    };
    let source_blocked = !catalog_known || unavailable_count != 0;
    let mut spot = section().child(heading("Spotlight"));
    spot = spot.child(muted(
        next.spotlight_selection
            .as_ref()
            .map(|selection| source_name(selection, saved_sources))
            .unwrap_or_else(|| {
                if next.temporary_image_spotlight {
                    "Temporary note image".into()
                } else {
                    "No spotlight".into()
                }
            }),
    ));
    if let Some(selection) = &next.spotlight_selection {
        spot = spot.child(muted(format!(
            "ID: {}",
            bounded_display(selection.id(), 80)
        )));
    }
    spot = spot.child(controls.button(
        "dismiss-spotlight",
        "Dismiss spotlight",
        false,
        next.spotlight_selection.is_none() && !next.temporary_image_spotlight,
        LayerAction::DismissSpotlight {},
    ));

    let mut cast = section().child(heading("Presence"))
        .child(muted("A new NPC is anonymous until explicitly revealed. This does not change party knowledge."))
        .child(row().w_full().flex_wrap().gap(3.0)
            .child(controls.presence_button("toggle-presence", if presence.visible {"Hide strip"} else {"Show strip"},
                presence.visible, source_blocked, presence, |p| p.visible = !p.visible))
            .child(controls.presence_button("clear-presence","Remove all",false,presence.entries.is_empty(),presence,|p|p.entries.clear())));
    if unavailable_count > 0 {
        cast = cast.child(muted("Saved sources are unavailable. Remove those prepared entries before other cast changes."))
            .child(controls.presence_button("remove-unavailable","Remove unavailable",false,false,presence,|p| {
                p.entries.retain(|entry| available_npcs.contains(entry.npc_id.as_str()));
            }));
    }
    let mut placements = row().w_full().flex_wrap().gap(3.0);
    for placement in [
        PresencePlacement::Bottom,
        PresencePlacement::Left,
        PresencePlacement::Right,
    ] {
        placements = placements.child(controls.presence_button(
            &format!("placement-{}", placement.label().to_ascii_lowercase()),
            placement.label(),
            presence.placement == placement,
            source_blocked || presence.placement == placement,
            presence,
            move |p| p.placement = placement,
        ));
    }
    cast = cast.child(placements);
    if presence.entries.is_empty() {
        cast = cast.child(muted("No NPCs present."));
    }
    for (index, entry) in presence.entries.iter().enumerate() {
        let selection = SpotlightSelection::Npc {
            npc_id: entry.npc_id.clone(),
        };
        let available = available_npcs.contains(entry.npc_id.as_str());
        let mut item = col()
            .w_full()
            .min_w(0.0)
            .gap(3.0)
            .child(muted(source_name(&selection, saved_sources)))
            .child(muted(format!(
                "ID: {}",
                bounded_display(selection.id(), 80)
            )))
            .child(muted(format!(
                "{} · {}",
                match entry.identity {
                    PresenceIdentity::Unknown => "Anonymous",
                    PresenceIdentity::Public => "Public identity",
                },
                if entry.speaking { "speaking" } else { "quiet" }
            )));
        item = item.child(
            row()
                .w_full()
                .flex_wrap()
                .gap(3.0)
                .child(controls.presence_button(
                    &format!("presence-{index}-identity"),
                    if entry.identity == PresenceIdentity::Unknown {
                        "Reveal identity"
                    } else {
                        "Make anonymous"
                    },
                    false,
                    source_blocked,
                    presence,
                    move |p| {
                        p.entries[index].identity = match p.entries[index].identity {
                            PresenceIdentity::Unknown => PresenceIdentity::Public,
                            PresenceIdentity::Public => PresenceIdentity::Unknown,
                        }
                    },
                ))
                .child(controls.presence_button(
                    &format!("presence-{index}-speaking"),
                    if entry.speaking {
                        "Set quiet"
                    } else {
                        "Set speaking"
                    },
                    entry.speaking,
                    source_blocked,
                    presence,
                    move |p| p.entries[index].speaking = !p.entries[index].speaking,
                ))
                .child(controls.presence_button(
                    &format!("presence-{index}-up"),
                    "Up",
                    false,
                    source_blocked || index == 0,
                    presence,
                    move |p| {
                        if index > 0 {
                            p.entries.swap(index, index - 1);
                        }
                    },
                ))
                .child(controls.presence_button(
                    &format!("presence-{index}-down"),
                    "Down",
                    false,
                    source_blocked || index + 1 == presence.entries.len(),
                    presence,
                    move |p| {
                        if index + 1 < p.entries.len() {
                            p.entries.swap(index, index + 1);
                        }
                    },
                ))
                .child(controls.presence_button(
                    &format!("presence-{index}-remove"),
                    "Remove",
                    false,
                    !catalog_known || unavailable_count > usize::from(!available),
                    presence,
                    move |p| {
                        p.entries.remove(index);
                    },
                )),
        );
        cast = cast.child(item);
    }
    let mut hints = section()
        .child(heading("Available views hint"))
        .child(muted(
            "Enable categories explicitly; base switches and Resume then show the cue.",
        ));
    let mut choices = row().w_full().flex_wrap().gap(3.0);
    for view in AvailableView::ALL {
        let mut enabled_views = next.enabled_views.clone();
        let enabled = enabled_views.contains(&view);
        if enabled {
            enabled_views.retain(|v| *v != view);
        } else {
            enabled_views.push(view);
        }
        choices = choices.child(controls.button(
            &format!("hint-{}", view.label().to_ascii_lowercase()),
            view.label(),
            enabled,
            false,
            LayerAction::ConfigureHint { enabled_views },
        ));
    }
    hints = hints.child(choices).child(
        row()
            .w_full()
            .flex_wrap()
            .gap(3.0)
            .child(controls.button(
                "show-hint",
                "Show hint",
                true,
                next.enabled_views.is_empty(),
                LayerAction::ShowHint {},
            ))
            .child(controls.button(
                "dismiss-hint",
                "Dismiss hint",
                false,
                hint_remaining_ms.is_none(),
                LayerAction::DismissHint {},
            )),
    );
    if let Some(ms) = hint_remaining_ms {
        hints = hints.child(muted(format!(
            "Next hint: {:.1}s remaining",
            ms as f64 / 1000.0
        )));
    }

    let filter_text = filter.text.trim().to_lowercase();
    let mut seen = HashSet::new();
    let matching: Vec<_> = saved_sources
        .unwrap_or_default()
        .iter()
        .enumerate()
        .filter(|(_, source)| {
            valid_id(source.selection.id())
                && seen.insert(&source.selection)
                && (filter_text.is_empty()
                    || source.name.to_lowercase().contains(&filter_text)
                    || source
                        .selection
                        .kind_label()
                        .to_lowercase()
                        .contains(&filter_text)
                    || source.selection.id().to_lowercase().contains(&filter_text))
        })
        .take(MAX_SOURCE_ROWS + 1)
        .collect();
    let mut sources = section().child(heading("Saved sources"))
        .child(muted("Only saved active records are offered. Choose a spotlight or add an anonymous presence explicitly."))
        .child(text_input(filter,TextStyle::new(13.0,400.0))
            .key(format!("{prefix}-source-filter")).label("Filter saved sources")
            .placeholder("Filter saved sources",tint("#84969c"))
            .w_full().min_w(0.0).padding(6.0).radius(4.0).fill(tint("#18252b"))
            .border(1.0,tint("#52666c")).single_line().max_len(128)
            .on_edit(filter_lens));
    if !catalog_known {
        sources = sources.child(muted("Saved sources unavailable. Refresh authoritative campaign state before selecting a new source."));
    } else if matching.is_empty() {
        sources = sources.child(muted("No matching saved sources."));
    }
    for (index, source) in matching.iter().take(MAX_SOURCE_ROWS).copied() {
        let selection = source.selection.clone();
        let mut buttons = row().w_full().flex_wrap().gap(3.0).child(controls.button(
            &format!("source-{index}-spotlight"),
            "Spotlight",
            false,
            false,
            LayerAction::SetSpotlight {
                selection: selection.clone(),
            },
        ));
        if let Some(id) = selection.npc_id() {
            let id = id.to_owned();
            let already_present = presence.entries.iter().any(|entry| entry.npc_id == id);
            buttons = buttons.child(controls.presence_button(
                &format!("source-{index}-add"),
                "Add anonymous",
                false,
                source_blocked || already_present || presence.entries.len() >= MAX_PRESENCE,
                presence,
                move |p| {
                    if !already_present && p.entries.len() < MAX_PRESENCE {
                        p.entries.push(PresenceSelector {
                            npc_id: id,
                            identity: PresenceIdentity::Unknown,
                            speaking: false,
                        });
                    }
                },
            ));
        }
        sources = sources.child(
            col()
                .w_full()
                .min_w(0.0)
                .gap(2.0)
                .child(muted(display_source(source)))
                .child(muted(format!(
                    "ID: {}",
                    bounded_display(selection.id(), 80)
                )))
                .child(buttons),
        );
    }
    if matching.len() > MAX_SOURCE_ROWS {
        sources = sources.child(muted(
            "More saved sources match. Refine the filter to select the exact record.",
        ));
    }
    let root = col()
        .key(format!("{prefix}-controls"))
        .w_full()
        .min_w(0.0)
        .gap(6.0)
        .child(muted(
            "GM composition controls · edits prepare Next; Pause keeps Live held.",
        ))
        .child(spot)
        .child(cast)
        .child(hints)
        .child(sources);
    if blocked { root.inert() } else { root }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Runtime};
    use serde_json::json;

    fn guard() -> LayerGuard {
        LayerGuard {
            campaign_id: "saved-fixture".into(),
            presentation_revision: 8,
        }
    }

    #[test]
    fn strict_status_and_guarded_action_wire_match_core() {
        let controls:LayerControls=serde_json::from_value(json!({
            "spotlightSelection":{"kind":"location","locationId":"loc-1"},
            "presence":{"visible":true,"placement":"left","entries":[{"npcId":"npc-1","speaking":true}]},
            "enabledViews":["maps","characters"]
        })).unwrap();
        assert_eq!(
            controls.presence.entries[0].identity,
            PresenceIdentity::Unknown
        );
        let request = LayerRequest::new(
            &guard(),
            LayerAction::SetPresence {
                settings: controls.presence,
            },
        );
        assert_eq!(LayerRequest::METHOD, "presentation.layers.apply");
        assert_eq!(
            serde_json::to_value(&request).unwrap(),
            json!({
                "campaignId":"saved-fixture","expectedPresentationRevision":8,
                "action":{"kind":"setPresence","settings":{"visible":true,"placement":"left","entries":[{"npcId":"npc-1","identity":"unknown","speaking":true}]}}
            })
        );
        assert!(request.matches(&guard()));
        let mut stale = guard();
        stale.presentation_revision += 1;
        assert!(!request.matches(&stale));
        stale = guard();
        stale.campaign_id = "other".into();
        assert!(!request.matches(&stale));
        assert_eq!(
            serde_json::to_value(LayerRequest::tick(&guard())).unwrap()["action"],
            json!({"kind":"tickHint"})
        );
        for malformed in [
            json!({"spotlightSelection":{"kind":"map","mapId":"x"}}),
            json!({"spotlightSelection":{"kind":"npc","npcId":" "}}),
            json!({"presence":{"entries":[{"npcId":"x"},{"npcId":"x"}]}}),
            json!({"presence":{"entries":[{"npcId":"x","identity":"unknown","name":"private"}]}}),
            json!({"enabledViews":["maps","maps"]}),
            json!({"enabledViews":["private tab"]}),
            json!({"privateNotes":"secret"}),
        ] {
            assert!(serde_json::from_value::<LayerControls>(malformed).is_err());
        }
    }

    struct Fixture {
        guard: LayerGuard,
        controls: LayerControls,
        sources: Vec<SavedSource>,
        filter: TextEdit,
        requests: Vec<LayerRequest>,
        blocked: bool,
        hint_remaining: Option<u64>,
        catalog_known: bool,
    }
    fn fixture() -> Fixture {
        Fixture {
            guard: guard(),
            controls: LayerControls::default(),
            sources: vec![
                SavedSource::new(
                    SpotlightSelection::Npc {
                        npc_id: "npc-a".into(),
                    },
                    "Guide",
                )
                .unwrap(),
                SavedSource::new(
                    SpotlightSelection::Npc {
                        npc_id: "npc-b".into(),
                    },
                    "Guide",
                )
                .unwrap(),
                SavedSource::new(
                    SpotlightSelection::Location {
                        location_id: "loc-a".into(),
                    },
                    "Harbor",
                )
                .unwrap(),
            ],
            filter: TextEdit::new(""),
            requests: Vec::new(),
            blocked: false,
            hint_remaining: None,
            catalog_known: true,
        }
    }
    fn view(state: &Fixture, _: &mut Cx<Fixture>) -> El {
        col()
            .w_full()
            .h_full()
            .padding(8.0)
            .fill(tint("#172128"))
            .child(presenter_controls_view(
                ViewProps {
                    guard: &state.guard,
                    next: &state.controls,
                    saved_sources: state.catalog_known.then_some(state.sources.as_slice()),
                    filter: &state.filter,
                    hint_remaining_ms: state.hint_remaining,
                    blocked: state.blocked,
                    prefix: "test",
                    kit: &Kit::neutral(true),
                },
                |s: &mut Fixture| &mut s.filter,
                |s, request| s.requests.push(request),
            ))
    }
    fn settle(runtime: &mut Runtime<Fixture>) {
        for _ in 0..30 {
            runtime.frame(1.0 / 60.0);
        }
    }
    fn tap(runtime: &mut Runtime<Fixture>, key: &str) {
        let (x, y) = runtime.find(key).unwrap_or_else(|| panic!("missing {key}"));
        runtime.pointer_move(x, y);
        runtime.pointer_down(x, y);
        runtime.pointer_up(x, y);
        settle(runtime);
    }
    fn acknowledge(runtime: &mut Runtime<Fixture>) {
        let request = runtime.state.requests.last().unwrap().clone();
        assert!(request.matches(&runtime.state.guard));
        match request.action {
            LayerAction::SetPresence { settings } => runtime.state.controls.presence = settings,
            LayerAction::SetSpotlight { selection } => {
                runtime.state.controls.spotlight_selection = Some(selection)
            }
            LayerAction::SetNoteImageSpotlight { .. } => {
                runtime.state.controls.spotlight_selection = None;
                runtime.state.controls.temporary_image_spotlight = true;
            }
            LayerAction::DismissSpotlight {} => {
                runtime.state.controls.spotlight_selection = None;
                runtime.state.controls.temporary_image_spotlight = false;
            }
            LayerAction::ConfigureHint { enabled_views } => {
                runtime.state.controls.enabled_views = enabled_views
            }
            _ => {}
        }
        runtime.state.guard.presentation_revision += 1;
        runtime.invalidate();
        settle(runtime);
    }

    #[test]
    fn rune_controls_emit_explicit_saved_id_requests_without_optimistic_mutation() {
        let mut rt = Runtime::new(fixture(), view, (900.0, 1100.0), Env::new(true, 1.0));
        settle(&mut rt);
        tap(&mut rt, "test-source-1-add");
        let request = rt.state.requests.last().unwrap().clone();
        let LayerAction::SetPresence { settings } = request.action.clone() else {
            panic!("presence request")
        };
        assert_eq!(
            settings.entries,
            vec![PresenceSelector {
                npc_id: "npc-b".into(),
                identity: PresenceIdentity::Unknown,
                speaking: false
            }]
        );
        assert!(!settings.visible);
        assert!(
            rt.state.controls.presence.entries.is_empty(),
            "no optimistic state"
        );
        acknowledge(&mut rt);
        assert!(!request.matches(&rt.state.guard));
        tap(&mut rt, "test-presence-0-speaking");
        assert!(!rt.state.controls.presence.entries[0].speaking);
        acknowledge(&mut rt);
        assert!(rt.state.controls.presence.entries[0].speaking);
        tap(&mut rt, "test-presence-0-identity");
        acknowledge(&mut rt);
        assert_eq!(
            rt.state.controls.presence.entries[0].identity,
            PresenceIdentity::Public
        );
        tap(&mut rt, "test-placement-right");
        acknowledge(&mut rt);
        assert_eq!(
            rt.state.controls.presence.placement,
            PresencePlacement::Right
        );
        tap(&mut rt, "test-source-2-spotlight");
        acknowledge(&mut rt);
        assert_eq!(
            rt.state.controls.spotlight_selection,
            Some(SpotlightSelection::Location {
                location_id: "loc-a".into()
            })
        );
        tap(&mut rt, "test-dismiss-spotlight");
        acknowledge(&mut rt);
        assert!(rt.state.controls.spotlight_selection.is_none());
        assert_eq!(rt.state.controls.presence.entries.len(), 1);
        tap(&mut rt, "test-hint-maps");
        acknowledge(&mut rt);
        assert_eq!(rt.state.controls.enabled_views, vec![AvailableView::Maps]);
        tap(&mut rt, "test-show-hint");
        assert_eq!(
            rt.state.requests.last().unwrap().action,
            LayerAction::ShowHint {}
        );
        rt.state.blocked = true;
        rt.invalidate();
        settle(&mut rt);
        let count = rt.state.requests.len();
        tap(&mut rt, "test-toggle-presence");
        assert_eq!(rt.state.requests.len(), count);
    }
    #[test]
    fn accepted_cast_order_hide_and_filter_actions_are_explicit() {
        let mut fixture = fixture();
        fixture.controls.presence = PresenceSettings {
            visible: true,
            entries: vec![
                PresenceSelector {
                    npc_id: "npc-a".into(),
                    identity: PresenceIdentity::Public,
                    speaking: false,
                },
                PresenceSelector {
                    npc_id: "npc-b".into(),
                    identity: PresenceIdentity::Unknown,
                    speaking: true,
                },
            ],
            ..PresenceSettings::default()
        };
        fixture.controls.enabled_views = vec![AvailableView::Maps];
        fixture.hint_remaining = Some(1500);
        let mut rt = Runtime::new(fixture, view, (900.0, 1300.0), Env::new(true, 1.0));
        settle(&mut rt);
        tap(&mut rt, "test-presence-1-up");
        assert_eq!(rt.state.controls.presence.entries[0].npc_id, "npc-a");
        acknowledge(&mut rt);
        assert_eq!(rt.state.controls.presence.entries[0].npc_id, "npc-b");
        tap(&mut rt, "test-toggle-presence");
        acknowledge(&mut rt);
        assert!(!rt.state.controls.presence.visible);
        assert_eq!(rt.state.controls.presence.entries.len(), 2);
        tap(&mut rt, "test-presence-0-remove");
        acknowledge(&mut rt);
        assert_eq!(rt.state.controls.presence.entries[0].npc_id, "npc-a");
        tap(&mut rt, "test-dismiss-hint");
        assert_eq!(
            rt.state.requests.last().unwrap().action,
            LayerAction::DismissHint {}
        );
        let requests = rt.state.requests.len();
        rt.state.filter = TextEdit::new("Harbor");
        rt.invalidate();
        settle(&mut rt);
        assert!(rt.find("test-source-0-spotlight").is_none());
        assert!(rt.find("test-source-2-spotlight").is_some());
        assert_eq!(rt.state.requests.len(), requests, "filter remains local");
    }
    #[test]
    fn unavailable_saved_sources_require_explicit_repair() {
        let mut fixture = fixture();
        fixture.controls.presence.entries = vec![
            PresenceSelector {
                npc_id: "missing".into(),
                identity: PresenceIdentity::Public,
                speaking: true,
            },
            PresenceSelector {
                npc_id: "npc-a".into(),
                identity: PresenceIdentity::Unknown,
                speaking: false,
            },
        ];
        let mut rt = Runtime::new(fixture, view, (900.0, 1300.0), Env::new(true, 1.0));
        settle(&mut rt);
        tap(&mut rt, "test-toggle-presence");
        assert!(rt.state.requests.is_empty());
        tap(&mut rt, "test-remove-unavailable");
        let LayerAction::SetPresence { settings } = &rt.state.requests.last().unwrap().action
        else {
            panic!("repair request")
        };
        assert_eq!(settings.entries.len(), 1);
        assert_eq!(settings.entries[0].npc_id, "npc-a");
        assert_eq!(rt.state.controls.presence.entries.len(), 2);
    }
    #[test]
    fn catalog_requires_acknowledged_clean_saved_identity_and_unknown_is_not_empty() {
        let mut fixture = fixture();
        assert!(
            SavedSourceCatalog::from_acknowledged_snapshot(
                "saved-fixture",
                false,
                false,
                fixture.sources.clone()
            )
            .is_none()
        );
        assert!(
            SavedSourceCatalog::from_acknowledged_snapshot(
                "saved-fixture",
                true,
                true,
                fixture.sources.clone()
            )
            .is_none()
        );
        let catalog = SavedSourceCatalog::from_acknowledged_snapshot(
            "saved-fixture",
            true,
            false,
            fixture.sources.clone(),
        )
        .unwrap();
        assert_eq!(
            catalog.for_campaign("saved-fixture").unwrap(),
            fixture.sources
        );
        assert!(catalog.for_campaign("different-campaign").is_none());
        fixture.catalog_known = false;
        fixture.controls.presence.entries.push(PresenceSelector {
            npc_id: "npc-a".into(),
            identity: PresenceIdentity::Unknown,
            speaking: false,
        });
        let mut rt = Runtime::new(fixture, view, (900.0, 1100.0), Env::new(true, 1.0));
        settle(&mut rt);
        assert!(rt.find("test-source-0-add").is_none());
        assert!(
            rt.find("test-remove-unavailable").is_none(),
            "unknown is not proof of missing"
        );
        tap(&mut rt, "test-presence-0-identity");
        assert!(rt.state.requests.is_empty());
        tap(&mut rt, "test-clear-presence");
        let LayerAction::SetPresence { settings } = &rt.state.requests.last().unwrap().action
        else {
            panic!("clear request")
        };
        assert!(
            settings.entries.is_empty(),
            "explicit removal remains available"
        );
        assert_eq!(rt.state.controls.presence.entries.len(), 1);
    }
}
