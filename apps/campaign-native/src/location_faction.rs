//! GM-only location/faction drafts. The accepted host JSON remains the source
//! of truth; candidates replace only explicitly edited authoring fields.
//! Identity, images, relationships, and party knowledge are not edited here.

use rune::{El, InputBudget, TextEdit, col, color::hex, row, text, text_input, tok::type_};
use rune_kit::{Button, ButtonVariant, Kit};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    sync::atomic::{AtomicU64, Ordering},
};

const MAX_FIELD_CHARS: usize = 16_384;
const MAX_PARENT_OPTIONS: usize = 60;
static NEXT_EPOCH: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DossierKind {
    Location,
    Faction,
}

impl DossierKind {
    pub(crate) fn update_method(self) -> &'static str {
        match self {
            Self::Location => "location.update",
            Self::Faction => "faction.update",
        }
    }
    pub(crate) fn record_key(self) -> &'static str {
        match self {
            Self::Location => "location",
            Self::Faction => "faction",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Location => "Location",
            Self::Faction => "Faction",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Association {
    pub target_id: String,
    pub label: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LocationSummary {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub parent_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct NamedSummary {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub(crate) struct NpcPresentationLinks {
    #[serde(default)]
    pub locations: Vec<Association>,
    #[serde(default)]
    pub factions: Vec<Association>,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct NpcSummary {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub presentation: NpcPresentationLinks,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub(crate) struct DossierIndex {
    pub locations: Vec<LocationSummary>,
    pub npcs: Vec<NpcSummary>,
    pub factions: Vec<NamedSummary>,
    pub archived_locations: HashSet<String>,
}

impl DossierIndex {
    /// Reject self/descendant and malformed ancestry, preserving exact IDs.
    /// The host repeats cycle/existence validation against accepted records.
    pub(crate) fn can_parent(&self, child_id: &str, parent_id: &str) -> bool {
        if self.archived_locations.contains(parent_id) {
            return false;
        }
        let locations: HashMap<_, _> = self
            .locations
            .iter()
            .map(|location| (location.id.as_str(), location))
            .collect();
        Self::valid_parent_in(&locations, child_id, parent_id)
    }

    fn valid_parent_in(
        locations: &HashMap<&str, &LocationSummary>,
        child_id: &str,
        parent_id: &str,
    ) -> bool {
        let mut seen = HashSet::from([child_id]);
        let mut current = Some(parent_id);
        while let Some(id) = current {
            if !seen.insert(id) {
                return false;
            }
            let Some(parent) = locations.get(id) else {
                return false;
            };
            current = parent.parent_id.as_deref();
        }
        true
    }

    fn parent_choices<'a>(&'a self, child_id: &str, search: &str) -> Vec<&'a LocationSummary> {
        let locations: HashMap<_, _> = self
            .locations
            .iter()
            .map(|location| (location.id.as_str(), location))
            .collect();
        let search = search.trim().to_lowercase();
        let mut choices: Vec<_> = self
            .locations
            .iter()
            .filter(|location| {
                !self.archived_locations.contains(&location.id)
                    && (search.is_empty()
                        || location.name.to_lowercase().contains(&search)
                        || location.id.to_lowercase().contains(&search))
                    && Self::valid_parent_in(&locations, child_id, &location.id)
            })
            .collect();
        choices.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
        choices
    }

    fn location_path(&self, id: &str) -> String {
        let mut names = Vec::new();
        let mut seen = HashSet::new();
        let mut current = Some(id);
        while let Some(id) = current {
            if !seen.insert(id) {
                names.push("[Cycle]".to_owned());
                break;
            }
            let Some(location) = self.locations.iter().find(|location| location.id == id) else {
                names.push(format!("Unavailable ({id})"));
                break;
            };
            names.push(location.name.clone());
            current = location.parent_id.as_deref();
        }
        names.reverse();
        names.join(" / ")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    Name,
    PublicDescription,
    GmNotes,
    LocationType,
    Tags,
    Atmosphere,
    Background,
    CurrentSituation,
    Secrets,
}

impl Field {
    fn key(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::PublicDescription => "public-description",
            Self::GmNotes => "gm-notes",
            Self::LocationType => "type",
            Self::Tags => "tags",
            Self::Atmosphere => "atmosphere",
            Self::Background => "background",
            Self::CurrentSituation => "current-situation",
            Self::Secrets => "secrets",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Name => "Name",
            Self::PublicDescription => "Public description",
            Self::GmNotes => "Private GM notes",
            Self::LocationType => "Location type",
            Self::Tags => "Tags (one per line)",
            Self::Atmosphere => "Atmosphere",
            Self::Background => "Background",
            Self::CurrentSituation => "Current situation",
            Self::Secrets => "Secrets",
        }
    }
    fn single_line(self) -> bool {
        matches!(self, Self::Name | Self::LocationType)
    }
}

struct FieldDraft {
    field: Field,
    original: String,
    edit: TextEdit,
    editable: bool,
}

impl FieldDraft {
    fn new(field: Field, original: String) -> Self {
        let editable = original.chars().count() <= MAX_FIELD_CHARS;
        let edit = TextEdit::new(if editable { original.as_str() } else { "" })
            .with_input_budget(InputBudget::chars(MAX_FIELD_CHARS));
        Self {
            field,
            original,
            edit,
            editable,
        }
    }

    fn dirty(&self) -> bool {
        self.editable && self.edit.text != self.original
    }
}

#[derive(Debug, Clone)]
pub(crate) struct DossierSubmission {
    epoch: u64,
    pub campaign_id: String,
    pub expected_revision: u64,
    pub kind: DossierKind,
    pub record: Value,
}

impl DossierSubmission {
    pub(crate) fn params(&self) -> Value {
        let mut params = json!({"expectedRevision":self.expected_revision});
        params[self.kind.record_key()] = self.record.clone();
        params
    }
}

struct DossierDraft {
    epoch: u64,
    campaign_id: String,
    revision: u64,
    kind: DossierKind,
    id: String,
    original: Value,
    fields: Vec<FieldDraft>,
    original_parent: Option<String>,
    parent: Option<String>,
    parent_search: TextEdit,
    associated_npcs: Vec<Association>,
    associated_factions: Vec<Association>,
}

impl DossierDraft {
    fn new(
        campaign_id: String,
        revision: u64,
        kind: DossierKind,
        record: Value,
    ) -> Result<Self, String> {
        if campaign_id.trim().is_empty() || !record.is_object() {
            return Err("Expected an accepted campaign and dossier object.".into());
        }
        let id = record
            .get("id")
            .and_then(Value::as_str)
            .filter(|id| !id.trim().is_empty())
            .ok_or("Dossier lacks a stable ID.")?
            .to_owned();
        let string_field = |key: &str| -> Result<String, String> {
            record
                .get(key)
                .and_then(Value::as_str)
                .map(str::to_owned)
                .ok_or_else(|| format!("Invalid dossier field {key}."))
        };
        let mut fields = vec![
            FieldDraft::new(Field::Name, string_field("name")?),
            FieldDraft::new(
                Field::PublicDescription,
                string_field(match kind {
                    DossierKind::Location => "publicDescription",
                    DossierKind::Faction => "description",
                })?,
            ),
            FieldDraft::new(Field::GmNotes, string_field("gmNotes")?),
        ];
        let mut original_parent = None;
        let mut associated_npcs = Vec::new();
        let mut associated_factions = Vec::new();
        if kind == DossierKind::Location {
            original_parent = optional_id(record.get("parentId"))?;
            let location_type = default_string(record.get("locationType"), "locationType")?;
            fields.insert(1, FieldDraft::new(Field::LocationType, location_type));
            let tags = match record.get("tags") {
                Some(value) => serde_json::from_value::<Vec<String>>(value.clone())
                    .map_err(|_| "Invalid location tags.")?,
                None => Vec::new(),
            };
            fields.insert(2, FieldDraft::new(Field::Tags, tags.join("\n")));
            let reference = record.get("gmReference");
            if reference.is_some_and(|value| !value.is_object()) {
                return Err("Invalid location GM reference.".into());
            }
            for (field, key) in [
                (Field::Atmosphere, "atmosphere"),
                (Field::Background, "background"),
                (Field::CurrentSituation, "currentSituation"),
                (Field::Secrets, "secrets"),
            ] {
                fields.push(FieldDraft::new(
                    field,
                    default_string(reference.and_then(|value| value.get(key)), key)?,
                ));
            }
            associated_npcs = associations(record.get("associatedNpcs"))?;
            associated_factions = associations(record.get("associatedFactions"))?;
        }
        Ok(Self {
            epoch: NEXT_EPOCH.fetch_add(1, Ordering::Relaxed),
            campaign_id,
            revision,
            kind,
            id,
            original: record,
            fields,
            parent: original_parent.clone(),
            original_parent,
            parent_search: TextEdit::new("").with_input_budget(InputBudget::chars(128)),
            associated_npcs,
            associated_factions,
        })
    }

    fn dirty(&self) -> bool {
        self.parent != self.original_parent || self.fields.iter().any(FieldDraft::dirty)
    }

    fn candidate(&self) -> Result<DossierSubmission, String> {
        let mut record = self.original.clone();
        for field in &self.fields {
            if !field.dirty() {
                continue;
            }
            if field.edit.text.chars().count() > MAX_FIELD_CHARS {
                return Err(format!("{} exceeds the input limit.", field.field.label()));
            }
            let value = Value::String(field.edit.text.clone());
            match field.field {
                Field::Name => {
                    if field.edit.text.trim().is_empty() {
                        return Err("Name must not be empty.".into());
                    }
                    record["name"] = value;
                }
                Field::PublicDescription => {
                    record[match self.kind {
                        DossierKind::Location => "publicDescription",
                        DossierKind::Faction => "description",
                    }] = value
                }
                Field::GmNotes => record["gmNotes"] = value,
                Field::LocationType => record["locationType"] = value,
                Field::Tags => {
                    record["tags"] = json!(
                        field
                            .edit
                            .text
                            .lines()
                            .map(str::trim)
                            .filter(|tag| !tag.is_empty())
                            .collect::<Vec<_>>()
                    )
                }
                Field::Atmosphere
                | Field::Background
                | Field::CurrentSituation
                | Field::Secrets => {
                    let key = match field.field {
                        Field::Atmosphere => "atmosphere",
                        Field::Background => "background",
                        Field::CurrentSituation => "currentSituation",
                        Field::Secrets => "secrets",
                        _ => unreachable!(),
                    };
                    if record.get("gmReference").is_none() {
                        record["gmReference"] = json!({});
                    }
                    record["gmReference"][key] = value;
                }
            }
        }
        if self.parent != self.original_parent {
            record["parentId"] = json!(self.parent);
        }
        Ok(DossierSubmission {
            epoch: self.epoch,
            campaign_id: self.campaign_id.clone(),
            expected_revision: self.revision,
            kind: self.kind,
            record,
        })
    }
}

fn optional_id(value: Option<&Value>) -> Result<Option<String>, String> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(id)) if !id.trim().is_empty() => Ok(Some(id.clone())),
        _ => Err("Invalid location parent ID.".into()),
    }
}

fn default_string(value: Option<&Value>, key: &str) -> Result<String, String> {
    match value {
        None => Ok(String::new()),
        Some(Value::String(value)) => Ok(value.clone()),
        _ => Err(format!("Invalid dossier field {key}.")),
    }
}

fn associations(value: Option<&Value>) -> Result<Vec<Association>, String> {
    match value {
        None => Ok(Vec::new()),
        Some(value) => serde_json::from_value(value.clone())
            .map_err(|_| "Invalid dossier associations.".into()),
    }
}

/// Owns one focused GM dossier and an inert input sink for retained callbacks.
/// Host responses replace the draft only after matching identity and revision.
pub(crate) struct DossierEditor {
    draft: Option<DossierDraft>,
    stale_input: TextEdit,
}

impl Default for DossierEditor {
    fn default() -> Self {
        Self {
            draft: None,
            stale_input: TextEdit::new(""),
        }
    }
}

impl DossierEditor {
    pub(crate) fn open(
        &mut self,
        campaign_id: String,
        revision: u64,
        kind: DossierKind,
        record: Value,
    ) -> Result<(), String> {
        if self.is_dirty() {
            return Err("Apply or discard the current dossier draft before navigating.".into());
        }
        let next = DossierDraft::new(campaign_id, revision, kind, record)?;
        self.draft = Some(next);
        Ok(())
    }

    pub(crate) fn clear(&mut self) -> Result<(), String> {
        if self.is_dirty() {
            return Err("Apply or discard the current dossier draft before navigating.".into());
        }
        self.draft = None;
        Ok(())
    }

    pub(crate) fn identity(&self) -> Option<(&str, DossierKind, &str)> {
        self.draft
            .as_ref()
            .map(|draft| (draft.campaign_id.as_str(), draft.kind, draft.id.as_str()))
    }

    pub(crate) fn is_dirty(&self) -> bool {
        self.draft.as_ref().is_some_and(DossierDraft::dirty)
    }

    pub(crate) fn candidate(
        &self,
        campaign_id: &str,
        revision: u64,
    ) -> Result<DossierSubmission, String> {
        let draft = self.draft.as_ref().ok_or("No focused dossier.")?;
        if draft.campaign_id != campaign_id || draft.revision != revision {
            return Err(
                "Dossier revision or campaign no longer matches; reconcile before applying.".into(),
            );
        }
        draft.candidate()
    }

    /// Accept a successful Update response only for the exact outstanding
    /// submission. If another local edit arrived while an asynchronous request
    /// was running, preserve the draft rather than replacing it with old text.
    /// The caller must report the conflict and fetch/rebase explicitly.
    pub(crate) fn accept(
        &mut self,
        submission: &DossierSubmission,
        campaign_id: &str,
        revision: u64,
        record: Value,
    ) -> Result<(), String> {
        let draft = self.draft.as_ref().ok_or("No focused dossier.")?;
        if draft.epoch != submission.epoch
            || draft.campaign_id != submission.campaign_id
            || draft.campaign_id != campaign_id
            || draft.kind != submission.kind
            || record.get("id").and_then(Value::as_str) != Some(&draft.id)
            || revision < submission.expected_revision
            || revision > submission.expected_revision.saturating_add(1)
            || draft.revision != submission.expected_revision
            || draft.candidate()?.record != submission.record
        {
            return Err("Dossier response does not match the current draft.".into());
        }
        // The core normalizes only the name and retains existing location
        // party knowledge, which this editor never changes. Other fields
        // must exactly preserve the submitted record and its opaque data.
        let mut expected = submission.record.clone();
        let name = expected["name"]
            .as_str()
            .ok_or("Invalid submitted dossier name.")?
            .trim()
            .to_owned();
        expected["name"] = json!(name);
        if record != expected {
            return Err("Dossier response does not preserve the submitted fields.".into());
        }
        let next = DossierDraft::new(draft.campaign_id.clone(), revision, draft.kind, record)?;
        self.draft = Some(next);
        Ok(())
    }

    pub(crate) fn discard(&mut self) {
        if let Some(draft) = &self.draft {
            // This immutable original was already parsed when opening.
            self.draft = Some(
                DossierDraft::new(
                    draft.campaign_id.clone(),
                    draft.revision,
                    draft.kind,
                    draft.original.clone(),
                )
                .expect("accepted dossier"),
            );
        }
    }

    /// If an unrelated host mutation advanced revision, refresh a clean draft
    /// from the newly accepted record. Never silently rebase local edits.
    pub(crate) fn rebase_clean(
        &mut self,
        campaign_id: &str,
        revision: u64,
        record: Value,
    ) -> Result<(), String> {
        let draft = self.draft.as_ref().ok_or("No focused dossier.")?;
        if draft.dirty()
            || draft.campaign_id != campaign_id
            || revision < draft.revision
            || record.get("id").and_then(Value::as_str) != Some(&draft.id)
        {
            return Err(
                "Dossier changed since the draft opened; apply or discard it explicitly.".into(),
            );
        }
        let next = DossierDraft::new(draft.campaign_id.clone(), revision, draft.kind, record)?;
        self.draft = Some(next);
        Ok(())
    }

    fn matches_epoch(&self, epoch: u64) -> bool {
        self.draft
            .as_ref()
            .is_some_and(|draft| draft.epoch == epoch)
    }

    fn input_for(&mut self, epoch: u64, field: Field) -> &mut TextEdit {
        if let Some(draft) = &mut self.draft
            && draft.epoch == epoch
            && let Some(field) = draft
                .fields
                .iter_mut()
                .find(|candidate| candidate.field == field && candidate.editable)
        {
            return &mut field.edit;
        }
        &mut self.stale_input
    }

    fn parent_search_for(&mut self, epoch: u64) -> &mut TextEdit {
        if let Some(draft) = &mut self.draft
            && draft.epoch == epoch
        {
            return &mut draft.parent_search;
        }
        &mut self.stale_input
    }

    fn choose_parent(&mut self, epoch: u64, parent: Option<String>) {
        if let Some(draft) = &mut self.draft
            && draft.epoch == epoch
            && draft.kind == DossierKind::Location
        {
            draft.parent = parent;
        }
    }
}

fn tint(code: &str) -> rune::Color {
    hex(code).expect("static dossier color")
}

fn muted(label: impl Into<String>) -> El {
    text(label).font(type_::LABEL).color(tint("#a3b2b9")).wrap()
}

fn title(label: impl Into<String>) -> El {
    text(label)
        .font(rune::TextStyle::new(19.0, 600.0))
        .color(tint("#e8e3d8"))
        .wrap()
}

fn button<S: 'static>(
    kit: &Kit,
    key: String,
    label: &str,
    active: bool,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    Button::new(label)
        .variant(if active {
            ButtonVariant::Contrast
        } else {
            ButtonVariant::Ghost
        })
        .on_press(on_press)
        .build(kit)
        .key(key)
}

