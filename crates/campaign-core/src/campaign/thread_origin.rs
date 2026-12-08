//! Explicit GM-only historical provenance for a story thread. A beat identity
//! is always qualified by its owning session, never by title or beat ID alone.
//! This is distinct from the authored prose origin and session-owned links.
use super::{record_connections::RecordKind, Campaign, StoryThread};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{self, Write};

const MAX_TITLE_BYTES: usize = 512;
const MAX_RESPONSE_BYTES: usize = 1024 * 1024;
const RESPONSE_RESERVE: usize = 512;

struct ResponseBudget(usize);
impl Write for ResponseBudget {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0 = self.0.checked_sub(bytes.len()).ok_or_else(|| {
            io::Error::other("Exact thread origin identity exceeds the response byte budget.")
        })?;
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct OriginInspection<'a> {
    revision: u64,
    thread_id: &'a str,
    origin_ref: Option<&'a ThreadOriginRef>,
    resolved: Option<ResolvedOrigin<'a>>,
}

/// Bound even repeated exact legacy IDs before allocating the output value.
pub(super) fn inspect(
    campaign: &Campaign,
    thread: &StoryThread,
    revision: u64,
) -> Result<Value, String> {
    let origin_ref = thread.origin_ref.as_ref();
    let inspection = OriginInspection {
        revision,
        thread_id: &thread.id,
        origin_ref,
        resolved: origin_ref.map(|origin| origin.resolve(campaign)),
    };
    serde_json::to_writer(
        &mut ResponseBudget(MAX_RESPONSE_BYTES - RESPONSE_RESERVE),
        &inspection,
    )
    .map_err(|error| error.to_string())?;
    serde_json::to_value(inspection).map_err(|error| error.to_string())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(super) enum ThreadOriginRef {
    Session { session_id: String },
    Beat { session_id: String, beat_id: String },
}

#[derive(Debug)]
pub(super) enum OriginError {
    Validation(String),
    NotFound(String),
    Archived(String),
}

impl OriginError {
    pub(super) fn code(&self) -> &'static str {
        match self {
            Self::Validation(_) => "validation",
            Self::NotFound(_) => "not_found",
            Self::Archived(_) => "archived_record",
        }
    }

    pub(super) fn message(self) -> String {
        match self {
            Self::Validation(message) | Self::NotFound(message) | Self::Archived(message) => {
                message
            }
        }
    }
}

#[derive(Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ResolvedOrigin<'a> {
    session_id: &'a str,
    session_title: Option<&'a str>,
    session_title_truncated: bool,
    session_available: bool,
    session_archived: bool,
    beat_id: Option<&'a str>,
    beat_title: Option<&'a str>,
    beat_title_truncated: bool,
    beat_available: Option<bool>,
}

fn title_summary(title: Option<&str>) -> (Option<&str>, bool) {
    let Some(title) = title else {
        return (None, false);
    };
    let mut end = title.len().min(MAX_TITLE_BYTES);
    while !title.is_char_boundary(end) {
        end -= 1;
    }
    (Some(&title[..end]), end != title.len())
}

impl ThreadOriginRef {
    pub(super) fn session_id(&self) -> &str {
        match self {
            Self::Session { session_id } | Self::Beat { session_id, .. } => session_id,
        }
    }

    pub(super) fn beat_id(&self) -> Option<&str> {
        match self {
            Self::Session { .. } => None,
            Self::Beat { beat_id, .. } => Some(beat_id),
        }
    }

    /// Stored references may be historical or unavailable, but identity
    /// shape remains strict. Never trim an accepted ID into a different one.
    pub(super) fn validate(&self) -> Result<(), String> {
        if self.session_id().trim().is_empty() {
            return Err("Thread origin requires a nonempty session ID.".into());
        }
        if self.beat_id().is_some_and(|id| id.trim().is_empty()) {
            return Err("Thread origin requires a nonempty beat ID.".into());
        }
        Ok(())
    }

    /// A newly authored link must resolve to an active session and exact beat.
    /// An unchanged historical link is not subject to this authoring gate.
    pub(super) fn ensure_active(&self, campaign: &Campaign) -> Result<(), OriginError> {
        self.validate().map_err(OriginError::Validation)?;
        let session = campaign
            .sessions
            .iter()
            .find(|session| session.id == self.session_id())
            .ok_or_else(|| OriginError::NotFound("Thread origin session not found.".into()))?;
        campaign
            .record_lifecycle
            .require_active(RecordKind::Session, &session.id)
            .map_err(OriginError::Archived)?;
        if let Some(beat_id) = self.beat_id() {
            if !session.beats.iter().any(|beat| beat.id == beat_id) {
                return Err(OriginError::NotFound(
                    "Thread origin beat not found in this session.".into(),
                ));
            }
        }
        Ok(())
    }

