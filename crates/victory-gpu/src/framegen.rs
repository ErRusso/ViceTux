// SPDX-License-Identifier: GPL-3.0-or-later
//! `VICTORY_FSR_FG=1` (#8): the frame-generation probe, and nothing else.
//! There is no interpolation in the layer (`docs/frame-generation.md`). With
//! the switch:
//!
//! - when the swap chain is made, what DXGI says through it: whether
//!   presents may tear (`DXGI_FEATURE_PRESENT_ALLOW_TEARING`), and whether
//!   the swap chain the layer holds has a frame-latency waitable object and
//!   a maximum frame latency to read (`IDXGISwapChain2`). One line each,
//!   once; nothing is set;
//! - once a second, the present latency of the frames of that second: from
//!   the title's first submission of a frame to the end of its present,
//!   median and 95th percentile, in milliseconds. Measured on the CPU's
//!   clock, the proxy #8 names (submit to present), not light out of the
//!   screen.
//!
//! Unset: none of it, one cached check per submission and per present.
//! Another value: one warning, then off.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

/// What `VICTORY_FSR_FG` says: on, and whether it was a value it does not
/// know.
fn parse(value: Option<&std::ffi::OsStr>) -> (bool, bool) {
    match value.map(|v| v.to_str().map(str::trim)) {
        None => (false, false),
        Some(Some("1")) => (true, false),
        Some(_) => (false, true),
    }
}

/// Whether the probe runs. Read once.
pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let value = std::env::var_os("VICTORY_FSR_FG");
        let (on, unknown) = parse(value.as_deref());
        if unknown {
            tracing::warn!(?value, "VICTORY_FSR_FG is not 1: off");
        }
        on
    })
}

/// When the title's first submission since the last present came
/// ([`crate::host::now_us`] plus one; 0: none yet).
static FIRST: AtomicU64 = AtomicU64::new(0);

/// The present latencies of this second, microseconds.
static SAMPLES: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// The title submitted lists ([`on`]).
pub(crate) fn submitted() {
    let _ = FIRST.compare_exchange(
        0,
        crate::host::now_us() + 1,
        Ordering::Relaxed,
        Ordering::Relaxed,
    );
}

/// Held through the title's present ([`on`]): when it ends, the time since
/// the frame's first submission is a sample.
pub(crate) struct PresentTimer;

impl Drop for PresentTimer {
    fn drop(&mut self) {
        let first = FIRST.swap(0, Ordering::Relaxed);
        if first == 0 {
            return;
        }
        let us = (crate::host::now_us() + 1).saturating_sub(first);
        let mut samples = SAMPLES.lock().unwrap_or_else(|e| e.into_inner());
        if samples.len() < 4096 {
            samples.push(us.min(u64::from(u32::MAX)) as u32);
        }
    }
}

/// The median and the 95th percentile of `samples` (nearest rank), sorted
/// in place; `None` without any.
pub(crate) fn median_p95(samples: &mut [u32]) -> Option<(u32, u32)> {
    if samples.is_empty() {
        return None;
    }
    samples.sort_unstable();
    let rank = |p: usize| samples[(samples.len() * p).div_ceil(100).clamp(1, samples.len()) - 1];
    Some((rank(50), rank(95)))
}

/// Once a second, on the meter thread ([`on`]).
pub(crate) fn line() {
    if !on() {
        return;
    }
    let mut samples = std::mem::take(&mut *SAMPLES.lock().unwrap_or_else(|e| e.into_inner()));
    if let Some((median, p95)) = median_p95(&mut samples) {
        tracing::info!(
            "present latency median_ms={:.2} p95_ms={:.2} frames={} (the title's first submission of a frame to the end of its present)",
            f64::from(median) / 1000.0,
            f64::from(p95) / 1000.0,
            samples.len()
        );
    }
}

/// When the swap chain is made ([`on`]): what DXGI says through `factory`
/// and the swap chain the layer holds. Nothing is changed.
pub(crate) fn probe(
    factory: &windows::Win32::Graphics::Dxgi::IDXGIFactory2,
    swap_chain: &windows::Win32::Graphics::Dxgi::IDXGISwapChain3,
) {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::Graphics::Dxgi::*;
    use windows::core::{BOOL, Interface};
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        // SAFETY: plain queries of live objects, into values of ours.
        unsafe {
            let flags = swap_chain.GetDesc1().map_or(u32::MAX, |d| d.Flags);
            let tearing = match factory.cast::<IDXGIFactory5>() {
                Err(e) => format!("no IDXGIFactory5 ({e})"),
                Ok(f5) => {
                    let mut allow = BOOL(0);
                    match f5.CheckFeatureSupport(
                        DXGI_FEATURE_PRESENT_ALLOW_TEARING,
                        (&raw mut allow).cast(),
                        size_of::<BOOL>() as u32,
                    ) {
                        Ok(()) => format!("supported={}", allow.as_bool()),
                        Err(e) => format!("not answered ({e})"),
                    }
                }
            };
            tracing::info!(
                "frame generation probe: presents that tear: {tearing}; the layer's swap chain asks for it: {} (flags {flags:#x})",
                flags != u32::MAX && flags & DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING.0 as u32 != 0
            );
            let waitable = match swap_chain.cast::<IDXGISwapChain2>() {
                Err(e) => format!("no IDXGISwapChain2 ({e}): no waitable object, no SetMaximumFrameLatency"),
                Ok(s2) => {
                    let handle = s2.GetFrameLatencyWaitableObject();
                    let object = if handle.is_invalid() {
                        "none".to_string()
                    } else {
                        let _ = CloseHandle(handle);
                        "a handle".to_string()
                    };
                    let latency = match s2.GetMaximumFrameLatency() {
                        Ok(most) => format!("{most}"),
                        Err(e) => format!("not answered ({e})"),
                    };
                    format!(
                        "IDXGISwapChain2 present (SetMaximumFrameLatency there, not called); waitable object: {object}; \
                         maximum frame latency: {latency}; made with FRAME_LATENCY_WAITABLE_OBJECT: {}",
                        flags != u32::MAX && flags & DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT.0 as u32 != 0
                    )
                }
            };
            tracing::info!("frame generation probe: {waitable}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_is_one_or_off() {
        let read = |v: Option<&str>| parse(v.map(std::ffi::OsStr::new));
        assert_eq!(read(None), (false, false));
        assert_eq!(read(Some("1")), (true, false));
        for unknown in ["0", "", "2", "on"] {
            assert_eq!(read(Some(unknown)), (false, true), "{unknown:?}");
        }
    }

    /// Nearest-rank percentiles of measured latencies, in any order.
    #[test]
    fn median_and_p95_are_nearest_rank() {
        assert_eq!(median_p95(&mut []), None);
        assert_eq!(median_p95(&mut [7]), Some((7, 7)));
        let mut twenty: Vec<u32> = (1..=20).rev().map(|i| i * 1000).collect();
        // Median: the 10th of 20; 95th: the 19th.
        assert_eq!(median_p95(&mut twenty), Some((10_000, 19_000)));
        let mut slow_tail = vec![40_000; 19];
        slow_tail.push(250_000);
        assert_eq!(median_p95(&mut slow_tail), Some((40_000, 40_000)));
    }
}
