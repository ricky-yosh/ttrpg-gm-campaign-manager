//! GM-only local command/layout palette. Stable identities, not labels, are
//! selected. Read-only search results belong to the exact query and scope.
use crate::{
    record_search_view::{SearchHit, SearchPage, SearchQuery, SearchScope},
    workspace::{Action, Id, WorkspaceStatus},
};
use rune::{InputBudget, TextEdit};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Scope {
    pub generation: u64,
    pub mode_generation: u64,
    pub campaign_id: String,
    pub revision: u64,
    pub path: Option<PathBuf>,
    pub workspace_revision: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Search,
    Layout,
    Manager,
}
impl Kind {
    pub(crate) fn trigger(self) -> &'static str {
        match self {
            Self::Search => "command-search-open",
            _ => "layout-switcher-open",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    Layout(Id),
    New,
    Manage,
    Record(SearchHit),
}
#[derive(Clone, Debug)]
pub(crate) struct Confirm {
    pub action: Action,
    pub label: String,
    pub switch: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Query {
    pub scope: Scope,
    pub epoch: u64,
    pub query: SearchQuery,
}
pub(crate) struct Palette {
    pub scope: Scope,
    pub epoch: u64,
    pub kind: Kind,
    pub origin: Kind,
    pub field: TextEdit,
    pub selected: usize,
    pub confirm: Option<Confirm>,
    pub error: Option<String>,
    pub pending: Option<Query>,
    pub page: Option<(Query, SearchPage)>,
    observed: String,
    changed_at: f64,
}
impl Palette {
    pub fn new(scope: Scope, epoch: u64, kind: Kind) -> Self {
        Self {
            scope,
            epoch,
            kind,
            origin: kind,
            field: TextEdit::new("").with_input_budget(InputBudget::chars(512)),
            selected: 0,
            confirm: None,
            error: None,
            pending: None,
            page: None,
            observed: String::new(),
            changed_at: 0.,
        }
    }
    pub fn manager(&mut self, epoch: u64) {
        self.kind = Kind::Manager;
        self.epoch = epoch;
        self.field = TextEdit::new("").with_input_budget(InputBudget::chars(120));
        self.selected = 0;
        self.confirm = None;
        self.error = None;
        self.pending = None;
        self.page = None;
    }
    pub fn choices(&self, workspace: &WorkspaceStatus) -> Vec<Choice> {
        let q = self.field.text.trim().to_lowercase();
        let mut rows = Vec::new();
        match self.kind {
            Kind::Layout => {
                rows.extend(
                    workspace
                        .state
                        .layouts
                        .iter()
                        .filter(|l| l.name.to_lowercase().contains(&q))
                        .map(|l| Choice::Layout(l.id)),
                );
                if "new layout create new layout".contains(&q) {
                    rows.push(Choice::New);
                }
                if "manage layouts".contains(&q) {
                    rows.push(Choice::Manage);
                }
            }
            Kind::Search => {
                if "create new layout".contains(&q) {
                    rows.push(Choice::New);
                }
                if let Some((query, page)) = &self.page
                    && query.query.query == self.field.text
                    && self.pending.is_none()
                {
                    rows.extend(page.records.iter().cloned().map(Choice::Record));
                }
            }
            Kind::Manager => {}
        }
        rows
    }
    pub fn observe(&mut self, now: f64) -> bool {
        if self.observed != self.field.text {
            self.observed = self.field.text.clone();
            self.changed_at = now;
            self.selected = 0;
            self.error = None;
            return true;
        }
        false
    }
    pub fn delay(&self, now: f64) -> Option<f64> {
        (self.kind == Kind::Search
            && !self.field.is_composing()
            && !self.field.text.trim().is_empty()
            && self.pending.is_none()
            && self.confirm.is_none()
            && self.error.is_none()
            && !self
                .page
                .as_ref()
                .is_some_and(|(q, _)| q.query.query == self.field.text))
        .then_some((0.25 - (now - self.changed_at)).max(0.))
    }
    pub fn candidate_query(&self, now: f64) -> Option<Query> {
        if self.kind != Kind::Search
            || self.field.is_composing()
            || self.field.text.trim().is_empty()
            || self.pending.is_some()
            || self.confirm.is_some()
            || now - self.changed_at < 0.25
            || self
                .page
                .as_ref()
                .is_some_and(|(q, _)| q.query.query == self.field.text)
            || self.error.is_some()
        {
            return None;
        }
        Some(Query {
            scope: self.scope.clone(),
            epoch: self.epoch,
            query: SearchQuery {
                query: self.field.text.clone(),
                kind: None,
                scope: SearchScope::Active,
                offset: 0,
                limit: 100,
            },
        })
    }
    pub fn accept(&mut self, query: &Query, page: SearchPage) -> Result<(), String> {
        if self.pending.as_ref() != Some(query)
            || query.scope != self.scope
            || query.epoch != self.epoch
        {
            return Err("Stale palette search reply.".into());
        }
        self.pending = None;
        if query.query.query != self.field.text {
            return Ok(());
        }
        page.validate(&query.query, self.scope.revision)?;
        self.page = Some((query.clone(), page));
        self.selected = 0;
        Ok(())
    }
    pub fn name(&self, workspace: &WorkspaceStatus, exclude: Option<Id>) -> Result<String, String> {
        if self.field.is_composing() {
            return Err("Finish composing the layout name.".into());
        }
        let name = self.field.text.trim();
        if name.is_empty() || name.len() > 120 {
            return Err("Layout name must contain 1–120 UTF-8 bytes.".into());
        }
        if workspace
            .state
            .layouts
            .iter()
            .any(|l| Some(l.id) != exclude && l.name.to_lowercase() == name.to_lowercase())
        {
            return Err("Layout name is already in use.".into());
        }
        Ok(name.into())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Manage {
    Create,
    Save,
    SaveAs,
    Rename,
    Revert,
    Delete(Id),
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn scope() -> Scope {
        Scope {
            generation: 1,
            mode_generation: 2,
            campaign_id: "campaign".into(),
            revision: 7,
            path: Some("/synthetic.campaign".into()),
            workspace_revision: 9,
        }
    }
    fn workspace() -> WorkspaceStatus {
        serde_json::from_value(json!({"campaignId":"campaign","workspaceRevision":9,"persisted":true,"layoutDirty":true,"canGoBack":false,"canGoForward":false,"state":{"activeLayout":1,"layouts":[{"id":1,"name":"Default"},{"id":3,"name":"Alpha prep"},{"id":4,"name":"Beta prep"}],"working":{"focusedPane":2,"sidebar":{"open":true,"width":240},"tree":{"kind":"pane","id":2,"tabs":[],"activeTab":null}}}})).unwrap()
    }
    #[test]
    fn layout_filters_exact_ids_and_names_validate_without_writes() {
        let mut p = Palette::new(scope(), 1, Kind::Layout);
        let w = workspace();
        assert_eq!(
            p.choices(&w),
            vec![
                Choice::Layout(1),
                Choice::Layout(3),
                Choice::Layout(4),
                Choice::New,
                Choice::Manage
            ]
        );
        p.field.text = "PrEp".into();
        p.observe(1.);
        assert_eq!(p.choices(&w), vec![Choice::Layout(3), Choice::Layout(4)]);
        p.manager(2);
        p.field.text = "  ALPHA prep  ".into();
        assert!(p.name(&w, None).is_err());
        assert_eq!(p.name(&w, Some(3)).unwrap(), "ALPHA prep");
        p.field.text = " New exact ".into();
        assert_eq!(p.name(&w, None).unwrap(), "New exact");
    }
    #[test]
    fn debounced_search_stale_result_cannot_choose_or_update_other_query() {
        let mut p = Palette::new(scope(), 4, Kind::Search);
        let w = workspace();
        assert_eq!(p.choices(&w), vec![Choice::New]);
        p.field.text = "Twin".into();
        assert!(p.observe(1.));
        assert!(p.candidate_query(1.2).is_none());
        let q = p.candidate_query(1.3).unwrap();
        p.pending = Some(q.clone());
        let page:SearchPage=serde_json::from_value(json!({"revision":7,"offset":0,"limit":100,"total":1,"nextOffset":null,"records":[{"target":{"kind":"npc","id":"exact"},"name":"Twin","nameTruncated":false,"status":"active","locationPath":null,"locationPathTruncated":false}]})).unwrap();
        let mut stale = q.clone();
        stale.epoch += 1;
        assert!(p.accept(&stale, page.clone()).is_err());
        p.field.text = "Other".into();
        p.observe(2.);
        p.accept(&q, page.clone()).unwrap();
        assert!(p.choices(&w).is_empty());
        p.field.text = "Twin".into();
        p.observe(3.);
        let q = p.candidate_query(3.3).unwrap();
        p.pending = Some(q.clone());
        p.accept(&q, page).unwrap();
        assert!(matches!(&p.choices(&w)[0],Choice::Record(hit) if hit.target.id=="exact"));
    }
}
