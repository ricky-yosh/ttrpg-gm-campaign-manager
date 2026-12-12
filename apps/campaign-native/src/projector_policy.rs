//! Session-local projector policy. The native adapter, not this policy,
//! obtains actual displays and window placement from Rune's UI thread.
//! Never use a primary-monitor fallback when projector output is selected.
//! A compositor may move a window before notifying us; this policy cannot
//! promise a zero-transient physical hotplug guarantee.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum MonitorId {
    /// Include unidentifiable displays in overlap checks, but never target them.
    Unknown,
    X11Crtc(u32),
    X11Output(u32),
    Windows(isize),
    MacOs(u32),
    Wayland(u32),
}

/// The pinned Rune monitor enumeration may hide mirrored secondaries. Use
/// the already-locked platform binding to query the actual mirror set, never
/// assuming a single reported monitor is an extended display.
pub(crate) fn mac_display_unusable(id: u32) -> bool {
    #[cfg(target_os = "macos")]
    {
        let display = core_graphics::display::CGDisplay::new(id);
        !display.is_active() || display.is_in_mirror_set()
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = id;
        false
    }
}

/// The desktop-wide coordinate space used for topology, not the backing
/// pixels used by Rune's window placement and renderer. On macOS physical
/// origins are scaled separately per display and must never be compared
/// across displays of different scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum TopologyBounds {
    DesktopPixels,
    MacGlobalPoints([f64; 4]),
    Unknown,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Monitor {
    pub id: MonitorId,
    /// Physical origin in the selected display's own scale.
    pub origin: (i32, i32),
    /// Backing pixel dimensions, used for full-coverage blank/placement checks.
    pub size: (u32, u32),
    pub scale: f64,
    pub bounds: TopologyBounds,
}

impl Monitor {
    fn topology_rect(&self) -> Option<[f64; 4]> {
        let rect = match self.bounds {
            TopologyBounds::DesktopPixels if !matches!(self.id, MonitorId::MacOs(_)) => [
                f64::from(self.origin.0),
                f64::from(self.origin.1),
                f64::from(self.size.0),
                f64::from(self.size.1),
            ],
            TopologyBounds::MacGlobalPoints(rect) if matches!(self.id, MonitorId::MacOs(_)) => {
                // The pin's Cocoa monitor converts logical bounds to physical
                // pixels with per-monitor scale and rounding. Reject stale,
                // invalid or inconsistent coordinate observations rather than
                // relaxing exact physical coverage requirements.
                if !self.scale.is_finite()
                    || self.scale <= 0.0
                    || (rect[0] * self.scale).round() != f64::from(self.origin.0)
                    || (rect[1] * self.scale).round() != f64::from(self.origin.1)
                    || (rect[2] * self.scale).round() != f64::from(self.size.0)
                    || (rect[3] * self.scale).round() != f64::from(self.size.1)
                {
                    return None;
                }
                rect
            }
            _ => return None,
        };
        let [x, y, w, h] = rect;
        (rect.iter().all(|v| v.is_finite())
            && w > 0.0
            && h > 0.0
            && (x + w).is_finite()
            && (y + h).is_finite())
        .then_some(rect)
    }

    /// Rune's logical positioning API avoids ambiguity when different Mac
    /// screens' physical rectangles appear to overlap. Other platforms keep
    /// their previously verified physical positioning.
    pub(crate) fn logical_start_position(&self) -> Option<(f64, f64)> {
        if !matches!(self.bounds, TopologyBounds::MacGlobalPoints(_)) {
            return None;
        }
        let [x, y, _, _] = self.topology_rect()?;
        Some((x, y))
    }

    fn supported(&self) -> bool {
        !matches!(self.id, MonitorId::Wayland(_) | MonitorId::Unknown)
            && self.size.0 > 0
            && self.size.1 > 0
            && self.scale.is_finite()
            && self.scale > 0.0
            && self.topology_rect().is_some()
    }

