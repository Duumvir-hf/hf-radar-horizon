# hf_radar_horizon — engine findings

Three trampolines and one NOP, one DLL, both supported builds.
Addresses are image base `0x140000000`; the mod stores RVAs.

## Cause

Strategic-map radar detection is in `Fleet_DetectionStrength(observer, target, force)`
(1.163 `0x1402378a0`, 1.151 `0x140219810`).
After the radar range gate `d <= min(R, R*S/2500)` (or `force`), it calls
`Math_HorizonDistance(observer_altitude/1000, target_altitude/1000, true)` and returns 0 when
`d > horizon`.
The horizon uses `sqrt((h/1000 + 0.02 + 6000)^2 - 6000^2)` per side, so it is ~345 km for a
grounded observer against a 9000 m target and saturates below a 750 km `MDL_RADAR_01`.
The curve is steep near the ground: a 400 km FCR reaches its 400 km cap within a few hundred
metres of altitude.

The on-map range circle around the player fleet is drawn by `displayLables`
(1.163 `0x14010a980`, 1.151 `0x140105010`) and labelled `RADAR_MAP_LABLE`.
It also clamps the circle radius to the same `Math_HorizonDistance(altitude/1000, 9.0, true)`
with `MINSS XMM1, XMM8`. This is the visible "radar range" circle that stayed capped at ~700 km
in probe1/probe2.

The radar scope renderer `MapMode_DrawRadarSweep` (1.163 `0x140314290`, 1.151 `0x1402e91c0`)
loads `teleRadar`, caches `Math_HorizonDistance(player_altitude/1000, 9.0, true)`, and scales the
scope by `min(teleRadar, horizon)`.

## Desired behaviour

Replace the geometric horizon with a linear altitude ramp in the observer's altitude:

```text
low  = min(350 km, teleRadar)
t    = clamp(altitude_m / 9000, 0, 1)
R_eff = low + (teleRadar - low) * t
```

