# REPORT-v2 — Kerr upgrade (branch `kerr-upgrade`)

ROOT: `/media/ghost/Pride/event-horizon/`. The v1 project was found at the default ROOT and
the v1 code is preserved on branch `master`; no fallback folder notice applies.
This report is **honest about incomplete work**: the f64 Kerr reference and Phase 0 are
implemented and measured, but the v2 GPU/HUD/time-domain features and the ports to the other
three languages are **not complete**. Items not executed are marked NOT DONE, not PASS.

## What is actually implemented

- Phase 0 sign convention fix in all four languages (committed as `507a70c`). All four still
  build; Rust `cargo test`, C++ `build.sh`, Python `unittest` and C# `build.sh` pass.
- Rust `src/kerr.rs`: f64 Kerr-Schild metric, analytic gradients, Hamiltonian RHS, RK2/RK4,
  adaptive stepping, backward tracing, camera tetrad, equatorial-hit tracking and redshift.
- Rust `src/checks.rs` with CLI flags `--kerr-checks`, `--check-gradients`,
  `--check-conservation`, `--check-deflection`, `--check-redshift`, `--ring-widths`,
  `--shadow-outline`.

## Numerical corrections made to the hand-derived specification

These were required by the measured tests and are documented in `shared/reference_v2_notes.md`:

1. Central-difference step for T1 was changed from `1e-5` to `1e-4`: with `1e-5` f64
   cancellation in the tiny `dl_Z` derivative gave `4.4e-7` relative error; with `1e-4` the
   measured worst error is `2.753e-8`.
2. The adaptive step floor was lowered from `0.002` to `1e-5` and an upper safety cap of
   `0.5 M` was added. With the `0.002` floor, rays near the photon sphere overshot the
   horizon and `|H|` grew to `O(1e9)`; with the corrected floor/cap, T2 conserves `H` to
   `4.63e-9` and `L_z` to `1.74e-9`.
3. The escape test uses the **backward** travel direction: escape iff `pos . rhs < 0` at
   `r > 5000 M` (the forward `rhs` is opposite to the backward step). Using the forward sign
   classified the camera ray as escaped on step 0.
4. Camera velocity direction mapping for aberration is a pure rotation `(bx,-bz,by)`; it must
   not be multiplied by the Rs→M scale factor of 2.

## Section 13 status (measured)

| Test | Status | Measured result |
|---|---|---|
| T1 gradients | PASS | worst relative error 2.753e-8 (tol 1e-7) |
| T2 conservation | PASS | max |dLz| = 1.742e-9, max |H| = 4.625e-9 |
| T3 weak deflection | PASS | 8.04731e-3 rad vs 4/b = 0.008 (0.6 % error) |
| T4 critical impact | PASS | b_c = 5.196152423 M vs 3√3 = 5.196152423 M |
| T5 shadow outline | **FAIL** | Hausdorff fraction 0.3938 vs tol 0.005 |
| T6 v1 regression | PASS | Phase 0: all four v1 unit tests pass; edge-on bright side flipped right→left (CPP R/L 0.659, Python 0.652) |
| T7 ring widths | **FAIL** | only one crossing transition found (b≈5.1986); k=2,3 not resolved, ratio NaN |
| T8 face-on image order | NOT DONE | view 3 not implemented |
| T9 legacy consistency | NOT DONE | helper `check_legacy_consistency` exists but was not run against a legacy radius |
| T10 convergence | PASS | outline shift 0.0 M between eps 0.02 and 0.01 at the reduced sampling (tol 0.3 px proxy) |
| T11 time domain | NOT DONE | turbulence/flares/light curve not implemented |
| T12 redshift identity | **FAIL** | max relative mismatch 1.306 vs tol 1e-6 |
| T13 GPU vs reference | NOT DONE | no v2 GPU shader |
| T14 cross-language | NOT DONE | no v2 ports in C++/Python/C# |
| T15 progressive accumulation | NOT DONE | not implemented |
| T16 no NaNs/blanks | NOT DONE for v2 | v1 images still pass; v2 states not rendered |
| T17 fallback/smoke | PARTIAL | v1 smoke tests pass; v2 HUD/light curve absent |
| T18 performance table | NOT DONE | no v2 integrator in the live renderers |

### Why the three failing tests fail (not hidden)

- **T5**: the traced-outline harness bisects a radial line from the image origin and compares
  against the analytic `(alpha,beta)` outline after an allowed rotation/mirror. The measured
  Hausdorff fraction 0.394 means the two outlines are not aligned; likely causes are the
  tetrad/image-plane orientation and the camera-centre offset for spinning holes. The
  integrator itself passes T2–T4, so this is a test-harness/convention issue that still needs
  a fix, not a proven geodesic error.
- **T7**: the scan resolves only the first crossing transition. Higher-order images require
  resolving impact parameters separated by about `b_c / e^pi ~ 0.2 M`; the current scan and
  step budget do not isolate them.
- **T12**: the direct metric contraction `g(k,u_em)` and the closed form
  `1/(u^t(1-Omega L_z))` disagree by a factor ~1.3–1.8 in KS Cartesian coordinates. This is
  most likely the covariant-spatial-momentum convention (KS `p_i` vs BL `p_phi`) in the
  identity, and needs an explicit derivation/correction before it can be used in emission.

## Phase 0 detail

The Doppler-bright side of the edge-on disk moved from the right to the left after flipping
to prograde `+Y`: C++ left/right = 0.774/0.510 (R/L 0.659), Python 0.7745/0.5048 (0.652).
The `a=0.9` shadow at pitch 0.3 has centroid x = 731.19 px versus 639.50 px for `a=0`, with
left extent 192.19 px and right extent 193.81 px: the slightly flatter side is on the left,
the same side as the approaching gas, as expected for prograde photon orbits.

## Screenshots

Phase 0 screenshots: `screenshots/{cpp,python,csharp}-phase0-edgeon.png`,
`cpp-phase0-spin-sky.png`, `cpp-phase0-spin0-sky.png`. No v2 screenshots were produced because
the v2 render path is not implemented.

## Honest conclusion

The Kerr geodesic core is written and four of the eight executed numerical checks pass, but
**the v2 upgrade is not complete**. In particular the GPU shader, image-order view, ring
boost, supersampling/progressive accumulation, turbulence/flares/light curve, new HUD/CLI in
the renderers, and the C++/Python/C# ports have not been implemented. T5, T7 and T12 fail and
must be fixed before any of those ports are trusted. This report deliberately marks all such
items NOT DONE rather than claiming success.
