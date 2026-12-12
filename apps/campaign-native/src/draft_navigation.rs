//! One explicit local draft transition. An Apply and Save each require
//! their own verified worker acknowledgement before the navigation is run.
use crate::{host_worker::Ticket, shell_shortcuts::Mode, state::PendingAction, workspace::Action};

#[derive(Clone, Debug)]
pub(crate) enum Intent {
    Workspace(Action),
    Mode(Mode),
    /// Starting output enters Presenter mode only after an acknowledged Play.
    Play,
    Campaign(PendingAction),
    CloseSurface(Surface),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Surface {
    Relationship,
    Faction,
    PublicCard,
    SessionPlaces,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Owner {
    pub host_generation: u64,
    pub campaign_id: String,
    pub package_path: Option<std::path::PathBuf>,
    pub mode_generation: u64,
    pub mount: Option<(u32, u32, u32)>,
}

#[derive(Clone, Debug)]
pub(crate) enum Phase {
    Prompt,
    Applying(Ticket),
    Applied,
    Saving(Ticket),
    Saved,
}

#[derive(Clone, Debug)]
pub(crate) struct Transition {
    pub epoch: u64,
    pub owner: Owner,
    pub intent: Intent,
    pub phase: Phase,
}
impl Transition {
    pub(crate) fn waiting(&self) -> bool {
        matches!(
            self.phase,
            Phase::Applying(_) | Phase::Saving(_) | Phase::Applied | Phase::Saved
        )
    }
    pub(crate) fn observe(&mut self, ticket: &Ticket, success: bool) {
        let next = match &self.phase {
            Phase::Applying(expected) if expected == ticket => Some(if success {
                Phase::Applied
            } else {
                Phase::Prompt
            }),
            Phase::Saving(expected) if expected == ticket => {
                Some(if success { Phase::Saved } else { Phase::Prompt })
            }
            _ => None,
        };
        if let Some(next) = next {
            self.phase = next;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host_worker::Guard;

    fn ticket(id: u64) -> Ticket {
        Ticket {
            id,
            guard: Guard {
                host_generation: 1,
                campaign_id: Some("synthetic".into()),
                campaign_revision: 2,
                workspace_revision: Some(3),
                presentation_revision: None,
                draft_generation: 4,
            },
        }
    }

    fn transition() -> Transition {
        Transition {
            epoch: 1,
            owner: Owner {
                host_generation: 1,
                campaign_id: "synthetic".into(),
                package_path: None,
                mode_generation: 1,
                mount: Some((1, 2, 3)),
            },
            intent: Intent::Mode(Mode::Presenter),
            phase: Phase::Applying(ticket(1)),
        }
    }

    #[test]
    fn exact_acknowledgements_gate_each_save_phase() {
        let mut t = transition();
        t.observe(&ticket(2), true);
        assert!(matches!(t.phase, Phase::Applying(_)));
        t.observe(&ticket(1), true);
        assert!(matches!(t.phase, Phase::Applied));
        t.phase = Phase::Saving(ticket(2));
        t.observe(&ticket(1), true);
        assert!(matches!(t.phase, Phase::Saving(_)));
        t.observe(&ticket(2), true);
        assert!(matches!(t.phase, Phase::Saved));
    }

    #[test]
    fn rejected_apply_or_save_returns_to_prompt_without_navigation() {
        let mut t = transition();
        t.observe(&ticket(1), false);
        assert!(!t.waiting());
        assert!(matches!(t.phase, Phase::Prompt));
        t.phase = Phase::Saving(ticket(2));
        t.observe(&ticket(2), false);
        assert!(matches!(t.phase, Phase::Prompt));
    }
}
