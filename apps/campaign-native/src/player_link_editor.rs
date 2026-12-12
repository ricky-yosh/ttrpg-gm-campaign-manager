//! Explicit GM permission for the core's six exact player-link kinds.
//! Private accepted registry is read on the worker; only bounded names,
//! typed identities, eligibility and a digest reach this editor. The player
//! renderer uses a disjoint, strict relation+name-only summary DTO.
use base64::{Engine, engine::general_purpose::STANDARD};
use rune::{El, col, row, text};
use rune_kit::{Button, ButtonVariant, Kit};
use serde::{Deserialize, Deserializer, Serialize, de};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, Write},
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

const MAX_LINKS: usize = 128;
const MAX_PERMISSION_BYTES: usize = 1024 * 1024 - 8192;
const MAX_OWNER: usize = 64;
const MAX_ID: usize = 1024;
const MAX_NAME: usize = 512;
const MAX_ROWS: usize = 4096;
const PAGE: usize = 12;
const FOG_SIDE: usize = 256;
const FOG_BYTES: usize = FOG_SIDE * FOG_SIDE / 8;
static NEXT_SNAPSHOT: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(crate) enum Link {
    FactionParent {
        child_id: String,
        parent_id: String,
    },
    FactionAlly {
        source_id: String,
        target_id: String,
    },
    FactionRival {
        source_id: String,
        target_id: String,
    },
    FactionMember {
        npc_id: String,
        faction_id: String,
    },
    MapOf {
        location_id: String,
        map_id: String,
    },
    AppearsOn {
        location_id: String,
        map_id: String,
        pin_id: String,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Relation {
    Parent,
    Child,
    Ally,
    AlliedFrom,
    Rival,
    RivaledFrom,
    Member,
    MapOf,
    AppearsOn,
}
impl Relation {
    fn label(self) -> &'static str {
        match self {
            Self::Parent => "Parent faction",
            Self::Child => "Child faction",
            Self::Ally => "Ally",
            Self::AlliedFrom => "Allied from",
            Self::Rival => "Rival",
            Self::RivaledFrom => "Rivaled from",
            Self::Member => "Member",
            Self::MapOf => "Map of",
            Self::AppearsOn => "Appears on",
        }
    }
    fn valid(self, owner: OwnerKind) -> bool {
        matches!(self, Self::MapOf | Self::AppearsOn) == (owner == OwnerKind::Location)
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Summary {
    pub kind: Relation,
    #[serde(deserialize_with = "summary_name")]
    pub name: String,
}
fn summary_name<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let value = String::deserialize(d)?;
    if value.len() > MAX_NAME {
        return Err(de::Error::custom(
            "Public link name exceeds 512 UTF-8 bytes.",
        ));
    }
    Ok(value)
}
fn summaries<'de, D: Deserializer<'de>>(d: D, owner: OwnerKind) -> Result<Vec<Summary>, D::Error> {
    struct Visitor(OwnerKind);
    impl<'de> de::Visitor<'de> for Visitor {
        type Value = Vec<Summary>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("up to 64 owner-qualified public relation/name summaries")
        }
        fn visit_seq<A: de::SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            let mut values = Vec::new();
            while let Some(value) = seq.next_element::<Summary>()? {
                if values.len() >= MAX_OWNER || !value.kind.valid(self.0) {
                    return Err(de::Error::custom(
                        "Invalid public relationship summary kind or count.",
                    ));
                }
                values.push(value);
            }
            if values.is_empty() {
                return Err(de::Error::custom(
                    "Empty public link summaries must be omitted.",
                ));
            }
            Ok(values)
        }
    }
    d.deserialize_seq(Visitor(owner))
}
pub(crate) fn faction_summaries<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Summary>, D::Error> {
    summaries(d, OwnerKind::Faction)
}
pub(crate) fn directory_summaries<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<Vec<Summary>, D::Error> {
    struct Visitor;
    impl<'de> de::Visitor<'de> for Visitor {
        type Value = Vec<Summary>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("1–64 public directory relation/name summaries")
        }
        fn visit_seq<A: de::SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            let mut values = Vec::new();
            while let Some(value) = seq.next_element::<Summary>()? {
                if values.len() >= MAX_OWNER {
                    return Err(de::Error::custom(
                        "Directory relationship summary limit exceeded.",
                    ));
                }
                values.push(value);
            }
            if values.is_empty() {
                return Err(de::Error::custom(
                    "Empty public link summaries must be omitted.",
                ));
            }
            Ok(values)
        }
    }
    d.deserialize_seq(Visitor)
}
pub(crate) fn location_summaries<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<Vec<Summary>, D::Error> {
    summaries(d, OwnerKind::Location)
}
/// Only the public DTO can enter this view, not GM Link, registry, lookup or
/// actions. Keys are positional, never a private identity.
pub(crate) fn summary_view(links: &[Summary], prefix: &str, full: bool) -> El {
    let mut view = col()
        .key(format!("{prefix}-links"))
        .w_full()
        .min_w(0.)
        .gap(if full { 8. } else { 4. });
    if !links.is_empty() {
        view = view.child(
            text("Connections")
                .font(rune::TextStyle::new(if full { 19. } else { 14. }, 600.))
                .wrap(),
        );
    }
    for (i, link) in links.iter().enumerate() {
        view = view.child(
            text(format!("{}: {}", link.kind.label(), link.name))
                .key(format!("{prefix}-link-{i}"))
                .font(rune::TextStyle::new(if full { 18. } else { 13. }, 400.))
                .wrap(),
        );
    }
    view
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum OwnerKind {
    Faction,
    Location,
}
impl OwnerKind {
    fn collection(self) -> &'static str {
        match self {
            Self::Faction => "factions",
            Self::Location => "locations",
        }
    }
    fn wire(self) -> &'static str {
        match self {
            Self::Faction => "faction",
            Self::Location => "location",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Owner {
    pub kind: OwnerKind,
    pub id: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Scope {
    pub host_generation: u64,
    pub campaign_id: String,
    pub path: Option<PathBuf>,
    pub revision: u64,
    pub dirty: bool,
    pub owner: Owner,
}
impl Scope {
    fn valid(&self) -> bool {
        !self.campaign_id.trim().is_empty() && !self.owner.id.trim().is_empty()
    }
    fn same_owner(&self, next: &Self) -> bool {
        self.host_generation == next.host_generation
            && self.campaign_id == next.campaign_id
            && self.path == next.path
            && self.owner == next.owner
    }
}
impl Link {
    fn ids(&self) -> Vec<&str> {
        match self {
            Self::FactionParent {
                child_id,
                parent_id,
            } => vec![child_id, parent_id],
            Self::FactionAlly {
                source_id,
                target_id,
            }
            | Self::FactionRival {
                source_id,
                target_id,
            } => vec![source_id, target_id],
            Self::FactionMember { npc_id, faction_id } => vec![npc_id, faction_id],
            Self::MapOf {
                location_id,
                map_id,
            } => vec![location_id, map_id],
            Self::AppearsOn {
                location_id,
                map_id,
                pin_id,
            } => vec![location_id, map_id, pin_id],
        }
    }
    fn owners(&self) -> Vec<(OwnerKind, &str)> {
        match self {
            Self::FactionParent {
                child_id,
                parent_id,
            } => vec![
                (OwnerKind::Faction, child_id),
                (OwnerKind::Faction, parent_id),
            ],
            Self::FactionAlly {
                source_id,
                target_id,
            }
            | Self::FactionRival {
                source_id,
                target_id,
            } => vec![
                (OwnerKind::Faction, source_id),
                (OwnerKind::Faction, target_id),
            ],
            Self::FactionMember { faction_id, .. } => vec![(OwnerKind::Faction, faction_id)],
            Self::MapOf { location_id, .. } | Self::AppearsOn { location_id, .. } => {
                vec![(OwnerKind::Location, location_id)]
            }
        }
    }
    fn valid(&self) -> bool {
        self.ids()
            .iter()
            .all(|id| !id.trim().is_empty() && id.len() <= MAX_ID)
    }
    fn owner_target(&self, owner: &Owner) -> Option<(Relation, &'static str, &str)> {
        let id = &owner.id;
        Some(match (owner.kind, self) {
            (
                OwnerKind::Faction,
                Self::FactionParent {
                    child_id,
                    parent_id,
                },
            ) if child_id == id => (Relation::Parent, "factions", parent_id.as_str()),
            (
                OwnerKind::Faction,
                Self::FactionParent {
                    child_id,
                    parent_id,
                },
            ) if parent_id == id => (Relation::Child, "factions", child_id.as_str()),
            (
                OwnerKind::Faction,
                Self::FactionAlly {
                    source_id,
                    target_id,
                },
            ) if source_id == id => (Relation::Ally, "factions", target_id.as_str()),
            (
                OwnerKind::Faction,
                Self::FactionAlly {
                    source_id,
                    target_id,
                },
            ) if target_id == id => (Relation::AlliedFrom, "factions", source_id.as_str()),
            (
                OwnerKind::Faction,
                Self::FactionRival {
                    source_id,
                    target_id,
                },
            ) if source_id == id => (Relation::Rival, "factions", target_id.as_str()),
            (
                OwnerKind::Faction,
                Self::FactionRival {
                    source_id,
                    target_id,
                },
            ) if target_id == id => (Relation::RivaledFrom, "factions", source_id.as_str()),
            (OwnerKind::Faction, Self::FactionMember { npc_id, faction_id })
                if faction_id == id =>
            {
                (Relation::Member, "npcs", npc_id.as_str())
            }
            (
                OwnerKind::Location,
                Self::MapOf {
                    location_id,
                    map_id,
                },
            ) if location_id == id => (Relation::MapOf, "maps", map_id.as_str()),
            (
                OwnerKind::Location,
                Self::AppearsOn {
                    location_id,
                    map_id,
                    ..
                },
            ) if location_id == id => (Relation::AppearsOn, "maps", map_id.as_str()),
            _ => return None,
        })
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Listing {
    pub revision: u64,
    #[serde(deserialize_with = "link_list")]
    pub links: Vec<Link>,
}
fn permission_budget(links: &[Link]) -> bool {
    struct Count(usize);
    impl Write for Count {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0 = self.0.saturating_add(bytes.len());
            if self.0 > MAX_PERMISSION_BYTES {
                return Err(io::Error::other("permission budget"));
            }
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    serde_json::to_writer(Count(0), links).is_ok()
}
fn link_list<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Link>, D::Error> {
    struct Visitor;
    impl<'de> de::Visitor<'de> for Visitor {
        type Value = Vec<Link>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("bounded exact player-link permission list")
        }
        fn visit_seq<A: de::SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            let mut links = Vec::new();
            while let Some(link) = seq.next_element::<Link>()? {
                if links.len() >= MAX_LINKS || !link.valid() || links.contains(&link) {
                    return Err(de::Error::custom("Invalid exact player permission list."));
                }
                links.push(link);
            }
            if !permission_budget(&links) {
                return Err(de::Error::custom(
                    "Player permission metadata exceeds budget.",
                ));
            }
            Ok(links)
        }
    }
    d.deserialize_seq(Visitor)
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct RawInspection {
    revision: u64,
    dirty: bool,
    #[serde(deserialize_with = "Option::<PathBuf>::deserialize")]
    path: Option<PathBuf>,
    campaign: Value,
}
impl RawInspection {
    /// Convert only the same worker-verified raw body, never a separate
    /// unchecked same-revision campaign response.
    pub(crate) fn overview(&self) -> Result<crate::client::CampaignState, String> {
        let campaign = crate::client::CampaignOverview::deserialize(&self.campaign)
            .map_err(|_| "Unsupported accepted campaign overview.")?;
        Ok(crate::client::CampaignState {
            revision: self.revision,
            dirty: self.dirty,
            path: self.path.clone(),
            campaign: Some(campaign),
        })
    }
    pub(crate) fn verify_owner(&self, owner: &Owner, expected: &Value) -> Result<(), String> {
        let rows = as_array(&self.campaign, owner.kind.collection())?;
        let mut matched = rows
            .iter()
            .filter(|r| r["id"].as_str() == Some(owner.id.as_str()));
        if matched.next() != Some(expected) || matched.next().is_some() {
            return Err("Exact player-link owner readback differs.".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Row {
    link: Link,
    relation: Relation,
    name: String,
    eligible: bool,
    revealed: bool,
    public_name: Option<String>,
    reason: &'static str,
}
fn as_array<'a>(value: &'a Value, key: &str) -> Result<&'a Vec<Value>, String> {
    value
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("Missing accepted {key} array."))
}
fn string<'a>(value: &'a Value, key: &str) -> Result<&'a str, String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("Missing accepted {key} string."))
}
fn optional_string<'a>(value: &'a Value, key: &str) -> Result<Option<&'a str>, String> {
    match value.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s)),
        _ => Err(format!("Invalid accepted {key}.")),
    }
}
fn bounded(s: &str) -> String {
    let mut out: String = s.chars().take(160).collect();
    if out.len() < s.len() {
        out.push('…');
    }
    out
}
type Registry<'a> = BTreeMap<&'a str, &'a Value>;
fn registry<'a>(raw: &'a Value, key: &str) -> Result<Registry<'a>, String> {
    let mut out = Registry::new();
    for r in as_array(raw, key)? {
        let id = string(r, "id")?;
        if id.is_empty() || (key != "npcs" && id.trim().is_empty()) || out.insert(id, r).is_some() {
            return Err("Duplicate/invalid accepted record identity.".into());
        }
        string(r, "name")?;
    }
    Ok(out)
}
fn id_set<'a>(value: &'a Value, key: &str) -> Result<BTreeSet<&'a str>, String> {
    let mut set = BTreeSet::new();
    for value in as_array(value, key)? {
        let id = value.as_str().ok_or("Invalid accepted ID array.")?;
        if id.trim().is_empty() || !set.insert(id) {
            return Err("Duplicate/invalid accepted ID.".into());
        }
    }
    Ok(set)
}
fn point_revealed(encoded: &str, x: f64, y: f64) -> bool {
    if encoded.len() != FOG_BYTES.div_ceil(3) * 4 {
        return false;
    }
    let Ok(bytes) = STANDARD.decode(encoded) else {
        return false;
    };
    if bytes.len() != FOG_BYTES || STANDARD.encode(&bytes) != encoded {
        return false;
    }
    let axis = |v: f64| -> Option<(usize, usize)> {
        if !v.is_finite() || !(0.0..=1.0).contains(&v) {
            return None;
        }
        let a = v * FOG_SIDE as f64;
        let upper = (a.floor() as usize).min(FOG_SIDE - 1);
        let lower = if a.fract() == 0.0 && a > 0.0 && a < FOG_SIDE as f64 {
            upper - 1
        } else {
            upper
        };
        Some((lower, upper))
    };
    let (Some((x0, x1)), Some((y0, y1))) = (axis(x), axis(y)) else {
        return false;
    };
    (y0..=y1).all(|y| {
        (x0..=x1).all(|x| {
            let i = y * FOG_SIDE + x;
            bytes[i / 8] & (1 << (i % 8)) != 0
        })
    })
}
struct Catalog<'a> {
    factions: Registry<'a>,
    npcs: Registry<'a>,
    locations: Registry<'a>,
    maps: Registry<'a>,
    known_factions: BTreeSet<&'a str>,
    known_npcs: BTreeSet<&'a str>,
    archived: BTreeSet<(&'a str, &'a str)>,
}
impl<'a> Catalog<'a> {
    fn new(raw: &'a Value) -> Result<Self, String> {
        let mut archived = BTreeSet::new();
        for entry in as_array(&raw["recordLifecycle"], "archived")? {
            if !archived.insert((string(entry, "kind")?, string(entry, "id")?)) {
                return Err("Duplicate lifecycle identity.".into());
            }
        }
        Ok(Self {
            factions: registry(raw, "factions")?,
            npcs: registry(raw, "npcs")?,
            locations: registry(raw, "locations")?,
            maps: registry(raw, "maps")?,
            known_factions: id_set(&raw["partyKnowledge"], "factionIds")?,
            known_npcs: id_set(&raw["partyKnowledge"], "npcIds")?,
            archived,
        })
    }
    fn registry(&self, collection: &str) -> &Registry<'a> {
        match collection {
            "factions" => &self.factions,
            "npcs" => &self.npcs,
            "locations" => &self.locations,
            "maps" => &self.maps,
            _ => unreachable!(),
        }
    }
    fn active(&self, kind: &str, id: &str) -> bool {
        let collection = match kind {
            "faction" => "factions",
            "npc" => "npcs",
            "location" => "locations",
            "map" => "maps",
            _ => return false,
        };
        self.registry(collection).contains_key(id) && !self.archived.contains(&(kind, id))
    }
    fn faction_known(&self, id: &str) -> bool {
        self.active("faction", id) && self.known_factions.contains(id)
    }
    fn npc_known(&self, id: &str) -> bool {
        self.active("npc", id) && self.known_npcs.contains(id)
    }
    fn location_known(&self, id: &str) -> bool {
        self.active("location", id)
            && self
                .locations
                .get(id)
                .is_some_and(|l| matches!(l["partyKnowledge"].as_str(), Some("known" | "visited")))
    }
    fn candidates(&self, owner: &Owner) -> Result<Vec<Link>, String> {
        let mut rows = BTreeSet::new();
        let mut add = |link: Link| -> Result<(), String> {
            if link.owner_target(owner).is_some() && (rows.len() >= MAX_ROWS || !rows.insert(link))
            {
                return Err("Duplicate or excessive accepted player-link candidates.".into());
            }
            Ok(())
        };
        match owner.kind {
            OwnerKind::Faction => {
                for (id, f) in &self.factions {
                    let Some(structure) = f.get("structure").filter(|v| !v.is_null()) else {
                        continue;
                    };
                    if let Some(parent) = optional_string(structure, "parentId")? {
                        add(Link::FactionParent {
                            child_id: (*id).into(),
                            parent_id: parent.into(),
                        })?;
                    }
                    for (key, rival) in [("allies", false), ("rivals", true)] {
                        for edge in as_array(structure, key)? {
                            let target = string(edge, "targetId")?.to_owned();
                            add(if rival {
                                Link::FactionRival {
                                    source_id: (*id).into(),
                                    target_id: target,
                                }
                            } else {
                                Link::FactionAlly {
                                    source_id: (*id).into(),
                                    target_id: target,
                                }
                            })?;
                        }
                    }
                }
                for (id, npc) in &self.npcs {
                    for edge in as_array(&npc["presentation"], "factions")? {
                        let target = string(edge, "targetId")?;
                        if target != owner.id {
                            continue;
                        }
                        let member = match edge.get("classification") {
                            None | Some(Value::Null) => {
                                string(edge, "label")?.trim().eq_ignore_ascii_case("member")
                            }
                            Some(c) => match string(c, "kind")? {
                                "member" => true,
                                "nonMember" | "unclassified" => false,
                                _ => return Err("Unknown canonical faction classification.".into()),
                            },
                        };
                        if member {
                            add(Link::FactionMember {
                                npc_id: (*id).into(),
                                faction_id: target.into(),
                            })?;
                        }
                    }
                }
            }
            OwnerKind::Location => {
                for (id, map) in &self.maps {
                    if id_set(map, "locationIds")?.contains(owner.id.as_str()) {
                        add(Link::MapOf {
                            location_id: owner.id.clone(),
                            map_id: (*id).into(),
                        })?;
                    }
                    let mut pins = BTreeSet::new();
                    for pin in as_array(map, "pins")? {
                        let pin_id = string(pin, "id")?;
                        if !pins.insert(pin_id) {
                            return Err("Duplicate accepted pin identity.".into());
                        }
                        if string(pin, "locationId")? == owner.id {
                            add(Link::AppearsOn {
                                location_id: owner.id.clone(),
                                map_id: (*id).into(),
                                pin_id: pin_id.into(),
                            })?;
                        }
                    }
                }
            }
        }
        Ok(rows.into_iter().collect())
    }
    fn eligibility(&self, link: &Link) -> (&'static str, Option<&str>) {
        if !link.valid() {
            return ("Exact identity exceeds reveal budget.", None);
        }
        match link {
            Link::FactionParent {
                child_id,
                parent_id,
            } => {
                if self.faction_known(child_id) && self.faction_known(parent_id) {
                    ("Eligible; Save required.", None)
                } else {
                    ("Both factions must be active and known.", None)
                }
            }
            Link::FactionAlly {
                source_id,
                target_id,
            }
            | Link::FactionRival {
                source_id,
                target_id,
            } => {
                if self.faction_known(source_id) && self.faction_known(target_id) {
                    ("Eligible; Save required.", None)
                } else {
                    ("Both factions must be active and known.", None)
                }
            }
            Link::FactionMember { npc_id, faction_id } => {
                if self.npc_known(npc_id) && self.faction_known(faction_id) {
                    ("Eligible; Save required.", None)
                } else {
                    ("NPC and faction must be active and known.", None)
                }
            }
            Link::MapOf {
                location_id,
                map_id,
            }
            | Link::AppearsOn {
                location_id,
                map_id,
                ..
            } => {
                if !self.location_known(location_id) || !self.active("map", map_id) {
                    return (
                        "Location must be known/visited and both records active.",
                        None,
                    );
                }
                let map = self.maps[map_id.as_str()];
                let Some(title) = map["visibility"]["publicTitle"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                else {
                    return ("Map needs an explicit public title.", None);
                };
                if let Link::AppearsOn { pin_id, .. } = link {
                    let pin = map["pins"]
                        .as_array()
                        .and_then(|pins| pins.iter().find(|p| p["id"].as_str() == Some(pin_id)));
                    let visible = pin.is_some_and(|p| {
                        let destination = optional_string(p, "destinationMapId");
                        destination.is_ok_and(|id| {
                            !id.is_some_and(|id| self.archived.contains(&("map", id)))
                        }) && map["visibility"]["pins"][pin_id]["visible"].as_bool() == Some(true)
                            && map["visibility"]["fog"]["revealed"].as_str().is_some_and(
                                |encoded| {
                                    point_revealed(
                                        encoded,
                                        p["x"].as_f64().unwrap_or(f64::NAN),
                                        p["y"].as_f64().unwrap_or(f64::NAN),
                                    )
                                },
                            )
                    });
                    if !visible {
                        return (
                            "Exact pin must be visible on revealed terrain with active destination.",
                            Some(title),
                        );
                    }
                }
                ("Eligible; Save required.", Some(title))
            }
        }
    }
}
type Fingerprint = [u8; 32];
struct DigestWriter(Sha256);
impl Write for DigestWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.update(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
fn fingerprint(raw: &Value) -> Result<Fingerprint, String> {
    let mut writer = DigestWriter(Sha256::new());
    serde_json::to_writer(&mut writer, raw).map_err(|_| "Player link proof encoding failed.")?;
    Ok(writer.0.finalize().into())
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Snapshot {
    pub scope: Scope,
    epoch: u64,
    rows: Vec<Row>,
    permissions: Vec<Link>,
    invariant: Fingerprint,
    archived: bool,
}
impl Snapshot {
    pub(crate) const GET: &'static str = "playerLink.list";
    pub(crate) fn inspect(scope: Scope, raw: RawInspection, list: Listing) -> Result<Self, String> {
        if !scope.valid()
            || raw.revision != scope.revision
            || raw.dirty != scope.dirty
            || raw.path != scope.path
            || list.revision != scope.revision
            || raw.campaign["id"].as_str() != Some(&scope.campaign_id)
        {
            return Err("Player link campaign inspection is stale.".into());
        }
        let mut raw = raw.campaign;
        let permissions: Vec<Link> = match raw.get("playerLinkReveals") {
            None => vec![],
            Some(value) => link_list(value).map_err(|_| "Malformed accepted player links.")?,
        };
        let unique: BTreeSet<_> = permissions.iter().collect();
        let mut owners = BTreeMap::new();
        for link in &permissions {
            for owner in link.owners() {
                let count = owners.entry(owner).or_insert(0);
                *count += 1;
                if *count > MAX_OWNER {
                    return Err("Accepted player link owner exceeds authorization limit.".into());
                }
            }
        }

        if permissions != list.links
            || permissions.len() > MAX_LINKS
            || unique.len() != permissions.len()
            || permissions.iter().any(|l| !l.valid())
        {
            return Err("Independent player permission list differs from campaign.".into());
        }
        let catalog = Catalog::new(&raw)?;
        if !catalog
            .registry(scope.owner.kind.collection())
            .contains_key(scope.owner.id.as_str())
        {
            return Err("Player link owner unavailable.".into());
        }
        let archived = !catalog.active(scope.owner.kind.wire(), &scope.owner.id);
        let candidates = catalog.candidates(&scope.owner)?;
        if permissions
            .iter()
            .filter(|l| l.owner_target(&scope.owner).is_some())
            .any(|l| !candidates.contains(l))
        {
            return Err("Accepted permission references a removed owner edge.".into());
        }
        let rows = candidates
            .into_iter()
            .map(|link| {
                let (relation, collection, id) =
                    link.owner_target(&scope.owner).expect("owner candidate");
                let name = catalog
                    .registry(collection)
                    .get(id)
                    .and_then(|r| r["name"].as_str())
                    .map(bounded)
                    .unwrap_or_else(|| "Unavailable record".into());
                let (reason, public_name) = catalog.eligibility(&link);
                let eligible = reason == "Eligible; Save required.";
                let public_name = public_name.map(bounded);
                Row {
                    revealed: permissions.contains(&link),
                    link,
                    relation,
                    name,
                    eligible,
                    public_name,
                    reason,
                }
            })
            .collect();
        let object = raw.as_object_mut().ok_or("Invalid campaign.")?;
        if !object.remove("updatedAt").is_some_and(|v| v.is_string()) {
            return Err("Missing campaign timestamp.".into());
        }
        object.remove("playerLinkReveals");
        Ok(Self {
            scope,
            epoch: NEXT_SNAPSHOT.fetch_add(1, Ordering::Relaxed),
            rows,
            permissions,
            invariant: fingerprint(&raw)?,
            archived,
        })
    }
    fn can_authorize(&self, link: &Link) -> bool {
        self.permissions.len() < MAX_LINKS
            && link.owners().iter().all(|owner| {
                self.permissions
                    .iter()
                    .filter(|existing| existing.owners().contains(owner))
                    .count()
                    < MAX_OWNER
            })
    }
    pub(crate) fn page_count(&self) -> usize {
        self.rows.len().div_ceil(PAGE).max(1)
    }
    fn action(&self, row: &Row, revealed: bool) -> Action {
        Action {
            scope: self.scope.clone(),
            epoch: self.epoch,
            edge: row.link.clone(),
            revealed,
            fingerprint: self.invariant,
        }
    }
    pub(crate) fn candidate(
        &self,
        current: &Scope,
        action: &Action,
        blocked: bool,
    ) -> Result<Submission, String> {
        if blocked
            || self.archived
            || current != &self.scope
            || action.scope != self.scope
            || action.epoch != self.epoch
            || action.fingerprint != self.invariant
        {
            return Err("Player-link editor stale, archived or blocked.".into());
        }
        let row = self
            .rows
            .iter()
            .find(|r| r.link == action.edge)
            .ok_or("Exact player link moved.")?;
        if row.revealed == action.revealed || action.revealed && !row.eligible {
            return Err("Player-link authorization unchanged or ineligible.".into());
        }
        let mut expected = self.permissions.clone();
        if action.revealed {
            if !self.can_authorize(&action.edge) {
                return Err("Player-link authorization limit reached.".into());
            }
            expected.push(action.edge.clone());
            expected.sort();
            if !permission_budget(&expected) {
                return Err("Player-link permission metadata exceeds budget.".into());
            }
        } else {
            expected.retain(|l| l != &action.edge);
        }
        Ok(Submission {
            scope: self.scope.clone(),
            edge: action.edge.clone(),
            revealed: action.revealed,
            before: self.permissions.clone(),
            expected,
            invariant: self.invariant,
        })
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Action {
    scope: Scope,
    epoch: u64,
    edge: Link,
    revealed: bool,
    fingerprint: Fingerprint,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Submission {
    pub scope: Scope,
    edge: Link,
    revealed: bool,
    before: Vec<Link>,
    expected: Vec<Link>,
    invariant: Fingerprint,
}
impl Submission {
    pub(crate) const METHOD: &'static str = "playerLink.set";
    pub(crate) fn matches_before(&self, s: &Snapshot) -> bool {
        s.scope == self.scope
            && s.permissions == self.before
            && s.invariant == self.invariant
            && s.rows.iter().any(|r| {
                r.link == self.edge && r.revealed != self.revealed && (!self.revealed || r.eligible)
            })
            && !s.archived
    }
    pub(crate) fn params(&self) -> Value {
        json!({"link":self.edge,"revealed":self.revealed,"expectedRevision":self.scope.revision})
    }
    pub(crate) fn verify_ack(
        &self,
        next: Scope,
        reply: Listing,
        raw: RawInspection,
        readback: Listing,
    ) -> Result<Snapshot, String> {
        if !self.scope.same_owner(&next)
            || self.scope.revision.checked_add(1) != Some(next.revision)
            || !next.dirty
            || reply.revision != next.revision
            || reply != readback
            || reply.links != self.expected
        {
            return Err(
                "Player-link acknowledgement differs; refresh explicitly, never retry.".into(),
            );
        }
        let after = Snapshot::inspect(next, raw, readback)?;
        if after.invariant != self.invariant || after.permissions != self.expected {
            return Err("Unrelated campaign fields differ after authorization; reconcile.".into());
        }
        Ok(after)
    }
}
pub(crate) fn view<S: 'static>(
    snapshot: Option<&Snapshot>,
    kit: &Kit,
    page: usize,
    blocked: bool,
    apply: fn(&mut S, Action),
    set_page: fn(&mut S, usize),
) -> El {
    let Some(s) = snapshot else {
        return col().child(
            text("Read accepted player-link permissions to inspect the exact eligible edges.")
                .wrap(),
        );
    };
    let page = page.min(s.page_count() - 1);
    let mut body=col().key("player-link-panel").w_full().min_w(0.).gap(5.)
      .child(text("Explicit player relationship permissions").font(rune::TextStyle::new(15.,600.)))
      .child(text("All links are private by default. Authorize or revoke each exact edge separately. Save is separate; Pause holds the already-visible frame. No knowledge, staging or navigation changes here.").wrap());
    for (i, r) in s.rows.iter().enumerate().skip(page * PAGE).take(PAGE) {
        let detail = r
            .link
            .ids()
            .iter()
            .map(|id| {
                format!(
                    "{:?}",
                    if id.len() <= MAX_ID {
                        (*id).to_owned()
                    } else {
                        bounded(id)
                    }
                )
            })
            .collect::<Vec<_>>()
            .join(" · ");
        let mut card = col()
            .key(format!("player-link-row-{i}"))
            .w_full()
            .min_w(0.)
            .gap(3.)
            .padding(5.)
            .fill(rune::color::hex("#202d34").unwrap())
            .child(text(format!("{} · {}", r.relation.label(), r.name)).wrap())
            .child(text(detail).wrap())
            .child(
                text(if r.revealed {
                    "Authorized in working record"
                } else {
                    "Private (not authorized)"
                })
                .wrap(),
            )
            .child(text(r.reason).wrap());
        if let Some(name) = &r.public_name {
            card = card.child(text(format!("Explicit public map title: {name}")).wrap());
        }
        let action = s.action(r, !r.revealed);
        card = card.child(
            Button::new(if r.revealed {
                "Revoke player link"
            } else {
                "Authorize player link"
            })
            .variant(if r.revealed {
                ButtonVariant::Ghost
            } else {
                ButtonVariant::Contrast
            })
            .disabled(
                blocked || s.archived || !r.revealed && (!r.eligible || !s.can_authorize(&r.link)),
            )
            .on_press(move |app: &mut S| apply(app, action.clone()))
            .build(kit)
            .key(format!("player-link-set-{i}")),
        );
        body = body.child(card);
    }
    let mut pages = row()
        .gap(4.)
        .child(text(format!("Page {} of {}", page + 1, s.page_count())));
    if page > 0 {
        pages = pages.child(
            Button::new("Previous links")
                .disabled(blocked)
                .on_press(move |app: &mut S| set_page(app, page - 1))
                .build(kit)
                .key("player-link-prev"),
        );
    }
    if page + 1 < s.page_count() {
        pages = pages.child(
            Button::new("More links")
                .disabled(blocked)
                .on_press(move |app: &mut S| set_page(app, page + 1))
                .build(kit)
                .key("player-link-next"),
        );
    }
    body.child(pages)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::PublicFrame;
    fn raw() -> Value {
        json!({"id":"c","name":"Private","updatedAt":"before","partyKnowledge":{"npcIds":["npc"],"factionIds":[" f ","f","other"]},"recordLifecycle":{"archived":[]},
        "npcs":[{"id":"npc","name":"Scout","presentation":{"factions":[{"targetId":" f ","label":" mEmBeR ","classification":{"kind":"member","role":"PRIVATE_ROLE"}},{"targetId":"f","label":"Friendly"}]}},{"id":"other-npc","name":"Unknown","presentation":{"factions":[{"targetId":" f ","label":"Pending","classification":{"kind":"unclassified"}}]}},{"id":" ","name":"Legacy","presentation":{"factions":[]}}],
        "factions":[{"id":" f ","name":"Padded Faction","structure":{"parentId":"f","allies":[{"targetId":"other","label":"PRIVATE_ALLY"}],"rivals":[]}},
                    {"id":"f","name":"Faction","structure":{"parentId":null,"allies":[],"rivals":[{"targetId":" f ","label":"PRIVATE_RIVAL"}]}},{"id":"other","name":"Other"}],
        "locations":[{"id":" loc ","name":"Secret location","partyKnowledge":"visited"}],
        "maps":[{"id":"map","name":"PRIVATE_MAP","locationIds":[" loc "],"pins":[{"id":" pin ","locationId":" loc ","x":0.5,"y":0.5,"destinationMapId":null}],
               "visibility":{"publicTitle":"Public map","fog":{"revealed":STANDARD.encode([255;FOG_BYTES])},"pins":{" pin ":{"visible":true,"publicLabel":"PRIVATE_PIN_LABEL"}}}}],
        "sessions":[{"notes":"PRIVATE_SESSION"}]})
    }
    fn scope(owner: OwnerKind, id: &str) -> Scope {
        Scope {
            host_generation: 7,
            campaign_id: "c".into(),
            path: Some("/tmp/exact.campaign".into()),
            revision: 5,
            dirty: false,
            owner: Owner {
                kind: owner,
                id: id.into(),
            },
        }
    }
    fn inspect(s: &Scope, mut c: Value, permissions: Vec<Link>) -> Result<Snapshot, String> {
        if !permissions.is_empty() {
            c["playerLinkReveals"] = json!(permissions);
        }
        Snapshot::inspect(
            s.clone(),
            RawInspection {
                revision: s.revision,
                dirty: s.dirty,
                path: s.path.clone(),
                campaign: c,
            },
            Listing {
                revision: s.revision,
                links: permissions,
            },
        )
    }
    #[test]
    fn exact_faction_direction_and_membership_and_location_pin_visibility() {
        let f = scope(OwnerKind::Faction, " f ");
        let ss = inspect(&f, raw(), vec![]).unwrap();
        assert_eq!(
            ss.rows.iter().map(|r| r.relation).collect::<Vec<_>>(),
            vec![
                Relation::Parent,
                Relation::Ally,
                Relation::RivaledFrom,
                Relation::Member
            ]
        );
        assert!(ss.rows.iter().all(|r| r.eligible && !r.revealed));
        let other = inspect(&scope(OwnerKind::Faction, "f"), raw(), vec![]).unwrap();
        assert_eq!(
            other.rows.iter().map(|r| r.relation).collect::<Vec<_>>(),
            vec![Relation::Child, Relation::Rival]
        );
        let loc = scope(OwnerKind::Location, " loc ");
        let ss = inspect(&loc, raw(), vec![]).unwrap();
        assert_eq!(
            ss.rows.iter().map(|r| r.relation).collect::<Vec<_>>(),
            vec![Relation::MapOf, Relation::AppearsOn]
        );
        assert!(ss.rows.iter().all(|r| r.eligible));
        assert!(
            ss.rows
                .iter()
                .all(|r| r.public_name.as_deref() == Some("Public map"))
        );
        let mut hidden = raw();
        // One of four exact boundary tiles hidden: conservative gate must fail.
        let mut fog = [255; FOG_BYTES];
        let i = 127 * 256 + 127;
        fog[i / 8] &= !(1 << (i % 8));
        hidden["maps"][0]["visibility"]["fog"]["revealed"] = json!(STANDARD.encode(fog));
        let ss = inspect(&loc, hidden, vec![]).unwrap();
        assert!(ss.rows[0].eligible && !ss.rows[1].eligible);
        assert!(
            ss.candidate(&loc, &ss.action(&ss.rows[1], true), false)
                .is_err()
        );
        let mut archived = raw();
        archived["recordLifecycle"]["archived"] = json!([{"kind":"faction","id":"f"}]);
        let ss = inspect(&f, archived, vec![]).unwrap();
        assert!(!ss.rows[0].eligible);
    }
    #[test]
    fn stale_action_exact_ack_and_unrelated_raw_invariants() {
        let s = scope(OwnerKind::Faction, " f ");
        let ss = inspect(&s, raw(), vec![]).unwrap();
        let action = ss.action(&ss.rows[0], true);
        let sub = ss.candidate(&s, &action, false).unwrap();
        let reread = inspect(&s, raw(), vec![]).unwrap();
        assert!(
            reread.candidate(&s, &action, false).is_err(),
            "old read epoch cannot authorize"
        );

        assert_eq!(
            sub.params(),
            json!({"link":{"kind":"factionParent","childId":" f ","parentId":"f"},"revealed":true,"expectedRevision":5})
        );
        let mut wrong = s.clone();
        wrong.path = Some("/tmp/other.campaign".into());
        assert!(ss.candidate(&wrong, &action, false).is_err());
        assert!(ss.candidate(&s, &action, true).is_err());
        let next = Scope {
            revision: 6,
            dirty: true,
            ..s.clone()
        };
        let reply = Listing {
            revision: 6,
            links: sub.expected.clone(),
        };
        let make_raw = |mut campaign: Value| {
            campaign["playerLinkReveals"] = json!(sub.expected);
            campaign["updatedAt"] = json!("new");
            RawInspection {
                revision: 6,
                dirty: true,
                path: s.path.clone(),
                campaign,
            }
        };
        let accepted = sub
            .verify_ack(next.clone(), reply.clone(), make_raw(raw()), reply.clone())
            .unwrap();
        assert!(accepted.rows[0].revealed);
        let mut altered = raw();
        altered["npcs"][0]["name"] = json!("wrong");
        assert!(
            sub.verify_ack(
                next.clone(),
                reply.clone(),
                make_raw(altered),
                reply.clone()
            )
            .is_err()
        );
        let mut bad = reply.clone();
        bad.links.clear();
        assert!(
            sub.verify_ack(next.clone(), reply.clone(), make_raw(raw()), bad)
                .is_err()
        );
        assert!(accepted.candidate(&next, &action, false).is_err());
        let mut concealed = raw();
        concealed["partyKnowledge"]["factionIds"] = json!([" f ", "other"]);
        let reveal = inspect(&s, concealed, sub.expected.clone()).unwrap();
        assert!(reveal.rows[0].revealed && !reveal.rows[0].eligible);
        assert!(
            reveal
                .candidate(&s, &reveal.action(&reveal.rows[0], false), false)
                .is_ok()
        );
    }
    #[cfg(unix)]
    #[test]
    fn malformed_accepted_permission_is_uncertain_and_not_ordinary_read_failure() {
        use crate::client::Client;
        let mut client = Client::scripted_test_host(
            r#"IFS= read -r line
printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":{"unsupported":true}}'
"#,
        );
        let result: Result<Listing, String> = client.call(Submission::METHOD, json!({}));
        assert!(result.unwrap_err().contains("acknowledged playerLink.set"));
        assert_eq!(
            client.take_unrecognized_ack().as_deref(),
            Some(Submission::METHOD)
        );
        assert!(client.take_uncertain().is_none());
    }
    #[test]
    fn strict_permission_list_rejects_duplicates_and_oversized_exact_ids() {
        let sample = json!({"kind":"mapOf","locationId":" loc ","mapId":"map"});
        assert!(
            serde_json::from_value::<Listing>(json!({"revision":1,"links":[sample.clone()]}))
                .is_ok()
        );
        assert!(
            serde_json::from_value::<Listing>(
                json!({"revision":1,"links":[sample.clone(),sample]})
            )
            .is_err()
        );
        assert!(serde_json::from_value::<Listing>(json!({"revision":1,"links":[{"kind":"mapOf","locationId":"x".repeat(MAX_ID+1),"mapId":"map"}]})).is_err());
    }
    #[test]
    fn public_frame_strict_context_optional_nonempty_bounded_and_no_private_fields() {
        let decode = |value: Value| serde_json::from_value::<PublicFrame>(value);
        let faction =
            json!({"kind":"faction","name":"Guild","description":"Public","imageUrl":null});
        let location =
            json!({"kind":"location","name":"Harbor","description":"Public","imageUrl":null});
        assert!(decode(faction.clone()).is_ok() && decode(location.clone()).is_ok());
        for (mut base, valid, invalid) in [
            (faction, "member", "mapOf"),
            (location, "appearsOn", "parent"),
        ] {
            base["links"] = json!([{"kind":valid,"name":"Public target"}]);
            assert!(decode(base.clone()).is_ok());
            for bad in [
                json!([]),
                json!([{"kind":invalid,"name":"same"}]),
                json!([{"kind":valid,"name":"same","targetId":"PRIVATE"}]),
                json!([{"kind":valid,"name":"same","role":"PRIVATE"}]),
                json!([{"kind":valid,"name":"é".repeat(257)}]),
                json!(vec![json!({"kind":valid,"name":"same"}); 65]),
            ] {
                base["links"] = bad;
                assert!(decode(base.clone()).is_err());
            }
        }
    }
}
