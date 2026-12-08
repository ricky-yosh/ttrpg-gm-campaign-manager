//! Isolated GM-only Scene cue authoring draft. Local UI never reads a file,
//! decodes a raster, writes a package or publishes output. Worker integration
//! must call the bounded file-picker read and asset.prepareImage, then
//! PreparedImage::verify; only a separate explicit Apply emits a mutation.

use base64::{Engine, engine::general_purpose::STANDARD};
use rune::{El, InputBudget, TextEdit, col, color::hex, row, text, text_input};
use rune_kit::{Button, ButtonVariant, Kit};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    sync::atomic::{AtomicU64, Ordering},
};

const MAX_TEXT: usize = 512;
const MAX_SCENES: usize = 256;
const MAX_PATH_BYTES: usize = 32_768;
const MAX_URL: usize = 4 * (10 * 1024 * 1024_usize).div_ceil(3) + 64;
const HEADER: &str = "data:image/webp;base64,";
static EPOCH: AtomicU64 = AtomicU64::new(1);
fn epoch() -> u64 {
    EPOCH.fetch_add(1, Ordering::Relaxed)
}
fn valid_text(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= MAX_TEXT
}
fn dimensions(w: u32, h: u32) -> bool {
    w > 0 && h > 0 && w <= 16_383 && h <= 16_383 && u64::from(w) * u64::from(h) <= 40_000_000
}
fn managed_hash(url: &str) -> Option<&str> {
    let hash = url.strip_prefix("assets/")?.strip_suffix(".webp")?;
    (hash.len() == 64
        && hash
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
    .then_some(hash)
}
fn valid_url(url: &str) -> bool {
    url.len() <= MAX_URL
        && ((url.starts_with(HEADER) && url.len() > HEADER.len()) || managed_hash(url).is_some())
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Summary {
    pub id: String,
    pub gm_name: String,
    #[serde(deserialize_with = "Option::<String>::deserialize")]
    pub public_title: Option<String>,
    pub width: u32,
    pub height: u32,
}
impl Summary {
    fn valid(&self) -> bool {
        !self.id.is_empty()
            && self.id.len() <= MAX_TEXT
            && valid_text(&self.gm_name)
            && self.public_title.as_ref().is_none_or(|t| valid_text(t))
            && dimensions(self.width, self.height)
    }
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Directory {
    pub revision: u64,
    pub scenes: Vec<Summary>,
}
impl Directory {
    pub(crate) fn validate(&self, expected_revision: u64) -> Result<(), String> {
        let mut ids = HashSet::new();
        if self.revision != expected_revision
            || self.scenes.len() > MAX_SCENES
            || !self.scenes.iter().all(|s| s.valid() && ids.insert(&s.id))
        {
            return Err("Invalid or stale Scene library response.".into());
        }
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ImageNode {
    #[serde(rename = "type")]
    kind: ImageKind,
    pub url: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
enum ImageKind {
    #[serde(rename = "img")]
    Img,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Record {
    pub id: String,
    pub gm_name: String,
    #[serde(deserialize_with = "Option::<String>::deserialize")]
    pub public_title: Option<String>,
    pub image: ImageNode,
    pub width: u32,
    pub height: u32,
}
impl Record {
    fn valid(&self) -> bool {
        Summary {
            id: self.id.clone(),
            gm_name: self.gm_name.clone(),
            public_title: self.public_title.clone(),
            width: self.width,
            height: self.height,
        }
        .valid()
            && valid_url(&self.image.url)
    }
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Response {
    pub revision: u64,
    pub scene: Record,
}

/// Worker-produced proof of clean still WebP with matching actual dimensions.
/// No direct arbitrary data URL turn into a replacement draft.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PreparedImage {
    url: String,
    width: u32,
    height: u32,
    hash: String,
}
impl PreparedImage {
    pub(crate) fn from_job(image: crate::image_jobs::Prepared) -> Result<Self, String> {
        let (url, width, height, hash) = image.into_scene_parts()?;
        Ok(Self {
            url,
            width,
            height,
            hash,
        })
    }
    /// Worker only. Validate exactly the core prepareImage response, without
    /// conversion or ancillary stripping; WebP with metadata is rejected.
    pub(crate) fn verify(url: String, width: u32, height: u32) -> Result<Self, String> {
        if !dimensions(width, height) || url.len() > MAX_URL {
            return Err("Invalid prepared Scene dimensions or size.".into());
        }
        let encoded = url
            .strip_prefix(HEADER)
            .ok_or("Scene image must be an explicit prepared still WebP.")?;
        let prepared = campaign_media::validate_prepared_scene_base64(encoded)?;
        if prepared.data_url != url || (prepared.width, prepared.height) != (width, height) {
            return Err("Prepared Scene bytes or dimensions do not match.".into());
        }
        let bytes = STANDARD.decode(encoded).map_err(|e| e.to_string())?;
        Ok(Self {
            url,
            width,
            height,
            hash: format!("{:x}", Sha256::digest(&bytes)),
        })
    }
}
/// An accepted record validated on the worker. Managed references are
/// retained verbatim and never resolved on the UI thread; the core verifies
/// their hash/raster on update. Inline accepted content is independently
/// checked before mounting, as is any changed inline acknowledgement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Accepted {
    record: Record,
    hash: String,
}
impl Accepted {
    pub(crate) fn verify(record: Record) -> Result<Self, String> {
        if !record.valid() {
            return Err("Invalid accepted Scene record.".into());
        }
        let hash = if let Some(hash) = managed_hash(&record.image.url) {
            hash.to_owned()
        } else {
            PreparedImage::verify(record.image.url.clone(), record.width, record.height)?.hash
        };
        Ok(Self { record, hash })
    }
    pub(crate) fn record(&self) -> &Record {
        &self.record
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Guard {
    pub campaign_id: String,
    pub expected_revision: u64,
    pub draft_epoch: u64,
    pub scene_id: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PrepareTicket {
    pub guard: Guard,
    pub request: u64,
    pub path: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Params {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scene_id: Option<String>,
    pub gm_name: String,
    pub public_title: Option<String>,
    pub image_url: String,
    pub expected_revision: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Submission {
    pub guard: Guard,
    pub params: Params,
    width: u32,
    height: u32,
    hash: String,
    original: Option<Record>,
    path: String,
}
impl Submission {
    pub(crate) fn method(&self) -> &'static str {
        if self.params.scene_id.is_some() {
            "scene.update"
        } else {
            "scene.create"
        }
    }
    /// Worker-only exact ack validation. All existing identities (including
    /// archived records) must be provided by the authoritative registry on create.
    pub(crate) fn verify_ack(
        &self,
        campaign_id: &str,
        response: Response,
        all_existing_ids: &[String],
    ) -> Result<VerifiedAck, String> {
        let accepted = Accepted::verify(response.scene)?;
        let r = accepted.record();
        let valid_id = match &self.params.scene_id {
            Some(id) => &r.id == id,
            None => !all_existing_ids.iter().any(|id| id == &r.id),
        };
        let equivalent_url = r.image.url==self.params.image_url ||
            // Core hydrates an existing managed reference to its exact inline
            // bytes during update. Never accept a different hash or arbitrary
            // newly substituted managed reference from the host.
            (managed_hash(&self.params.image_url).is_some()&&r.image.url.starts_with(HEADER)&&accepted.hash==self.hash);
        let changed = self.original.as_ref() != Some(r);
        let expected = if changed {
            self.guard.expected_revision.checked_add(1)
        } else {
            Some(self.guard.expected_revision)
        };
        if campaign_id != self.guard.campaign_id
            || expected != Some(response.revision)
            || !valid_id
            || r.gm_name != self.params.gm_name
            || r.public_title != self.params.public_title
            || (r.width, r.height) != (self.width, self.height)
            || !equivalent_url
            || accepted.hash != self.hash
        {
            return Err("Scene acknowledgement differs from the submitted draft; reconcile rather than retry.".into());
        }
        Ok(VerifiedAck {
            submission: self.clone(),
            revision: response.revision,
            accepted,
        })
    }
}
#[derive(Clone, Debug)]
pub(crate) struct VerifiedAck {
    submission: Submission,
    pub revision: u64,
    pub accepted: Accepted,
}

struct Draft {
    guard: Guard,
    accepted: Option<Accepted>,
    name: TextEdit,
    title: TextEdit,
    path: TextEdit,
    prepared: Option<(String, PreparedImage)>,
    pending: Option<PrepareTicket>,
}
#[derive(Default)]
pub(crate) struct Editor {
    draft: Option<Draft>,
    stale: TextEdit,
}
impl Editor {
    pub(crate) fn begin(
        &mut self,
        campaign_id: &str,
        revision: u64,
        accepted: Option<Accepted>,
    ) -> Result<(), String> {
        if self.draft.is_some() {
            return Err("Apply or discard the existing Scene draft first.".into());
        }
        if campaign_id.is_empty() {
            return Err("No active campaign.".into());
        }
        let guard = Guard {
            campaign_id: campaign_id.into(),
            expected_revision: revision,
            draft_epoch: epoch(),
            scene_id: accepted.as_ref().map(|a| a.record.id.clone()),
        };
        let name = accepted
            .as_ref()
            .map(|a| a.record.gm_name.as_str())
            .unwrap_or("");
        let title = accepted
            .as_ref()
            .and_then(|a| a.record.public_title.as_deref())
            .unwrap_or("");
        let name = TextEdit::new(name).with_input_budget(InputBudget::chars(MAX_TEXT));
        let title = TextEdit::new(title).with_input_budget(InputBudget::chars(MAX_TEXT));
        self.draft = Some(Draft {
            guard,
            accepted,
            name,
            title,
            path: TextEdit::new("").with_input_budget(InputBudget::chars(MAX_PATH_BYTES)),
            prepared: None,
            pending: None,
        });
        Ok(())
    }
    pub(crate) fn guard(&self) -> Option<&Guard> {
        self.draft.as_ref().map(|d| &d.guard)
    }
    pub(crate) fn draft_fingerprint(&self) -> Option<(&Guard, &str, &str, &str)> {
        self.draft.as_ref().map(|d| {
            (
                &d.guard,
                d.name.text.as_str(),
                d.title.text.as_str(),
                d.path.text.as_str(),
            )
        })
    }
    pub(crate) fn is_dirty(&self) -> bool {
        self.draft.as_ref().is_some_and(|d| {
            d.pending.is_some()
                || d.prepared.is_some()
                || !d.path.text.is_empty()
                || d.accepted.as_ref().is_none_or(|a| {
                    a.record.gm_name != d.name.text
                        || a.record.public_title.as_deref().unwrap_or("") != d.title.text
                })
        })
    }
    pub(crate) fn close_clean(&mut self) -> Result<(), String> {
        if self.is_dirty() {
            return Err("Apply or discard Scene changes first.".into());
        }
        self.draft = None;
        Ok(())
    }
    pub(crate) fn discard(&mut self) {
        self.draft = None;
    }
    /// Picker guard must match before setting this candidate path. It is
    /// merely a local draft; explicit Prepare and Apply remain required.
    pub(crate) fn picked(&mut self, guard: &Guard, path: String) -> Result<(), String> {
        let d = self.draft.as_mut().ok_or("Scene draft closed.")?;
        if &d.guard != guard || d.pending.is_some() {
            return Err("Stale Scene path selection.".into());
        }
        if path.is_empty() || path.len() > MAX_PATH_BYTES || path.contains('\0') {
            return Err("Invalid Scene image path.".into());
        }
        d.path = TextEdit::new(path).with_input_budget(InputBudget::chars(MAX_PATH_BYTES));
        d.prepared = None;
        Ok(())
    }
    pub(crate) fn begin_prepare(&mut self) -> Result<PrepareTicket, String> {
        let d = self.draft.as_mut().ok_or("Scene draft closed.")?;
        if d.pending.is_some()
            || d.path.is_composing()
            || d.name.is_composing()
            || d.title.is_composing()
            || d.path.text.is_empty()
            || d.path.text.len() > MAX_PATH_BYTES
            || d.path.text.contains('\0')
        {
            return Err("Choose an image file and finish existing preparation first.".into());
        }
        let ticket = PrepareTicket {
            guard: d.guard.clone(),
            request: epoch(),
            path: d.path.text.clone(),
        };
        d.prepared = None;
        d.pending = Some(ticket.clone());
        Ok(ticket)
    }
    pub(crate) fn prepare_current(&self, ticket: &PrepareTicket) -> bool {
        self.draft.as_ref().is_some_and(|d| {
            d.pending.as_ref() == Some(ticket)
                && d.guard == ticket.guard
                && d.path.text == ticket.path
                && !d.path.is_composing()
                && !d.name.is_composing()
                && !d.title.is_composing()
        })
    }
    pub(crate) fn cancel_prepare(&mut self, ticket: &PrepareTicket) {
        if let Some(d) = &mut self.draft
            && d.pending.as_ref() == Some(ticket)
        {
            d.pending = None;
        }
    }
    pub(crate) fn accept_prepared(
        &mut self,
        ticket: &PrepareTicket,
        prepared: PreparedImage,
    ) -> Result<(), String> {
        let d = self.draft.as_mut().ok_or("Scene draft closed.")?;
        if d.pending.as_ref() != Some(ticket) {
            return Err("Stale Scene preparation result.".into());
        }
        d.pending = None;
        if d.guard != ticket.guard || d.path.text != ticket.path {
            return Err("Scene path changed; prepared result ignored.".into());
        }
        d.prepared = Some((ticket.path.clone(), prepared));
        Ok(())
    }
    pub(crate) fn clear_replacement(&mut self) {
        if let Some(d) = &mut self.draft {
            d.path = TextEdit::new("").with_input_budget(InputBudget::chars(MAX_PATH_BYTES));
            d.prepared = None;
            d.pending = None;
        }
    }
    pub(crate) fn can_submit(&self) -> bool {
        self.draft.as_ref().is_some_and(|d| {
            d.pending.is_none()
                && valid_text(d.name.text.trim())
                && (d.title.text.trim().is_empty() || valid_text(d.title.text.trim()))
                && if d.path.text.is_empty() {
                    d.accepted.is_some()
                } else {
                    d.prepared
                        .as_ref()
                        .is_some_and(|(path, _)| path == &d.path.text)
                }
        })
    }
    pub(crate) fn candidate(&self, campaign_id: &str, revision: u64) -> Result<Submission, String> {
        let d = self.draft.as_ref().ok_or("Scene draft closed.")?;
        if d.guard.campaign_id != campaign_id
            || d.guard.expected_revision != revision
            || d.pending.is_some()
        {
            return Err("Scene revision changed or image is still preparing.".into());
        }
        let name = d.name.text.trim().to_owned();
        let title = Some(d.title.text.trim().to_owned()).filter(|t| !t.is_empty());
        if !valid_text(&name) || title.as_ref().is_some_and(|t| !valid_text(t)) {
            return Err(
                "Scene GM name and optional public title must be at most 512 UTF-8 bytes.".into(),
            );
        }
        let (url, w, h, hash) = if !d.path.text.is_empty() {
            let (_, image) = d
                .prepared
                .as_ref()
                .filter(|(path, _)| path == &d.path.text)
                .ok_or("Prepare the selected image before applying.")?;
            (
                image.url.clone(),
                image.width,
                image.height,
                image.hash.clone(),
            )
        } else {
            let original = d
                .accepted
                .as_ref()
                .ok_or("Choose and prepare an explicit Scene image.")?;
            (
                original.record.image.url.clone(),
                original.record.width,
                original.record.height,
                original.hash.clone(),
            )
        };
        Ok(Submission {
            guard: d.guard.clone(),
            params: Params {
                scene_id: d.guard.scene_id.clone(),
                gm_name: name,
                public_title: title,
                image_url: url,
                expected_revision: revision,
            },
            width: w,
            height: h,
            hash,
            original: d.accepted.as_ref().map(|a| a.record.clone()),
            path: d.path.text.clone(),
        })
    }
    /// Accept only the immutable proposal still matching the current local
    /// draft. Create closes the form; update remounts the accepted clean record
    /// with a new epoch so late text/picker callbacks cannot mutate it.
    pub(crate) fn accept(&mut self, ack: VerifiedAck) -> Result<(), String> {
        let s = &ack.submission;
        if self
            .candidate(&s.guard.campaign_id, s.guard.expected_revision)
            .ok()
            .as_ref()
            != Some(s)
        {
            return Err(
                "Scene acknowledgement arrived for an obsolete draft; retain and reconcile.".into(),
            );
        }
        let update = s.guard.scene_id.is_some();
        self.draft = None;
        if update {
            self.begin(&s.guard.campaign_id, ack.revision, Some(ack.accepted))?;
        }
        Ok(())
    }
    fn field(&mut self, e: u64, field: Field) -> &mut TextEdit {
        if let Some(d) = &mut self.draft
            && d.guard.draft_epoch == e
            && d.pending.is_none()
        {
            return match field {
                Field::Name => &mut d.name,
                Field::Title => &mut d.title,
                Field::Path => &mut d.path,
            };
        }
        &mut self.stale
    }
}
#[derive(Clone, Copy)]
enum Field {
    Name,
    Title,
    Path,
}

pub(crate) struct Actions<S> {
    pub browse: fn(&mut S, &mut rune::Tx),
    pub prepare: fn(&mut S),
    pub cancel: fn(&mut S, &crate::image_jobs::Ticket),
    pub image_ticket: Option<crate::image_jobs::Ticket>,
    pub image_available: bool,
    pub image_cancel_available: bool,
    pub image_status: String,
    pub apply: fn(&mut S),
    pub discard: fn(&mut S),
}
fn tint(c: &str) -> rune::Color {
    hex(c).expect("static color")
}
pub(crate) fn editor_view<S: 'static>(
    editor: &Editor,
    kit: &Kit,
    prefix: &str,
    lens: fn(&mut S) -> &mut Editor,
    actions: Actions<S>,
    blocked: bool,
    input_blocked: bool,
) -> El {
    let Some(d) = &editor.draft else {
        return text("Open a saved Scene or start a new cue.");
    };
    let e = d.guard.draft_epoch;
    let field = |key: &str, label: &str, value: &TextEdit, which: Field| {
        if d.pending.is_some() {
            return text(value.text.clone())
                .key(format!("{prefix}-{key}"))
                .wrap();
        }
        text_input(value, rune::tok::type_::BODY)
            .key(format!("{prefix}-{key}"))
            .label(label)
            .single_line()
            .w_full()
            .min_h(32.)
            .padding(8.)
            .fill(tint("#26343c"))
            .border(1., tint("#677b80"))
            .radius(5.)
            .color(tint("#e8e3d8"))
            .on_edit(move |s: &mut S| {
                let editor = lens(s);
                if input_blocked {
                    &mut editor.stale
                } else {
                    editor.field(e, which)
                }
            })
    };
    let button = |key: &str, label: &str, enabled: bool, callback: fn(&mut S)| {
        Button::new(label)
            .variant(ButtonVariant::Ghost)
            .disabled(blocked || !enabled)
            .on_press(move |s: &mut S| {
                if lens(s).guard().is_some_and(|g| g.draft_epoch == e) {
                    callback(s);
                }
            })
            .build(kit)
            .key(format!("{prefix}-{key}"))
    };
    let current = d
        .prepared
        .as_ref()
        .filter(|(p, _)| p == &d.path.text)
        .map(|(_, i)| format!("Prepared public image · {} × {}", i.width, i.height))
        .or_else(|| {
            d.accepted.as_ref().map(|a| {
                format!(
                    "Accepted artwork · {} × {}",
                    a.record.width, a.record.height
                )
            })
        })
        .unwrap_or_else(|| "No prepared image".into());
    let title = if d.accepted.is_some() {
        "Edit Scene cue"
    } else {
        "New Scene cue · no record until Apply"
    };
    let browse = Button::new("Browse…")
        .variant(ButtonVariant::Ghost)
        .disabled(blocked || d.pending.is_some())
        .on_press_tx(move |s: &mut S, tx| {
            if lens(s).guard().is_some_and(|g| g.draft_epoch == e) {
                (actions.browse)(s, tx);
            }
        })
        .build(kit)
        .key(format!("{prefix}-browse"));
    let clear = Button::new("Clear replacement")
        .variant(ButtonVariant::Ghost)
        .disabled(blocked || d.pending.is_some())
        .on_press(move |s: &mut S| {
            if lens(s).guard().is_some_and(|g| g.draft_epoch == e) {
                lens(s).clear_replacement();
            }
        })
        .build(kit)
        .key(format!("{prefix}-clear-image"));
    col()
        .key(format!("{prefix}-editor"))
        .w_full()
        .gap(8.)
        .child(text(title))
        .child(text("GM name stays private. Explicit public title/artwork become eligible after Save. A running Scene refreshes on Save; Pause holds Live.").wrap())
        .child(text("Private GM name"))
        .child(field("name", "GM name", &d.name, Field::Name))
        .child(text("Public title (optional)"))
        .child(field("title", "Optional public title", &d.title, Field::Title))
        .child(text("Public artwork file path"))
        .child(field("path", "Choose or enter an explicit image path", &d.path, Field::Path))
        .child(text(current))
        .child(text(actions.image_status.clone()))
        .child(row().gap(5.).flex_wrap()
           .child(browse)
           .child(button("prepare","Prepare image",actions.image_available&&d.pending.is_none()&&!d.path.text.is_empty(),actions.prepare))
           .child(Button::new("Cancel preparation").variant(ButtonVariant::Ghost)
                .disabled(!actions.image_cancel_available || d.pending.is_none())
                .on_press(move|s:&mut S|{if let Some(ticket)=&actions.image_ticket {(actions.cancel)(s,ticket);}})
                .build(kit).key(format!("{prefix}-cancel-prepare")))
           .child(clear))
        .child(row().gap(5.)
           .child(button("apply","Apply cue", editor.can_submit()&&editor.is_dirty(), actions.apply))
           .child(button("discard","Discard",true,actions.discard)))
}

/// Owned GM-only directory event. The outer workspace must compare exact
/// campaign/revision before opening an editor; no event implicitly stages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DirectoryScope {
    pub campaign_id: String,
    pub revision: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum DirectoryAction {
    Create(DirectoryScope),
    Open {
        scope: DirectoryScope,
        scene_id: String,
    },
}
pub(crate) fn directory_view<S: 'static>(
    directory: &Directory,
    scope: &DirectoryScope,
    kit: &Kit,
    prefix: &str,
    emit: fn(&mut S, DirectoryAction),
    blocked: bool,
) -> El {
    if directory.validate(scope.revision).is_err() || scope.campaign_id.is_empty() {
        return text("Scene library unavailable; refresh explicitly.");
    }
    let create = scope.clone();
    let mut view = col()
        .key(format!("{prefix}-directory"))
        .w_full()
        .gap(7.)
        .child(text("Scene cues · GM library"))
        .child(
            Button::new("New Scene cue")
                .variant(ButtonVariant::Contrast)
                .disabled(blocked)
                .on_press(move |s: &mut S| emit(s, DirectoryAction::Create(create.clone())))
                .build(kit)
                .key(format!("{prefix}-new")),
        );
    for (index, scene) in directory.scenes.iter().enumerate() {
        let event = DirectoryAction::Open {
            scope: scope.clone(),
            scene_id: scene.id.clone(),
        };
        let title = scene.public_title.as_deref().unwrap_or("(No public title)");
        view = view.child(
            col()
                .w_full()
                .gap(3.)
                .child(
                    Button::new(&scene.gm_name)
                        .variant(ButtonVariant::Ghost)
                        .disabled(blocked)
                        .on_press(move |s: &mut S| emit(s, event.clone()))
                        .build(kit)
                        .key(format!("{prefix}-open-{index}")),
                )
                .child(text(format!(
                    "Public title: {title} · {} × {}",
                    scene.width, scene.height
                ))),
        );
    }
    view
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn prepared() -> PreparedImage {
        let image=campaign_media::prepare_image_base64("iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAFklEQVR4nGOQS9nyH4T/MzCAMQPpAgBxxCGZy1uojAAAAABJRU5ErkJggg==").unwrap();
        PreparedImage::verify(image.data_url, image.width, image.height).unwrap()
    }
    fn record(url: &str) -> Record {
        serde_json::from_value(json!({"id":"existing","gmName":"GM only","publicTitle":null,"image":{"type":"img","url":url},"width":4,"height":4})).unwrap()
    }
    fn response(sub: &Submission, id: &str, revision: u64, url: &str) -> Response {
        serde_json::from_value(json!({"revision":revision,"scene":{"id":id,"gmName":sub.params.gm_name,"publicTitle":sub.params.public_title,
            "image":{"type":"img","url":url},"width":sub.width,"height":sub.height}})).unwrap()
    }

    #[test]
    fn metadata_edit_reuses_only_exact_accepted_managed_reference() {
        let mut editor = Editor::default();
        let image = prepared();
        let url = format!("assets/{}.webp", image.hash);
        let accepted = Accepted::verify(record(&url)).unwrap();
        editor.begin("campaign", 7, Some(accepted)).unwrap();
        assert!(!editor.is_dirty());
        let e = editor.guard().unwrap().draft_epoch;
        editor.field(e, Field::Title).text = " Public cue ".into();
        let sub = editor.candidate("campaign", 7).unwrap();
        assert_eq!(sub.params.image_url, url);
        assert_eq!(sub.params.public_title.as_deref(), Some("Public cue"));
        assert_eq!(sub.method(), "scene.update");
        assert!(editor.close_clean().is_err());
        let changed = sub
            .verify_ack("campaign", response(&sub, "existing", 8, &image.url), &[])
            .unwrap();
        editor.accept(changed).unwrap();
        assert!(!editor.is_dirty());
        // A late callback from the previous epoch can only modify scratch.
        editor.field(e, Field::Name).text = "Obsolete".into();
        assert_eq!(editor.draft.as_ref().unwrap().name.text, "GM only");
    }

    #[test]
    fn path_or_guard_change_revokes_prepare_and_candidate() {
        let mut editor = Editor::default();
        editor.begin("c", 9, None).unwrap();
        let guard = editor.guard().unwrap().clone();
        editor.field(guard.draft_epoch, Field::Name).text = "Scene".into();
        editor.picked(&guard, "/tmp/fixture.png".into()).unwrap();
        let ticket = editor.begin_prepare().unwrap();
        assert!(editor.candidate("c", 9).is_err());
        editor.cancel_prepare(&ticket);
        let new = editor.begin_prepare().unwrap();
        assert!(editor.accept_prepared(&ticket, prepared()).is_err());
        editor.accept_prepared(&new, prepared()).unwrap();
        assert!(editor.can_submit());
        editor.field(guard.draft_epoch, Field::Path).text = "/tmp/different.png".into();
        assert!(!editor.can_submit());
        assert!(editor.candidate("c", 9).is_err());
        editor.discard();
        editor.begin("other", 9, None).unwrap();
        assert!(editor.picked(&guard, "/tmp/stale.png".into()).is_err());
        assert!(editor.accept_prepared(&new, prepared()).is_err());
    }

    #[test]
    fn create_and_ack_exact_fields_revision_and_identity() {
        let mut editor = Editor::default();
        editor.begin("c", 3, None).unwrap();
        let g = editor.guard().unwrap().clone();
        editor.field(g.draft_epoch, Field::Name).text = "  Scene  ".into();
        editor.picked(&g, "/tmp/a.png".into()).unwrap();
        let t = editor.begin_prepare().unwrap();
        let image = prepared();
        editor.accept_prepared(&t, image.clone()).unwrap();
        let sub = editor.candidate("c", 3).unwrap();
        assert_eq!(sub.method(), "scene.create");
        assert_eq!(
            serde_json::to_value(&sub.params).unwrap(),
            json!({"gmName":"Scene","publicTitle":null,"imageUrl":image.url,"expectedRevision":3})
        );
        assert!(
            sub.verify_ack("wrong", response(&sub, "new", 4, &image.url), &[])
                .is_err()
        );
        assert!(
            sub.verify_ack("c", response(&sub, "new", 5, &image.url), &[])
                .is_err()
        );
        assert!(
            sub.verify_ack(
                "c",
                response(&sub, "existing", 4, &image.url),
                &["existing".into()]
            )
            .is_err()
        );
        let mut wrong = response(&sub, "new", 4, &image.url);
        wrong.scene.public_title = Some("Private substituted title".into());
        assert!(sub.verify_ack("c", wrong, &[]).is_err());
        let ack = sub
            .verify_ack("c", response(&sub, "new", 4, &image.url), &[])
            .unwrap();
        editor.field(g.draft_epoch, Field::Name).text = "Later input".into();
        assert!(editor.accept(ack.clone()).is_err());
        editor.field(g.draft_epoch, Field::Name).text = "Scene".into();
        editor.accept(ack).unwrap();
        assert!(editor.guard().is_none());
    }

    #[test]
    fn strict_directory_and_prepared_validation() {
        let image = prepared();
        assert!(PreparedImage::verify(image.url.clone(), 1, 1).is_err());
        assert!(PreparedImage::verify("assets/secret.webp".into(), 4, 4).is_err());
        let mut bytes = STANDARD
            .decode(image.url.strip_prefix(HEADER).unwrap())
            .unwrap();
        bytes.extend(b"XTRA\x02\x00\x00\x00xx");
        let riff_size = (bytes.len() - 8) as u32;
        bytes[4..8].copy_from_slice(&riff_size.to_le_bytes());
        assert!(
            PreparedImage::verify(format!("{HEADER}{}", STANDARD.encode(bytes)), 4, 4).is_err()
        );
        let row = json!({"id":"x","gmName":"Private","publicTitle":null,"width":4,"height":4});
        let dir: Directory =
            serde_json::from_value(json!({"revision":1,"scenes":[row.clone()]})).unwrap();
        dir.validate(1).unwrap();
        assert!(dir.validate(2).is_err());
        let duplicate: Directory =
            serde_json::from_value(json!({"revision":1,"scenes":[row.clone(),row.clone()]}))
                .unwrap();
        assert!(duplicate.validate(1).is_err());
        let mut malformed = row;
        malformed["image"] = json!({"type":"img","url":"private"});
        assert!(serde_json::from_value::<Summary>(malformed).is_err());
        assert!(
            serde_json::from_value::<Summary>(
                json!({"id":"x","gmName":"Private","width":4,"height":4})
            )
            .is_err()
        );
    }

    struct Fixture {
        editor: Editor,
        submitted: Vec<Submission>,
    }
    fn view(s: &Fixture, _: &mut rune::Cx<Fixture>) -> El {
        editor_view(
            &s.editor,
            &Kit::neutral(true),
            "cue",
            |s: &mut Fixture| &mut s.editor,
            Actions::<Fixture> {
                browse: |s, _| {
                    let g = s.editor.guard().unwrap().clone();
                    s.editor.picked(&g, "/tmp/synthetic.png".into()).unwrap();
                },
                prepare: |s| {
                    let t = s.editor.begin_prepare().unwrap();
                    s.editor.accept_prepared(&t, prepared()).unwrap();
                },
                cancel: |_, _| {},
                image_ticket: None,
                image_available: true,
                image_cancel_available: false,
                image_status: String::new(),
                apply: |s| s.submitted.push(s.editor.candidate("c", 3).unwrap()),
                discard: |s| s.editor.discard(),
            },
            false,
            false,
        )
    }
    fn settle(rt: &mut rune::Runtime<Fixture>) {
        for _ in 0..300 {
            if !rt.frame(1. / 60.) && !rt.has_pending_input() {
                return;
            }
        }
        panic!("Scene fixture never settled");
    }
    fn tap(rt: &mut rune::Runtime<Fixture>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("Missing {key}"));
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle(rt);
    }
    #[test]
    fn image_prepare_rejects_uncommitted_scene_path_composition() {
        let mut editor = Editor::default();
        editor.begin("c", 3, None).unwrap();
        let mut rt = rune::Runtime::new(
            Fixture {
                editor,
                submitted: vec![],
            },
            view,
            (800., 700.),
            rune::Env::new(true, 1.),
        );
        settle(&mut rt);
        tap(&mut rt, "cue-browse");
        tap(&mut rt, "cue-path");
        rt.ime(rune::Ime::Preedit("未確定".into(), None, Vec::new()));
        settle(&mut rt);
        assert!(rt.state.editor.begin_prepare().is_err());
        assert!(rt.state.submitted.is_empty());
    }
    #[test]
    fn actual_rune_input_separates_browse_prepare_and_apply() {
        let mut editor = Editor::default();
        editor.begin("c", 3, None).unwrap();
        let mut rt = rune::Runtime::new(
            Fixture {
                editor,
                submitted: vec![],
            },
            view,
            (800., 700.),
            rune::Env::new(true, 1.),
        );
        settle(&mut rt);
        tap(&mut rt, "cue-name");
        rt.paste("Private cue");
        settle(&mut rt);
        tap(&mut rt, "cue-title");
        rt.paste("Public title");
        settle(&mut rt);
        tap(&mut rt, "cue-browse");
        assert!(rt.state.submitted.is_empty());
        tap(&mut rt, "cue-prepare");
        assert!(rt.state.submitted.is_empty());
        tap(&mut rt, "cue-apply");
        assert_eq!(rt.state.submitted.len(), 1);
        assert_eq!(rt.state.submitted[0].params.gm_name, "Private cue");
        assert_eq!(
            rt.state.submitted[0].params.public_title.as_deref(),
            Some("Public title")
        );
    }
    #[test]
    fn actual_directory_click_emits_exact_private_identity_and_scope_only() {
        struct DirectoryFixture {
            directory: Directory,
            scope: DirectoryScope,
            events: Vec<DirectoryAction>,
        }
        fn view(s: &DirectoryFixture, _: &mut rune::Cx<DirectoryFixture>) -> El {
            directory_view(
                &s.directory,
                &s.scope,
                &Kit::neutral(true),
                "library",
                |s: &mut DirectoryFixture, e| s.events.push(e),
                false,
            )
        }
        let directory = serde_json::from_value(json!({"revision":17,"scenes":[
            {"id":"exact-id","gmName":"Private cue","publicTitle":null,"width":4,"height":4},
            {"id":"second-id","gmName":"Private cue","publicTitle":"Title","width":4,"height":4}]}))
        .unwrap();
        let scope = DirectoryScope {
            campaign_id: "fixture".into(),
            revision: 17,
        };
        let mut rt = rune::Runtime::new(
            DirectoryFixture {
                directory,
                scope: scope.clone(),
                events: vec![],
            },
            view,
            (800., 700.),
            rune::Env::new(true, 1.),
        );
        for _ in 0..30 {
            rt.frame(1. / 60.);
        }
        let (x, y) = rt.find("library-open-1").unwrap();
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        for _ in 0..30 {
            rt.frame(1. / 60.);
        }
        assert_eq!(
            rt.state.events,
            vec![DirectoryAction::Open {
                scope,
                scene_id: "second-id".into()
            }]
        );
    }
}