fn field<S: 'static>(
    draft: &DossierDraft,
    field: &FieldDraft,
    prefix: &str,
    lens: fn(&mut S) -> &mut DossierEditor,
) -> El {
    let mut panel = col()
        .w_full()
        .min_w(0.0)
        .gap(4.0)
        .child(muted(field.field.label()));
    if !field.editable {
        return panel.child(muted(
            "Existing text exceeds this editor's input limit. Retained unchanged.",
        ));
    }
    let epoch = draft.epoch;
    let kind = field.field;
    let mut editor = text_input(&field.edit, type_::BODY)
        .key(format!("{prefix}-{}", kind.key()))
        .label(kind.label())
        .w_full()
        .min_w(0.0)
        .padding(7.0)
        .radius(5.0)
        .fill(tint("#263239"))
        .border(1.0, tint("#52686e"))
        .color(tint("#e8e3d8"))
        .max_len(MAX_FIELD_CHARS)
        .on_edit(move |state: &mut S| lens(state).input_for(epoch, kind));
    editor = if kind.single_line() {
        editor.single_line().min_h(34.0)
    } else {
        editor.return_inserts_newline(true).min_h(66.0)
    };
    panel = panel.child(editor);
    panel
}

fn link_line(name: Option<&str>, link: &Association) -> El {
    let name = name
        .map(str::to_owned)
        .unwrap_or_else(|| format!("Unavailable ({})", link.target_id));
    let label = if link.label.is_empty() {
        name
    } else {
        format!("{name} — {}", link.label)
    };
    muted(label)
}