    fn overlaps(&self, other: &Self) -> bool {
        // Unknown topology, or mixing global points with desktop physical
        // pixels, cannot establish a unique target. In particular an
        // unidentified Mac display must not be silently dropped.
        if matches!(self.bounds, TopologyBounds::MacGlobalPoints(_))
            != matches!(other.bounds, TopologyBounds::MacGlobalPoints(_))
        {
            return true;
        }
        let (Some([x, y, w, h]), Some([ox, oy, ow, oh])) =
            (self.topology_rect(), other.topology_rect())
        else {
            return true;
        };
        x < ox + ow && ox < x + w && y < oy + oh && oy < y + h
    }
}

impl Monitor {
    pub(crate) fn matches_placement(&self, actual: Placement) -> bool {
        actual.monitor == self.id
            && actual.content_origin == self.origin
            && actual.content_size == self.size
            && actual.full_screen
            && !actual.minimized
    }
    fn contains_placement(&self, actual: Placement) -> bool {
        let (x, y) = (
            i64::from(actual.content_origin.0),
            i64::from(actual.content_origin.1),
        );
        let (ox, oy) = (i64::from(self.origin.0), i64::from(self.origin.1));
        actual.monitor == self.id
            && !actual.minimized
            && actual.content_size.0 > 0
            && actual.content_size.1 > 0
            && x >= ox
            && y >= oy
            && x + i64::from(actual.content_size.0) <= ox + i64::from(self.size.0)
            && y + i64::from(actual.content_size.1) <= oy + i64::from(self.size.1)
    }
}

