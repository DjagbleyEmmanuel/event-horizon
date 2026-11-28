# HANDOFF — Event Horizon v2 Kerr upgrade

Give this file plus the repository at `/media/ghost/Pride/event-horizon/` (branch
`kerr-upgrade`) to another coding agent. Do not start from `master`: that is the preserved v1
project.

## Goal

Complete the v2 spec pasted by the user: exact Kerr null geodesics in Kerr-Schild Cartesian
coordinates, photon-ring image orders, turbulent disk/flares/light curve, GPU shader in all
four languages (Rust first), and make section 13 tests T1–T18 pass with measured numbers.

## Already done

1. **Phase 0** (prograde `+Y` convention) in all four languages, committed `507a70c`.
   Verified: v1 unit tests pass in Rust/C++/Python/C#; edge-on bright side moved right→left;
   `a=0.9` shadow flattened on the approaching side.
2. **Rust f64 reference** in `rust/src/kerr.rs`:
   - `r_of`, `metric`, `gradients`, `g_cov`, `g_contra`, `inner`
   - Hamiltonian `rhs`, `rk2`, `rk4`, `lapse_h`, `angular_momentum`
   - `Camera::new` tetrad, `initial_state`, `trace`, `redshift`, `redshift_identity`
3. **Rust checks** in `rust/src/checks.rs`, CLI flags in `rust/src/main.rs`:
   `--kerr-checks`, `--check-gradients`, `--check-conservation`, `--check-deflection`,
   `--check-redshift`, `--ring-widths`, `--shadow-outline`.
4. Spec/notes/report: `shared/spec_constants.json`, `shared/test_vectors_v2.json`,
   `shared/reference_v2_notes.md`, `REPORT-v2.md`.

## Build / reproduce

```bash
cd /media/ghost/Pride/event-horizon/rust
cargo build --release
./target/release/event-horizon --kerr-checks
```

## Measured results (last full run)

```
T1_gradients      PASS  2.753e-8
T2_conservation   PASS  dLz 1.742e-9, H 4.625e-9
T3_deflection     PASS  8.047e-3 vs 0.008
T4_critical       PASS  5.196152423 vs 5.196152423
T5_shadow_outline PASS  worst fraction 1.6437e-3 (tol 0.005)
T7_ring_widths    PASS  d3/d4=23.4903, d4/d5=23.1605 (e^pi=23.1407)
T10_convergence   PASS  outline shift 0.0 at reduced sampling
T12_redshift      PASS  2.79e-16 (FIXED: k_mu is covariant; contract directly with u^mu)
```

Everything else in section 13 is NOT DONE: no v2 GPU shader, no image-order view, no ring
boost/SSAA/progressive accumulation, no turbulence/flares/light curve, no v2 port in
C++/Python/C#.

## Corrections already found and applied (do not revert)

- T1 finite-difference step `1e-5` → `1e-4` (f64 cancellation in `dl_Z`).
- Adaptive step floor `0.002` → `1e-5`, safety cap `0.5 M`; needed for T2 conservation.
- Escape test uses backward travel direction: `pos . rhs < 0` at `r > 5000 M`.
- Aberration beta direction mapping is a rotation `(bx,-bz,by)`, no Rs→M scaling.

## Where the remaining problems are

### f64 reference solved — see CHANGES.md from Claude

File: `rust/src/kerr.rs`, functions `redshift` and `redshift_identity`; test in
`rust/src/checks.rs::check_redshift`.

Direct numeric debug for one hit showed:
```
r=2.841  vv=-0.15379  ut=2.54996  kdotu=+8.08558
formula=ut*(-1+Omega*Lz)=-4.19135  lz=-3.469  omega=0.18554
```
`k_mu u_em^mu` should equal `ut(-1 + Omega L_z)` by linearity of the Killing contraction, but
the metric contraction gives a value with the wrong sign and ~2× magnitude. Check:
- whether `Hit.p` really are covariant momenta at the interpolated crossing;
- whether `g_cov` / `l_i` signs are consistent with `l^mu = (-1, l_i)`;
- whether the test's `L_z = X p_Y - Y p_X` uses the same p components as the contraction;
- whether the analytic identity needs a Kerr-Schild↔Boyer-Lindquist momentum rotation.

A temporary debug hook exists: `DBG_R=1 ./target/release/event-horizon --check-redshift`.

### T5 shadow outline

`traced_outline` bisects radial lines from the image origin; `analytic_outline` builds
`(alpha,beta)` points. `radial_hausdorff` allows rotation/mirror but the measured fraction is
0.394. Likely tetrad/image-plane orientation or shadow-centre offset for spin. The geodesic
core itself passes T2–T4, so treat this as a convention/harness issue first.

### T7 ring widths

`ring_widths` scans impact parameter and records equator-crossing count only for escaping
rays. It finds the first transition near b=5.1986 M but not the higher-order transitions
(separated by roughly `b_c / e^pi ~ 0.2 M`). Need finer scan/more steps or a direct bisection
on crossing count.

## Suggested order of work

1. Fix T12, then re-run all checks.
2. Fix T5 and T7 on the f64 reference.
3. Only then port the verified math to WGSL/GLSL and the other three languages.
4. Implement Part B/C features and HUD/CLI, then run T13–T18.

Do not mark a test PASS without printing the `CHECK <name> PASS ...` line with measured values.