fn links(draft: &DossierDraft, index: &DossierIndex) -> El {
    let mut panel = col()
        .w_full()
        .min_w(0.0)
        .gap(5.0)
        .child(title("Record links · read only"));
    if draft.kind == DossierKind::Location {
        panel = panel.child(muted("Associated NPCs"));
        if draft.associated_npcs.is_empty() {
            panel = panel.child(muted("None"));
        }
        for link in &draft.associated_npcs {
            panel = panel.child(link_line(
                index
                    .npcs
                    .iter()
                    .find(|npc| npc.id == link.target_id)
                    .map(|npc| npc.name.as_str()),
                link,
            ));
        }
        panel = panel.child(muted("Associated factions"));
        if draft.associated_factions.is_empty() {
            panel = panel.child(muted("None"));
        }
        for link in &draft.associated_factions {
            panel = panel.child(link_line(
                index
                    .factions
                    .iter()
                    .find(|faction| faction.id == link.target_id)
                    .map(|faction| faction.name.as_str()),
                link,
            ));
        }
    }
    panel = panel.child(muted("NPC-owned links"));
    let mut count = 0;
    for npc in &index.npcs {
        let owned = match draft.kind {
            DossierKind::Location => &npc.presentation.locations,
            DossierKind::Faction => &npc.presentation.factions,
        };
        for link in owned.iter().filter(|link| link.target_id == draft.id) {
            count += 1;
            panel = panel.child(link_line(Some(&npc.name), link));
        }
    }
    if count == 0 {
        panel = panel.child(muted("None"));
    }
    panel
}

