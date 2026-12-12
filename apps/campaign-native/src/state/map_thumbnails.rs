//! Private Location artwork thumbnail worker. One exact read at a time,
//! page-local cache, no mutation callbacks or state adoption.
use super::*;
use crate::map_thumbnail as thumbs;

const BETWEEN_PREVIEWS: Duration = Duration::from_millis(140);

pub(super) struct Attempt {
    ticket: crate::host_worker::Ticket,
    request: thumbs::Request,
}
impl Attempt {
    pub(super) fn ticket(&self) -> &crate::host_worker::Ticket {
        &self.ticket
    }
}

impl State {
    fn map_thumbnail_scope(&self) -> Option<thumbs::Scope> {
        if self.dossier_editing() || self.draft_dirty() || self.artwork_editor.guard().is_some() {
            return None;
        }
        let owner = self
            .dossier_page_scope()
            .filter(|s| s.kind == DossierKind::Location)?;
        let pane_epoch = self.directory_epoch_for(owner.mount.1);
        Some(thumbs::Scope {
            owner,
            pane_epoch,
            directory_generation: self.model.map_directory_generation,
        })
    }

    fn map_thumbnail_view_scope(
        &self,
        owner: &DossierPageScope,
        pane_epoch: u64,
    ) -> Option<thumbs::Scope> {
        let scope = self.map_thumbnail_scope()?;
        (&scope.owner == owner && scope.pane_epoch == pane_epoch).then_some(scope)
    }

    pub(crate) fn location_map_thumbnail(
        &self,
        owner: &DossierPageScope,
        pane_epoch: u64,
        map_id: &str,
        key: &str,
    ) -> Option<rune::El> {
        let scope = self.map_thumbnail_view_scope(owner, pane_epoch)?;
        self.atlas_thumbnails.view(&scope, map_id, key)
    }

    pub(crate) fn location_thumbnail_page(
        &self,
        owner: &DossierPageScope,
        pane_epoch: u64,
    ) -> Option<thumbs::PageInfo> {
        let scope = self.map_thumbnail_view_scope(owner, pane_epoch)?;
        self.atlas_thumbnails.info(&scope)
    }

    pub(crate) fn location_thumbnail_page_navigate(
        &mut self,
        owner: &DossierPageScope,
        pane_epoch: u64,
        expected: thumbs::PageInfo,
        next: bool,
    ) {
        if self.blocked() || self.draft_dirty() {
            return;
        }
        if let Some(scope) = self.map_thumbnail_view_scope(owner, pane_epoch)
            && self.atlas_thumbnails.navigate(&scope, expected, next)
        {
            self.map_thumbnail_due = Some(Instant::now() + BETWEEN_PREVIEWS);
            if let Some(wake) = &self.waker {
                wake();
            }
        }
    }

    pub(super) fn map_thumbnail_read_only(&self) -> bool {
        self.map_thumbnail_attempt.as_ref().is_some_and(|attempt| {
            self.worker.as_ref().and_then(|w| w.outstanding()) == Some(attempt.ticket())
        }) && !self.starting
            && self.projector_start.is_none()
    }

    pub(super) fn clear_map_thumbnails(&mut self) {
        self.map_thumbnail_attempt = None;
        self.map_thumbnail_due = None;
        self.atlas_thumbnails.synchronize(None, Vec::new());
    }

    pub(super) fn poll_map_thumbnails(&mut self, tx: &mut Tx) -> bool {
        let scope = self.map_thumbnail_scope();
        // Accepted revision, mount and directory generation form the cache key.
        // Do not traverse the full registry on each UI poll, including when
        // validation previously failed for this exact scope.
        let model = &self.model;
        let changed = self.atlas_thumbnails.synchronize_scope(scope, |s| {
            model
                .campaign
                .as_ref()
                .and_then(|campaign| {
                    thumbs::targets(campaign, &model.map_directory, &s.owner.id).ok()
                })
                .unwrap_or_default()
        });
        if changed {
            self.map_thumbnail_due = Some(Instant::now() + BETWEEN_PREVIEWS);
        }
        let Some(request) = self.atlas_thumbnails.request() else {
            return changed;
        };
        if self.blocked()
            || self.note_media_pending.is_some()
            || self.note_clipboard_pending.is_some()
            || self.image_job_request.is_some()
            || self.pending.is_some()
            || self.pending_workspace.is_some()
            || self.scroll_pending()
            || self.model.pending_resize.is_some()
            || self.model.pending_camera.is_some()
            || self.tab_drag_active()
            || self.dock_gesture.is_some()
            || self.sidebar_drag.is_some()
            || self.display_pointer.is_some()
        {
            return changed;
        }
        if let Some(due) = self.map_thumbnail_due {
            let remaining = due.saturating_duration_since(Instant::now());
            if !remaining.is_zero() {
                tx.wake_after(remaining);
                return changed;
            }
        }
        let sent = request.clone();
        let task = Task {
            model: Model::empty(),
            operation: Box::new(move |model| {
                let result = thumbs::fetch(model.host()?, &sent);
                model.map_thumbnail_result = Some(result);
                Ok(())
            }),
            stopping: false,
            submitted_preview: self.model.preview_mode,
        };
        let guard = self.guard();
        let Some(worker) = &mut self.worker else {
            return changed;
        };
        match worker.submit(guard, task) {
            Ok(ticket) => {
                if !self.atlas_thumbnails.begin(&request) {
                    self.fail_closed(
                        "Private map thumbnail admission no longer matches its page.".into(),
                    );
                    return true;
                }
                self.map_thumbnail_attempt = Some(Attempt { ticket, request });
                self.map_thumbnail_due = None;
                true
            }
            Err(_) => changed,
        }
    }

    pub(super) fn adopt_map_thumbnail(
        &mut self,
        attempt: Attempt,
        ticket: crate::host_worker::Ticket,
        mut outcome: Outcome,
    ) {
        if attempt.ticket != ticket {
            self.fail_closed("Unmatched private map thumbnail receipt.".into());
            return;
        }
        if let Some(error) = outcome
            .uncertain
            .or(outcome.unavailable)
            .or(outcome.unrecognized_ack)
        {
            self.fail_closed(error);
            return;
        }
        if !self.stop_requested
            && !self.failed
            && ticket.guard.host_generation == self.generation
            && self.map_thumbnail_scope().as_ref() == Some(attempt.request.scope())
        {
            let result = outcome
                .model
                .map_thumbnail_result
                .take()
                .unwrap_or_else(|| Err("Private map thumbnail unavailable.".into()));
            self.atlas_thumbnails.finish(&attempt.request, result);
        }
        // Yield the serial worker between background preview reads. Explicit
        // operations, Stop, heartbeat and draft transitions have priority.
        self.map_thumbnail_due = Some(Instant::now() + BETWEEN_PREVIEWS);
        if self.stop_requested {
            self.submit_stop();
        } else if let Some(decision) = self.deferred_confirm.take() {
            self.confirm_pending(decision);
        } else if let Some(quit) = self.deferred_exit.take() {
            self.request_exit(quit);
        }
    }
}
