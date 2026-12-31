//! The two supported builds' radar sites and the hook trampolines.
//!
//! Three places show or use the altitude horizon for radar range:
//! - `Fleet_DetectionStrength` calls `Math_HorizonDistance` and then rejects `distance > XMM0`.
//!   We replace the `CALL Math_HorizonDistance` with the effective-range hook (observer altitude
//!   and `teleRadar` from `RSI`), so the comparison becomes `distance <= effective range`.
//! - `displayLables` draws the `RADAR_MAP_LABLE` circle around each fleet and clamps `teleRadar`
//!   with `MINSS XMM1, XMM8` (XMM8 = `Math_HorizonDistance(altitude, 9.0)`). We replace that
//!   `MINSS` with the effective-range hook (fleet altitude and `teleRadar` from `R13` in 1.163 /
//!   `R15` in 1.151) and write the result to `XMM1`.
//! - `MapMode_DrawRadarSweep` loads `XMM1 = teleRadar` and clamps it with `MINSS XMM1, XMM0`.
//!   We replace the load with the hook (altitude and `teleRadar` from `RCX`) plus `MOVAPS
//!   XMM1, XMM0`, and NOP the `MINSS`.
//!
//! Addresses below are image base `0x140000000`; the stored values are RVAs so they can go through
//! `patchy::ProcessModule`.

use patchy::{ReturnType, Trampoline};

/// One supported executable and its radar sites.
pub(crate) struct Target {
    /// Name used in the log.
    pub name: &'static str,
    /// RVA of `CALL Math_HorizonDistance` in `Fleet_DetectionStrength` (5 bytes).
    pub detection_site: usize,
    /// The vanilla relative-call bytes at `detection_site`.
    pub detection_bytes: [u8; 5],
    /// Address just after the replaced call (the `COMISS`).
    pub detection_continuation: usize,
    /// RVA of `MOVSS XMM1, [RCX + 0x4d0]` in `MapMode_DrawRadarSweep` (8 bytes).
    pub scope_load_site: usize,
    /// The vanilla load bytes at `scope_load_site`.
    pub scope_load_bytes: [u8; 8],
    /// Address just after the replaced load.
    pub scope_continuation: usize,
    /// RVA of `MINSS XMM1, XMM0` in `MapMode_DrawRadarSweep` (4 bytes).
    pub scope_minss_site: usize,
    /// The vanilla `MINSS XMM1, XMM0` bytes.
    pub scope_minss_bytes: [u8; 4],
    /// RVA of `MINSS XMM1, XMM8` in `displayLables`'s radar circle (5 bytes).
    pub label_minss_site: usize,
    /// The vanilla `MINSS XMM1, XMM8` bytes.
    pub label_minss_bytes: [u8; 5],
    /// Fleet-pointer argument setup bytes for the label hook (`R13` or `R15`).
    pub label_args: [u8; 18],
}

/// `NOP; NOP; NOP; NOP`: leave the scope range as the hooked result instead of clamping to horizon.
pub(crate) const SCOPE_MINSS_NOP: [u8; 4] = [0x90; 4];

/// `MOVSS XMM0, [R13+0x168]`; `MOVSS XMM1, [R13+0x4d0]` - 1.163 fleet altitude and radar range.
const LABEL_ARGS_163: [u8; 18] = [
    0xf3, 0x41, 0x0f, 0x10, 0x85, 0x68, 0x01, 0x00, 0x00, // MOVSS XMM0, [R13+0x168]
    0xf3, 0x41, 0x0f, 0x10, 0x8d, 0xd0, 0x04, 0x00, 0x00, // MOVSS XMM1, [R13+0x4d0]
];

/// `MOVSS XMM0, [R15+0x168]`; `MOVSS XMM1, [R15+0x4d0]` - 1.151 fleet altitude and radar range.
const LABEL_ARGS_151: [u8; 18] = [
    0xf3, 0x41, 0x0f, 0x10, 0x87, 0x68, 0x01, 0x00, 0x00, // MOVSS XMM0, [R15+0x168]
    0xf3, 0x41, 0x0f, 0x10, 0x8f, 0xd0, 0x04, 0x00, 0x00, // MOVSS XMM1, [R15+0x4d0]
];

