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
| T5 shadow outline | **FAIL** | radial-profile Hausdorff fraction 0.4250 vs tol 0.005 |
| T6 v1 regression | PASS | Phase 0: all four v1 unit tests pass; edge-on bright side flipped right→left (CPP R/L 0.659, Python 0.652) |
| T7 ring widths | **FAIL** | b2=6.160 M, b3=5.2254 M, d2/d3=32.95 vs expected ~23.14 [19,27] |
| T8 face-on image order | NOT DONE | view 3 not implemented |
| T9 legacy consistency | NOT DONE | helper `check_legacy_consistency` exists but was not run against a legacy radius |
| T10 convergence | PASS | outline shift 0.0 M between eps 0.02 and 0.01 at the reduced sampling (tol 0.3 px proxy) |
| T11 time domain | NOT DONE | turbulence/flares/light curve not implemented |
| T12 redshift identity | **PASS** | max relative mismatch 2.79e-16 after fixing covariant/contravariant contraction |
| T13 GPU vs reference | NOT DONE | no v2 GPU shader |
| T14 cross-language | NOT DONE | no v2 ports in C++/Python/C# |
| T15 progressive accumulation | NOT DONE | not implemented |
| T16 no NaNs/blanks | NOT DONE for v2 | v1 images still pass; v2 states not rendered |
| T17 fallback/smoke | PARTIAL | v1 smoke tests pass; v2 HUD/light curve absent |
| T18 performance table | NOT DONE | no v2 integrator in the live renderers |

### Why the three failing tests fail (not hidden)

- **T5**: measured fraction 0.425. For a=0.6/0.9 the traced and analytic radial ranges agree
  to ~0.02–0.03 M, but the near-extremal a=0.998 radial-from-origin bisection finds radii near
  zero for some angles because the shadow centre is offset; the comparison metric also needs
  refinement. Not a proven geodesic error (T2–T4 pass), but still unresolved.
- **T7**: the scan now resolves two transitions (b3=5.2254 M, b2=6.160 M) but the ratio
  d2/d3=32.95 lies outside [19,27]; the near-critical crossing counts are still not converged.
- **T12** was fixed: `k_mu` is already covariant, so it must be contracted directly with
  `u^mu`, not fed through `g_{mu nu}` as if it were contravariant. The measured identity error
  is now 2.79e-16. The camera normalisation must also be unity for the distant-camera form.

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

The Kerr geodesic core is written and six of the eight executed numerical checks pass, but
**the v2 upgrade is not complete**. In particular the GPU shader, image-order view, ring
boost, supersampling/progressive accumulation, turbulence/flares/light curve, new HUD/CLI in
the renderers, and the C++/Python/C# ports have not been implemented. T5, T7 and T12 fail and
must be fixed before any of those ports are trusted. This report deliberately marks all such
items NOT DONE rather than claiming success.
