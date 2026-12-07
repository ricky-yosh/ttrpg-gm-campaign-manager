//! GM-only explicit NPC/location/faction party knowledge classification control.
//! Nothing here stages a public projection, records a visit, changes a
//! dossier, performs navigation, saves, or publishes. The adapter obtains a
//! same-revision accepted raw campaign.inspect and knowledge.get on the owned
//! worker, dispatches only knowledge.set with the exact revision, and checks
//! independent readback before adopting. Only tiny private digests and typed
//! classifications are retained by the UI, never a campaign/record payload.
use rune::{El, col, row, text};
use rune_kit::{Button, ButtonVariant, Kit};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    io::{self, Write},
    path::PathBuf,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Kind {
    Npc,
    Location,
    Faction,
}
impl Kind {
    fn record_key(self) -> &'static str {
        match self {
            Self::Npc => "npcs",
            Self::Location => "locations",
            Self::Faction => "factions",
        }
    }
    fn lifecycle_kind(self) -> &'static str {
        match self {
            Self::Npc => "npc",
            Self::Location => "location",
            Self::Faction => "faction",
        }
    }
    fn options(self) -> &'static [Classification] {
        match self {
            Self::Npc | Self::Faction => &[Classification::Unknown, Classification::Known],
            Self::Location => &[
                Classification::Unknown,
                Classification::Known,
                Classification::Visited,
            ],
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Target {
    pub kind: Kind,
    pub id: String,
}
impl Target {
    fn valid(&self) -> bool {
        !self.id.trim().is_empty()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Classification {
    Unknown,
    Known,
    Visited,
}
impl Classification {
    fn wire(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Known => "known",
            Self::Visited => "visited",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Unknown => "Unknown",
            Self::Known => "Known",
            Self::Visited => "Visited",
        }
    }
    fn action(self) -> &'static str {
        match self {
            Self::Unknown => "Mark unknown",
            Self::Known => "Mark known",
            Self::Visited => "Mark visited",
        }
    }
    fn allowed(self, kind: Kind) -> bool {
        kind.options().contains(&self)
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Scope {
    pub host_generation: u64,
    pub campaign_id: String,
    pub path: Option<PathBuf>,
    pub revision: u64,
    pub dirty: bool,
    pub target: Target,
}
impl Scope {
    fn valid(&self) -> bool {
        !self.campaign_id.is_empty() && self.target.valid()
    }
    fn same_identity(&self, other: &Self) -> bool {
        self.host_generation == other.host_generation
            && self.path == other.path
            && self.campaign_id == other.campaign_id
            && self.target == other.target
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Inspection {
    pub revision: u64,
    pub target: Target,
    pub state: Classification,
}
impl Inspection {
    fn validate(&self, scope: &Scope) -> Result<(), String> {
        if !scope.valid()
            || self.revision != scope.revision
            || self.target != scope.target
            || !self.state.allowed(scope.target.kind)
        {
            return Err("Knowledge inspection differs from current selected record.".into());
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct RawInspection {
    revision: u64,
    dirty: bool,
    #[serde(deserialize_with = "Option::<PathBuf>::deserialize")]
    path: Option<PathBuf>,
    campaign: Value,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Membership {
    npc_ids: Vec<String>,
    faction_ids: Vec<String>,
}
fn canonical_ids(ids: &[String]) -> bool {
    ids.iter().all(|id| !id.trim().is_empty()) && ids.windows(2).all(|p| p[0] < p[1])
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Lifecycle {
    archived: Vec<LifecycleIdentity>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LifecycleIdentity {
    kind: String,
    id: String,
}
fn membership(campaign: &Value) -> Result<Membership, String> {
    let m: Membership = serde_json::from_value(
        campaign
            .get("partyKnowledge")
            .cloned()
            .ok_or("Missing party knowledge.")?,
    )
    .map_err(|_| "Malformed party knowledge membership.")?;
    if !canonical_ids(&m.npc_ids) || !canonical_ids(&m.faction_ids) {
        return Err("Party knowledge membership is not canonical.".into());
    }
    Ok(m)
}
fn record_index(campaign: &Value, target: &Target) -> Result<usize, String> {
    let records = campaign
        .get(target.kind.record_key())
        .and_then(Value::as_array)
        .ok_or("Missing selected record directory.")?;
    let mut matches = records
        .iter()
        .enumerate()
        .filter(|(_, record)| record.get("id").and_then(Value::as_str) == Some(target.id.as_str()));
    let (index, _) = matches.next().ok_or("Selected record is unavailable.")?;
    if matches.next().is_some() {
        return Err("Selected record is ambiguous.".into());
    }
    Ok(index)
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
fn fingerprint(campaign: &Value) -> Result<Fingerprint, String> {
    let mut writer = DigestWriter(Sha256::new());
    serde_json::to_writer(&mut writer, campaign)
        .map_err(|_| "Campaign knowledge proof could not be encoded.")?;
    Ok(writer.0.finalize().into())
}
/// Worker-derived tiny GM snapshot. All non-knowledge fields, including private
/// and historical records, are verified by a canonical full-campaign digest.
/// The only excluded field is updatedAt, which core advances on mutation.
/// No raw campaign value retained in the mounted control.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Snapshot {
    pub scope: Scope,
    pub state: Classification,
    pub archived: bool,
    fingerprint: Fingerprint,
}
impl Snapshot {
    pub(crate) const GET: &'static str = "knowledge.get";
    pub(crate) fn get_params(target: &Target) -> Value {
        serde_json::json!({"target":target})
    }
    /// Worker only. Must receive both reads from the same serial host owner.
    /// The independent raw campaign read verifies record identity,
    /// lifecycle and canonical classification (including legacy location).
    pub(crate) fn inspect(
        scope: Scope,
        raw: RawInspection,
        reported: Inspection,
    ) -> Result<Self, String> {
        reported.validate(&scope)?;
        if raw.revision != scope.revision
            || raw.path != scope.path
            || raw.dirty != scope.dirty
            || raw.campaign.get("id").and_then(Value::as_str) != Some(scope.campaign_id.as_str())
        {
            return Err("Knowledge campaign inspection is stale.".into());
        }
        let mut campaign = raw.campaign;
        let index = record_index(&campaign, &scope.target)?;
        let m = membership(&campaign)?;
        let lifecycle: Lifecycle = serde_json::from_value(
            campaign
                .get("recordLifecycle")
                .cloned()
                .ok_or("Missing record lifecycle.")?,
        )
        .map_err(|_| "Malformed record lifecycle.")?;
        let archived = lifecycle.archived.iter().any(|entry| {
            entry.kind == scope.target.kind.lifecycle_kind() && entry.id == scope.target.id
        });
        let state = match scope.target.kind {
            Kind::Npc | Kind::Faction => {
                let ids = if scope.target.kind == Kind::Npc {
                    &m.npc_ids
                } else {
                    &m.faction_ids
                };
                if ids.binary_search(&scope.target.id).is_ok() {
                    Classification::Known
                } else {
                    Classification::Unknown
                }
            }
            Kind::Location => match campaign["locations"][index]["partyKnowledge"].as_str() {
                Some("unknown") => Classification::Unknown,
                Some("known") => Classification::Known,
                Some("visited") => Classification::Visited,
                _ => return Err("Invalid accepted location classification.".into()),
            },
        };
        if state != reported.state {
            return Err(
                "Knowledge result disagrees with authoritative campaign classification.".into(),
            );
        }
        if !campaign
            .as_object_mut()
            .and_then(|o| o.remove("updatedAt"))
            .is_some_and(|v| v.is_string())
        {
            return Err("Campaign inspection lacks a valid update timestamp.".into());
        }
        // Canonical equality of all unrelated fields, computed once.
        // Strip only the selected classification; independently typed get and
        // set readback prove the exact requested value. Keep other membership,
        // lifecycle, notes and historical records in the proof.
        match scope.target.kind {
            Kind::Npc | Kind::Faction => {
                let (key, mut ids) = if scope.target.kind == Kind::Npc {
                    ("npcIds", m.npc_ids)
                } else {
                    ("factionIds", m.faction_ids)
                };
                if let Ok(index) = ids.binary_search(&scope.target.id) {
                    ids.remove(index);
                }
                campaign["partyKnowledge"][key] =
                    serde_json::to_value(ids).map_err(|_| "Cannot encode candidate knowledge.")?;
            }
            Kind::Location => campaign["locations"][index]["partyKnowledge"] = Value::Null,
        }
        let invariant = fingerprint(&campaign)?;
        Ok(Self {
            scope,
            state,
            archived,
            fingerprint: invariant,
        })
    }
    pub(crate) fn action(&self, state: Classification) -> Action {
        Action {
            scope: self.scope.clone(),
            accepted: self.fingerprint,
            state,
        }
    }
    /// Adapter rechecks current host generation/package/revision/selected
    /// identity and its own busy/draft/close admission. No automatic no-op.
    pub(crate) fn candidate(
        &self,
        current: &Scope,
        action: &Action,
        blocked: bool,
    ) -> Result<Submission, String> {
        if blocked
            || self.archived
            || &self.scope != current
            || action.scope != self.scope
            || action.accepted != self.fingerprint
            || action.state == self.state
            || !action.state.allowed(self.scope.target.kind)
        {
            return Err(
                "Knowledge classification is stale, archived, unchanged or blocked.".into(),
            );
        }
        Ok(Submission {
            scope: self.scope.clone(),
            before: self.state,
            from: self.fingerprint,
            state: action.state,
        })
    }
    pub(crate) fn adopt(&mut self, current: &Scope, ack: Ack) -> Result<(), String> {
        if &ack.after.scope != current
            || ack.submission.scope != self.scope
            || ack.submission.before != self.state
            || ack.submission.from != self.fingerprint
            || self.archived
        {
            return Err("Late knowledge acknowledgement belongs to an older snapshot.".into());
        }
        *self = ack.after;
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Action {
    scope: Scope,
    accepted: Fingerprint,
    state: Classification,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Submission {
    pub scope: Scope,
    before: Classification,
    from: Fingerprint,
    state: Classification,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Params<'a> {
    target: &'a Target,
    state: Classification,
    expected_revision: u64,
}
impl Submission {
    pub(crate) const METHOD: &'static str = "knowledge.set";
    pub(crate) fn matches_before(&self, snapshot: &Snapshot) -> bool {
        snapshot.scope == self.scope
            && snapshot.state == self.before
            && snapshot.fingerprint == self.from
            && !snapshot.archived
    }
    pub(crate) fn params(&self) -> Value {
        serde_json::to_value(Params {
            target: &self.scope.target,
            state: self.state,
            expected_revision: self.scope.revision,
        })
        .expect("typed knowledge parameters")
    }
    /// Worker only. Reject mismatched semantic success; no automatic retry.
    /// Must independently read fresh campaign.inspect and knowledge.get
    /// after host acknowledgement. All unrelated record values must match.
    pub(crate) fn verify_ack(
        &self,
        current: Scope,
        reply: Inspection,
        raw: RawInspection,
        readback: Inspection,
    ) -> Result<Ack, String> {
        let expected = self
            .scope
            .revision
            .checked_add(1)
            .ok_or("Revision exhausted.")?;
        if !self.scope.same_identity(&current)
            || current.revision != expected
            || !current.dirty
            || reply != readback
            || reply.state != self.state
        {
            return Err(
                "Knowledge acknowledgement differs from explicit request; reconcile, do not retry."
                    .into(),
            );
        }
        let after = Snapshot::inspect(current, raw, readback)?;
        if after.archived || after.fingerprint != self.from {
            return Err("Knowledge acknowledgement changed unrelated campaign fields; reconcile, do not retry.".into());
        }
        Ok(Ack {
            submission: self.clone(),
            after,
        })
    }
}
#[derive(Clone, Debug)]
pub(crate) struct Ack {
    submission: Submission,
    pub after: Snapshot,
}

/// Explicit GM control. The caller must validate fresh action and admission
/// on click; no focused record or navigation callback emits a mutation.
pub(crate) fn view<S: 'static>(
    snapshot: Option<&Snapshot>,
    kit: &Kit,
    prefix: &str,
    blocked: bool,
    on_action: fn(&mut S, Action),
) -> El {
    let Some(snapshot) = snapshot else {
        return text("Party knowledge unavailable; refresh the selected record.");
    };
    let mut result=col().key(format!("{prefix}-knowledge")).w_full().gap(5.)
        .child(text(format!("Party knowledge · {}{}",snapshot.state.label(),if snapshot.archived{" (archived, read only)"}else{""})))
        .child(text("Explicit persistent classification; Save is separate. Opening, staging and session visits never mark records known.").wrap());
    if snapshot.scope.target.kind == Kind::Location {
        result=result.child(text("Visited is a classification only; it does not create or remove a historical session visit.").wrap());
    }
    let mut controls = row().gap(5.).flex_wrap();
    for &value in snapshot.scope.target.kind.options() {
        let action = snapshot.action(value);
        controls = controls.child(
            Button::new(value.action())
                .variant(if value == snapshot.state {
                    ButtonVariant::Neutral
                } else {
                    ButtonVariant::Ghost
                })
                .disabled(blocked || snapshot.archived || value == snapshot.state)
                .on_press(move |s: &mut S| on_action(s, action.clone()))
                .build(kit)
                .key(format!("{prefix}-{}", value.wire())),
        );
    }
    result.child(controls)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn scope(kind: Kind, revision: u64) -> Scope {
        Scope {
            host_generation: 12,
            campaign_id: "c".into(),
            path: Some("/tmp/fixture.campaign".into()),
            revision,
            dirty: revision > 7,
            target: Target {
                kind,
                id: if kind == Kind::Faction {
                    "active-faction".into()
                } else {
                    "same".into()
                },
            },
        }
    }
    fn campaign() -> Value {
        json!({
            "id":"c","updatedAt":"2026-01-01","name":"PRIVATE CAMPAIGN",
            "partyKnowledge":{"npcIds":["other"],"factionIds":["same"]},
            "recordLifecycle":{"archived":[{"kind":"faction","id":"same"}]},
            "npcs":[{"id":"same","name":"PRIVATE NPC","notes":[{"text":"PRIVATE"}],"presentation":{"portrait":null,"secrets":"PRIVATE"}},
                    {"id":"other","name":"Other"}],
            "locations":[{"id":"same","name":"PRIVATE LOCATION","partyKnowledge":"visited","gmNotes":"PRIVATE","banner":{"type":"img","url":"assets/private.png"}},
                {"id":"other","name":"Other location","partyKnowledge":"known"}],
            "sessions":[{"id":"s","visits":[{"locationId":"same","note":"historical"}]}],
            "factions":[{"id":"same","name":"PRIVATE","gmNotes":"PRIVATE"},{"id":"active-faction","name":"PRIVATE ACTIVE FACTION","gmNotes":"PRIVATE","structure":{"members":["private"]}}],
            "opaque":{"untouched":["arbitrary",null,1]}
        })
    }
    fn raw(s: &Scope, campaign: Value) -> RawInspection {
        serde_json::from_value(
            json!({"revision":s.revision,"dirty":s.dirty,"path":s.path,"campaign":campaign}),
        )
        .unwrap()
    }
    fn result(s: &Scope, state: Classification) -> Inspection {
        Inspection {
            revision: s.revision,
            target: s.target.clone(),
            state,
        }
    }
    fn snapshot(kind: Kind) -> Snapshot {
        let s = scope(kind, 7);
        let state = if kind == Kind::Location {
            Classification::Visited
        } else {
            Classification::Unknown
        };
        Snapshot::inspect(s.clone(), raw(&s, campaign()), result(&s, state)).unwrap()
    }
    fn after(sub: &Submission, state: Classification) -> Value {
        let mut c = campaign();
        c["updatedAt"] = json!("2026-01-02");
        match sub.scope.target.kind {
            Kind::Npc => {
                c["partyKnowledge"]["npcIds"] = if state == Classification::Known {
                    json!(["other", "same"])
                } else {
                    json!(["other"])
                };
            }
            Kind::Location => c["locations"][0]["partyKnowledge"] = json!(state.wire()),
            Kind::Faction => {
                c["partyKnowledge"]["factionIds"] = if state == Classification::Known {
                    json!(["active-faction", "same"])
                } else {
                    json!(["same"])
                }
            }
        }
        c
    }
    #[test]
    fn strict_inspection_current_record_and_legacy_classification() {
        let npc = snapshot(Kind::Npc);
        let location = snapshot(Kind::Location);
        assert_eq!(npc.state, Classification::Unknown);
        assert_eq!(location.state, Classification::Visited);
        // A same-name or same-ID other kind cannot be substituted, nor can
        // the archived faction of that ID affect these records.
        assert!(!npc.archived && !location.archived);
        let faction = snapshot(Kind::Faction);
        assert_eq!(faction.state, Classification::Unknown);
        assert!(!faction.archived);
        let s = npc.scope.clone();
        assert!(
            Snapshot::inspect(
                s.clone(),
                raw(&s, campaign()),
                result(&s, Classification::Known)
            )
            .is_err()
        );
        let mut malformed = campaign();
        malformed["partyKnowledge"]["npcIds"] = json!(["other", "other"]);
        assert!(
            Snapshot::inspect(
                s.clone(),
                raw(&s, malformed),
                result(&s, Classification::Unknown)
            )
            .is_err()
        );
        let mut duplicate = campaign();
        duplicate["npcs"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":"same"}));
        assert!(
            Snapshot::inspect(
                s.clone(),
                raw(&s, duplicate),
                result(&s, Classification::Unknown)
            )
            .is_err()
        );
        let mut bad = json!({"revision":7,"target":{"kind":"npc","id":"same"},"state":"unknown","private":"canary"});
        assert!(serde_json::from_value::<Inspection>(bad.clone()).is_err());
        bad.as_object_mut().unwrap().remove("private");
        bad["target"]["private"] = json!("canary");
        assert!(serde_json::from_value::<Inspection>(bad).is_err());
    }
    #[test]
    fn exact_explicit_commands_and_noops_or_stale_scope() {
        let n = snapshot(Kind::Npc);
        let s = &n.scope;
        for state in [Classification::Unknown, Classification::Visited] {
            assert!(n.candidate(s, &n.action(state), false).is_err());
        }
        let action = n.action(Classification::Known);
        assert!(n.candidate(s, &action, true).is_err());
        assert!(
            n.candidate(
                &Scope {
                    host_generation: 13,
                    ..s.clone()
                },
                &action,
                false
            )
            .is_err()
        );
        assert!(
            n.candidate(
                &Scope {
                    path: Some("/other.campaign".into()),
                    ..s.clone()
                },
                &action,
                false
            )
            .is_err()
        );
        assert!(n.candidate(&scope(Kind::Npc, 8), &action, false).is_err());
        let request = n.candidate(s, &action, false).unwrap();
        assert_eq!(Submission::METHOD, "knowledge.set");
        assert_eq!(
            request.params(),
            json!({"target":{"kind":"npc","id":"same"},"state":"known","expectedRevision":7})
        );
        let faction = snapshot(Kind::Faction);
        assert!(
            faction
                .candidate(
                    &faction.scope,
                    &faction.action(Classification::Visited),
                    false
                )
                .is_err()
        );
        assert_eq!(
            faction
                .candidate(
                    &faction.scope,
                    &faction.action(Classification::Known),
                    false
                )
                .unwrap()
                .params(),
            json!({"target":{"kind":"faction","id":"active-faction"},"state":"known","expectedRevision":7})
        );
        let loc = snapshot(Kind::Location);
        assert!(loc.candidate(&loc.scope, &action, false).is_err());
        assert_eq!(
            loc.candidate(&loc.scope, &loc.action(Classification::Unknown), false)
                .unwrap()
                .params(),
            json!({"target":{"kind":"location","id":"same"},"state":"unknown","expectedRevision":7})
        );
    }
    #[test]
    fn all_private_and_historical_fields_exact_in_acknowledgement() {
        for (kind, state) in [
            (Kind::Npc, Classification::Known),
            (Kind::Faction, Classification::Known),
            (Kind::Location, Classification::Known),
            (Kind::Location, Classification::Unknown),
        ] {
            let mut snapshot = snapshot(kind);
            let action = snapshot.action(state);
            let sub = snapshot.candidate(&snapshot.scope, &action, false).unwrap();
            let s = scope(kind, 8);
            let reply = result(&s, state);
            let c = after(&sub, state);
            for field in ["sessions", "factions", "recordLifecycle", "opaque", "name"] {
                let mut changed = c.clone();
                changed[field] = Value::Null;
                assert!(
                    sub.verify_ack(s.clone(), reply.clone(), raw(&s, changed), reply.clone())
                        .is_err()
                );
            }
            let mut wrong = c.clone();
            wrong["npcs"][0]["notes"] = json!([]);
            assert!(
                sub.verify_ack(s.clone(), reply.clone(), raw(&s, wrong), reply.clone())
                    .is_err()
            );
            let mut wrong = c.clone();
            wrong["partyKnowledge"]["factionIds"] = json!([]);
            assert!(
                sub.verify_ack(s.clone(), reply.clone(), raw(&s, wrong), reply.clone())
                    .is_err()
            );
            let wrong_scope = Scope {
                host_generation: 13,
                ..s.clone()
            };
            assert!(
                sub.verify_ack(
                    wrong_scope.clone(),
                    reply.clone(),
                    raw(&wrong_scope, c.clone()),
                    reply.clone()
                )
                .is_err()
            );
            let ack = sub
                .verify_ack(s.clone(), reply.clone(), raw(&s, c), reply)
                .unwrap();
            assert!(snapshot.adopt(&wrong_scope, ack.clone()).is_err());
            snapshot.adopt(&s, ack).unwrap();
            assert_eq!(snapshot.state, state);
            assert!(snapshot.candidate(&s, &action, false).is_err());
        }
    }
    #[test]
    fn archived_state_is_read_only_and_never_forgets_knowledge() {
        let scope = scope(Kind::Location, 7);
        let mut c = campaign();
        c["recordLifecycle"]["archived"]
            .as_array_mut()
            .unwrap()
            .push(json!({"kind":"location","id":"same"}));
        let snap = Snapshot::inspect(
            scope.clone(),
            raw(&scope, c),
            result(&scope, Classification::Visited),
        )
        .unwrap();
        assert!(snap.archived);
        assert_eq!(snap.state, Classification::Visited);
        assert!(
            snap.candidate(&scope, &snap.action(Classification::Unknown), false)
                .is_err()
        );
    }
    struct Fixture {
        snapshot: Snapshot,
        events: Vec<Submission>,
        blocked: bool,
    }
    fn render(s: &Fixture, _: &mut rune::Cx<Fixture>) -> El {
        view(
            Some(&s.snapshot),
            &Kit::neutral(true),
            "knowledge",
            s.blocked,
            |s: &mut Fixture, action| {
                if let Ok(command) = s.snapshot.candidate(&s.snapshot.scope, &action, s.blocked) {
                    s.events.push(command)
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
        panic!("Knowledge fixture did not settle")
    }
    fn tap(rt: &mut rune::Runtime<Fixture>, key: &str) {
        let (x, y) = rt.find(key).unwrap();
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle(rt)
    }
    #[test]
    fn actual_rune_control_never_changes_classification_until_ack() {
        let mut rt = rune::Runtime::new(
            Fixture {
                snapshot: snapshot(Kind::Npc),
                events: vec![],
                blocked: false,
            },
            render,
            (800., 300.),
            rune::Env::new(true, 1.),
        );
        settle(&mut rt);
        assert!(rt.state.events.is_empty());
        assert!(rt.find("knowledge-visited").is_none());
        tap(&mut rt, "knowledge-unknown");
        assert!(rt.state.events.is_empty());
        tap(&mut rt, "knowledge-known");
        assert_eq!(rt.state.events.len(), 1);
        assert_eq!(rt.state.snapshot.state, Classification::Unknown);
        let sub = rt.state.events[0].clone();
        let s = scope(Kind::Npc, 8);
        let reply = result(&s, Classification::Known);
        let ack = sub
            .verify_ack(
                s.clone(),
                reply.clone(),
                raw(&s, after(&sub, Classification::Known)),
                reply,
            )
            .unwrap();
        rt.state.snapshot.adopt(&s, ack).unwrap();
        rt.invalidate();
        settle(&mut rt);
        assert_eq!(rt.state.snapshot.state, Classification::Known);
        rt.state.blocked = true;
        rt.invalidate();
        settle(&mut rt);
        tap(&mut rt, "knowledge-unknown");
        assert_eq!(rt.state.events.len(), 1);
    }
}