fn hierarchy<S: 'static>(
    draft: &DossierDraft,
    index: &DossierIndex,
    kit: &Kit,
    prefix: &str,
    lens: fn(&mut S) -> &mut DossierEditor,
) -> El {
    let epoch = draft.epoch;
    let parent_label = draft
        .parent
        .as_deref()
        .map(|id| {
            let path = index.location_path(id);
            if index.can_parent(&draft.id, id) {
                path
            } else {
                format!("{path} (unavailable parent)")
            }
        })
        .unwrap_or_else(|| "Top level".into());
    let mut panel = col()
        .w_full()
        .min_w(0.0)
        .gap(5.0)
        .child(title("Hierarchy"))
        .child(muted(format!("Draft parent: {parent_label}")).key(format!("{prefix}-parent-label")))
        .child(button(
            kit,
            format!("{prefix}-parent-root"),
            "No parent (top level)",
            draft.parent.is_none(),
            move |state: &mut S| lens(state).choose_parent(epoch, None),
        ))
        .child(
            text_input(&draft.parent_search, type_::BODY)
                .key(format!("{prefix}-parent-search"))
                .label("Search parent locations")
                .single_line()
                .w_full()
                .min_w(0.0)
                .padding(7.0)
                .min_h(32.0)
                .fill(tint("#263239"))
                .color(tint("#e8e3d8"))
                .max_len(128)
                .on_edit(move |state: &mut S| lens(state).parent_search_for(epoch)),
        );
    let choices = index.parent_choices(&draft.id, &draft.parent_search.text);
    let total = choices.len();
    for choice in choices.into_iter().take(MAX_PARENT_OPTIONS) {
        let id = choice.id.clone();
        let active = draft.parent.as_deref() == Some(id.as_str());
        let label = index.location_path(&id);
        panel = panel.child(button(
            kit,
            format!("{prefix}-parent-option-{}", choice.id),
            &label,
            active,
            move |state: &mut S| lens(state).choose_parent(epoch, Some(id.clone())),
        ));
    }
    if total > MAX_PARENT_OPTIONS {
        panel = panel.child(muted(format!(
            "Showing {MAX_PARENT_OPTIONS} of {total} parents. Refine the search."
        )));
    } else if total == 0 {
        panel = panel.child(muted("No eligible parent matches."));
    }
    panel = panel.child(muted("Places within (accepted hierarchy)"));
    let mut children = index
        .locations
        .iter()
        .filter(|location| location.parent_id.as_deref() == Some(draft.id.as_str()))
        .peekable();
    if children.peek().is_none() {
        panel = panel.child(muted("None"));
    } else {
        for child in children {
            panel = panel.child(muted(&child.name));
        }
    }
    panel
}

