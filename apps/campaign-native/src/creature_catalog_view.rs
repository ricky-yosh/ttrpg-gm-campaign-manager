//! GM-only fictional creature registry and generic tabletop marker drafts.
//! Definitions are immutable provenance records; instances copy their exact
//! accepted opaque custom data. This module does not implement combat,
//! damage, targeting, adjudication, or implicit publication. Marker positions
//! are explicit normalized artwork coordinates supplied by the native canvas.
//! Core has no atomic cross-map marker transfer route; never emulate it with
//! separate remove/create mutations or silently lose source identity.

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

const MAX_ID: usize = 1024;
const MAX_NAME: usize = 4096;
const MAX_NOTES: usize = 64 * 1024;
const MAX_RECORDS: usize = 16_384;
const PAGE_SIZE: usize = 48;
fn valid_id(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= MAX_ID
}
fn valid_name(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= MAX_NAME
}
fn nullable<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}
fn label(s: &str) -> String {
    if s.len() <= 512 {
        return s.into();
    }
    let mut end = 509;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &s[..end])
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ImageRef {
    #[serde(rename = "type")]
    kind: String,
    url: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct OpaqueFields {
    field_set_id: String,
    field_set_version: u32,
    #[serde(deserialize_with = "nullable")]
    token_image: Option<ImageRef>,
    // No interpretation or authoring of combat/custom data. Preserve raw.
    data: Value,
}
impl OpaqueFields {
    fn empty() -> Self {
        Self {
            field_set_id: "dnd-5.5e".into(),
            field_set_version: 1,
            token_image: None,
            data: json!({}),
        }
    }
    fn valid(&self) -> bool {
        !self.field_set_id.trim().is_empty()
            && self.field_set_version > 0
            && self
                .token_image
                .as_ref()
                .is_none_or(|i| i.kind == "img" && !i.url.trim().is_empty())
    }
    fn has_artwork(&self) -> bool {
        self.token_image.is_some()
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Definition {
    pub id: String,
    pub source_id: String,
    pub source_version: String,
    pub name: String,
    statblock: OpaqueFields,
}
impl Definition {
    fn valid(&self) -> bool {
        valid_id(&self.id)
            && valid_id(&self.source_id)
            && valid_id(&self.source_version)
            && !self.name.trim().is_empty()
            && self.statblock.valid()
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Instance {
    pub id: String,
    pub definition_id: String,
    pub source_id: String,
    pub source_version: String,
    pub name: String,
    pub notes: String,
    statblock: OpaqueFields,
}
impl Instance {
    fn valid(&self) -> bool {
        valid_id(&self.id)
            && valid_id(&self.definition_id)
            && valid_id(&self.source_id)
            && valid_id(&self.source_version)
            && !self.name.trim().is_empty()
            && self.statblock.valid()
    }
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct DefinitionList {
    pub revision: u64,
    pub definitions: Vec<Definition>,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct InstanceList {
    pub revision: u64,
    pub instances: Vec<Instance>,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct DefinitionReply {
    pub revision: u64,
    pub definition: Definition,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct InstanceReply {
    pub revision: u64,
    pub instance: Instance,
}
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Source {
    Npc(String),
    Creature(String),
}
impl Source {
    pub(crate) fn id(&self) -> &str {
        match self {
            Self::Npc(id) | Self::Creature(id) => id,
        }
    }
    pub(crate) fn kind(&self) -> &'static str {
        match self {
            Self::Npc(_) => "npc",
            Self::Creature(_) => "creature",
        }
    }
    fn create_valid(&self) -> bool {
        valid_id(self.id()) && self.id().trim() == self.id()
    }
    fn from_wire(kind: &str, id: &str) -> Result<Self, String> {
        if id.is_empty() || id.len() > MAX_ID {
            return Err("Invalid historical marker source identity.".into());
        }
        match kind {
            "npc" => Ok(Self::Npc(id.into())),
            "creature" => Ok(Self::Creature(id.into())),
            _ => Err("Unsupported marker source kind.".into()),
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum CreatureAck {
    Definition(DefinitionReply),
    Instance(InstanceReply),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NpcChoice {
    pub id: String,
    pub name: String,
    pub has_artwork: bool,
    pub archived: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Registry {
    campaign_id: String,
    revision: u64,
    definitions: Vec<Definition>,
    instances: Vec<Instance>,
    npcs: Vec<NpcChoice>,
    archived_definitions: HashSet<String>,
    archived_instances: HashSet<String>,
    by_definition: HashMap<String, usize>,
    by_instance: HashMap<String, usize>,
    by_npc: HashMap<String, usize>,
}
impl Registry {
    /// The adapter supplies complete accepted registry records from the same
    /// campaign.inspect and revision, including archived identities. Active
    /// list queries are independently verified against these records.
    pub(crate) fn new(
        campaign_id: String,
        revision: u64,
        definitions: Vec<Definition>,
        instances: Vec<Instance>,
        npcs: Vec<NpcChoice>,
        archived: (HashSet<String>, HashSet<String>),
    ) -> Result<Self, String> {
        if !valid_id(&campaign_id)
            || definitions.len() > MAX_RECORDS
            || instances.len() > MAX_RECORDS
            || npcs.len() > MAX_RECORDS
        {
            return Err("Invalid or excessive fictional creature catalog.".into());
        }
        let mut r = Self {
            campaign_id,
            revision,
            definitions,
            instances,
            npcs,
            archived_definitions: archived.0,
            archived_instances: archived.1,
            by_definition: HashMap::new(),
            by_instance: HashMap::new(),
            by_npc: HashMap::new(),
        };
        let mut pairs = HashSet::new();
        for (i, d) in r.definitions.iter().enumerate() {
            if !d.valid()
                || r.by_definition.insert(d.id.clone(), i).is_some()
                || !pairs.insert((&d.source_id, &d.source_version))
            {
                return Err(
                    "Invalid, duplicate, or ambiguous creature definition provenance.".into(),
                );
            }
        }
        for (i, c) in r.instances.iter().enumerate() {
            if !c.valid() || r.by_instance.insert(c.id.clone(), i).is_some() {
                return Err("Invalid or duplicate creature instance.".into());
            }
            // Historical missing definitions are legitimate; do not repair
            // name/provenance/opaque data from a current definition.
        }
        for (i, n) in r.npcs.iter().enumerate() {
            if (n.id.is_empty() || n.id.len() > MAX_ID)
                || n.name.trim().is_empty()
                || r.by_npc.insert(n.id.clone(), i).is_some()
            {
                return Err("Invalid or duplicate NPC identity.".into());
            }
        }
        if r.archived_definitions
            .iter()
            .any(|id| !r.by_definition.contains_key(id))
            || r.archived_instances
                .iter()
                .any(|id| !r.by_instance.contains_key(id))
        {
            return Err("Archive registry contains unknown creature identity.".into());
        }
        Ok(r)
    }
    pub(crate) fn matches(&self, campaign: &str, revision: u64) -> bool {
        self.campaign_id == campaign && self.revision == revision
    }
    pub(crate) fn definition(&self, id: &str) -> Option<&Definition> {
        self.by_definition
            .get(id)
            .and_then(|&i| self.definitions.get(i))
    }
    pub(crate) fn instance(&self, id: &str) -> Option<&Instance> {
        self.by_instance
            .get(id)
            .and_then(|&i| self.instances.get(i))
    }
    pub(crate) fn definition_active(&self, id: &str) -> bool {
        self.definition(id).is_some() && !self.archived_definitions.contains(id)
    }
    pub(crate) fn instance_active(&self, id: &str) -> bool {
        self.instance(id).is_some() && !self.archived_instances.contains(id)
    }
    pub(crate) fn active_definitions(&self) -> impl Iterator<Item = &Definition> {
        self.definitions
            .iter()
            .filter(|d| self.definition_active(&d.id))
    }
    pub(crate) fn active_instances(&self) -> impl Iterator<Item = &Instance> {
        self.instances
            .iter()
            .filter(|c| self.instance_active(&c.id))
    }
    pub(crate) fn verify_lists(
        &self,
        definitions: &DefinitionList,
        instances: &InstanceList,
    ) -> Result<(), String> {
        if definitions.revision != self.revision
            || instances.revision != self.revision
            || !definitions.definitions.iter().eq(self.active_definitions())
            || !instances.instances.iter().eq(self.active_instances())
        {
            return Err("Active creature list differs from accepted registry/revision.".into());
        }
        Ok(())
    }
    fn active_source(&self, source: &Source) -> bool {
        source.create_valid()
            && match source {
                Source::Npc(id) => self
                    .by_npc
                    .get(id)
                    .and_then(|&i| self.npcs.get(i))
                    .is_some_and(|n| !n.archived),
                Source::Creature(id) => self.instance_active(id),
            }
    }
    pub(crate) fn active_sources(&self) -> Vec<(Source, String)> {
        self.npcs
            .iter()
            .filter(|n| !n.archived)
            .map(|n| (Source::Npc(n.id.clone()), label(&n.name)))
            .chain(
                self.active_instances()
                    .map(|c| (Source::Creature(c.id.clone()), label(&c.name))),
            )
            .filter(|(s, _)| s.create_valid())
            .collect()
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Scope {
    pub campaign_id: String,
    pub revision: u64,
    pub epoch: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Guard {
    pub scope: Scope,
    generation: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CreatureAction {
    CreateDefinition {
        source_id: String,
        source_version: String,
        name: String,
    },
    CreateInstance {
        definition_id: String,
        name: Option<String>,
        notes: Option<String>,
    },
    UpdateInstance {
        instance_id: String,
        name: Option<String>,
        notes: Option<String>,
    },
}
#[derive(Clone, Debug, PartialEq)]
enum CreatureExpected {
    NewDefinition(Definition),
    NewInstance(Instance),
    Instance(Instance),
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CreatureSubmission {
    guard: Guard,
    action: CreatureAction,
    expected_revision: u64,
    expected: CreatureExpected,
    known_ids: HashSet<String>,
}
impl CreatureSubmission {
    pub(crate) fn guard(&self) -> &Guard {
        &self.guard
    }
    pub(crate) fn method(&self) -> &'static str {
        match self.action {
            CreatureAction::CreateDefinition { .. } => "creature.definition.create",
            CreatureAction::CreateInstance { .. } => "creature.instance.create",
            CreatureAction::UpdateInstance { .. } => "creature.instance.update",
        }
    }
    pub(crate) fn params(&self) -> Value {
        let mut p = json!({"expectedRevision":self.guard.scope.revision});
        match &self.action {
            CreatureAction::CreateDefinition {
                source_id,
                source_version,
                name,
            } => {
                p["sourceId"] = json!(source_id);
                p["sourceVersion"] = json!(source_version);
                p["name"] = json!(name);
                p["statblock"] = json!(OpaqueFields::empty());
            }
            CreatureAction::CreateInstance {
                definition_id,
                name,
                notes,
            } => {
                p["definitionId"] = json!(definition_id);
                if let Some(n) = name {
                    p["name"] = json!(n);
                }
                if let Some(n) = notes {
                    p["notes"] = json!(n);
                }
            }
            CreatureAction::UpdateInstance {
                instance_id,
                name,
                notes,
            } => {
                p["instanceId"] = json!(instance_id);
                if let Some(n) = name {
                    p["name"] = json!(n);
                }
                if let Some(n) = notes {
                    p["notes"] = json!(n);
                }
            }
        }
        p
    }
    pub(crate) fn expected_revision(&self) -> u64 {
        self.expected_revision
    }
    pub(crate) fn matches_definition(&self, campaign: &str, ack: &DefinitionReply) -> bool {
        let CreatureExpected::NewDefinition(expected) = &self.expected else {
            return false;
        };
        if campaign != self.guard.scope.campaign_id
            || ack.revision != self.expected_revision
            || !ack.definition.valid()
            || self.known_ids.contains(&ack.definition.id)
        {
            return false;
        }
        let mut expected = expected.clone();
        expected.id = ack.definition.id.clone();
        expected == ack.definition
    }
    pub(crate) fn matches_instance(&self, campaign: &str, ack: &InstanceReply) -> bool {
        if campaign != self.guard.scope.campaign_id
            || ack.revision != self.expected_revision
            || !ack.instance.valid()
        {
            return false;
        }
        match &self.expected {
            CreatureExpected::NewInstance(expected) => {
                if self.known_ids.contains(&ack.instance.id) {
                    return false;
                }
                let mut expected = expected.clone();
                expected.id = ack.instance.id.clone();
                expected == ack.instance
            }
            CreatureExpected::Instance(expected) => expected == &ack.instance,
            _ => false,
        }
    }
    pub(crate) fn validate_source(&self, registry: &Registry) -> Result<(), String> {
        let rebuilt = build_creature(registry, &self.guard, &self.action)?;
        if rebuilt != *self {
            return Err("Creature action differs from accepted source.".into());
        }
        Ok(())
    }
}
fn build_creature(
    r: &Registry,
    g: &Guard,
    a: &CreatureAction,
) -> Result<CreatureSubmission, String> {
    if !r.matches(&g.scope.campaign_id, g.scope.revision) {
        return Err("Creature registry changed; refresh explicitly.".into());
    }
    let note_ok = |n: &Option<String>| n.as_ref().is_none_or(|n| n.len() <= MAX_NOTES);
    let (expected, ids, changed) = match a {
        CreatureAction::CreateDefinition {
            source_id,
            source_version,
            name,
        } => {
            if source_id.len() > MAX_ID || source_version.len() > MAX_ID || name.len() > MAX_NAME {
                return Err("Creature identity input exceeds its budget.".into());
            }
            let (source_id, source_version, name) =
                (source_id.trim(), source_version.trim(), name.trim());
            if !valid_id(source_id)
                || !valid_id(source_version)
                || !valid_name(name)
                || r.definitions
                    .iter()
                    .any(|d| d.source_id == source_id && d.source_version == source_version)
            {
                return Err(
                    "Choose a nonempty unique source ID/version and fictional creature name."
                        .into(),
                );
            }
            (
                CreatureExpected::NewDefinition(Definition {
                    id: String::new(),
                    source_id: source_id.into(),
                    source_version: source_version.into(),
                    name: name.into(),
                    statblock: OpaqueFields::empty(),
                }),
                r.by_definition.keys().cloned().collect(),
                true,
            )
        }
        CreatureAction::CreateInstance {
            definition_id,
            name,
            notes,
        } => {
            let d = r
                .definition(definition_id)
                .filter(|_| r.definition_active(definition_id))
                .ok_or("Choose an active creature definition.")?;
            if name.as_ref().is_some_and(|n| n.len() > MAX_NAME) {
                return Err("Creature name exceeds its budget.".into());
            }
            let name = name.as_deref().map(str::trim).unwrap_or(&d.name);
            if !valid_name(name) || !note_ok(notes) {
                return Err("Choose a valid display name and bounded private notes.".into());
            }
            (
                CreatureExpected::NewInstance(Instance {
                    id: String::new(),
                    definition_id: d.id.clone(),
                    source_id: d.source_id.clone(),
                    source_version: d.source_version.clone(),
                    name: name.into(),
                    notes: notes.clone().unwrap_or_default(),
                    statblock: d.statblock.clone(),
                }),
                r.by_instance.keys().cloned().collect(),
                true,
            )
        }
        CreatureAction::UpdateInstance {
            instance_id,
            name,
            notes,
        } => {
            let old = r
                .instance(instance_id)
                .filter(|_| r.instance_active(instance_id))
                .ok_or("Choose an active creature instance.")?;
            if name.is_none() && notes.is_none()
                || name.as_ref().is_some_and(|n| !valid_name(n))
                || !note_ok(notes)
            {
                return Err("Choose explicit valid instance identity/note changes.".into());
            }
            let mut instance = old.clone();
            if let Some(n) = name {
                instance.name = n.trim().into();
            }
            if let Some(n) = notes {
                instance.notes = n.clone();
            }
            let changed = instance != *old;
            (
                CreatureExpected::Instance(instance),
                HashSet::new(),
                changed,
            )
        }
    };
    let expected_revision = g
        .scope
        .revision
        .checked_add(u64::from(changed))
        .ok_or("Revision exhausted.")?;
    Ok(CreatureSubmission {
        guard: g.clone(),
        action: a.clone(),
        expected_revision,
        expected,
        known_ids: ids,
    })
}
/// UI-local explicit review state, generation rotates even on identical retry.
pub(crate) struct CreatureDraft {
    scope: Scope,
    generation: u64,
    action: Option<CreatureAction>,
    outstanding: Option<Guard>,
}
impl CreatureDraft {
    pub(crate) fn new(scope: Scope) -> Self {
        Self {
            scope,
            generation: 0,
            action: None,
            outstanding: None,
        }
    }
    pub(crate) fn guard(&self) -> Guard {
        Guard {
            scope: self.scope.clone(),
            generation: self.generation,
        }
    }
    pub(crate) fn is_dirty(&self) -> bool {
        self.action.is_some()
    }
    pub(crate) fn pending(&self) -> Option<&CreatureAction> {
        self.action.as_ref()
    }
    fn ensure(&self, g: &Guard) -> Result<(), String> {
        if self.guard() == *g && self.outstanding.is_none() {
            Ok(())
        } else {
            Err("Stale or already submitted creature draft.".into())
        }
    }
    fn bump(&mut self) -> Result<(), String> {
        self.generation = self
            .generation
            .checked_add(1)
            .ok_or("Draft generation exhausted.")?;
        Ok(())
    }
    pub(crate) fn review(
        &mut self,
        g: &Guard,
        r: &Registry,
        a: CreatureAction,
    ) -> Result<(), String> {
        self.ensure(g)?;
        build_creature(r, g, &a)?;
        self.bump()?;
        self.action = Some(a);
        Ok(())
    }
    pub(crate) fn cancel(&mut self, g: &Guard) -> Result<(), String> {
        self.ensure(g)?;
        self.bump()?;
        self.action = None;
        Ok(())
    }
    pub(crate) fn confirm(
        &mut self,
        g: &Guard,
        r: &Registry,
    ) -> Result<CreatureSubmission, String> {
        self.ensure(g)?;
        let mut sub = build_creature(
            r,
            g,
            self.action
                .as_ref()
                .ok_or("Review an explicit creature action.")?,
        )?;
        self.bump()?;
        sub.guard = self.guard();
        self.outstanding = Some(sub.guard.clone());
        Ok(sub)
    }
    /// Only known-not-dispatched or explicit unchanged rejection may unlock.
    pub(crate) fn rejected(&mut self, sub: &CreatureSubmission) -> Result<(), String> {
        if self.outstanding.as_ref() != Some(sub.guard()) {
            return Err("Stale creature rejection.".into());
        }
        self.bump()?;
        self.outstanding = None;
        Ok(())
    }
    /// Adapter verifies independent exact full record and refreshed lists first.
    pub(crate) fn accept(
        &mut self,
        sub: &CreatureSubmission,
        ack: &CreatureAck,
        next: Scope,
        registry: &Registry,
    ) -> Result<(), String> {
        if self.outstanding.as_ref() != Some(sub.guard())
            || next.campaign_id != self.scope.campaign_id
            || next.revision != sub.expected_revision
            || next.epoch <= self.scope.epoch
            || !registry.matches(&next.campaign_id, next.revision)
        {
            return Err("Stale creature acknowledgement; retain draft.".into());
        }
        let valid = match ack {
            CreatureAck::Definition(reply) => {
                sub.matches_definition(&next.campaign_id, reply)
                    && registry.definition_active(&reply.definition.id)
                    && registry.definition(&reply.definition.id) == Some(&reply.definition)
            }
            CreatureAck::Instance(reply) => {
                sub.matches_instance(&next.campaign_id, reply)
                    && registry.instance_active(&reply.instance.id)
                    && registry.instance(&reply.instance.id) == Some(&reply.instance)
            }
        };
        if !valid {
            return Err(
                "Accepted creature registry differs from exact acknowledged record.".into(),
            );
        }
        *self = Self::new(next);
        Ok(())
    }
}

/// Fictional map artwork coordinate only, never a real-world location.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Point {
    pub x: f64,
    pub y: f64,
}
impl Point {
    pub(crate) fn valid(self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && (0.0..=1.0).contains(&self.x)
            && (0.0..=1.0).contains(&self.y)
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawMarker {
    id: String,
    source_kind: String,
    source_id: String,
    x: f64,
    y: f64,
    anchor: String,
    footprint: u32,
}
impl RawMarker {
    fn point(&self) -> Point {
        Point {
            x: self.x,
            y: self.y,
        }
    }
    fn source(&self) -> Result<Source, String> {
        Source::from_wire(&self.source_kind, &self.source_id)
    }
    fn valid(&self) -> bool {
        valid_id(&self.id)
            && self.source().is_ok()
            && self.point().valid()
            && self.anchor == "center"
            && self.footprint == 1
    }
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct MarkerIdentity {
    pub id: String,
    pub map_id: String,
    pub source_kind: String,
    pub source_id: String,
    #[serde(deserialize_with = "nullable")]
    pub name: Option<String>,
    pub available: bool,
    pub has_artwork: bool,
    pub x: f64,
    pub y: f64,
    pub anchor: String,
    pub footprint: u32,
    #[serde(deserialize_with = "nullable")]
    pub definition_id: Option<String>,
    #[serde(deserialize_with = "nullable")]
    pub definition_name: Option<String>,
    #[serde(deserialize_with = "nullable")]
    pub definition_available: Option<bool>,
    #[serde(deserialize_with = "nullable")]
    pub source_version: Option<String>,
}
impl MarkerIdentity {
    /// Inspection may display only an exact accepted bounded placement.
    pub(crate) fn matches_raw_placement(&self, raw: &Value) -> bool {
        serde_json::from_value::<RawMarker>(raw.clone())
            .is_ok_and(|record| record.valid() && record == self.raw())
    }

    fn raw(&self) -> RawMarker {
        RawMarker {
            id: self.id.clone(),
            source_kind: self.source_kind.clone(),
            source_id: self.source_id.clone(),
            x: self.x,
            y: self.y,
            anchor: self.anchor.clone(),
            footprint: self.footprint,
        }
    }
}
impl Registry {
    fn marker_identity(&self, map: &str, raw: &RawMarker) -> Result<MarkerIdentity, String> {
        let source = raw.source()?;
        let (
            name,
            has_artwork,
            definition_id,
            definition_name,
            definition_available,
            source_version,
        ) = match source {
            Source::Npc(id) => {
                let n = self.by_npc.get(&id).and_then(|&i| self.npcs.get(i));
                (
                    n.map(|n| n.name.clone()),
                    n.is_some_and(|n| n.has_artwork),
                    None,
                    None,
                    None,
                    None,
                )
            }
            Source::Creature(id) => {
                let c = self.instance(&id);
                let d = c.and_then(|c| self.definition(&c.definition_id));
                (
                    c.map(|c| c.name.clone()),
                    c.is_some_and(|c| c.statblock.has_artwork()),
                    c.map(|c| c.definition_id.clone()),
                    d.map(|d| d.name.clone()),
                    c.map(|_| d.is_some()),
                    c.map(|c| c.source_version.clone()),
                )
            }
        };
        Ok(MarkerIdentity {
            id: raw.id.clone(),
            map_id: map.into(),
            source_kind: raw.source_kind.clone(),
            source_id: raw.source_id.clone(),
            available: name.is_some(),
            name,
            has_artwork,
            x: raw.x,
            y: raw.y,
            anchor: raw.anchor.clone(),
            footprint: raw.footprint,
            definition_id,
            definition_name,
            definition_available,
            source_version,
        })
    }
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct MarkerList {
    pub revision: u64,
    pub map_id: String,
    pub tokens: Vec<MarkerIdentity>,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct MarkerReply {
    pub revision: u64,
    pub token: MarkerIdentity,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct MarkerRemoveReply {
    pub revision: u64,
    pub removed: bool,
    pub token: MarkerIdentity,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum MarkerAck {
    Placed(MarkerReply),
    Removed(MarkerRemoveReply),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MapScope {
    pub campaign_id: String,
    pub revision: u64,
    pub map_id: String,
    pub epoch: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MapGuard {
    pub scope: MapScope,
    generation: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MarkerKey {
    pub map_id: String,
    pub token_id: String,
}
#[derive(Clone, Debug)]
pub(crate) struct AcceptedMap {
    scope: MapScope,
    raw: Value,
    markers: Vec<MarkerIdentity>,
    active: bool,
}
impl AcceptedMap {
    pub(crate) fn new(
        scope: MapScope,
        raw: Value,
        list: MarkerList,
        registry: &Registry,
        active: bool,
    ) -> Result<Self, String> {
        if !registry.matches(&scope.campaign_id, scope.revision)
            || !valid_id(&scope.map_id)
            || raw.get("id").and_then(Value::as_str) != Some(scope.map_id.as_str())
            || list.revision != scope.revision
            || list.map_id != scope.map_id
        {
            return Err("Marker map identity/revision differs from accepted registry.".into());
        }
        let tokens = raw
            .get("tokens")
            .and_then(Value::as_array)
            .ok_or("Missing map marker list.")?;
        if tokens.len() > MAX_RECORDS
            || tokens.len() != list.tokens.len()
            || raw["visibility"]["tokens"].as_object().is_none()
        {
            return Err("Invalid accepted map marker or visibility list.".into());
        }
        let mut ids = HashSet::new();
        for (raw_token, actual) in tokens.iter().zip(&list.tokens) {
            let token: RawMarker = serde_json::from_value(raw_token.clone())
                .map_err(|_| "Unsupported accepted marker shape.")?;
            if !token.valid()
                || !ids.insert(token.id.clone())
                || json!(token) != *raw_token
                || registry.marker_identity(&scope.map_id, &token)? != *actual
            {
                return Err("Marker list differs from exact map source/metadata.".into());
            }
        }
        Ok(Self {
            scope,
            raw,
            markers: list.tokens,
            active,
        })
    }
    pub(crate) fn scope(&self) -> &MapScope {
        &self.scope
    }
    pub(crate) fn raw(&self) -> &Value {
        &self.raw
    }
    pub(crate) fn markers(&self) -> &[MarkerIdentity] {
        &self.markers
    }
    pub(crate) fn active(&self) -> bool {
        self.active
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum MarkerAction {
    Place { source: Source, point: Point },
    Remove { key: MarkerKey },
}
#[derive(Clone, Debug, PartialEq)]
enum MarkerExpected {
    Place {
        raw: RawMarker,
        identity: MarkerIdentity,
    },
    Remove {
        identity: MarkerIdentity,
        index: usize,
    },
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MarkerSubmission {
    guard: MapGuard,
    action: MarkerAction,
    before: Value,
    expected: MarkerExpected,
    known_ids: HashSet<String>,
    expected_revision: u64,
}
impl MarkerSubmission {
    pub(crate) fn guard(&self) -> &MapGuard {
        &self.guard
    }
    pub(crate) fn original(&self) -> &Value {
        &self.before
    }
    pub(crate) fn expected_revision(&self) -> u64 {
        self.expected_revision
    }
    pub(crate) fn method(&self) -> &'static str {
        match self.action {
            MarkerAction::Place { .. } => "token.create",
            MarkerAction::Remove { .. } => "token.remove",
        }
    }
    pub(crate) fn params(&self) -> Value {
        let mut p =
            json!({"mapId":self.guard.scope.map_id,"expectedRevision":self.guard.scope.revision});
        match &self.action {
            MarkerAction::Place { source, point } => {
                p["sourceKind"] = json!(source.kind());
                p["sourceId"] = json!(source.id());
                p["x"] = json!(point.x);
                p["y"] = json!(point.y);
                // The exact artwork point is deliberate. If a future UI
                // offers snap, it must use the host's accepted snap query.
                p["snap"] = json!(false);
                p["anchor"] = json!("center");
                p["footprint"] = json!(1);
            }
            MarkerAction::Remove { key } => p["tokenId"] = json!(key.token_id),
        }
        p
    }
    pub(crate) fn validate_source(&self, map: &AcceptedMap, r: &Registry) -> Result<(), String> {
        if &build_marker(map, r, &self.guard, &self.action)? != self {
            return Err("Marker draft differs from accepted map/source.".into());
        }
        Ok(())
    }
    /// Independently compare exact full map readback at the acknowledged
    /// revision. No unrelated marker, party, visibility, image or map field
    /// may be changed; removal forgets only that marker's visibility entry.
    pub(crate) fn expected_map(&self, campaign: &str, ack: &MarkerAck) -> Result<Value, String> {
        if campaign != self.guard.scope.campaign_id {
            return Err("Marker acknowledgement belongs to another campaign.".into());
        }
        let mut raw = self.before.clone();
        match (&self.expected, ack) {
            (
                MarkerExpected::Place {
                    raw: expected,
                    identity,
                },
                MarkerAck::Placed(reply),
            ) => {
                let actual = &reply.token;
                if reply.revision != self.expected_revision
                    || !actual.raw().valid()
                    || self.known_ids.contains(&actual.id)
                {
                    return Err("Invalid allocated marker identity/revision.".into());
                }
                let mut predicted = identity.clone();
                predicted.id = actual.id.clone();
                if *actual != predicted {
                    return Err(
                        "Marker acknowledgement differs from explicit artwork point/source.".into(),
                    );
                }
                let mut expected = expected.clone();
                expected.id = actual.id.clone();
                raw["tokens"]
                    .as_array_mut()
                    .ok_or("Missing accepted map markers.")?
                    .push(json!(expected));
            }
            (MarkerExpected::Remove { identity, index }, MarkerAck::Removed(reply)) => {
                if reply.revision != self.expected_revision
                    || !reply.removed
                    || reply.token != *identity
                {
                    return Err("Marker removal acknowledgement differs.".into());
                }
                let markers = raw["tokens"]
                    .as_array_mut()
                    .ok_or("Missing accepted map markers.")?;
                if markers.get(*index) != Some(&json!(identity.raw())) {
                    return Err("Historical marker source changed.".into());
                }
                markers.remove(*index);
                raw["visibility"]["tokens"]
                    .as_object_mut()
                    .ok_or("Missing accepted marker visibility.")?
                    .remove(&identity.id);
            }
            _ => return Err("Marker acknowledgement method differs.".into()),
        }
        Ok(raw)
    }
    pub(crate) fn matches_readback(
        &self,
        campaign: &str,
        revision: u64,
        ack: &MarkerAck,
        raw: &Value,
    ) -> bool {
        revision == self.expected_revision
            && self
                .expected_map(campaign, ack)
                .is_ok_and(|expected| &expected == raw)
    }
}
fn build_marker(
    map: &AcceptedMap,
    r: &Registry,
    g: &MapGuard,
    a: &MarkerAction,
) -> Result<MarkerSubmission, String> {
    if !map.active || &g.scope != map.scope() || !r.matches(&g.scope.campaign_id, g.scope.revision)
    {
        return Err("Choose an active map and accepted marker catalog.".into());
    }
    let expected = match a {
        MarkerAction::Place { source, point } => {
            if !r.active_source(source) || !point.valid() || map.markers.len() >= MAX_RECORDS {
                return Err(
                    "Choose an active fictional source and a bounded artwork point.".into(),
                );
            }
            let raw = RawMarker {
                id: String::new(),
                source_kind: source.kind().into(),
                source_id: source.id().into(),
                x: point.x,
                y: point.y,
                anchor: "center".into(),
                footprint: 1,
            };
            let identity = r.marker_identity(&g.scope.map_id, &raw)?;
            MarkerExpected::Place { raw, identity }
        }
        MarkerAction::Remove { key } => {
            if key.map_id != g.scope.map_id {
                return Err("Marker belongs to another map.".into());
            }
            let index = map
                .markers
                .iter()
                .position(|m| m.id == key.token_id)
                .ok_or("Marker unavailable.")?;
            MarkerExpected::Remove {
                identity: map.markers[index].clone(),
                index,
            }
        }
    };
    Ok(MarkerSubmission {
        guard: g.clone(),
        action: a.clone(),
        before: map.raw.clone(),
        expected,
        known_ids: map.markers.iter().map(|m| m.id.clone()).collect(),
        expected_revision: g
            .scope
            .revision
            .checked_add(1)
            .ok_or("Revision exhausted.")?,
    })
}
/// Separate local marker review: no drag/preview callback itself submits.
pub(crate) struct MarkerDraft {
    scope: MapScope,
    generation: u64,
    action: Option<MarkerAction>,
    outstanding: Option<MapGuard>,
}
impl MarkerDraft {
    pub(crate) fn new(scope: MapScope) -> Self {
        Self {
            scope,
            generation: 0,
            action: None,
            outstanding: None,
        }
    }
    pub(crate) fn guard(&self) -> MapGuard {
        MapGuard {
            scope: self.scope.clone(),
            generation: self.generation,
        }
    }
    pub(crate) fn is_dirty(&self) -> bool {
        self.action.is_some()
    }
    pub(crate) fn pending(&self) -> Option<&MarkerAction> {
        self.action.as_ref()
    }
    fn ensure(&self, g: &MapGuard) -> Result<(), String> {
        if self.guard() == *g && self.outstanding.is_none() {
            Ok(())
        } else {
            Err("Stale or submitted marker draft.".into())
        }
    }
    fn bump(&mut self) -> Result<(), String> {
        self.generation = self
            .generation
            .checked_add(1)
            .ok_or("Marker generation exhausted.")?;
        Ok(())
    }
    pub(crate) fn arm(&mut self, g: &MapGuard) -> Result<(), String> {
        self.ensure(g)?;
        if self.action.is_some() {
            return Err("Resolve reviewed marker first.".into());
        }
        self.bump()
    }
    pub(crate) fn review(
        &mut self,
        g: &MapGuard,
        map: &AcceptedMap,
        r: &Registry,
        a: MarkerAction,
    ) -> Result<(), String> {
        self.ensure(g)?;
        build_marker(map, r, g, &a)?;
        self.bump()?;
        self.action = Some(a);
        Ok(())
    }
    pub(crate) fn cancel(&mut self, g: &MapGuard) -> Result<(), String> {
        self.ensure(g)?;
        self.bump()?;
        self.action = None;
        Ok(())
    }
    pub(crate) fn confirm(
        &mut self,
        g: &MapGuard,
        map: &AcceptedMap,
        r: &Registry,
    ) -> Result<MarkerSubmission, String> {
        self.ensure(g)?;
        let mut sub = build_marker(
            map,
            r,
            g,
            self.action
                .as_ref()
                .ok_or("Review a marker placement/removal.")?,
        )?;
        self.bump()?;
        sub.guard = self.guard();
        self.outstanding = Some(sub.guard.clone());
        Ok(sub)
    }
    pub(crate) fn rejected(&mut self, sub: &MarkerSubmission) -> Result<(), String> {
        if self.outstanding.as_ref() != Some(sub.guard()) {
            return Err("Stale marker rejection.".into());
        }
        self.bump()?;
        self.outstanding = None;
        Ok(())
    }
    pub(crate) fn accept(
        &mut self,
        sub: &MarkerSubmission,
        ack: &MarkerAck,
        next: &AcceptedMap,
    ) -> Result<(), String> {
        if self.outstanding.as_ref() != Some(sub.guard())
            || next.scope.campaign_id != self.scope.campaign_id
            || next.scope.map_id != self.scope.map_id
            || next.scope.epoch <= self.scope.epoch
            || !next.active
            || !sub.matches_readback(
                &next.scope.campaign_id,
                next.scope.revision,
                ack,
                next.raw(),
            )
        {
            return Err("Marker acknowledgement differs; preserve outstanding draft.".into());
        }
        *self = Self::new(next.scope.clone());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn definition(id: &str, version: &str) -> Definition {
        serde_json::from_value(json!({"id":id,"sourceId":"paper","sourceVersion":version,"name":"Paper Owl","statblock":{"fieldSetId":"custom","fieldSetVersion":2,"tokenImage":null,"data":{"future":{"colors":["violet",null]}}}})).unwrap()
    }
    fn instance(id: &str, d: &Definition) -> Instance {
        Instance {
            id: id.into(),
            definition_id: d.id.clone(),
            source_id: d.source_id.clone(),
            source_version: d.source_version.clone(),
            name: d.name.clone(),
            notes: " literal ".into(),
            statblock: d.statblock.clone(),
        }
    }
    fn registry(rev: u64) -> Registry {
        let d = definition("active", "2");
        Registry::new(
            "c".into(),
            rev,
            vec![definition("archived", "1"), d.clone()],
            vec![
                instance("same", &d),
                instance("historical", &definition("missing", "0")),
            ],
            vec![NpcChoice {
                id: "same".into(),
                name: "Paper Owl".into(),
                has_artwork: false,
                archived: false,
            }],
            (HashSet::from(["archived".into()]), HashSet::new()),
        )
        .unwrap()
    }
    fn scope(revision: u64) -> Scope {
        Scope {
            campaign_id: "c".into(),
            revision,
            epoch: 1,
        }
    }
    #[test]
    fn active_catalog_and_exact_creation() {
        let r = registry(2);
        let mut d = CreatureDraft::new(scope(2));
        assert!(
            d.review(
                &d.guard(),
                &r,
                CreatureAction::CreateDefinition {
                    source_id: "paper".into(),
                    source_version: "1".into(),
                    name: "Duplicate".into()
                }
            )
            .is_err()
        );
        assert!(
            d.review(
                &d.guard(),
                &r,
                CreatureAction::CreateInstance {
                    definition_id: "archived".into(),
                    name: None,
                    notes: None
                }
            )
            .is_err()
        );
        let stale = d.guard();
        d.review(
            &stale,
            &r,
            CreatureAction::CreateInstance {
                definition_id: "active".into(),
                name: Some("  Moon Sprite  ".into()),
                notes: Some(" literal 🦉 ".into()),
            },
        )
        .unwrap();
        assert!(d.confirm(&stale, &r).is_err());
        let sub = d.confirm(&d.guard(), &r).unwrap();
        assert!(d.cancel(&d.guard()).is_err());
        sub.validate_source(&r).unwrap();
        let mut c = instance("new", r.definition("active").unwrap());
        c.name = "Moon Sprite".into();
        c.notes = " literal 🦉 ".into();
        let mut ack = InstanceReply {
            revision: 3,
            instance: c.clone(),
        };
        assert!(sub.matches_instance("c", &ack));
        ack.instance.statblock.data = json!({});
        assert!(!sub.matches_instance("c", &ack));
        ack.instance = c.clone();
        let mut cases = r.instances.clone();
        cases.push(c);
        let next = Registry::new(
            "c".into(),
            3,
            r.definitions.clone(),
            cases,
            r.npcs.clone(),
            (r.archived_definitions.clone(), r.archived_instances.clone()),
        )
        .unwrap();
        assert!(
            d.accept(&sub, &CreatureAck::Instance(ack.clone()), scope(3), &next)
                .is_err()
        );
        d.accept(
            &sub,
            &CreatureAck::Instance(ack),
            Scope {
                epoch: 2,
                ..scope(3)
            },
            &next,
        )
        .unwrap();
        assert!(!d.is_dirty());
    }
    #[test]
    fn historical_instance_notes_and_noop() {
        let r = registry(5);
        let mut draft = CreatureDraft::new(scope(5));
        draft
            .review(
                &draft.guard(),
                &r,
                CreatureAction::UpdateInstance {
                    instance_id: "historical".into(),
                    name: None,
                    notes: Some("literal\n".into()),
                },
            )
            .unwrap();
        let sub = draft.confirm(&draft.guard(), &r).unwrap();
        let mut expected = r.instance("historical").unwrap().clone();
        expected.notes = "literal\n".into();
        assert!(sub.matches_instance(
            "c",
            &InstanceReply {
                revision: 6,
                instance: expected.clone()
            }
        ));
        expected.definition_id = "active".into();
        assert!(!sub.matches_instance(
            "c",
            &InstanceReply {
                revision: 6,
                instance: expected
            }
        ));
        draft.rejected(&sub).unwrap();
        let retry = draft.confirm(&draft.guard(), &r).unwrap();
        assert_ne!(sub.guard(), retry.guard());
        assert!(draft.rejected(&sub).is_err());
        draft.rejected(&retry).unwrap();
        draft
            .review(
                &draft.guard(),
                &r,
                CreatureAction::UpdateInstance {
                    instance_id: "historical".into(),
                    name: Some(" Paper Owl ".into()),
                    notes: None,
                },
            )
            .unwrap();
        assert_eq!(
            draft
                .confirm(&draft.guard(), &r)
                .unwrap()
                .expected_revision(),
            5
        );
    }
    fn map(r: &Registry, raw: Value, epoch: u64) -> AcceptedMap {
        let scope = MapScope {
            campaign_id: "c".into(),
            revision: r.revision,
            map_id: "m".into(),
            epoch,
        };
        let tokens = raw["tokens"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| {
                r.marker_identity("m", &serde_json::from_value(v.clone()).unwrap())
                    .unwrap()
            })
            .collect();
        AcceptedMap::new(
            scope,
            raw,
            MarkerList {
                revision: r.revision,
                map_id: "m".into(),
                tokens,
            },
            r,
            true,
        )
        .unwrap()
    }
    #[test]
    fn exact_marker_identity_and_readback() {
        let raw = json!({"id":"m","tokens":[{"id":"old","sourceKind":"creature","sourceId":"gone","x":0.2,"y":0.3,"anchor":"center","footprint":1}],"visibility":{"tokens":{"old":{"visible":true},"unrelated":{"visible":false}}},"party":{"x":0.51,"y":0.39},"future":{"colors":[1,null]}});
        let r = registry(5);
        let before = map(&r, raw.clone(), 1);
        let mut draft = MarkerDraft::new(before.scope().clone());
        assert!(
            draft
                .review(
                    &draft.guard(),
                    &before,
                    &r,
                    MarkerAction::Place {
                        source: Source::Npc("same".into()),
                        point: Point { x: -0.1, y: 0.2 }
                    }
                )
                .is_err()
        );
        assert!(
            draft
                .review(
                    &draft.guard(),
                    &before,
                    &r,
                    MarkerAction::Remove {
                        key: MarkerKey {
                            map_id: "other".into(),
                            token_id: "old".into()
                        }
                    }
                )
                .is_err()
        );
        draft
            .review(
                &draft.guard(),
                &before,
                &r,
                MarkerAction::Place {
                    source: Source::Creature("same".into()),
                    point: Point { x: 0.4, y: 0.6 },
                },
            )
            .unwrap();
        let sub = draft.confirm(&draft.guard(), &before, &r).unwrap();
        assert_eq!(sub.params()["sourceKind"], "creature");
        assert_eq!(sub.params()["snap"], false);
        let mut token = r
            .marker_identity(
                "m",
                &RawMarker {
                    id: "new".into(),
                    source_kind: "creature".into(),
                    source_id: "same".into(),
                    x: 0.4,
                    y: 0.6,
                    anchor: "center".into(),
                    footprint: 1,
                },
            )
            .unwrap();
        token.source_kind = "npc".into();
        assert!(
            sub.expected_map(
                "c",
                &MarkerAck::Placed(MarkerReply {
                    revision: 6,
                    token: token.clone()
                })
            )
            .is_err()
        );
        token.source_kind = "creature".into();
        let ack = MarkerAck::Placed(MarkerReply { revision: 6, token });
        let expected = sub.expected_map("c", &ack).unwrap();
        assert_eq!(expected["party"], raw["party"]);
        assert_eq!(expected["visibility"], raw["visibility"]);
        let r2 = registry(6);
        let next = map(&r2, expected, 2);
        draft.accept(&sub, &ack, &next).unwrap();
        draft
            .review(
                &draft.guard(),
                &next,
                &r2,
                MarkerAction::Remove {
                    key: MarkerKey {
                        map_id: "m".into(),
                        token_id: "old".into(),
                    },
                },
            )
            .unwrap();
        let remove = draft.confirm(&draft.guard(), &next, &r2).unwrap();
        assert!(!next.markers()[0].available);
        let ack = MarkerAck::Removed(MarkerRemoveReply {
            revision: 7,
            removed: true,
            token: next.markers()[0].clone(),
        });
        let expected = remove.expected_map("c", &ack).unwrap();
        assert_eq!(
            expected["visibility"]["tokens"],
            json!({"unrelated":{"visible":false}})
        );
        assert_eq!(expected["party"], raw["party"]);
        assert_eq!(expected["future"], raw["future"]);
        assert_eq!(expected["tokens"].as_array().unwrap().len(), 1);
    }
}

#[cfg(test)]
mod cli_tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Write},
        process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    };
    struct Host {
        child: Child,
        input: ChildStdin,
        output: BufReader<ChildStdout>,
        id: u64,
    }
    impl Drop for Host {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
    impl Host {
        fn call(&mut self, method: &str, params: Value) -> Value {
            self.id += 1;
            writeln!(
                self.input,
                "{}",
                json!({"jsonrpc":"2.0","id":self.id,"method":method,"params":params})
            )
            .unwrap();
            self.input.flush().unwrap();
            let mut line = String::new();
            assert!(self.output.read_line(&mut line).unwrap() > 0);
            let row: Value = serde_json::from_str(&line).unwrap();
            assert_eq!(row["id"], self.id);
            row.get("result")
                .unwrap_or_else(|| panic!("{method}: {row}"))
                .clone()
        }
        fn registry(&mut self) -> Registry {
            let snap = self.call("campaign.inspect", json!({}));
            let c = &snap["campaign"];
            let registry = Registry::new(
                c["id"].as_str().unwrap().into(),
                snap["revision"].as_u64().unwrap(),
                serde_json::from_value(c["creatureDefinitions"].clone()).unwrap(),
                serde_json::from_value(c["creatureInstances"].clone()).unwrap(),
                Vec::new(),
                (HashSet::new(), HashSet::new()),
            )
            .unwrap();
            let definitions =
                serde_json::from_value(self.call("creature.definition.list", json!({}))).unwrap();
            let instances =
                serde_json::from_value(self.call("creature.instance.list", json!({}))).unwrap();
            registry.verify_lists(&definitions, &instances).unwrap();
            registry
        }
        fn map(&mut self, r: &Registry, map_id: &str, epoch: u64) -> AcceptedMap {
            let raw = self.call("map.get", json!({"mapId":map_id}));
            assert_eq!(raw["revision"], r.revision);
            let list =
                serde_json::from_value(self.call("token.list", json!({"mapId":map_id}))).unwrap();
            AcceptedMap::new(
                MapScope {
                    campaign_id: r.campaign_id.clone(),
                    revision: r.revision,
                    map_id: map_id.into(),
                    epoch,
                },
                raw["map"].clone(),
                list,
                r,
                true,
            )
            .unwrap()
        }
    }
    #[test]
    fn actual_host_creature_and_fictional_markers() {
        let Ok(host) = std::env::var("CAMPAIGN_HOST") else {
            return;
        };
        let mut child = Command::new(host)
            .arg("serve")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let input = child.stdin.take().unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        let mut h = Host {
            child,
            input,
            output,
            id: 0,
        };
        let made = h.call(
            "campaign.new",
            json!({"name":"Synthetic creature catalog","expectedRevision":0}),
        );
        let made=h.call("creature.definition.create",json!({"sourceId":"paper","sourceVersion":"1","name":"Paper Owl","statblock":{"fieldSetId":"custom","fieldSetVersion":2,"tokenImage":null,"data":{"future":{"color":"violet","labels":[1,null]}}},"expectedRevision":made["revision"]}));
        let definition: Definition = serde_json::from_value(made["definition"].clone()).unwrap();
        let mut r = h.registry();
        let mut draft = CreatureDraft::new(Scope {
            campaign_id: r.campaign_id.clone(),
            revision: r.revision,
            epoch: 1,
        });
        draft
            .review(
                &draft.guard(),
                &r,
                CreatureAction::CreateInstance {
                    definition_id: definition.id.clone(),
                    name: Some(" Moon Sprite ".into()),
                    notes: Some(" private note 🦉 ".into()),
                },
            )
            .unwrap();
        let sub = draft.confirm(&draft.guard(), &r).unwrap();
        sub.validate_source(&r).unwrap();
        let ack: InstanceReply =
            serde_json::from_value(h.call(sub.method(), sub.params())).unwrap();
        let id = ack.instance.id.clone();
        assert_eq!(ack.instance.statblock, definition.statblock);
        r = h.registry();
        draft
            .accept(
                &sub,
                &CreatureAck::Instance(ack),
                Scope {
                    campaign_id: r.campaign_id.clone(),
                    revision: r.revision,
                    epoch: 2,
                },
                &r,
            )
            .unwrap();
        draft
            .review(
                &draft.guard(),
                &r,
                CreatureAction::UpdateInstance {
                    instance_id: id.clone(),
                    name: Some(" Star Scribe ".into()),
                    notes: None,
                },
            )
            .unwrap();
        let sub = draft.confirm(&draft.guard(), &r).unwrap();
        let ack: InstanceReply =
            serde_json::from_value(h.call(sub.method(), sub.params())).unwrap();
        r = h.registry();
        assert_eq!(ack.instance.notes, " private note 🦉 ");
        draft
            .accept(
                &sub,
                &CreatureAck::Instance(ack),
                Scope {
                    campaign_id: r.campaign_id.clone(),
                    revision: r.revision,
                    epoch: 3,
                },
                &r,
            )
            .unwrap();
        draft
            .review(
                &draft.guard(),
                &r,
                CreatureAction::CreateDefinition {
                    source_id: " blank ".into(),
                    source_version: "v1".into(),
                    name: "Cloud Sprite".into(),
                },
            )
            .unwrap();
        let sub = draft.confirm(&draft.guard(), &r).unwrap();
        let ack: DefinitionReply =
            serde_json::from_value(h.call(sub.method(), sub.params())).unwrap();
        r = h.registry();
        draft
            .accept(
                &sub,
                &CreatureAck::Definition(ack),
                Scope {
                    campaign_id: r.campaign_id.clone(),
                    revision: r.revision,
                    epoch: 4,
                },
                &r,
            )
            .unwrap();
        let res=h.call("map.create",json!({"name":"Fictional paper artwork","kind":"Dungeon","image":{"type":"img","url":"data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAFklEQVR4nGOQS9nyH4T/MzCAMQPpAgBxxCGZy1uojAAAAABJRU5ErkJggg=="},"width":4,"height":4,"party":{"x":0.25,"y":0.75},"expectedRevision":r.revision}));
        let mid = res["map"]["id"].as_str().unwrap().to_owned();
        r = h.registry();
        let original = h.map(&r, &mid, 1);
        let mut markers = MarkerDraft::new(original.scope().clone());
        markers
            .review(
                &markers.guard(),
                &original,
                &r,
                MarkerAction::Place {
                    source: Source::Creature(id),
                    point: Point { x: 0.31, y: 0.64 },
                },
            )
            .unwrap();
        let sub = markers.confirm(&markers.guard(), &original, &r).unwrap();
        let placed: MarkerReply =
            serde_json::from_value(h.call(sub.method(), sub.params())).unwrap();
        let key = MarkerKey {
            map_id: mid.clone(),
            token_id: placed.token.id.clone(),
        };
        r = h.registry();
        let map = h.map(&r, &mid, 2);
        markers
            .accept(&sub, &MarkerAck::Placed(placed), &map)
            .unwrap();
        assert_eq!(map.raw()["party"], original.raw()["party"]);
        assert_eq!(map.raw()["visibility"], original.raw()["visibility"]);
        markers
            .review(&markers.guard(), &map, &r, MarkerAction::Remove { key })
            .unwrap();
        let sub = markers.confirm(&markers.guard(), &map, &r).unwrap();
        let removed: MarkerRemoveReply =
            serde_json::from_value(h.call(sub.method(), sub.params())).unwrap();
        r = h.registry();
        let map = h.map(&r, &mid, 3);
        markers
            .accept(&sub, &MarkerAck::Removed(removed), &map)
            .unwrap();
        assert_eq!(map.raw(), original.raw());
        let snapshot = h.call("campaign.inspect", json!({}));
        assert_eq!(
            snapshot["campaign"]["partyKnowledge"],
            json!({"factionIds":[],"npcIds":[]})
        );
        assert_eq!(h.call("presentation.live", json!({})), Value::Null);
    }
}

use rune::{El, InputBudget, TextEdit, TextStyle, col, color::hex, row, text, text_input};
use rune_kit::{Button, ButtonVariant, Kit};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum FormKind {
    NewDefinition,
    NewInstance(String),
    EditInstance(String),
}
#[derive(Clone, Copy)]
pub(crate) enum FormField {
    SourceId,
    Version,
    Name,
    Notes,
}
pub(crate) struct Composer {
    draft: CreatureDraft,
    form: Option<FormKind>,
    definition_page: usize,
    instance_page: usize,
    source: TextEdit,
    version: TextEdit,
    name: TextEdit,
    notes: TextEdit,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum FormEvent {
    Open(FormKind),
    DefinitionPage(usize),
    InstancePage(usize),
    Review,
    Confirm,
    Cancel,
}
fn bounded_edit(s: impl AsRef<str>, max: usize) -> TextEdit {
    TextEdit::new(s.as_ref()).with_input_budget(InputBudget::chars(max))
}
impl Composer {
    pub(crate) fn new(scope: Scope) -> Self {
        Self {
            draft: CreatureDraft::new(scope),
            form: None,
            definition_page: 0,
            instance_page: 0,
            source: bounded_edit("", MAX_ID),
            version: bounded_edit("", MAX_ID),
            name: bounded_edit("", MAX_NAME),
            notes: bounded_edit("", MAX_NOTES),
        }
    }
    pub(crate) fn guard(&self) -> Guard {
        self.draft.guard()
    }
    pub(crate) fn dirty(&self) -> bool {
        self.form.is_some() || self.draft.is_dirty()
    }
    pub(crate) fn in_flight(&self) -> bool {
        self.draft.outstanding.is_some()
    }
    fn field(&self, which: FormField) -> &TextEdit {
        match which {
            FormField::SourceId => &self.source,
            FormField::Version => &self.version,
            FormField::Name => &self.name,
            FormField::Notes => &self.notes,
        }
    }
    /// Call only after fresh adapter checks of the same host generation,
    /// campaign/revision, editor scope, input admission and mount identity.
    /// A stale callback must go to adapter-owned recovery scratch.
    pub(crate) fn input(&mut self, g: &Guard, which: FormField) -> Option<&mut TextEdit> {
        self.draft.ensure(g).ok()?;
        if self.form.is_none() || self.draft.is_dirty() {
            return None;
        }
        match (&self.form, which) {
            (Some(FormKind::NewDefinition), FormField::SourceId) => Some(&mut self.source),
            (Some(FormKind::NewDefinition), FormField::Version) => Some(&mut self.version),
            (Some(_), FormField::Name) => Some(&mut self.name),
            (Some(FormKind::NewInstance(_) | FormKind::EditInstance(_)), FormField::Notes) => {
                Some(&mut self.notes)
            }
            _ => None,
        }
    }
    pub(crate) fn retained_kind(&self) -> Option<&FormKind> {
        self.form.as_ref()
    }
    pub(crate) fn retained(&self) -> [(String, Option<String>); 4] {
        [
            FormField::SourceId,
            FormField::Version,
            FormField::Name,
            FormField::Notes,
        ]
        .map(|f| {
            let e = self.field(f);
            (e.text.clone(), e.preedit().map(|(s, _)| s.into()))
        })
    }
    pub(crate) fn event(
        &mut self,
        g: &Guard,
        r: &Registry,
        event: FormEvent,
    ) -> Result<Option<CreatureSubmission>, String> {
        self.draft.ensure(g)?;
        if !r.matches(&g.scope.campaign_id, g.scope.revision) {
            return Err("Creature catalog changed.".into());
        }
        match event {
            FormEvent::DefinitionPage(page) | FormEvent::InstancePage(page) => {
                if self.dirty() {
                    return Err("Resolve current draft before browsing.".into());
                }
                let definition = matches!(event, FormEvent::DefinitionPage(_));
                let count = if definition {
                    r.active_definitions().count()
                } else {
                    r.active_instances().count()
                };
                if page > count.saturating_sub(1) / PAGE_SIZE {
                    return Err("Directory page unavailable.".into());
                }
                self.draft.bump()?;
                if definition {
                    self.definition_page = page;
                } else {
                    self.instance_page = page;
                }
            }
            FormEvent::Open(kind) => {
                if self.dirty() {
                    return Err("Discard or resolve current draft first.".into());
                }
                let (name, notes) = match &kind {
                    FormKind::NewDefinition => (String::new(), String::new()),
                    FormKind::NewInstance(id) => (
                        r.definition(id)
                            .filter(|_| r.definition_active(id))
                            .ok_or("Active definition unavailable.")?
                            .name
                            .clone(),
                        String::new(),
                    ),
                    FormKind::EditInstance(id) => {
                        let c = r
                            .instance(id)
                            .filter(|_| r.instance_active(id))
                            .ok_or("Active instance unavailable.")?;
                        (c.name.clone(), c.notes.clone())
                    }
                };
                self.draft.bump()?;
                self.source = bounded_edit("", MAX_ID);
                self.version = bounded_edit("", MAX_ID);
                self.name = bounded_edit(name, MAX_NAME);
                self.notes = bounded_edit(notes, MAX_NOTES);
                self.form = Some(kind);
            }
            FormEvent::Review => {
                if self.draft.is_dirty() {
                    return Err("Already reviewed.".into());
                }
                if [
                    FormField::SourceId,
                    FormField::Version,
                    FormField::Name,
                    FormField::Notes,
                ]
                .iter()
                .any(|f| self.field(*f).is_composing())
                {
                    return Err("Finish text composition before review.".into());
                }
                let name = self.name.text.clone();
                let notes = self.notes.text.clone();
                let a = match self.form.as_ref().ok_or("Open a draft.")? {
                    FormKind::NewDefinition => CreatureAction::CreateDefinition {
                        source_id: self.source.text.clone(),
                        source_version: self.version.text.clone(),
                        name,
                    },
                    FormKind::NewInstance(id) => CreatureAction::CreateInstance {
                        definition_id: id.clone(),
                        name: Some(name),
                        notes: Some(notes),
                    },
                    FormKind::EditInstance(id) => CreatureAction::UpdateInstance {
                        instance_id: id.clone(),
                        name: Some(name),
                        notes: Some(notes),
                    },
                };
                self.draft.review(g, r, a)?;
            }
            FormEvent::Confirm => return self.draft.confirm(g, r).map(Some),
            FormEvent::Cancel => {
                self.draft.cancel(g)?;
                self.form = None;
                self.source = bounded_edit("", MAX_ID);
                self.version = bounded_edit("", MAX_ID);
                self.name = bounded_edit("", MAX_NAME);
                self.notes = bounded_edit("", MAX_NOTES);
            }
        }
        Ok(None)
    }
    pub(crate) fn accept(
        &mut self,
        sub: &CreatureSubmission,
        ack: &CreatureAck,
        next: Scope,
        registry: &Registry,
    ) -> Result<(), String> {
        self.draft.accept(sub, ack, next.clone(), registry)?;
        *self = Self::new(next);
        Ok(())
    }
    pub(crate) fn rejected(&mut self, sub: &CreatureSubmission) -> Result<(), String> {
        self.draft.rejected(sub)
    }
}
fn tint(s: &str) -> rune::Color {
    hex(s).expect("static color")
}
fn subtle(s: impl Into<String>) -> El {
    text(s)
        .font(TextStyle::new(13., 400.))
        .color(tint("#a9bbc0"))
        .wrap()
}

/// GM-only metadata form. Dynamic adapter admission is mandatory for every
/// event/input (captured guards alone are not permission), including late IME.
/// Raw fields are retained in accepted records, not copied into any public text.
#[derive(Clone, Copy)]
pub(crate) struct ViewAdmission {
    pub actions_blocked: bool,
    pub input_blocked: bool,
}
pub(crate) fn composer_view<S: 'static>(
    composer: &Composer,
    r: &Registry,
    kit: &Kit,
    prefix: &str,
    admission: ViewAdmission,
    lens: impl for<'a> Fn(&'a mut S, &Guard, FormField) -> &'a mut TextEdit + Clone + 'static,
    emit: impl Fn(&mut S, Guard, FormEvent) + Clone + 'static,
) -> El {
    let guard = composer.guard();
    let blocked = admission.actions_blocked
        || composer.in_flight()
        || !r.matches(&guard.scope.campaign_id, guard.scope.revision);
    let button = |suffix: &str, title: &str, event: FormEvent| {
        let g = guard.clone();
        let emit = emit.clone();
        Button::new(title)
            .variant(ButtonVariant::Ghost)
            .disabled(blocked)
            .on_press(move |s| emit(s, g.clone(), event.clone()))
            .build(kit)
            .key(format!("{prefix}-{suffix}"))
    };
    let input = |suffix: &str, title: &str, which: FormField, multi: bool| {
        let g = guard.clone();
        let lens = lens.clone();
        let t = text_input(composer.field(which), rune::tok::type_::BODY)
            .label(title)
            .key(format!("{prefix}-{suffix}"))
            .w_full()
            .min_h(if multi { 90. } else { 34. })
            .padding(8.)
            .fill(tint("#26343c"))
            .color(tint("#e8e3d8"))
            .max_len(match which {
                FormField::SourceId | FormField::Version => MAX_ID,
                FormField::Name => MAX_NAME,
                FormField::Notes => MAX_NOTES,
            })
            .on_edit(move |s| lens(s, &g, which));
        let t = if multi {
            t.return_inserts_newline(true)
        } else {
            t.single_line()
        };
        if admission.input_blocked
            || composer.in_flight()
            || !r.matches(&guard.scope.campaign_id, guard.scope.revision)
        {
            t.inert()
        } else {
            t
        }
    };
    let mut panel=col().w_full().min_w(0.).gap(8.).padding(8.).child(text("Fictional creatures · GM only").font(TextStyle::new(16.,600.))).child(subtle("Definitions preserve immutable source ID and version; instances copy their accepted custom data. No automatic map placement or public reveal."));
    if let Some(a) = composer.draft.pending() {
        panel = panel.child(subtle(match a {
            CreatureAction::CreateDefinition {
                source_id,
                source_version,
                name,
            } => format!(
                "Create definition: {} ({}/{})",
                label(name),
                label(source_id),
                label(source_version)
            ),
            CreatureAction::CreateInstance {
                definition_id,
                name,
                ..
            } => format!(
                "Create instance: {} from exact definition {}",
                label(name.as_deref().unwrap_or("")),
                label(definition_id)
            ),
            CreatureAction::UpdateInstance {
                instance_id, name, ..
            } => format!(
                "Update instance: {} ({})",
                label(name.as_deref().unwrap_or("")),
                label(instance_id)
            ),
        }));
        if let CreatureAction::CreateInstance { notes: Some(n), .. }
        | CreatureAction::UpdateInstance { notes: Some(n), .. } = a
        {
            panel = panel.child(text(n).selectable(true).wrap());
        }
        return panel.child(
            row()
                .gap(6.)
                .child(button("confirm", "Confirm one edit", FormEvent::Confirm))
                .child(button("cancel", "Discard draft", FormEvent::Cancel)),
        );
    }
    if let Some(kind) = &composer.form {
        match kind {
            FormKind::NewDefinition => {
                panel = panel
                    .child(input("source", "Source ID", FormField::SourceId, false))
                    .child(input(
                        "version",
                        "Source version",
                        FormField::Version,
                        false,
                    ));
            }
            FormKind::NewInstance(id) => {
                panel = panel.child(subtle(format!("Definition ID: {}", label(id))));
            }
            FormKind::EditInstance(id) => {
                panel = panel.child(subtle(format!("Instance ID: {}", label(id))));
                if let Some(c) = r.instance(id) {
                    panel = panel.child(subtle(format!(
                        "Historical source {}/{} · definition {}{}",
                        label(&c.source_id),
                        label(&c.source_version),
                        label(&c.definition_id),
                        if r.definition_active(&c.definition_id) {
                            ""
                        } else {
                            " (not active)"
                        }
                    )));
                }
            }
        }
        panel = panel.child(input("name", "Name", FormField::Name, false));
        if !matches!(kind, FormKind::NewDefinition) {
            panel = panel.child(input("notes", "Private notes", FormField::Notes, true));
        }
        return panel.child(
            row()
                .gap(6.)
                .child(button("review", "Review edit", FormEvent::Review))
                .child(button("cancel", "Discard draft", FormEvent::Cancel)),
        );
    }
    panel = panel
        .child(button(
            "new-definition",
            "New blank definition",
            FormEvent::Open(FormKind::NewDefinition),
        ))
        .child(text("Active definitions").font(TextStyle::new(14., 600.)));
    let definition_pages = r.active_definitions().count().saturating_sub(1) / PAGE_SIZE;
    panel = panel.child(subtle(format!(
        "Page {} of {}",
        composer.definition_page + 1,
        definition_pages + 1
    )));
    if composer.definition_page > 0 {
        panel = panel.child(button(
            "definition-previous",
            "Previous definitions",
            FormEvent::DefinitionPage(composer.definition_page - 1),
        ));
    }
    if composer.definition_page < definition_pages {
        panel = panel.child(button(
            "definition-next",
            "More definitions",
            FormEvent::DefinitionPage(composer.definition_page + 1),
        ));
    }
    for (i, d) in r
        .active_definitions()
        .enumerate()
        .skip(composer.definition_page * PAGE_SIZE)
        .take(PAGE_SIZE)
    {
        panel = panel.child(button(
            &format!("definition-{i}"),
            &format!(
                "{} · {}/{} · {} (new instance)",
                label(&d.name),
                label(&d.source_id),
                label(&d.source_version),
                label(&d.id)
            ),
            FormEvent::Open(FormKind::NewInstance(d.id.clone())),
        ));
    }
    panel = panel.child(text("Active instances").font(TextStyle::new(14., 600.)));
    let instance_pages = r.active_instances().count().saturating_sub(1) / PAGE_SIZE;
    panel = panel.child(subtle(format!(
        "Page {} of {}",
        composer.instance_page + 1,
        instance_pages + 1
    )));
    if composer.instance_page > 0 {
        panel = panel.child(button(
            "instance-previous",
            "Previous instances",
            FormEvent::InstancePage(composer.instance_page - 1),
        ));
    }
    if composer.instance_page < instance_pages {
        panel = panel.child(button(
            "instance-next",
            "More instances",
            FormEvent::InstancePage(composer.instance_page + 1),
        ));
    }
    for (i, c) in r
        .active_instances()
        .enumerate()
        .skip(composer.instance_page * PAGE_SIZE)
        .take(PAGE_SIZE)
    {
        panel = panel.child(button(
            &format!("instance-{i}"),
            &format!("{} · {} (edit)", label(&c.name), label(&c.id)),
            FormEvent::Open(FormKind::EditInstance(c.id.clone())),
        ));
    }
    panel
}

#[cfg(test)]
mod view_tests {
    use super::*;
    use rune::{Cx, Env, Runtime};
    struct Fixture {
        composer: Composer,
        registry: Registry,
        scratch: TextEdit,
        blocked: bool,
        submitted: Option<CreatureSubmission>,
    }
    fn view(s: &Fixture, _: &mut Cx<Fixture>) -> El {
        composer_view(
            &s.composer,
            &s.registry,
            &Kit::neutral(true),
            "creature",
            ViewAdmission {
                actions_blocked: s.blocked,
                input_blocked: false,
            },
            |s: &mut Fixture, g, f| s.composer.input(g, f).unwrap_or(&mut s.scratch),
            |s, g, e| {
                if !s.blocked {
                    s.submitted = s.composer.event(&g, &s.registry, e).unwrap();
                }
            },
        )
    }
    fn settle(rt: &mut Runtime<Fixture>) {
        for _ in 0..60 {
            if !rt.frame(1. / 60.) && !rt.has_pending_input() {
                break;
            }
        }
    }
    fn click(rt: &mut Runtime<Fixture>, key: &str) {
        let (x, y) = rt.find(key).unwrap();
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle(rt);
    }
    #[test]
    fn actual_rune_explicit_review_confirm_and_ime() {
        let r = Registry::new(
            "c".into(),
            1,
            vec![],
            vec![],
            vec![],
            (HashSet::new(), HashSet::new()),
        )
        .unwrap();
        let mut rt = Runtime::new(
            Fixture {
                composer: Composer::new(Scope {
                    campaign_id: "c".into(),
                    revision: 1,
                    epoch: 1,
                }),
                registry: r,
                scratch: TextEdit::new(""),
                blocked: false,
                submitted: None,
            },
            view,
            (850., 650.),
            Env::new(true, 1.),
        );
        settle(&mut rt);
        click(&mut rt, "creature-new-definition");
        click(&mut rt, "creature-source");
        rt.paste("paper");
        settle(&mut rt);
        click(&mut rt, "creature-version");
        rt.paste("1");
        settle(&mut rt);
        click(&mut rt, "creature-name");
        rt.paste("Moon");
        settle(&mut rt);
        rt.state.blocked = true;
        rt.invalidate();
        settle(&mut rt);
        rt.paste(" Sprite");
        settle(&mut rt);
        rt.ime(rune::Ime::Preedit("🦉".into(), None, Vec::new()));
        settle(&mut rt);
        let g = rt.state.composer.guard();
        assert!(
            rt.state
                .composer
                .event(&g, &rt.state.registry, FormEvent::Review)
                .is_err()
        );
        assert_eq!(rt.state.composer.retained()[2].1.as_deref(), Some("🦉"));
        assert!(rt.state.submitted.is_none());
        rt.ime(rune::Ime::Commit("🦉".into()));
        settle(&mut rt);
        rt.state.blocked = false;
        rt.invalidate();
        settle(&mut rt);
        click(&mut rt, "creature-review");
        assert!(rt.state.submitted.is_none());
        assert!(rt.state.composer.input(&g, FormField::Name).is_none());
        click(&mut rt, "creature-confirm");
        let sub = rt.state.submitted.as_ref().unwrap();
        assert_eq!(sub.params()["name"], "Moon Sprite🦉");
        assert_eq!(sub.params()["statblock"]["data"], json!({}));
        assert!(rt.state.composer.in_flight());
    }
}

pub(crate) struct MarkerAdmission {
    pub(crate) armed: bool,
    pub(crate) pages: (usize, usize),
    pub(crate) blocked: bool,
    pub(crate) dirty: bool,
}
/// GM-only decorative artwork markers, independent of game mechanics.
pub(crate) fn marker_view(
    draft: &MarkerDraft,
    registry: &Registry,
    map: &AcceptedMap,
    kit: &Kit,
    admission: MarkerAdmission,
) -> El {
    use crate::state::State;
    let MarkerAdmission {
        armed,
        pages,
        blocked,
        dirty,
    } = admission;
    let g = draft.guard();
    let button = |key: String, title: String, disabled: bool, on_press: Box<dyn Fn(&mut State)>| {
        Button::new(title)
            .variant(ButtonVariant::Ghost)
            .disabled(blocked || disabled)
            .on_press(move |s| on_press(s))
            .build(kit)
            .key(key)
    };
    let mut panel = col().w_full().min_w(0.).gap(6.).padding(8.)
        .child(text("Private decorative markers").font(TextStyle::new(16.,600.)))
        .child(subtle("Only explicit confirmation changes this artwork map. Nothing is revealed or saved automatically."));
    if let Some(action) = draft.pending() {
        let message = match action {
            MarkerAction::Place { source, point } => format!(
                "Place {} {} at artwork point {:.3}, {:.3}",
                source.kind(),
                label(source.id()),
                point.x,
                point.y
            ),
            MarkerAction::Remove { key } => {
                format!("Remove marker {} from this map only", label(&key.token_id))
            }
        };
        let confirm_g = g.clone();
        let cancel_g = g.clone();
        return panel
            .child(subtle(message))
            .child(button(
                "marker-confirm".into(),
                "Confirm one marker edit".into(),
                false,
                Box::new(move |s| s.marker_confirm(&confirm_g)),
            ))
            .child(button(
                "marker-cancel".into(),
                "Cancel marker draft".into(),
                false,
                Box::new(move |s| s.marker_cancel(&cancel_g)),
            ));
    }
    if armed {
        let g = g.clone();
        return panel
            .child(subtle("Click the artwork to stage a marker ghost."))
            .child(button(
                "marker-cancel".into(),
                "Cancel placement".into(),
                false,
                Box::new(move |s| s.marker_cancel(&g)),
            ));
    }
    let sources = registry.active_sources();
    panel = panel.child(subtle(
        "Choose an exact active fictional source, then click the artwork.",
    ));
    for (i, (source, name)) in sources.iter().enumerate().skip(pages.0 * 12).take(12) {
        let source = source.clone();
        let g = g.clone();
        panel = panel.child(button(
            format!("marker-source-{i}"),
            format!("{} · {} · {}", source.kind(), name, label(source.id())),
            dirty,
            Box::new(move |s| s.marker_arm(&g, source.clone())),
        ));
    }
    let page_row = |sources: bool, page: usize, len: usize| {
        let a = g.clone();
        let b = g.clone();
        row()
            .gap(6.)
            .child(button(
                format!("marker-page-{sources}-previous"),
                "Previous".into(),
                dirty || page == 0,
                Box::new(move |s| s.marker_page(&a, sources, page.saturating_sub(1))),
            ))
            .child(subtle(format!("Page {}", page + 1)))
            .child(button(
                format!("marker-page-{sources}-next"),
                "Next".into(),
                dirty || (page + 1) * 12 >= len,
                Box::new(move |s| s.marker_page(&b, sources, page + 1)),
            ))
    };
    panel = panel
        .child(page_row(true, pages.0, sources.len()))
        .child(subtle("Accepted markers · remove only from this map."));
    for (i, marker) in map.markers().iter().enumerate().skip(pages.1 * 12).take(12) {
        let id = marker.id.clone();
        let g = g.clone();
        panel = panel
            .child(subtle(format!(
                "{} · {} · {}{}",
                marker.source_kind,
                label(&marker.source_id),
                marker.name.as_deref().unwrap_or("Unavailable"),
                if marker.available {
                    ""
                } else {
                    " (historical)"
                }
            )))
            .child(button(
                format!("marker-remove-{i}"),
                format!("Review removal · {}", label(&marker.id)),
                dirty,
                Box::new(move |s| s.marker_remove_review(&g, id.clone())),
            ));
    }
    panel.child(page_row(false, pages.1, map.markers().len()))
}