/// Two-step blank-only placement handshake. Actual fullscreen is requested
/// only after the native window is observed on the selected display. A wrong
/// or not-yet-settled observation never authorizes even a single public frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StartupAction {
    Wait,
    EnterFullscreen,
    Confirmed,
    Failed,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StartupPhase {
    Positioning,
    EnteringFullscreen,
    Complete,
    Failed,
}
#[derive(Debug)]
pub(crate) struct Startup {
    target: Monitor,
    deadline: std::time::Instant,
    phase: StartupPhase,
}
impl Startup {
    pub(crate) const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(8);
    pub(crate) fn new(target: Monitor, now: std::time::Instant) -> Result<Self, &'static str> {
        if !target.supported() {
            return Err("Selected monitor cannot be verified.");
        }
        Ok(Self {
            target,
            deadline: now
                .checked_add(Self::TIMEOUT)
                .ok_or("Projector deadline unavailable.")?,
            phase: StartupPhase::Positioning,
        })
    }
    pub(crate) fn observe(
        &mut self,
        actual: Observation,
        now: std::time::Instant,
        full_size_blank_drawn: bool,
    ) -> StartupAction {
        if self.phase == StartupPhase::Complete {
            return StartupAction::Confirmed;
        }
        if self.phase == StartupPhase::Failed || now >= self.deadline {
            self.phase = StartupPhase::Failed;
            return StartupAction::Failed;
        }
        if let Observation::Placed(placement) = actual {
            if self.target.matches_placement(placement) && full_size_blank_drawn {
                self.phase = StartupPhase::Complete;
                return StartupAction::Confirmed;
            }
            if self.phase == StartupPhase::Positioning
                && !placement.full_screen
                && self.target.contains_placement(placement)
            {
                self.phase = StartupPhase::EnteringFullscreen;
                return StartupAction::EnterFullscreen;
            }
        }
        StartupAction::Wait
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Output {
    Windowed,
    Projector(Monitor),
    /// Invalidated selection requires explicit new choice.
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Ticket(u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Observation {
    /// Initial placement has not yet settled. Keep window blank.
    Pending,
    /// Authoritative observed geometry, not requested settings.
    Placed(Placement),
    /// Native window closed or placement cannot be queried on this backend.
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Placement {
    pub monitor: MonitorId,
    pub content_origin: (i32, i32),
    pub content_size: (u32, u32),
    pub full_screen: bool,
    pub minimized: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Decision {
    /// Stale native callback or worker completion: ignore.
    Stale,
    /// Never fill public pixels until placement confirms.
    Blank,
    /// May adopt the independently validated public projection.
    Show,
    /// Clear pixels/close immediately, then queue the existing sticky Stop.
    Stop,
}

#[derive(Debug)]
pub(crate) struct Policy {
    output: Output,
    generation: u64,
    active: bool,
    verified: bool,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            output: Output::Windowed,
            generation: 0,
            active: false,
            verified: false,
        }
    }
}

impl Policy {
    pub(crate) fn output(&self) -> &Output {
        &self.output
    }

    pub(crate) fn matches_unique(target: &Monitor, monitors: &[Monitor]) -> bool {
        target.supported()
            && monitors.iter().filter(|m| m.id == target.id).count() == 1
            && monitors.iter().any(|m| m == target)
            && !monitors.iter().any(|m| {
                m.id != target.id
                    && (target.overlaps(m)
                            // Rune's immediate placement callback exposes the
                            // display's physical tuple and scale, not its ID.
                            // Require that descriptor be unique too; the GM's
                            // live handle observation separately verifies ID.
                            || (target.origin == m.origin
                                && target.size == m.size
                                && target.scale == m.scale))
            })
    }

    fn next_generation(&mut self) -> Result<(), &'static str> {
        self.generation = self
            .generation
            .checked_add(1)
            .ok_or("Output generation exhausted.")?;
        Ok(())
    }

    /// Selection is deliberate and only allowed while stopped. The adapter
    /// must supply the fresh native inventory, not a stale dropdown list.
    pub(crate) fn choose_projector(
        &mut self,
        target: Monitor,
        monitors: &[Monitor],
    ) -> Result<(), &'static str> {
        if self.active {
            return Err("Stop presentation before changing output.");
        }
        if !Self::matches_unique(&target, monitors) {
            return Err("Selected monitor is unavailable, unsupported or ambiguous.");
        }
        self.next_generation()?;
        self.output = Output::Projector(target);
        Ok(())
    }

    pub(crate) fn choose_windowed(&mut self) -> Result<(), &'static str> {
        if self.active {
            return Err("Stop presentation before changing output.");
        }
        self.next_generation()?;
        self.output = Output::Windowed;
        Ok(())
    }

    /// Start a new output attempt before dispatching Play. A projector's
    /// initial window must be blank. On errors, never open a local fallback.
    pub(crate) fn start(&mut self, monitors: &[Monitor]) -> Result<Ticket, &'static str> {
        if self.active {
            return Err("Output already active.");
        }
        if let Output::Projector(target) = &self.output {
            if !Self::matches_unique(target, monitors) {
                self.output = Output::Unavailable;
                return Err("Selected monitor changed. Choose output again.");
            }
        } else if self.output == Output::Unavailable {
            return Err("Choose output again.");
        }
        self.next_generation()?;
        self.active = true;
        self.verified = matches!(self.output, Output::Windowed);
        Ok(Ticket(self.generation))
    }

    /// Stop intent, external close or failed host: revoke all pending
    /// publication immediately. A new explicit start gets a new ticket.
    pub(crate) fn stop(&mut self) {
        self.active = false;
        self.verified = false;
    }

    fn invalidate(&mut self) -> Decision {
        self.output = Output::Unavailable;
        let active = self.active;
        self.stop();
        if active {
            Decision::Stop
        } else {
            Decision::Blank
        }
    }

    /// A native verification failure cannot silently migrate to another output.
    pub(crate) fn fail_target(&mut self) -> Decision {
        self.invalidate()
    }
    pub(crate) fn removed(&mut self, id: MonitorId) -> Decision {
        if matches!(&self.output,Output::Projector(target) if target.id==id) {
            self.invalidate()
        } else if self.active && self.verified {
            Decision::Show
        } else {
            Decision::Blank
        }
    }

    fn current(&self, ticket: Ticket) -> bool {
        self.active && ticket.0 == self.generation
    }

    /// Called for each native display event, before publication adoption.
    /// Changes to target geometry/scale, disappearance, duplicate identity,
    /// or overlapping monitor bounds invalidate; unrelated additions are OK.
    pub(crate) fn topology(&mut self, monitors: &[Monitor]) -> Decision {
        if let Output::Projector(target) = &self.output
            && !Self::matches_unique(target, monitors)
        {
            return self.invalidate();
        }
        if self.active && self.verified {
            Decision::Show
        } else {
            Decision::Blank
        }
    }

    /// Passing Pending does not certify output. A settled mismatch or
    /// fullscreen exit is terminal even before the first frame is adopted.
    pub(crate) fn observe(
        &mut self,
        ticket: Ticket,
        observation: Observation,
        monitors: &[Monitor],
    ) -> Decision {
        if !self.current(ticket) {
            return Decision::Stale;
        }
        if self.topology(monitors) == Decision::Stop {
            return Decision::Stop;
        }
        match &self.output {
            Output::Windowed => {
                if observation == Observation::Unavailable {
                    self.stop();
                    Decision::Stop
                } else {
                    Decision::Show
                }
            }
            Output::Unavailable => Decision::Stop,
            Output::Projector(target) => match observation {
                Observation::Pending if !self.verified => Decision::Blank,
                Observation::Placed(actual) if target.matches_placement(actual) => {
                    self.verified = true;
                    Decision::Show
                }
                _ => self.invalidate(),
            },
        }
    }

    /// Worker result adoption must additionally check its existing host,
    /// campaign and revision guards. Never restart a revoked output ticket.
    pub(crate) fn publication(&self, ticket: Ticket) -> Decision {
        if !self.current(ticket) {
            Decision::Stale
        } else if self.verified {
            Decision::Show
        } else {
            Decision::Blank
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor(id: u32, origin: (i32, i32)) -> Monitor {
        Monitor {
            id: MonitorId::X11Crtc(id),
            origin,
            size: (1920, 1080),
            scale: 1.0,
            bounds: TopologyBounds::DesktopPixels,
        }
    }

    fn placement(monitor: &Monitor) -> Observation {
        Observation::Placed(Placement {
            monitor: monitor.id,
            content_origin: monitor.origin,
            content_size: monitor.size,
            full_screen: true,
            minimized: false,
        })
    }

    #[test]
    fn deliberate_windowed_default_and_selection_while_stopped_only() {
        let mut policy = Policy::default();
        assert_eq!(policy.output(), &Output::Windowed);
        let local = policy.start(&[]).unwrap();
        assert_eq!(policy.publication(local), Decision::Show);
        let display = monitor(1, (0, 0));
        assert!(
            policy
                .choose_projector(display.clone(), std::slice::from_ref(&display))
                .is_err()
        );
        assert!(policy.choose_windowed().is_err());
        policy.stop();
        assert_eq!(policy.publication(local), Decision::Stale);
        policy
            .choose_projector(display.clone(), std::slice::from_ref(&display))
            .unwrap();
        assert_eq!(policy.output(), &Output::Projector(display));
    }

    #[test]
    fn explicit_negative_origin_target_blank_until_verified_fullscreen() {
        let mut policy = Policy::default();
        let target = monitor(2, (-1920, 0));
        let monitors = [monitor(1, (0, 0)), target.clone()];
        policy.choose_projector(target.clone(), &monitors).unwrap();
        let ticket = policy.start(&monitors).unwrap();
        assert_eq!(policy.publication(ticket), Decision::Blank);
        assert_eq!(
            policy.observe(ticket, Observation::Pending, &monitors),
            Decision::Blank
        );
        assert_eq!(policy.publication(ticket), Decision::Blank);
        assert_eq!(
            policy.observe(ticket, placement(&target), &monitors),
            Decision::Show
        );
        assert_eq!(policy.publication(ticket), Decision::Show);
    }

    #[test]
    fn wrong_monitor_even_same_geometry_and_fullscreen_loss_fail_closed() {
        let target = monitor(2, (1920, 0));
        let monitors = [monitor(1, (0, 0)), target.clone()];
        let Observation::Placed(correct) = placement(&target) else {
            unreachable!()
        };
        for bad in [
            Placement {
                monitor: monitors[0].id,
                ..correct
            },
            Placement {
                full_screen: false,
                ..correct
            },
            Placement {
                minimized: true,
                ..correct
            },
            Placement {
                content_size: (1919, 1080),
                ..correct
            },
            Placement {
                content_origin: (1921, 0),
                ..correct
            },
        ] {
            let mut policy = Policy::default();
            policy.choose_projector(target.clone(), &monitors).unwrap();
            let ticket = policy.start(&monitors).unwrap();
            assert_eq!(
                policy.observe(ticket, placement(&target), &monitors),
                Decision::Show
            );
            assert_eq!(
                policy.observe(ticket, Observation::Placed(bad), &monitors),
                Decision::Stop
            );
            assert_eq!(policy.output(), &Output::Unavailable);
            assert_eq!(policy.publication(ticket), Decision::Stale);
            assert!(policy.start(&monitors).is_err());
        }
    }

    #[test]
    fn disconnect_pending_play_and_reconnect_never_auto_fallback_or_adopt() {
        let target = monitor(2, (1920, 0));
        let monitors = [monitor(1, (0, 0)), target.clone()];
        let mut policy = Policy::default();
        policy.choose_projector(target.clone(), &monitors).unwrap();
        let delayed_play = policy.start(&monitors).unwrap();
        assert_eq!(policy.topology(&monitors[..1]), Decision::Stop);
        assert_eq!(policy.topology(&monitors), Decision::Blank);
        assert_eq!(policy.output(), &Output::Unavailable);
        assert_eq!(
            policy.observe(delayed_play, placement(&target), &monitors),
            Decision::Stale
        );
        assert!(policy.start(&monitors).is_err());
        policy.choose_projector(target.clone(), &monitors).unwrap();
        let fresh = policy.start(&monitors).unwrap();
        assert_ne!(delayed_play, fresh);
        assert_eq!(policy.publication(delayed_play), Decision::Stale);
        assert_eq!(
            policy.observe(fresh, placement(&target), &monitors),
            Decision::Show
        );
    }

    #[test]
    fn reject_ambiguous_mirrors_duplicate_ids_wayland_and_absent_targets() {
        let mut policy = Policy::default();
        let target = monitor(2, (1920, 0));
        assert!(policy.choose_projector(target.clone(), &[]).is_err());
        let mirror = monitor(3, target.origin);
        assert!(
            policy
                .choose_projector(target.clone(), &[target.clone(), mirror])
                .is_err()
        );
        assert!(
            policy
                .choose_projector(target.clone(), &[target.clone(), target.clone()])
                .is_err()
        );
        let wayland = Monitor {
            id: MonitorId::Wayland(4),
            ..target.clone()
        };
        assert!(
            policy
                .choose_projector(wayland.clone(), &[wayland])
                .is_err()
        );
        policy
            .choose_projector(target.clone(), std::slice::from_ref(&target))
            .unwrap();
        let changed = Monitor {
            scale: 2.0,
            ..target
        };
        assert!(policy.start(&[changed]).is_err());
        assert_eq!(policy.output(), &Output::Unavailable);
    }

    #[test]
    fn platform_id_variants_and_unknown_overlap() {
        let mut policy = Policy::default();
        for id in [MonitorId::X11Output(1), MonitorId::Windows(isize::MAX)] {
            let target = Monitor {
                id,
                ..monitor(1, (0, 0))
            };
            policy
                .choose_projector(target.clone(), std::slice::from_ref(&target))
                .unwrap();
        }
        let target = monitor(1, (0, 0));
        let unidentified = Monitor {
            id: MonitorId::Unknown,
            ..target.clone()
        };
        assert!(
            policy
                .choose_projector(unidentified.clone(), std::slice::from_ref(&unidentified))
                .is_err()
        );
        assert!(
            policy
                .choose_projector(target.clone(), &[target, unidentified])
                .is_err()
        );
    }

    fn mac_monitor(id: u32, bounds: [f64; 4], scale: f64) -> Monitor {
        Monitor {
            id: MonitorId::MacOs(id),
            origin: (
                (bounds[0] * scale).round() as i32,
                (bounds[1] * scale).round() as i32,
            ),
            size: (
                (bounds[2] * scale).round() as u32,
                (bounds[3] * scale).round() as u32,
            ),
            scale,
            bounds: TopologyBounds::MacGlobalPoints(bounds),
        }
    }

    #[test]
    fn mac_mixed_scale_uses_global_points_not_apparently_overlapping_pixels() {
        let retina = mac_monitor(1, [0.0, 0.0, 1440.0, 900.0], 2.0);
        let projector = mac_monitor(2, [1440.0, 0.0, 1920.0, 1080.0], 1.0);
        // Physical origin of projector lies inside Retina backing pixels;
        // neither screen overlaps in CoreGraphics' global point space.
        assert!(projector.origin.0 < retina.origin.0 + retina.size.0 as i32);
        let monitors = [retina.clone(), projector.clone()];
        assert!(Policy::matches_unique(&retina, &monitors));
        assert!(Policy::matches_unique(&projector, &monitors));
        assert_eq!(projector.logical_start_position(), Some((1440.0, 0.0)));
        let above_left = mac_monitor(3, [-1440.0, -900.0, 1440.0, 900.0], 2.0);
        assert!(Policy::matches_unique(
            &above_left,
            &[retina, above_left.clone()]
        ));
        assert_eq!(above_left.logical_start_position(), Some((-1440.0, -900.0)));
    }

    #[test]
    fn mac_rejects_mirrors_inconsistent_and_unknown_topology() {
        let target = mac_monitor(1, [0.0, 0.0, 1440.0, 900.0], 2.0);
        let mirror = mac_monitor(2, [0.0, 0.0, 1440.0, 900.0], 1.0);
        assert!(!Policy::matches_unique(&target, &[target.clone(), mirror]));
        let partial_overlap = mac_monitor(2, [1439.0, 0.0, 1000.0, 900.0], 1.0);
        assert!(!Policy::matches_unique(
            &target,
            &[target.clone(), partial_overlap]
        ));
        let adjacent = mac_monitor(2, [1440.0, 0.0, 1920.0, 1080.0], 1.0);
        let unknown = Monitor {
            id: MonitorId::Unknown,
            bounds: TopologyBounds::Unknown,
            ..adjacent.clone()
        };
        assert!(!Policy::matches_unique(&target, &[target.clone(), unknown]));
        for bounds in [
            TopologyBounds::DesktopPixels,
            TopologyBounds::MacGlobalPoints([1440.0, f64::NAN, 1920.0, 1080.0]),
            TopologyBounds::MacGlobalPoints([1441.0, 0.0, 1920.0, 1080.0]),
            TopologyBounds::MacGlobalPoints([1440.0, 0.0, 0.0, 1080.0]),
        ] {
            let invalid = Monitor {
                bounds,
                ..adjacent.clone()
            };
            assert!(!Policy::matches_unique(
                &invalid,
                std::slice::from_ref(&invalid)
            ));
            assert!(!Policy::matches_unique(&target, &[target.clone(), invalid]));
        }
    }

    #[test]
    fn mac_startup_requires_backing_coverage_then_revokes_on_geometry_change() {
        let target = mac_monitor(1, [1920.0, 0.0, 1440.0, 900.0], 2.0);
        let other = mac_monitor(2, [0.0, 0.0, 1920.0, 1080.0], 1.0);
        let monitors = [other, target.clone()];
        let mut policy = Policy::default();
        policy.choose_projector(target.clone(), &monitors).unwrap();
        let ticket = policy.start(&monitors).unwrap();
        let now = std::time::Instant::now();
        let mut startup = Startup::new(target.clone(), now).unwrap();
        let Observation::Placed(correct) = placement(&target) else {
            unreachable!()
        };
        let windowed = Placement {
            full_screen: false,
            content_size: (720, 520),
            ..correct
        };
        assert_eq!(
            startup.observe(Observation::Placed(windowed), now, false),
            StartupAction::EnterFullscreen
        );
        // A rectangle covering only 1440x900 physical pixels is half the
        // target's true backing dimensions, not a full-screen confirmation.
        let point_sized = Placement {
            content_size: (1440, 900),
            ..correct
        };
        assert_eq!(
            startup.observe(Observation::Placed(point_sized), now, true),
            StartupAction::Wait
        );
        assert_eq!(
            startup.observe(placement(&target), now, false),
            StartupAction::Wait
        );
        assert_eq!(
            startup.observe(placement(&target), now, true),
            StartupAction::Confirmed
        );
        assert_eq!(
            policy.observe(ticket, placement(&target), &monitors),
            Decision::Show
        );
        let moved = mac_monitor(1, [1920.0, -900.0, 1440.0, 900.0], 2.0);
        assert_eq!(policy.topology(&[moved]), Decision::Stop);
        assert_eq!(policy.publication(ticket), Decision::Stale);
    }

    #[test]
    fn unrelated_topology_change_retains_verified_target_but_selected_change_stops() {
        let target = monitor(2, (1920, 0));
        let mut policy = Policy::default();
        policy
            .choose_projector(target.clone(), std::slice::from_ref(&target))
            .unwrap();
        let ticket = policy.start(std::slice::from_ref(&target)).unwrap();
        assert_eq!(
            policy.observe(ticket, placement(&target), std::slice::from_ref(&target)),
            Decision::Show
        );
        assert_eq!(
            policy.topology(&[target.clone(), monitor(1, (0, 0))]),
            Decision::Show
        );
        let changed = Monitor {
            origin: (3840, 0),
            ..target
        };
        assert_eq!(policy.topology(&[changed]), Decision::Stop);
        assert_eq!(policy.publication(ticket), Decision::Stale);
    }

    #[test]
    fn unavailable_or_unconfirmed_after_verification_stops_and_manual_stop_revokes() {
        let target = monitor(1, (0, 0));
        let monitors = [target.clone()];
        let mut policy = Policy::default();
        policy.choose_projector(target.clone(), &monitors).unwrap();
        let ticket = policy.start(&monitors).unwrap();
        assert_eq!(
            policy.observe(ticket, Observation::Unavailable, &monitors),
            Decision::Stop
        );
        policy.choose_projector(target.clone(), &monitors).unwrap();
        let ticket = policy.start(&monitors).unwrap();
        assert_eq!(
            policy.observe(ticket, placement(&target), &monitors),
            Decision::Show
        );
        assert_eq!(
            policy.observe(ticket, Observation::Pending, &monitors),
            Decision::Stop
        );
        policy.choose_windowed().unwrap();
        let ticket = policy.start(&monitors).unwrap();
        policy.stop();
        assert_eq!(policy.publication(ticket), Decision::Stale);
    }
    #[test]
    fn startup_waits_on_real_target_then_requests_fullscreen_once() {
        let start = std::time::Instant::now();
        let target = monitor(2, (-1920, 0));
        let other = monitor(1, (0, 0));
        let mut startup = Startup::new(target.clone(), start).unwrap();
        assert_eq!(
            startup.observe(Observation::Pending, start, true),
            StartupAction::Wait
        );
        assert_eq!(
            startup.observe(placement(&other), start, true),
            StartupAction::Wait
        );
        let windowed = Placement {
            monitor: target.id,
            content_origin: (-1800, 100),
            content_size: (640, 480),
            full_screen: false,
            minimized: false,
        };
        assert_eq!(
            startup.observe(Observation::Placed(windowed), start, true),
            StartupAction::EnterFullscreen
        );
        assert_eq!(
            startup.observe(Observation::Placed(windowed), start, true),
            StartupAction::Wait
        );
        assert_eq!(
            startup.observe(placement(&target), start, false),
            StartupAction::Wait
        );
        assert_eq!(
            startup.observe(placement(&target), start, true),
            StartupAction::Confirmed
        );
    }
    #[test]
    fn startup_deadline_never_certifies_late_or_wrong_monitor() {
        let start = std::time::Instant::now();
        let target = monitor(1, (0, 0));
        let mut startup = Startup::new(target.clone(), start).unwrap();
        assert_eq!(
            startup.observe(Observation::Unavailable, start, true),
            StartupAction::Wait
        );
        let deadline = start + Startup::TIMEOUT;
        assert_eq!(
            startup.observe(placement(&target), deadline, true),
            StartupAction::Failed
        );
        assert_eq!(
            startup.observe(placement(&target), deadline, true),
            StartupAction::Failed
        );
    }
}
