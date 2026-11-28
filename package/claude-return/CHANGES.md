# Kerr reference fixes (rust/src/kerr.rs, rust/src/checks.rs)

Compiled and run with rustc 1.75 in a standalone scratch crate (stub `physics.rs` containing only
`ObserverMode`). NOT yet built inside your cargo project (Rust 1.93, your real main.rs/params/gpu/cpu).

## Root causes found
1. **Backward tracing needs the OUTGOING Kerr-Schild chart** (`CH = -1.0` in kerr.rs).
   Backward rays are photons that leave the past horizon; ingoing KS is singular there.
   Measured (C++ port, eps 0.02, rays aimed at the hole): ingoing |H| = 2e-3 (a=0), 1-10 (a=0.6),
   1e70 (a=0.998, rays misclassified as escaped). Outgoing: |H| <= 3e-6 even at a=0.998.
   Forward ingoing photons were always fine (|H| ~ 1e-10), so the equations themselves are right.
   Changes: l_i uses a -> CH*a, l_t = CH, Q = CH + l.p, dt/dlambda = 1 + CH*f*Q, lowering of k_mu,
   Eulerian observer u^i = -CH f l_i / sqrt(1+f). E, L_z and the Killing inner products are
   chart independent, so the redshift formulas are unchanged.
2. **T2 was vacuous**: 2000 max steps stopped the ray ~1000 M from the hole. Now full-length traces.
3. **T5 failure = test bugs, not physics**: (a) a rotation search plus per-bin radius comparison;
   (b) the analytic outline's r_p grid left a ~0.06 M hole near the a=0.998 flat edge (sqrt endpoint) ->
   cosine-clustered sampling; (c) a=0.998 needed the outgoing chart. No mirroring is needed.
4. **T7 failure = test bugs**: observer was at 89 deg, not face-on; b was scanned in coarse steps; and the
   spec expected the asymptotic ratio at k=2,3. The measured d2/d3 = 30.5 is a real pre-asymptotic
   value; the e^pi law holds for k >= 3.
5. T3 tolerance tightened using the second-order term 4/b + 15*pi/(4 b^2). T9 now has an analytic
   finite-distance Schwarzschild check (critical u = tan(theta_c)).

## Spec corrections to copy into shared/reference_v2_notes.md
- Use the outgoing KS chart for backward rays; keep ingoing only for forward-in-time rays.
- T2: use eps_s = 0.005 (at eps 0.02, |H| reaches 4e-7, above the 1e-8 target).
- T7: pass criterion applies to delta_3/delta_4 and delta_4/delta_5; report delta_2/delta_3 as info.
- T5 tolerance 0.5 percent of mean shadow diameter is met with margin (worst 0.16 percent, 60 angles).
- `check_legacy_consistency` now takes the legacy critical screen coordinate u (tan of angle), not radius in Rs.

## Commands
    rustc --edition 2021 -O -o rcheck src/main.rs      # scratch crate
    ./rcheck                 # all 9 checks, about 54 s wall on 1 core
    ./rcheck shadow|rings|conservation|deflection|critical|finite|convergence|redshift|gradients
In your project:  cargo build --release && ./target/release/event-horizon --kerr-checks

## Measured output (rustc 1.75, f64)
CHECK T1_gradients PASS 2.753100688e-8 [a=0.6 comp=14 analytic=1.469918e-5 numeric=1.469918e-5 r=27.7897] < 1e-7 1e-7
CHECK T2_conservation PASS dLz=3.836919671e-10 H=1.517981603e-9 (captured=11 escaped=49, eps=0.005) dLz<1e-6 H<1e-8 1e-6/1e-8
CHECK T3_deflection PASS 8.047308089e-3 8.047123890e-3 1e-4 relative
CHECK T4_critical_impact PASS 5.196152423e0 5.196152423e0 1e-3 relative
CHECK T9_finite_distance_shadow PASS 1.817561391e-1 1.817561391e-1 1e-6 relative
CHECK T5_shadow_outline PASS worst_frac=1.643695149e-3 (eps=0.02, 60 angles) [a=0.6 th=30: t->a=0.0028M a->t=0.0115M frac=0.00113] [a=0.6 th=60: t->a=0.0031M a->t=0.0130M frac=0.00127] [a=0.6 th=90: t->a=0.0031M a->t=0.0135M frac=0.00132] [a=0.9 th=30: t->a=0.0030M a->t=0.0124M frac=0.00125] [a=0.9 th=60: t->a=0.0033M a->t=0.0146M frac=0.00146] [a=0.9 th=90: t->a=0.0034M a->t=0.0154M frac=0.00154] [a=0.998 th=30: t->a=0.0030M a->t=0.0127M frac=0.00131] [a=0.998 th=60: t->a=0.0034M a->t=0.0151M frac=0.00156] [a=0.998 th=90: t->a=0.0035M a->t=0.0160M frac=0.00164] < 0.005 0.005
CHECK T7_ring_widths PASS b_c=5.196152423e0 delta2..5=9.659924e-1,3.166841e-2,1.348147e-3,5.820878e-5 d2/d3=30.5033(pre-asymptotic) d3/d4=23.4903 d4/d5=23.1605 d3/d4 and d4/d5 within 3% of e^pi = 23.1407 3%
CHECK T10_convergence PASS max_outline_shift_M=4.470348389e-8 < 0.01 M 0.01 M
CHECK T12_redshift_identity PASS maxrel=2.118646712e-16 hits=20 < 1e-6 1e-6
9 checks, 9 passed, 0 failed