    /// Resolve live display context without altering historical provenance.
    /// A missing session cannot resolve a namesake beat in another session.
    pub(super) fn resolve<'a>(&'a self, campaign: &'a Campaign) -> ResolvedOrigin<'a> {
        let session_id = self.session_id();
        let beat_id = self.beat_id();
        let session = campaign
            .sessions
            .iter()
            .find(|session| session.id == session_id);
        let beat = session.and_then(|session| {
            beat_id.and_then(|id| session.beats.iter().find(|beat| beat.id == id))
        });
        let (session_title, session_title_truncated) =
            title_summary(session.map(|session| session.title.as_str()));
        let (beat_title, beat_title_truncated) =
            title_summary(beat.map(|beat| beat.title.as_str()));
        ResolvedOrigin {
            session_id,
            session_title,
            session_title_truncated,
            session_available: session.is_some(),
            session_archived: session.is_some()
                && campaign
                    .record_lifecycle
                    .is_archived(RecordKind::Session, session_id),
            beat_id,
            beat_title,
            beat_title_truncated,
            beat_available: beat_id.map(|_| beat.is_some()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fixture() -> Campaign {
        serde_json::from_value(json!({
            "format":"ttrpg-campaign","schemaVersion":1,"id":"fixture","name":"Fixture",
            "createdAt":"2026-01-01","updatedAt":"2026-01-01","npcs":[],
            "workspace":null,"section":null,"sidebar":{"width":256,"open":true},
            "sessions":[
                {"id":"first","title":"First","number":1,"beats":[{"id":"same","title":"First beat","status":"planned"}]},
                {"id":"second","title":"Second","number":2,"beats":[{"id":"same","title":"Second beat","status":"planned"}]}
            ]
        })).unwrap()
    }

    #[test]
    fn exact_composite_historical_resolution() {
        let mut campaign = fixture();
        let origin = ThreadOriginRef::Beat {
            session_id: "first".into(),
            beat_id: "same".into(),
        };
        origin.ensure_active(&campaign).unwrap();
        assert_eq!(origin.resolve(&campaign).beat_title, Some("First beat"));
        campaign.sessions[0].beats.clear();
        let resolved = origin.resolve(&campaign);
        assert_eq!(resolved.session_title, Some("First"));
        assert_eq!(resolved.beat_available, Some(false));
        assert!(origin.ensure_active(&campaign).is_err());
        campaign.sessions.remove(0);
        let resolved = origin.resolve(&campaign);
        assert!(!resolved.session_available);
        assert_eq!(resolved.beat_available, Some(false));
        assert_eq!(resolved.beat_title, None);
        assert!(origin.validate().is_ok());
    }

    #[test]
    fn inspection_bounds_titles_and_never_truncates_exact_identity() {
        let mut campaign = fixture();
        campaign.sessions[0].title = "é".repeat(300);
        campaign.sessions[0].beats[0].title = "あ".repeat(200);
        let mut thread: StoryThread = serde_json::from_value(json!({
            "id":"thread","title":"Provenance","status":"idea","playerReminder":"",
            "origin":"","sourceLabel":"","currentSituation":[],"gmPossibilities":[],
            "people":[],"locations":[],"factions":[],
            "originRef":{"kind":"beat","sessionId":"first","beatId":"same"}
        }))
        .unwrap();
        let result = inspect(&campaign, &thread, 42).unwrap();
        assert_eq!(result["revision"], 42);
        assert_eq!(
            result["resolved"]["sessionTitle"].as_str().unwrap().len(),
            512
        );
        assert_eq!(result["resolved"]["beatTitle"].as_str().unwrap().len(), 510);
        assert_eq!(result["resolved"]["sessionTitleTruncated"], true);
        assert_eq!(result["resolved"]["beatTitleTruncated"], true);
        assert_eq!(result["originRef"]["sessionId"], "first");
        thread.origin_ref = Some(ThreadOriginRef::Session {
            session_id: "x".repeat(MAX_RESPONSE_BYTES),
        });
        assert!(inspect(&campaign, &thread, 42)
            .unwrap_err()
            .contains("response byte budget"));
    }

    #[test]
    fn archive_and_strict_shape() {
        let mut campaign = fixture();
        let origin = ThreadOriginRef::Session {
            session_id: "first".into(),
        };
        let mut lifecycle = campaign.record_lifecycle.clone();
        lifecycle
            .set(
                &campaign,
                &super::super::record_lifecycle::RecordIdentity {
                    kind: RecordKind::Session,
                    id: "first".into(),
                },
                super::super::record_lifecycle::RecordStatus::Archived,
            )
            .unwrap();
        campaign.record_lifecycle = lifecycle;
        assert_eq!(
            origin.ensure_active(&campaign).unwrap_err().code(),
            "archived_record"
        );
        assert!(origin.resolve(&campaign).session_archived);
        assert_eq!(origin.resolve(&campaign).beat_available, None);
        for malformed in [
            json!({"kind":"session","sessionId":"first","beatId":"same"}),
            json!({"kind":"beat","sessionId":"first"}),
            json!({"kind":"pin","sessionId":"first","beatId":"same"}),
        ] {
            assert!(serde_json::from_value::<ThreadOriginRef>(malformed).is_err());
        }
        let malformed: ThreadOriginRef =
            serde_json::from_value(json!({"kind":"beat","sessionId":"first","beatId":" "}))
                .unwrap();
        assert_eq!(
            malformed.ensure_active(&campaign).unwrap_err().code(),
            "validation"
        );
    }
}