pub(crate) const TARGETS: [Target; 2] = [
    Target {
        name: "Steam 1.163",
        detection_site: 0x23797c,
        detection_bytes: [0xe8, 0x0f, 0x30, 0xfe, 0xff],
        detection_continuation: 0x1_4023_7981,
        scope_load_site: 0x314349,
        scope_load_bytes: [0xf3, 0x0f, 0x10, 0x89, 0xd0, 0x04, 0x00, 0x00],
        scope_continuation: 0x1_4031_4351,
        scope_minss_site: 0x31435e,
        scope_minss_bytes: [0xf3, 0x0f, 0x5d, 0xc8],
        label_minss_site: 0x10b308,
        label_minss_bytes: [0xf3, 0x41, 0x0f, 0x5d, 0xc8],
        label_args: LABEL_ARGS_163,
    },
    Target {
        name: "Steam 1.151",
        detection_site: 0x2198ec,
        detection_bytes: [0xe8, 0x4f, 0x3d, 0xfe, 0xff],
        detection_continuation: 0x1_4021_98f1,
        scope_load_site: 0x2e9279,
        scope_load_bytes: [0xf3, 0x0f, 0x10, 0x89, 0xd0, 0x04, 0x00, 0x00],
        scope_continuation: 0x1_402e_9281,
        scope_minss_site: 0x2e928e,
        scope_minss_bytes: [0xf3, 0x0f, 0x5d, 0xc8],
        label_minss_site: 0x10598e,
        label_minss_bytes: [0xf3, 0x41, 0x0f, 0x5d, 0xc8],
        label_args: LABEL_ARGS_151,
    },
];

/// `MOVSS XMM0, [RSI+0x168]`; `MOVSS XMM1, [RSI+0x4d0]` - observer altitude and radar range.
const DETECTION_ARGS: [u8; 16] = [
    0xf3, 0x0f, 0x10, 0x86, 0x68, 0x01, 0x00, 0x00, // MOVSS XMM0, [RSI+0x168]
    0xf3, 0x0f, 0x10, 0x8e, 0xd0, 0x04, 0x00, 0x00, // MOVSS XMM1, [RSI+0x4d0]
];

/// `MOVSS XMM0, [RCX+0x168]`; `MOVSS XMM1, [RCX+0x4d0]` - player altitude and radar range.
const SCOPE_ARGS: [u8; 16] = [
    0xf3, 0x0f, 0x10, 0x81, 0x68, 0x01, 0x00, 0x00, // MOVSS XMM0, [RCX+0x168]
    0xf3, 0x0f, 0x10, 0x89, 0xd0, 0x04, 0x00, 0x00, // MOVSS XMM1, [RCX+0x4d0]
];

/// `MOVAPS XMM1, XMM0` - put the hook's XMM0 result into the range register.
const MOVAPS_XMM1_XMM0: [u8; 3] = [0x0f, 0x28, 0xc8];

/// Replaces the horizon call in `Fleet_DetectionStrength` with the effective-range hook.
pub(crate) fn detection_trampoline(continuation: usize) -> Trampoline {
    let mut trampoline = Trampoline::new();
    // Mid-function site: RSP is 0 mod 16 after the function prologue.
    trampoline.preserved_call(
        crate::range_hook as *const (),
        &DETECTION_ARGS,
        &[],
        ReturnType::Xmm0,
    );
    trampoline.relative_jump(continuation);
    trampoline
}

/// Replaces the `MINSS` clamp in `displayLables`'s radar circle with the effective-range hook.
pub(crate) fn label_trampoline(continuation: usize, label_args: &[u8]) -> Trampoline {
    let mut trampoline = Trampoline::new();
    // Mid-function site: RSP is 0 mod 16 inside displayLables' frame.
    trampoline.preserved_call(
        crate::range_hook as *const (),
        label_args,
        &[],
        ReturnType::Xmm0,
    );
    trampoline.bytes(&MOVAPS_XMM1_XMM0);
    trampoline.relative_jump(continuation);
    trampoline
}

