//! Comparing a capture with an expected image.
//!
//! The GPUI-free comparison lives in `fluent-atlas` and is re-exported here
//! unchanged, so that a caller of `fluent_snapshot::compare` need not know
//! which crate it comes from. What needs GPUI types stays: [`compare_probes`]
//! reads a [`Capture`](crate::Capture) and a
//! [`Reference`](crate::reference::Reference).

pub use fluent_atlas::compare::*;

/// Reads each probe from a capture and from a reference image of the same
/// case: the comparison of structure alone, with every text pixel left out by
/// construction.
///
/// Both images locate the specimen themselves — a [`Capture`](crate::Capture)
/// by its `origin`, a [`Reference`](crate::reference::Reference) by the inset
/// the capture script recorded — so the two need not be cropped alike.
pub fn compare_probes(
    actual: &crate::Capture,
    expected: &crate::reference::Reference,
    probes: &[Probe],
) -> Vec<ProbeResult> {
    probes
        .iter()
        .map(|probe| ProbeResult {
            probe: probe.clone(),
            actual: actual.pixel(probe.x, probe.y),
            expected: expected.pixel(probe.x, probe.y),
        })
        .collect()
}
