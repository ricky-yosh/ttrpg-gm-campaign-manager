//! Isolated GM-only explicit item/thread public card. There is no fallback from
//! a private record, implicit reveal, stage, save or public publication here.
//! The adapter must use the current accepted raw dossier and same-revision
//! strict inspection, verify the returned card *and* independent full dossier,
//! and retain a stale/late draft for explicit recovery rather than retry.

use rune::{El, InputBudget, TextEdit, TextStyle, col, color::hex, row, text, text_input};
use rune_kit::{Button, ButtonVariant, Kit};
use serde::{Deserialize, Deserializer, Serialize, de};
use serde_json::{Value, json};
use std::path::PathBuf;

const MAX_TITLE: usize = 512;
const MAX_DESCRIPTION: usize = 64 * 1024;

fn valid_title(s: &str) -> bool {
    !s.trim().is_empty()
        && s.len() <= MAX_TITLE
        && !s
            .chars()
            .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
}
fn valid_description(s: &str) -> bool {
    s.len() <= MAX_DESCRIPTION
        && !s
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
}
/// Also use on the two public frame variants; the deserializer enforces
/// allowlisted data bounds independently of the host's campaign validation.
pub(crate) fn title<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let s = String::deserialize(d)?;
    if valid_title(&s) {
        Ok(s)
    } else {
        Err(de::Error::custom("Invalid explicit public card title."))
    }
}
pub(crate) fn description<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let s = String::deserialize(d)?;
    if valid_description(&s) {
        Ok(s)
    } else {
        Err(de::Error::custom(
            "Invalid explicit public card description.",
        ))
    }
}
fn nullable<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Hash)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Kind {
    Item,
    Thread,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Hash)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Target {
    pub kind: Kind,
    pub id: String,
}
impl Target {
    pub(crate) fn valid(&self) -> bool {
        !self.id.trim().is_empty()
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Card {
    #[serde(deserialize_with = "title")]
    pub title: String,
    #[serde(deserialize_with = "description")]
    pub description: String,
    pub revealed: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Inspection {
    pub revision: u64,
    pub target: Target,
    #[serde(deserialize_with = "nullable")]
    pub public_card: Option<Card>,
}
impl Inspection {
    pub(crate) fn validate(&self, scope: &Scope, raw: &Value) -> Result<(), String> {
        if self.revision != scope.revision
            || self.target != scope.target
            || !scope.valid()
            || self.public_card != record_card(raw, &scope.target)?
        {
            return Err("Public card inspection differs from the accepted record.".into());
        }
        Ok(())
    }
}
fn record_card(raw: &Value, target: &Target) -> Result<Option<Card>, String> {
    if raw.get("id").and_then(Value::as_str) != Some(target.id.as_str()) {
        return Err("Public card record identity mismatch.".into());
    }
    raw.get("publicCard")
        .filter(|v| !v.is_null())
        .map(|v| serde_json::from_value::<Card>(v.clone()).map_err(|e| e.to_string()))
        .transpose()
}

/// GM-only accepted clean saved record helper for a source selector registry.
/// Identity and title only; never use dossier name or notes as fallback.
#[cfg(test)]
pub(crate) fn saved_source(
    target: &Target,
    raw: &Value,
    archived: bool,
) -> Result<Option<String>, String> {
    if !target.valid() {
        return Err("Invalid explicit public card source.".into());
    }
    let card = record_card(raw, target)?;
    Ok(card.filter(|c| !archived && c.revealed).map(|c| c.title))
}

pub(crate) fn saved_title(card: Option<&Card>, archived: bool) -> Option<&str> {
    card.filter(|c| !archived && c.revealed)
        .map(|c| c.title.as_str())
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Scope {
    pub host_generation: u64,
    pub package_path: Option<PathBuf>,
    pub campaign_id: String,
    pub revision: u64,
    pub target: Target,
    pub epoch: u64,
}
impl Scope {
    fn valid(&self) -> bool {
        !self.campaign_id.trim().is_empty() && self.target.valid()
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Configure,
    Reveal,
    Hide,
    ArmRemove,
    Remove,
    Cancel,
}
#[derive(Clone, Copy, Debug)]
pub(crate) enum Field {
    Title,
    Description,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Fingerprint {
    title: String,
    description: String,
    preedit: [Option<String>; 2],
    composing: [bool; 2],
    remove_armed: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Guard {
    pub scope: Scope,
    pub generation: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Submission {
    pub guard: Guard,
    pub action: Action,
    expected_revision: u64,
    before: Value,
    expected_raw: Value,
    expected_card: Option<Card>,
    fingerprint: Fingerprint,
}
impl Submission {
    pub(crate) fn method(&self) -> &'static str {
        match self.action {
            Action::Configure | Action::Remove => "record.publicCard.set",
            Action::Reveal | Action::Hide => "record.publicCard.reveal",
            _ => unreachable!("only explicit mutations can create a submission"),
        }
    }
    pub(crate) fn params(&self) -> Value {
        let mut params = json!({
            "target": self.guard.scope.target,
            "expectedRevision": self.guard.scope.revision
        });
        match self.action {
            Action::Configure => {
                let card = self.expected_card.as_ref().expect("configured card");
                params["card"] = json!({"title":card.title,"description":card.description});
            }
            Action::Remove => params["card"] = Value::Null,
            Action::Reveal | Action::Hide => {
                params["revealed"] = json!(self.action == Action::Reveal)
            }
            _ => unreachable!(),
        }
        params
    }
    pub(crate) fn expected_revision(&self) -> u64 {
        self.expected_revision
    }
    pub(crate) fn expected_raw(&self) -> &Value {
        &self.expected_raw
    }
    pub(crate) fn before(&self) -> &Value {
        &self.before
    }
    pub(crate) fn matches_ack(&self, campaign_id: &str, response: &Inspection) -> bool {
        campaign_id == self.guard.scope.campaign_id
            && response.revision == self.expected_revision
            && response.target == self.guard.scope.target
            && response.public_card == self.expected_card
    }
    /// Independently fetched same-revision whole record is checked as well:
    /// the mutation response contains no private record to validate against.
    pub(crate) fn matches_readback(&self, campaign_id: &str, revision: u64, raw: &Value) -> bool {
        campaign_id == self.guard.scope.campaign_id
            && revision == self.expected_revision
            && raw == &self.expected_raw
    }
}

pub(crate) struct Editor {
    scope: Scope,
    raw: Value,
    accepted: Option<Card>,
    title: TextEdit,
    description: TextEdit,
    remove_armed: bool,
    generation: u64,
}
impl Editor {
    pub(crate) fn open(scope: Scope, raw: Value, inspection: Inspection) -> Result<Self, String> {
        inspection.validate(&scope, &raw)?;
        let accepted = inspection.public_card;
        let title = TextEdit::new(accepted.as_ref().map_or("", |c| &c.title))
            .with_input_budget(InputBudget::chars(MAX_TITLE));
        let description = TextEdit::new(accepted.as_ref().map_or("", |c| &c.description))
            .with_input_budget(InputBudget::chars(MAX_DESCRIPTION));
        Ok(Self {
            scope,
            raw,
            accepted,
            title,
            description,
            remove_armed: false,
            generation: 0,
        })
    }
    pub(crate) fn guard(&self) -> Guard {
        Guard {
            scope: self.scope.clone(),
            generation: self.generation,
        }
    }
    pub(crate) fn accepted(&self) -> Option<&Card> {
        self.accepted.as_ref()
    }
    pub(crate) fn raw(&self) -> &Value {
        &self.raw
    }
    pub(crate) fn text(&self, field: Field) -> &str {
        &self.field(field).text
    }
    pub(crate) fn preedit(&self, field: Field) -> Option<&str> {
        self.field(field).preedit().map(|(s, _)| s)
    }
    fn field(&self, field: Field) -> &TextEdit {
        match field {
            Field::Title => &self.title,
            Field::Description => &self.description,
        }
    }
    /// Adapter supplies a fresh scope + actual active/input admission. A stale
    /// callback must never get a new record's lens. The caller owns a separate
    /// recovery TextEdit if it wants to preserve detached late input.
    pub(crate) fn input(
        &mut self,
        captured: &Guard,
        current: &Scope,
        input_blocked: bool,
        field: Field,
    ) -> Option<&mut TextEdit> {
        if input_blocked || self.remove_armed || !self.current(captured, current) {
            return None;
        }
        Some(match field {
            Field::Title => &mut self.title,
            Field::Description => &mut self.description,
        })
    }
    fn current(&self, captured: &Guard, current: &Scope) -> bool {
        *captured == self.guard() && current == &self.scope
    }
    fn rotate(&mut self) -> Result<(), String> {
        self.generation = self
            .generation
            .checked_add(1)
            .ok_or("Public card draft generation exhausted.")?;
        Ok(())
    }
    fn fingerprint(&self) -> Fingerprint {
        Fingerprint {
            title: self.title.text.clone(),
            description: self.description.text.clone(),
            preedit: [
                self.preedit(Field::Title).map(str::to_owned),
                self.preedit(Field::Description).map(str::to_owned),
            ],
            composing: [self.title.is_composing(), self.description.is_composing()],
            remove_armed: self.remove_armed,
        }
    }
    pub(crate) fn text_dirty(&self) -> bool {
        self.title.text != self.accepted.as_ref().map_or("", |c| &c.title)
            || self.description.text != self.accepted.as_ref().map_or("", |c| &c.description)
            || self.title.is_composing()
            || self.description.is_composing()
    }
    pub(crate) fn is_dirty(&self) -> bool {
        self.text_dirty() || self.remove_armed
    }
    pub(crate) fn valid_text(&self) -> bool {
        valid_title(&self.title.text)
            && valid_description(&self.description.text)
            && !self.title.is_composing()
            && !self.description.is_composing()
    }
    pub(crate) fn local_action(
        &mut self,
        captured: &Guard,
        current: &Scope,
        action: Action,
    ) -> Result<(), String> {
        if !self.current(captured, current) {
            return Err("Stale public card draft.".into());
        }
        match action {
            Action::ArmRemove if !self.is_dirty() && self.accepted.is_some() => {
                self.rotate()?;
                self.remove_armed = true;
            }
            Action::Cancel => {
                self.rotate()?;
                self.title = TextEdit::new(self.accepted.as_ref().map_or("", |c| &c.title))
                    .with_input_budget(InputBudget::chars(MAX_TITLE));
                self.description =
                    TextEdit::new(self.accepted.as_ref().map_or("", |c| &c.description))
                        .with_input_budget(InputBudget::chars(MAX_DESCRIPTION));
                self.remove_armed = false;
            }
            _ => return Err("Not a current local public card action.".into()),
        }
        Ok(())
    }
    /// No action can silently consume unsaved text or IME. Configure preserves
    /// existing permission, Reveal/Hide never implicitly configures text.
    pub(crate) fn candidate(
        &self,
        captured: &Guard,
        current: &Scope,
        action: Action,
        writable: bool,
    ) -> Result<Submission, String> {
        if !writable || !self.current(captured, current) {
            return Err("Public card source is stale, archived or blocked.".into());
        }
        let expected_card = match action {
            Action::Configure if !self.remove_armed && self.valid_text() => Some(Card {
                title: self.title.text.clone(),
                description: self.description.text.clone(),
                revealed: self.accepted.as_ref().is_some_and(|c| c.revealed),
            }),
            Action::Reveal | Action::Hide if !self.is_dirty() => {
                let mut card = self
                    .accepted
                    .clone()
                    .ok_or("Configure a separate public card first.")?;
                card.revealed = action == Action::Reveal;
                Some(card)
            }
            Action::Remove if self.remove_armed && !self.text_dirty() => None,
            _ => {
                return Err(
                    "Configure, discard, or explicitly confirm the current card draft first."
                        .into(),
                );
            }
        };
        let expected_revision = self
            .scope
            .revision
            .checked_add(u64::from(expected_card != self.accepted))
            .ok_or("Campaign revision exhausted.")?;
        let mut expected_raw = self.raw.clone();
        // Core serializes absent publicCard with omission. A true no-op must
        // retain the previous raw shape, including historical null if any.
        if expected_card != self.accepted {
            if let Some(card) = &expected_card {
                expected_raw["publicCard"] = json!(card);
            } else {
                expected_raw
                    .as_object_mut()
                    .ok_or("Invalid public card source.")?
                    .remove("publicCard");
            }
        }
        Ok(Submission {
            guard: captured.clone(),
            action,
            expected_revision,
            before: self.raw.clone(),
            expected_raw,
            expected_card,
            fingerprint: self.fingerprint(),
        })
    }
    /// On conflict returns without altering the local draft. Caller preserves
    /// independently acknowledged host record separately and reconciles.
    pub(crate) fn accept(
        &mut self,
        current: &Scope,
        sent: &Submission,
        next: Scope,
        ack: Inspection,
        raw: Value,
    ) -> Result<(), String> {
        if !self.current(&sent.guard, current)
            || sent.fingerprint != self.fingerprint()
            || sent.before != self.raw
            || next.host_generation != current.host_generation
            || next.package_path != current.package_path
            || next.campaign_id != current.campaign_id
            || next.target != current.target
            || next.epoch <= current.epoch
            || next.revision != sent.expected_revision
            || !sent.matches_ack(&next.campaign_id, &ack)
            || !sent.matches_readback(&next.campaign_id, next.revision, &raw)
        {
            return Err(
                "Public card acknowledgement or draft changed; retain text and reconcile.".into(),
            );
        }
        *self = Self::open(next, raw, ack)?;
        Ok(())
    }
}

fn tint(c: &str) -> rune::Color {
    hex(c).expect("static color")
}
fn muted(s: impl Into<String>) -> El {
    text(s)
        .font(TextStyle::new(13., 400.))
        .color(tint("#a9bbc0"))
        .wrap()
}
/// The adapter checks fresh action/input admission in each callback, separately
/// (elapsed-only heartbeat may block host submits, not local text). No local
/// text callback has a host side effect.
pub(crate) fn editor_view<S: 'static>(
    editor: &Editor,
    kit: &Kit,
    prefix: &str,
    blocked: bool,
    input_blocked: bool,
    lens: impl for<'a> Fn(&'a mut S, &Guard, Field) -> &'a mut TextEdit + Clone + 'static,
    emit: impl Fn(&mut S, Guard, Action) + Clone + 'static,
) -> El {
    let guard = editor.guard();
    let field = |key: &str, label: &str, which, single| {
        let captured = guard.clone();
        let lens = lens.clone();
        let input = text_input(editor.field(which), rune::tok::type_::BODY)
            .label(label)
            .key(format!("{prefix}-{key}"))
            .w_full()
            .min_w(0.)
            .min_h(if single { 34. } else { 100. })
            .max_len(if single { MAX_TITLE } else { MAX_DESCRIPTION })
            .padding(8.)
            .color(tint("#e8e3d8"))
            .fill(tint("#26343c"))
            .border(1., tint("#52686e"))
            .on_edit(move |s: &mut S| lens(s, &captured, which));
        let input = if single {
            input.single_line()
        } else {
            input.return_inserts_newline(true)
        };
        if input_blocked || editor.remove_armed {
            input.inert()
        } else {
            input
        }
    };
    let button = |key: &str, label: &str, enabled: bool, action: Action| {
        let captured = guard.clone();
        let emit = emit.clone();
        Button::new(label)
            .variant(ButtonVariant::Ghost)
            .disabled(blocked || !enabled)
            .on_press(move |s| emit(s, captured.clone(), action))
            .build(kit)
            .key(format!("{prefix}-{key}"))
    };
    let mut body = col()
        .w_full().min_w(0.).gap(8.).padding(8.)
        .border(1., tint("#52686e")).radius(5.)
        .child(text("Separate public card").font(TextStyle::new(16., 600.)))
        .child(muted("Explicit literal player text only. Never copied from this private dossier. Configure and reveal are separate working-record changes; Save before staging."))
        .child(muted(match editor.accepted() {
            None => "Not configured",
            Some(c) if c.revealed => "Working permission: revealed; only saved state is presentable",
            Some(_) => "Working record: hidden",
        }))
        .child(field("title", "Public title", Field::Title, true))
        .child(field("description", "Public description", Field::Description, false));
    if editor.remove_armed {
        body = body
            .child(muted("Remove the separate public card and revoke its permission? The private dossier will not be changed."))
            .child(row().gap(6.)
                .child(button("remove-confirm", "Confirm remove", true, Action::Remove))
                .child(button("cancel-remove", "Cancel", true, Action::Cancel)));
    } else {
        body = body.child(
            row()
                .gap(6.)
                .child(button(
                    "configure",
                    "Apply public text",
                    editor.text_dirty() && editor.valid_text(),
                    Action::Configure,
                ))
                .child(button(
                    "cancel",
                    "Discard draft",
                    editor.text_dirty(),
                    Action::Cancel,
                )),
        );
        if let Some(c) = editor.accepted() {
            body = body.child(
                row()
                    .gap(6.)
                    .child(button(
                        "permission",
                        if c.revealed {
                            "Hide card"
                        } else {
                            "Reveal card"
                        },
                        !editor.is_dirty(),
                        if c.revealed {
                            Action::Hide
                        } else {
                            Action::Reveal
                        },
                    ))
                    .child(button(
                        "remove",
                        "Remove card…",
                        !editor.is_dirty(),
                        Action::ArmRemove,
                    )),
            );
        }
    }
    body
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Runtime};

    fn scope() -> Scope {
        Scope {
            host_generation: 2,
            package_path: Some(PathBuf::from("synthetic.campaign")),
            campaign_id: "campaign".into(),
            revision: 9,
            target: Target {
                kind: Kind::Thread,
                id: " exact ".into(),
            },
            epoch: 1,
        }
    }
    fn raw() -> Value {
        json!({"id":" exact ","title":"PRIVATE_DOSSIER", "currentSituation":[{"type":"future","children":[{"text":"PRIVATE_NOTE"}]}], "opaque":{"value":17}})
    }
    fn inspection(s: &Scope, card: Option<Card>) -> Inspection {
        Inspection {
            revision: s.revision,
            target: s.target.clone(),
            public_card: card,
        }
    }
    fn empty() -> Editor {
        let s = scope();
        Editor::open(s.clone(), raw(), inspection(&s, None)).unwrap()
    }
    fn update(e: &mut Editor, field: Field, value: &str) {
        let s = e.scope.clone();
        let g = e.guard();
        e.input(&g, &s, false, field).unwrap().replace_text(value);
    }
    fn accept(e: &mut Editor, sub: &Submission) {
        let old = e.scope.clone();
        let mut new = old.clone();
        new.revision = sub.expected_revision();
        new.epoch += 1;
        let ack = inspection(&new, sub.expected_card.clone());
        e.accept(&old, sub, new, ack, sub.expected_raw().clone())
            .unwrap();
    }
    #[test]
    fn strict_wire_and_no_public_private_fallback() {
        let s = scope();
        assert!(saved_source(&s.target, &raw(), false).unwrap().is_none());
        assert!(
            serde_json::from_value::<Inspection>(json!({"revision":9,"target":s.target})).is_err()
        );
        for card in [
            json!({"title":"x","description":"d","revealed":true,"id":"private"}),
            json!({"title":"x\ny","description":"d","revealed":false}),
            json!({"title":"x","description":"bad\u{0000}","revealed":false}),
            json!({"title":"é".repeat(257),"description":"d","revealed":false}),
        ] {
            assert!(serde_json::from_value::<Card>(card).is_err());
        }
        let mut modified = raw();
        modified["publicCard"] =
            json!({"title":"Explicit title","description":"Literal <img>","revealed":true});
        assert_eq!(
            saved_source(&s.target, &modified, false)
                .unwrap()
                .as_deref(),
            Some("Explicit title")
        );
        assert!(saved_source(&s.target, &modified, true).unwrap().is_none());
        assert!(Editor::open(s.clone(), modified, inspection(&s, None)).is_err());
    }
    #[test]
    fn configure_reveal_hide_remove_independent_exact_ack() {
        let mut e = empty();
        update(&mut e, Field::Title, "Public title ");
        update(&mut e, Field::Description, "A <img>\n  literal reminder");
        assert!(
            e.candidate(&e.guard(), &e.scope, Action::Reveal, true)
                .is_err()
        );
        let configured = e
            .candidate(&e.guard(), &e.scope, Action::Configure, true)
            .unwrap();
        assert_eq!(configured.method(), "record.publicCard.set");
        assert_eq!(
            configured.params(),
            json!({"target":scope().target,"expectedRevision":9,"card":{"title":"Public title ","description":"A <img>\n  literal reminder"}})
        );
        assert_eq!(configured.expected_raw()["publicCard"]["revealed"], false);
        assert_eq!(configured.before(), &raw());
        let mut bad = configured.expected_raw().clone();
        bad["opaque"]["value"] = json!(18);
        assert!(!configured.matches_readback("campaign", 10, &bad));
        assert!(!configured.matches_ack("other", &inspection(&e.scope, None)));
        accept(&mut e, &configured);
        assert!(!e.is_dirty());
        let reveal = e
            .candidate(&e.guard(), &e.scope, Action::Reveal, true)
            .unwrap();
        assert_eq!(reveal.method(), "record.publicCard.reveal");
        assert_eq!(reveal.params()["revealed"], true);
        accept(&mut e, &reveal);
        update(&mut e, Field::Description, "Rewritten public text");
        let revised = e
            .candidate(&e.guard(), &e.scope, Action::Configure, true)
            .unwrap();
        assert_eq!(revised.expected_raw()["publicCard"]["revealed"], true);
        accept(&mut e, &revised);
        let hide = e
            .candidate(&e.guard(), &e.scope, Action::Hide, true)
            .unwrap();
        accept(&mut e, &hide);
        assert!(!e.accepted().unwrap().revealed);
        let noop = e
            .candidate(&e.guard(), &e.scope, Action::Hide, true)
            .unwrap();
        assert_eq!(noop.expected_revision(), e.scope.revision);
        let s = e.scope.clone();
        let g = e.guard();
        assert!(e.candidate(&g, &s, Action::Remove, true).is_err());
        e.local_action(&g, &s, Action::ArmRemove).unwrap();
        assert!(e.is_dirty());
        assert!(e.input(&g, &s, false, Field::Title).is_none());
        let remove = e.candidate(&e.guard(), &s, Action::Remove, true).unwrap();
        assert!(remove.params()["card"].is_null());
        assert!(remove.params().get("card").is_some());
        accept(&mut e, &remove);
        assert_eq!(e.raw(), &raw());
        assert!(!e.is_dirty());
    }
    #[test]
    fn late_input_and_scope_never_adopt_or_erase() {
        let mut e = empty();
        update(&mut e, Field::Title, "First");
        let s = e.scope.clone();
        let g = e.guard();
        let submitted = e.candidate(&g, &s, Action::Configure, true).unwrap();
        update(&mut e, Field::Title, "Late local text");
        let mut next = s.clone();
        next.revision += 1;
        next.epoch += 1;
        let response = inspection(&next, submitted.expected_card.clone());
        assert!(
            e.accept(
                &s,
                &submitted,
                next,
                response,
                submitted.expected_raw().clone()
            )
            .is_err()
        );
        assert_eq!(e.text(Field::Title), "Late local text");
        assert!(e.is_dirty());
        let mut wrong = s.clone();
        wrong.target.kind = Kind::Item;
        assert!(e.input(&g, &wrong, false, Field::Title).is_none());
        assert!(e.candidate(&g, &s, Action::Configure, false).is_err());
        e.local_action(&g, &s, Action::Cancel).unwrap();
        assert!(e.input(&g, &s, false, Field::Title).is_none());
        assert!(!e.is_dirty());
    }
    struct Fixture {
        editor: Editor,
        scratch: TextEdit,
        blocked: bool,
        submitted: Option<Submission>,
    }
    fn view(s: &Fixture, _: &mut Cx<Fixture>) -> El {
        let kit = Kit::neutral(true);
        editor_view(
            &s.editor,
            &kit,
            "card",
            s.blocked,
            false,
            |s: &mut Fixture, g, f| {
                let current = s.editor.scope.clone();
                s.editor
                    .input(g, &current, false, f)
                    .unwrap_or(&mut s.scratch)
            },
            |s, g, action| {
                if !s.blocked {
                    let current = s.editor.scope.clone();
                    match action {
                        Action::Cancel | Action::ArmRemove => {
                            s.editor.local_action(&g, &current, action).unwrap()
                        }
                        _ => {
                            s.submitted =
                                Some(s.editor.candidate(&g, &current, action, true).unwrap())
                        }
                    }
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
    fn actual_ime_and_heartbeat_input_continuity() {
        let mut rt = Runtime::new(
            Fixture {
                editor: empty(),
                scratch: TextEdit::new(""),
                blocked: false,
                submitted: None,
            },
            view,
            (850., 650.),
            Env::new(true, 1.),
        );
        settle(&mut rt);
        click(&mut rt, "card-title");
        rt.paste("Public");
        settle(&mut rt);
        rt.state.blocked = true;
        rt.invalidate();
        settle(&mut rt);
        rt.paste(" cue");
        settle(&mut rt);
        assert_eq!(rt.state.editor.text(Field::Title), "Public cue");
        rt.ime(rune::Ime::Preedit("追加".into(), None, Vec::new()));
        settle(&mut rt);
        assert!(rt.state.editor.is_dirty());
        assert_eq!(rt.state.editor.preedit(Field::Title), Some("追加"));
        let guard = rt.state.editor.guard();
        assert!(
            rt.state
                .editor
                .candidate(&guard, &rt.state.editor.scope, Action::Configure, true)
                .is_err()
        );
        assert!(rt.state.submitted.is_none());
        rt.ime(rune::Ime::Commit("追加".into()));
        settle(&mut rt);
        rt.state.blocked = false;
        rt.invalidate();
        settle(&mut rt);
        click(&mut rt, "card-configure");
        assert_eq!(
            rt.state.submitted.as_ref().unwrap().params()["card"]["title"],
            "Public cue追加"
        );
        assert!(rt.state.editor.accepted().is_none());
    }
    #[test]
    fn real_host_exact_both_card_types() {
        use std::{
            io::{BufRead, BufReader, Write},
            process::{Child, ChildStdin, ChildStdout, Command, Stdio},
        };
        let Ok(host) = std::env::var("CAMPAIGN_PUBLIC_CARD_TEST_HOST") else {
            return;
        };
        struct Host {
            child: Child,
            input: ChildStdin,
            output: BufReader<ChildStdout>,
            serial: u64,
        }
        impl Drop for Host {
            fn drop(&mut self) {
                let _ = self.child.kill();
                let _ = self.child.wait();
            }
        }
        impl Host {
            fn call(&mut self, method: &str, params: Value) -> Value {
                self.serial += 1;
                writeln!(
                    self.input,
                    "{}",
                    json!({"jsonrpc":"2.0","id":self.serial,"method":method,"params":params})
                )
                .unwrap();
                self.input.flush().unwrap();
                let mut line = String::new();
                assert!(self.output.read_line(&mut line).unwrap() > 0);
                let row: Value = serde_json::from_str(&line).unwrap();
                assert_eq!(row["id"], self.serial);
                row.get("result")
                    .unwrap_or_else(|| panic!("{method}: {row}"))
                    .clone()
            }
        }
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
            serial: 0,
        };
        let made = h.call(
            "campaign.new",
            json!({"name":"Synthetic native public card","expectedRevision":0}),
        );
        let campaign_id = made["campaign"]["id"].as_str().unwrap().to_owned();
        let mut rev = made["revision"].as_u64().unwrap();
        for kind in [Kind::Item, Kind::Thread] {
            let (create, get, key, id_param, params) = match kind {
                Kind::Item => (
                    "item.create",
                    "item.get",
                    "item",
                    "itemId",
                    json!({"name":"PRIVATE_ITEM","expectedRevision":rev}),
                ),
                Kind::Thread => (
                    "thread.create",
                    "thread.get",
                    "thread",
                    "threadId",
                    json!({"title":"PRIVATE_THREAD","expectedRevision":rev}),
                ),
            };
            let created = h.call(create, params);
            rev = created["revision"].as_u64().unwrap();
            let original = created[key].clone();
            let id = original["id"].as_str().unwrap().to_owned();
            let scope = Scope {
                host_generation: 1,
                package_path: None,
                campaign_id: campaign_id.clone(),
                revision: rev,
                target: Target {
                    kind,
                    id: id.clone(),
                },
                epoch: 1,
            };
            let answer: Inspection = serde_json::from_value(
                h.call("record.publicCard.get", json!({"target":scope.target})),
            )
            .unwrap();
            let mut editor = Editor::open(scope, original.clone(), answer).unwrap();
            update(&mut editor, Field::Title, "Explicit title ");
            update(&mut editor, Field::Description, "Literal <img> \n text");
            for action in [
                Action::Configure,
                Action::Reveal,
                Action::Hide,
                Action::Remove,
            ] {
                let old = editor.scope.clone();
                if action == Action::Remove {
                    editor
                        .local_action(&editor.guard(), &old, Action::ArmRemove)
                        .unwrap();
                }
                let sub = editor
                    .candidate(&editor.guard(), &old, action, true)
                    .unwrap();
                let ack: Inspection =
                    serde_json::from_value(h.call(sub.method(), sub.params())).unwrap();
                assert!(sub.matches_ack(&campaign_id, &ack));
                rev = ack.revision;
                let reread = h.call(get, json!({(id_param):id}));
                assert_eq!(reread["revision"].as_u64(), Some(rev));
                assert!(
                    sub.matches_readback(&campaign_id, rev, &reread[key]),
                    "{action:?}: {reread}"
                );
                let mut next = old.clone();
                next.revision = rev;
                next.epoch += 1;
                editor
                    .accept(&old, &sub, next, ack, reread[key].clone())
                    .unwrap();
                assert_eq!(h.call("presentation.live", json!({})), Value::Null);
            }
            assert_eq!(editor.raw(), &original);
        }
    }
    #[test]
    fn actual_rune_input_and_explicit_apply() {
        let mut rt = Runtime::new(
            Fixture {
                editor: empty(),
                scratch: TextEdit::new(""),
                blocked: false,
                submitted: None,
            },
            view,
            (850., 650.),
            Env::new(true, 1.),
        );
        settle(&mut rt);
        click(&mut rt, "card-title");
        rt.paste("Explicit title");
        settle(&mut rt);
        click(&mut rt, "card-description");
        rt.paste("Literal <img>");
        settle(&mut rt);
        assert!(rt.state.editor.is_dirty());
        assert_eq!(rt.state.editor.raw(), &raw());
        assert!(rt.state.submitted.is_none());
        click(&mut rt, "card-configure");
        assert_eq!(
            rt.state.submitted.as_ref().unwrap().params()["card"],
            json!({"title":"Explicit title","description":"Literal <img>"})
        );
        assert_eq!(rt.state.editor.raw(), &raw());
        assert!(rt.state.editor.accepted().is_none());
    }
}
