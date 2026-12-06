//! Sci-fi annotation geometry: projected labels, shadow-corner nodes and pointer probing.
//!
//! Coordinates follow the app renderer: spin axis +Y, positions in Rs units, camera forward
//! `-normalize(camera)`, right `normalize(cross(forward,+Y))`, up `cross(right,forward)`.

use crate::params::RenderParams;
use crate::physics;

pub type V3 = [f64; 3];

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn mul(a: V3, s: f64) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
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

#[derive(Clone, Copy, Debug)]
pub struct CameraBasis {
    pub pos: V3,
    pub forward: V3,
    pub right: V3,
    pub up: V3,
    pub focal: f64,
}

impl CameraBasis {
    pub fn from_params(p: &RenderParams) -> Self {
        let (pos, forward, right, up) = p.view_basis();
        let focal = 1.0 / (p.fov_deg.to_radians() * 0.5).tan() as f64;
        Self {
            pos,
            forward,
            right,
            up,
            focal,
        }
    }

    pub fn project(&self, screen: [f32; 4], point: V3) -> Option<[f32; 2]> {
        let rel = sub(point, self.pos);
        let depth = dot(rel, self.forward);
        if depth <= 0.05 {
            return None;
        }
        let h = (screen[3] - screen[1]) as f64;
        let cx = 0.5 * (screen[0] + screen[2]) as f64;
        let cy = 0.5 * (screen[1] + screen[3]) as f64;
        let u = dot(rel, self.right) / depth * self.focal;
        let w = dot(rel, self.up) / depth * self.focal;
        Some([(cx + u * h) as f32, (cy - w * h) as f32])
    }

    pub fn ray(&self, screen: [f32; 4], pointer: [f32; 2]) -> V3 {
        let h = (screen[3] - screen[1]) as f64;
        let cx = 0.5 * (screen[0] + screen[2]) as f64;
        let cy = 0.5 * (screen[1] + screen[3]) as f64;
        let u = (pointer[0] as f64 - cx) / h;
        let w = (cy - pointer[1] as f64) / h;
        normalize(add(
            add(mul(self.forward, self.focal), mul(self.right, u)),
            mul(self.up, w),
        ))
    }

    pub fn shadow_radius_px(&self, screen: [f32; 4]) -> f64 {
        let h = (screen[3] - screen[1]) as f64;
        let dist = norm(self.pos).max(1e-6);
        physics::critical_impact_rs() / dist * self.focal * h
    }
}

pub fn pointer_in_viewport(pointer: [f32; 2], screen: [f32; 4], hud_visible: bool) -> bool {
    let (left, right) = if hud_visible {
        (screen[0] + 314.0, screen[2] - 314.0)
    } else {
        (screen[0] + 8.0, screen[2] - 8.0)
    };
    pointer[0] >= left
        && pointer[0] <= right
        && pointer[1] >= screen[1] + 10.0
        && pointer[1] <= screen[3] - 10.0
}

fn disk_velocity(point: V3) -> V3 {
    let r = (point[0] * point[0] + point[2] * point[2]).sqrt();
    if r < 1e-9 {
        [0.0, 0.0, 0.0]
    } else {
        [point[2] / r, 0.0, -point[0] / r]
    }
}

pub fn disk_right_dir(basis: &CameraBasis) -> V3 {
    normalize_disk_dir(basis.right)
}

