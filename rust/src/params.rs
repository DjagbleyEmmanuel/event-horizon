use crate::physics::{self, ObserverMode};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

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
    pub cpu_threads: usize,
    pub eco_mode: bool,
}

/// Worker count for a CPU budget percentage of the available parallelism.
pub fn cpu_thread_count_for(percent: u32, available: usize) -> usize {
    let available = available.max(1);
    let pct = percent.clamp(1, 100) as usize;
    ((available * pct).div_ceil(100)).clamp(1, available)
}

/// Run `work` on a cached rayon pool of `threads` workers (pool spawn is cached,
/// not paid per frame).
pub fn with_thread_budget<F: FnOnce() + Send>(threads: usize, work: F) {
    if threads <= 1 {
        work();
        return;
    }
    static POOLS: OnceLock<Mutex<HashMap<usize, std::sync::Arc<rayon::ThreadPool>>>> =
        OnceLock::new();
    let pools = POOLS.get_or_init(|| Mutex::new(HashMap::new()));
    let pool = {
        let mut map = pools.lock().unwrap();
        if let Some(p) = map.get(&threads) {
            p.clone()
        } else {
            match rayon::ThreadPoolBuilder::new().num_threads(threads).build() {
                Ok(p) => {
                    let p = std::sync::Arc::new(p);
                    map.insert(threads, p.clone());
                    p
                }
                Err(_) => {
                    drop(map);
                    work();
                    return;
                }
            }
        }
    };
    pool.install(work);
}
pub fn cpu_thread_count(percent: u32) -> usize {
    let available = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    cpu_thread_count_for(percent, available)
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

#[cfg(test)]
mod tests {
    use super::cpu_thread_count_for;

    #[test]
    fn thread_budget_counts() {
        assert_eq!(cpu_thread_count_for(100, 4), 4);
        assert_eq!(cpu_thread_count_for(50, 4), 2);
        assert_eq!(cpu_thread_count_for(25, 4), 1);
        assert_eq!(cpu_thread_count_for(1, 8), 1);
        assert_eq!(cpu_thread_count_for(150, 8), 8);
        assert_eq!(cpu_thread_count_for(50, 1), 1);
    }
}
