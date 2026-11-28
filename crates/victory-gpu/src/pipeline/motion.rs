// SPDX-License-Identifier: GPL-3.0-or-later
//! `VICTORY_FSR=1` (#7): the motion-vector gate, and nothing else. The layer
//! has no upscaler: the title renders below its output size and upscales
//! itself (its own upscaler, or AMD FidelityFX with a jitter sequence on
//! Series S; `victory-loader`'s `resolution.rs`), and the frame it presents
//! is that upscaled output (`docs/upscaling.md`). What this does is look at
//! every pipeline the title creates and say, once each, the programs whose
//! names mark a velocity, motion-vector, jitter, temporal anti-aliasing or
//! FidelityFX pass, and the graphics passes that write a second colour
//! target in the usual form of motion vectors (`R16G16_FLOAT`). Unset: not
//! looked at. Another value: one warning, not looked at.

use std::collections::BTreeSet;
use std::sync::{Mutex, OnceLock};

use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT, DXGI_FORMAT_R16G16_FLOAT};

use super::Shader;
use super::host::GraphicsState;

/// Parts of program names that mark the passes looked for.
pub(super) const MARKERS: [&str; 10] = [
    "Velocity",
    "MotionVector",
    "MotionVec",
    "Jitter",
    "TemporalAA",
    "TAA",
    "Ffx",
    "FFX",
    "Fsr",
    "FSR",
];

/// Lines said at most.
const MOST: usize = 64;

/// What `VICTORY_FSR` says: whether to look, and whether its value was one
/// it does not know.
fn parse(value: Option<&std::ffi::OsStr>) -> (bool, bool) {
    match value.map(|v| v.to_str().map(str::trim)) {
        None => (false, false),
        Some(Some("1")) => (true, false),
        Some(_) => (false, true),
    }
}

/// Whether the pipelines are looked at. Read once.
pub(super) fn scanning() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let value = std::env::var_os("VICTORY_FSR");
        let (on, unknown) = parse(value.as_deref());
        if unknown {
            tracing::warn!(?value, "VICTORY_FSR is not 1: off");
        }
        if on {
            tracing::info!(
                "VICTORY_FSR=1: no upscaler in the layer (the title renders below its output and upscales itself; docs/upscaling.md); \
                 the title's pipelines are looked at for motion-vector passes, each said once"
            );
        }
        on
    })
}

/// The names in `container` that hold one of [`MARKERS`]: each the run of
/// name characters around the marker, with the marker, in order, each once.
pub(super) fn marked(container: &[u8]) -> Vec<(&'static str, String)> {
    let part = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b':';
    let mut found: Vec<(&'static str, String)> = Vec::new();
    for marker in MARKERS {
        let m = marker.as_bytes();
        let mut at = 0;
        while let Some(i) = container[at..].windows(m.len()).position(|w| w == m) {
            let hit = at + i;
            let start = container[..hit]
                .iter()
                .rposition(|&b| !part(b))
                .map_or(0, |p| p + 1);
            let end = container[hit..]
                .iter()
                .position(|&b| !part(b))
                .map_or(container.len(), |p| hit + p);
            let name = String::from_utf8_lossy(&container[start..end.min(start + 96)]).into_owned();
            if !found.iter().any(|(_, n)| *n == name) {
                found.push((marker, name));
            }
            at = end.max(hit + 1);
        }
    }
    found.sort_by(|a, b| a.1.cmp(&b.1));
    found
}

/// Of a pass's `count` colour targets in `formats`, the first after the
/// first in the form motion vectors usually take; `None` with fewer than two.
pub(super) fn motion_target(formats: &[DXGI_FORMAT], count: u32) -> Option<usize> {
    let count = (count as usize).min(formats.len());
    (count >= 2)
        .then(|| (1..count).find(|&i| formats[i] == DXGI_FORMAT_R16G16_FLOAT))
        .flatten()
}

/// Looks at a pipeline the title created ([`scanning`] on).
pub(super) fn scan(
    shaders: &[std::sync::Arc<Shader>],
    graphics: Option<&GraphicsState>,
    key: &str,
) {
    static SAID: Mutex<(BTreeSet<String>, usize)> = Mutex::new((BTreeSet::new(), 0));
    let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
    for s in shaders {
        for (marker, name) in marked(&s.container) {
            if said.1 < MOST && said.0.insert(name.clone()) {
                said.1 += 1;
                tracing::info!(stage = s.stage, shader = %s.hash, marker, "motion-vector gate: a program named {name}");
            }
        }
    }
    if let Some(g) = graphics
        && let Some(target) = motion_target(&g.targets.RTFormats, g.targets.NumRenderTargets)
        && said.1 < MOST
        && said.0.insert(key.to_owned())
    {
        said.1 += 1;
        let formats: Vec<i32> = g.targets.RTFormats[..g.targets.NumRenderTargets.min(8) as usize]
            .iter()
            .map(|f| f.0)
            .collect();
        tracing::info!(
            pipeline = key,
            target,
            ?formats,
            "motion-vector gate: a pass writes {} colour targets, target {target} as R16G16_FLOAT (the usual form of motion vectors)",
            g.targets.NumRenderTargets
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Dxgi::Common::{
        DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_R11G11B10_FLOAT,
    };

    #[test]
    fn the_switch_is_one_or_off() {
        let read = |v: Option<&str>| parse(v.map(std::ffi::OsStr::new));
        assert_eq!(read(None), (false, false));
        assert_eq!(read(Some("1")), (true, false));
        for unknown in ["0", "", "2", "yes"] {
            assert_eq!(read(Some(unknown)), (false, true), "{unknown:?}");
        }
    }

    /// Synthetic containers: the names around a marker come out whole, each
    /// once, and names without one do not.
    #[test]
    fn marked_names_come_out_whole() {
        let container = b"DXBC\0\x01CS_VelocityDilate\0PS_GBuffer\0CS_FfxFsr2Accumulate\0CS_VelocityDilate\0Lit:TAA_Resolve\x02";
        let found = marked(container);
        let names: Vec<&str> = found.iter().map(|f| f.1.as_str()).collect();
        assert_eq!(
            names,
            [
                "CS_FfxFsr2Accumulate",
                "CS_VelocityDilate",
                "Lit:TAA_Resolve"
            ]
        );
        assert!(
            found
                .iter()
                .any(|f| f == &("Velocity", "CS_VelocityDilate".into()))
        );
        assert!(marked(b"DXBC\0PS_GBuffer\0CS_RTDistantShadowTrace\0").is_empty());
    }

    #[test]
    fn a_second_target_in_rg16f_is_one_for_motion_vectors() {
        let f = |v: &[DXGI_FORMAT]| {
            let mut a = [DXGI_FORMAT(0); 8];
            a[..v.len()].copy_from_slice(v);
            a
        };
        let gbuffer = f(&[
            DXGI_FORMAT_R8G8B8A8_UNORM,
            DXGI_FORMAT_R11G11B10_FLOAT,
            DXGI_FORMAT_R16G16_FLOAT,
        ]);
        assert_eq!(motion_target(&gbuffer, 3), Some(2));
        // Counted targets only; one target alone is not a second one.
        assert_eq!(motion_target(&gbuffer, 2), None);
        assert_eq!(motion_target(&f(&[DXGI_FORMAT_R16G16_FLOAT]), 1), None);
    }
}