/// Replaces the `teleRadar` load in `MapMode_DrawRadarSweep` with the effective-range hook.
pub(crate) fn scope_trampoline(continuation: usize) -> Trampoline {
    let mut trampoline = Trampoline::new();
    // Mid-function site: RSP is 0 mod 16 after the function prologue.
    trampoline.preserved_call(
        crate::range_hook as *const (),
        &SCOPE_ARGS,
        &[],
        ReturnType::Xmm0,
    );
    trampoline.bytes(&MOVAPS_XMM1_XMM0);
    trampoline.relative_jump(continuation);
    trampoline
}

#[cfg(test)]
mod tests {
    use super::*;

    const IMAGE_BASE: usize = 0x1_4000_0000;
    const CAVE: usize = 0x140_400_000;

    #[test]
    fn the_two_builds_have_distinct_sites_and_expected_bytes() {
        assert_ne!(TARGETS[0].detection_site, TARGETS[1].detection_site);
        assert_ne!(TARGETS[0].detection_bytes, TARGETS[1].detection_bytes);
        assert_eq!(TARGETS[0].scope_load_site, 0x314349);
        assert_eq!(TARGETS[1].scope_load_site, 0x2e9279);
        assert_eq!(TARGETS[0].scope_minss_site, 0x31435e);
        assert_eq!(TARGETS[1].scope_minss_site, 0x2e928e);
        assert_eq!(TARGETS[0].label_minss_site, 0x10b308);
        assert_eq!(TARGETS[1].label_minss_site, 0x10598e);
        assert_eq!(TARGETS[0].scope_load_bytes, TARGETS[1].scope_load_bytes);
        assert_eq!(TARGETS[0].scope_minss_bytes, TARGETS[1].scope_minss_bytes);
        assert_eq!(TARGETS[0].label_minss_bytes, TARGETS[1].label_minss_bytes);
    }

    #[test]
    fn every_site_lies_inside_the_image() {
        for target in &TARGETS {
            for site in [
                target.detection_site,
                target.scope_load_site,
                target.scope_minss_site,
                target.label_minss_site,
            ] {
                assert!(IMAGE_BASE + site < IMAGE_BASE + 0x0100_0000);
            }
            assert_eq!(
                target.detection_site + target.detection_bytes.len(),
                target.detection_continuation - IMAGE_BASE
            );
            assert_eq!(
                target.scope_load_site + target.scope_load_bytes.len(),
                target.scope_continuation - IMAGE_BASE
            );
        }
    }

    #[test]
    fn the_detection_calls_are_relative_calls_and_the_minss_is_plain_nops() {
        for target in &TARGETS {
            assert_eq!(target.detection_bytes[0], 0xe8);
            assert_eq!(target.scope_minss_bytes, [0xf3, 0x0f, 0x5d, 0xc8]);
            assert_eq!(target.label_minss_bytes, [0xf3, 0x41, 0x0f, 0x5d, 0xc8]);
            assert_eq!(SCOPE_MINSS_NOP, [0x90; 4]);
            assert_eq!(SCOPE_MINSS_NOP.len(), target.scope_minss_bytes.len());
        }
    }

    #[test]
    fn the_trampolines_build_and_move_the_result_into_xmm1_for_the_scope() {
        for target in &TARGETS {
            let detection = detection_trampoline(target.detection_continuation)
                .build(CAVE)
                .expect("detection trampoline builds");
            assert!(!detection.is_empty());
            let scope = scope_trampoline(target.scope_continuation)
                .build(CAVE)
                .expect("scope trampoline builds");
            assert!(scope
                .windows(MOVAPS_XMM1_XMM0.len())
                .any(|window| window == MOVAPS_XMM1_XMM0));
            let label = label_trampoline(
                IMAGE_BASE + target.label_minss_site + target.label_minss_bytes.len(),
                &target.label_args,
            )
            .build(CAVE)
            .expect("label trampoline builds");
            assert!(label
                .windows(MOVAPS_XMM1_XMM0.len())
                .any(|window| window == MOVAPS_XMM1_XMM0));
        }
    }
}
