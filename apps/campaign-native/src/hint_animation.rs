//! Bounded local visual timing for an already-verified public cue. No host,
//! campaign identity, record selector, or public wire field enters this type.

use std::time::{Duration, Instant};

const FADE: Duration = Duration::from_millis(480);
const FRAME: Duration = Duration::from_millis(24);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Target {
    #[default]
    Absent,
    Live(Instant),
    Held(u64),
}

impl Target {
    /// Non-retriggering receipts cannot push an existing visual deadline
    /// into the future, even if serial host query latency varies.
    pub(crate) fn accept(self, incoming: Self, fresh: bool) -> Self {
        match (self, incoming, fresh) {
            (Self::Live(prior), Self::Live(next), false) => Self::Live(prior.min(next)),
            _ => incoming,
        }
    }
}

fn alpha(remaining: Duration) -> f32 {
    (remaining.as_secs_f32() / FADE.as_secs_f32()).clamp(0., 1.)
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Visual {
    target: Target,
    opacity: f32,
}

impl Visual {
    pub(crate) fn opacity(self) -> f32 {
        self.opacity
    }

    /// A matching held frame keeps its previously drawn opacity, not a
    /// reconstructed countdown (which can jump because of receipt latency).
    /// A newly opened/restored held window has no prior pixels, so use the
    /// accepted checkpoint's already-bounded remaining milliseconds.
    pub(crate) fn adopt(
        &mut self,
        target: Target,
        same_hint: bool,
        last_drawn: Option<f32>,
        now: Instant,
    ) {
        self.opacity = match target {
            Target::Absent => 0.,
            Target::Live(deadline) => alpha(deadline.saturating_duration_since(now)),
            Target::Held(ms) => {
                if same_hint && matches!(self.target, Target::Held(_)) {
                    self.opacity
                } else if same_hint && matches!(self.target, Target::Live(_)) {
                    last_drawn
                        .filter(|a| a.is_finite() && (0. ..=1.).contains(a))
                        .unwrap_or(self.opacity)
                } else {
                    alpha(Duration::from_millis(ms.min(4_000)))
                }
            }
        };
        self.target = target;
    }

    pub(crate) fn poll(&mut self, now: Instant) -> (bool, Option<Duration>) {
        let Target::Live(deadline) = self.target else {
            return (false, None);
        };
        let remaining = deadline.saturating_duration_since(now);
        let next = alpha(remaining);
        let changed = next != self.opacity;
        self.opacity = next;
        let wake = if remaining.is_zero() {
            None
        } else if remaining > FADE {
            Some(remaining - FADE)
        } else {
            Some(remaining.min(FRAME))
        };
        (changed, wake)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fades_only_at_end_and_sleeps_when_full_or_gone() {
        let start = Instant::now();
        let deadline = start + Duration::from_secs(4);
        let mut cue = Visual::default();
        cue.adopt(Target::Live(deadline), false, None, start);
        assert_eq!(cue.opacity(), 1.);
        assert_eq!(cue.poll(start), (false, Some(Duration::from_millis(3520))));
        assert_eq!(cue.poll(deadline - FADE).1, Some(FRAME));
        assert_eq!(cue.opacity(), 1.);
        assert!(cue.poll(deadline - FADE / 2).0);
        assert_eq!(cue.opacity(), 0.5);
        assert_eq!(cue.poll(deadline), (true, None));
        assert_eq!(cue.opacity(), 0.);
        assert_eq!(cue.poll(deadline + FRAME), (false, None));
    }

    #[test]
    fn held_pixels_do_not_recompute_or_rearm_and_restored_hold_is_bounded() {
        let now = Instant::now();
        let deadline = now + FADE;
        let mut cue = Visual::default();
        cue.adopt(Target::Live(deadline), false, None, now);
        cue.poll(now + FADE / 2);
        cue.adopt(Target::Held(47), true, Some(0.625), now + FADE);
        assert_eq!(cue.opacity(), 0.625);
        assert_eq!(cue.poll(now + Duration::from_secs(20)), (false, None));
        cue.adopt(Target::Held(4000), true, Some(1.), now);
        assert_eq!(cue.opacity(), 0.625);
        cue.adopt(
            Target::Live(deadline + Duration::from_secs(4)),
            true,
            Some(0.625),
            now,
        );
        assert_eq!(cue.opacity(), 1.);
        cue.adopt(Target::Absent, false, None, now);
        assert_eq!(cue.opacity(), 0.);
        assert_eq!(cue.poll(now), (false, None));
        let mut restored = Visual::default();
        restored.adopt(Target::Held(240), false, None, now);
        assert_eq!(restored.opacity(), 0.5);
        assert_eq!(restored.poll(now + Duration::from_secs(99)), (false, None));
        restored.adopt(Target::Absent, true, None, now);
        assert_eq!(restored.opacity(), 0.);
    }

    #[test]
    fn repeated_status_cannot_extend_live_but_explicit_new_cue_can() {
        let now = Instant::now();
        let prior = Target::Live(now + Duration::from_millis(1));
        let later = Target::Live(now + Duration::from_secs(4));
        assert_eq!(prior.accept(later, false), prior);
        assert_eq!(later.accept(prior, false), prior);
        assert_eq!(prior.accept(later, true), later);
        assert_eq!(prior.accept(Target::Absent, false), Target::Absent);
        let mut cue = Visual::default();
        cue.adopt(prior, false, None, now + FRAME);
        assert_eq!(cue.opacity(), 0.);
        assert_eq!(cue.poll(now + FRAME), (false, None));
    }
}