- Grounded (0 m): 350 km (or the radar's own range when smaller).
- Top of the game's altitude ramp (9000 m, the `clamp(+0x168, 0, 9000)` in `UpdateStrategicFleet`):
  the radar's full `m_mdl_radar` range.
- In between: linear interpolation. A 400 km FCR goes 350 -> 400 km gradually; a 750 km radar
  goes 350 -> 750 km.
- Target altitude is not used by the new range; target-size gate/radar-on/moving-target gates stay
  vanilla.

## Exact instructions and hooks

1.163 `Fleet_DetectionStrength`:

```text
140237956  MOVSS XMM2, [RSI + 0x168]      ; observer altitude (m)
140237969  MOVSS XMM1, [RBX + 0x168]      ; target altitude (m)
14023797c  CALL Math_HorizonDistance      ; <-- replaced (5 bytes E8 0F 30 FE FF)
140237981  COMISS XMM12, XMM0             ; distance vs XMM0 (now effective range)
140237985  JA 0x140237e0c                 ; unchanged: reject beyond range
```

1.151 `Fleet_DetectionStrength`:

```text
1402198c6  MOVSS XMM2, [RSI + 0x168]
1402198d9  MOVSS XMM1, [RBX + 0x168]
1402198ec  CALL 0x1401fd640               ; Math_HorizonDistance, <-- replaced
1402198f1  COMISS XMM12, XMM0
1402198f5  JA 0x140219d66
```

1.163 `MapMode_DrawRadarSweep`:

```text
140314349  MOVSS XMM1, [RCX + 0x4d0]      ; teleRadar, <-- replaced (8 bytes)
140314351  XORPS XMM8, XMM8
140314355  MOVSS XMM15, [0x1403605cc]     ; 128.0
14031435e  MINSS XMM1, XMM0               ; <-- NOPed (4 bytes F3 0F 5D C8)
140314362  COMISS XMM1, XMM8
```

1.151 `MapMode_DrawRadarSweep`:

```text
1402e9279  MOVSS XMM1, [RCX + 0x4d0]      ; teleRadar, <-- replaced
1402e9281  XORPS XMM8, XMM8
1402e9285  MOVSS XMM15, [0x1403343e0]
1402e928e  MINSS XMM1, XMM0               ; <-- NOPed
1402e9292  COMISS XMM1, XMM8
```

1.163 `displayLables` radar circle:

```text
14010b2a4  CALL Math_HorizonDistance      ; horizon(altitude, 9 km) -> XMM8
14010b2ff  MOVSS XMM1, [R13 + 0x4d0]      ; fleet teleRadar
14010b308  MINSS XMM1, XMM8               ; <-- replaced (5 bytes F3 41 0F 5D C8)
14010b30d  ... circle scale from XMM1 ...
```

1.151 `displayLables` radar circle:

```text
140105927  CALL 0x1401fd640               ; horizon(altitude, 9 km) -> XMM8
140105985  MOVSS XMM1, [R15 + 0x4d0]      ; fleet teleRadar
14010598e  MINSS XMM1, XMM8               ; <-- replaced
140105993  ... circle scale from XMM1 ...
```

The hook sites and vanilla bytes:

| build | detection site | vanilla bytes | scope load site | vanilla bytes | scope minss | label minss |
|---|---|---|---|---|---|---|
| Steam 1.163 | RVA `0x23797c` | `E8 0F 30 FE FF` | RVA `0x314349` | `F3 0F 10 89 D0 04 00 00` | RVA `0x31435e` | RVA `0x10b308` |
| Steam 1.151 | RVA `0x2198ec` | `E8 4F 3D FE FF` | RVA `0x2e9279` | `F3 0F 10 89 D0 04 00 00` | RVA `0x2e928e` | RVA `0x10598e` |

The label `MINSS` bytes are `F3 41 0F 5D C8` on both builds; the scope `MINSS` bytes are
`F3 0F 5D C8` on both.

## Trampolines

Both sites are mid-function with RSP 0 mod 16 (verified against the prologues), so patchy's
`preserved_call` needs no extra alignment.

Detection trampoline:

```text
MOVSS XMM0, [RSI + 0x168]   ; observer altitude
MOVSS XMM1, [RSI + 0x4d0]   ; teleRadar
call range_hook            ; returns effective range in XMM0
jmp detection_continuation ; COMISS XMM12, XMM0
```

The bridge saves/restores the volatile registers except XMM0 (`ReturnType::Xmm0`); `XMM12`
(distance) and `RSI` are nonvolatile and survive the Rust call. The following `COMISS`/`JA` does
the actual range test, so no branch bytes are modified.

Scope trampoline:

```text
MOVSS XMM0, [RCX + 0x168]   ; player altitude
MOVSS XMM1, [RCX + 0x4d0]   ; teleRadar
call range_hook            ; returns effective range in XMM0
MOVAPS XMM1, XMM0          ; scope range register
jmp scope_continuation     ; after the original load
```

Then `MINSS XMM1, XMM0` is NOPed so `XMM1` keeps the ramped range for the `128 / range` scale.
`RCX` is the player `Escadra` pointer on both cache-hit and compute paths of the scope renderer.

Label-circle trampoline (the 5-byte `MINSS` is replaced, not NOPed):

```text
MOVSS XMM0, [R13/R15 + 0x168]  ; fleet altitude (1.163 R13, 1.151 R15)
MOVSS XMM1, [R13/R15 + 0x4d0]  ; teleRadar
call range_hook                ; returns effective range in XMM0
MOVAPS XMM1, XMM0              ; circle radius register
jmp label_continuation         ; after the original MINSS
```

The `Math_HorizonDistance` result in `XMM8` stays live for the label/visibility clamp later, so only
the radar-circle `XMM1` is replaced; the second `MINSS XMM1, XMM8` in `displayLables` is left
vanilla.

Other `Math_HorizonDistance` callers (`Fleet_IrstStrength`, `Fleet_ElintGrade`,
`Escadra_RecordVisualContacts`, map labels) are intentionally not changed.

## Coexistence

No other workspace mod hooks any of these six addresses; all edits are at distinct instructions
from QoL's sensor/UI hooks.

## Test recipe

1. Fit `MDL_FCR_01` (400 km radar) or `MDL_RADAR_01` (750 km radar) and watch the radar scope /
   contact range at different altitudes.
2. Grounded: range should be 350 km (the scope radius and detection range).
3. Takeoff and intermediate altitudes: a 400 km FCR should ramp smoothly from 350 km to 400 km
   (a 750 km radar from 350 km to 750 km) as altitude goes 0 -> 9000 m, instead of snapping.
4. Sanity checks: radar off still shows no contacts; stationary targets remain undetectable;
   target-size gate still applies; IRST/ELINT/visual horizon behaviour is unchanged.
5. Log line on install: `hf_radar_horizon: 0x14023797c, 0x140314349, 0x14031435e and 0x14010b308
   on Steam 1.163 - radar range ramps 350 km at ground to the radar module range at 9000 m` (or
   the 1.151 addresses).
