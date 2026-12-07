//! Explicit, separate item/story-thread public text. Never derive a public
//! label, reminder, image, link, or description from the private dossier.
use super::{record_connections::RecordKind, Campaign};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

const MAX_TITLE_BYTES: usize = 512;
const MAX_DESCRIPTION_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(super) enum Kind {
    Item,
    Thread,
}
impl Kind {
    pub(super) fn record_kind(self) -> RecordKind {
        match self {
            Self::Item => RecordKind::Item,
            Self::Thread => RecordKind::Thread,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Target {
    pub(super) kind: Kind,
    pub(super) id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct CardText {
    title: String,
    description: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct PublicCard {
    pub(super) title: String,
    pub(super) description: String,
    pub(super) revealed: bool,
}

impl PublicCard {
    pub(super) fn configure(text: CardText, previous: Option<&Self>) -> Result<Self, String> {
        validate_text(&text.title, &text.description)?;
        Ok(Self {
            title: text.title,
            description: text.description,
            // Replacing explicitly authored text keeps an already granted
            // reveal; creating a new card never reveals it.
            revealed: previous.is_some_and(|card| card.revealed),
        })
    }
    fn validate(&self) -> Result<(), String> {
        validate_text(&self.title, &self.description)
    }
}

pub(super) fn validate_text(title: &str, description: &str) -> Result<(), String> {
    if title.trim().is_empty()
        || title.len() > MAX_TITLE_BYTES
        || title
            .chars()
            .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
    {
        return Err(
            "Public card title must be nonempty single-line text up to 512 UTF-8 bytes.".into(),
        );
    }
    if description.len() > MAX_DESCRIPTION_BYTES {
        return Err("Public card description exceeds 64 KiB UTF-8.".into());
    }
    if description
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err("Public card description contains unsupported control characters.".into());
    }
    Ok(())
}

pub(super) fn validate_campaign(campaign: &Campaign) -> Result<(), String> {
    for card in campaign
        .items
        .iter()
        .filter_map(|record| record.public_card.as_ref())
        .chain(
            campaign
                .threads
                .iter()
                .filter_map(|record| record.public_card.as_ref()),
        )
    {
        card.validate()?;
    }
    Ok(())
}

/// Distinguish an existing unconfigured record from an unavailable identity.
pub(super) fn get<'a>(
    campaign: &'a Campaign,
    kind: Kind,
    id: &str,
) -> Option<&'a Option<PublicCard>> {
    match kind {
        Kind::Item => campaign
            .items
            .iter()
            .find(|record| record.id == id)
            .map(|record| &record.public_card),
        Kind::Thread => campaign
            .threads
            .iter()
            .find(|record| record.id == id)
            .map(|record| &record.public_card),
    }
}

/// Saved-only exposure must pass both the independent reveal permission and
/// record lifecycle. Hidden/unconfigured cards are never a fallback.
pub(super) fn revealed<'a>(campaign: &'a Campaign, kind: Kind, id: &str) -> Option<&'a PublicCard> {
    if campaign
        .record_lifecycle
        .is_archived(kind.record_kind(), id)
    {
        return None;
    }
    get(campaign, kind, id)?
        .as_ref()
        .filter(|card| card.revealed)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn configuration_is_private_by_default_and_preserves_only_existing_permission() {
        let text = CardText {
            title: "Public".into(),
            description: "Explicit text".into(),
        };
        let hidden = PublicCard::configure(text.clone(), None).unwrap();
        assert!(!hidden.revealed);
        let mut revealed = hidden.clone();
        revealed.revealed = true;
        assert!(
            PublicCard::configure(text, Some(&revealed))
                .unwrap()
                .revealed
        );
        assert!(validate_text("", "text").is_err());
        assert!(validate_text("New\nline", "text").is_err());
        assert!(validate_text(&"é".repeat(257), "").is_err());
        assert!(validate_text("Title", &"a".repeat(MAX_DESCRIPTION_BYTES + 1)).is_err());
        assert!(validate_text("Title", "Line 1\n\tLine 2").is_ok());
    }
}
