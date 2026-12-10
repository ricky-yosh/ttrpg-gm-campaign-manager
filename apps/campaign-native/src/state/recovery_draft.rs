//! Explicit local rehydration for exact, complete supported editor drafts.
//! This is an extension of the existing private recovery-field array, not a
//! campaign record, host command, or automatic merge/apply.
use super::*;
use crate::{
    item_editor::ItemRecovery,
    location_faction::DossierRecovery,
    session_editor::{NoteSection as SessionNoteSection, RecoveryNotePath, SessionMetadataChange},
    thread_editor::{NoteSection as ThreadNoteSection, ThreadNoteLeafInput},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const LABEL: &str = "Native NPC text draft recovery v1";
const NPC_NOTE_LABEL: &str = "Native NPC private note leaf draft recovery v1";
const DOSSIER_LABEL: &str = "Native dossier text draft recovery v1";
const ITEM_LABEL: &str = "Native item typed draft recovery v1";
const SESSION_METADATA_LABEL: &str = "Native Session metadata draft recovery v1";
const SESSION_CAPTURE_LABEL: &str = "Native session Quick Capture draft recovery v1";
const SESSION_BEAT_TITLE_LABEL: &str = "Native session beat title draft recovery v1";
const SESSION_BEAT_NOTE_LABEL: &str = "Native Session beat private note leaf draft recovery v1";
const SESSION_NOTE_LABEL: &str = "Native Session note leaf draft recovery v1";
const SESSION_NOTE_LABEL_V2: &str = "Native Session note leaf draft recovery v2";
const SESSION_PLACE_NOTE_LABEL: &str =
    "Native Session Places existing visit note draft recovery v1";
const THREAD_REMINDER_LABEL: &str = "Native Thread player reminder draft recovery v1";
const THREAD_NOTE_LABEL: &str = "Native Thread private note leaf draft recovery v1";
// Existing NameDraft admits a 4096-byte accepted name, then limits raw
// user input to 4096 Unicode scalar values. Intermediate values can still
// fail the ordinary Apply validation (e.g. empty or >4096 UTF-8 bytes).
const MAX_BASELINE_NAME_BYTES: usize = 4096;
const MAX_NAME_CHARS: usize = 4096;
const MAX_DESCRIPTION_BYTES: usize = 256 * 1024;
const MAX_PRIVATE_BYTES: usize = 4 * 1024 * 1024;
const MAX_CAPTURE_BYTES: usize = 64 * 1024;
const MAX_SESSION_BEAT_TITLE_CHARS: usize = 16 * 1024;
const MAX_SESSION_NOTE_CHARS: usize = 16 * 1024;
const MAX_THREAD_REMINDER_CHARS: usize = 16 * 1024;
const MAX_THREAD_NOTE_CHARS: usize = 16 * 1024;
const MAX_NPC_NOTE_CHARS: usize = 16 * 1024;

fn bounded_private_fields(fields: Vec<(String, String)>) -> Option<Vec<(String, String)>> {
    let encoded = serde_json::to_vec(&fields).ok()?;
    (fields.len() <= 512
        && fields.iter().all(|(label, _)| label.len() <= 512)
        && encoded.len() <= MAX_PRIVATE_BYTES)
        .then_some(fields)
}

fn complete_dossier_fields(recovery: &DossierRecovery) -> Option<Vec<(String, String)>> {
    let mut fields = recovery.review_fields()?;
    fields.push((DOSSIER_LABEL.into(), serde_json::to_string(recovery).ok()?));
    bounded_private_fields(fields)
}

fn parse_complete_dossier(fields: &[(String, String)]) -> Option<DossierRecovery> {
    if !(2..=11).contains(&fields.len()) {
        return None;
    }
    let (label, envelope) = fields.last()?;
    if label != DOSSIER_LABEL || envelope.len() > MAX_PRIVATE_BYTES {
        return None;
    }
    let parsed = serde_json::from_str(envelope).ok()?;
    (complete_dossier_fields(&parsed)?.as_slice() == fields).then_some(parsed)
}

fn complete_item_fields(recovery: &ItemRecovery) -> Option<Vec<(String, String)>> {
    let mut fields = recovery.review_fields()?;
    fields.push((ITEM_LABEL.into(), serde_json::to_string(recovery).ok()?));
    bounded_private_fields(fields)
}

fn parse_complete_item(fields: &[(String, String)]) -> Option<ItemRecovery> {
    if !(2..=512).contains(&fields.len()) {
        return None;
    }
    let (label, envelope) = fields.last()?;
    if label != ITEM_LABEL || envelope.len() > MAX_PRIVATE_BYTES {
        return None;
    }
    let parsed = serde_json::from_str(envelope).ok()?;
    (complete_item_fields(&parsed)?.as_slice() == fields).then_some(parsed)
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SessionCaptureDraft {
    version: u8,
    session_id: String,
    captured_revision: u64,
    baseline_record_sha256: String,
    text: String,
}

impl SessionCaptureDraft {
    fn valid(&self) -> bool {
        self.version == 1
            && !self.session_id.is_empty()
            && self.session_id.len() <= 128
            && !self.session_id.chars().any(char::is_control)
            && self.captured_revision > 0
            && self.baseline_record_sha256.len() == 64
            && self
                .baseline_record_sha256
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit())
            && !self.text.is_empty()
            && self.text.len() <= MAX_CAPTURE_BYTES
            && self.text.chars().count() <= MAX_CAPTURE_BYTES
    }

    fn complete_fields(&self) -> Option<Vec<(String, String)>> {
        if !self.valid() {
            return None;
        }
        let owner = format!("Session {{ id: {:?} }}", self.session_id);
        let fields = vec![
            (format!("{owner}: Session quick capture"), self.text.clone()),
            (
                SESSION_CAPTURE_LABEL.into(),
                serde_json::to_string(self).ok()?,
            ),
        ];
        bounded_private_fields(fields)
    }

    fn parse_complete(fields: &[(String, String)]) -> Option<Self> {
        if fields.len() != 2 {
            return None;
        }
        let (label, envelope) = fields.last()?;
        if label != SESSION_CAPTURE_LABEL || envelope.len() > MAX_PRIVATE_BYTES {
            return None;
        }
        let parsed: Self = serde_json::from_str(envelope).ok()?;
        (parsed.complete_fields()?.as_slice() == fields).then_some(parsed)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SessionBeatTitleDraft {
    version: u8,
    session_id: String,
    beat_id: String,
    captured_revision: u64,
    baseline_record_sha256: String,
    baseline_title: String,
    text: String,
}
impl SessionBeatTitleDraft {
    fn valid(&self) -> bool {
        let valid_id =
            |s: &str| !s.is_empty() && s.len() <= 128 && !s.chars().any(char::is_control);
        self.version == 1
            && valid_id(&self.session_id)
            && valid_id(&self.beat_id)
            && self.captured_revision > 0
            && self.baseline_record_sha256.len() == 64
            && self
                .baseline_record_sha256
                .bytes()
                .all(|b| b.is_ascii_hexdigit())
            && self.baseline_title.chars().count() <= MAX_SESSION_BEAT_TITLE_CHARS
            && !self.baseline_title.chars().any(char::is_control)
            && self.text.chars().count() <= MAX_SESSION_BEAT_TITLE_CHARS
            && !self.text.chars().any(char::is_control)
            && self.text != self.baseline_title
    }
    fn complete_fields(&self) -> Option<Vec<(String, String)>> {
        if !self.valid() {
            return None;
        }
        let owner = format!("Session {{ id: {:?} }}", self.session_id);
        bounded_private_fields(vec![
            (
                format!("{owner}: Beat {} title", self.beat_id),
                self.text.clone(),
            ),
            (
                SESSION_BEAT_TITLE_LABEL.into(),
                serde_json::to_string(self).ok()?,
            ),
        ])
    }
    fn parse_complete(fields: &[(String, String)]) -> Option<Self> {
        if fields.len() != 2 {
            return None;
        }
        let (label, envelope) = fields.last()?;
        if label != SESSION_BEAT_TITLE_LABEL || envelope.len() > MAX_PRIVATE_BYTES {
            return None;
        }
        let parsed: Self = serde_json::from_str(envelope).ok()?;
        (parsed.complete_fields()?.as_slice() == fields).then_some(parsed)
    }
}

/// Exact private literal metadata envelope. Source identity is mandatory
/// from the first version; the fresh detached campaign is a different owner.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SessionMetadataDraft {
    version: u8,
    source_campaign_id: String,
    session_id: String,
    captured_revision: u64,
    baseline_record_sha256: String,
    changes: Vec<SessionMetadataChange>,
}
impl SessionMetadataDraft {
    fn valid(&self) -> bool {
        self.version == 1
            && !self.source_campaign_id.is_empty()
            && self.source_campaign_id.len() <= 1024
            && !self.source_campaign_id.chars().any(char::is_control)
            && !self.session_id.is_empty()
            && self.session_id.len() <= 128
            && !self.session_id.chars().any(char::is_control)
            && self.captured_revision > 0
            && self.baseline_record_sha256.len() == 64
            && self
                .baseline_record_sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            && SessionMetadataChange::canonical(&self.changes)
    }
    fn complete_fields(&self) -> Option<Vec<(String, String)>> {
        if !self.valid() {
            return None;
        }
        let owner = format!("Session {{ id: {:?} }}", self.session_id);
        let mut fields = self
            .changes
            .iter()
            .map(|change| {
                let (label, value) = change.review_field();
                (format!("{owner}: {label}"), value)
            })
            .collect::<Vec<_>>();
        fields.push((
            SESSION_METADATA_LABEL.into(),
            serde_json::to_string(self).ok()?,
        ));
        bounded_private_fields(fields)
    }
    fn parse_complete(fields: &[(String, String)]) -> Option<Self> {
        if !(2..=5).contains(&fields.len()) {
            return None;
        }
        let (label, envelope) = fields.last()?;
        if label != SESSION_METADATA_LABEL || envelope.len() > MAX_PRIVATE_BYTES {
            return None;
        }
        let parsed: Self = serde_json::from_str(envelope).ok()?;
        (parsed.complete_fields()?.as_slice() == fields).then_some(parsed)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SessionBeatNoteLeafDraft {
    version: u8,
    session_id: String,
    beat_id: String,
    captured_revision: u64,
    baseline_record_sha256: String,
    root: usize,
    children: Vec<usize>,
    baseline: String,
    text: String,
}

impl SessionBeatNoteLeafDraft {
    fn valid(&self) -> bool {
        let valid_id = !self.session_id.is_empty()
            && self.session_id.len() <= 128
            && !self.session_id.chars().any(char::is_control);
        self.version == 1
            && valid_id
            && !self.beat_id.is_empty()
            && self.beat_id.len() <= 128
            && !self.beat_id.chars().any(char::is_control)
            && self.captured_revision > 0
            && self.baseline_record_sha256.len() == 64
            && self
                .baseline_record_sha256
                .bytes()
                .all(|b| b.is_ascii_hexdigit())
            && self.root < 4096
            && self.children.len() <= 64
            && self.children.iter().all(|index| *index < 4096)
            && self.baseline.chars().count() <= MAX_SESSION_NOTE_CHARS
            && self.text.chars().count() <= MAX_SESSION_NOTE_CHARS
            && self.baseline != self.text
            && !self.baseline.chars().any(char::is_control)
            && !self.text.chars().any(char::is_control)
    }
    fn complete_fields(&self) -> Option<Vec<(String, String)>> {
        if !self.valid() {
            return None;
        }
        let owner = format!("Session {{ id: {:?} }}", self.session_id);
        bounded_private_fields(vec![
            (
                format!("{owner}: Beat {} private note leaf", self.beat_id),
                self.text.clone(),
            ),
            (
                SESSION_BEAT_NOTE_LABEL.into(),
                serde_json::to_string(self).ok()?,
            ),
        ])
    }
    fn parse_complete(fields: &[(String, String)]) -> Option<Self> {
        if fields.len() != 2 {
            return None;
        }
        let (label, envelope) = fields.last()?;
        if label != SESSION_BEAT_NOTE_LABEL || envelope.len() > MAX_PRIVATE_BYTES {
            return None;
        }
        let parsed: Self = serde_json::from_str(envelope).ok()?;
        (parsed.complete_fields()?.as_slice() == fields).then_some(parsed)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SessionNoteLeafDraft {
    version: u8,
    // V1 omitted both source and section, and only meant Where we left off.
    // V2 requires both explicitly; no fallback for a malformed V2 envelope.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    campaign_id: Option<String>,
    session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    section: Option<SessionNoteSection>,
    captured_revision: u64,
    baseline_record_sha256: String,
    root: usize,
    children: Vec<usize>,
    baseline: String,
    text: String,
}

impl SessionNoteLeafDraft {
    fn exact_section(&self) -> Option<SessionNoteSection> {
        match (self.version, self.section, self.campaign_id.as_deref()) {
            (1, None, None) => Some(SessionNoteSection::WhereLeftOff),
            (2, Some(section), Some(campaign_id))
                if !campaign_id.is_empty()
                    && campaign_id.len() <= 1024
                    && !campaign_id.chars().any(char::is_control) =>
            {
                Some(section)
            }
            _ => None,
        }
    }
    fn metadata_label(&self) -> &'static str {
        if self.version == 1 {
            SESSION_NOTE_LABEL
        } else {
            SESSION_NOTE_LABEL_V2
        }
    }
    fn valid(&self) -> bool {
        let valid_id = !self.session_id.is_empty()
            && self.session_id.len() <= 128
            && !self.session_id.chars().any(char::is_control);
        self.exact_section().is_some()
            && valid_id
            && self.captured_revision > 0
            && self.baseline_record_sha256.len() == 64
            && self
                .baseline_record_sha256
                .bytes()
                .all(|b| b.is_ascii_hexdigit())
            && self.root < 4096
            && self.children.len() <= 64
            && self.children.iter().all(|index| *index < 4096)
            && self.baseline.chars().count() <= MAX_SESSION_NOTE_CHARS
            && self.text.chars().count() <= MAX_SESSION_NOTE_CHARS
            && self.baseline != self.text
            && !self.baseline.chars().any(char::is_control)
            && !self.text.chars().any(char::is_control)
    }
    fn complete_fields(&self) -> Option<Vec<(String, String)>> {
        if !self.valid() {
            return None;
        }
        let owner = format!("Session {{ id: {:?} }}", self.session_id);
        let section = self.exact_section()?;
        bounded_private_fields(vec![
            (
                format!("{owner}: {} note leaf", section.label()),
                self.text.clone(),
            ),
            (
                self.metadata_label().into(),
                serde_json::to_string(self).ok()?,
            ),
        ])
    }
    fn parse_complete(fields: &[(String, String)]) -> Option<Self> {
        if fields.len() != 2 {
            return None;
        }
        let (label, envelope) = fields.last()?;
        if (label != SESSION_NOTE_LABEL && label != SESSION_NOTE_LABEL_V2)
            || envelope.len() > MAX_PRIVATE_BYTES
        {
            return None;
        }
        let parsed: Self = serde_json::from_str(envelope).ok()?;
        (parsed.complete_fields()?.as_slice() == fields).then_some(parsed)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SessionPlaceNoteDraft {
    version: u8,
    campaign_id: String,
    session_id: String,
    visit_id: String,
    captured_revision: u64,
    baseline_record_sha256: String,
    baseline: String,
    text: String,
}

impl SessionPlaceNoteDraft {
    fn valid(&self) -> bool {
        let valid_id = |value: &str| {
            !value.is_empty() && value.len() <= 1024 && !value.chars().any(char::is_control)
        };
        self.version == 1
            && valid_id(&self.campaign_id)
            && valid_id(&self.session_id)
            && valid_id(&self.visit_id)
            && self.captured_revision > 0
            && self.baseline_record_sha256.len() == 64
            && self
                .baseline_record_sha256
                .bytes()
                .all(|b| b.is_ascii_hexdigit())
            && self.baseline.len() <= 4096
            && self.text.len() <= 4096
            && self.baseline != self.text
    }
    fn complete_fields(&self) -> Option<Vec<(String, String)>> {
        if !self.valid() {
            return None;
        }
        let owner = format!("Session {{ id: {:?} }}", self.session_id);
        bounded_private_fields(vec![
            (format!("{owner}: Existing visit note"), self.text.clone()),
            (
                SESSION_PLACE_NOTE_LABEL.into(),
                serde_json::to_string(self).ok()?,
            ),
        ])
    }
    fn parse_complete(fields: &[(String, String)]) -> Option<Self> {
        if fields.len() != 2 {
            return None;
        }
        let (label, envelope) = fields.last()?;
        if label != SESSION_PLACE_NOTE_LABEL || envelope.len() > MAX_PRIVATE_BYTES {
            return None;
        }
        let parsed: Self = serde_json::from_str(envelope).ok()?;
        (parsed.complete_fields()?.as_slice() == fields).then_some(parsed)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ThreadReminderDraft {
    version: u8,
    thread_id: String,
    captured_revision: u64,
    baseline_record_sha256: String,
    baseline_reminder: String,
    text: String,
}
impl ThreadReminderDraft {
    fn valid(&self) -> bool {
        let valid_id =
            |s: &str| !s.is_empty() && s.len() <= 128 && !s.chars().any(char::is_control);
        self.version == 1
            && valid_id(&self.thread_id)
            && self.captured_revision > 0
            && self.baseline_record_sha256.len() == 64
            && self
                .baseline_record_sha256
                .bytes()
                .all(|b| b.is_ascii_hexdigit())
            && self.baseline_reminder.chars().count() <= MAX_THREAD_REMINDER_CHARS
            && self.text.chars().count() <= MAX_THREAD_REMINDER_CHARS
            && self.text != self.baseline_reminder
    }
    fn complete_fields(&self) -> Option<Vec<(String, String)>> {
        if !self.valid() {
            return None;
        }
        let owner = format!("Thread {{ id: {:?} }}", self.thread_id);
        bounded_private_fields(vec![
            (format!("{owner}: Player reminder"), self.text.clone()),
            (
                THREAD_REMINDER_LABEL.into(),
                serde_json::to_string(self).ok()?,
            ),
        ])
    }
    fn parse_complete(fields: &[(String, String)]) -> Option<Self> {
        if fields.len() != 2 {
            return None;
        }
        let (label, envelope) = fields.last()?;
        if label != THREAD_REMINDER_LABEL || envelope.len() > MAX_PRIVATE_BYTES {
            return None;
        }
        let parsed: Self = serde_json::from_str(envelope).ok()?;
        (parsed.complete_fields()?.as_slice() == fields).then_some(parsed)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ThreadReminderRecoveryOffer {
    scope: ThreadPageScope,
    generation: u64,
    fields_digest: [u8; 32],
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ThreadNoteLeafDraft {
    version: u8,
    thread_id: String,
    captured_revision: u64,
    baseline_record_sha256: String,
    section: ThreadNoteSection,
    root: usize,
    children: Vec<usize>,
    baseline: String,
    text: String,
}

impl ThreadNoteLeafDraft {
    fn valid(&self) -> bool {
        !self.thread_id.is_empty()
            && self.thread_id.len() <= 128
            && !self.thread_id.chars().any(char::is_control)
            && self.version == 1
            && self.captured_revision > 0
            && self.baseline_record_sha256.len() == 64
            && self
                .baseline_record_sha256
                .bytes()
                .all(|b| b.is_ascii_hexdigit())
            && self.root < 4096
            && !self.children.is_empty()
            && self.children.len() <= 64
            && self.children.iter().all(|index| *index < 4096)
            && self.baseline.chars().count() <= MAX_THREAD_NOTE_CHARS
            && self.text.chars().count() <= MAX_THREAD_NOTE_CHARS
            && self.baseline != self.text
            && !self.baseline.chars().any(char::is_control)
            && !self.text.chars().any(char::is_control)
    }

    fn complete_fields(&self) -> Option<Vec<(String, String)>> {
        if !self.valid() {
            return None;
        }
        let owner = format!("Thread {{ id: {:?} }}", self.thread_id);
        bounded_private_fields(vec![
            (
                format!("{owner}: {}", self.section.recovery_label()),
                self.text.clone(),
            ),
            (THREAD_NOTE_LABEL.into(), serde_json::to_string(self).ok()?),
        ])
    }

    fn parse_complete(fields: &[(String, String)]) -> Option<Self> {
        if fields.len() != 2 {
            return None;
        }
        let (label, envelope) = fields.last()?;
        if label != THREAD_NOTE_LABEL || envelope.len() > MAX_PRIVATE_BYTES {
            return None;
        }
        let parsed: Self = serde_json::from_str(envelope).ok()?;
        (parsed.complete_fields()?.as_slice() == fields).then_some(parsed)
    }

    fn input(&self) -> ThreadNoteLeafInput {
        let mut path = crate::rich_notes::NotePath::root(self.root);
        for child in &self.children {
            path = path.child(*child);
        }
        ThreadNoteLeafInput {
            section: self.section,
            path,
            baseline: self.baseline.clone(),
            text: self.text.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ThreadNoteLeafRecoveryOffer {
    scope: ThreadPageScope,
    generation: u64,
    fields_digest: [u8; 32],
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NpcTextDraft {
    version: u8,
    npc_id: String,
    baseline_name: String,
    baseline_description: String,
    #[serde(deserialize_with = "Option::<String>::deserialize")]
    name_input: Option<String>,
    #[serde(deserialize_with = "Option::<String>::deserialize")]
    description_input: Option<String>,
}

impl NpcTextDraft {
    fn valid(&self) -> bool {
        self.version == 1
            && !self.npc_id.is_empty()
            && self.npc_id.len() <= 128
            && !self.npc_id.chars().any(char::is_control)
            && self.baseline_name.len() <= MAX_BASELINE_NAME_BYTES
            && !self.baseline_name.chars().any(char::is_control)
            && self.baseline_description.len() <= MAX_DESCRIPTION_BYTES
            && (self.name_input.is_some() || self.description_input.is_some())
            && self.name_input.as_ref().is_none_or(|s| {
                s != &self.baseline_name
                    && s.chars().count() <= MAX_NAME_CHARS
                    && !s.chars().any(char::is_control)
            })
            && self
                .description_input
                .as_ref()
                .is_none_or(|s| s != &self.baseline_description && s.len() <= MAX_DESCRIPTION_BYTES)
    }

    fn complete_fields(&self) -> Option<Vec<(String, String)>> {
        if !self.valid() {
            return None;
        }
        let owner = format!("Npc {{ id: {:?} }}", self.npc_id);
        let mut fields = Vec::new();
        if let Some(value) = &self.description_input {
            fields.push((format!("{owner}: NPC player description"), value.clone()));
        }
        // Preserve a deliberately empty intermediate name as well. It is
        // still subject to ordinary field validation on a later Apply.
        if let Some(value) = &self.name_input {
            fields.push((format!("{owner}: NPC name"), value.clone()));
        }
        fields.push((LABEL.into(), serde_json::to_string(self).ok()?));
        bounded_private_fields(fields)
    }

    fn parse_complete(fields: &[(String, String)]) -> Option<Self> {
        // Unknown/mixed/partial fields stay in the existing manual-review
        // workflow. Never silently consume extra data on rehydration.
        if !(2..=3).contains(&fields.len()) {
            return None;
        }
        let (label, envelope) = fields.last()?;
        if label != LABEL || envelope.len() > MAX_PRIVATE_BYTES {
            return None;
        }
        let parsed: Self = serde_json::from_str(envelope).ok()?;
        (parsed.complete_fields()?.as_slice() == fields).then_some(parsed)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NpcNoteLeafDraft {
    version: u8,
    npc_id: String,
    captured_revision: u64,
    baseline_record_sha256: String,
    root: usize,
    children: Vec<usize>,
    baseline: String,
    text: String,
}

impl NpcNoteLeafDraft {
    fn valid(&self) -> bool {
        !self.npc_id.is_empty()
            && self.npc_id.len() <= 128
            && !self.npc_id.chars().any(char::is_control)
            && self.version == 1
            && self.captured_revision > 0
            && self.baseline_record_sha256.len() == 64
            && self
                .baseline_record_sha256
                .bytes()
                .all(|b| b.is_ascii_hexdigit())
            && self.root < 4096
            && !self.children.is_empty()
            && self.children.len() <= 64
            && self.children.iter().all(|index| *index < 4096)
            && self.baseline.chars().count() <= MAX_NPC_NOTE_CHARS
            && self.text.chars().count() <= MAX_NPC_NOTE_CHARS
            && self.baseline != self.text
            && !self.baseline.chars().any(char::is_control)
            && !self.text.chars().any(char::is_control)
    }
    fn complete_fields(&self) -> Option<Vec<(String, String)>> {
        if !self.valid() {
            return None;
        }
        let owner = format!("Npc {{ id: {:?} }}", self.npc_id);
        bounded_private_fields(vec![
            (format!("{owner}: NPC private note leaf"), self.text.clone()),
            (NPC_NOTE_LABEL.into(), serde_json::to_string(self).ok()?),
        ])
    }
    fn parse_complete(fields: &[(String, String)]) -> Option<Self> {
        if fields.len() != 2 {
            return None;
        }
        let (label, envelope) = fields.last()?;
        if label != NPC_NOTE_LABEL || envelope.len() > MAX_PRIVATE_BYTES {
            return None;
        }
        let parsed: Self = serde_json::from_str(envelope).ok()?;
        (parsed.complete_fields()?.as_slice() == fields).then_some(parsed)
    }
}

/// Scoped to the exact recovered fork, record, workspace mount and retained
/// bytes. A stale callback cannot consume replacement review data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NpcTextRecoveryOffer {
    scope: ReferenceScope,
    generation: u64,
    fields_digest: [u8; 32],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NpcNoteLeafRecoveryOffer {
    scope: ReferenceScope,
    generation: u64,
    fields_digest: [u8; 32],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DossierRecoveryOffer {
    scope: DossierPageScope,
    generation: u64,
    fields_digest: [u8; 32],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ItemRecoveryOffer {
    scope: ItemPageScope,
    generation: u64,
    fields_digest: [u8; 32],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SessionCaptureRecoveryOffer {
    campaign_id: String,
    session_id: String,
    revision: u64,
    generation: u64,
    fields_digest: [u8; 32],
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SessionMetadataRecoveryOffer {
    campaign_id: String,
    source_campaign_id: String,
    session_id: String,
    revision: u64,
    workspace_revision: u64,
    layout_id: crate::workspace::Id,
    pane_id: crate::workspace::Id,
    tab_id: crate::workspace::Id,
    host_generation: u64,
    mode_generation: u64,
    generation: u64,
    fields_digest: [u8; 32],
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SessionBeatTitleRecoveryOffer {
    campaign_id: String,
    session_id: String,
    beat_id: String,
    revision: u64,
    generation: u64,
    fields_digest: [u8; 32],
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SessionBeatNoteLeafRecoveryOffer {
    campaign_id: String,
    session_id: String,
    beat_id: String,
    revision: u64,
    generation: u64,
    fields_digest: [u8; 32],
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SessionNoteLeafRecoveryOffer {
    campaign_id: String,
    session_id: String,
    source_campaign_id: Option<String>,
    section: SessionNoteSection,
    revision: u64,
    generation: u64,
    fields_digest: [u8; 32],
}
impl SessionNoteLeafRecoveryOffer {
    pub(crate) fn section_label(&self) -> &'static str {
        self.section.label()
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SessionPlaceNoteRecoveryOffer {
    campaign_id: String,
    session_id: String,
    visit_id: String,
    revision: u64,
    places_epoch: u64,
    generation: u64,
    fields_digest: [u8; 32],
}

fn exact_beat_note_baseline(
    record: &serde_json::Value,
    id: &str,
    path: &RecoveryNotePath,
    baseline: &str,
) -> bool {
    let Some(beats) = record["beats"].as_array() else {
        return false;
    };
    let mut exact = beats.iter().filter(|beat| beat["id"].as_str() == Some(id));
    let Some(beat) = exact.next() else {
        return false;
    };
    if exact.next().is_some() {
        return false;
    }
    let Ok(doc) = crate::rich_notes::RichNoteDocument::from_value(beat["notes"].clone()) else {
        return false;
    };
    let mut typed = crate::rich_notes::NotePath::root(path.root);
    for child in &path.children {
        typed = typed.child(*child);
    }
    let mut leaves = doc
        .text_leaves()
        .into_iter()
        .filter(|leaf| leaf.path == typed);
    leaves.next().is_some_and(|leaf| {
        leaf.text == baseline && !leaf.caption && leaf.marks == Default::default()
    }) && leaves.next().is_none()
}

impl State {
    fn selected_npc_matches_accepted(&self, npc: &NpcRecord) -> bool {
        self.loaded_editor.as_ref().is_some_and(|accepted| {
            accepted.record["id"].as_str() == Some(npc.id.as_str())
                && accepted.record["name"].as_str() == Some(npc.name.as_str())
                && accepted.record["notes"] == npc.notes
                && accepted.record["presentation"] == npc.presentation
        })
    }
    // Quick Capture is a single literal text buffer. Capture it as a typed
    // C draft only when it is the sole local input and is bound to the exact
    // clean, focused Session accepted by this host revision.
    pub(super) fn capture_session_capture_recovery(&self) -> Option<Vec<(String, String)>> {
        if !self.session_editor.capture_dirty()
            || self.session_editor.retained_capture_preedit().is_some()
            || self.session_editor.editing()
            || self.session_editor.is_dirty()
            || self.record_editor_dirty()
            || self.model.npc_draft_dirty()
            || self.model.map_label_dirty()
            || self.stale_description.is_composing()
            || !self.stale_description.text.is_empty()
            || !self.retired_host_texts.is_empty()
            || self.recovery_draft.is_some()
            || self.editor_conflict.is_some()
            || self.recovered_review_campaign.is_some()
            || self.artwork_editor.guard().is_some()
            || self.model.active()
            || self.busy()
            || self.stop_requested
        {
            return None;
        }
        let campaign = self.campaign.as_ref()?;
        let accepted = self.loaded_editor.as_ref()?;
        let EditorTarget::Session { id } = &accepted.target else {
            return None;
        };
        if campaign.id != accepted.campaign_id
            || campaign.id != self.session_editor.identity()?.0
            || id != self.session_editor.identity()?.1
            || accepted.revision != self.revision
            || self.model.focused_editor_target().as_ref() != Some(&accepted.target)
            || campaign.is_archived("session", id)
            || !self.session_editor.matches_capture_owner(
                &campaign.id,
                self.revision,
                id,
                &accepted.record,
            )
        {
            return None;
        }
        let baseline_record_sha256 = format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&accepted.record).ok()?)
        );
        SessionCaptureDraft {
            version: 1,
            session_id: id.clone(),
            captured_revision: self.revision,
            baseline_record_sha256,
            text: self.session_editor.retained_capture().to_owned(),
        }
        .complete_fields()
    }

    pub(super) fn capture_thread_reminder_recovery(&self) -> Option<Vec<(String, String)>> {
        if !self.thread_editing()
            || self.record_editor_dirty_excluding(Some(RecoveryEditorExclusion::ThreadReminder))
            || self.stale_thread_editor.detached_dirty()
            || self.session_editor.capture_dirty()
            || self.model.npc_draft_dirty()
            || self.model.map_label_dirty()
            || self.stale_description.is_composing()
            || !self.stale_description.text.is_empty()
            || !self.retired_host_texts.is_empty()
            || self.recovery_draft.is_some()
            || self.editor_conflict.is_some()
            || self.recovered_review_campaign.is_some()
            || self.artwork_editor.guard().is_some()
            || self.model.active()
            || self.busy()
            || self.stop_requested
        {
            return None;
        }
        let (id, baseline_reminder, text) = self.thread_editor.single_dirty_reminder()?;
        let scope = self.thread_page_scope()?;
        let accepted = self.loaded_editor.as_ref()?;
        if id != scope.id
            || accepted.revision != self.revision
            || accepted.target != (EditorTarget::Thread { id: id.clone() })
            || accepted.record["playerReminder"].as_str().unwrap_or("") != baseline_reminder
        {
            return None;
        }
        ThreadReminderDraft {
            version: 1,
            thread_id: id,
            captured_revision: self.revision,
            baseline_record_sha256: format!(
                "{:x}",
                Sha256::digest(serde_json::to_vec(&accepted.record).ok()?)
            ),
            baseline_reminder,
            text,
        }
        .complete_fields()
    }

    pub(super) fn capture_thread_note_leaf_recovery(&self) -> Option<Vec<(String, String)>> {
        if !self.thread_editing()
            || self.record_editor_dirty_excluding(Some(RecoveryEditorExclusion::ThreadNoteLeaf))
            || self.stale_thread_editor.detached_dirty()
            || self.session_editor.capture_dirty()
            || self.model.npc_draft_dirty()
            || self.model.map_label_dirty()
            || self.stale_description.is_composing()
            || !self.stale_description.text.is_empty()
            || !self.retired_host_texts.is_empty()
            || self.recovery_draft.is_some()
            || self.editor_conflict.is_some()
            || self.recovered_review_campaign.is_some()
            || self.artwork_editor.guard().is_some()
            || self.show_public_card
            || self.show_relationships
            || self.model.active()
            || self.player_window.is_some()
            || self.busy()
            || self.stop_requested
        {
            return None;
        }
        let scope = self.thread_page_scope()?;
        let accepted = self.loaded_editor.as_ref()?;
        let campaign = self.campaign.as_ref()?;
        if scope.campaign_id != campaign.id
            || scope.revision != self.revision
            || accepted.campaign_id != campaign.id
            || accepted.revision != self.revision
            || accepted.target
                != (EditorTarget::Thread {
                    id: scope.id.clone(),
                })
            || accepted.record["id"].as_str() != Some(scope.id.as_str())
            || self.model.focused_editor_target().as_ref() != Some(&accepted.target)
            || campaign.is_archived("thread", &scope.id)
        {
            return None;
        }
        let leaf = self.thread_editor.single_dirty_note_leaf(
            &scope.campaign_id,
            scope.revision,
            &scope.id,
            &accepted.record,
        )?;
        ThreadNoteLeafDraft {
            version: 1,
            thread_id: scope.id,
            captured_revision: self.revision,
            baseline_record_sha256: format!(
                "{:x}",
                Sha256::digest(serde_json::to_vec(&accepted.record).ok()?)
            ),
            section: leaf.section,
            root: leaf.path.root,
            children: leaf
                .path
                .steps
                .into_iter()
                .map(|step| match step {
                    crate::rich_notes::PathStep::Child(index) => Some(index),
                    crate::rich_notes::PathStep::Caption(_) => None,
                })
                .collect::<Option<Vec<_>>>()?,
            baseline: leaf.baseline,
            text: leaf.text,
        }
        .complete_fields()
    }

    pub(super) fn capture_session_metadata_recovery(&self) -> Option<Vec<(String, String)>> {
        if !self.session_editor.editing()
            || self.shell_mode != shell::Mode::Gm
            || self.dialog_pending()
            || self.failed
            || self.show_recovery
            || self.settings.is_some()
            || self.palette.is_some()
            || self.show_keyboard_help
            || self.record_editor_dirty_excluding(Some(RecoveryEditorExclusion::SessionMetadata))
            || self.session_editor.capture_dirty()
            || self.model.npc_draft_dirty()
            || self.model.map_label_dirty()
            || self.stale_description.is_composing()
            || !self.stale_description.text.is_empty()
            || !self.retired_host_texts.is_empty()
            || self.recovery_draft.is_some()
            || self.editor_conflict.is_some()
            || self.recovered_review_campaign.is_some()
            || self.artwork_editor.guard().is_some()
            || self.model.active()
            || self.player_window.is_some()
            || self.busy()
            || self.stop_requested
            || self.model.pending.is_some()
            || self.model.pending_workspace.is_some()
            || self.draft_transition.is_some()
            || self.reconciling
            || self.reconcile_required.is_some()
            || self.show_relationships
            || self.show_session_places
            || self.session_places_dirty()
            || self.stale_session_editor.detached_input_dirty()
            || self.stale_session_editor.capture_dirty()
        {
            return None;
        }
        let changes = self.session_editor.dirty_metadata_changes()?;
        let campaign = self.campaign.as_ref()?;
        let accepted = self.loaded_editor.as_ref()?;
        let EditorTarget::Session { id } = &accepted.target else {
            return None;
        };
        let workspace = self.model.workspace.as_ref()?;
        if accepted.campaign_id != campaign.id
            || workspace.campaign_id != campaign.id
            || self.model.editor_record.as_ref() != Some(accepted)
            || accepted.revision != self.revision
            || !self.session_editor.matches_note_recovery_owner(
                &campaign.id,
                self.revision,
                id,
                &accepted.record,
            )
            || self.model.focused_editor_target().as_ref() != Some(&accepted.target)
            || campaign.is_archived("session", id)
            || !changes
                .iter()
                .all(|change| change.matches_accepted(&accepted.record))
        {
            return None;
        }
        SessionMetadataDraft {
            version: 1,
            source_campaign_id: campaign.id.clone(),
            session_id: id.clone(),
            captured_revision: self.revision,
            baseline_record_sha256: format!(
                "{:x}",
                Sha256::digest(serde_json::to_vec(&accepted.record).ok()?)
            ),
            changes,
        }
        .complete_fields()
    }

    pub(super) fn capture_session_beat_title_recovery(&self) -> Option<Vec<(String, String)>> {
        if !self.session_editor.editing()
            || self.session_editor.capture_dirty()
            || self.record_editor_dirty_excluding(Some(RecoveryEditorExclusion::SessionBeatTitle))
            || self.model.npc_draft_dirty()
            || self.model.map_label_dirty()
            || self.stale_description.is_composing()
            || !self.stale_description.text.is_empty()
            || !self.retired_host_texts.is_empty()
            || self.recovery_draft.is_some()
            || self.editor_conflict.is_some()
            || self.recovered_review_campaign.is_some()
            || self.artwork_editor.guard().is_some()
            || self.model.active()
            || self.busy()
            || self.stop_requested
            || self.show_relationships
            || self.show_session_places
            || self.session_places_dirty()
        {
            return None;
        }
        let (beat_id, baseline_title, text) = self.session_editor.single_dirty_beat_title()?;
        let campaign = self.campaign.as_ref()?;
        let accepted = self.loaded_editor.as_ref()?;
        let EditorTarget::Session { id } = &accepted.target else {
            return None;
        };
        let mut matching_beats = accepted.record["beats"]
            .as_array()?
            .iter()
            .filter(|beat| beat["id"].as_str() == Some(beat_id.as_str()));
        let beat_matches = matching_beats
            .next()
            .is_some_and(|beat| beat["title"].as_str() == Some(baseline_title.as_str()))
            && matching_beats.next().is_none();
        if !beat_matches
            || campaign.id != accepted.campaign_id
            || campaign.id != self.session_editor.identity()?.0
            || id != self.session_editor.identity()?.1
            || accepted.revision != self.revision
            || self.model.focused_editor_target().as_ref() != Some(&accepted.target)
            || campaign.is_archived("session", id)
        {
            return None;
        }
        SessionBeatTitleDraft {
            version: 1,
            session_id: id.clone(),
            beat_id,
            captured_revision: self.revision,
            baseline_record_sha256: format!(
                "{:x}",
                Sha256::digest(serde_json::to_vec(&accepted.record).ok()?)
            ),
            baseline_title,
            text,
        }
        .complete_fields()
    }

    pub(super) fn capture_session_beat_note_leaf_recovery(&self) -> Option<Vec<(String, String)>> {
        if !self.session_editor.editing()
            || self
                .record_editor_dirty_excluding(Some(RecoveryEditorExclusion::SessionBeatNoteLeaf))
            || self.model.npc_draft_dirty()
            || self.model.map_label_dirty()
            || self.stale_description.is_composing()
            || !self.stale_description.text.is_empty()
            || !self.retired_host_texts.is_empty()
            || self.recovery_draft.is_some()
            || self.editor_conflict.is_some()
            || self.recovered_review_campaign.is_some()
            || self.artwork_editor.guard().is_some()
            || self.model.active()
            || self.busy()
            || self.stop_requested
            || self.show_relationships
            || self.show_session_places
            || self.session_places_dirty()
        {
            return None;
        }
        let (beat_id, path, baseline, text) = self.session_editor.single_dirty_beat_note_leaf()?;
        let campaign = self.campaign.as_ref()?;
        let accepted = self.loaded_editor.as_ref()?;
        let EditorTarget::Session { id } = &accepted.target else {
            return None;
        };
        if campaign.id != accepted.campaign_id
            || campaign.id != self.session_editor.identity()?.0
            || id != self.session_editor.identity()?.1
            || accepted.revision != self.revision
            || !self.session_editor.matches_note_recovery_owner(
                &campaign.id,
                self.revision,
                id,
                &accepted.record,
            )
            || !exact_beat_note_baseline(&accepted.record, &beat_id, &path, &baseline)
            || self.model.focused_editor_target().as_ref() != Some(&accepted.target)
            || campaign.is_archived("session", id)
        {
            return None;
        }
        SessionBeatNoteLeafDraft {
            version: 1,
            session_id: id.clone(),
            beat_id,
            captured_revision: self.revision,
            baseline_record_sha256: format!(
                "{:x}",
                Sha256::digest(serde_json::to_vec(&accepted.record).ok()?)
            ),
            root: path.root,
            children: path.children,
            baseline,
            text,
        }
        .complete_fields()
    }

    pub(super) fn capture_session_note_leaf_recovery(&self) -> Option<Vec<(String, String)>> {
        if !self.session_editor.editing()
            || self.record_editor_dirty_excluding(Some(RecoveryEditorExclusion::SessionNoteLeaf))
            || self.model.npc_draft_dirty()
            || self.model.map_label_dirty()
            || self.stale_description.is_composing()
            || !self.stale_description.text.is_empty()
            || !self.retired_host_texts.is_empty()
            || self.recovery_draft.is_some()
            || self.editor_conflict.is_some()
            || self.recovered_review_campaign.is_some()
            || self.artwork_editor.guard().is_some()
            || self.model.active()
            || self.busy()
            || self.stop_requested
            || self.show_relationships
            || self.show_session_places
            || self.session_places_dirty()
        {
            return None;
        }
        let (section, path, baseline, text) = self.session_editor.single_dirty_note_leaf()?;
        let campaign = self.campaign.as_ref()?;
        let accepted = self.loaded_editor.as_ref()?;
        let EditorTarget::Session { id } = &accepted.target else {
            return None;
        };
        if campaign.id != accepted.campaign_id
            || campaign.id != self.session_editor.identity()?.0
            || id != self.session_editor.identity()?.1
            || accepted.revision != self.revision
            || !self.session_editor.matches_note_recovery_owner(
                &campaign.id,
                self.revision,
                id,
                &accepted.record,
            )
            || self.model.focused_editor_target().as_ref() != Some(&accepted.target)
            || campaign.is_archived("session", id)
        {
            return None;
        }
        // Keep the established v1 Where-left-off capture and receipt format.
        // New sections use v2 with an explicit source campaign and section.
        let legacy = section == SessionNoteSection::WhereLeftOff;
        SessionNoteLeafDraft {
            version: if legacy { 1 } else { 2 },
            campaign_id: (!legacy).then(|| campaign.id.clone()),
            session_id: id.clone(),
            section: (!legacy).then_some(section),
            captured_revision: self.revision,
            baseline_record_sha256: format!(
                "{:x}",
                Sha256::digest(serde_json::to_vec(&accepted.record).ok()?)
            ),
            root: path.root,
            children: path.children,
            baseline,
            text,
        }
        .complete_fields()
    }

    pub(super) fn capture_session_place_note_recovery(&self) -> Option<Vec<(String, String)>> {
        if !self.show_session_places
            || self.other_session_place_draft_dirty()
            || self.model.npc_draft_dirty()
            || self.model.map_label_dirty()
            || self.session_editor.capture_dirty()
            || self.session_editor.detached_input_dirty()
            || self.stale_description.is_composing()
            || !self.stale_description.text.is_empty()
            || self.stale_place_input.is_composing()
            || !self.stale_place_input.text.is_empty()
            || !self.retired_host_texts.is_empty()
            || self.recovery_draft.is_some()
            || self.editor_conflict.is_some()
            || self.recovered_review_campaign.is_some()
            || self.artwork_editor.guard().is_some()
            || self.show_relationships
            || self.show_recovery
            || self.model.active()
            || self.busy()
            || self.stop_requested
        {
            return None;
        }
        let composer = self.session_places.as_ref()?;
        let dirty = composer.single_dirty_existing_visit_note()?;
        let accepted = self.loaded_editor.as_ref()?;
        let campaign = self.campaign.as_ref()?;
        let EditorTarget::Session { id } = &accepted.target else {
            return None;
        };
        let scope = composer.accepted().scope();
        if campaign.id != accepted.campaign_id
            || campaign.id != scope.campaign_id
            || id != &scope.session_id
            || accepted.revision != self.revision
            || self.model.editor_record.as_ref() != Some(accepted)
            || scope.revision != self.revision
            || self.model.focused_editor_target().as_ref() != Some(&accepted.target)
            || composer.accepted().raw() != &accepted.record
            || campaign.is_archived("session", id)
            || !self.session_editor.matches_clean_capture_owner(
                &campaign.id,
                self.revision,
                id,
                &accepted.record,
            )
        {
            return None;
        }
        SessionPlaceNoteDraft {
            version: 1,
            campaign_id: campaign.id.clone(),
            session_id: id.clone(),
            visit_id: dirty.visit_id,
            captured_revision: self.revision,
            baseline_record_sha256: format!(
                "{:x}",
                Sha256::digest(serde_json::to_vec(&accepted.record).ok()?)
            ),
            baseline: dirty.baseline,
            text: dirty.text,
        }
        .complete_fields()
    }

    // The name and public description are ordinary app-owned text fields.
    // All other editor state, composing text, previous-host text and late
    // callbacks are excluded, falling back to the generic review collector.
    pub(super) fn capture_npc_text_recovery(&self) -> Option<Vec<(String, String)>> {
        if !self.npc_editing()
            || self.record_editor_dirty_excluding(Some(RecoveryEditorExclusion::NpcName))
            || self.session_editor.capture_dirty()
            || self.model.map_label_dirty()
            || self.model.description.is_composing()
            || self.stale_description.is_composing()
            || !self.stale_description.text.is_empty()
            || !self.retired_host_texts.is_empty()
            || self.recovery_draft.is_some()
            || self.editor_conflict.is_some()
        {
            return None;
        }
        let scope = self.npc_reference_scope()?;
        let npc = self.selected.as_ref()?;
        let name = self.npc_name_draft.as_ref()?;
        let edit = name.edit()?;
        if name.scope != scope
            || edit.is_composing()
            || npc.id != scope.npc_id
            || !self.selected_npc_matches_accepted(npc)
        {
            return None;
        }
        let envelope = NpcTextDraft {
            version: 1,
            npc_id: npc.id.clone(),
            baseline_name: npc.name.clone(),
            baseline_description: npc.public_description().to_owned(),
            name_input: name.dirty().then(|| edit.text.clone()),
            description_input: self
                .model
                .npc_draft_dirty()
                .then(|| self.model.description.text.clone()),
        };
        envelope.complete_fields()
    }

    /// The NPC's Plate notes are private GM material. Recover only one
    /// exact, unmarked literal leaf from the existing page-wide owner draft.
    pub(super) fn capture_npc_note_leaf_recovery(&self) -> Option<Vec<(String, String)>> {
        if !self.npc_editing()
            || self.record_editor_dirty_excluding(Some(RecoveryEditorExclusion::NpcNoteLeaf))
            || self.model.npc_draft_dirty()
            || !self.retired_host_texts.is_empty()
            || self.recovery_draft.is_some()
            || self.editor_conflict.is_some()
            || self.recovered_review_campaign.is_some()
            || self.artwork_editor.guard().is_some()
            || self.model.active()
            || self.busy()
            || self.stop_requested
        {
            return None;
        }
        let (path, baseline, text) = self.npc_notes.single_dirty_literal_leaf()?;
        let scope = self.npc_reference_scope()?;
        let selected = self.model.selected.as_ref()?;
        let campaign = self.campaign.as_ref()?;
        let accepted = self.loaded_editor.as_ref()?;
        if selected.id != scope.npc_id
            || !self.selected_npc_matches_accepted(selected)
            || self.npc_notes.document().as_value() != &selected.notes
            || campaign.id != scope.campaign_id
            || campaign.id != accepted.campaign_id
            || accepted.target
                != (EditorTarget::Npc {
                    id: selected.id.clone(),
                })
            || accepted.revision != self.revision
            || self.model.focused_editor_target().as_ref() != Some(&accepted.target)
            || campaign.is_archived("npc", &selected.id)
        {
            return None;
        }
        NpcNoteLeafDraft {
            version: 1,
            npc_id: selected.id.clone(),
            captured_revision: self.revision,
            baseline_record_sha256: format!(
                "{:x}",
                Sha256::digest(serde_json::to_vec(&accepted.record).ok()?)
            ),
            root: path.root,
            children: path
                .steps
                .into_iter()
                .map(|step| match step {
                    crate::rich_notes::PathStep::Child(index) => Some(index),
                    crate::rich_notes::PathStep::Caption(_) => None,
                })
                .collect::<Option<Vec<_>>>()?,
            baseline,
            text,
        }
        .complete_fields()
    }

    // Build only the hierarchy portion of the index; do not clone unrelated
    // NPC media or other owner-private records during a recovery poll.
    fn dossier_recovery_index(&self, recovery: &DossierRecovery) -> Option<DossierIndex> {
        if !recovery.has_parent_change() {
            return None;
        }
        let campaign = self.campaign.as_ref()?;
        Some(DossierIndex {
            locations: campaign.locations.clone(),
            archived_locations: campaign
                .locations
                .iter()
                .filter(|record| campaign.is_archived("location", &record.id))
                .map(|record| record.id.clone())
                .collect(),
            ..Default::default()
        })
    }

    pub(super) fn capture_dossier_recovery(&self) -> Option<Vec<(String, String)>> {
        if !self.dossier_editing()
            || self.record_editor_dirty_excluding(Some(RecoveryEditorExclusion::Dossier))
            || self.session_editor.capture_dirty()
            || self.model.npc_draft_dirty()
            || self.model.map_label_dirty()
            || self.stale_description.is_composing()
            || !self.stale_description.text.is_empty()
            || !self.retired_host_texts.is_empty()
            || self.recovery_draft.is_some()
            || self.editor_conflict.is_some()
            || self.artwork_editor.guard().is_some()
        {
            return None;
        }
        let scope = self.dossier_page_scope()?;
        let accepted = self.loaded_editor.as_ref()?;
        let recovery = self.dossier.capture_recovery(&accepted.record)?;
        if recovery.kind() != scope.kind
            || recovery.id() != scope.id
            || !recovery.parent_allowed(self.dossier_recovery_index(&recovery).as_ref())
        {
            return None;
        }
        complete_dossier_fields(&recovery)
    }

    pub(super) fn capture_item_recovery(&self) -> Option<Vec<(String, String)>> {
        if !self.item_editing()
            || self.record_editor_dirty_excluding(Some(RecoveryEditorExclusion::Item))
            || self.stale_item_editor.is_dirty()
            || self.session_editor.capture_dirty()
            || self.model.npc_draft_dirty()
            || self.model.map_label_dirty()
            || self.stale_description.is_composing()
            || !self.stale_description.text.is_empty()
            || !self.retired_host_texts.is_empty()
            || self.recovery_draft.is_some()
            || self.editor_conflict.is_some()
            || self.artwork_editor.guard().is_some()
        {
            return None;
        }
        let scope = self.item_page_scope()?;
        let accepted = self.loaded_editor.as_ref()?;
        let recovery = self
            .item_editor
            .capture_recovery(&accepted.record, accepted.item_fields.as_ref()?)?;
        if recovery.id() != scope.id {
            return None;
        }
        complete_item_fields(&recovery)
    }

    fn recovered_text_context_eligible(&self) -> bool {
        if self.shell_mode != shell::Mode::Gm
            || self.busy()
            || self.dialog_pending()
            || self.failed
            || self.stop_requested
            || self.reconciling
            || self.reconcile_required.is_some()
            || self.editor_conflict.is_some()
            || self.recovery_draft.is_some()
            || self.draft_transition.is_some()
            || self.model.pending.is_some()
            || self.model.pending_workspace.is_some()
            || self.show_recovery
            || self.settings.is_some()
            || self.palette.is_some()
            || self.show_keyboard_help
            || self.tab_drag_active()
            || self.dock_gesture.is_some()
            || self.display_pointer.is_some()
            || self.sidebar_drag.is_some()
            || self.scroll_pending()
            || self.model.pending_resize.is_some()
            || self.model.pending_camera.is_some()
            || self
                .active_map
                .as_ref()
                .is_some_and(|map| map.canvas.gesture_active())
            || self
                .camera_queue
                .as_ref()
                .is_some_and(|q| q.remaining(Instant::now()).is_some())
            || self.active_path.is_some()
            || !self.campaign_dirty
            || self.model.workspace.as_ref().is_none_or(|w| w.persisted)
            || self.model.active()
            || self.player_window.is_some()
            || self.model.npc_draft_dirty()
            || self.model.map_label_dirty()
            || self.external_dirty()
            || self.stale_description.is_composing()
            || !self.stale_description.text.is_empty()
            || self.npc_edit_scope.is_some()
            || self.dossier_edit_scope.is_some()
            || self.item_edit_scope.is_some()
            || self.thread_edit_scope.is_some()
            || self.inventory_edit_scope.is_some()
            || self.session_editor.editing()
        {
            return false;
        }
        let Some(campaign) = self.campaign.as_ref() else {
            return false;
        };
        if self.recovered_review_campaign.as_ref() != Some(&campaign.id)
            || self.recovered_review_revision.is_none()
        {
            return false;
        }
        self.presenter.as_ref().is_some_and(|presenter| {
            presenter.campaign_id == campaign.id
                && presenter.status == Playback::Stopped
                && presenter.live_selection == (StageSelection::Blank {})
                && presenter.next_selection == (StageSelection::Blank {})
                && presenter.live == PublicFrame::Base(crate::client::PublicBaseFrame::Blank {})
                && presenter.next == PublicFrame::Base(crate::client::PublicBaseFrame::Blank {})
        })
    }

    fn eligible_npc_text_recovery(&self) -> Option<(NpcTextRecoveryOffer, NpcTextDraft)> {
        if !self.recovered_text_context_eligible() {
            return None;
        }
        let envelope = NpcTextDraft::parse_complete(&self.retired_host_texts)?;
        let scope = self.npc_reference_scope()?;
        let selected = self.selected.as_ref()?;
        let name = self.npc_name_draft.as_ref()?;
        if selected.id != envelope.npc_id
            || selected.id != scope.npc_id
            || selected.name != envelope.baseline_name
            || selected.public_description() != envelope.baseline_description
            || name.scope != scope
            || name.edit()?.text != selected.name
            || !self.selected_npc_matches_accepted(selected)
        {
            return None;
        }
        let fields_digest =
            Sha256::digest(serde_json::to_vec(&self.retired_host_texts).ok()?).into();
        Some((
            NpcTextRecoveryOffer {
                scope,
                generation: self.editor_generation,
                fields_digest,
            },
            envelope,
        ))
    }

    fn eligible_npc_note_leaf_recovery(
        &self,
    ) -> Option<(NpcNoteLeafRecoveryOffer, NpcNoteLeafDraft)> {
        if !self.recovered_text_context_eligible() || self.artwork_editor.guard().is_some() {
            return None;
        }
        let recovery = NpcNoteLeafDraft::parse_complete(&self.retired_host_texts)?;
        let scope = self.npc_reference_scope()?;
        let selected = self.selected.as_ref()?;
        let campaign = self.campaign.as_ref()?;
        let accepted = self.loaded_editor.as_ref()?;
        let mut typed = crate::rich_notes::NotePath::root(recovery.root);
        for child in &recovery.children {
            typed = typed.child(*child);
        }
        let document =
            crate::rich_notes::RichNoteDocument::from_value(accepted.record["notes"].clone())
                .ok()?;
        let mut leaves = document
            .text_leaves()
            .into_iter()
            .filter(|leaf| leaf.path == typed);
        if leaves.next().is_none_or(|leaf| {
            leaf.text != recovery.baseline || leaf.caption || leaf.marks != Default::default()
        }) || leaves.next().is_some()
        {
            return None;
        }
        let name = self.npc_name_draft.as_ref()?;
        if recovery.npc_id != scope.npc_id
            || self.recovered_review_revision != Some(recovery.captured_revision)
            || scope.revision != self.revision
            || accepted.campaign_id != campaign.id
            || accepted.revision != self.revision
            || self.model.editor_record.as_ref() != Some(accepted)
            || accepted.target
                != (EditorTarget::Npc {
                    id: recovery.npc_id.clone(),
                })
            || recovery.baseline_record_sha256
                != format!(
                    "{:x}",
                    Sha256::digest(serde_json::to_vec(&accepted.record).ok()?)
                )
            || selected.id != recovery.npc_id
            || !self.selected_npc_matches_accepted(selected)
            || accepted.record["notes"] != selected.notes
            || self.npc_notes.document().as_value() != &accepted.record["notes"]
            || name.scope != scope
            || name.edit()?.text != selected.name
            || self.model.focused_editor_target().as_ref() != Some(&accepted.target)
            || campaign.is_archived("npc", &recovery.npc_id)
            || self.record_editor_dirty_excluding(Some(RecoveryEditorExclusion::NpcNoteLeaf))
        {
            return None;
        }
        let fields_digest =
            Sha256::digest(serde_json::to_vec(&self.retired_host_texts).ok()?).into();
        Some((
            NpcNoteLeafRecoveryOffer {
                scope,
                generation: self.editor_generation,
                fields_digest,
            },
            recovery,
        ))
    }

    pub(crate) fn npc_note_leaf_recovery_offer(&self) -> Option<NpcNoteLeafRecoveryOffer> {
        self.eligible_npc_note_leaf_recovery()
            .map(|(offer, _)| offer)
    }
    pub(crate) fn is_npc_note_leaf_recovery_metadata(label: &str) -> bool {
        label == NPC_NOTE_LABEL
    }
    #[cfg(test)]
    pub(crate) fn stale_npc_note_leaf_offer_for_test(&self) -> Option<NpcNoteLeafRecoveryOffer> {
        self.npc_note_leaf_recovery_offer()
            .map(|offer| NpcNoteLeafRecoveryOffer {
                generation: offer.generation.wrapping_add(1),
                ..offer
            })
    }
    pub(crate) fn restore_npc_note_leaf_draft(&mut self, expected: &NpcNoteLeafRecoveryOffer) {
        let Some((offer, recovery)) = self.eligible_npc_note_leaf_recovery() else {
            return;
        };
        if &offer != expected {
            return;
        }
        let mut path = crate::rich_notes::NotePath::root(recovery.root);
        for child in &recovery.children {
            path = path.child(*child);
        }
        let retained = std::mem::take(&mut self.retired_host_texts);
        let campaign = self.recovered_review_campaign.take();
        let source_campaign = self.recovered_review_source_campaign_id.take();
        let captured_revision = self.recovered_review_revision.take();
        self.begin_npc_edit(&offer.scope);
        if !self.npc_editing()
            || !self
                .npc_notes
                .restore_literal_leaf(&path, &recovery.baseline, &recovery.text)
        {
            self.npc_edit_scope = None;
            self.retired_host_texts = retained;
            self.recovered_review_campaign = campaign;
            self.recovered_review_source_campaign_id = source_campaign;
            self.recovered_review_revision = captured_revision;
            return;
        }
        self.model.external_draft_dirty = self.external_dirty();
        self.model.status =
            "NPC private note leaf restored locally. Review or Cancel; nothing submitted.".into();
    }

    pub(crate) fn npc_text_recovery_offer(&self) -> Option<NpcTextRecoveryOffer> {
        self.eligible_npc_text_recovery().map(|(offer, _)| offer)
    }

    pub(crate) fn is_npc_text_recovery_metadata(label: &str) -> bool {
        label == LABEL
    }

    fn eligible_dossier_recovery(&self) -> Option<(DossierRecoveryOffer, DossierRecovery)> {
        if !self.recovered_text_context_eligible() || self.artwork_editor.guard().is_some() {
            return None;
        }
        let recovery = parse_complete_dossier(&self.retired_host_texts)?;
        let scope = self.dossier_page_scope()?;
        let accepted = self.loaded_editor.as_ref()?;
        if recovery.kind() != scope.kind
            || recovery.id() != scope.id
            || !self.dossier.can_restore_recovery(
                &recovery,
                &accepted.record,
                self.dossier_recovery_index(&recovery).as_ref(),
            )
        {
            return None;
        }
        let fields_digest =
            Sha256::digest(serde_json::to_vec(&self.retired_host_texts).ok()?).into();
        Some((
            DossierRecoveryOffer {
                scope,
                generation: self.editor_generation,
                fields_digest,
            },
            recovery,
        ))
    }

    pub(crate) fn dossier_recovery_offer(&self) -> Option<DossierRecoveryOffer> {
        self.eligible_dossier_recovery().map(|(offer, _)| offer)
    }

    pub(crate) fn is_dossier_recovery_metadata(label: &str) -> bool {
        label == DOSSIER_LABEL
    }

    pub(crate) fn restore_dossier_draft(&mut self, expected: &DossierRecoveryOffer) {
        let Some((offer, recovery)) = self.eligible_dossier_recovery() else {
            return;
        };
        if &offer != expected {
            return;
        }
        let index = self.dossier_recovery_index(&recovery);
        let retained = std::mem::take(&mut self.retired_host_texts);
        let campaign = self.recovered_review_campaign.take();
        let source_campaign = self.recovered_review_source_campaign_id.take();
        let captured_revision = self.recovered_review_revision.take();
        // Ordinary Edit creates a new scoped draft incarnation. Revalidate
        // all local fields and parent against that newly mounted clean draft.
        self.begin_dossier_edit(&offer.scope);
        let restored = self.dossier_editing()
            && self.loaded_editor.as_ref().is_some_and(|accepted| {
                self.dossier
                    .restore_local_recovery(&recovery, &accepted.record, index.as_ref())
            });
        if !restored {
            self.dossier_edit_scope = None;
            self.retired_host_texts = retained;
            self.recovered_review_campaign = campaign;
            self.recovered_review_source_campaign_id = source_campaign;
            self.recovered_review_revision = captured_revision;
            return;
        }
        self.model.external_draft_dirty = self.external_dirty();
        self.model.status =
            "Dossier draft restored locally. Review and Apply or Cancel; Save remains separate."
                .into();
    }

    fn eligible_item_recovery(&self) -> Option<(ItemRecoveryOffer, ItemRecovery)> {
        if !self.recovered_text_context_eligible()
            || self.stale_item_editor.is_dirty()
            || self.artwork_editor.guard().is_some()
        {
            return None;
        }
        let recovery = parse_complete_item(&self.retired_host_texts)?;
        let scope = self.item_page_scope()?;
        let accepted = self.loaded_editor.as_ref()?;
        if recovery.id() != scope.id
            || !self.item_editor.can_restore_recovery(
                &recovery,
                &accepted.record,
                accepted.item_fields.as_ref()?,
            )
        {
            return None;
        }
        let fields_digest =
            Sha256::digest(serde_json::to_vec(&self.retired_host_texts).ok()?).into();
        Some((
            ItemRecoveryOffer {
                scope,
                generation: self.editor_generation,
                fields_digest,
            },
            recovery,
        ))
    }

    pub(crate) fn item_recovery_offer(&self) -> Option<ItemRecoveryOffer> {
        self.eligible_item_recovery().map(|(offer, _)| offer)
    }

    fn eligible_session_metadata_recovery(
        &self,
    ) -> Option<(SessionMetadataRecoveryOffer, SessionMetadataDraft)> {
        if !self.recovered_text_context_eligible()
            || self.show_relationships
            || self.show_session_places
            || self.session_places_dirty()
            || self.artwork_editor.guard().is_some()
            || self.session_editor.detached_input_dirty()
            || self.stale_session_editor.detached_input_dirty()
            || self.stale_session_editor.capture_dirty()
        {
            return None;
        }
        let recovery = SessionMetadataDraft::parse_complete(&self.retired_host_texts)?;
        let campaign = self.campaign.as_ref()?;
        let accepted = self.loaded_editor.as_ref()?;
        let target = EditorTarget::Session {
            id: recovery.session_id.clone(),
        };
        let workspace = self.model.workspace.as_ref()?;
        let tab = workspace.focused_tab()?;
        if self.recovered_review_revision != Some(recovery.captured_revision)
            || self.recovered_review_source_campaign_id.as_deref()
                != Some(recovery.source_campaign_id.as_str())
            || accepted.campaign_id != campaign.id
            || self.model.editor_record.as_ref() != Some(accepted)
            || accepted.revision != self.revision
            || accepted.target != target
            || recovery.baseline_record_sha256
                != format!(
                    "{:x}",
                    Sha256::digest(serde_json::to_vec(&accepted.record).ok()?)
                )
            || !recovery
                .changes
                .iter()
                .all(|change| change.matches_accepted(&accepted.record))
            || workspace.campaign_id != campaign.id
            || self.model.focused_editor_target().as_ref() != Some(&target)
            || campaign.is_archived("session", &recovery.session_id)
            || !self.session_editor.matches_clean_capture_owner(
                &campaign.id,
                self.revision,
                &recovery.session_id,
                &accepted.record,
            )
        {
            return None;
        }
        let fields_digest =
            Sha256::digest(serde_json::to_vec(&self.retired_host_texts).ok()?).into();
        Some((
            SessionMetadataRecoveryOffer {
                campaign_id: campaign.id.clone(),
                source_campaign_id: recovery.source_campaign_id.clone(),
                session_id: recovery.session_id.clone(),
                revision: self.revision,
                workspace_revision: workspace.workspace_revision,
                layout_id: workspace.state.active_layout,
                pane_id: workspace.state.working.focused_pane,
                tab_id: tab.id,
                host_generation: self.generation,
                mode_generation: self.mode_generation,
                generation: self.editor_generation,
                fields_digest,
            },
            recovery,
        ))
    }

    pub(crate) fn session_metadata_recovery_offer(&self) -> Option<SessionMetadataRecoveryOffer> {
        self.eligible_session_metadata_recovery()
            .map(|(offer, _)| offer)
    }
    pub(crate) fn is_session_metadata_recovery_metadata(label: &str) -> bool {
        label == SESSION_METADATA_LABEL
    }
    pub(crate) fn restore_session_metadata_draft(
        &mut self,
        expected: &SessionMetadataRecoveryOffer,
    ) {
        let Some((offer, recovery)) = self.eligible_session_metadata_recovery() else {
            return;
        };
        if &offer != expected {
            return;
        }
        let Some(accepted) = self.loaded_editor.as_ref().map(|a| a.record.clone()) else {
            return;
        };
        // Normal Edit gate; a nonadmitted or nonmatching mount must leave
        // the complete retained review and provenance available verbatim.
        let retained = std::mem::take(&mut self.retired_host_texts);
        let campaign = self.recovered_review_campaign.take();
        let source_campaign = self.recovered_review_source_campaign_id.take();
        let source_revision = self.recovered_review_revision.take();
        self.edit_session_mode();
        if !self.session_editor.restore_metadata_draft(
            &offer.campaign_id,
            offer.revision,
            &offer.session_id,
            &accepted,
            &recovery.changes,
        ) {
            self.read_session_mode();
            self.retired_host_texts = retained;
            self.recovered_review_campaign = campaign;
            self.recovered_review_source_campaign_id = source_campaign;
            self.recovered_review_revision = source_revision;
            return;
        }
        self.editor_generation = self.editor_generation.wrapping_add(1);
        self.model.external_draft_dirty = self.external_dirty();
        self.model.status =
            "Session metadata restored locally. Review or cancel; nothing submitted.".into();
    }

    fn eligible_session_beat_title_recovery(
        &self,
    ) -> Option<(SessionBeatTitleRecoveryOffer, SessionBeatTitleDraft)> {
        if !self.recovered_text_context_eligible() {
            return None;
        }
        let recovery = SessionBeatTitleDraft::parse_complete(&self.retired_host_texts)?;
        let campaign = self.campaign.as_ref()?;
        let accepted = self.loaded_editor.as_ref()?;
        let target = EditorTarget::Session {
            id: recovery.session_id.clone(),
        };
        let mut matching_beats = accepted.record["beats"]
            .as_array()?
            .iter()
            .filter(|beat| beat["id"].as_str() == Some(recovery.beat_id.as_str()));
        let beat_matches = matching_beats
            .next()
            .is_some_and(|beat| beat["title"].as_str() == Some(recovery.baseline_title.as_str()))
            && matching_beats.next().is_none();
        if self.recovered_review_revision != Some(recovery.captured_revision)
            || accepted.campaign_id != campaign.id
            || accepted.revision != self.revision
            || accepted.target != target
            || self.show_relationships
            || self.show_session_places
            || self.session_places_dirty()
            || recovery.baseline_record_sha256
                != format!(
                    "{:x}",
                    Sha256::digest(serde_json::to_vec(&accepted.record).ok()?)
                )
            || !beat_matches
            || self.model.focused_editor_target().as_ref() != Some(&target)
            || campaign.is_archived("session", &recovery.session_id)
            || self.artwork_editor.guard().is_some()
            || !self.session_editor.matches_clean_capture_owner(
                &campaign.id,
                self.revision,
                &recovery.session_id,
                &accepted.record,
            )
        {
            return None;
        }
        let fields_digest =
            Sha256::digest(serde_json::to_vec(&self.retired_host_texts).ok()?).into();
        Some((
            SessionBeatTitleRecoveryOffer {
                campaign_id: campaign.id.clone(),
                session_id: recovery.session_id.clone(),
                beat_id: recovery.beat_id.clone(),
                revision: self.revision,
                generation: self.editor_generation,
                fields_digest,
            },
            recovery,
        ))
    }
    pub(crate) fn session_beat_title_recovery_offer(
        &self,
    ) -> Option<SessionBeatTitleRecoveryOffer> {
        self.eligible_session_beat_title_recovery()
            .map(|(offer, _)| offer)
    }
    #[cfg(test)]
    pub(crate) fn stale_session_beat_title_offer_for_test(
        &self,
    ) -> Option<SessionBeatTitleRecoveryOffer> {
        self.session_beat_title_recovery_offer()
            .map(|offer| SessionBeatTitleRecoveryOffer {
                generation: offer.generation.wrapping_add(1),
                ..offer
            })
    }
    pub(crate) fn is_session_beat_title_recovery_metadata(label: &str) -> bool {
        label == SESSION_BEAT_TITLE_LABEL
    }
    pub(crate) fn restore_session_beat_title_draft(
        &mut self,
        expected: &SessionBeatTitleRecoveryOffer,
    ) {
        let Some((offer, recovery)) = self.eligible_session_beat_title_recovery() else {
            return;
        };
        if &offer != expected {
            return;
        }
        let Some(accepted_record) = self
            .loaded_editor
            .as_ref()
            .map(|accepted| accepted.record.clone())
        else {
            return;
        };
        // Follow the ordinary Edit gate (as the exact NPC recovery does):
        // only the strictly validated complete retained review is removed
        // temporarily, and it is restored byte-for-byte on any failure.
        let retained = std::mem::take(&mut self.retired_host_texts);
        let campaign = self.recovered_review_campaign.take();
        let source_campaign = self.recovered_review_source_campaign_id.take();
        let captured_revision = self.recovered_review_revision.take();
        self.edit_session_mode();
        if !self.session_editor.editing()
            || !self.session_editor.restore_beat_title_draft(
                &offer.campaign_id,
                offer.revision,
                &offer.session_id,
                &accepted_record,
                (&offer.beat_id, &recovery.baseline_title, &recovery.text),
            )
        {
            self.read_session_mode();
            self.retired_host_texts = retained;
            self.recovered_review_campaign = campaign;
            self.recovered_review_source_campaign_id = source_campaign;
            self.recovered_review_revision = captured_revision;
            return;
        }
        self.editor_generation = self.editor_generation.wrapping_add(1);
        self.model.external_draft_dirty = self.external_dirty();
        self.model.status =
            "Session beat title restored locally. Review or cancel; nothing submitted.".into();
    }

    fn eligible_session_beat_note_leaf_recovery(
        &self,
    ) -> Option<(SessionBeatNoteLeafRecoveryOffer, SessionBeatNoteLeafDraft)> {
        if !self.recovered_text_context_eligible() {
            return None;
        }
        let recovery = SessionBeatNoteLeafDraft::parse_complete(&self.retired_host_texts)?;
        let campaign = self.campaign.as_ref()?;
        let accepted = self.loaded_editor.as_ref()?;
        let target = EditorTarget::Session {
            id: recovery.session_id.clone(),
        };
        let path = RecoveryNotePath {
            root: recovery.root,
            children: recovery.children.clone(),
        };
        if !exact_beat_note_baseline(
            &accepted.record,
            &recovery.beat_id,
            &path,
            &recovery.baseline,
        ) {
            return None;
        }
        if self.recovered_review_revision != Some(recovery.captured_revision)
            || accepted.campaign_id != campaign.id
            || accepted.revision != self.revision
            || accepted.target != target
            || recovery.baseline_record_sha256
                != format!(
                    "{:x}",
                    Sha256::digest(serde_json::to_vec(&accepted.record).ok()?)
                )
            || self.model.focused_editor_target().as_ref() != Some(&target)
            || campaign.is_archived("session", &recovery.session_id)
            || self.artwork_editor.guard().is_some()
            || self.show_relationships
            || self.show_session_places
            || self.session_places_dirty()
            || self.session_editor.detached_input_dirty()
            || !self.session_editor.matches_clean_capture_owner(
                &campaign.id,
                self.revision,
                &recovery.session_id,
                &accepted.record,
            )
        {
            return None;
        }
        let fields_digest =
            Sha256::digest(serde_json::to_vec(&self.retired_host_texts).ok()?).into();
        Some((
            SessionBeatNoteLeafRecoveryOffer {
                campaign_id: campaign.id.clone(),
                session_id: recovery.session_id.clone(),
                beat_id: recovery.beat_id.clone(),
                revision: self.revision,
                generation: self.editor_generation,
                fields_digest,
            },
            recovery,
        ))
    }

    pub(crate) fn session_beat_note_leaf_recovery_offer(
        &self,
    ) -> Option<SessionBeatNoteLeafRecoveryOffer> {
        self.eligible_session_beat_note_leaf_recovery()
            .map(|(offer, _)| offer)
    }
    #[cfg(test)]
    pub(crate) fn stale_session_beat_note_leaf_offer_for_test(
        &self,
    ) -> Option<SessionBeatNoteLeafRecoveryOffer> {
        self.session_beat_note_leaf_recovery_offer()
            .map(|offer| SessionBeatNoteLeafRecoveryOffer {
                generation: offer.generation.wrapping_add(1),
                ..offer
            })
    }
    pub(crate) fn is_session_beat_note_leaf_recovery_metadata(label: &str) -> bool {
        label == SESSION_BEAT_NOTE_LABEL
    }
    pub(crate) fn restore_session_beat_note_leaf_draft(
        &mut self,
        expected: &SessionBeatNoteLeafRecoveryOffer,
    ) {
        let Some((offer, recovery)) = self.eligible_session_beat_note_leaf_recovery() else {
            return;
        };
        if &offer != expected {
            return;
        }
        let Some(accepted) = self.loaded_editor.as_ref().map(|a| a.record.clone()) else {
            return;
        };
        let retained = std::mem::take(&mut self.retired_host_texts);
        let campaign = self.recovered_review_campaign.take();
        let source_campaign = self.recovered_review_source_campaign_id.take();
        let source_revision = self.recovered_review_revision.take();
        self.edit_session_mode();
        let path = RecoveryNotePath {
            root: recovery.root,
            children: recovery.children,
        };
        if !self.session_editor.restore_beat_note_leaf(
            &offer.campaign_id,
            offer.revision,
            &offer.session_id,
            &accepted,
            (&offer.beat_id, &path, &recovery.baseline, &recovery.text),
        ) {
            self.read_session_mode();
            self.retired_host_texts = retained;
            self.recovered_review_campaign = campaign;
            self.recovered_review_source_campaign_id = source_campaign;
            self.recovered_review_revision = source_revision;
            return;
        }
        self.editor_generation = self.editor_generation.wrapping_add(1);
        self.model.external_draft_dirty = self.external_dirty();
        self.model.status =
            "Session beat note text restored locally. Review or cancel; nothing submitted.".into();
    }

    fn eligible_session_note_leaf_recovery(
        &self,
    ) -> Option<(SessionNoteLeafRecoveryOffer, SessionNoteLeafDraft)> {
        if !self.recovered_text_context_eligible() {
            return None;
        }
        let recovery = SessionNoteLeafDraft::parse_complete(&self.retired_host_texts)?;
        let section = recovery.exact_section()?;
        let campaign = self.campaign.as_ref()?;
        let accepted = self.loaded_editor.as_ref()?;
        let target = EditorTarget::Session {
            id: recovery.session_id.clone(),
        };
        let document = crate::rich_notes::RichNoteDocument::from_value(
            accepted.record.get(section.record_key())?.clone(),
        )
        .ok()?;
        let path = RecoveryNotePath {
            root: recovery.root,
            children: recovery.children.clone(),
        };
        let mut typed = crate::rich_notes::NotePath::root(path.root);
        for child in &path.children {
            typed = typed.child(*child);
        }
        let mut leaves = document
            .text_leaves()
            .into_iter()
            .filter(|leaf| leaf.path == typed);
        if leaves.next().is_none_or(|leaf| {
            leaf.text != recovery.baseline || leaf.caption || leaf.marks != Default::default()
        }) || leaves.next().is_some()
        {
            return None;
        }
        if self.recovered_review_revision != Some(recovery.captured_revision)
            || (recovery.version == 2
                && self.recovered_review_source_campaign_id.as_deref()
                    != recovery.campaign_id.as_deref())
            || accepted.campaign_id != campaign.id
            || accepted.revision != self.revision
            || accepted.target != target
            || recovery.baseline_record_sha256
                != format!(
                    "{:x}",
                    Sha256::digest(serde_json::to_vec(&accepted.record).ok()?)
                )
            || self.model.focused_editor_target().as_ref() != Some(&target)
            || campaign.is_archived("session", &recovery.session_id)
            || self.artwork_editor.guard().is_some()
            || self.show_relationships
            || self.show_session_places
            || self.session_places_dirty()
            || self.session_editor.detached_input_dirty()
            || !self.session_editor.matches_clean_capture_owner(
                &campaign.id,
                self.revision,
                &recovery.session_id,
                &accepted.record,
            )
        {
            return None;
        }
        let fields_digest =
            Sha256::digest(serde_json::to_vec(&self.retired_host_texts).ok()?).into();
        Some((
            SessionNoteLeafRecoveryOffer {
                campaign_id: campaign.id.clone(),
                session_id: recovery.session_id.clone(),
                source_campaign_id: recovery.campaign_id.clone(),
                section,
                revision: self.revision,
                generation: self.editor_generation,
                fields_digest,
            },
            recovery,
        ))
    }

    pub(crate) fn session_note_leaf_recovery_offer(&self) -> Option<SessionNoteLeafRecoveryOffer> {
        self.eligible_session_note_leaf_recovery()
            .map(|(offer, _)| offer)
    }

    fn eligible_session_place_note_recovery(
        &self,
    ) -> Option<(SessionPlaceNoteRecoveryOffer, SessionPlaceNoteDraft)> {
        if !self.recovered_text_context_eligible()
            || self.show_session_places
            || self.session_places_dirty()
            || self.stale_place_input.is_composing()
            || !self.stale_place_input.text.is_empty()
            || self.other_session_place_draft_dirty()
        {
            return None;
        }
        let recovery = SessionPlaceNoteDraft::parse_complete(&self.retired_host_texts)?;
        let campaign = self.campaign.as_ref()?;
        let accepted = self.loaded_editor.as_ref()?;
        let target = EditorTarget::Session {
            id: recovery.session_id.clone(),
        };
        let composer = self.session_places.as_ref()?;
        let scope = composer.accepted().scope();
        let mut visits = composer
            .accepted()
            .visits()
            .iter()
            .filter(|visit| visit.id == recovery.visit_id);
        if visits
            .next()
            .is_none_or(|visit| visit.note != recovery.baseline)
            || visits.next().is_some()
            || self.recovered_review_revision != Some(recovery.captured_revision)
            || self.recovered_review_source_campaign_id.as_deref()
                != Some(recovery.campaign_id.as_str())
            || accepted.campaign_id != campaign.id
            || accepted.revision != self.revision
            || accepted.target != target
            || recovery.baseline_record_sha256
                != format!(
                    "{:x}",
                    Sha256::digest(serde_json::to_vec(&accepted.record).ok()?)
                )
            || self.model.focused_editor_target().as_ref() != Some(&target)
            || campaign.is_archived("session", &recovery.session_id)
            || composer.accepted().raw() != &accepted.record
            || scope.campaign_id != campaign.id
            || scope.session_id != recovery.session_id
            || scope.revision != self.revision
            || self.session_editor.editing()
            || self.session_editor.detached_input_dirty()
            || !self.session_editor.matches_clean_capture_owner(
                &campaign.id,
                self.revision,
                &recovery.session_id,
                &accepted.record,
            )
        {
            return None;
        }
        let fields_digest =
            Sha256::digest(serde_json::to_vec(&self.retired_host_texts).ok()?).into();
        Some((
            SessionPlaceNoteRecoveryOffer {
                campaign_id: campaign.id.clone(),
                session_id: recovery.session_id.clone(),
                visit_id: recovery.visit_id.clone(),
                revision: self.revision,
                places_epoch: scope.epoch,
                generation: self.editor_generation,
                fields_digest,
            },
            recovery,
        ))
    }

    pub(crate) fn session_place_note_recovery_offer(
        &self,
    ) -> Option<SessionPlaceNoteRecoveryOffer> {
        self.eligible_session_place_note_recovery()
            .map(|(offer, _)| offer)
    }
    #[cfg(test)]
    pub(crate) fn stale_session_place_note_offer_for_test(
        &self,
    ) -> Option<SessionPlaceNoteRecoveryOffer> {
        self.session_place_note_recovery_offer()
            .map(|offer| SessionPlaceNoteRecoveryOffer {
                generation: offer.generation.wrapping_add(1),
                ..offer
            })
    }
    pub(crate) fn is_session_place_note_recovery_metadata(label: &str) -> bool {
        label == SESSION_PLACE_NOTE_LABEL
    }
    pub(crate) fn restore_session_place_note_draft(
        &mut self,
        expected: &SessionPlaceNoteRecoveryOffer,
    ) {
        let Some((offer, recovery)) = self.eligible_session_place_note_recovery() else {
            return;
        };
        if &offer != expected {
            return;
        }
        let retained = std::mem::take(&mut self.retired_host_texts);
        let campaign = self.recovered_review_campaign.take();
        let source_campaign = self.recovered_review_source_campaign_id.take();
        let source_revision = self.recovered_review_revision.take();
        self.toggle_session_places();
        let restored = self.session_places.as_mut().is_some_and(|composer| {
            let guard = composer.guard();
            composer.restore_existing_visit_note(
                &guard,
                &recovery.visit_id,
                &recovery.baseline,
                &recovery.text,
            )
        });
        if !self.show_session_places || !restored {
            self.show_session_places = false;
            self.session_places = None;
            self.session_places_catalog = None;
            self.retired_host_texts = retained;
            self.recovered_review_campaign = campaign;
            self.recovered_review_source_campaign_id = source_campaign;
            self.recovered_review_revision = source_revision;
            return;
        }
        self.editor_generation = self.editor_generation.wrapping_add(1);
        self.model.external_draft_dirty = self.external_dirty();
        self.model.status =
            "Session place note restored locally. Review or cancel; nothing submitted.".into();
    }
    #[cfg(test)]
    pub(crate) fn stale_session_note_leaf_offer_for_test(
        &self,
    ) -> Option<SessionNoteLeafRecoveryOffer> {
        self.session_note_leaf_recovery_offer()
            .map(|offer| SessionNoteLeafRecoveryOffer {
                generation: offer.generation.wrapping_add(1),
                ..offer
            })
    }
    pub(crate) fn is_session_note_leaf_recovery_metadata(label: &str) -> bool {
        label == SESSION_NOTE_LABEL || label == SESSION_NOTE_LABEL_V2
    }
    pub(crate) fn restore_session_note_leaf_draft(
        &mut self,
        expected: &SessionNoteLeafRecoveryOffer,
    ) {
        let Some((offer, recovery)) = self.eligible_session_note_leaf_recovery() else {
            return;
        };
        if &offer != expected {
            return;
        }
        let Some(accepted) = self.loaded_editor.as_ref().map(|a| a.record.clone()) else {
            return;
        };
        let retained = std::mem::take(&mut self.retired_host_texts);
        let campaign = self.recovered_review_campaign.take();
        let source_campaign = self.recovered_review_source_campaign_id.take();
        let source_revision = self.recovered_review_revision.take();
        self.edit_session_mode();
        let path = RecoveryNotePath {
            root: recovery.root,
            children: recovery.children,
        };
        if !self.session_editor.restore_note_leaf(
            &offer.campaign_id,
            offer.revision,
            &offer.session_id,
            &accepted,
            (offer.section, &path, &recovery.baseline, &recovery.text),
        ) {
            self.read_session_mode();
            self.retired_host_texts = retained;
            self.recovered_review_campaign = campaign;
            self.recovered_review_source_campaign_id = source_campaign;
            self.recovered_review_revision = source_revision;
            return;
        }
        self.editor_generation = self.editor_generation.wrapping_add(1);
        self.model.external_draft_dirty = self.external_dirty();
        self.model.status =
            "Session note text restored locally. Review or cancel; nothing submitted.".into();
    }

    fn eligible_thread_reminder_recovery(
        &self,
    ) -> Option<(ThreadReminderRecoveryOffer, ThreadReminderDraft)> {
        if !self.recovered_text_context_eligible() {
            return None;
        }
        let recovery = ThreadReminderDraft::parse_complete(&self.retired_host_texts)?;
        let campaign = self.campaign.as_ref()?;
        let accepted = self.loaded_editor.as_ref()?;
        let target = EditorTarget::Thread {
            id: recovery.thread_id.clone(),
        };
        let reminder = accepted.record["playerReminder"].as_str().unwrap_or("");
        if self.recovered_review_revision != Some(recovery.captured_revision)
            || accepted.campaign_id != campaign.id
            || accepted.revision != self.revision
            || accepted.target != target
            || recovery.baseline_reminder != reminder
            || recovery.baseline_record_sha256
                != format!(
                    "{:x}",
                    Sha256::digest(serde_json::to_vec(&accepted.record).ok()?)
                )
            || self.model.focused_editor_target().as_ref() != Some(&target)
            || campaign.is_archived("thread", &recovery.thread_id)
            || self.artwork_editor.guard().is_some()
            || self.show_public_card
            || self.show_relationships
            || !self.thread_editor.matches_clean_owner(
                &campaign.id,
                self.revision,
                &recovery.thread_id,
                &accepted.record,
            )
        {
            return None;
        }
        let scope = self.thread_page_scope()?;
        let fields_digest =
            Sha256::digest(serde_json::to_vec(&self.retired_host_texts).ok()?).into();
        Some((
            ThreadReminderRecoveryOffer {
                scope,
                generation: self.editor_generation,
                fields_digest,
            },
            recovery,
        ))
    }
    pub(crate) fn thread_reminder_recovery_offer(&self) -> Option<ThreadReminderRecoveryOffer> {
        self.eligible_thread_reminder_recovery()
            .map(|(offer, _)| offer)
    }
    pub(crate) fn is_thread_reminder_recovery_metadata(label: &str) -> bool {
        label == THREAD_REMINDER_LABEL
    }
    #[cfg(test)]
    pub(crate) fn stale_thread_reminder_offer_for_test(
        &self,
    ) -> Option<ThreadReminderRecoveryOffer> {
        self.thread_reminder_recovery_offer()
            .map(|offer| ThreadReminderRecoveryOffer {
                generation: offer.generation.wrapping_add(1),
                ..offer
            })
    }
    pub(crate) fn restore_thread_reminder_draft(&mut self, expected: &ThreadReminderRecoveryOffer) {
        let Some((offer, recovery)) = self.eligible_thread_reminder_recovery() else {
            return;
        };
        if &offer != expected {
            return;
        }
        let Some(accepted) = self.loaded_editor.as_ref().map(|a| a.record.clone()) else {
            return;
        };
        let retained = std::mem::take(&mut self.retired_host_texts);
        let campaign = self.recovered_review_campaign.take();
        let source_campaign = self.recovered_review_source_campaign_id.take();
        let source_revision = self.recovered_review_revision.take();
        self.begin_thread_edit(&offer.scope);
        let restored = self.thread_editing()
            && self.thread_editor.restore_reminder_draft(
                &offer.scope.campaign_id,
                offer.scope.revision,
                &offer.scope.id,
                &accepted,
                &recovery.baseline_reminder,
                &recovery.text,
            );
        if !restored {
            self.thread_edit_scope = None;
            self.thread_editor.discard();
            self.retired_host_texts = retained;
            self.recovered_review_campaign = campaign;
            self.recovered_review_source_campaign_id = source_campaign;
            self.recovered_review_revision = source_revision;
            return;
        }
        self.editor_generation = self.editor_generation.wrapping_add(1);
        self.model.external_draft_dirty = self.external_dirty();
        self.model.status = "Thread player reminder restored locally. Review and Apply or Cancel; nothing submitted.".into();
    }

    fn eligible_thread_note_leaf_recovery(
        &self,
    ) -> Option<(ThreadNoteLeafRecoveryOffer, ThreadNoteLeafDraft)> {
        if !self.recovered_text_context_eligible()
            || self.artwork_editor.guard().is_some()
            || self.show_public_card
            || self.show_relationships
            || self.stale_thread_editor.detached_dirty()
        {
            return None;
        }
        let recovery = ThreadNoteLeafDraft::parse_complete(&self.retired_host_texts)?;
        let campaign = self.campaign.as_ref()?;
        let accepted = self.loaded_editor.as_ref()?;
        let scope = self.thread_page_scope()?;
        let target = EditorTarget::Thread {
            id: recovery.thread_id.clone(),
        };
        if self.recovered_review_revision != Some(recovery.captured_revision)
            || accepted.campaign_id != campaign.id
            || accepted.revision != self.revision
            || accepted.target != target
            || accepted.record["id"].as_str() != Some(recovery.thread_id.as_str())
            || scope.campaign_id != campaign.id
            || scope.revision != self.revision
            || scope.id != recovery.thread_id
            || recovery.baseline_record_sha256
                != format!(
                    "{:x}",
                    Sha256::digest(serde_json::to_vec(&accepted.record).ok()?)
                )
            || self.model.focused_editor_target().as_ref() != Some(&target)
            || campaign.is_archived("thread", &recovery.thread_id)
            || !self.thread_editor.can_restore_note_leaf(
                &campaign.id,
                self.revision,
                &recovery.thread_id,
                &accepted.record,
                &recovery.input(),
            )
        {
            return None;
        }
        let fields_digest =
            Sha256::digest(serde_json::to_vec(&self.retired_host_texts).ok()?).into();
        Some((
            ThreadNoteLeafRecoveryOffer {
                scope,
                generation: self.editor_generation,
                fields_digest,
            },
            recovery,
        ))
    }

    pub(crate) fn thread_note_leaf_recovery_offer(&self) -> Option<ThreadNoteLeafRecoveryOffer> {
        self.eligible_thread_note_leaf_recovery()
            .map(|(offer, _)| offer)
    }

    pub(crate) fn is_thread_note_leaf_recovery_metadata(label: &str) -> bool {
        label == THREAD_NOTE_LABEL
    }

    #[cfg(test)]
    pub(crate) fn stale_thread_note_leaf_offer_for_test(
        &self,
    ) -> Option<ThreadNoteLeafRecoveryOffer> {
        self.thread_note_leaf_recovery_offer()
            .map(|offer| ThreadNoteLeafRecoveryOffer {
                generation: offer.generation.wrapping_add(1),
                ..offer
            })
    }

    pub(crate) fn restore_thread_note_leaf_draft(
        &mut self,
        expected: &ThreadNoteLeafRecoveryOffer,
    ) {
        let Some((offer, recovery)) = self.eligible_thread_note_leaf_recovery() else {
            return;
        };
        if &offer != expected {
            return;
        }
        let Some(accepted) = self.loaded_editor.as_ref().map(|a| a.record.clone()) else {
            return;
        };
        let retained = std::mem::take(&mut self.retired_host_texts);
        let campaign = self.recovered_review_campaign.take();
        let source_campaign = self.recovered_review_source_campaign_id.take();
        let source_revision = self.recovered_review_revision.take();
        self.begin_thread_edit(&offer.scope);
        let restored = self.thread_editing()
            && self.thread_editor.restore_note_leaf_draft(
                &offer.scope.campaign_id,
                offer.scope.revision,
                &offer.scope.id,
                &accepted,
                &recovery.input(),
            );
        if !restored {
            self.thread_edit_scope = None;
            self.thread_editor.discard();
            self.retired_host_texts = retained;
            self.recovered_review_campaign = campaign;
            self.recovered_review_source_campaign_id = source_campaign;
            self.recovered_review_revision = source_revision;
            return;
        }
        self.editor_generation = self.editor_generation.wrapping_add(1);
        self.model.external_draft_dirty = self.external_dirty();
        self.model.status = "Thread private note leaf restored locally. Review and Apply or Cancel; nothing submitted.".into();
    }

    fn eligible_session_capture_recovery(
        &self,
    ) -> Option<(SessionCaptureRecoveryOffer, SessionCaptureDraft)> {
        if !self.recovered_text_context_eligible() {
            return None;
        }
        let recovery = SessionCaptureDraft::parse_complete(&self.retired_host_texts)?;
        let campaign = self.campaign.as_ref()?;
        let accepted = self.loaded_editor.as_ref()?;
        let target = EditorTarget::Session {
            id: recovery.session_id.clone(),
        };
        if self.recovered_review_revision != Some(recovery.captured_revision)
            || accepted.campaign_id != campaign.id
            || accepted.revision != self.revision
            || accepted.target != target
            || recovery.baseline_record_sha256
                != format!(
                    "{:x}",
                    Sha256::digest(serde_json::to_vec(&accepted.record).ok()?)
                )
            || self.model.focused_editor_target().as_ref() != Some(&target)
            || campaign.is_archived("session", &recovery.session_id)
            || self.artwork_editor.guard().is_some()
            || !self.session_editor.matches_clean_capture_owner(
                &campaign.id,
                self.revision,
                &recovery.session_id,
                &accepted.record,
            )
        {
            return None;
        }
        let fields_digest =
            Sha256::digest(serde_json::to_vec(&self.retired_host_texts).ok()?).into();
        Some((
            SessionCaptureRecoveryOffer {
                campaign_id: campaign.id.clone(),
                session_id: recovery.session_id.clone(),
                revision: self.revision,
                generation: self.editor_generation,
                fields_digest,
            },
            recovery,
        ))
    }

    #[cfg(test)]
    pub(crate) fn stale_session_capture_offer_for_test(
        &self,
    ) -> Option<SessionCaptureRecoveryOffer> {
        self.session_capture_recovery_offer()
            .map(|offer| SessionCaptureRecoveryOffer {
                generation: offer.generation.wrapping_add(1),
                ..offer
            })
    }

    pub(crate) fn session_capture_recovery_offer(&self) -> Option<SessionCaptureRecoveryOffer> {
        self.eligible_session_capture_recovery()
            .map(|(offer, _)| offer)
    }

    pub(crate) fn is_session_capture_recovery_metadata(label: &str) -> bool {
        label == SESSION_CAPTURE_LABEL
    }

    pub(crate) fn restore_session_capture_draft(&mut self, expected: &SessionCaptureRecoveryOffer) {
        let Some((offer, recovery)) = self.eligible_session_capture_recovery() else {
            return;
        };
        if &offer != expected {
            return;
        }
        let Some(accepted) = self.loaded_editor.as_ref() else {
            return;
        };
        if !self.session_editor.restore_capture_text(
            &offer.campaign_id,
            offer.revision,
            &offer.session_id,
            &accepted.record,
            recovery.text,
        ) {
            return;
        }
        // The parser accepts exactly the complete two-field value. Consume
        // it only after the local capture buffer confirms the restored text.
        self.retired_host_texts.clear();
        self.recovered_review_campaign = None;
        self.recovered_review_source_campaign_id = None;
        self.recovered_review_revision = None;
        self.editor_generation = self.editor_generation.wrapping_add(1);
        self.model.external_draft_dirty = self.external_dirty();
        self.model.status =
            "Quick Capture text restored locally. Review or discard; nothing submitted.".into();
    }

    pub(crate) fn is_item_recovery_metadata(label: &str) -> bool {
        label == ITEM_LABEL
    }

    pub(crate) fn restore_item_draft(&mut self, expected: &ItemRecoveryOffer) {
        let Some((offer, recovery)) = self.eligible_item_recovery() else {
            return;
        };
        if &offer != expected {
            return;
        }
        let retained = std::mem::take(&mut self.retired_host_texts);
        let campaign = self.recovered_review_campaign.take();
        let source_campaign = self.recovered_review_source_campaign_id.take();
        let captured_revision = self.recovered_review_revision.take();
        self.begin_item_edit(&offer.scope);
        let restored = self.item_editing()
            && self.loaded_editor.as_ref().is_some_and(|accepted| {
                accepted.item_fields.as_ref().is_some_and(|definitions| {
                    self.item_editor.restore_local_recovery(
                        &recovery,
                        &accepted.record,
                        definitions,
                    )
                })
            });
        if !restored {
            self.item_edit_scope = None;
            self.retired_host_texts = retained;
            self.recovered_review_campaign = campaign;
            self.recovered_review_source_campaign_id = source_campaign;
            self.recovered_review_revision = captured_revision;
            return;
        }
        self.model.external_draft_dirty = self.external_dirty();
        self.model.status =
            "Item draft restored locally. Review and Apply or Cancel; Save remains separate."
                .into();
    }

    pub(crate) fn restore_npc_text_draft(&mut self, expected: &NpcTextRecoveryOffer) {
        let Some((offer, envelope)) = self.eligible_npc_text_recovery() else {
            return;
        };
        if &offer != expected {
            return;
        }
        // The normal Edit gate intentionally blocks retained review fields.
        // Temporarily remove only this strictly validated complete review;
        // if another local Edit guard rejects, retain the exact original
        // review bytes and leave the owner unchanged.
        let retained = std::mem::take(&mut self.retired_host_texts);
        let campaign = self.recovered_review_campaign.take();
        let source_campaign = self.recovered_review_source_campaign_id.take();
        let captured_revision = self.recovered_review_revision.take();
        self.begin_npc_edit(&offer.scope);
        if !self.npc_editing() {
            self.retired_host_texts = retained;
            self.recovered_review_campaign = campaign;
            self.recovered_review_source_campaign_id = source_campaign;
            self.recovered_review_revision = captured_revision;
            return;
        }
        if let Some(name) = envelope.name_input {
            // Existence and exact owner were checked above. Fail closed if
            // a future Edit transition ever invalidates that input.
            let Some(edit) = self.npc_name_draft.as_mut().and_then(NameDraft::edit_mut) else {
                self.npc_edit_scope = None;
                self.retired_host_texts = retained;
                self.recovered_review_campaign = campaign;
                self.recovered_review_source_campaign_id = source_campaign;
                self.recovered_review_revision = captured_revision;
                return;
            };
            edit.replace_text(name);
        }
        if let Some(description) = envelope.description_input {
            self.model.description.replace_text(description);
        }
        self.model.external_draft_dirty = self.external_dirty();
        self.model.status =
            "NPC text draft restored locally. Review and Apply or Cancel; Save remains separate."
                .into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_envelope_is_canonical_closed_and_literal() {
        use SessionMetadataChange as Change;
        let draft = SessionMetadataDraft {
            version: 1,
            source_campaign_id: "source".into(),
            session_id: "session".into(),
            captured_revision: 7,
            baseline_record_sha256: "ab".repeat(32),
            changes: vec![
                Change::Title {
                    baseline: "Title".into(),
                    text: "".into(),
                },
                Change::Number {
                    baseline: "1".into(),
                    text: "  not numeric  ".into(),
                },
                Change::Previous {
                    baseline: false,
                    value: true,
                },
            ],
        };
        let fields = draft.complete_fields().unwrap();
        assert_eq!(fields[0].1, "");
        assert_eq!(fields[1].1, "  not numeric  ");
        assert_eq!(fields[2].1, "true");
        assert_eq!(
            SessionMetadataDraft::parse_complete(&fields),
            Some(draft.clone())
        );
        let mut wrong = fields.clone();
        wrong[1].1 = "different".into();
        assert!(SessionMetadataDraft::parse_complete(&wrong).is_none());
        let mut wrong = fields.clone();
        wrong.push(("Mixed payload".into(), "retained".into()));
        assert!(SessionMetadataDraft::parse_complete(&wrong).is_none());
        let mut wrong = fields.clone();
        wrong.last_mut().unwrap().1 = wrong.last().unwrap().1.replacen(
            r#""version":1"#,
            r#""version":1,"unexpected":false"#,
            1,
        );
        assert!(SessionMetadataDraft::parse_complete(&wrong).is_none());
        let mut malformed = draft.clone();
        malformed.changes.swap(0, 1);
        assert!(malformed.complete_fields().is_none());
        let mut malformed = draft.clone();
        malformed.changes.insert(1, malformed.changes[0].clone());
        assert!(malformed.complete_fields().is_none());
        let mut malformed = draft.clone();
        malformed.source_campaign_id.clear();
        assert!(malformed.complete_fields().is_none());
        let mut malformed = draft.clone();
        malformed.changes[0] = Change::Title {
            baseline: "Title".into(),
            text: "x".repeat(16_385),
        };
        assert!(malformed.complete_fields().is_none());
        let mut malformed = draft.clone();
        malformed.changes[0] = Change::Title {
            baseline: "Title".into(),
            text: "Title".into(),
        };
        assert!(malformed.complete_fields().is_none());
        let mut malformed = draft;
        malformed.version = 2;
        assert!(malformed.complete_fields().is_none());
    }

    #[test]
    fn thread_reminder_recovery_is_exact_literal_and_rejects_mixed_fields() {
        let recovery = ThreadReminderDraft {
            version: 1,
            thread_id: "thread-7".into(),
            captured_revision: 42,
            baseline_record_sha256: "ef".repeat(32),
            baseline_reminder: "Existing private reminder".into(),
            text: "  Read this privately 🐉\nPLAYER_REMINDER_CANARY  ".into(),
        };
        let fields = recovery.complete_fields().unwrap();
        assert_eq!(
            ThreadReminderDraft::parse_complete(&fields),
            Some(recovery.clone())
        );
        assert_eq!(fields[0].0, "Thread { id: \"thread-7\" }: Player reminder");
        let mut mixed = fields.clone();
        mixed.insert(
            1,
            (
                "Thread { id: \"thread-7\" }: Title".into(),
                "changed".into(),
            ),
        );
        assert!(ThreadReminderDraft::parse_complete(&mixed).is_none());
        let mut wrong_owner = fields.clone();
        wrong_owner[0].0 = "Thread { id: \"other\" }: Player reminder".into();
        assert!(ThreadReminderDraft::parse_complete(&wrong_owner).is_none());
        let mut changed = fields.clone();
        changed[0].1.push('!');
        assert!(ThreadReminderDraft::parse_complete(&changed).is_none());
        let mut unknown = fields.clone();
        let mut json: serde_json::Value = serde_json::from_str(&unknown[1].1).unwrap();
        json["unknown"] = serde_json::json!(true);
        unknown[1].1 = json.to_string();
        assert!(ThreadReminderDraft::parse_complete(&unknown).is_none());
        let unchanged = ThreadReminderDraft {
            text: "Existing private reminder".into(),
            ..recovery
        };
        assert!(unchanged.complete_fields().is_none());
    }

    #[test]
    fn session_capture_recovery_is_exact_bounded_and_manual_on_mixed_fields() {
        let recovery = SessionCaptureDraft {
            version: 1,
            session_id: "session-7".into(),
            captured_revision: 42,
            baseline_record_sha256: "ab".repeat(32),
            text: "  literal 🐉\nPRIVATE_CAPTURE_CANARY  ".into(),
        };
        let fields = recovery.complete_fields().unwrap();
        assert_eq!(
            SessionCaptureDraft::parse_complete(&fields),
            Some(recovery.clone())
        );
        assert_eq!(
            fields[0].0,
            "Session { id: \"session-7\" }: Session quick capture"
        );

        let mut mixed = fields.clone();
        mixed.insert(
            0,
            ("Unrelated detached text".into(), "leave visible".into()),
        );
        assert!(SessionCaptureDraft::parse_complete(&mixed).is_none());
        let mut composing = fields.clone();
        composing.insert(
            1,
            (
                "Session { id: \"session-7\" }: Session quick capture (composition)".into(),
                "preedit".into(),
            ),
        );
        assert!(SessionCaptureDraft::parse_complete(&composing).is_none());
        let mut partial = fields.clone();
        partial.pop();
        assert!(SessionCaptureDraft::parse_complete(&partial).is_none());
        let mut wrong_owner = fields.clone();
        wrong_owner[0].0 = "Session { id: \"other\" }: Session quick capture".into();
        assert!(SessionCaptureDraft::parse_complete(&wrong_owner).is_none());
        let mut changed_text = fields.clone();
        changed_text[0].1.push_str(" changed");
        assert!(SessionCaptureDraft::parse_complete(&changed_text).is_none());
        let mut unknown = fields.clone();
        let mut value: serde_json::Value = serde_json::from_str(&unknown[1].1).unwrap();
        value["unknown"] = serde_json::json!(true);
        unknown[1].1 = value.to_string();
        assert!(SessionCaptureDraft::parse_complete(&unknown).is_none());
        let mut wrong_revision = recovery;
        wrong_revision.captured_revision += 1;
        assert_ne!(wrong_revision.complete_fields().unwrap(), fields);
        assert!(
            SessionCaptureDraft {
                version: 1,
                session_id: "session-7".into(),
                captured_revision: 42,
                baseline_record_sha256: "ab".repeat(32),
                text: "x".repeat(MAX_CAPTURE_BYTES + 1),
            }
            .complete_fields()
            .is_none()
        );
    }

    #[test]
    fn session_beat_note_leaf_envelope_is_exact_and_bounded() {
        let draft = SessionBeatNoteLeafDraft {
            version: 1,
            session_id: " exact Session ".into(),
            beat_id: " exact beat ".into(),
            captured_revision: 7,
            baseline_record_sha256: "a".repeat(64),
            root: 0,
            children: vec![0],
            baseline: "Accepted private".into(),
            text: "Recovered private".into(),
        };
        let fields = draft.complete_fields().unwrap();
        assert_eq!(
            SessionBeatNoteLeafDraft::parse_complete(&fields),
            Some(draft.clone())
        );
        for wrong in [
            SessionBeatNoteLeafDraft {
                beat_id: "".into(),
                ..draft.clone()
            },
            SessionBeatNoteLeafDraft {
                children: vec![4096],
                ..draft.clone()
            },
            SessionBeatNoteLeafDraft {
                text: "not\na literal".into(),
                ..draft.clone()
            },
            SessionBeatNoteLeafDraft {
                text: "x".repeat(MAX_SESSION_NOTE_CHARS + 1),
                ..draft.clone()
            },
        ] {
            assert!(wrong.complete_fields().is_none());
        }
        let mut mixed = fields.clone();
        mixed.push(("extra".into(), "text".into()));
        assert!(SessionBeatNoteLeafDraft::parse_complete(&mixed).is_none());
        let mut wrong = fields.clone();
        wrong[0].1 = "other".into();
        assert!(SessionBeatNoteLeafDraft::parse_complete(&wrong).is_none());
        let mut record = serde_json::json!({"beats":[{"id":draft.beat_id,"notes":[{"type":"p","children":[{"text":"Accepted private"}]}]}]});
        let path = RecoveryNotePath {
            root: 0,
            children: vec![0],
        };
        assert!(exact_beat_note_baseline(
            &record,
            " exact beat ",
            &path,
            "Accepted private"
        ));
        assert!(!exact_beat_note_baseline(
            &record,
            "exact beat",
            &path,
            "Accepted private"
        ));
        record["beats"][0]["notes"][0]["children"][0]["bold"] = serde_json::json!(true);
        assert!(!exact_beat_note_baseline(
            &record,
            " exact beat ",
            &path,
            "Accepted private"
        ));
        let duplicate = record["beats"][0].clone();
        record["beats"].as_array_mut().unwrap().push(duplicate);
        assert!(!exact_beat_note_baseline(
            &record,
            " exact beat ",
            &path,
            "Accepted private"
        ));
    }

    #[test]
    fn session_beat_title_recovery_is_exact_literal_and_bounded() {
        let recovery = SessionBeatTitleDraft {
            version: 1,
            session_id: "session-7".into(),
            beat_id: "beat-4".into(),
            captured_revision: 42,
            baseline_record_sha256: "cd".repeat(32),
            baseline_title: "Existing title".into(),
            text: "Recovered exact title 🐉".into(),
        };
        let fields = recovery.complete_fields().unwrap();
        assert_eq!(
            SessionBeatTitleDraft::parse_complete(&fields),
            Some(recovery.clone())
        );
        assert_eq!(
            fields[0].0,
            "Session { id: \"session-7\" }: Beat beat-4 title"
        );
        for extra in [
            ("Other Session field".into(), "mixed".into()),
            (
                "Session { id: \"session-7\" }: Beat beat-4 title (composition)".into(),
                "preedit".into(),
            ),
        ] {
            let mut mixed = fields.clone();
            mixed.insert(1, extra);
            assert!(SessionBeatTitleDraft::parse_complete(&mixed).is_none());
        }
        let mut wrong_owner = fields.clone();
        wrong_owner[0].0 = "Session { id: \"other\" }: Beat beat-4 title".into();
        assert!(SessionBeatTitleDraft::parse_complete(&wrong_owner).is_none());
        let mut changed = fields.clone();
        changed[0].1.push('x');
        assert!(SessionBeatTitleDraft::parse_complete(&changed).is_none());
        let mut unknown = fields.clone();
        let mut envelope: serde_json::Value = serde_json::from_str(&unknown[1].1).unwrap();
        envelope["unknown"] = serde_json::json!(true);
        unknown[1].1 = envelope.to_string();
        assert!(SessionBeatTitleDraft::parse_complete(&unknown).is_none());
        let empty = SessionBeatTitleDraft {
            text: String::new(),
            ..recovery.clone()
        };
        let empty_fields = empty.complete_fields().unwrap();
        assert_eq!(
            SessionBeatTitleDraft::parse_complete(&empty_fields),
            Some(empty)
        );
        assert!(
            SessionBeatTitleDraft {
                text: recovery.baseline_title.clone(),
                ..recovery.clone()
            }
            .complete_fields()
            .is_none()
        );
        assert!(
            SessionBeatTitleDraft {
                text: "x".repeat(MAX_SESSION_BEAT_TITLE_CHARS + 1),
                ..recovery
            }
            .complete_fields()
            .is_none()
        );
    }

    #[test]
    fn session_note_leaf_recovery_is_exact_literal_and_rejects_mixed_or_unsafe_fields() {
        let recovery = SessionNoteLeafDraft {
            version: 1,
            campaign_id: None,
            session_id: "session-7".into(),
            section: None,
            captured_revision: 42,
            baseline_record_sha256: "ab".repeat(32),
            root: 0,
            children: vec![0],
            baseline: "Accepted note".into(),
            text: "Recovered literal 🐉".into(),
        };
        let fields = recovery.complete_fields().unwrap();
        assert_eq!(
            SessionNoteLeafDraft::parse_complete(&fields),
            Some(recovery.clone())
        );
        assert_eq!(
            fields[0].0,
            "Session { id: \"session-7\" }: Where we left off note leaf"
        );
        assert_eq!(
            fields[1].1,
            r#"{"version":1,"sessionId":"session-7","capturedRevision":42,"baselineRecordSha256":"abababababababababababababababababababababababababababababababab","root":0,"children":[0],"baseline":"Accepted note","text":"Recovered literal 🐉"}"#
        );
        assert_eq!(fields[1].0, SESSION_NOTE_LABEL);
        assert_eq!(
            recovery.exact_section(),
            Some(SessionNoteSection::WhereLeftOff)
        );
        let mut mixed = fields.clone();
        mixed.insert(
            0,
            (
                "Session { id: \"session-7\" }: Prep note".into(),
                "mixed".into(),
            ),
        );
        assert!(SessionNoteLeafDraft::parse_complete(&mixed).is_none());
        let mut changed = fields.clone();
        changed[0].1.push('!');
        assert!(SessionNoteLeafDraft::parse_complete(&changed).is_none());
        let mut unknown = fields.clone();
        let mut envelope: serde_json::Value = serde_json::from_str(&unknown[1].1).unwrap();
        envelope["nodeJson"] = serde_json::json!({"bold": true});
        unknown[1].1 = envelope.to_string();
        assert!(SessionNoteLeafDraft::parse_complete(&unknown).is_none());
        let multiline = SessionNoteLeafDraft {
            text: "one\ntwo".into(),
            ..recovery.clone()
        };
        assert!(multiline.complete_fields().is_none());
        let changed_baseline = SessionNoteLeafDraft {
            baseline: recovery.text.clone(),
            ..recovery
        };
        assert!(changed_baseline.complete_fields().is_none());
    }

    #[test]
    fn session_note_leaf_v2_requires_explicit_typed_section_and_source_without_v1_fallback() {
        for (section, key) in [
            (SessionNoteSection::WhereLeftOff, "whereLeftOff"),
            (SessionNoteSection::Prep, "prep"),
            (SessionNoteSection::Happened, "happened"),
            (SessionNoteSection::Summary, "summary"),
        ] {
            let recovery = SessionNoteLeafDraft {
                version: 2,
                campaign_id: Some("source-A".into()),
                session_id: "session-7".into(),
                section: Some(section),
                captured_revision: 42,
                baseline_record_sha256: "ab".repeat(32),
                root: 0,
                children: vec![0],
                baseline: "Accepted note".into(),
                text: "Recovered literal 🐉".into(),
            };
            let fields = recovery.complete_fields().unwrap();
            assert_eq!(fields[1].0, SESSION_NOTE_LABEL_V2);
            assert!(fields[1].1.contains(&format!(r#""section":"{key}""#)));
            assert_eq!(
                SessionNoteLeafDraft::parse_complete(&fields),
                Some(recovery.clone())
            );
            for invalid in [
                SessionNoteLeafDraft {
                    section: None,
                    ..recovery.clone()
                },
                SessionNoteLeafDraft {
                    campaign_id: None,
                    ..recovery.clone()
                },
                SessionNoteLeafDraft {
                    version: 1,
                    ..recovery.clone()
                },
                SessionNoteLeafDraft {
                    version: 3,
                    ..recovery.clone()
                },
            ] {
                assert!(invalid.complete_fields().is_none());
                let mut altered = fields.clone();
                altered[1].1 = serde_json::to_string(&invalid).unwrap();
                assert!(SessionNoteLeafDraft::parse_complete(&altered).is_none());
            }
            let mut unknown = fields.clone();
            unknown[1].1 = unknown[1].1.replace(
                &format!(r#""section":"{key}""#),
                r#""section":"notASection""#,
            );
            assert!(SessionNoteLeafDraft::parse_complete(&unknown).is_none());
            let mut null_section = fields.clone();
            null_section[1].1 = null_section[1]
                .1
                .replace(&format!(r#""section":"{key}""#), r#""section":null"#);
            assert!(SessionNoteLeafDraft::parse_complete(&null_section).is_none());
            let mut duplicate = fields.clone();
            duplicate[1].1 = duplicate[1].1.replace(
                &format!(r#""section":"{key}""#),
                &format!(r#""section":"{key}","section":"{key}""#),
            );
            assert!(SessionNoteLeafDraft::parse_complete(&duplicate).is_none());
            let mut mismatched_label = fields.clone();
            mismatched_label[1].0 = SESSION_NOTE_LABEL.into();
            assert!(SessionNoteLeafDraft::parse_complete(&mismatched_label).is_none());
            let mut mismatched_visible = fields.clone();
            mismatched_visible[0].0.push('!');
            assert!(SessionNoteLeafDraft::parse_complete(&mismatched_visible).is_none());
        }
    }

    #[test]
    fn session_place_note_recovery_is_exact_bounded_and_presence_strict() {
        let recovery = SessionPlaceNoteDraft {
            version: 1,
            campaign_id: "campaign-3".into(),
            session_id: "session-7".into(),
            visit_id: "visit-9".into(),
            captured_revision: 42,
            baseline_record_sha256: "cd".repeat(32),
            baseline: "Accepted visit note".into(),
            text: "Recovered private visit note 🐉".into(),
        };
        let fields = recovery.complete_fields().unwrap();
        assert_eq!(
            SessionPlaceNoteDraft::parse_complete(&fields),
            Some(recovery.clone())
        );
        assert_eq!(
            fields[0].0,
            "Session { id: \"session-7\" }: Existing visit note"
        );
        let mut mixed = fields.clone();
        mixed.insert(
            0,
            (
                "Session { id: \"session-7\" }: Other field".into(),
                "x".into(),
            ),
        );
        assert!(SessionPlaceNoteDraft::parse_complete(&mixed).is_none());
        let mut changed = fields.clone();
        changed[0].1.push('!');
        assert!(SessionPlaceNoteDraft::parse_complete(&changed).is_none());
        let mut unknown = fields.clone();
        let mut envelope: serde_json::Value = serde_json::from_str(&unknown[1].1).unwrap();
        envelope["unknown"] = serde_json::json!(true);
        unknown[1].1 = envelope.to_string();
        assert!(SessionPlaceNoteDraft::parse_complete(&unknown).is_none());
        assert!(
            SessionPlaceNoteDraft {
                text: "x".repeat(4097),
                ..recovery.clone()
            }
            .complete_fields()
            .is_none()
        );
        assert!(
            SessionPlaceNoteDraft {
                text: recovery.baseline.clone(),
                ..recovery
            }
            .complete_fields()
            .is_none()
        );
    }

    #[test]
    fn thread_note_leaf_recovery_requires_exact_section_order_and_literal_content() {
        let recovery = ThreadNoteLeafDraft {
            version: 1,
            thread_id: "thread-1".into(),
            captured_revision: 7,
            baseline_record_sha256: "ab".repeat(32),
            section: ThreadNoteSection::Current,
            root: 0,
            children: vec![0],
            baseline: "Accepted clue".into(),
            text: "Recovered private 🐉".into(),
        };
        let fields = recovery.complete_fields().unwrap();
        assert_eq!(
            ThreadNoteLeafDraft::parse_complete(&fields),
            Some(recovery.clone())
        );
        assert_eq!(
            fields[0].0,
            "Thread { id: \"thread-1\" }: Where things stand note leaf"
        );
        let mut changed = fields.clone();
        changed[1].1 = fields[1].1.replace("currentSituation", "gmPossibilities");
        assert!(ThreadNoteLeafDraft::parse_complete(&changed).is_none());
        changed[0].0 = fields[0]
            .0
            .replace("Where things stand", "GM possibilities");
        assert_eq!(
            ThreadNoteLeafDraft::parse_complete(&changed)
                .unwrap()
                .section,
            ThreadNoteSection::Possibilities
        );
        changed[1].1 = fields[1].1.replace("currentSituation", "unknownSection");
        assert!(ThreadNoteLeafDraft::parse_complete(&changed).is_none());
        let mut mixed = fields.clone();
        mixed.push(("Other input".into(), "Unrelated".into()));
        assert!(ThreadNoteLeafDraft::parse_complete(&mixed).is_none());
        let mut changed = fields.clone();
        changed[1].1.insert(1, ' ');
        assert!(ThreadNoteLeafDraft::parse_complete(&changed).is_none());
        let mut changed = fields.clone();
        changed[1].1.insert_str(1, "\"unknown\":true,");
        assert!(ThreadNoteLeafDraft::parse_complete(&changed).is_none());
        assert!(
            ThreadNoteLeafDraft {
                text: "two\nlines".into(),
                ..recovery.clone()
            }
            .complete_fields()
            .is_none()
        );
        assert!(
            ThreadNoteLeafDraft {
                children: vec![],
                ..recovery.clone()
            }
            .complete_fields()
            .is_none()
        );
        assert!(
            ThreadNoteLeafDraft {
                text: recovery.baseline.clone(),
                ..recovery
            }
            .complete_fields()
            .is_none()
        );
    }

    #[test]
    fn npc_note_leaf_recovery_is_exact_private_literal_and_rejects_mixed_or_unknown_fields() {
        let recovery = NpcNoteLeafDraft {
            version: 1,
            npc_id: "npc-1".into(),
            captured_revision: 7,
            baseline_record_sha256: "ab".repeat(32),
            root: 0,
            children: vec![0],
            baseline: "Accepted private note".into(),
            text: "Recovered GM clue 🐉".into(),
        };
        let fields = recovery.complete_fields().unwrap();
        assert_eq!(
            NpcNoteLeafDraft::parse_complete(&fields),
            Some(recovery.clone())
        );
        assert_eq!(fields[0].0, "Npc { id: \"npc-1\" }: NPC private note leaf");
        let mut mixed = fields.clone();
        mixed.insert(
            0,
            (
                "Npc { id: \"npc-1\" }: NPC name".into(),
                "Other input".into(),
            ),
        );
        assert!(NpcNoteLeafDraft::parse_complete(&mixed).is_none());
        let mut changed = fields.clone();
        changed[0].1.push('!');
        assert!(NpcNoteLeafDraft::parse_complete(&changed).is_none());
        let mut unknown = fields.clone();
        let mut envelope: serde_json::Value = serde_json::from_str(&unknown[1].1).unwrap();
        envelope["privateDocument"] = serde_json::json!([{"type":"img"}]);
        unknown[1].1 = envelope.to_string();
        assert!(NpcNoteLeafDraft::parse_complete(&unknown).is_none());
        assert!(
            NpcNoteLeafDraft {
                text: "two\nlines".into(),
                ..recovery.clone()
            }
            .complete_fields()
            .is_none()
        );
        assert!(
            NpcNoteLeafDraft {
                baseline: recovery.text.clone(),
                ..recovery
            }
            .complete_fields()
            .is_none()
        );
    }

    #[test]
    fn session_capture_offer_binds_revision_owner_generation_and_digest() {
        let offer = SessionCaptureRecoveryOffer {
            campaign_id: "detached-campaign".into(),
            session_id: "session-7".into(),
            revision: 42,
            generation: 9,
            fields_digest: [7; 32],
        };
        for stale in [
            SessionCaptureRecoveryOffer {
                revision: 41,
                ..offer.clone()
            },
            SessionCaptureRecoveryOffer {
                session_id: "other-session".into(),
                ..offer.clone()
            },
            SessionCaptureRecoveryOffer {
                generation: 10,
                ..offer.clone()
            },
            SessionCaptureRecoveryOffer {
                fields_digest: [8; 32],
                ..offer.clone()
            },
        ] {
            assert_ne!(offer, stale);
        }
    }

    fn example() -> NpcTextDraft {
        NpcTextDraft {
            version: 1,
            npc_id: "literal id".into(),
            baseline_name: "Accepted".into(),
            baseline_description: "Existing".into(),
            name_input: Some("  New  ".into()),
            description_input: Some("Line 1\nLine 2".into()),
        }
    }

    #[test]
    fn typed_recovery_requires_exact_complete_canonical_array() {
        let draft = example();
        let fields = draft.complete_fields().unwrap();
        assert_eq!(NpcTextDraft::parse_complete(&fields), Some(draft));
        let mut reordered = fields.clone();
        reordered.swap(0, 1);
        let mut duplicate = fields.clone();
        duplicate[0] = duplicate[1].clone();
        let mut unknown = fields.clone();
        unknown[2].1.pop();
        unknown[2].1.push_str(",\"unknown\":true}");
        let mut absent = fields.clone();
        absent[2].1 = absent[2].1.replace(",\"nameInput\":\"  New  \"", "");
        let mut altered = fields.clone();
        altered[0].1 = "different local text".into();
        for malformed in [
            reordered,
            duplicate,
            unknown,
            absent,
            altered,
            fields[1..].to_vec(),
        ] {
            assert!(NpcTextDraft::parse_complete(&malformed).is_none());
        }
    }

    #[test]
    fn typed_recovery_rejects_excessive_fields_and_serialized_budget() {
        let mut draft = example();
        draft.description_input = Some("x".repeat(MAX_DESCRIPTION_BYTES + 1));
        assert!(draft.complete_fields().is_none());
        draft.description_input = Some("\0".repeat(MAX_DESCRIPTION_BYTES));
        draft.baseline_description = "\x01".repeat(MAX_DESCRIPTION_BYTES);
        assert!(draft.valid());
        assert!(
            draft.complete_fields().is_none(),
            "JSON escaping exceeds private budget"
        );
        draft = example();
        draft.name_input = Some("x".repeat(MAX_NAME_CHARS + 1));
        assert!(draft.complete_fields().is_none());
    }

    #[test]
    fn dossier_recovery_requires_canonical_complete_fields_with_closed_kind_and_parent() {
        let recovery: DossierRecovery = serde_json::from_value(serde_json::json!({
            "version":1,"kind":"location","id":"harbor",
            "fields":[
                {"field":"name","baseline":"Harbor","input":"New"},
                {"field":"gmNotes","baseline":"Private","input":"PRIVATE new"}
            ],
            "parent":{"baseline":null,"input":"city"}
        }))
        .unwrap();
        let fields = complete_dossier_fields(&recovery).unwrap();
        assert_eq!(parse_complete_dossier(&fields), Some(recovery));
        let mut duplicate = fields.clone();
        duplicate[0] = duplicate[1].clone();
        let mut reordered = fields.clone();
        reordered.swap(0, 1);
        let mut changed = fields.clone();
        changed[1].1 = "mismatch".into();
        let mut unknown = fields.clone();
        unknown[3].1 = unknown[3].1.replace("\"gmNotes\"", "\"arbitrary\"");
        let mut missing_parent = fields.clone();
        missing_parent[3].1 = missing_parent[3].1.replace("\"baseline\":null,", "");
        for malformed in [
            duplicate,
            reordered,
            changed,
            unknown,
            missing_parent,
            fields[1..].to_vec(),
        ] {
            assert!(parse_complete_dossier(&malformed).is_none());
        }
    }

    #[test]
    fn item_recovery_requires_exact_closed_typed_review_and_presence() {
        let recovery: ItemRecovery = serde_json::from_value(serde_json::json!({
            "version":1,"id":"item","metadata":[{"field":"name","baseline":"Old","input":"New"}],
            "properties":[
                {"id":"missing","label":"Missing text","definitionSha256":"0".repeat(64),
                 "accepted":{"presence":"missing"},"buffer":{"kind":"text","set":true,"input":""}},
                {"id":"choice","label":"Choice","definitionSha256":"1".repeat(64),
                 "accepted":{"presence":"present","value":null},"buffer":{"kind":"choice","set":true,"optionId":"opt"}}
            ]
        })).unwrap();
        let fields = complete_item_fields(&recovery).unwrap();
        assert_eq!(parse_complete_item(&fields), Some(recovery));
        let mut reordered = fields.clone();
        reordered.swap(0, 1);
        let mut changed = fields.clone();
        changed[1].1 = "forged value".into();
        let mut missing_option = fields.clone();
        missing_option[3].1 = missing_option[3].1.replace(",\"optionId\":\"opt\"", "");
        let mut unknown_value = fields.clone();
        unknown_value[3].1 = unknown_value[3]
            .1
            .replace("\"presence\":\"missing\"", "\"presence\":\"unknown\"");
        for invalid in [
            reordered,
            changed,
            missing_option,
            unknown_value,
            fields[..3].to_vec(),
        ] {
            assert!(parse_complete_item(&invalid).is_none());
        }
        assert!(bounded_private_fields(vec![("x".into(), "y".into()); 513]).is_none());
    }
}
