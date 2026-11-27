# Event Horizon v2 — verified maths notes

All equations are in units `G = c = M = 1`; the app uses `Rs = 1`, so `r_M = 2 r_Rs`.
Spin `a` in `[0, 0.998]`. Signature `(-,+,+,+)`.

## Conventions (Phase 0 fix)

The v1 disk velocity `(-z,0,x)/r` has angular momentum along `-Y` although it was described as
counter-clockwise seen from `+Y`. We adopt one convention everywhere: spin axis `+Y` in app
coordinates, **prograde** disk velocity `(z,0,-x)/r`, pattern azimuth `a2 = atan2(z,x) + ph*om`,
hot-spot centre `(cos(ph*0.0632), 0, -sin(ph*0.0632))*5`, orbiting beta `(pos.z,0,-pos.x)/l*b`,
and orbiting yaw `+= dt*rate*0.5*sqrt(0.5/dist^3)`. The Doppler-bright side moves from the
right of the v1 edge-on image to the left.

App to Kerr (spin +Z): `X = x, Y = -z, Z = y`, all coordinates multiplied by 2 to convert Rs
to M. The inverse is `x = X, y = Z, z = -Y`. The determinant is +1, so Euclidean cross products
map correctly.

## Kerr-Schild metric

`rho2 = X^2+Y^2+Z^2`, `r^2 = 0.5(rho2-a^2) + sqrt(0.25(rho2-a^2)^2 + a^2 Z^2)`,
`D = r^4 + a^2 Z^2`, `f = 2 r^3 / D`,
`l = ((rX+aY)/(r^2+a^2), (rY-aX)/(r^2+a^2), Z/r)`, `l^mu = (-1, l_i)`, `l_t = 1`.
`g_mu_nu = eta_mu_nu + f l_mu l_nu`, `g^mu_nu = eta^mu_nu - f l^mu l^nu`.

Gradients (analytic forms used in the code):
`dr/dX = r^3 X/D`, `dr/dY = r^3 Y/D`, `dr/dZ = r(r^2+a^2)Z/D`;
`df/di = [6r^2 (dr/di) D - 2r^3 (4r^3 (dr/di) + 2a^2 Z delta_iZ)]/D^2`;
`d l_X/di = [((dr/di)X + r delta_iX + a delta_iY)(r^2+a^2) - (rX+aY)(2r dr/di)]/(r^2+a^2)^2`;
`d l_Y/di = [((dr/di)Y + r delta_iY - a delta_iX)(r^2+a^2) - (rY-aX)(2r dr/di)]/(r^2+a^2)^2`;
`d l_Z/di = delta_iZ/r - Z(dr/di)/r^2`.

T1 verifies these against central differences at relative error < 1e-7.

## Hamiltonian and integration

With `p_t = -1`, `Q = 1 + l.p`, `H = 0.5(-1 + |p|^2 - f Q^2) = 0`:
`dX^i/dlambda = p_i - f Q l_i`,
`dp_i/dlambda = 0.5 Q^2 df/di + f Q sum_j p_j dl_j/di`,
`dt/dlambda = 1 + f Q`.
`L_z = X p_Y - Y p_X` is conserved. Backward tracing uses negative affine steps.
Adaptive step `h = clamp(eps_s max(r-r_plus,0.05), 0.002, 0.1 r)`, RK4 by default, RK2 optional.
Capture `r < r_plus + 0.01`; escape `r > 120` and outward; step-budget fallback as specified.

## Camera and redshift

Static tetrad when `f < 0.98`, otherwise the Eulerian (normal-to-slices) observer
`u^t = sqrt(1+f)`, `u^i = -f l_i/sqrt(1+f)`. The Euclidean forward/right/up vectors are
orthogonalised against `u` with `v' = v + g(v,u)u`, then Gram-Schmidt in that order.
`n = normalize(F e_f + uu e_r + ww e_u)`; `k^mu = u^mu - n^mu`; lower with
`s = k^t + l.k_s`, `k_t = -k^t + f s`, `k_i = k^i + f l_i s`, rescale to `k_t = -1`.

At an equatorial hit `r_hit = sqrt(R^2-a^2)`, `Omega = 1/(r_hit^1.5+a)`, gas velocity
`u_em = ut(d_t + Omega d_phi)` with `d_phi = (-Y,X,0)`, `ut = 1/sqrt(-g(v,v))`.
`g = (k.u_cam)/(k.u_em)`; for a distant static camera
`g = 1/(ut(1-Omega L_z))`, and for `a=0` this is `sqrt(1-3/r)/(1-Omega L_z)`.

## Time-dependent emission

`Omega(r)=1/(r^1.5+a)`, `phi_p = phi_hit - Omega(r) t_e`, `q=(r cos(phi_p)/corr,
r sin(phi_p)/corr, 0.02 t_e)`, `turb = exp(sigma(2 fbm3(q)-1)-0.5 sigma^2)`. Flares are
shearing Gaussians in comoving azimuth: `dphi = wrap_pi(phi_hit - phi0 - Omega(r)(t_e-t0))`,
envelope normalised to peak 1. Emission epoch `t_e = T_sim + t_ray_hit` (`t_ray_hit < 0`).

## Corrections found while testing

1. T1 finite-difference step: `1e-5` gave 4.4e-7 relative error from f64 cancellation in
   `dl_Z`; using `1e-4` gives the measured 2.753e-8. The spec's `1e-5` tolerance is met only
   with the larger differencing step.
2. The adaptive step floor `0.002` caused horizon overshoot and `|H| = O(1e9)`; the working
   reference uses a `1e-5` floor and a `0.5 M` cap. T2 then gives `|dLz| = 1.74e-9`,
   `|H| = 4.63e-9`.
3. Escape detection must use the backward travel direction: `pos . rhs < 0` at `r > 5000 M`.
   Using the forward `rhs` escaped the ray at step 0.
4. The aberration beta direction maps as a rotation `(bx,-bz,by)` with no Rs→M scale factor.
5. T12 was corrected: `k_mu` is covariant and must be contracted directly with `u^mu`,
   not via `g_{mu nu}` (which would treat it as contravariant). Measured error 2.79e-16.
6. T5 and T7 still fail (see REPORT-v2.md). Their causes are not yet proven; no result has
   been hidden or relabelled as PASS.
