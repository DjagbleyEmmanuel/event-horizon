//! Spawnable objects (spaceships, drones, rocks…) simulated in Kerr M-units
//! (G = c = M = 1; positions converted from app Rs at spawn, velocities in units of c).
//! Gravity is Newtonian point-mass (μ = 1) — an approximation documented in README;
//! the photon sandbox, by contrast, integrates exact Kerr null geodesics via `crate::kerr`.

use crate::kerr::{self, Vec3 as KVec3};

type V3 = [f64; 3];

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn mul(a: V3, s: f64) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn norm(a: V3) -> f64 {
    dot(a, a).sqrt()
}
fn normalize(a: V3) -> V3 {
    let n = norm(a);
    if n < 1e-12 {
        [0.0, 0.0, 0.0]
    } else {
        mul(a, 1.0 / n)
    }
}
fn clamp_mag(a: V3, max: f64) -> V3 {
    let n = norm(a);
    if n > max && n > 0.0 {
        mul(a, max / n)
    } else {
        a
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ObjKind {
    Interceptor,
    Drone,
    Asteroid,
    Comet,
    Hauler,
    Sail,
    Pod,
    Gateway,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ObjMode {
    Auto,
    Manual,
    Ballistic,
}

pub fn mode_name(m: ObjMode) -> &'static str {
    match m {
        ObjMode::Auto => "Autonomous",
        ObjMode::Manual => "Manual",
        ObjMode::Ballistic => "Ballistic",
    }
}

pub struct ObjSpec {
    pub code: &'static str,
    pub name: &'static str,
    pub max_accel: f64,
    pub dv: f64,
    pub gain: f64,
    pub init_factor: f64,
    pub color: [u8; 3],
}

pub fn all_kinds() -> [ObjKind; 8] {
    [
        ObjKind::Interceptor,
        ObjKind::Drone,
        ObjKind::Asteroid,
        ObjKind::Comet,
        ObjKind::Hauler,
        ObjKind::Sail,
        ObjKind::Pod,
        ObjKind::Gateway,
    ]
}

pub fn spec(kind: ObjKind) -> ObjSpec {
    match kind {
        ObjKind::Interceptor => ObjSpec {
            code: "KH-1",
            name: "Orca Interceptor",
            max_accel: 0.0022,
            dv: 0.42,
            gain: 0.10,
            init_factor: 0.98,
            color: [255, 179, 92],
        },
        ObjKind::Drone => ObjSpec {
            code: "DRN",
            name: "Survey Drone",
            max_accel: 0.0009,
            dv: 0.22,
            gain: 0.07,
            init_factor: 1.0,
            color: [84, 224, 255],
        },
        ObjKind::Asteroid => ObjSpec {
            code: "AST",
            name: "Asteroid",
            max_accel: 0.0,
            dv: 0.0,
            gain: 0.0,
            init_factor: 0.92,
            color: [180, 160, 140],
        },
        ObjKind::Comet => ObjSpec {
            code: "CMT",
            name: "Comet",
            max_accel: 0.00025,
            dv: 0.03,
            gain: 0.05,
            init_factor: 0.95,
            color: [170, 220, 255],
        },
        ObjKind::Hauler => ObjSpec {
            code: "HLF",
            name: "Cargo Hauler",
            max_accel: 0.00045,
            dv: 0.18,
            gain: 0.045,
            init_factor: 1.0,
            color: [140, 255, 170],
        },
        ObjKind::Sail => ObjSpec {
            code: "SAL",
            name: "Photon Sail",
            max_accel: 0.0012,
            dv: 0.30,
            gain: 0.06,
            init_factor: 1.0,
            color: [188, 140, 255],
        },
        ObjKind::Gateway => ObjSpec {
            code: "PRD8",
            name: "Gateway Glyph Prider8ck",
            max_accel: 0.0016,
            dv: 0.30,
            gain: 0.09,
            init_factor: 1.0,
            color: [255, 200, 90],
        },
        ObjKind::Pod => ObjSpec {
            code: "POD",
            name: "Escape Pod",
            max_accel: 0.0030,
            dv: 0.25,
            gain: 0.12,
            init_factor: 0.9,
            color: [255, 230, 120],
        },
    }
}

#[derive(Clone, Debug)]
pub struct SpaceObject {
    pub id: u64,
    pub kind: ObjKind,
    pub mode: ObjMode,
    /// Kerr M-units coordinates.
    pub pos: V3,
    /// Velocity in units of c.
    pub vel: V3,
    /// Remaining Δv budget (c units).
    pub fuel_dv: f64,
    /// Trail points in app Rs coordinates.
    pub trail: Vec<[f64; 3]>,
    pub lost: bool,
    pub escaped: bool,
    pub thrusting: bool,
    pub last_accel: V3,
    pub age_m: f64,
}

impl SpaceObject {
    pub fn new(
        id: u64,
        kind: ObjKind,
        mode: ObjMode,
        spawn_rs: [f64; 3],
        inclination_deg: f64,
    ) -> Self {
        let pos = kerr::app_to_kerr(spawn_rs).arr();
        let r = norm(pos).max(1e-9);
        // Orbital-plane normal: spin axis (Kerr +Z) tilted by the spawn inclination.
        let inc = inclination_deg.to_radians();
        let normal: V3 = [0.0, -inc.sin(), inc.cos()];
        let mut tangent = [
            normal[1] * pos[2] - normal[2] * pos[1],
            normal[2] * pos[0] - normal[0] * pos[2],
            normal[0] * pos[1] - normal[1] * pos[0],
        ];
        if norm(tangent) < 1e-9 {
            tangent = [1.0, 0.0, 0.0];
        } else {
            tangent = normalize(tangent);
        }
        let speed = (1.0 / r).sqrt() * spec(kind).init_factor;
        Self {
            id,
            kind,
            mode,
            pos,
            vel: mul(tangent, speed),
            fuel_dv: spec(kind).dv,
            trail: vec![spawn_rs],
            lost: false,
            escaped: false,
            thrusting: false,
            last_accel: [0.0, 0.0, 0.0],
            age_m: 0.0,
        }
    }

    pub fn name(&self) -> &'static str {
        spec(self.kind).name
    }
    pub fn code(&self) -> &'static str {
        spec(self.kind).code
    }
    pub fn speed_c(&self) -> f64 {
        norm(self.vel)
    }
    pub fn radius_m(&self) -> f64 {
        norm(self.pos)
    }
    pub fn radial_velocity_c(&self) -> f64 {
        let r = self.radius_m().max(1e-9);
        dot(self.vel, mul(self.pos, 1.0 / r))
    }
    pub fn tangential_velocity_c(&self) -> f64 {
        let rv = self.radial_velocity_c();
        (dot(self.vel, self.vel) - rv * rv).max(0.0).sqrt()
    }
    pub fn escape_velocity_c(&self) -> f64 {
        (2.0 / self.radius_m().max(1e-9)).sqrt().min(0.999)
    }
    /// Kepler coordinate period (seconds at the given mass) if bound, else None.
    pub fn orbital_period_s(&self, log_mass: f64) -> Option<f64> {
        let r = self.radius_m();
        let energy = 0.5 * dot(self.vel, self.vel) - 1.0 / r;
        if energy >= 0.0 {
            return None;
        }
        let a = -1.0 / (2.0 * energy);
        let t_m = 2.0 * std::f64::consts::PI * a.powf(1.5);
        Some(t_m * crate::physics::M_TIME_PER_SOLAR_S * 10f64.powf(log_mass))
    }
    /// Illustrative hull temperature (K): disk radiation bath + ram/friction heating.
    /// Explicitly a model estimate, not a transport solution.
    pub fn hull_temp_k(&self, spin: f64, disk_temp_k: f64) -> f64 {
        let r_rs = (self.radius_m() / 2.0).max(0.05);
        let risco_rs = (kerr::isco_m(spin) / 2.0).max(0.05);
        let tm = (risco_rs / r_rs).powf(0.75)
            * (1.0 - (risco_rs / r_rs).min(1.0).sqrt() + 0.03).powf(0.25)
            * 2.05;
        let local = disk_temp_k * tm * (1.0 - 1.0 / r_rs).max(0.03).sqrt();
        let speed2 = dot(self.vel, self.vel);
        90.0 + 0.12 * local + 2500.0 * speed2 * (2.0 / r_rs)
    }
    pub fn thrust_g(&self, log_mass: f64) -> f64 {
        let a = norm(self.last_accel);
        let t_sec = crate::physics::M_TIME_PER_SOLAR_S * 10f64.powf(log_mass);
        a * crate::physics::C_KM_S * 1000.0 / t_sec.max(1e-9) / 9.81
    }
    pub fn pos_rs(&self) -> [f64; 3] {
        kerr::kerr_to_app(KVec3(self.pos[0], self.pos[1], self.pos[2]))
    }
    pub fn vel_app_dir(&self) -> V3 {
        // Kerr (X,Y,Z) -> app (x,y,z): x=X, y=Z, z=-Y (rotation only).
        [self.vel[0], self.vel[2], -self.vel[1]]
    }
    pub fn accel_app_dir(&self) -> V3 {
        [self.last_accel[0], self.last_accel[2], -self.last_accel[1]]
    }
    pub fn status(&self) -> &'static str {
        if self.lost {
            "LOST"
        } else if self.escaped {
            "ESCAPED"
        } else if self.thrusting {
            "BURNING"
        } else {
            "COASTING"
        }
    }

    fn guidance_accel(&self, pos: V3, vel: V3, spin: f64) -> V3 {
        let sp = spec(self.kind);
        if sp.max_accel <= 0.0 || self.fuel_dv <= 0.0 {
            return [0.0, 0.0, 0.0];
        }
        let r = norm(pos).max(1e-9);
        let radial = mul(pos, 1.0 / r);
        let rcyl = (pos[0] * pos[0] + pos[1] * pos[1]).sqrt();
        let tangent: V3 = if rcyl > 1e-9 {
            [-pos[1] / rcyl, pos[0] / rcyl, 0.0]
        } else {
            [1.0, 0.0, 0.0]
        };
        let vesc = (2.0 / r).sqrt().min(0.98);
        let vdes_mag = (vesc * 1.15).min(0.96);
        let dir = if r < kerr::isco_m(spin) + 1.0 {
            normalize(add(mul(radial, 1.05), mul(tangent, 0.30)))
        } else {
            normalize(add(mul(radial, 0.85), mul(tangent, 0.62)))
        };
        let vdes = mul(dir, vdes_mag);
        clamp_mag(mul(sub(vdes, vel), sp.gain), sp.max_accel)
    }

    pub fn step(
        &mut self,
        dt_m: f64,
        spin: f64,
        manual_dir: V3,
        manual_strength: f64,
        companions: &[[f64; 3]],
    ) {
        if self.lost || self.escaped || dt_m <= 0.0 {
            return;
        }
        let sp = spec(self.kind);
        let thrust: V3 = match self.mode {
            ObjMode::Ballistic => [0.0, 0.0, 0.0],
            ObjMode::Manual => {
                if sp.max_accel <= 0.0 || self.fuel_dv <= 0.0 || manual_strength <= 0.0 {
                    [0.0, 0.0, 0.0]
                } else {
                    mul(normalize(manual_dir), sp.max_accel * manual_strength.clamp(0.0, 1.0))
                }
            }
            ObjMode::Auto => self.guidance_accel(self.pos, self.vel, spin),
        };
        self.thrusting = norm(thrust) > 1e-12;
        self.last_accel = thrust;
        if self.thrusting {
            self.fuel_dv = (self.fuel_dv - norm(thrust) * dt_m).max(0.0);
        }

        let n = ((dt_m / 0.25).ceil() as usize).clamp(1, 240);
        let h = dt_m / n as f64;
        for _ in 0..n {
            let deriv = |pos: V3, vel: V3| -> (V3, V3) {
                let r = norm(pos).max(1e-9);
                let mut g = mul(pos, -1.0 / (r * r * r));
                for c in companions {
                    let d = sub(pos, *c);
                    let dc = norm(d).max(1e-9);
                    g = sub(g, mul(d, 1.0 / (dc * dc * dc)));
                }
                (vel, add(g, thrust))
            };
            let (k1x, k1v) = deriv(self.pos, self.vel);
            let (k2x, k2v) = deriv(
                add(self.pos, mul(k1x, h * 0.5)),
                add(self.vel, mul(k1v, h * 0.5)),
            );
            let (k3x, k3v) = deriv(
                add(self.pos, mul(k2x, h * 0.5)),
                add(self.vel, mul(k2v, h * 0.5)),
            );
            let (k4x, k4v) = deriv(
                add(self.pos, mul(k3x, h)),
                add(self.vel, mul(k3v, h)),
            );
            for i in 0..3 {
                self.pos[i] += h * (k1x[i] + 2.0 * k2x[i] + 2.0 * k3x[i] + k4x[i]) / 6.0;
                self.vel[i] += h * (k1v[i] + 2.0 * k2v[i] + 2.0 * k3v[i] + k4v[i]) / 6.0;
            }
            self.age_m += h;
            let r = norm(self.pos);
            if r < kerr::horizon_rs_m(spin) + 0.02 {
                self.lost = true;
                break;
            }
            let energy = 0.5 * dot(self.vel, self.vel) - 1.0 / r;
            let radial_vel = dot(self.vel, mul(self.pos, 1.0 / r));
            if r > 90.0 && energy > 0.0 && radial_vel > 0.0 {
                self.escaped = true;
                break;
            }
        }
        if !self.lost && !self.escaped {
            self.trail.push(self.pos_rs());
            if self.trail.len() > 700 {
                self.trail.drain(0..350);
            }
        } else {
            self.trail.push(self.pos_rs());
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PhotonOutcome {
    Flying,
    Captured,
    Escaped,
    Fizzled,
}

pub struct PhotonTrail {
    pub state: [f64; 7],
    pub spin: f64,
    pub trail: Vec<[f64; 3]>,
    pub outcome: PhotonOutcome,
    pub crossings: usize,
    steps: usize,
}

impl PhotonTrail {
    pub fn new(emitter_rs: [f64; 3], dir_app: [f64; 3], spin: f64) -> Self {
        let pos_m = kerr::app_to_kerr(emitter_rs);
        let dir_k = normalize([dir_app[0], -dir_app[2], dir_app[1]]);
        let m = kerr::metric(spin, pos_m);
        let ld = dot(m.l.arr(), dir_k);
        let f = m.f;
        let denom = 1.0 - f * ld * ld;
        let alpha = if denom > 1e-6 {
            let disc = (2.0 * f * ld).powi(2) + 4.0 * denom * (1.0 + f);
            ((2.0 * f * ld) + disc.max(0.0).sqrt()) / (2.0 * denom)
        } else {
            1.0
        };
        let alpha = if alpha.is_finite() && alpha > 0.0 { alpha } else { 1.0 };
        let p = mul(dir_k, alpha);
        Self {
            state: [pos_m.0, pos_m.1, pos_m.2, p[0], p[1], p[2], 0.0],
            spin,
            trail: vec![emitter_rs],
            outcome: PhotonOutcome::Flying,
            crossings: 0,
            steps: 0,
        }
    }

    pub fn outcome_label(&self) -> &'static str {
        match self.outcome {
            PhotonOutcome::Flying => "IN FLIGHT",
            PhotonOutcome::Captured => "CAPTURED",
            PhotonOutcome::Escaped => "ESCAPED",
            PhotonOutcome::Fizzled => "STILL ORBITING",
        }
    }

    pub fn step(&mut self, dt_m: f64) {
        if self.outcome != PhotonOutcome::Flying || dt_m <= 0.0 {
            return;
        }
        let mut rem = dt_m;
        let mut guard = 0usize;
        while rem > 1e-9 && self.outcome == PhotonOutcome::Flying && guard < 6000 {
            guard += 1;
            let h = kerr::lapse_h(self.spin, self.state, 0.02).min(rem).max(1e-4);
            let prev = self.state;
            self.state = kerr::rk4(self.spin, self.state, h);
            self.steps += 1;
            rem -= h;
            if prev[2] * self.state[2] < 0.0 {
                self.crossings += 1;
            }
            let pos = KVec3(self.state[0], self.state[1], self.state[2]);
            let r = kerr::r_of(self.spin, pos);
            self.trail.push(kerr::kerr_to_app(pos));
            if self.trail.len() > 2400 {
                self.trail.drain(0..800);
            }
            if r < kerr::horizon_rs_m(self.spin) + kerr::CAPTURE_MARGIN {
                self.outcome = PhotonOutcome::Captured;
                break;
            }
            if r > 120.0 {
                let d = kerr::rhs(self.spin, self.state);
                if dot(pos.arr(), [d[0], d[1], d[2]]) > 0.0 {
                    self.outcome = PhotonOutcome::Escaped;
                    break;
                }
            }
            if self.steps > 60000 {
                self.outcome = PhotonOutcome::Fizzled;
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_interceptor_escapes_from_6rs() {
        let mut o = SpaceObject::new(1, ObjKind::Interceptor, ObjMode::Auto, [6.0, 0.0, 0.0], 0.0);
        for _ in 0..2000 {
            o.step(2.0, 0.6, [0.0, 0.0, 0.0], 0.0, &[]);
            if o.escaped || o.lost {
                break;
            }
        }
        assert!(o.escaped, "expected escape, lost={} r={:.1}", o.lost, o.radius_m());
    }

    #[test]
    fn ballistic_asteroid_falls_inward() {
        let mut o = SpaceObject::new(2, ObjKind::Asteroid, ObjMode::Ballistic, [6.0, 0.0, 0.0], 0.0);
        let r0 = o.radius_m();
        for _ in 0..200 {
            o.step(2.0, 0.6, [0.0, 0.0, 0.0], 0.0, &[]);
        }
        assert!(o.radius_m() < r0);
    }

    #[test]
    fn photon_outward_escapes_inward_captured() {
        let mut out = PhotonTrail::new([10.0, 0.0, 0.0], [1.0, 0.0, 0.0], 0.0);
        for _ in 0..400 {
            out.step(2.0);
            if out.outcome != PhotonOutcome::Flying {
                break;
            }
        }
        assert_eq!(out.outcome, PhotonOutcome::Escaped);

        let mut hin = PhotonTrail::new([10.0, 0.0, 0.0], [-1.0, 0.0, 0.0], 0.0);
        for _ in 0..400 {
            hin.step(2.0);
            if hin.outcome != PhotonOutcome::Flying {
                break;
            }
        }
        assert_eq!(hin.outcome, PhotonOutcome::Captured);
    }
    #[test]
    fn inclined_spawn_has_polar_velocity() {
        let o = SpaceObject::new(3, ObjKind::Drone, ObjMode::Ballistic, [6.0, 0.0, 0.0], 90.0);
        // Kerr coords: spawn app [6,0,0] -> M [12,0,0]; polar orbit velocity is along ±Z.
        assert!(o.vel[2].abs() > 0.1, "vel={:?}", o.vel);
        assert!(o.vel[1].abs() < 1e-9);
        let t = o.hull_temp_k(0.6, 6500.0);
        assert!(t > 90.0 && t.is_finite());
        assert!(o.orbital_period_s(6.63).is_some());
    }

    #[test]
    fn gateway_glyph_in_catalogue() {
        let kinds = all_kinds();
        assert_eq!(kinds.len(), 8);
        assert!(kinds.contains(&ObjKind::Gateway));
        let sp = spec(ObjKind::Gateway);
        assert_eq!(sp.name, "Gateway Glyph Prider8ck");
        assert_eq!(sp.code, "PRD8");
        assert!(sp.max_accel > 0.0 && sp.dv > 0.0);
    }

    #[test]
    fn companion_gravity_deflects() {
        let mut a = SpaceObject::new(4, ObjKind::Asteroid, ObjMode::Ballistic, [10.0, 0.0, 0.0], 0.0);
        let mut b = a.clone();
        let v0 = a.vel;
        for _ in 0..50 {
            a.step(1.0, 0.0, [0.0, 0.0, 0.0], 0.0, &[]);
            b.step(1.0, 0.0, [0.0, 0.0, 0.0], 0.0, &[[8.0, 0.0, 6.0]]);
        }
        let dv = norm(sub(b.vel, a.vel));
        assert!(dv > 1e-4, "companion deflection too small: {dv}");
        let _ = v0;
    }

}