fn normalize_disk_dir(v: V3) -> V3 {
    let p = [v[0], 0.0, v[2]];
    if norm(p) < 1e-9 {
        [1.0, 0.0, 0.0]
    } else {
        normalize(p)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeKind {
    Horizon,
    Singularity,
    PhotonRing,
    ShadowCorner,
    Isco,
    DiskApproaching,
    DiskReceding,
    DiskOuter,
    Jet,
    Ergosphere,
    DeepField,
}

#[derive(Clone, Debug)]
pub struct AnnotationNode {
    pub code: String,
    pub title: String,
    pub detail: String,
    pub kind: NodeKind,
    pub point: V3,
    pub radius_rs: Option<f64>,
    pub photon_prograde: Option<bool>,
    pub color: [u8; 3],
}

fn compass_name(polar_deg: f64) -> &'static str {
    match ((polar_deg + 22.5) / 45.0).floor() as i32 % 8 {
        0 => "E",
        1 => "NE",
        2 => "N",
        3 => "NW",
        4 => "W",
        5 => "SW",
        6 => "S",
        _ => "SE",
    }
}

pub fn build_nodes(p: &RenderParams, density: u32) -> Vec<AnnotationNode> {
    let basis = CameraBasis::from_params(p);
    let a = p.spin as f64;
    let rh = p.rh() as f64;
    let rin = p.rin() as f64;
    let bc = physics::critical_impact_rs();
    let disk_right = normalize_disk_dir(basis.right);
    let toward_camera = mul(basis.forward, -1.0);
    let approaching_sign = if dot(disk_velocity(mul(disk_right, rin)), toward_camera) > 0.0 {
        1.0
    } else {
        -1.0
    };

    let mut nodes = Vec::new();
    let full = density >= 1;

    // Shadow corners / photon-ring limbs in the camera-facing plane.
    let mut angles: Vec<f64> = vec![90.0, 0.0, -90.0, 180.0];
    if full {
        angles.extend([45.0, 135.0, 225.0, 315.0]);
    }
    for ang in angles {
        let rad = ang.to_radians();
        let dir = add(mul(basis.right, rad.cos()), mul(basis.up, rad.sin()));
        let point = mul(dir, bc);
        let polar = ang.rem_euclid(360.0);
        let compass = compass_name(polar);
        let eq_point = [point[0], 0.0, point[2]];
        let rel_vel = dot(disk_velocity(eq_point), toward_camera);
        let (title, detail, kind, prograde): (String, &str, NodeKind, Option<bool>) =
            if compass == "N" {
                (
                    "PHOTON RING · TOP LIMB".to_string(),
                    "Polar limb: light loops over the poles at the capture boundary.",
                    NodeKind::PhotonRing,
                    None,
                )
            } else if compass == "S" {
                (
                    "PHOTON RING · BOTTOM LIMB".to_string(),
                    "Polar limb: the lower capture/escape separatrix.",
                    NodeKind::PhotonRing,
                    None,
                )
            } else if compass == "E" || compass == "W" {
                if rel_vel > 0.05 {
                    (
                        "PHOTON RING · PROGRADE LIMB".to_string(),
                        "Co-rotating photon orbits hug the hole; Kerr flattens this side.",
                        NodeKind::PhotonRing,
                        Some(true),
                    )
                } else if rel_vel < -0.05 {
                    (
                        "PHOTON RING · RETROGRADE LIMB".to_string(),
                        "Counter-rotating photons orbit farther out on this limb.",
                        NodeKind::PhotonRing,
                        Some(false),
                    )
                } else {
                    (
                        "PHOTON RING · EQUATORIAL LIMB".to_string(),
                        "Capture boundary for near-equatorial photons.",
                        NodeKind::PhotonRing,
                        None,
                    )
                }
            } else {
                (
                    format!("SHADOW CORNER {}", compass),
                    "Mixed spherical photon orbit: boundary between capture and escape.",
                    NodeKind::ShadowCorner,
                    None,
                )
            };
        nodes.push(AnnotationNode {
            code: format!("PHR-{}", compass),
            title,
            detail: detail.to_string(),
            kind,
            point,
            radius_rs: Some(1.5),
            photon_prograde: prograde,
            color: if kind == NodeKind::PhotonRing {
                [84, 224, 255]
            } else {
                [166, 214, 255]
            },
        });
    }

    // ISCO inner edge on both apparent sides.
    for sign in [approaching_sign, -approaching_sign] {
        let approaching = sign == approaching_sign;
        nodes.push(AnnotationNode {
            code: if approaching { "ISCO-APP" } else { "ISCO-REC" }.into(),
            title: "ISCO · INNER EDGE".into(),
            detail: "Last stable circular orbit. Inside this radius gas plunges inward.".into(),
            kind: NodeKind::Isco,
            point: mul(disk_right, sign * rin),
            radius_rs: Some(rin),
            photon_prograde: None,
            color: [255, 179, 92],
        });
    }

    if full {
        for sign in [approaching_sign, -approaching_sign] {
            let approaching = sign == approaching_sign;
            nodes.push(AnnotationNode {
                code: if approaching { "DSK-APP" } else { "DSK-REC" }.into(),
                title: if approaching {
                    "DISK · APPROACHING GAS"
                } else {
                    "DISK · RECEDING GAS"
                }
                .into(),
                detail: if approaching {
                    "Gas moves toward us: brighter and bluer (Doppler + gravity)."
                } else {
                    "Gas moves away: dimmer and redder."
                }
                .into(),
                kind: if approaching {
                    NodeKind::DiskApproaching
                } else {
                    NodeKind::DiskReceding
                },
                point: mul(disk_right, sign * 6.0),
                radius_rs: Some(6.0),
                photon_prograde: None,
                color: if approaching {
                    [255, 214, 140]
                } else {
                    [116, 166, 255]
                },
            });
            nodes.push(AnnotationNode {
                code: "DSK-OUT".into(),
                title: format!(
                    "OUTER DISK · {}",
                    if approaching { "NEAR SIDE" } else { "FAR SIDE" }
                ),
                detail: "Analytic disk model fades near 13 Rs; not a hard physical edge.".into(),
                kind: NodeKind::DiskOuter,
                point: mul(disk_right, sign * 13.0),
                radius_rs: Some(13.0),
                photon_prograde: None,
                color: [127, 155, 184],
            });
        }
    }

    if full {
        for (code, pt, title) in [
            ("QSO-01", [-26.0, 12.0, -18.0], "QUASAR LANDMARK"),
            ("GAL-01", [30.0, -6.0, -22.0], "GALAXY LANDMARK"),
            ("CLU-01", [8.0, 20.0, 28.0], "STAR CLUSTER LANDMARK"),
        ] {
            nodes.push(AnnotationNode {
                code: code.into(),
                title: title.into(),
                detail: "Schematic distant landmark for orientation when zoomed out.".into(),
                kind: NodeKind::DeepField,
                point: pt,
                radius_rs: None,
                photon_prograde: None,
                color: [140, 170, 220],
            });
        }
    }

    if p.jet > 0.01 {
        for (sign, code) in [(1.0, "JET-N"), (-1.0, "JET-S")] {
            nodes.push(AnnotationNode {
                code: code.into(),
                title: "RELATIVISTIC JET POLE".into(),
                detail: "Phenomenological outflow along the spin axis (model, not full MHD)."
                    .into(),
                kind: NodeKind::Jet,
                point: [0.0, sign * 9.0, 0.0],
                radius_rs: None,
                photon_prograde: None,
                color: [188, 140, 255],
            });
        }
    }

    // Centre nodes last so their markers render on top.
    nodes.push(AnnotationNode {
        code: "HZN-00".into(),
        title: "EVENT HORIZON".into(),
        detail: "Point of no return. The black disc you see is the shadow, not a surface.".into(),
        kind: NodeKind::Horizon,
        point: mul(normalize(basis.pos), rh),
        radius_rs: Some(rh),
        photon_prograde: None,
        color: [255, 92, 120],
    });
    nodes.push(AnnotationNode {
        code: "SNG-00".into(),
        title: "SINGULARITY".into(),
        detail: "Hidden centre inside the horizon; no local surface or clock exists there.".into(),
        kind: NodeKind::Singularity,
        point: [0.0, 0.0, 0.0],
        radius_rs: Some(0.0),
        photon_prograde: None,
        color: [255, 255, 255],
    });

    nodes
}

pub fn timing_line(node: &AnnotationNode, log_mass: f64, spin: f64) -> String {
    match node.kind {
        NodeKind::Singularity => "r=0 · τ undefined".into(),
        NodeKind::Horizon => format!(
            "r={:.3} Rs · no closed orbit",
            node.radius_rs.unwrap_or(0.0)
        ),
        NodeKind::PhotonRing => {
            let pro = node.photon_prograde.unwrap_or(false);
            let a = if node.photon_prograde.is_some() {
                spin
            } else {
                0.0
            };
            format!(
                "Tγ≈{} · τγ=0",
                physics::fmt_time(physics::photon_orbit_period_s(a, pro, log_mass))
            )
        }
        NodeKind::ShadowCorner => "capture / escape separatrix".into(),
        NodeKind::Jet => "z=±9 Rs · outflow model".into(),
        NodeKind::Ergosphere => "static limit · inside: co-rotation forced".into(),
        NodeKind::DeepField => "background landmark".into(),
        _ => {
            let r = node.radius_rs.unwrap_or(1.5);
            match physics::circular_orbit_timing_rs(r, spin, log_mass) {
                Some((coord, proper, rate)) => format!(
                    "r={r:.2} Rs · T {} · τ {} · {:.3}",
                    physics::fmt_time(coord),
                    physics::fmt_time(proper),
                    rate
                ),
                None => format!("r={r:.2} Rs · no stable orbit"),
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct ProbeReading {
    pub code: String,
    pub title: String,
    pub meaning: String,
    pub screen: [f32; 2],
    pub dx_px: f64,
    pub dy_px: f64,
    pub polar_deg: f64,
    pub compass: String,
    pub shadow_q: f64,
    pub impact_rs: f64,
    pub disk_radius_rs: Option<f64>,
    pub disk_azimuth_deg: Option<f64>,
    pub local_radius_rs: f64,
    pub clock_rate: f64,
    pub coord_period_s: Option<f64>,
    pub proper_period_s: Option<f64>,
    pub light_travel_s: f64,
    pub tidal_g: f64,
    pub color: [u8; 3],
    /// Representative 3D point (Rs units) for tracking/fly-to.
    pub point: [f64; 3],
}

fn seg_dist(px: f64, py: f64, ax: f64, ay: f64, bx: f64, by: f64) -> f64 {
    let vx = bx - ax;
    let vy = by - ay;
    let wx = px - ax;
    let wy = py - ay;
    let den = vx * vx + vy * vy;
    let t = if den <= 0.0 {
        0.0
    } else {
        ((wx * vx + wy * vy) / den).clamp(0.0, 1.0)
    };
    let cx = ax + vx * t;
    let cy = ay + vy * t;
    ((px - cx).powi(2) + (py - cy).powi(2)).sqrt()
}

pub fn classify_probe(
    p: &RenderParams,
    basis: &CameraBasis,
    screen: [f32; 4],
    pointer: [f32; 2],
) -> ProbeReading {
    let center = basis
        .project(screen, [0.0, 0.0, 0.0])
        .unwrap_or([0.5 * (screen[0] + screen[2]), 0.5 * (screen[1] + screen[3])]);
    let dx = pointer[0] as f64 - center[0] as f64;
    let dy_up = center[1] as f64 - pointer[1] as f64;
    let shadow_px = basis.shadow_radius_px(screen).max(1.0);
    let q = (dx * dx + dy_up * dy_up).sqrt() / shadow_px;
    let polar = dy_up.atan2(dx).to_degrees().rem_euclid(360.0);
    let compass = compass_name(polar).to_string();
    let bc = physics::critical_impact_rs();
    let a = p.spin as f64;
    let rh = p.rh() as f64;
    let rin = p.rin() as f64;

    let ray = basis.ray(screen, pointer);
    let mut disk_hit: Option<(V3, f64, f64)> = None;
    if ray[1].abs() > 1e-9 {
        let t = -basis.pos[1] / ray[1];
        if t > 0.0 {
            let hit = add(basis.pos, mul(ray, t));
            let r = (hit[0] * hit[0] + hit[2] * hit[2]).sqrt();
            let az = hit[2].atan2(hit[0]).to_degrees().rem_euclid(360.0);
            disk_hit = Some((hit, r, az));
        }
    }

    let mut code = "DEEP-FIELD".to_string();
    let mut title = "DEEP FIELD / STARFIELD".to_string();
    let mut meaning =
        "Escaping background ray. No local black-hole orbit is being sampled.".to_string();
    let mut color = [127, 155, 184];
    let mut local_radius = (q * bc).max(1.5);
    let mut representative = add(
        mul(basis.right, dx / shadow_px * bc),
        mul(basis.up, dy_up / shadow_px * bc),
    );
    let mut clock_rate = physics::clock_rate(physics::ObserverMode::Static, local_radius.max(1.01));
    let mut coord_period = None;
    let mut proper_period = None;

    // Jet proximity in screen space.
    let mut is_jet = false;
    if p.jet > 0.01 && q > 1.03 {
        if let (Some(n), Some(s)) = (
            basis.project(screen, [0.0, 9.0, 0.0]),
            basis.project(screen, [0.0, -9.0, 0.0]),
        ) {
            let d = seg_dist(
                pointer[0] as f64,
                pointer[1] as f64,
                n[0] as f64,
                n[1] as f64,
                s[0] as f64,
                s[1] as f64,
            );
            if d < 18.0 {
                is_jet = true;
                let north = dy_up > 0.0;
                code = if north { "JET-N" } else { "JET-S" }.into();
                title = "RELATIVISTIC JET POLE".into();
                meaning = "Phenomenological outflow along the spin axis. Beaming brightens the approaching jet."
                    .into();
                color = [188, 140, 255];
                local_radius = 9.0;
                representative = [0.0, if north { 9.0 } else { -9.0 }, 0.0];
                clock_rate = physics::clock_rate(physics::ObserverMode::Static, 9.0);
            }
        }
    }

    if is_jet {
        // keep jet values
    } else if q < 0.22 {
        code = "SNG-00".into();
        title = "SINGULARITY CORE".into();
        meaning = "Image centre. The singularity is hidden inside the horizon; the shadow is the capture cross-section."
            .into();
        color = [255, 255, 255];
        local_radius = rh;
        representative = [0.0, 0.0, 0.0];
        clock_rate = 0.0;
    } else if q < 0.72 {
        code = "HZN-IN".into();
        title = "EVENT HORIZON / SHADOW INTERIOR".into();
        meaning = "Every ray here is captured. No surface is seen; this is the shadow cast by spacetime curvature."
            .into();
        color = [255, 92, 120];
        local_radius = rh;
        representative = mul(normalize(basis.pos), rh);
        clock_rate = 0.0;
    } else if q < 0.98 {
        code = "SHD-IN".into();
        title = "INNER SHADOW".into();
        meaning =
            "Near the capture boundary. Photons here just fall inward after looping the hole."
                .into();
        color = [255, 140, 120];
        local_radius = rh;
    } else if q <= 1.12 {
        code = format!("PHR-{}", compass);
        title = format!("PHOTON RING · {} LIMB", compass);
        meaning =
            "Unstable photon orbits. A nudge sends photons inward (capture) or outward (escape)."
                .into();
        color = [84, 224, 255];
        local_radius = 1.5;
        let pro = compass == "E" || compass == "W";
        coord_period = Some(physics::photon_orbit_period_s(
            if pro { a } else { 0.0 },
            pro,
            p.log_mass as f64,
        ));
        proper_period = Some(0.0);
        clock_rate = physics::clock_rate(physics::ObserverMode::Static, 1.5);
    } else if let Some((hit, r, az)) = disk_hit {
        let _ = az;
        representative = hit;
        local_radius = r;
        let vel = disk_velocity(hit);
        let approaching = dot(vel, mul(ray, -1.0)) > 0.0;
        let far_side = hit[0] * basis.pos[0] + hit[2] * basis.pos[2] < 0.0;
        if r < rh {
            code = "HZN-IN".into();
            title = "HORIZON INTERIOR (PLANE)".into();
            meaning = "The disk-plane ray passes inside the horizon radius.".into();
            color = [255, 92, 120];
            clock_rate = 0.0;
        } else if r < rin {
            code = "PLG-00".into();
            title = "PLUNGING REGION".into();
            meaning =
                "Inside the ISCO: stable circular orbits no longer exist, so gas spirals inward."
                    .into();
            color = [255, 160, 90];
            if let Some((c, pr, rate)) =
                physics::circular_orbit_timing_rs(r.max(rh), a, p.log_mass as f64)
            {
                coord_period = Some(c);
                proper_period = Some(pr);
                clock_rate = rate;
            } else {
                clock_rate = physics::clock_rate(physics::ObserverMode::Static, r.max(rh + 1e-6));
            }
        } else if r <= 13.0 {
            if far_side && q > 1.05 {
                code = "DSK-FAR".into();
                title = "LENSED FAR SIDE OF DISK".into();
                meaning =
                    "The far side of the disk, bent around the shadow by gravitational lensing."
                        .into();
            } else if approaching {
                code = "DSK-APP".into();
                title = "APPROACHING DISK GAS".into();
                meaning = "Gas moves toward us: Doppler-boosted, brighter and bluer.".into();
            } else {
                code = "DSK-REC".into();
                title = "RECEDING DISK GAS".into();
                meaning = "Gas moves away: Doppler-dimmed and redder.".into();
            }
            color = if approaching {
                [255, 214, 140]
            } else {
                [116, 166, 255]
            };
            if let Some((c, pr, rate)) = physics::circular_orbit_timing_rs(r, a, p.log_mass as f64)
            {
                coord_period = Some(c);
                proper_period = Some(pr);
                clock_rate = rate;
            } else {
                clock_rate = physics::clock_rate(physics::ObserverMode::Static, r.max(1.01));
            }
        } else {
            code = "DSK-OUT".into();
            title = "OUTER DISK / DEEP FIELD".into();
            meaning =
                "Beyond the analytic disk model edge (13 Rs); mostly background sky here.".into();
            color = [127, 155, 184];
        }
    } else if q <= 1.50 {
        code = "PHR-GLOW".into();
        title = "PHOTON-RING GLOW".into();
        meaning = "Higher-order lensed images wrap around the shadow here.".into();
        color = [84, 224, 255];
        local_radius = 1.5;
        coord_period = Some(physics::photon_orbit_period_s(0.0, true, p.log_mass as f64));
        proper_period = Some(0.0);
        clock_rate = physics::clock_rate(physics::ObserverMode::Static, 1.5);
    }

    let (disk_radius_rs, disk_azimuth_deg) = match disk_hit {
        Some((_, r, az)) => (Some(r), Some(az)),
        None => (None, None),
    };
    let light = norm(sub(representative, basis.pos)) * physics::schwarzschild_km(p.log_mass as f64)
        / physics::C_KM_S;
    let tidal_r = if local_radius <= 0.0 {
        rh
    } else {
        local_radius.max(0.05)
    };
    ProbeReading {
        code,
        title,
        meaning,
        screen: pointer,
        dx_px: dx,
        dy_px: -dy_up,
        polar_deg: polar,
        compass,
        shadow_q: q,
        impact_rs: q * bc,
        disk_radius_rs,
        disk_azimuth_deg,
        local_radius_rs: local_radius,
        clock_rate,
        coord_period_s: coord_period,
        proper_period_s: proper_period,
        light_travel_s: light,
        tidal_g: physics::tidal_g(p.log_mass as f64, tidal_r),
        color,
        point: representative,
    }
}

/// Two-point surveyor measurement between pinned probe readings.
#[derive(Clone, Debug)]
pub struct SurveyMeasurement {
    pub separation_rs: f64,
    pub separation_km: f64,
    pub delta_light_s: f64,
    pub delta_coord_period_s: Option<f64>,
    pub delta_proper_period_s: Option<f64>,
    pub clock_ratio: Option<f64>,
}

pub fn survey_measurement(a: &ProbeReading, b: &ProbeReading, log_mass: f64) -> SurveyMeasurement {
    let d = sub(a.point, b.point);
    let sep = norm(d);
    SurveyMeasurement {
        separation_rs: sep,
        separation_km: sep * physics::schwarzschild_km(log_mass),
        delta_light_s: physics::light_travel_s(sep, log_mass),
        delta_coord_period_s: match (a.coord_period_s, b.coord_period_s) {
            (Some(x), Some(y)) => Some((x - y).abs()),
            _ => None,
        },
        delta_proper_period_s: match (a.proper_period_s, b.proper_period_s) {
            (Some(x), Some(y)) => Some((x - y).abs()),
            _ => None,
        },
        clock_ratio: if a.clock_rate > 0.0 && b.clock_rate > 0.0 {
            Some(a.clock_rate / b.clock_rate)
        } else {
            None
        },
    }
}

/// Camera pose (yaw, pitch, dist) framing `point` on the optical axis.
/// The renderer always looks at the origin, so a point is centred by placing the
/// camera along the point's own direction from the origin.
pub fn pose_to_frame_point(point: [f64; 3], cur_yaw: f32, cur_pitch: f32) -> (f32, f32, f32) {
    let r = norm(point);
    if r < 1e-9 {
        return (cur_yaw, cur_pitch, 3.0);
    }
    let dir = mul(point, 1.0 / r);
    let pitch = dir[1].clamp(-1.0, 1.0).asin() as f32;
    let yaw = dir[0].atan2(dir[2]) as f32;
    let dist = (r * 2.8).clamp(2.2, 60.0) as f32;
    (yaw, pitch.clamp(-1.5, 1.5), dist)
}

#[derive(Clone, Copy, Debug)]
pub struct TourStop {
    pub title: &'static str,
    pub line: &'static str,
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
}

pub fn tour_stops() -> Vec<TourStop> {
    vec![
        TourStop {
            title: "OVERVIEW · 14 Rs",
            line: "Shadow, lensed disk and jet in one frame. This is the capture cross-section, not a surface.",
            yaw: 0.6,
            pitch: 0.16,
            dist: 14.0,
        },
        TourStop {
            title: "PHOTON SPHERE",
            line: "Close in: light itself loops the hole here. One nudge sends photons in or out.",
            yaw: 0.6,
            pitch: 0.3,
            dist: 7.5,
        },
        TourStop {
            title: "POLAR PASS",
            line: "Over the pole: polar photon orbits wrap the spin axis.",
            yaw: 0.6,
            pitch: 1.3,
            dist: 12.0,
        },
        TourStop {
            title: "ISCO EDGE-ON",
            line: "Edge-on at the inner edge: the last stable orbit, Doppler-bright on the left.",
            yaw: 0.6,
            pitch: 0.08,
            dist: 8.0,
        },
        TourStop {
            title: "JET AXIS",
            line: "Along the spin axis — where the phenomenological jet is launched.",
            yaw: -0.6,
            pitch: 0.9,
            dist: 16.0,
        },
        TourStop {
            title: "FAR SURVEY",
            line: "Pull back: the full disk, its lensed far side, and the shadow inside.",
            yaw: 2.2,
            pitch: 0.3,
            dist: 35.0,
        },
    ]
}


// ---------------------------------------------------------------------------
// EHT Observatory: simplified uv-coverage simulation (8 stations, 1.3 mm).
// Earth-fixed station unit vectors are rotated about the Kerr spin axis (Z);
// baselines are projected onto the plane perpendicular to the source direction
// and scaled to gigawavelengths. Time is accelerated for the demo.
pub struct EhtStats {
    pub baselines: usize,
    pub samples: usize,
    pub max_glambda: f64,
    pub beam_uas: f64,
}

const EHT_STATIONS: [(f64, f64); 8] = [
    (-23.0, -67.8),  // ALMA
    (32.0, -109.9),  // SMT
    (-89.0, 0.0),    // SPT (lon arbitrary at the pole)
    (37.1, -3.4),    // Pico Veleta
    (19.8, -155.5),  // JCMT
    (20.7, -156.9),  // SMA
    (18.97, -97.3),  // LMT
    (44.6, 5.9),     // NOEMA
];

pub fn eht_uv_points(t_sim: f64, source_dir: [f64; 3], dense: bool) -> Vec<[f64; 2]> {
    let src = normalize(source_dir);
    let mut e1 = cross(src, [0.0, 0.0, 1.0]);
    if norm(e1) < 1e-9 {
        e1 = [1.0, 0.0, 0.0];
    } else {
        e1 = normalize(e1);
    }
    let e2 = cross(src, e1);
    let stations: Vec<V3> = EHT_STATIONS
        .iter()
        .map(|&(lat, lon)| {
            let la = lat.to_radians();
            let lo = lon.to_radians();
            [la.cos() * lo.cos(), la.cos() * lo.sin(), la.sin()]
        })
        .collect();
    let samples = if dense { 36 } else { 24 };
    let factor = 4.901f64; // Gλ per Earth radius at 1.3 mm
    let base = t_sim * 0.002;
    let mut pts = Vec::new();
    for i in 0..stations.len() {
        for j in (i + 1)..stations.len() {
            for k in 0..samples {
                let ang = base + (k as f64) * std::f64::consts::TAU / samples as f64;
                let (sn, cs) = ang.sin_cos();
                let d = sub(stations[i], stations[j]);
                let b = [d[0] * cs - d[1] * sn, d[0] * sn + d[1] * cs, d[2]];
                pts.push([dot(b, e1) * factor, dot(b, e2) * factor]);
                if dense {
                    pts.push([dot(b, e1) * factor * 1.5, dot(b, e2) * factor * 1.5]);
                }
            }
        }
    }
    pts
}

pub fn eht_stats(points: &[[f64; 2]]) -> EhtStats {
    let max_gl = points
        .iter()
        .map(|p| (p[0] * p[0] + p[1] * p[1]).sqrt())
        .fold(0.0f64, f64::max);
    EhtStats {
        baselines: 28,
        samples: points.len(),
        max_glambda: max_gl,
        beam_uas: if max_gl > 0.0 {
            206_265_000_000.0 / (max_gl * 1e9)
        } else {
            0.0
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::RenderParams;

    fn test_params() -> RenderParams {
        crate::app::AppState::default().params(1280, 720, 0.0)
    }

    #[test]
    fn project_center_and_axes() {
        let p = test_params();
        let b = CameraBasis::from_params(&p);
        let screen = [0.0f32, 0.0, 1280.0, 720.0];
        let c = b.project(screen, [0.0, 0.0, 0.0]).unwrap();
        assert!(
            (c[0] - 640.0).abs() < 2.0 && (c[1] - 360.0).abs() < 2.0,
            "center {c:?}"
        );
        let r = b.project(screen, mul(b.right, 2.598)).unwrap();
        assert!(r[0] > c[0] && (r[1] - c[1]).abs() < 3.0);
        let u = b.project(screen, mul(b.up, 2.598)).unwrap();
        assert!(u[1] < c[1] && (u[0] - c[0]).abs() < 3.0);
    }

    #[test]
    fn classify_center_and_ring() {
        let p = test_params();
        let b = CameraBasis::from_params(&p);
        let screen = [0.0f32, 0.0, 1280.0, 720.0];
        let center = b.project(screen, [0.0, 0.0, 0.0]).unwrap();
        let core = classify_probe(&p, &b, screen, center);
        assert_eq!(core.code, "SNG-00");
        let ring_pt = [center[0] + b.shadow_radius_px(screen) as f32, center[1]];
        let ring = classify_probe(&p, &b, screen, ring_pt);
        assert!(ring.code.starts_with("PHR-"), "ring {}", ring.code);
        assert!(ring.coord_period_s.is_some());
    }

    #[test]
    fn classify_approaching_disk() {
        let p = test_params();
        let b = CameraBasis::from_params(&p);
        let screen = [0.0f32, 0.0, 1280.0, 720.0];
        let disk_right = normalize_disk_dir(b.right);
        let toward = mul(b.forward, -1.0);
        let sign = if dot(disk_velocity(disk_right), toward) > 0.0 {
            1.0
        } else {
            -1.0
        };
        let pt = mul(disk_right, sign * 6.0);
        let sp = b.project(screen, pt).unwrap();
        let r = classify_probe(&p, &b, screen, sp);
        assert!(
            r.disk_radius_rs.unwrap() > 5.0 && r.disk_radius_rs.unwrap() < 7.0,
            "r={:?}",
            r.disk_radius_rs
        );
    }
    #[test]
    fn survey_measurement_between_pins() {
        let p = test_params();
        let b = CameraBasis::from_params(&p);
        let screen = [0.0f32, 0.0, 1280.0, 720.0];
        let center = b.project(screen, [0.0, 0.0, 0.0]).unwrap();
        let mut a = classify_probe(&p, &b, screen, center);
        let mut c = a.clone();
        a.point = [0.0, 0.0, 0.0];
        c.point = [3.0, 4.0, 0.0];
        a.coord_period_s = Some(100.0);
        c.coord_period_s = Some(40.0);
        a.proper_period_s = Some(80.0);
        c.proper_period_s = Some(30.0);
        a.clock_rate = 0.5;
        c.clock_rate = 0.25;
        let m = survey_measurement(&a, &c, 6.63);
        assert!((m.separation_rs - 5.0).abs() < 1e-9);
        assert!(m.separation_km > 6e7);
        assert_eq!(m.delta_coord_period_s, Some(60.0));
        assert_eq!(m.delta_proper_period_s, Some(50.0));
        assert_eq!(m.clock_ratio, Some(2.0));
        assert!(m.delta_light_s > 0.0);
    }

    #[test]
    fn pose_to_frame_point_centres_direction() {
        let (yaw, pitch, dist) = pose_to_frame_point([6.0, 0.0, 0.0], 0.6, 0.16);
        assert!((yaw - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
        assert!(pitch.abs() < 1e-6);
        assert!((dist - 16.8).abs() < 1e-4);
        let (yaw2, pitch2, dist2) = pose_to_frame_point([0.0, 0.0, 0.0], 0.6, 0.16);
        assert_eq!((yaw2, pitch2), (0.6, 0.16));
        assert_eq!(dist2, 3.0);
    }

    #[test]
    fn tour_stops_are_well_formed() {
        let stops = tour_stops();
        assert_eq!(stops.len(), 6);
        for s in &stops {
            assert!(!s.title.is_empty() && !s.line.is_empty());
            assert!(s.pitch.abs() <= 1.5 && s.dist >= 2.2 && s.dist <= 60.0);
        }
    }

    #[test]
    fn eht_coverage_sane() {
        let pts = eht_uv_points(10.0, [1.0, 0.0, 0.0], false);
        assert!(pts.len() >= 28 * 24);
        let st = eht_stats(&pts);
        assert!(st.max_glambda > 5.0 && st.max_glambda < 12.0, "max={}", st.max_glambda);
        assert!(st.beam_uas > 10.0 && st.beam_uas < 60.0, "beam={}", st.beam_uas);
    }

}
