# hf_radar_horizon

HighFleet (Steam 1.163 and Steam 1.151) mod that turns the strategic-map radar altitude horizon into a gradual linear ramp.

## What it changes

- Effective radar range now grows linearly with the fleet's altitude.
- At minimum altitude (grounded), range is clamped to 350 km (or the radar's own range, if smaller).
- At maximum altitude (9000 m, the game's altitude ceiling), range reaches the radar module's full range.
- A 400 km FCR radar therefore ramps from 350 km to 400 km across the full altitude range instead of jumping to 400 km almost immediately.
- The on-map `RADAR_MAP_LABLE` range circle, radar detection and the radar scope all use the same ramped range.
- The vanilla target-size gate (`min(R, R*S/2500)`), radar-on flag, moving-target gate and radar sectors are unchanged.
- Other sensor types (visual, IRST, ELINT) keep their vanilla horizon.

## Install

Requires logdot's [Highfleet Modloader](https://github.com/logdot/Highfleet-Modloader).

Copy `Modloader/mods/hf_radar_horizon.dll` into the game's `Modloader/mods` folder.
No configuration file is needed.

## Limits

- Works on both supported builds from one DLL; it recognises the running build from the game code.
- Altitude is clamped to the game's 0..9000 m strategic-map ramp.
- If another mod has already changed any of the hook sites, the edit is skipped and reported in the log.

## Building

```text
cargo test
cargo build --release
```

The build produces `target/release/hf_radar_horizon.dll`.

## License

MIT.
See `LICENSE`.
