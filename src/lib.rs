//! HighFleet (Steam 1.163 and 1.151): **gradual strategic-map radar horizon**.
//!
//! Vanilla limits strategic-map radar detection by the geometric horizon in
//! `Fleet_DetectionStrength` (`0x1402378a0` in 1.163, `0x140219810` in 1.151), draws the
//! `RADAR_MAP_LABLE` range circle with the same clamp in `displayLables`
//! (`0x14010a980` / `0x140105010`), and repeats it in `MapMode_DrawRadarSweep`
//! (`0x140314290` / `0x1402e91c0`). The horizon rises steeply near the ground and saturates
//! around 650-700 km, so a 400 km FCR hits its own range almost at once while a 1000 km radar
//! never passes ~700 km.
//!
//! This mod instead computes the effective radar range as a linear ramp from 350 km at minimum
//! altitude (capped by the radar's own range) to the radar's full `m_mdl_radar` range at the
//! game's maximum altitude (9000 m). Radar detection, the on-map radar range circle and the
//! radar scope all use that value. Radar-on, target-speed, target-size and scope-sector gates
//! are unchanged.

highfleet_mod_api::export_logger!();

mod mem;
mod patches;
mod range;

use std::ffi::c_char;

use patchy::{PatchSession, ProcessModule};

const IMAGE_BASE: usize = 0x1_4000_0000;
const _: () = assert!(IMAGE_BASE == 0x140000000);

/// Callback invoked from both hook trampolines with XMM0 = altitude (m), XMM1 = `teleRadar` (km).
#[no_mangle]
pub extern "C" fn range_hook(altitude_m: f32, radar_max_km: f32) -> f32 {
    range::effective_radar_range(altitude_m, radar_max_km)
}

#[no_mangle]
unsafe extern "C" fn version(_version: *const c_char) -> bool {
    true
}

/// Finds the running build's three radar sites and queues the hook trampolines and scope NOP.
fn install(
    session: &mut PatchSession,
    module: ProcessModule,
) -> Result<&'static patches::Target, String> {
    for attempt in 0..=20 {
        for target in &patches::TARGETS {
            let detection_site = module
                .resolve_rva(target.detection_site)
                .map_err(|error| format!("{:#x}: {error}", target.detection_site))?;
            let scope_load_site = module
                .resolve_rva(target.scope_load_site)
                .map_err(|error| format!("{:#x}: {error}", target.scope_load_site))?;
            let scope_minss_site = module
                .resolve_rva(target.scope_minss_site)
                .map_err(|error| format!("{:#x}: {error}", target.scope_minss_site))?;
            let label_minss_site = module
                .resolve_rva(target.label_minss_site)
                .map_err(|error| format!("{:#x}: {error}", target.label_minss_site))?;

            if !mem::readable(detection_site, target.detection_bytes.len())
                || !mem::readable(scope_load_site, target.scope_load_bytes.len())
                || !mem::readable(scope_minss_site, target.scope_minss_bytes.len())
                || !mem::readable(label_minss_site, target.label_minss_bytes.len())
            {
                continue;
            }

            // SAFETY: all four ranges were just checked readable for their exact lengths.
            let (detection_current, scope_load_current, scope_minss_current, label_minss_current) = unsafe {
                (
                    mem::bytes(detection_site, target.detection_bytes.len()),
                    mem::bytes(scope_load_site, target.scope_load_bytes.len()),
                    mem::bytes(scope_minss_site, target.scope_minss_bytes.len()),
                    mem::bytes(label_minss_site, target.label_minss_bytes.len()),
                )
            };
            if detection_current != target.detection_bytes
                || scope_load_current != target.scope_load_bytes
                || scope_minss_current != target.scope_minss_bytes
                || label_minss_current != target.label_minss_bytes
            {
                continue;
            }

            // SAFETY: the detection site is the verified `CALL Math_HorizonDistance` (5 bytes);
            // the trampoline calls the range hook and resumes at the `COMISS`.
            unsafe {
                session.detour_trampoline(
                    detection_site,
                    target.detection_bytes.len(),
                    patches::detection_trampoline(target.detection_continuation),
                )
            }
            .map_err(|error| format!("{detection_site:#x}: {error}"))?;

            // SAFETY: the scope load site is the verified 8-byte `MOVSS XMM1, [RCX+0x4d0]`;
            // the trampoline computes the effective range and resumes after the load.
            unsafe {
                session.detour_trampoline(
                    scope_load_site,
                    target.scope_load_bytes.len(),
                    patches::scope_trampoline(target.scope_continuation),
                )
            }
            .map_err(|error| format!("{scope_load_site:#x}: {error}"))?;

            // SAFETY: the site is the verified `MINSS XMM1, XMM0`; NOP it so the hooked
            // effective range in XMM1 is not clamped to the old horizon in XMM0.
            unsafe { session.overwrite(scope_minss_site, &patches::SCOPE_MINSS_NOP) }
                .map_err(|error| format!("{scope_minss_site:#x}: {error}"))?;

            // SAFETY: the site is the verified 5-byte `MINSS XMM1, XMM8` in displayLables'
            // radar-circle path; the trampoline computes the effective range from the fleet
            // pointer and resumes after the MINSS.
            unsafe {
                session.detour_trampoline(
                    label_minss_site,
                    target.label_minss_bytes.len(),
                    patches::label_trampoline(
                        label_minss_site + target.label_minss_bytes.len(),
                        &target.label_args,
                    ),
                )
            }
            .map_err(|error| format!("{label_minss_site:#x}: {error}"))?;

            log::info!(
                "hf_radar_horizon: {detection_site:#x}, {scope_load_site:#x}, \
                 {scope_minss_site:#x} and {label_minss_site:#x} on {} - radar range ramps 350 km \
                 at ground to the radar module range at 9000 m",
                target.name
            );
            return Ok(target);
        }
        if attempt < 20 {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }

    Err(
        "neither the Steam 1.163 nor the Steam 1.151 radar sites were found; nothing was patched"
            .to_string(),
    )
}

#[no_mangle]
unsafe extern "C" fn init() -> bool {
    let module = match ProcessModule::main() {
        Ok(module) => module,
        Err(error) => {
            log::error!("hf_radar_horizon: cannot find the game module: {error}");
            return false;
        }
    };

    let mut session = PatchSession::new();
    match install(&mut session, module) {
        Ok(_) => {
            if let Err(error) = session.install_permanently() {
                log::error!("hf_radar_horizon: the patch could not be installed: {error}");
                return false;
            }
            true
        }
        Err(error) => {
            log::error!("hf_radar_horizon: {error}");
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_image_base_is_the_one_the_addresses_use() {
        assert_eq!(IMAGE_BASE, 0x140000000);
    }

    #[test]
    fn the_hook_formula_matches_the_gradual_ramp() {
        assert_eq!(range_hook(0.0, 400.0), 350.0);
        assert_eq!(range_hook(4500.0, 400.0), 375.0);
        assert_eq!(range_hook(9000.0, 400.0), 400.0);
        assert_eq!(range_hook(9000.0, 750.0), 750.0);
    }
}