/// The host still owns Apply. Callers supply a callback that submits the
/// candidate with its expected revision and accepts only a matching response.
pub(crate) fn dossier_view<S: 'static>(
    editor: &DossierEditor,
    index: &DossierIndex,
    kit: &Kit,
    prefix: &str,
    lens: fn(&mut S) -> &mut DossierEditor,
    apply: fn(&mut S),
    discard: fn(&mut S),
) -> El {
    let Some(draft) = &editor.draft else {
        return muted("Select a location or faction.");
    };
    let epoch = draft.epoch;
    let mut panel = col()
        .key(format!("{prefix}-editor"))
        .w_full()
        .min_w(0.0)
        .gap(12.0)
        .padding(12.0)
        .child(title(format!("{} dossier", draft.kind.label())))
        .child(muted(if draft.dirty() {
            "Unsaved dossier draft"
        } else {
            "Accepted working record"
        }))
        .child(
            row()
                .gap(6.0)
                .child(button(
                    kit,
                    format!("{prefix}-apply"),
                    "Apply changes",
                    true,
                    move |state: &mut S| {
                        if lens(state).matches_epoch(epoch) {
                            apply(state);
                        }
                    },
                ))
                .child(button(
                    kit,
                    format!("{prefix}-discard"),
                    "Discard draft",
                    false,
                    move |state: &mut S| {
                        if lens(state).matches_epoch(epoch) {
                            discard(state);
                        }
                    },
                )),
        );
    for item in &draft.fields {
        panel = panel.child(field(draft, item, prefix, lens));
    }
    if draft.kind == DossierKind::Location {
        let knowledge = draft
            .original
            .get("partyKnowledge")
            .and_then(Value::as_str)
            .unwrap_or("unknown");
        panel = panel
            .child(muted(format!(
                "Party knowledge: {knowledge} (read only; no reveal from editing)"
            )))
            .child(hierarchy(draft, index, kit, prefix, lens));
    }
    panel = panel.child(muted(
        "Images and private relationships retained unchanged.",
    ));
    panel.child(links(draft, index))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn location() -> Value {
        json!({
            "id":"harbor","name":"Harbor","parentId":"city","locationType":"Port",
            "tags":["old tag","unusual\ntag", "old tag"],"partyKnowledge":"unknown",
            "image":{"type":"img","url":"assets/scene.webp"},
            "banner":{"type":"img","url":"assets/banner.webp"},
            "publicDescription":"A quiet harbor.","gmNotes":"Private clue.",
            "gmReference":{"atmosphere":"Salt breeze","background":"Old port",
                "currentSituation":"Waiting","secrets":"Hidden passage","futureRef":{"keep":true}},
            "associatedNpcs":[{"targetId":"npc-1","label":"Witness"}],
            "associatedFactions":[{"targetId":"faction-1","label":"Harbor authority"}],
            "futureData":{"nested":[true,1,"retain"]}
        })
    }

    fn opened() -> DossierEditor {
        let mut editor = DossierEditor::default();
        editor
            .open("campaign-1".into(), 7, DossierKind::Location, location())
            .unwrap();
        editor
    }

    fn edit(editor: &mut DossierEditor, field: Field, value: &str) {
        let epoch = editor.draft.as_ref().unwrap().epoch;
        editor.input_for(epoch, field).text = value.into();
    }

    #[test]
    fn candidate_only_changes_intentionally_edited_fields_and_preserves_raw_values() {
        let mut editor = opened();
        assert_eq!(
            editor.candidate("campaign-1", 7).unwrap().record,
            location()
        );
        assert!(!editor.is_dirty());
        edit(&mut editor, Field::PublicDescription, "A bustling harbor.");
        edit(&mut editor, Field::Atmosphere, "Moonlit streets");
        let candidate = editor.candidate("campaign-1", 7).unwrap();
        assert_eq!(candidate.campaign_id, "campaign-1");
        assert_eq!(candidate.expected_revision, 7);
        assert_eq!(candidate.kind.update_method(), "location.update");
        let mut expected = location();
        expected["publicDescription"] = json!("A bustling harbor.");
        expected["gmReference"]["atmosphere"] = json!("Moonlit streets");
        assert_eq!(
            candidate.params(),
            json!({"expectedRevision":7,"location":expected})
        );
        assert!(editor.is_dirty());
        assert!(editor.clear().is_err());
        assert!(
            editor
                .open("campaign-1".into(), 7, DossierKind::Faction, json!({}))
                .is_err()
        );
        assert!(
            editor
                .accept(&candidate, "campaign-1", 6, expected.clone())
                .is_err()
        );
        assert!(editor.is_dirty());
        editor
            .accept(&candidate, "campaign-1", 8, expected.clone())
            .unwrap();
        assert!(!editor.is_dirty());
        assert_eq!(editor.candidate("campaign-1", 8).unwrap().record, expected);
        assert_eq!(
            editor.candidate("campaign-1", 8).unwrap().expected_revision,
            8
        );
    }

    #[test]
    fn stale_callbacks_async_responses_and_discard_do_not_replace_other_drafts() {
        let mut editor = opened();
        let epoch = editor.draft.as_ref().unwrap().epoch;
        edit(&mut editor, Field::GmNotes, "First draft");
        let first = editor.candidate("campaign-1", 7).unwrap();
        edit(&mut editor, Field::GmNotes, "More typing");
        assert!(
            editor
                .accept(&first, "campaign-1", 8, first.record.clone())
                .is_err()
        );
        assert_eq!(
            editor.candidate("campaign-1", 7).unwrap().record["gmNotes"],
            "More typing"
        );
        assert!(editor.rebase_clean("campaign-1", 8, location()).is_err());
        editor.discard();
        assert!(!editor.is_dirty());
        editor.input_for(epoch, Field::Name).text = "Stale".into();
        editor.choose_parent(epoch, Some("bad".into()));
        assert_eq!(
            editor.candidate("campaign-1", 7).unwrap().record,
            location()
        );
        assert!(
            editor
                .accept(&first, "campaign-1", 8, first.record.clone())
                .is_err()
        );
        editor.clear().unwrap();
        editor.input_for(epoch, Field::Name).text = "Again".into();
        assert!(editor.identity().is_none());
    }

    #[test]
    fn normalized_ack_must_preserve_every_field_and_match_current_campaign_revision() {
        let mut editor = opened();
        edit(&mut editor, Field::Name, " New Harbor ");
        assert!(editor.candidate("another-campaign", 7).is_err());
        assert!(editor.candidate("campaign-1", 8).is_err());
        let submission = editor.candidate("campaign-1", 7).unwrap();
        let mut accepted = submission.record.clone();
        accepted["name"] = json!("New Harbor");
        assert!(
            editor
                .accept(&submission, "another-campaign", 8, accepted.clone())
                .is_err()
        );
        assert!(
            editor
                .accept(&submission, "campaign-1", 9, accepted.clone())
                .is_err()
        );
        for field in [
            "futureData",
            "associatedNpcs",
            "gmReference",
            "image",
            "partyKnowledge",
        ] {
            let mut corrupted = accepted.clone();
            corrupted.as_object_mut().unwrap().remove(field);
            assert!(
                editor
                    .accept(&submission, "campaign-1", 8, corrupted)
                    .is_err(),
                "{field}"
            );
        }
        let mut wrong_knowledge = accepted.clone();
        wrong_knowledge["partyKnowledge"] = json!("known");
        assert!(
            editor
                .accept(&submission, "campaign-1", 8, wrong_knowledge)
                .is_err()
        );
        assert_eq!(
            editor.candidate("campaign-1", 7).unwrap().record,
            submission.record
        );
        editor
            .accept(&submission, "campaign-1", 8, accepted.clone())
            .unwrap();
        assert!(!editor.is_dirty());
        assert!(
            editor
                .rebase_clean("another-campaign", 9, accepted.clone())
                .is_err()
        );
        editor
            .rebase_clean("campaign-1", 9, accepted.clone())
            .unwrap();
        assert_eq!(editor.candidate("campaign-1", 9).unwrap().record, accepted);
    }

    #[test]
    fn hierarchy_choices_reject_self_descendants_cycles_and_unavailable_ancestors() {
        let mut index: DossierIndex = serde_json::from_value(json!({
            "locations":[
                {"id":"world","name":"World"},{"id":"city","name":"City","parentId":"world"},
                {"id":"harbor","name":"Harbor","parentId":"city"},
                {"id":"dock","name":"Dock","parentId":"harbor"},
                {"id":"shed","name":"Shed","parentId":"dock"},
                {"id":"broken","name":"Broken","parentId":"missing"},
                {"id":"loop","name":"Loop","parentId":"loop"}
            ]
        }))
        .unwrap();
        assert!(index.can_parent("harbor", "city"));
        assert!(index.can_parent("harbor", "world"));
        for bad in ["harbor", "dock", "shed", "broken", "loop", "missing"] {
            assert!(!index.can_parent("harbor", bad), "{bad}");
        }
        assert_eq!(index.location_path("dock"), "World / City / Harbor / Dock");
        let choices = index.parent_choices("harbor", "");
        assert_eq!(
            choices
                .iter()
                .map(|item| item.id.as_str())
                .collect::<Vec<_>>(),
            ["city", "world"]
        );
        index.archived_locations.insert("city".into());
        assert!(!index.can_parent("harbor", "city"));
        assert!(index.can_parent("harbor", "world"));
        assert_eq!(index.location_path("dock"), "World / City / Harbor / Dock");
        assert_eq!(
            index
                .parent_choices("harbor", "")
                .iter()
                .map(|item| item.id.as_str())
                .collect::<Vec<_>>(),
            ["world"]
        );
        let mut editor = opened();
        let epoch = editor.draft.as_ref().unwrap().epoch;
        editor.choose_parent(epoch, Some("world".into()));
        let mut expected = location();
        expected["parentId"] = json!("world");
        assert_eq!(editor.candidate("campaign-1", 7).unwrap().record, expected);
        editor.choose_parent(epoch, None);
        expected["parentId"] = Value::Null;
        assert_eq!(editor.candidate("campaign-1", 7).unwrap().record, expected);
    }

    #[test]
    fn faction_draft_uses_real_core_shape_and_keeps_unknown_fields() {
        let record = json!({"id":"f","name":"Wardens","image":null,"description":"Protects city","gmNotes":"Private","future":123});
        let mut editor = DossierEditor::default();
        editor
            .open("c".into(), 1, DossierKind::Faction, record.clone())
            .unwrap();
        assert_eq!(editor.identity(), Some(("c", DossierKind::Faction, "f")));
        edit(&mut editor, Field::Name, "   ");
        assert!(editor.candidate("c", 1).is_err());
        edit(&mut editor, Field::Name, "Wardens of the city");
        edit(&mut editor, Field::PublicDescription, "Public");
        let submission = editor.candidate("c", 1).unwrap();
        assert_eq!(submission.kind.update_method(), "faction.update");
        let mut expected = record.clone();
        expected["name"] = json!("Wardens of the city");
        expected["description"] = json!("Public");
        assert_eq!(
            submission.params(),
            json!({"expectedRevision":1,"faction":expected})
        );
        editor.discard();
        assert_eq!(editor.candidate("c", 1).unwrap().record, record);
    }

    #[test]
    fn old_defaults_and_oversized_notes_are_losslessly_retained() {
        let record = json!({"id":"l","name":"Old", "publicDescription":"", "gmNotes":"x".repeat(MAX_FIELD_CHARS+1), "image":null});
        let mut editor = DossierEditor::default();
        editor
            .open("c".into(), 1, DossierKind::Location, record.clone())
            .unwrap();
        assert_eq!(editor.candidate("c", 1).unwrap().record, record);
        edit(
            &mut editor,
            Field::GmNotes,
            "should not replace oversized field",
        );
        edit(&mut editor, Field::Secrets, "new");
        let mut expected = record.clone();
        expected["gmReference"] = json!({"secrets":"new"});
        assert_eq!(editor.candidate("c", 1).unwrap().record, expected);
        assert!(
            editor
                .open(
                    "c".into(),
                    1,
                    DossierKind::Location,
                    json!({"id":"l","name":12})
                )
                .is_err()
        );
    }
}
