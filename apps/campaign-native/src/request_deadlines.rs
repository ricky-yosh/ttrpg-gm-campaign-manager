//! Bounded method-specific transport deadlines. The owned serial transport
//! selects a budget before queueing the request; one absolute deadline covers
//! pipe write and full response receive. Timeout remains uncertain, closes
//! the owned child and never retries. Local sticky Stop is independent.

use std::time::Duration;

const NORMAL_MAX: Duration = Duration::from_secs(30);
const FRAME_MAX: Duration = Duration::from_secs(90);
const PACKAGE_MAX: Duration = Duration::from_secs(120);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Class {
    /// Ordinary queries and mutations, including all control-only Stop and
    /// heartbeat messages, remain subject to the existing short deadline.
    Normal,
    /// Known methods that may prepare/return bounded full-sized public
    /// frames or raster payloads. No blanket prefix-based extension.
    Frame,
    /// Explicit package/recovery I/O may validate a bounded complete
    /// authoring snapshot or assets. Never inferred from caller text.
    Package,
}
pub(crate) fn classify(method: &str) -> Class {
    match method {
        "presentation.status"
        | "presentation.live"
        | "presentation.stage"
        | "presentation.play"
        | "presentation.pause"
        | "presentation.resume"
        | "presentation.discard"
        | "presentation.tabs.apply"
        | "presentation.layers.apply"
        | "asset.prepareImage"
        | "asset.import"
        | "map.get"
        | "map.create"
        | "map.update"
        | "map.fog.paint"
        | "map.configure"
        | "map.calibrate"
        | "map.visibility.set"
        | "map.visibility.setTitle"
        | "scene.get"
        | "scene.create"
        | "scene.update" => Class::Frame,
        "campaign.inspect"
        | "campaign.open"
        | "campaign.save"
        | "campaign.saveCopy"
        | "recovery.checkpoint"
        | "recovery.inspect"
        | "recovery.restore" => Class::Package,
        _ => Class::Normal,
    }
}

/// Hard maxima keep extensions finite even in scaled tests. These are engineering caps,
/// NOT a performance budget or a guaranteed service latency.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Policy {
    normal: Duration,
    frame: Duration,
    package: Duration,
}
impl Default for Policy {
    fn default() -> Self {
        Self {
            normal: NORMAL_MAX,
            frame: FRAME_MAX,
            package: PACKAGE_MAX,
        }
    }
}
impl Policy {
    #[cfg(test)]
    pub(crate) fn bounded(
        normal: Duration,
        frame: Duration,
        package: Duration,
    ) -> Result<Self, &'static str> {
        if normal.is_zero()
            || normal > NORMAL_MAX
            || frame < normal
            || frame > FRAME_MAX
            || package < frame
            || package > PACKAGE_MAX
        {
            return Err("Invalid bounded native transport deadline policy.");
        }
        Ok(Self {
            normal,
            frame,
            package,
        })
    }
    pub(crate) fn timeout(&self, method: &str) -> Duration {
        match classify(method) {
            Class::Normal => self.normal,
            Class::Frame => self.frame,
            Class::Package => self.package,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_explicit_known_heavy_methods_receive_extension() {
        let p = Policy::default();
        for method in [
            "presentation.stage",
            "presentation.resume",
            "presentation.live",
            "map.get",
            "scene.update",
            "asset.prepareImage",
        ] {
            assert_eq!(classify(method), Class::Frame);
            assert_eq!(p.timeout(method), Duration::from_secs(90));
        }
        for method in [
            "campaign.open",
            "campaign.inspect",
            "campaign.saveCopy",
            "recovery.restore",
        ] {
            assert_eq!(classify(method), Class::Package);
            assert_eq!(p.timeout(method), Duration::from_secs(120));
        }
        for method in [
            "presentation.stop",
            "presentation.control",
            "presentation.heartbeat",
            "workspace.apply",
            "knowledge.set",
            "session.visit.record",
            "presentation.futureHeavyMethod",
            "campaign.saveCopy.extra",
            "asset.unknown",
            "unknown",
        ] {
            assert_eq!(classify(method), Class::Normal);
            assert_eq!(p.timeout(method), Duration::from_secs(30));
        }
    }
    #[test]
    fn invalid_or_unbounded_extension_rejected_small_test_policy_supported() {
        let s = Duration::from_secs;
        assert!(Policy::bounded(Duration::ZERO, s(90), s(120)).is_err());
        assert!(Policy::bounded(s(31), s(90), s(120)).is_err());
        assert!(Policy::bounded(s(30), s(29), s(120)).is_err());
        assert!(Policy::bounded(s(30), s(91), s(120)).is_err());
        assert!(Policy::bounded(s(30), s(90), s(89)).is_err());
        assert!(Policy::bounded(s(30), s(90), s(121)).is_err());
        let p = Policy::bounded(
            Duration::from_millis(30),
            Duration::from_millis(90),
            Duration::from_millis(120),
        )
        .unwrap();
        assert_eq!(p.timeout("presentation.stop"), Duration::from_millis(30));
        assert_eq!(p.timeout("presentation.stage"), Duration::from_millis(90));
        assert_eq!(p.timeout("campaign.save"), Duration::from_millis(120));
    }
}
