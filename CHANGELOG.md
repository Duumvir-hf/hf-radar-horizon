# Changelog

## v0.1.0 - 2026-12-31

- First release.
- Replaces the strategic-map radar geometric horizon with a linear altitude ramp: range is clamped to 350 km at minimum altitude (or the radar's own range if smaller) and interpolates to the radar module's full `m_mdl_radar` range at 9000 m.
- Applies the ramped range to radar detection (`Fleet_DetectionStrength`), the on-map `RADAR_MAP_LABLE` range circle (`displayLables`) and the radar scope (`MapMode_DrawRadarSweep`).
- A 400 km FCR radar now ramps from 350 km to 400 km gradually across the altitude range instead of snapping to 400 km near the ground.
- Leaves the target-size gate, radar-on flag, moving-target gate, radar sectors, and visual/IRST/ELINT horizons unchanged.
- Supports Steam 1.163 and Steam 1.151 from one DLL.
- 11 tests; `cargo fmt --check` clean.
- Release DLL `hf_radar_horizon.dll` (185344 B) sha256 `8B1FED51A44DA767663191C3C1B8CC657F1DF7392D13B5FB7E890CC2C5ABA28F`.
