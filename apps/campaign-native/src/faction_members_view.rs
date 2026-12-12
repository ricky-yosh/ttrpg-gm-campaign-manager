//! Canonical GM faction affiliations and independently directed structure.
//! A single guarded action changes the NPC-owned affiliation regardless of
//! which GM dossier initiated it. Membership pages are computed by the host;
//! this module never creates a reciprocal link or infers player knowledge.
use rune::{
    El, InputBudget, TextEdit, TextStyle, col, color::hex, row, text, text_input, tok::type_,
};
use rune_kit::{Button, ButtonVariant, Kit};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    sync::atomic::{AtomicU64, Ordering},
};

const MAX_LABEL: usize = 1024;
const MAX_ROLE: usize = 512;
const MAX_LINKS: usize = 1024;
const PAGE: usize = 50;
const SUBFACTION_PAGE: usize = 25;
const HIERARCHY_PAGE: usize = 25;
const MAX_HIERARCHY_CATALOG: usize = 4096;
const MAX_HIERARCHY_NODES: usize = 1024;
const MAX_HIERARCHY_DEPTH: usize = 32;
const MAX_HIERARCHY_ID_BYTES: usize = 1024;
const MAX_HIERARCHY_NAME_BYTES: usize = 96;
const MAX_HIERARCHY_BYTES: usize = 256 * 1024;
const MAX_PAGE_BYTES: usize = 1024 * 1024;
static NEXT: AtomicU64 = AtomicU64::new(1);
fn epoch() -> u64 {
    NEXT.fetch_add(1, Ordering::Relaxed)
}
fn valid_id(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= MAX_PAGE_BYTES
}
fn field<'a>(value: &'a Value, key: &str) -> Result<&'a Value, String> {
    value
        .get(key)
        .ok_or_else(|| format!("Accepted record has no {key}."))
}
fn record_id(raw: &Value) -> Result<&str, String> {
    field(raw, "id")?
        .as_str()
        .filter(|s| valid_id(s))
        .ok_or("Invalid exact record identity.".into())
}
fn bounded(s: &str, limit: usize) -> String {
    let mut end = s.len().min(limit);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}{}", &s[..end], if end < s.len() { "…" } else { "" })
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(crate) enum Classification {
    Member {
        #[serde(deserialize_with = "Option::<String>::deserialize")]
        role: Option<String>,
    },
    NonMember {},
    Unclassified {},
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Affiliation {
    pub target_id: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub classification: Option<Classification>,
}
impl Affiliation {
    fn valid(&self) -> bool {
        valid_id(&self.target_id)
            && match &self.classification {
                Some(Classification::Member { role }) => {
                    !["friendly", "enemy"]
                        .iter()
                        .any(|s| self.label.trim().eq_ignore_ascii_case(s))
                        && role.as_ref().is_none_or(|r| r.len() <= MAX_ROLE)
                }
                _ => true,
            }
    }
    pub(crate) fn member(&self) -> bool {
        match self.classification {
            Some(Classification::Member { .. }) => true,
            Some(_) => false,
            None => self.label.trim().eq_ignore_ascii_case("member"),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct DirectedLink {
    pub target_id: String,
    pub label: String,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Structure {
    #[serde(deserialize_with = "Option::<String>::deserialize")]
    pub parent_id: Option<String>,
    pub allies: Vec<DirectedLink>,
    pub rivals: Vec<DirectedLink>,
}
impl Structure {
    fn valid(&self, source: &str) -> bool {
        let target = |id: &str| valid_id(id) && id != source;
        self.parent_id.as_deref().is_none_or(target)
            && [&self.allies, &self.rivals].into_iter().all(|links| {
                let mut unique = HashSet::new();
                links.len() <= MAX_LINKS
                    && links.iter().all(|l| {
                        target(&l.target_id)
                            && l.label.len() <= MAX_LABEL
                            && unique.insert(&l.target_id)
                    })
            })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Npc,
    Faction,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Choice {
    pub id: String,
    pub name: String,
    pub archived: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct HierarchyRow {
    id: String,
    name: String,
    name_truncated: bool,
    archived: bool,
    depth: usize,
}

fn clipped_text(value: &str, limit: usize) -> (String, bool) {
    let mut end = value.len().min(limit);
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    (value[..end].to_owned(), end < value.len())
}
#[derive(Clone, Debug)]
pub(crate) struct Catalog {
    origin: CatalogOrigin,
    npcs: Vec<Choice>,
    factions: Vec<Choice>,
    parents: HashMap<String, Option<String>>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CatalogOrigin {
    pub host_generation: u64,
    pub package_path: Option<std::path::PathBuf>,
    pub campaign_id: String,
    pub revision: u64,
}
impl CatalogOrigin {
    pub(crate) fn from_guard(g: &Guard) -> Self {
        Self {
            host_generation: g.host_generation,
            package_path: g.package_path.clone(),
            campaign_id: g.campaign_id.clone(),
            revision: g.revision,
        }
    }
}
/// Exact accepted owner snapshot and catalog from one acknowledged revision.
pub(crate) struct AcceptedFactionOwner<'a> {
    pub(crate) guard: Guard,
    pub(crate) record: Value,
    pub(crate) catalog: &'a Catalog,
}
impl Catalog {
    pub(crate) fn matches(&self, g: &Guard) -> bool {
        self.origin == CatalogOrigin::from_guard(g)
    }
    /// The integrating adapter supplies *all* retained factions (incl archived)
    /// and their accepted parent links, not a filtered page.
    pub(crate) fn new(
        origin: CatalogOrigin,
        npcs: Vec<Choice>,
        factions: Vec<Choice>,
        parents: HashMap<String, Option<String>>,
    ) -> Result<Self, String> {
        for choices in [&npcs, &factions] {
            let mut ids = HashSet::new();
            if choices
                .iter()
                .any(|c| !valid_id(&c.id) || !ids.insert(&c.id))
            {
                return Err("Invalid or duplicate exact record identity.".into());
            }
        }
        if parents.len() != factions.len() || factions.iter().any(|c| !parents.contains_key(&c.id))
        {
            return Err("Faction hierarchy catalog is incomplete.".into());
        }
        Ok(Self {
            origin,
            npcs,
            factions,
            parents,
        })
    }
    fn choices(&self, kind: Kind) -> &[Choice] {
        match kind {
            Kind::Npc => &self.npcs,
            Kind::Faction => &self.factions,
        }
    }
    fn active(&self, kind: Kind, id: &str) -> bool {
        self.choices(kind).iter().any(|c| c.id == id && !c.archived)
    }
    fn label(&self, kind: Kind, id: &str) -> String {
        self.choices(kind).iter().find(|c| c.id == id).map_or_else(
            || format!("Missing ({})", bounded(id, 96)),
            |c| {
                format!(
                    "{} · {:?}{}",
                    bounded(&c.name, 96),
                    bounded(&c.id, 64),
                    if c.archived { " · archived" } else { "" }
                )
            },
        )
    }
    fn parent_chain_is_cyclic(&self, source: &str) -> bool {
        let mut seen = HashSet::new();
        let mut at = Some(source);
        while let Some(id) = at {
            if !seen.insert(id) {
                return true;
            }
            at = self.parents.get(id).and_then(Option::as_deref);
        }
        false
    }
    pub(crate) fn is_direct_subfaction(&self, parent: &str, child: &str) -> bool {
        !self.parent_chain_is_cyclic(parent)
            && self.factions.iter().any(|c| c.id == child)
            && self.parents.get(child).and_then(Option::as_deref) == Some(parent)
    }
    /// Snapshot a bounded, read-only tree from accepted parent edges. This is
    /// computed once when the panel mounts, not while Rune redraws each frame.
    fn hierarchy_outline(&self, root: &str) -> Result<Vec<HierarchyRow>, ()> {
        if self.factions.len() > MAX_HIERARCHY_CATALOG || root.len() > MAX_HIERARCHY_ID_BYTES {
            return Err(());
        }
        // Validate every faction identity before equality checks or hashing.
        if self
            .factions
            .iter()
            .any(|faction| faction.id.len() > MAX_HIERARCHY_ID_BYTES)
        {
            return Err(());
        }
        if !self.factions.iter().any(|faction| faction.id == root) {
            return Err(());
        }
        // Validate all parent identities before hashing or traversing them.
        if self.parents.values().any(|parent| {
            parent
                .as_deref()
                .is_some_and(|parent| parent.len() > MAX_HIERARCHY_ID_BYTES)
        }) || self.parent_chain_is_cyclic(root)
        {
            return Err(());
        }
        let mut children = HashMap::<&str, Vec<&Choice>>::new();
        for faction in &self.factions {
            if let Some(parent) = self.parents.get(&faction.id).and_then(Option::as_deref) {
                children.entry(parent).or_default().push(faction);
            }
        }
        let mut seen = HashSet::from([root.to_owned()]);
        let mut stack = Vec::<(&Choice, usize)>::new();
        let mut aggregate_bytes = 0usize;
        if let Some(descendants) = children.get(root) {
            for child in descendants.iter().rev() {
                if !seen.insert(child.id.clone()) || seen.len() - 1 > MAX_HIERARCHY_NODES {
                    return Err(());
                }
                stack.push((child, 1));
            }
        }
        let mut rows = Vec::new();
        while let Some((faction, depth)) = stack.pop() {
            let (name, name_truncated) = clipped_text(&faction.name, MAX_HIERARCHY_NAME_BYTES);
            let indentation_bytes = depth.saturating_sub(1).checked_mul(2).ok_or(())?;
            aggregate_bytes = aggregate_bytes
                .checked_add(faction.id.len())
                .and_then(|bytes| bytes.checked_add(name.len()))
                .and_then(|bytes| bytes.checked_add(indentation_bytes))
                // Include the visible ID brackets, archive marker, and label punctuation.
                .and_then(|bytes| bytes.checked_add(24))
                .filter(|bytes| *bytes <= MAX_HIERARCHY_BYTES)
                .ok_or(())?;
            rows.push(HierarchyRow {
                id: faction.id.clone(),
                name,
                name_truncated,
                archived: faction.archived,
                depth,
            });
            if depth == MAX_HIERARCHY_DEPTH
                && children
                    .get(faction.id.as_str())
                    .is_some_and(|rows| !rows.is_empty())
            {
                return Err(());
            }
            if let Some(descendants) = children.get(faction.id.as_str()) {
                for child in descendants.iter().rev() {
                    if !seen.insert(child.id.clone()) || seen.len() - 1 > MAX_HIERARCHY_NODES {
                        return Err(());
                    }
                    stack.push((child, depth + 1));
                }
            }
        }
        Ok(rows)
    }
    /// Direct children from the complete accepted parent-edge catalog, in campaign order.
    /// Archived records are retained and explicitly labeled by the caller. Legacy cycles fail closed.
    fn direct_subfactions(&self, parent: &str, offset: usize) -> (usize, Vec<&Choice>, usize) {
        if self.parent_chain_is_cyclic(parent) {
            return (0, Vec::new(), 0);
        }
        let direct =
            |c: &&Choice| self.parents.get(&c.id).and_then(Option::as_deref) == Some(parent);
        let total = self.factions.iter().filter(direct).count();
        let offset = offset.min(total.saturating_sub(1) / SUBFACTION_PAGE * SUBFACTION_PAGE);
        let page = self
            .factions
            .iter()
            .filter(direct)
            .skip(offset)
            .take(SUBFACTION_PAGE)
            .collect();
        (offset, page, total)
    }
    fn can_parent(&self, source: &str, parent: &str) -> bool {
        if !self.active(Kind::Faction, parent) || source == parent {
            return false;
        }
        let mut seen = HashSet::from([source]);
        let mut at = Some(parent);
        while let Some(id) = at {
            if !seen.insert(id) {
                return false;
            }
            at = self.parents.get(id).and_then(Option::as_deref);
        }
        true
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Guard {
    pub host_generation: u64,
    pub package_path: Option<std::path::PathBuf>,
    pub campaign_id: String,
    pub revision: u64,
    pub owner_kind: Kind,
    pub owner_id: String,
    pub draft_generation: u64,
    pub blocked: bool,
    pub input_blocked: bool,
    pub dirty: bool,
}
impl Guard {
    fn permits(&self, catalog: &Catalog) -> bool {
        !self.blocked
            && catalog.matches(self)
            && !self.dirty
            && valid_id(&self.campaign_id)
            && catalog.active(self.owner_kind, &self.owner_id)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum MemberScope {
    Active,
    Archived,
    All,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MemberQuery {
    pub faction_id: String,
    pub scope: MemberScope,
    pub offset: usize,
    pub limit: usize,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct MemberRow {
    pub npc_id: String,
    pub name: String,
    pub name_truncated: bool,
    pub label: String,
    pub label_truncated: bool,
    #[serde(deserialize_with = "Option::<String>::deserialize")]
    pub role: Option<String>,
    pub archived: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct MemberPage {
    pub revision: u64,
    pub faction_id: String,
    pub offset: usize,
    pub limit: usize,
    pub total: usize,
    #[serde(deserialize_with = "Option::<usize>::deserialize")]
    pub next_offset: Option<usize>,
    pub members: Vec<MemberRow>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MemberRequest {
    pub guard: Guard,
    pub query: MemberQuery,
    pub epoch: u64,
}
impl MemberRequest {
    pub(crate) const METHOD: &'static str = "faction.members";
    pub(crate) fn validate(&self, page: &MemberPage, catalog: &Catalog) -> Result<(), String> {
        let q = &self.query;
        let end = q
            .offset
            .checked_add(page.members.len())
            .ok_or("Member page overflow.")?;
        let mut seen = HashSet::new();
        let allowed = |c: &Choice| match q.scope {
            MemberScope::Active => !c.archived,
            MemberScope::Archived => c.archived,
            MemberScope::All => true,
        };
        if !catalog.matches(&self.guard)
            || page.total > catalog.npcs.iter().filter(|c| allowed(c)).count()
            || page.revision != self.guard.revision
            || page.faction_id != q.faction_id
            || page.offset != q.offset
            || page.limit != q.limit
            || !(1..=256).contains(&q.limit)
            || page.members.len() > q.limit
            || page.members.len() > page.total.saturating_sub(q.offset)
            || page.next_offset != (end < page.total).then_some(end)
            || (end < page.total && page.members.is_empty())
            || serde_json::to_vec(page).map_err(|e| e.to_string())?.len() > MAX_PAGE_BYTES
            || page.members.iter().any(|r| {
                !valid_id(&r.npc_id)
                    || !seen.insert(&r.npc_id)
                    || r.name.len() > 512
                    || r.label.len() > 512
                    || r.role.as_ref().is_some_and(|s| s.len() > MAX_ROLE)
                    || q.scope == MemberScope::Active && r.archived
                    || q.scope == MemberScope::Archived && !r.archived
                    || !catalog.npcs.iter().any(|c| {
                        let mut end = c.name.len().min(512);
                        while !c.name.is_char_boundary(end) {
                            end -= 1;
                        }
                        c.id == r.npc_id
                            && c.archived == r.archived
                            && c.name[..end] == r.name
                            && (end != c.name.len()) == r.name_truncated
                    })
            })
        {
            return Err("Invalid computed faction member page.".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AffiliationEdit {
    pub label: String,
    pub classification: Classification,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Mutation {
    pub guard: Guard,
    pub epoch: u64,
    method: &'static str,
    params: Value,
    key: &'static str,
    expected: Value,
    before: Value,
    revision: u64,
    fingerprint: Option<Fingerprint>,
}
impl Mutation {
    pub(crate) fn method(&self) -> &'static str {
        self.method
    }
    pub(crate) fn params(&self) -> &Value {
        &self.params
    }
    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }
    pub(crate) fn before_record(&self) -> &Value {
        &self.before
    }
    pub(crate) fn changed_kind(&self) -> Kind {
        if self.key == "npc" {
            Kind::Npc
        } else {
            Kind::Faction
        }
    }
    pub(crate) fn changed_id(&self) -> &str {
        self.expected["id"]
            .as_str()
            .expect("validated exact record id")
    }
    pub(crate) fn expected_record(&self) -> &Value {
        &self.expected
    }
    pub(crate) fn validate_ack(&self, raw: &Value) -> Result<(), String> {
        if raw.as_object().is_some_and(|o| o.len() == 2)
            && raw.get("revision").and_then(Value::as_u64) == Some(self.revision)
            && raw.get(self.key) == Some(&self.expected)
        {
            Ok(())
        } else {
            Err(
                "Unexpected canonical faction acknowledgement; reconcile before another edit."
                    .into(),
            )
        }
    }
}
fn affiliations(raw: &Value) -> Result<Vec<Affiliation>, String> {
    let list: Vec<Affiliation> =
        serde_json::from_value(field(field(raw, "presentation")?, "factions")?.clone())
            .map_err(|e| e.to_string())?;
    let mut ids = HashSet::new();
    if list.iter().any(|l| !l.valid() || !ids.insert(&l.target_id)) {
        return Err("Malformed accepted affiliation vector.".into());
    }
    Ok(list)
}
fn structure(raw: &Value) -> Result<Option<Structure>, String> {
    let parsed: Option<Structure> = raw
        .get("structure")
        .map(|v| serde_json::from_value(v.clone()))
        .transpose()
        .map_err(|e| e.to_string())?
        .flatten();
    if parsed
        .as_ref()
        .is_some_and(|s| !s.valid(record_id(raw).unwrap_or("")))
    {
        return Err("Malformed accepted structure.".into());
    }
    Ok(parsed)
}
pub(crate) fn affiliation_candidate(
    guard: &Guard,
    epoch: u64,
    catalog: &Catalog,
    npc: &Value,
    faction_id: &str,
    edit: Option<AffiliationEdit>,
) -> Result<Mutation, String> {
    let npc_id = record_id(npc)?;
    if !guard.permits(catalog)
        || !catalog.active(Kind::Npc, npc_id)
        || !valid_id(faction_id)
        || match guard.owner_kind {
            Kind::Npc => guard.owner_id != npc_id,
            Kind::Faction => guard.owner_id != faction_id,
        }
    {
        return Err("Stale or dirty GM affiliation source.".into());
    }
    let before = affiliations(npc)?;
    let mut after = before.clone();
    let pos = after.iter().position(|l| l.target_id == faction_id);
    match &edit {
        Some(e) => {
            let link = Affiliation {
                target_id: faction_id.into(),
                label: e.label.clone(),
                classification: Some(e.classification.clone()),
            };
            let previous = pos.map(|i| &after[i]);
            if !link.valid()
                || (link.label.len() > MAX_LABEL
                    && previous.is_none_or(|old| old.label != link.label))
            {
                return Err("Invalid authored affiliation label/classification.".into());
            }
            if previous != Some(&link) && !catalog.active(Kind::Faction, faction_id) {
                return Err("Only active factions may be newly assigned or re-authored.".into());
            }
            if let Some(i) = pos {
                after[i] = link;
            } else {
                after.push(link);
            }
        }
        None => {
            if let Some(i) = pos {
                after.remove(i);
            }
        }
    }
    let mut expected = npc.clone();
    let changed = after != before;
    if changed {
        expected["presentation"]["factions"] = json!(after);
        expected["presentation"]["nativeFactionAffiliations"] = json!(true);
    }
    let revision = guard
        .revision
        .checked_add(u64::from(changed))
        .ok_or("Campaign revision exhausted.")?;
    Ok(Mutation {
        guard: guard.clone(),
        epoch,
        method: "faction.affiliation.set",
        params: json!({"npcId":npc_id,"factionId":faction_id,"affiliation":edit,"expectedRevision":guard.revision}),
        key: "npc",
        before: npc.clone(),
        expected,
        revision,
        fingerprint: None,
    })
}
pub(crate) fn structure_candidate(
    guard: &Guard,
    epoch: u64,
    catalog: &Catalog,
    faction: &Value,
    desired: Option<Structure>,
) -> Result<Mutation, String> {
    let id = record_id(faction)?;
    if !guard.permits(catalog) || guard.owner_kind != Kind::Faction || guard.owner_id != id {
        return Err("Stale or dirty GM faction source.".into());
    }
    let old = structure(faction)?;
    if let Some(s) = &desired {
        if !s.valid(id) {
            return Err("Invalid faction structure.".into());
        }
        if let Some(parent) = &s.parent_id
            && old.as_ref().and_then(|o| o.parent_id.as_ref()) != Some(parent)
            && !catalog.can_parent(id, parent)
        {
            return Err("Choose an active non-descendant parent.".into());
        }
        for (links, prior) in [
            (&s.allies, old.as_ref().map(|o| &o.allies)),
            (&s.rivals, old.as_ref().map(|o| &o.rivals)),
        ] {
            if links.iter().any(|l| {
                prior.is_none_or(|p| !p.contains(l)) && !catalog.active(Kind::Faction, &l.target_id)
            }) {
                return Err("New or changed directed links require active targets.".into());
            }
        }
    }
    let changed = old != desired;
    let mut expected = faction.clone();
    if changed {
        if let Some(s) = &desired {
            expected["structure"] = json!(s);
        } else {
            expected
                .as_object_mut()
                .ok_or("Malformed faction record.")?
                .remove("structure");
        }
    }
    let revision = guard
        .revision
        .checked_add(u64::from(changed))
        .ok_or("Campaign revision exhausted.")?;
    Ok(Mutation {
        guard: guard.clone(),
        epoch,
        method: "faction.structure.set",
        params: json!({"factionId":id,"structure":desired,"expectedRevision":guard.revision}),
        key: "faction",
        before: faction.clone(),
        expected,
        revision,
        fingerprint: None,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ClassificationChoice {
    Member,
    NonMember,
    Unclassified,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Relation {
    Ally,
    Rival,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChoiceList {
    Npcs,
    Factions,
    Structure,
    Subfactions,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    ChoicePage(ChoiceList, usize),
    HierarchyPage(usize),
    SelectNpc(String),
    SelectFaction(String),
    Classify(ClassificationChoice),
    ApplyAffiliation,
    RemoveAffiliation,
    CancelDraft,
    QueryMembers(MemberScope, usize),
    SelectStructureTarget(String),
    SetParent,
    ClearParent,
    SetRelation(Relation),
    RemoveRelation(Relation, String),
    ClearStructure,
    OpenFaction(String),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Event {
    pub guard: Guard,
    pub epoch: u64,
    pub action: Action,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LoadNpc {
    pub guard: Guard,
    pub epoch: u64,
    pub npc_id: String,
}
impl LoadNpc {
    pub(crate) fn params(&self) -> Value {
        json!({"npcId":self.npc_id})
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OpenFaction {
    pub guard: Guard,
    pub epoch: u64,
    pub faction_id: String,
}
#[derive(Clone, Debug)]
pub(crate) enum Intent {
    Query(MemberRequest),
    OpenFaction(OpenFaction),
    LoadNpc(LoadNpc),
    Mutation(Box<Mutation>),
}
struct AffiliationForm {
    faction_id: String,
    label: TextEdit,
    role: TextEdit,
    classification: Option<ClassificationChoice>,
    original: Option<Affiliation>,
}
impl AffiliationForm {
    fn new(faction_id: String, original: Option<Affiliation>) -> Self {
        let classification = original
            .as_ref()
            .and_then(|a| a.classification.as_ref())
            .map(|c| match c {
                Classification::Member { .. } => ClassificationChoice::Member,
                Classification::NonMember {} => ClassificationChoice::NonMember,
                Classification::Unclassified {} => ClassificationChoice::Unclassified,
            });
        let role = original
            .as_ref()
            .and_then(|o| o.classification.as_ref())
            .and_then(|c| match c {
                Classification::Member { role } => role.as_deref(),
                _ => None,
            })
            .unwrap_or("");
        Self {
            faction_id,
            label: edit(
                original.as_ref().map_or("", |o| o.label.as_str()),
                MAX_LABEL,
            ),
            role: edit(role, MAX_ROLE),
            classification,
            original,
        }
    }
    fn candidate(&self) -> Result<AffiliationEdit, String> {
        if self.label.is_composing() || self.role.is_composing() {
            return Err("Finish the input composition before Apply.".into());
        }
        let classification = match self
            .classification
            .ok_or("Choose an explicit affiliation classification.")?
        {
            ClassificationChoice::Member => {
                let role = if self.role.text.is_empty() {
                    if self.original.as_ref().is_some_and(|a|matches!(&a.classification,Some(Classification::Member{role:Some(s)}) if s.is_empty())){Some(String::new())}else{None}
                } else {
                    Some(self.role.text.clone())
                };
                Classification::Member { role }
            }
            ClassificationChoice::NonMember => Classification::NonMember {},
            ClassificationChoice::Unclassified => Classification::Unclassified {},
        };
        Ok(AffiliationEdit {
            label: self.label.text.clone(),
            classification,
        })
    }
    fn dirty(&self) -> bool {
        let original_role = self
            .original
            .as_ref()
            .and_then(|a| a.classification.as_ref())
            .and_then(|c| match c {
                Classification::Member { role } => role.as_deref(),
                _ => None,
            })
            .unwrap_or("");
        if self.label.is_composing() || self.role.is_composing() || self.role.text != original_role
        {
            return true;
        }
        let Some(old) = &self.original else {
            return self.classification.is_some()
                || !self.label.text.is_empty()
                || !self.role.text.is_empty();
        };
        if self.classification.is_none() {
            return self.label.text != old.label || !self.role.text.is_empty();
        }
        self.candidate()
            .ok()
            .is_none_or(|e| e.label != old.label || Some(e.classification) != old.classification)
    }
}
fn edit(s: &str, max: usize) -> TextEdit {
    TextEdit::new(s).with_input_budget(InputBudget::chars(max))
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Fingerprint {
    affiliation: Option<(String, String, String, Option<ClassificationChoice>)>,
    target: Option<String>,
    label: String,
    preedit: [Option<String>; 3],
    composing: [bool; 3],
}
pub(crate) struct Panel {
    guard: Guard,
    epoch: u64,
    owner: Value,
    selected_npc: Option<Value>,
    affiliation: Option<AffiliationForm>,
    structure_target: Option<String>,
    relation_label: TextEdit,
    member_page: Option<MemberPage>,
    member_scope: MemberScope,
    member_back: Vec<usize>,
    choice_offsets: [usize; 4],
    hierarchy_rows: Vec<HierarchyRow>,
    hierarchy_valid: bool,
    hierarchy_offset: usize,
    pending_query: Option<MemberRequest>,
    pending_npc: Option<LoadNpc>,
    stale: TextEdit,
}
impl Panel {
    fn choice_rows<'a>(
        &self,
        catalog: &'a Catalog,
        list: ChoiceList,
    ) -> (usize, Vec<&'a Choice>, usize) {
        let (index, kind) = match list {
            ChoiceList::Npcs => (0, Kind::Npc),
            ChoiceList::Factions => (1, Kind::Faction),
            ChoiceList::Structure => (2, Kind::Faction),
            ChoiceList::Subfactions => (3, Kind::Faction),
        };
        if list == ChoiceList::Subfactions {
            return catalog.direct_subfactions(&self.guard.owner_id, self.choice_offsets[index]);
        }
        let accepted = catalog
            .choices(kind)
            .iter()
            .filter(|c| {
                !c.archived && (list != ChoiceList::Structure || c.id != self.guard.owner_id)
            })
            .collect::<Vec<_>>();
        let total = accepted.len();
        let offset = self.choice_offsets[index].min(total.saturating_sub(1) / PAGE * PAGE);
        (
            offset,
            accepted.into_iter().skip(offset).take(PAGE).collect(),
            total,
        )
    }
    pub(crate) fn open(guard: Guard, owner: Value, catalog: &Catalog) -> Result<Self, String> {
        if record_id(&owner)? != guard.owner_id {
            return Err("Faction panel owner mismatch.".into());
        }
        if !catalog.matches(&guard) {
            return Err("Faction panel catalog mismatch.".into());
        }
        match guard.owner_kind {
            Kind::Npc => {
                affiliations(&owner)?;
            }
            Kind::Faction => {
                structure(&owner)?;
            }
        }
        let hierarchy =
            (guard.owner_kind == Kind::Faction).then(|| catalog.hierarchy_outline(&guard.owner_id));
        let (hierarchy_rows, hierarchy_valid) = match hierarchy {
            Some(Ok(rows)) => (rows, true),
            Some(Err(())) => (Vec::new(), false),
            None => (Vec::new(), false),
        };
        Ok(Self {
            selected_npc: (guard.owner_kind == Kind::Npc).then(|| owner.clone()),
            guard,
            epoch: epoch(),
            owner,
            affiliation: None,
            structure_target: None,
            relation_label: edit("", MAX_LABEL),
            member_page: None,
            member_scope: MemberScope::Active,
            member_back: vec![],
            choice_offsets: [0; 4],
            hierarchy_rows,
            hierarchy_valid,
            hierarchy_offset: 0,
            pending_query: None,
            pending_npc: None,
            stale: edit("", MAX_LABEL),
        })
    }
    pub(crate) fn is_dirty(&self) -> bool {
        self.affiliation
            .as_ref()
            .is_some_and(AffiliationForm::dirty)
            || !self.relation_label.text.is_empty()
            || self.relation_label.is_composing()
    }
    /// A navigation Save may configure one explicitly selected membership.
    /// A typed directed-link label alone cannot select Ally versus Rival.
    pub(crate) fn navigation_apply_event(&self, current: &Guard) -> Option<Event> {
        (self
            .affiliation
            .as_ref()
            .is_some_and(AffiliationForm::dirty)
            && self.relation_label.text.is_empty()
            && !self.relation_label.is_composing())
        .then(|| self.event(current, Action::ApplyAffiliation))
    }
    pub(crate) fn raw_owner(&self) -> &Value {
        &self.owner
    }
    pub(crate) fn retained_fields(&self) -> Vec<(&'static str, &str, Option<&str>)> {
        let mut out = vec![(
            "Directed link label",
            self.relation_label.text.as_str(),
            self.relation_label.preedit().map(|(s, _)| s),
        )];
        if let Some(f) = &self.affiliation {
            out.push((
                "Affiliation label",
                f.label.text.as_str(),
                f.label.preedit().map(|(s, _)| s),
            ));
            out.push((
                "Member role",
                f.role.text.as_str(),
                f.role.preedit().map(|(s, _)| s),
            ));
        }
        out
    }
    pub(crate) fn guard(&self) -> &Guard {
        &self.guard
    }
    pub(crate) fn event(&self, guard: &Guard, action: Action) -> Event {
        Event {
            guard: guard.clone(),
            epoch: self.epoch,
            action,
        }
    }
    pub(crate) fn same_context(&self, g: &Guard) -> bool {
        self.guard.host_generation == g.host_generation
            && self.guard.package_path == g.package_path
            && self.guard.campaign_id == g.campaign_id
            && self.guard.revision == g.revision
            && self.guard.owner_kind == g.owner_kind
            && self.guard.owner_id == g.owner_id
    }
    pub(crate) fn matches_open_faction(&self, request: &OpenFaction, current: &Guard) -> bool {
        request.guard == *current
            && request.epoch == self.epoch
            && self.same_context(current)
            && !self.is_dirty()
            && !current.blocked
            && !current.dirty
            && current.owner_kind == Kind::Faction
    }
    fn fingerprint(&self) -> Fingerprint {
        Fingerprint {
            affiliation: self.affiliation.as_ref().map(|f| {
                (
                    f.faction_id.clone(),
                    f.label.text.clone(),
                    f.role.text.clone(),
                    f.classification,
                )
            }),
            target: self.structure_target.clone(),
            label: self.relation_label.text.clone(),
            composing: [
                self.affiliation
                    .as_ref()
                    .is_some_and(|f| f.label.is_composing()),
                self.affiliation
                    .as_ref()
                    .is_some_and(|f| f.role.is_composing()),
                self.relation_label.is_composing(),
            ],
            preedit: [
                self.affiliation
                    .as_ref()
                    .and_then(|f| f.label.preedit().map(|(s, _)| s.to_owned())),
                self.affiliation
                    .as_ref()
                    .and_then(|f| f.role.preedit().map(|(s, _)| s.to_owned())),
                self.relation_label.preedit().map(|(s, _)| s.to_owned()),
            ],
        }
    }
    fn attach(&self, mut m: Mutation) -> Intent {
        m.fingerprint = Some(self.fingerprint());
        Intent::Mutation(Box::new(m))
    }
    fn rotate(&mut self) {
        self.epoch = epoch();
        self.pending_query = None;
        self.pending_npc = None;
    }
    fn select_affiliation(&mut self, npc: Value, faction_id: String) -> Result<(), String> {
        let original = affiliations(&npc)?
            .into_iter()
            .find(|l| l.target_id == faction_id);
        self.selected_npc = Some(npc);
        self.affiliation = Some(AffiliationForm::new(faction_id, original));
        self.rotate();
        Ok(())
    }
    /// Adapter computes a fresh Guard including all *other* local drafts. The
    /// panel's own form never blocks its explicit Apply, but navigation/save
    /// must preserve or explicitly cancel its dirty state.
    pub(crate) fn activate(
        &mut self,
        event: &Event,
        current: &Guard,
        catalog: &Catalog,
    ) -> Result<Option<Intent>, String> {
        if event.guard != *current
            || event.epoch != self.epoch
            || !self.same_context(current)
            || current.blocked
            || self.pending_query.is_some()
            || self.pending_npc.is_some()
        {
            return Err("Stale faction panel action.".into());
        }
        if !catalog.matches(current) {
            return Err("Stale faction choice catalog.".into());
        }
        let writable = current.permits(catalog);
        if self.fingerprint().composing.iter().any(|b| *b)
            && matches!(
                event.action,
                Action::Classify(_)
                    | Action::ApplyAffiliation
                    | Action::RemoveAffiliation
                    | Action::SetParent
                    | Action::ClearParent
                    | Action::SetRelation(_)
                    | Action::RemoveRelation(_, _)
                    | Action::ClearStructure
            )
        {
            return Err("Finish or cancel input composition before submitting.".into());
        }
        match &event.action {
            Action::ChoicePage(list, offset) => {
                if self.is_dirty() {
                    return Err("Apply or cancel the current form before changing choices.".into());
                }
                let index = match list {
                    ChoiceList::Npcs => 0,
                    ChoiceList::Factions => 1,
                    ChoiceList::Structure => 2,
                    ChoiceList::Subfactions => 3,
                };
                let (_, _, total) = self.choice_rows(catalog, *list);
                let page_size = if *list == ChoiceList::Subfactions {
                    SUBFACTION_PAGE
                } else {
                    PAGE
                };
                if *offset % page_size != 0 || *offset >= total && *offset != 0 {
                    return Err("Invalid choice page.".into());
                }
                self.choice_offsets[index] = *offset;
                self.rotate();
                Ok(None)
            }
            Action::HierarchyPage(offset) if current.owner_kind == Kind::Faction => {
                if self.is_dirty() {
                    return Err(
                        "Apply or cancel the current form before paging the hierarchy.".into(),
                    );
                }
                if *offset % HIERARCHY_PAGE != 0
                    || *offset >= self.hierarchy_rows.len() && *offset != 0
                    || !self.hierarchy_valid
                {
                    return Err("Choose a current exact hierarchy page.".into());
                }
                self.hierarchy_offset = *offset;
                self.rotate();
                Ok(None)
            }
            Action::CancelDraft => {
                self.affiliation = None;
                self.structure_target = None;
                self.relation_label = edit("", MAX_LABEL);
                self.rotate();
                Ok(None)
            }
            Action::QueryMembers(scope, offset) if current.owner_kind == Kind::Faction => {
                if *offset != 0
                    && (*scope != self.member_scope
                        || self.member_page.as_ref().is_none_or(|p| {
                            p.next_offset != Some(*offset)
                                && self.member_back.last().copied() != Some(*offset)
                        }))
                {
                    return Err("Choose a current exact computed-page continuation.".into());
                }

                if self.is_dirty() {
                    return Err("Apply or cancel the affiliation/structure draft first.".into());
                }
                self.rotate();
                let request = MemberRequest {
                    guard: current.clone(),
                    query: MemberQuery {
                        faction_id: current.owner_id.clone(),
                        scope: *scope,
                        offset: *offset,
                        limit: PAGE,
                    },
                    epoch: self.epoch,
                };
                self.pending_query = Some(request.clone());
                Ok(Some(Intent::Query(request)))
            }
            Action::OpenFaction(id) if writable && current.owner_kind == Kind::Faction => {
                if self.is_dirty() {
                    return Err("Apply or cancel the current draft first.".into());
                }
                if !catalog.is_direct_subfaction(&current.owner_id, id) {
                    return Err("Choose a current exact direct sub-faction.".into());
                }
                Ok(Some(Intent::OpenFaction(OpenFaction {
                    guard: current.clone(),
                    epoch: self.epoch,
                    faction_id: id.clone(),
                })))
            }
            Action::SelectNpc(id)
                if writable
                    && current.owner_kind == Kind::Faction
                    && catalog.active(Kind::Npc, id) =>
            {
                if self.is_dirty() {
                    return Err("Apply or cancel the current draft first.".into());
                }
                self.rotate();
                let request = LoadNpc {
                    guard: current.clone(),
                    epoch: self.epoch,
                    npc_id: id.clone(),
                };
                self.pending_npc = Some(request.clone());
                Ok(Some(Intent::LoadNpc(request)))
            }
            Action::SelectFaction(id) if writable && current.owner_kind == Kind::Npc => {
                if self.is_dirty() {
                    return Err("Apply or cancel the current draft first.".into());
                }
                if !catalog.active(Kind::Faction, id)
                    && !affiliations(&self.owner)?
                        .iter()
                        .any(|a| a.target_id == *id)
                {
                    return Err("Choose an active faction or a retained historical link.".into());
                }
                self.select_affiliation(self.owner.clone(), id.clone())?;
                Ok(None)
            }
            Action::Classify(choice) if writable => {
                let form = self.affiliation.as_mut().ok_or("Select an affiliation.")?;
                form.classification = Some(*choice);
                self.rotate();
                Ok(None)
            }
            Action::ApplyAffiliation | Action::RemoveAffiliation if writable => {
                let form = self.affiliation.as_ref().ok_or("Select an affiliation.")?;
                let npc = self
                    .selected_npc
                    .as_ref()
                    .ok_or("Accepted NPC not loaded.")?;
                if !self.relation_label.text.is_empty() {
                    return Err("Apply or cancel the structure label draft first.".into());
                }
                let edit = if event.action == Action::RemoveAffiliation {
                    None
                } else {
                    Some(form.candidate()?)
                };
                let mutation = affiliation_candidate(
                    current,
                    self.epoch,
                    catalog,
                    npc,
                    &form.faction_id,
                    edit,
                )?;
                Ok(Some(self.attach(mutation)))
            }
            Action::SelectStructureTarget(id)
                if writable
                    && current.owner_kind == Kind::Faction
                    && catalog.active(Kind::Faction, id)
                    && id != &current.owner_id =>
            {
                if self.is_dirty() {
                    return Err("Apply or cancel the current draft first.".into());
                }
                self.structure_target = Some(id.clone());
                self.rotate();
                Ok(None)
            }
            Action::SetParent
            | Action::ClearParent
            | Action::SetRelation(_)
            | Action::RemoveRelation(_, _)
            | Action::ClearStructure
                if writable && current.owner_kind == Kind::Faction =>
            {
                if self
                    .affiliation
                    .as_ref()
                    .is_some_and(AffiliationForm::dirty)
                {
                    return Err("Apply or cancel the affiliation draft first.".into());
                }
                if !matches!(event.action, Action::SetRelation(_))
                    && !self.relation_label.text.is_empty()
                {
                    return Err("Apply or cancel the structure label draft first.".into());
                }
                let mut next = structure(&self.owner)?.unwrap_or_default();
                match &event.action {
                    Action::SetParent => {
                        next.parent_id = Some(
                            self.structure_target
                                .clone()
                                .ok_or("Choose an active faction target.")?,
                        )
                    }
                    Action::ClearParent => next.parent_id = None,
                    Action::SetRelation(kind) => {
                        let id = self
                            .structure_target
                            .clone()
                            .ok_or("Choose an active faction target.")?;
                        let links = match kind {
                            Relation::Ally => &mut next.allies,
                            Relation::Rival => &mut next.rivals,
                        };
                        let link = DirectedLink {
                            target_id: id.clone(),
                            label: self.relation_label.text.clone(),
                        };
                        if let Some(i) = links.iter().position(|l| l.target_id == id) {
                            links[i] = link;
                        } else {
                            links.push(link);
                        }
                    }
                    Action::RemoveRelation(kind, id) => {
                        let links = match kind {
                            Relation::Ally => &mut next.allies,
                            Relation::Rival => &mut next.rivals,
                        };
                        links.retain(|l| l.target_id != *id);
                    }
                    _ => {}
                }
                let desired = if event.action == Action::ClearStructure {
                    None
                } else {
                    Some(next)
                };
                Ok(Some(self.attach(structure_candidate(
                    current,
                    self.epoch,
                    catalog,
                    &self.owner,
                    desired,
                )?)))
            }
            _ => Err(
                "Faction action requires a current clean active source and exact target.".into(),
            ),
        }
    }
    pub(crate) fn adopt_page(
        &mut self,
        request: &MemberRequest,
        current: &Guard,
        catalog: &Catalog,
        page: MemberPage,
    ) -> Result<(), String> {
        if self.pending_query.as_ref() != Some(request)
            || request.guard != *current
            || request.epoch != self.epoch
            || !self.same_context(current)
        {
            return Err("Stale computed member page.".into());
        }
        self.pending_query = None;
        request.validate(&page, catalog)?;
        let prior = self.member_page.as_ref();
        if request.query.scope != self.member_scope || page.offset == 0 {
            self.member_back.clear();
        } else if prior.is_some_and(|p| p.next_offset == Some(page.offset)) {
            self.member_back.push(prior.expect("known page").offset);
        } else if self.member_back.last().copied() == Some(page.offset) {
            self.member_back.pop();
        }
        self.member_scope = request.query.scope;
        self.member_page = Some(page);
        Ok(())
    }
    pub(crate) fn adopt_npc(
        &mut self,
        request: &LoadNpc,
        current: &Guard,
        catalog: &Catalog,
        raw: Value,
    ) -> Result<(), String> {
        if self.pending_npc.as_ref() != Some(request)
            || request.guard != *current
            || request.epoch != self.epoch
            || !self.same_context(current)
            || !current.permits(catalog)
            || !catalog.active(Kind::Npc, &request.npc_id)
            || raw.get("revision").and_then(Value::as_u64) != Some(current.revision)
            || raw.as_object().is_none_or(|o| o.len() != 2)
        {
            return Err("Stale accepted NPC for affiliation.".into());
        }
        let npc = field(&raw, "npc")?.clone();
        if record_id(&npc)? != request.npc_id {
            return Err("NPC identity differs from the requested row.".into());
        }
        self.pending_npc = None;
        self.select_affiliation(npc, current.owner_id.clone())
    }
}
#[derive(Clone, Copy)]
pub(crate) enum Input {
    AffiliationLabel,
    MemberRole,
    DirectedLabel,
}
impl Panel {
    pub(crate) fn input_matches(&self, scope: &Event, current: &Guard, input: Input) -> bool {
        scope.epoch == self.epoch
            && self.same_context(current)
            && self.same_context(&scope.guard)
            && match input {
                Input::AffiliationLabel | Input::MemberRole => self.affiliation.is_some(),
                Input::DirectedLabel => self.structure_target.is_some(),
            }
    }
    pub(crate) fn input(&mut self, scope: &Event, current: &Guard, input: Input) -> &mut TextEdit {
        // Retain late IME commits in the same still-mounted draft, even
        // while the authoritative submit controls are inert. Never bind an
        // old record/package/draft epoch to a new editor.
        if scope.epoch != self.epoch
            || !self.same_context(current)
            || !self.same_context(&scope.guard)
        {
            return &mut self.stale;
        }
        match input {
            Input::AffiliationLabel => self
                .affiliation
                .as_mut()
                .map(|f| &mut f.label)
                .unwrap_or(&mut self.stale),
            Input::MemberRole => self
                .affiliation
                .as_mut()
                .map(|f| &mut f.role)
                .unwrap_or(&mut self.stale),
            Input::DirectedLabel => &mut self.relation_label,
        }
    }
    /// Adapter calls after successful/failed worker completion (no retry).
    /// Accepted mutations remain authoritative even if local edits raced the
    /// inert frame; caller compares the latest draft and retains it on conflict.
    pub(crate) fn still_matches(
        &self,
        mutation: &Mutation,
        current: &Guard,
        catalog: &Catalog,
    ) -> bool {
        if !catalog.matches(current)
            || mutation.guard != *current
            || mutation.epoch != self.epoch
            || !self.same_context(current)
        {
            return false;
        }
        mutation.fingerprint.as_ref() == Some(&self.fingerprint())
    }
    /// Clear only after the immutable intent has been accepted, the current
    /// local fingerprint still matches it, and the adapter has independently
    /// refreshed the exact owner aggregate at the acknowledged revision. For
    /// a faction-page affiliation, the changed record is NPC-owned and is
    /// not substituted for the faction owner. An unchanged/no-op ack still
    /// remounts a new form epoch to invalidate old callbacks.
    pub(crate) fn remount_after_ack(
        &mut self,
        mutation: &Mutation,
        prior: &Guard,
        prior_catalog: &Catalog,
        accepted: AcceptedFactionOwner<'_>,
        raw_ack: &Value,
    ) -> Result<(), String> {
        mutation.validate_ack(raw_ack)?;
        if !self.still_matches(mutation, prior, prior_catalog) {
            return Err("Accepted faction mutation but local draft changed; retain it for explicit reconciliation.".into());
        }
        if accepted.guard.host_generation != prior.host_generation
            || accepted.guard.package_path != prior.package_path
            || accepted.guard.campaign_id != prior.campaign_id
            || accepted.guard.owner_kind != prior.owner_kind
            || accepted.guard.owner_id != prior.owner_id
            || accepted.guard.revision != mutation.revision()
        {
            return Err("Accepted mutation owner/revision changed; retain and reconcile.".into());
        }
        if !accepted.catalog.matches(&accepted.guard) {
            return Err(
                "Accepted faction catalog does not match owner/revision; retain and reconcile."
                    .into(),
            );
        }
        let expected_owner = if mutation.key == "faction" || prior.owner_kind == Kind::Npc {
            mutation.expected_record()
        } else {
            &self.owner
        };
        if &accepted.record != expected_owner {
            return Err("Faction owner readback differs at acknowledged revision.".into());
        }
        *self = Self::open(accepted.guard, accepted.record, accepted.catalog)?;
        Ok(())
    }
    pub(crate) fn rejected(&mut self) {
        self.pending_query = None;
        self.pending_npc = None;
    }
}
fn muted(s: impl Into<String>) -> El {
    text(s.into())
        .font(TextStyle::new(13., 400.))
        .color(hex("#a9bbc0").unwrap())
        .wrap()
}
fn btn<S: 'static>(
    kit: &Kit,
    key: String,
    label: &str,
    enabled: bool,
    action: impl Fn(&mut S) + 'static,
) -> El {
    Button::new(label)
        .variant(ButtonVariant::Ghost)
        .disabled(!enabled)
        .on_press(action)
        .build(kit)
        .key(key)
}
fn txt<S: 'static>(
    value: &TextEdit,
    key: String,
    label: &str,
    max: usize,
    edit: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static,
) -> El {
    text_input(value, type_::BODY)
        .key(key)
        .label(label)
        .w_full()
        .min_w(0.)
        .min_h(30.)
        .padding(5.)
        .single_line()
        .color(hex("#e8e3d8").unwrap())
        .fill(hex("#263239").unwrap())
        .border(1., hex("#52686e").unwrap())
        .max_len(max)
        .on_edit(edit)
}
pub(crate) fn faction_view<S: 'static>(
    panel: &Panel,
    guard: &Guard,
    catalog: &Catalog,
    kit: &Kit,
    prefix: &str,
    edit: impl for<'a> Fn(&'a mut S, &Event, Input) -> &'a mut TextEdit + Clone + 'static,
    emit: impl Fn(&mut S, Event) + Clone + 'static,
) -> El {
    // Keys of interactive row containers must carry exact semantic identity,
    // independent of numeric page slots and visible names. Hash the full ID
    // to keep path segments bounded even for historic IDs containing slashes.
    use sha2::{Digest, Sha256};
    let row_key =
        |kind: &str, id: &str| format!("{prefix}-{kind}-row-{:x}", Sha256::digest(id.as_bytes()));
    let writable = guard.permits(catalog) && panel.same_context(guard);
    let control = |action, label: &str, key: &str, enabled| {
        let e = panel.event(guard, action);
        let emit = emit.clone();
        btn(
            kit,
            format!("{prefix}-{key}"),
            label,
            enabled && !guard.blocked,
            move |s| emit(s, e.clone()),
        )
    };
    let input = |value: &TextEdit, key: &str, label: &str, max, kind| {
        let e = panel.event(guard, Action::CancelDraft);
        let edit = edit.clone();
        let field = txt(value, format!("{prefix}-{key}"), label, max, move |s| {
            edit(s, &e, kind)
        });
        if guard.input_blocked {
            field.inert()
        } else {
            field
        }
    };
    let mut view=col().key(format!("{prefix}-canonical-panel")).w_full().min_w(0.).gap(5.).padding(8.).border(1.,hex("#52686e").unwrap()).radius(4.)
  .child(text("Faction affiliations / structure").key(format!("{prefix}-panel-title")).font(TextStyle::new(16.,600.)))
  .child(muted("GM only. Membership is computed from NPC-owned affiliations. Directed faction links never imply reciprocal links or membership.").key(format!("{prefix}-panel-guidance")));
    if guard.owner_kind == Kind::Faction {
        view = view.child(
            row()
                .key(format!("{prefix}-member-scopes"))
                .gap(4.)
                .child(control(
                    Action::QueryMembers(MemberScope::Active, 0),
                    "Active members",
                    "members-active",
                    true,
                ))
                .child(control(
                    Action::QueryMembers(MemberScope::Archived, 0),
                    "Archived",
                    "members-archived",
                    true,
                ))
                .child(control(
                    Action::QueryMembers(MemberScope::All, 0),
                    "All",
                    "members-all",
                    true,
                )),
        );
        if let Some(page) = &panel.member_page {
            view = view.child(
                muted(format!(
                    "Computed members: {} · showing {}–{}",
                    page.total,
                    if page.members.is_empty() {
                        0
                    } else {
                        page.offset + 1
                    },
                    page.offset + page.members.len()
                ))
                .key(format!("{prefix}-member-count")),
            );
            for (i, r) in page.members.iter().enumerate() {
                view = view.child(
                    row()
                        .key(row_key("member", &r.npc_id))
                        .gap(4.)
                        .child(
                            muted(format!(
                                "{}{} · {}{}{}",
                                r.name,
                                if r.name_truncated { "…" } else { "" },
                                r.label,
                                if r.label_truncated { "…" } else { "" },
                                r.role.as_ref().map_or(String::new(), |s| format!(" · {s}"))
                            ))
                            .grow(1.),
                        )
                        .child(control(
                            Action::SelectNpc(r.npc_id.clone()),
                            if r.archived {
                                "Archived"
                            } else {
                                "Edit NPC affiliation"
                            },
                            &format!("member-{i}"),
                            writable && !r.archived,
                        )),
                );
            }
            if let Some(previous) = panel.member_back.last().copied() {
                view = view.child(control(
                    Action::QueryMembers(panel.member_scope, previous),
                    "Previous members",
                    "members-prev",
                    true,
                ));
            }
            if let Some(next) = page.next_offset {
                view = view.child(control(
                    Action::QueryMembers(panel.member_scope, next),
                    "Next members",
                    "members-next",
                    true,
                ));
            }
        }
        view = view.child(
            muted("Choose active NPC to inspect or author its affiliation")
                .key(format!("{prefix}-choose-npc")),
        );
        let (offset, choices, total) = panel.choice_rows(catalog, ChoiceList::Npcs);
        for (i, c) in choices.into_iter().enumerate() {
            view = view.child(control(
                Action::SelectNpc(c.id.clone()),
                &format!("{} · {:?}", bounded(&c.name, 96), bounded(&c.id, 64)),
                &format!("npc-{i}"),
                writable,
            ));
        }
        if offset > 0 {
            view = view.child(control(
                Action::ChoicePage(ChoiceList::Npcs, offset - PAGE),
                "Previous active NPC choices",
                "npc-choices-prev",
                true,
            ));
        }
        if offset + PAGE < total {
            view = view.child(control(
                Action::ChoicePage(ChoiceList::Npcs, offset + PAGE),
                "Next active NPC choices",
                "npc-choices-next",
                true,
            ));
        }
    } else {
        if let Ok(links) = affiliations(&panel.owner) {
            for (i, l) in links.iter().enumerate() {
                view = view.child(control(
                    Action::SelectFaction(l.target_id.clone()),
                    &format!(
                        "{} · {}{}",
                        catalog.label(Kind::Faction, &l.target_id),
                        bounded(&l.label, 96),
                        if l.member() { " · member" } else { "" }
                    ),
                    &format!("affiliation-{i}"),
                    writable,
                ));
            }
        }
        view = view.child(
            muted("Choose an active faction for a canonical affiliation")
                .key(format!("{prefix}-choose-faction")),
        );
        let (offset, choices, total) = panel.choice_rows(catalog, ChoiceList::Factions);
        for (i, c) in choices.into_iter().enumerate() {
            view = view.child(control(
                Action::SelectFaction(c.id.clone()),
                &format!("{} · {:?}", bounded(&c.name, 96), bounded(&c.id, 64)),
                &format!("faction-{i}"),
                writable,
            ));
        }
        if offset > 0 {
            view = view.child(control(
                Action::ChoicePage(ChoiceList::Factions, offset - PAGE),
                "Previous active faction choices",
                "faction-choices-prev",
                true,
            ));
        }
        if offset + PAGE < total {
            view = view.child(control(
                Action::ChoicePage(ChoiceList::Factions, offset + PAGE),
                "Next active faction choices",
                "faction-choices-next",
                true,
            ));
        }
    }
    if let Some(f) = &panel.affiliation {
        view = view
            .child(
                muted(format!(
                    "Editing NPC-owned affiliation to {}",
                    catalog.label(Kind::Faction, &f.faction_id)
                ))
                .key(format!("{prefix}-affiliation-owner")),
            )
            .child(input(
                &f.label,
                "affiliation-label",
                "Relationship label",
                MAX_LABEL,
                Input::AffiliationLabel,
            ))
            .child(
                row()
                    .key(format!("{prefix}-classification-actions"))
                    .gap(4.)
                    .child(control(
                        Action::Classify(ClassificationChoice::Member),
                        "Member",
                        "class-member",
                        writable,
                    ))
                    .child(control(
                        Action::Classify(ClassificationChoice::NonMember),
                        "Non-member",
                        "class-nonmember",
                        writable,
                    ))
                    .child(control(
                        Action::Classify(ClassificationChoice::Unclassified),
                        "Unclassified",
                        "class-unclassified",
                        writable,
                    )),
            )
            .child(
                muted(format!(
                    "Classification: {}",
                    match f.classification {
                        Some(ClassificationChoice::Member) => "Member",
                        Some(ClassificationChoice::NonMember) => "Non-member",
                        Some(ClassificationChoice::Unclassified) => "Unclassified",
                        None => "Legacy (not reclassified)",
                    }
                ))
                .key(format!("{prefix}-classification-value")),
            );
        if f.classification == Some(ClassificationChoice::Member) {
            view = view.child(input(
                &f.role,
                "member-role",
                "Optional member role",
                MAX_ROLE,
                Input::MemberRole,
            ));
        }
        view = view.child(
            row()
                .key(format!("{prefix}-affiliation-actions"))
                .gap(4.)
                .child(control(
                    Action::ApplyAffiliation,
                    "Apply canonical affiliation",
                    "affiliation-apply",
                    writable
                        && f.classification.is_some()
                        && catalog.active(Kind::Faction, &f.faction_id),
                ))
                .child(control(
                    Action::RemoveAffiliation,
                    "Remove exact affiliation",
                    "affiliation-remove",
                    writable && f.original.is_some(),
                ))
                .child(control(
                    Action::CancelDraft,
                    "Cancel draft",
                    "affiliation-cancel",
                    true,
                )),
        );
    }
    if guard.owner_kind == Kind::Faction {
        view = view.child(
            text("Direct sub-factions")
                .key(format!("{prefix}-subfactions-title"))
                .font(TextStyle::new(15., 600.)),
        );
        let (offset, children, total) = panel.choice_rows(catalog, ChoiceList::Subfactions);
        view = view.child(
            muted(format!(
                "{} direct sub-factions · page {}",
                total,
                offset / SUBFACTION_PAGE + 1
            ))
            .key(format!("{prefix}-subfactions-count")),
        );
        for (i, child) in children.iter().enumerate() {
            let label = format!(
                "{} · {:?}{}",
                bounded(&child.name, 96),
                bounded(&child.id, 64),
                if child.archived { " · archived" } else { "" }
            );
            view = view.child(control(
                Action::OpenFaction(child.id.clone()),
                &label,
                &format!("subfaction-{i}"),
                true,
            ));
        }
        if offset > 0 {
            view = view.child(control(
                Action::ChoicePage(
                    ChoiceList::Subfactions,
                    offset.saturating_sub(SUBFACTION_PAGE),
                ),
                "Previous sub-factions",
                "subfactions-prev",
                true,
            ));
        }
        if offset + SUBFACTION_PAGE < total {
            view = view.child(control(
                Action::ChoicePage(ChoiceList::Subfactions, offset + SUBFACTION_PAGE),
                "Next sub-factions",
                "subfactions-next",
                true,
            ));
        }
        view = view.child(
            text("Hierarchy outline (GM only; parent edges)")
                .key(format!("{prefix}-hierarchy-title"))
                .font(TextStyle::new(15., 600.)),
        );
        if !panel.hierarchy_valid {
            view = view.child(muted(
                "Hierarchy outline unavailable: accepted identities or parent edges exceed safe bounds.",
            ).key(format!("{prefix}-hierarchy-unavailable")));
        } else if panel.hierarchy_rows.is_empty() {
            view = view
                .child(muted("No descendant factions.").key(format!("{prefix}-hierarchy-empty")));
        } else {
            let start = panel.hierarchy_offset.min(
                panel.hierarchy_rows.len().saturating_sub(1) / HIERARCHY_PAGE * HIERARCHY_PAGE,
            );
            let end = (start + HIERARCHY_PAGE).min(panel.hierarchy_rows.len());
            view = view.child(
                muted(format!(
                    "{} descendants · showing {}–{}",
                    panel.hierarchy_rows.len(),
                    start + 1,
                    end
                ))
                .key(format!("{prefix}-hierarchy-count")),
            );
            for (index, child) in panel.hierarchy_rows[start..end].iter().enumerate() {
                view = view.child(
                    text(format!(
                        "{}{}{} · [{}]{}",
                        "  ".repeat(child.depth.saturating_sub(1)),
                        child.name,
                        if child.name_truncated { "…" } else { "" },
                        child.id,
                        if child.archived { " · archived" } else { "" }
                    ))
                    .key(format!("{prefix}-hierarchy-{}", start + index)),
                );
            }
            if start > 0 {
                view = view.child(control(
                    Action::HierarchyPage(start.saturating_sub(HIERARCHY_PAGE)),
                    "Previous hierarchy rows",
                    "hierarchy-prev",
                    true,
                ));
            }
            if end < panel.hierarchy_rows.len() {
                view = view.child(control(
                    Action::HierarchyPage(start + HIERARCHY_PAGE),
                    "Next hierarchy rows",
                    "hierarchy-next",
                    true,
                ));
            }
        }
        view = view.child(
            text("Directed structure")
                .key(format!("{prefix}-structure-title"))
                .font(TextStyle::new(15., 600.)),
        );
        if let Ok(Some(s)) = structure(&panel.owner) {
            if let Some(id) = s.parent_id {
                view = view.child(
                    row()
                        .key(row_key("parent", &id))
                        .gap(4.)
                        .child(
                            muted(format!("Parent: {}", catalog.label(Kind::Faction, &id)))
                                .grow(1.),
                        )
                        .child(control(
                            Action::ClearParent,
                            "Clear parent",
                            "parent-clear",
                            writable,
                        )),
                );
            }
            for (kind, links) in [(Relation::Ally, s.allies), (Relation::Rival, s.rivals)] {
                for (i, l) in links.iter().enumerate() {
                    view = view.child(
                        row()
                            .key(row_key(&format!("relation-{kind:?}"), &l.target_id))
                            .gap(4.)
                            .child(
                                muted(format!(
                                    "{kind:?}: {} · {}",
                                    catalog.label(Kind::Faction, &l.target_id),
                                    bounded(&l.label, 96)
                                ))
                                .grow(1.),
                            )
                            .child(control(
                                Action::RemoveRelation(kind, l.target_id.clone()),
                                "Remove",
                                &format!("remove-{kind:?}-{i}"),
                                writable,
                            )),
                    );
                }
            }
            view = view.child(control(
                Action::ClearStructure,
                "Clear all structure explicitly",
                "structure-clear",
                writable,
            ));
        }
        view = view.child(
            muted("Choose an active other faction").key(format!("{prefix}-choose-structure")),
        );
        let (offset, choices, total) = panel.choice_rows(catalog, ChoiceList::Structure);
        for (i, c) in choices.into_iter().enumerate() {
            view = view.child(control(
                Action::SelectStructureTarget(c.id.clone()),
                &format!("{} · {:?}", bounded(&c.name, 96), bounded(&c.id, 64)),
                &format!("structure-target-{i}"),
                writable,
            ));
        }
        if offset > 0 {
            view = view.child(control(
                Action::ChoicePage(ChoiceList::Structure, offset - PAGE),
                "Previous structure choices",
                "structure-choices-prev",
                true,
            ));
        }
        if offset + PAGE < total {
            view = view.child(control(
                Action::ChoicePage(ChoiceList::Structure, offset + PAGE),
                "Next structure choices",
                "structure-choices-next",
                true,
            ));
        }
        if let Some(id) = &panel.structure_target {
            view = view
                .child(
                    muted(format!("Selected: {}", catalog.label(Kind::Faction, id)))
                        .key(format!("{prefix}-selected-structure-target")),
                )
                .child(control(
                    Action::SetParent,
                    "Set as parent",
                    "parent-set",
                    writable && catalog.can_parent(&guard.owner_id, id),
                ))
                .child(input(
                    &panel.relation_label,
                    "relation-label",
                    "Directed link label",
                    MAX_LABEL,
                    Input::DirectedLabel,
                ))
                .child(
                    row()
                        .key(format!("{prefix}-structure-actions"))
                        .gap(4.)
                        .child(control(
                            Action::SetRelation(Relation::Ally),
                            "Set directed ally",
                            "ally-set",
                            writable,
                        ))
                        .child(control(
                            Action::SetRelation(Relation::Rival),
                            "Set directed rival",
                            "rival-set",
                            writable,
                        ))
                        .child(control(
                            Action::CancelDraft,
                            "Cancel draft",
                            "structure-cancel",
                            true,
                        )),
                );
        }
    }
    if guard.dirty {
        view = view.child(muted(
            "Apply or cancel the other record draft before an affiliation or structure mutation.",
        ).key(format!("{prefix}-other-draft-reason")));
    }
    view
}
#[cfg(test)]
mod tests {
    use super::*;
    fn catalog() -> Catalog {
        Catalog::new(
            CatalogOrigin::from_guard(&guard(Kind::Npc)),
            vec![
                Choice {
                    id: " npc ".into(),
                    name: "Guide".into(),
                    archived: false,
                },
                Choice {
                    id: "old".into(),
                    name: "Old".into(),
                    archived: true,
                },
            ],
            vec![
                Choice {
                    id: " faction ".into(),
                    name: "Guild".into(),
                    archived: false,
                },
                Choice {
                    id: "second".into(),
                    name: "Annex".into(),
                    archived: false,
                },
                Choice {
                    id: "old-faction".into(),
                    name: "Historic".into(),
                    archived: true,
                },
            ],
            HashMap::from([
                (" faction ".into(), None),
                ("second".into(), Some(" faction ".into())),
                ("old-faction".into(), None),
            ]),
        )
        .unwrap()
    }
    #[test]
    fn direct_subfactions_are_exact_bounded_parent_edges_and_include_archived_history() {
        let mut c = catalog();
        c.factions.extend([
            Choice {
                id: "duplicate-one".into(),
                name: "Annex".into(),
                archived: false,
            },
            Choice {
                id: "duplicate-two".into(),
                name: "Annex".into(),
                archived: true,
            },
            Choice {
                id: "grandchild".into(),
                name: "Deep".into(),
                archived: false,
            },
        ]);
        c.parents.extend([
            ("duplicate-one".into(), Some(" faction ".into())),
            ("duplicate-two".into(), Some(" faction ".into())),
            ("grandchild".into(), Some("second".into())),
        ]);
        let (offset, rows, total) = c.direct_subfactions(" faction ", 0);
        assert_eq!(offset, 0);
        assert_eq!(total, 3);
        assert_eq!(
            rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
            vec!["second", "duplicate-one", "duplicate-two"]
        );
        assert_eq!(rows.iter().filter(|r| r.name == "Annex").count(), 3);
        assert!(
            rows.iter()
                .find(|r| r.id == "duplicate-two")
                .unwrap()
                .archived
        );
        assert!(!rows.iter().any(|r| r.id == "grandchild"));
        let outline = c.hierarchy_outline(" faction ").unwrap();
        assert_eq!(
            outline
                .iter()
                .map(|r| (r.id.as_str(), r.depth))
                .collect::<Vec<_>>(),
            vec![
                ("second", 1),
                ("grandchild", 2),
                ("duplicate-one", 1),
                ("duplicate-two", 1)
            ]
        );
        assert_eq!(outline[2].name, outline[3].name);
        assert_ne!(outline[2].id, outline[3].id);
        assert!(outline[3].archived);
        assert_eq!(c.direct_subfactions("missing-parent", 0).2, 0);
        let mut many = catalog();
        for i in 0..27 {
            let id = format!("child-{i:02}");
            many.factions.push(Choice {
                id: id.clone(),
                name: "Same name".into(),
                archived: i == 26,
            });
            many.parents.insert(id, Some(" faction ".into()));
        }
        let (offset, first, total) = many.direct_subfactions(" faction ", 0);
        assert_eq!((offset, first.len(), total), (0, 25, 28));
        let (offset, second, total) = many.direct_subfactions(" faction ", 25);
        assert_eq!((offset, second.len(), total), (25, 3, 28));
        assert!(second.iter().any(|c| c.id == "child-26" && c.archived));
        many.parents
            .insert(" faction ".into(), Some("second".into()));
        assert!(many.parent_chain_is_cyclic(" faction "));
        assert_eq!(many.direct_subfactions(" faction ", 0).2, 0);
        assert!(many.hierarchy_outline(" faction ").is_err());
        many.parents
            .insert(" faction ".into(), Some(" faction ".into()));
        assert!(many.parent_chain_is_cyclic(" faction "));
        assert!(many.direct_subfactions(" faction ", 0).1.is_empty());
        assert!(many.hierarchy_outline(" faction ").is_err());

        let mut descendant_cycle = catalog();
        descendant_cycle
            .parents
            .insert("second".into(), Some("second".into()));
        // A single-parent self-cycle disconnects that node from the former
        // root. It must fail closed when selected, without hiding the intact
        // unrelated root or inventing a descendant edge.
        assert!(descendant_cycle.hierarchy_outline("second").is_err());
        assert!(
            descendant_cycle
                .hierarchy_outline(" faction ")
                .unwrap()
                .is_empty()
        );
    }
    #[test]
    fn hierarchy_outline_fails_closed_on_duplicate_identity_and_bounds() {
        let c = catalog();
        let mut duplicate = c.factions.clone();
        duplicate.push(duplicate[0].clone());
        assert!(
            Catalog::new(
                c.origin.clone(),
                c.npcs.clone(),
                duplicate,
                c.parents.clone(),
            )
            .is_err()
        );

        let mut deep = catalog();
        for i in 0..=MAX_HIERARCHY_DEPTH {
            let id = format!("deep-{i}");
            let parent = if i == 0 {
                " faction ".to_owned()
            } else {
                format!("deep-{}", i - 1)
            };
            deep.factions.push(Choice {
                id: id.clone(),
                name: format!("Deep {i}"),
                archived: false,
            });
            deep.parents.insert(id, Some(parent));
        }
        assert!(deep.hierarchy_outline(" faction ").is_err());

        let mut wide = catalog();
        for i in 0..=MAX_HIERARCHY_NODES {
            let id = format!("wide-{i}");
            wide.factions.push(Choice {
                id: id.clone(),
                name: "Repeated name".into(),
                archived: false,
            });
            wide.parents.insert(id, Some(" faction ".into()));
        }
        assert!(wide.hierarchy_outline(" faction ").is_err());
    }
    #[test]
    fn hierarchy_outline_truncates_names_and_bounds_aggregate_bytes() {
        let mut named = catalog();
        named.factions[1].name = "界".repeat(1000);
        let rows = named.hierarchy_outline(" faction ").unwrap();
        assert!(rows[0].name_truncated);
        assert!(rows[0].name.len() <= MAX_HIERARCHY_NAME_BYTES);
        assert!(rows[0].name.is_char_boundary(rows[0].name.len()));

        let mut oversized = catalog();
        for i in 0..261 {
            let id = format!("large-{i:03}-{}", "x".repeat(1000));
            oversized.factions.push(Choice {
                id: id.clone(),
                name: "Branch".into(),
                archived: false,
            });
            oversized.parents.insert(id, Some(" faction ".into()));
        }
        assert!(oversized.hierarchy_outline(" faction ").is_err());

        let mut long_root = catalog();
        let old_root = long_root.factions[0].id.clone();
        let exact_long_root = "r".repeat(MAX_HIERARCHY_ID_BYTES + 1);
        long_root.factions[0].id = exact_long_root.clone();
        long_root.parents.remove(&old_root);
        long_root.parents.insert(exact_long_root.clone(), None);
        assert!(long_root.hierarchy_outline(&exact_long_root).is_err());

        let mut long_child = catalog();
        let exact_long_child = format!("child-{}", "c".repeat(MAX_HIERARCHY_ID_BYTES));
        long_child.factions.push(Choice {
            id: exact_long_child.clone(),
            name: "Long identity".into(),
            archived: false,
        });
        long_child
            .parents
            .insert(exact_long_child, Some(" faction ".into()));
        assert!(long_child.hierarchy_outline(" faction ").is_err());

        let mut long_ancestor = catalog();
        long_ancestor.parents.insert(
            " faction ".into(),
            Some("p".repeat(MAX_HIERARCHY_ID_BYTES + 1)),
        );
        assert!(long_ancestor.hierarchy_outline(" faction ").is_err());
    }
    #[test]
    fn hierarchy_outline_paging_is_local_bounded_and_does_not_change_direct_child_pages() {
        let g = guard(Kind::Faction);
        let mut c = catalog();
        for i in 0..25 {
            let id = format!("branch-{i:02}");
            c.factions.push(Choice {
                id: id.clone(),
                name: "Same branch name".into(),
                archived: i == 24,
            });
            c.parents.insert(id, Some(" faction ".into()));
        }
        let mut stale_catalog = c.clone();
        stale_catalog.origin.revision += 1;
        assert!(Panel::open(g.clone(), faction(), &stale_catalog).is_err());
        let mut panel = Panel::open(g.clone(), faction(), &c).unwrap();
        assert_eq!(panel.hierarchy_rows.len(), 26);
        let prior_page = panel.event(&g, Action::HierarchyPage(0));
        let event = panel.event(&g, Action::HierarchyPage(HIERARCHY_PAGE));
        assert!(panel.activate(&event, &g, &c).unwrap().is_none());
        assert_eq!(panel.hierarchy_offset, HIERARCHY_PAGE);
        assert!(panel.activate(&event, &g, &c).is_err());
        assert!(panel.activate(&prior_page, &g, &c).is_err());
        let wrong_owner = Guard {
            owner_id: "second".into(),
            ..g.clone()
        };
        let stale_owner = panel.event(&wrong_owner, Action::HierarchyPage(0));
        assert!(panel.activate(&stale_owner, &g, &c).is_err());
        let invalid_page = panel.event(&g, Action::HierarchyPage(1));
        assert!(panel.activate(&invalid_page, &g, &c).is_err());
        assert_eq!(panel.hierarchy_rows[HIERARCHY_PAGE].id, "branch-24");
        assert!(panel.hierarchy_rows[HIERARCHY_PAGE].archived);
        assert_eq!(panel.choice_rows(&c, ChoiceList::Subfactions).0, 0);
        panel.relation_label.text = "unapplied".into();
        let dirty = panel.event(&g, Action::HierarchyPage(0));
        assert!(panel.activate(&dirty, &g, &c).is_err());
    }
    fn guard(kind: Kind) -> Guard {
        Guard {
            host_generation: 3,
            package_path: Some("/tmp/synthetic.campaign".into()),
            campaign_id: "fixture".into(),
            revision: 7,
            owner_kind: kind,
            owner_id: if kind == Kind::Npc {
                " npc "
            } else {
                " faction "
            }
            .into(),
            draft_generation: 2,
            blocked: false,
            input_blocked: false,
            dirty: false,
        }
    }
    fn npc() -> Value {
        json!({"id":" npc ","name":"Guide","notes":[{"opaque":true}],"presentation":{"factions":[{"targetId":" faction ","label":" mEmBeR "},{"targetId":"missing","label":"Historical friendship"}],"playerDescription":"Public canary","gmReference":{"private":"keep"},"relationships":[]}})
    }
    fn faction() -> Value {
        json!({"id":" faction ","name":"Guild","image":null,"description":"Public","gmNotes":"Private","structure":{"parentId":"old-faction","allies":[{"targetId":"missing","label":"Keep"}],"rivals":[]}})
    }
    fn member() -> AffiliationEdit {
        AffiliationEdit {
            label: " mEmBeR ".into(),
            classification: Classification::Member {
                role: Some(" Steward ".into()),
            },
        }
    }
    #[test]
    fn subfaction_open_requires_current_exact_direct_child_and_clean_draft() {
        let c = catalog();
        let g = guard(Kind::Faction);
        let mut p = Panel::open(g.clone(), faction(), &c).unwrap();
        let event = p.event(&g, Action::OpenFaction("second".into()));
        assert!(
            matches!(p.activate(&event, &g, &c).unwrap(), Some(Intent::OpenFaction(OpenFaction { faction_id, .. })) if faction_id == "second")
        );
        let stale = p.event(&g, Action::OpenFaction("old-faction".into()));
        assert!(p.activate(&stale, &g, &c).is_err());
        let mut cyclic = c.clone();
        cyclic
            .parents
            .insert(" faction ".into(), Some("second".into()));
        cyclic
            .parents
            .insert("second".into(), Some(" faction ".into()));
        let cycle_event = p.event(&g, Action::OpenFaction("second".into()));
        assert!(p.activate(&cycle_event, &g, &cyclic).is_err());
        p.relation_label.text = "unapplied".into();
        let dirty = p.event(&g, Action::OpenFaction("second".into()));
        assert!(p.activate(&dirty, &g, &c).is_err());
        let mut other = g.clone();
        other.revision += 1;
        assert!(p.activate(&event, &other, &c).is_err());
    }
    #[test]
    fn rune_view_renders_exact_direct_subfaction_navigation_rows() {
        struct Fixture {
            panel: Panel,
            guard: Guard,
            catalog: Catalog,
        }
        fn render(s: &Fixture, _: &mut rune::Cx<Fixture>) -> El {
            faction_view(
                &s.panel,
                &s.guard,
                &s.catalog,
                &Kit::neutral(true),
                "faction",
                |s: &mut Fixture, e, i| s.panel.input(e, &s.guard, i),
                |_, _| {},
            )
        }
        let g = guard(Kind::Faction);
        let mut c = catalog();
        c.factions.push(Choice {
            id: "old-child".into(),
            name: "Old annex".into(),
            archived: true,
        });
        c.parents
            .insert("old-child".into(), Some(" faction ".into()));
        let mut rt = rune::Runtime::new(
            Fixture {
                panel: Panel::open(g.clone(), faction(), &c).unwrap(),
                guard: g,
                catalog: c,
            },
            render,
            (1000., 1200.),
            rune::Env::new(true, 1.),
        );
        for _ in 0..300 {
            if !rt.frame(1. / 60.) && !rt.has_pending_input() {
                break;
            }
        }
        assert!(rt.find("faction-subfaction-0").is_some());
        assert!(rt.find("faction-subfaction-1").is_some());
        assert!(rt.find("faction-hierarchy-0").is_some());
        assert!(rt.find("faction-hierarchy-1").is_some());
    }
    #[test]
    fn canonical_npc_and_faction_source_same_exact_patch() {
        let n = npc();
        let c = catalog();
        let a = affiliation_candidate(&guard(Kind::Npc), 11, &c, &n, " faction ", Some(member()))
            .unwrap();
        let b = affiliation_candidate(
            &guard(Kind::Faction),
            12,
            &c,
            &n,
            " faction ",
            Some(member()),
        )
        .unwrap();
        assert_eq!(a.params(), b.params());
        assert_eq!(a.expected_record(), b.expected_record());
        assert_eq!(a.revision(), 8);
        assert_eq!(a.params()["npcId"], " npc ");
        assert_eq!(a.params()["factionId"], " faction ");
        assert_eq!(
            a.expected_record()["presentation"]["factions"][1],
            n["presentation"]["factions"][1]
        );
        assert_eq!(a.expected_record()["notes"], n["notes"]);
        assert_eq!(
            a.expected_record()["presentation"]["gmReference"],
            n["presentation"]["gmReference"]
        );
        assert_eq!(
            a.expected_record()["presentation"]["nativeFactionAffiliations"],
            true
        );
        a.validate_ack(&json!({"revision":8,"npc":a.expected_record()}))
            .unwrap();
        let mut bad = a.expected_record().clone();
        bad["notes"] = json!([]);
        assert!(a.validate_ack(&json!({"revision":8,"npc":bad})).is_err());
        let noop = affiliation_candidate(
            &guard(Kind::Npc),
            12,
            &c,
            a.expected_record(),
            " faction ",
            Some(member()),
        )
        .unwrap();
        assert_eq!(noop.revision(), 7);
        assert!(affiliations(&n).unwrap()[0].member());
    }
    #[test]
    fn historical_removal_and_active_classification_guards() {
        let n = npc();
        let c = catalog();
        let g = guard(Kind::Npc);
        assert!(affiliation_candidate(&g, 1, &c, &n, "missing", Some(member())).is_err());
        let remove = affiliation_candidate(&g, 1, &c, &n, "missing", None).unwrap();
        assert_eq!(
            remove.expected_record()["presentation"]["factions"],
            json!([{"targetId":" faction ","label":" mEmBeR "}])
        );
        assert!(affiliation_candidate(&g, 1, &c, &n, "old-faction", Some(member())).is_err());
        let edit = AffiliationEdit {
            label: " Friendly ".into(),
            classification: Classification::Member { role: None },
        };
        assert!(affiliation_candidate(&g, 1, &c, &n, " faction ", Some(edit)).is_err());
        let mut dirty = g.clone();
        dirty.dirty = true;
        assert!(affiliation_candidate(&dirty, 1, &c, &n, " faction ", None).is_err());
        assert!(affiliation_candidate(&g, 1, &c, &n, "faction", Some(member())).is_err());
    }
    #[test]
    fn directed_structure_preserves_historical_and_rejects_cycle() {
        let raw = faction();
        let old = structure(&raw).unwrap().unwrap();
        let c = catalog();
        let g = guard(Kind::Faction);
        let mut next = old.clone();
        next.rivals.push(DirectedLink {
            target_id: "second".into(),
            label: " rival exactly ".into(),
        });
        let m = structure_candidate(&g, 1, &c, &raw, Some(next.clone())).unwrap();
        assert_eq!(m.expected_record()["gmNotes"], "Private");
        assert_eq!(
            m.expected_record()["structure"]["allies"],
            raw["structure"]["allies"]
        );
        m.validate_ack(&json!({"revision":8,"faction":m.expected_record()}))
            .unwrap();
        next.parent_id = Some("second".into());
        assert!(structure_candidate(&g, 1, &c, &raw, Some(next)).is_err());
        let clear = structure_candidate(&g, 1, &c, &raw, None).unwrap();
        assert!(clear.params()["structure"].is_null());
        assert!(clear.expected_record().get("structure").is_none());
        let no_change = structure_candidate(&g, 1, &c, &raw, Some(old)).unwrap();
        assert_eq!(no_change.revision(), 7);
    }
    #[test]
    fn computed_page_and_stale_cross_page_npc_selection() {
        let g = guard(Kind::Faction);
        let c = catalog();
        let mut panel = Panel::open(g.clone(), faction(), &c).unwrap();
        let event = panel.event(&g, Action::QueryMembers(MemberScope::All, 0));
        let Some(Intent::Query(request)) = panel.activate(&event, &g, &c).unwrap() else {
            panic!()
        };
        let raw = json!({"revision":7,"factionId":" faction ","offset":0,"limit":50,"total":1,"nextOffset":null,"members":[{"npcId":" npc ","name":"Guide","nameTruncated":false,"label":" mEmBeR ","labelTruncated":false,"role":null,"archived":false}]});
        let page: MemberPage = serde_json::from_value(raw.clone()).unwrap();
        let mut bad = page.clone();
        bad.next_offset = Some(1);
        assert!(request.validate(&bad, &c).is_err());
        panel.adopt_page(&request, &g, &c, page).unwrap();
        let event = panel.event(&g, Action::SelectNpc(" npc ".into()));
        let Some(Intent::LoadNpc(load)) = panel.activate(&event, &g, &c).unwrap() else {
            panic!()
        };
        let mut wrong = g.clone();
        wrong.revision += 1;
        assert!(
            panel
                .adopt_npc(&load, &wrong, &c, json!({"revision":8,"npc":npc()}))
                .is_err()
        );
        panel
            .adopt_npc(&load, &g, &c, json!({"revision":7,"npc":npc()}))
            .unwrap();
        let event = panel.event(&g, Action::Classify(ClassificationChoice::Member));
        panel.activate(&event, &g, &c).unwrap();
        let event = panel.event(&g, Action::ApplyAffiliation);
        let Some(Intent::Mutation(m)) = panel.activate(&event, &g, &c).unwrap() else {
            panic!()
        };
        assert!(panel.still_matches(&m, &g, &c));
        let event = panel.event(&g, Action::CancelDraft);
        panel.input(&event, &g, Input::MemberRole).text = "late edit".into();
        assert!(!panel.still_matches(&m, &g, &c));
        assert!(panel.is_dirty());
    }
    #[test]
    fn page_continuations_use_exact_server_offsets_and_catalog_identity() {
        let c = catalog();
        let g = guard(Kind::Faction);
        let mut panel = Panel::open(g.clone(), faction(), &c).unwrap();
        let mut other = g.clone();
        other.host_generation += 1;
        assert!(structure_candidate(&other, 1, &c, &faction(), None).is_err());
        let e = panel.event(&g, Action::QueryMembers(MemberScope::All, 0));
        let Some(Intent::Query(q)) = panel.activate(&e, &g, &c).unwrap() else {
            panic!()
        };
        let page:MemberPage=serde_json::from_value(json!({"revision":7,"factionId":" faction ","offset":0,"limit":50,"total":2,"nextOffset":1,
          "members":[{"npcId":" npc ","name":"Guide","nameTruncated":false,"label":"Member","labelTruncated":false,"role":null,"archived":false}]})).unwrap();
        // Response byte budget can stop a page before its declared limit.
        panel.adopt_page(&q, &g, &c, page).unwrap();
        let e = panel.event(&g, Action::QueryMembers(MemberScope::All, 50));
        assert!(panel.activate(&e, &g, &c).is_err());
        let e = panel.event(&g, Action::QueryMembers(MemberScope::All, 1));
        let Some(Intent::Query(q)) = panel.activate(&e, &g, &c).unwrap() else {
            panic!()
        };
        let page:MemberPage=serde_json::from_value(json!({"revision":7,"factionId":" faction ","offset":1,"limit":50,"total":2,"nextOffset":null,
          "members":[{"npcId":"old","name":"Old","nameTruncated":false,"label":"Member","labelTruncated":false,"role":null,"archived":true}]})).unwrap();
        panel.adopt_page(&q, &g, &c, page).unwrap();
        assert_eq!(panel.member_back, vec![0]);
        let e = panel.event(&g, Action::QueryMembers(MemberScope::All, 0));
        assert!(matches!(
            panel.activate(&e, &g, &c).unwrap(),
            Some(Intent::Query(_))
        ));
    }
    #[test]
    fn acknowledged_remount_requires_and_recomputes_from_exact_new_hierarchy_catalog() {
        let prior = guard(Kind::Faction);
        let prior_catalog = catalog();
        let owner = faction();
        let mut panel = Panel::open(prior.clone(), owner.clone(), &prior_catalog).unwrap();
        assert_eq!(
            panel
                .hierarchy_rows
                .iter()
                .map(|r| r.id.as_str())
                .collect::<Vec<_>>(),
            vec!["second"]
        );

        let select = panel.event(&prior, Action::SelectStructureTarget("second".into()));
        panel.activate(&select, &prior, &prior_catalog).unwrap();
        let label = panel.event(&prior, Action::SetRelation(Relation::Rival));
        panel.input(&label, &prior, Input::DirectedLabel).text = "Rival".into();
        let event = panel.event(&prior, Action::SetRelation(Relation::Rival));
        let Some(Intent::Mutation(mutation)) =
            panel.activate(&event, &prior, &prior_catalog).unwrap()
        else {
            panic!()
        };
        let mut accepted_guard = prior.clone();
        accepted_guard.revision = mutation.revision();
        let accepted_owner = mutation.expected_record().clone();
        let ack = json!({"revision":mutation.revision(),"faction":accepted_owner.clone()});

        // Model the exact revised registry: the child edge moved after the
        // acknowledged revision, so the accepted hierarchy no longer contains it.
        let mut accepted_factions = prior_catalog.factions.clone();
        accepted_factions
            .iter_mut()
            .find(|c| c.id == "second")
            .unwrap()
            .name = "Moved Annex".into();
        let mut accepted_parents = prior_catalog.parents.clone();
        accepted_parents.insert("second".into(), Some("old-faction".into()));
        let accepted_catalog = Catalog::new(
            CatalogOrigin::from_guard(&accepted_guard),
            prior_catalog.npcs.clone(),
            accepted_factions,
            accepted_parents,
        )
        .unwrap();
        assert!(prior_catalog.matches(&prior));
        assert!(!prior_catalog.matches(&accepted_guard));
        assert!(accepted_catalog.matches(&accepted_guard));

        // A stale pre-ack catalog must fail closed and preserve the prior form.
        assert!(
            panel
                .remount_after_ack(
                    &mutation,
                    &prior,
                    &prior_catalog,
                    AcceptedFactionOwner {
                        guard: accepted_guard.clone(),
                        record: accepted_owner.clone(),
                        catalog: &prior_catalog
                    },
                    &ack,
                )
                .is_err()
        );
        assert_eq!(panel.guard(), &prior);
        assert_eq!(
            panel
                .hierarchy_rows
                .iter()
                .map(|r| r.id.as_str())
                .collect::<Vec<_>>(),
            vec!["second"]
        );

        panel
            .remount_after_ack(
                &mutation,
                &prior,
                &prior_catalog,
                AcceptedFactionOwner {
                    guard: accepted_guard.clone(),
                    record: accepted_owner,
                    catalog: &accepted_catalog,
                },
                &ack,
            )
            .unwrap();
        assert_eq!(panel.guard(), &accepted_guard);
        assert!(accepted_catalog.matches(panel.guard()));
        assert!(
            panel.hierarchy_rows.is_empty(),
            "remount must recompute from accepted revised parent edges"
        );
        assert!(
            prior_catalog
                .hierarchy_outline(" faction ")
                .unwrap()
                .iter()
                .any(|r| r.id == "second")
        );
    }

    #[test]
    fn hidden_role_is_dirty_and_late_ime_rejects_remount() {
        let c = catalog();
        let g = guard(Kind::Npc);
        let mut raw = npc();
        raw["presentation"]["factions"][0]["classification"] = json!({"kind":"nonMember"});
        raw["presentation"]["nativeFactionAffiliations"] = json!(true);
        let mut panel = Panel::open(g.clone(), raw, &c).unwrap();
        let e = panel.event(&g, Action::SelectFaction(" faction ".into()));
        panel.activate(&e, &g, &c).unwrap();
        let e = panel.event(&g, Action::Classify(ClassificationChoice::Member));
        panel.activate(&e, &g, &c).unwrap();
        let e = panel.event(&g, Action::CancelDraft);
        panel.input(&e, &g, Input::MemberRole).text = "New role".into();
        let e = panel.event(&g, Action::Classify(ClassificationChoice::NonMember));
        panel.activate(&e, &g, &c).unwrap();
        assert!(panel.is_dirty(), "hidden edited role cannot become clean");
        let e = panel.event(&g, Action::ApplyAffiliation);
        let Some(Intent::Mutation(m)) = panel.activate(&e, &g, &c).unwrap() else {
            panic!()
        };
        assert_eq!(m.revision(), 7);
        let ack = json!({"revision":7,"npc":m.expected_record()});
        let e = panel.event(&g, Action::CancelDraft);
        panel
            .input(&e, &g, Input::AffiliationLabel)
            .text
            .push_str(" later");
        assert!(
            panel
                .remount_after_ack(
                    &m,
                    &g,
                    &c,
                    AcceptedFactionOwner {
                        guard: g.clone(),
                        record: m.expected_record().clone(),
                        catalog: &c
                    },
                    &ack,
                )
                .is_err()
        );
        assert!(panel.is_dirty());
    }
    #[test]
    fn canonical_faction_root_keys_survive_member_page_and_structure_form() {
        struct Fixture {
            panel: Panel,
            guard: Guard,
            catalog: Catalog,
            mutation: Option<Box<Mutation>>,
        }
        fn render(s: &Fixture, _: &mut rune::Cx<Fixture>) -> El {
            faction_view(
                &s.panel,
                &s.guard,
                &s.catalog,
                &Kit::neutral(true),
                "faction",
                |s: &mut Fixture, e, i| s.panel.input(e, &s.guard, i),
                |s: &mut Fixture, e| match s.panel.activate(&e, &s.guard, &s.catalog).unwrap() {
                    Some(Intent::Query(request)) => {
                        // Independent exact synthetic membership page, using
                        // the ordinary validated receipt and adoption path.
                        let page: MemberPage = serde_json::from_value(json!({
                            "revision":7,"factionId":" faction ","offset":0,"limit":50,"total":1,"nextOffset":null,
                            "members":[{"npcId":" npc ","name":"Guide","nameTruncated":false,
                              "label":"Member","labelTruncated":false,"role":null,"archived":false}]
                        })).unwrap();
                        s.panel
                            .adopt_page(&request, &s.guard, &s.catalog, page)
                            .unwrap();
                    }
                    Some(Intent::Mutation(mutation)) => s.mutation = Some(mutation),
                    None => {}
                    _ => panic!("unexpected navigation from local identity test"),
                },
            )
        }
        fn settle(rt: &mut rune::Runtime<Fixture>) {
            for _ in 0..300 {
                if !rt.frame(1. / 60.) && !rt.has_pending_input() {
                    return;
                }
            }
            panic!("Faction root fixture never settled")
        }
        fn tap(rt: &mut rune::Runtime<Fixture>, key: &str) {
            let (x, y) = rt.find(key).expect(key);
            rt.pointer_move(x, y);
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            settle(rt);
        }
        fn stable_paths(rt: &rune::Runtime<Fixture>) -> Vec<String> {
            let elements = rt.elements();
            let root = elements
                .iter()
                .find(|element| {
                    !element.exiting && element.key.as_deref() == Some("faction-canonical-panel")
                })
                .unwrap();
            let children = elements
                .iter()
                .filter(|element| {
                    !element.exiting
                        && element
                            .path
                            .rsplit_once('/')
                            .is_some_and(|(parent, _)| parent == root.path.as_str())
                })
                .collect::<Vec<_>>();
            assert!(!children.is_empty());
            assert!(
                children.iter().all(|child| child.key.is_some()),
                "canonical faction root contains unkeyed direct children"
            );
            [
                "faction-panel-title",
                "faction-panel-guidance",
                "faction-member-scopes",
                "faction-choose-npc",
                "faction-subfactions-title",
                "faction-subfactions-count",
                "faction-hierarchy-title",
                "faction-hierarchy-count",
                "faction-structure-title",
                "faction-choose-structure",
            ]
            .iter()
            .map(|key| {
                let matching = children
                    .iter()
                    .filter(|child| child.key.as_deref() == Some(*key))
                    .collect::<Vec<_>>();
                assert_eq!(matching.len(), 1, "one persistent section: {key}");
                matching[0].path.clone()
            })
            .collect()
        }

        let g = guard(Kind::Faction);
        let c = catalog();
        let mut rt = rune::Runtime::new(
            Fixture {
                panel: Panel::open(g.clone(), faction(), &c).unwrap(),
                guard: g,
                catalog: c,
                mutation: None,
            },
            render,
            (1500., 1600.),
            rune::Env::new(true, 1.),
        );
        settle(&mut rt);
        let initial = stable_paths(&rt);
        assert!(rt.find("faction-member-0").is_none());
        tap(&mut rt, "faction-members-all");
        assert!(rt.find("faction-member-0").is_some());
        assert_eq!(stable_paths(&rt), initial);
        assert!(rt.state.mutation.is_none());
        tap(&mut rt, "faction-structure-target-0");
        assert_eq!(rt.state.panel.structure_target.as_deref(), Some("second"));
        assert_eq!(stable_paths(&rt), initial);
        tap(&mut rt, "faction-relation-label");
        rt.paste("Private directed label");
        settle(&mut rt);
        rt.ime(rune::Ime::Preedit("未確定".into(), None, Vec::new()));
        settle(&mut rt);
        rt.update(|state, _| {
            state.guard.blocked = true;
            state.guard.input_blocked = false;
        });
        settle(&mut rt);
        assert_eq!(stable_paths(&rt), initial);
        assert!(rt.elements().iter().any(|element| element.key.as_deref()
            == Some("faction-relation-label")
            && element.focused
            && !element.exiting));
        assert_eq!(rt.state.panel.relation_label.text, "Private directed label");
        assert_eq!(
            rt.state
                .panel
                .relation_label
                .preedit()
                .map(|(text, _)| text),
            Some("未確定")
        );
        assert!(rt.state.mutation.is_none());
        rt.update(|state, _| {
            state.guard.blocked = false;
            state.panel.relation_label.cancel_composition();
        });
        settle(&mut rt);
        tap(&mut rt, "faction-ally-set");
        let mutation = rt
            .state
            .mutation
            .as_ref()
            .expect("one explicit directed link mutation");
        let mut expected = faction();
        expected["structure"]["allies"]
            .as_array_mut()
            .unwrap()
            .push(json!({
                "targetId":"second","label":"Private directed label"
            }));
        assert_eq!(mutation.expected_record(), &expected);
        assert_eq!(mutation.before_record(), &faction());
        assert_eq!(rt.state.panel.owner, faction());
    }

    #[test]
    fn rune_role_input_heartbeat_composition_and_explicit_submit() {
        struct Fixture {
            panel: Panel,
            guard: Guard,
            catalog: Catalog,
            mutation: Option<Box<Mutation>>,
        }
        fn render(s: &Fixture, _: &mut rune::Cx<Fixture>) -> El {
            faction_view(
                &s.panel,
                &s.guard,
                &s.catalog,
                &Kit::neutral(true),
                "faction",
                |s: &mut Fixture, e, i| s.panel.input(e, &s.guard, i),
                |s: &mut Fixture, e| {
                    if let Ok(Some(Intent::Mutation(m))) =
                        s.panel.activate(&e, &s.guard, &s.catalog)
                    {
                        s.mutation = Some(m);
                    }
                },
            )
        }
        fn settle(rt: &mut rune::Runtime<Fixture>) {
            for _ in 0..300 {
                if !rt.frame(1. / 60.) && !rt.has_pending_input() {
                    return;
                }
            }
            panic!("Faction fixture never settled")
        }
        fn tap(rt: &mut rune::Runtime<Fixture>, key: &str) {
            let (x, y) = rt.find(key).expect(key);
            rt.pointer_move(x, y);
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            settle(rt);
        }
        let g = guard(Kind::Npc);
        let mut rt = rune::Runtime::new(
            Fixture {
                panel: Panel::open(g.clone(), npc(), &catalog()).unwrap(),
                guard: g,
                catalog: catalog(),
                mutation: None,
            },
            render,
            (1000., 900.),
            rune::Env::new(true, 1.),
        );
        settle(&mut rt);
        tap(&mut rt, "faction-affiliation-0");
        tap(&mut rt, "faction-class-member");
        tap(&mut rt, "faction-member-role");
        rt.paste(" Steward é ");
        settle(&mut rt);
        rt.ime(rune::Ime::Preedit("追加".into(), None, Vec::new()));
        settle(&mut rt);
        rt.state.guard.blocked = true;
        rt.state.guard.input_blocked = false;
        rt.invalidate();
        settle(&mut rt);
        rt.ime(rune::Ime::Preedit("追加文字".into(), None, Vec::new()));
        settle(&mut rt);
        assert_eq!(
            rt.state
                .panel
                .affiliation
                .as_ref()
                .unwrap()
                .role
                .preedit()
                .map(|(s, _)| s),
            Some("追加文字")
        );
        assert!(rt.state.mutation.is_none());
        rt.state.guard.blocked = false;
        rt.invalidate();
        settle(&mut rt);
        let g = rt.state.guard.clone();
        let e = rt.state.panel.event(&g, Action::ApplyAffiliation);
        assert!(rt.state.panel.activate(&e, &g, &rt.state.catalog).is_err());
        rt.state
            .panel
            .affiliation
            .as_mut()
            .unwrap()
            .role
            .cancel_composition();
        rt.invalidate();
        settle(&mut rt);
        tap(&mut rt, "faction-affiliation-apply");
        let m = rt.state.mutation.as_ref().unwrap();
        assert_eq!(m.params()["npcId"], " npc ");
        assert_eq!(m.params()["factionId"], " faction ");
        assert_eq!(
            m.params()["affiliation"]["classification"],
            json!({"kind":"member","role":" Steward é "})
        );
        assert_eq!(m.params()["affiliation"]["label"], " mEmBeR ");
    }
    #[test]
    fn actual_host_canonical_affiliation_and_structure_from_both_dossiers() {
        use std::{
            io::{BufRead, BufReader, Write},
            process::{Command, Stdio},
        };
        let host = std::env::var_os("CAMPAIGN_HOST")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/campaign")
            });
        let mut child = Command::new(host)
            .arg("serve")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("build compatible campaign CLI");
        let mut input = child.stdin.take().unwrap();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        let mut id = 0u64;
        let mut call = |method: &str, params: Value| {
            id += 1;
            writeln!(
                input,
                "{}",
                json!({"jsonrpc":"2.0","id":id,"method":method,"params":params})
            )
            .unwrap();
            input.flush().unwrap();
            let mut line = String::new();
            output.read_line(&mut line).unwrap();
            let response: Value = serde_json::from_str(&line).unwrap();
            response
                .get("result")
                .unwrap_or_else(|| panic!("{method}: {response}"))
                .clone()
        };
        let created = call(
            "campaign.new",
            json!({"name":"Synthetic canonical relations","expectedRevision":0}),
        );
        let campaign_id = created["campaign"]["id"].as_str().unwrap().to_owned();
        let n = call("npc.create", json!({"name":"Guide","expectedRevision":1}));
        let f = call(
            "faction.create",
            json!({"name":"Guild","expectedRevision":2}),
        );
        let other = call(
            "faction.create",
            json!({"name":"Annex","expectedRevision":3}),
        );
        let np = n["npc"].clone();
        let fa = f["faction"].clone();
        let second = other["faction"].clone();
        let nid = record_id(&np).unwrap().to_owned();
        let fid = record_id(&fa).unwrap().to_owned();
        let oid = record_id(&second).unwrap().to_owned();
        let mut g = Guard {
            host_generation: 1,
            package_path: None,
            campaign_id,
            revision: 4,
            owner_kind: Kind::Npc,
            owner_id: nid.clone(),
            draft_generation: 1,
            blocked: false,
            input_blocked: false,
            dirty: false,
        };
        let catalog = |g: &Guard| {
            Catalog::new(
                CatalogOrigin::from_guard(g),
                vec![Choice {
                    id: nid.clone(),
                    name: "Guide".into(),
                    archived: false,
                }],
                vec![
                    Choice {
                        id: fid.clone(),
                        name: "Guild".into(),
                        archived: false,
                    },
                    Choice {
                        id: oid.clone(),
                        name: "Annex".into(),
                        archived: false,
                    },
                ],
                HashMap::from([(fid.clone(), None), (oid.clone(), None)]),
            )
            .unwrap()
        };
        let c = catalog(&g);
        let m = affiliation_candidate(
            &g,
            1,
            &c,
            &np,
            &fid,
            Some(AffiliationEdit {
                label: "Member".into(),
                classification: Classification::Member {
                    role: Some(" Steward é ".into()),
                },
            }),
        )
        .unwrap();
        let ack = call(m.method(), m.params().clone());
        m.validate_ack(&ack).unwrap();
        let accepted_npc = ack["npc"].clone();
        g.revision = 5;
        g.owner_kind = Kind::Faction;
        g.owner_id = fid.clone();
        let c = catalog(&g);
        let q = MemberRequest {
            guard: g.clone(),
            epoch: 2,
            query: MemberQuery {
                faction_id: fid.clone(),
                scope: MemberScope::Active,
                offset: 0,
                limit: 50,
            },
        };
        let page: MemberPage =
            serde_json::from_value(call(MemberRequest::METHOD, json!(q.query))).unwrap();
        q.validate(&page, &c).unwrap();
        assert_eq!(page.members[0].role.as_deref(), Some(" Steward é "));
        let m = affiliation_candidate(
            &g,
            2,
            &c,
            &accepted_npc,
            &fid,
            Some(AffiliationEdit {
                label: "Friendly".into(),
                classification: Classification::NonMember {},
            }),
        )
        .unwrap();
        let ack = call(m.method(), m.params().clone());
        m.validate_ack(&ack).unwrap();
        g.revision = 6;
        let c = catalog(&g);
        let q = MemberRequest {
            guard: g.clone(),
            epoch: 3,
            query: MemberQuery {
                faction_id: fid.clone(),
                scope: MemberScope::Active,
                offset: 0,
                limit: 50,
            },
        };
        let page: MemberPage =
            serde_json::from_value(call(MemberRequest::METHOD, json!(q.query))).unwrap();
        q.validate(&page, &c).unwrap();
        assert_eq!(page.total, 0);
        let m = structure_candidate(
            &g,
            3,
            &c,
            &fa,
            Some(Structure {
                parent_id: None,
                allies: vec![DirectedLink {
                    target_id: oid.clone(),
                    label: " historical treaty ".into(),
                }],
                rivals: vec![],
            }),
        )
        .unwrap();
        let ack = call(m.method(), m.params().clone());
        m.validate_ack(&ack).unwrap();
        let other = call("faction.get", json!({"factionId":oid}));
        assert_eq!(
            other["faction"], second,
            "directed structure does not infer a reciprocal link"
        );
        drop(input);
        assert!(child.wait().unwrap().success());
    }
}
