use crate::physics::{self, ObserverMode};

pub const TIER_FRACTIONS: [f32; 4] = [0.3, 0.55, 0.8, 1.0];

#[derive(Clone, Debug)]
pub struct RenderParams {
    pub width: u32,
    pub height: u32,
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
    pub spin: f32,
    pub fov_deg: f32,
    pub log_mass: f32,
    pub temp: f32,
    pub thick: f32,
    pub jet: f32,
    pub brightness: f32,
    pub doppler: f32,
    pub rotation: f32,
    pub exposure: f32,
    pub bloom: f32,
    pub render_scale: f32,
    pub steps: u32,
    pub lensing: bool,
    pub disk: bool,
    pub stars: bool,
    pub hotspot: bool,
    pub aces: bool,
    pub observer: ObserverMode,
    pub view: u32,
    pub test_sky: bool,
    pub phase: f32,
    pub tier: usize,
    // v2
    pub integrator_kerr: bool,
    pub rk_order: u32,
    pub eps_s: f32,
    pub ring_quality: bool,
    pub ring_boost: f32,
    pub ssaa: u32,
    pub t_sim: f64,
    pub time_rate: f32,
    pub paused: bool,
    pub turb_sigma: f32,
    pub turb_corr: f32,
    pub flare_rate: f32,
    pub flare_brightness: f32,
    pub seed: u64,
    pub test_flat_disk: bool,
    pub annotations_enabled: bool,
    pub annotation_density: u32,
    pub annotation_timings: bool,
}

impl RenderParams {
    pub fn camera_pos(&self) -> [f32; 3] {
        let cp = self.pitch.cos();
        [
            self.dist * cp * self.yaw.sin(),
            self.dist * self.pitch.sin(),
            self.dist * cp * self.yaw.cos(),
        ]
    }

    pub fn beta(&self) -> [f32; 3] {
        let p = self.camera_pos();
        let b = physics::observer_beta(self.observer, [p[0] as f64, p[1] as f64, p[2] as f64]);
        [b[0] as f32, b[1] as f32, b[2] as f32]
    }

    pub fn rin(&self) -> f32 {
        physics::isco_rs(self.spin as f64) as f32
    }

    pub fn rh(&self) -> f32 {
        physics::horizon_rs(self.spin as f64) as f32
    }

    pub fn effective_steps(&self) -> u32 {
        let frac = TIER_FRACTIONS[self.tier.min(3)];
        (self.steps as f32 * (0.5 + 0.5 * frac)).round().max(1.0) as u32
    }
}
