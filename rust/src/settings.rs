//! Persistent settings (plain key=value file under $HOME/.event-horizon-v2/).
//! Stored outside ROOT on purpose so app settings survive reboots and installed deb runs
//! (see README v2 note).
use std::path::PathBuf;

use crate::app::AppState;
use crate::physics::ObserverMode;

fn path() -> PathBuf {
    if let Ok(p) = std::env::var("EVENT_HORIZON_SETTINGS") {
        return PathBuf::from(p);
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    let dir = PathBuf::from(home).join(".event-horizon-v2");
    let _ = std::fs::create_dir_all(&dir);
    dir.join("settings.txt")
}

pub fn load(state: &mut AppState) {
    let text = match std::fs::read_to_string(path()) {
        Ok(t) => t,
        Err(_) => return,
    };
    for line in text.lines() {
        let mut it = line.splitn(2, '=');
        let k = match it.next() {
            Some(k) => k.trim(),
            None => continue,
        };
        let v = match it.next() {
            Some(v) => v.trim(),
            None => continue,
        };
        macro_rules! f {
            ($field:ident) => {
                if let Ok(x) = v.parse() {
                    state.$field = x;
                }
            };
        }
        match k {
            "dist" => f!(dist),
            "log_mass" => f!(log_mass),
            "fov" => f!(fov),
            "spin" => f!(spin),
            "temp" => f!(temp),
            "thick" => f!(thick),
            "jet" => f!(jet),
            "brightness" => f!(brightness),
            "doppler" => f!(doppler),
            "rotation" => f!(rotation),
            "exposure" => f!(exposure),
            "bloom" => f!(bloom),
            "render_scale" => f!(render_scale),
            "fps_cap" => f!(fps_cap),
            "steps" => f!(steps),
            "yaw" => f!(yaw),
            "pitch" => f!(pitch),
            "tier" => f!(tier),
            "eps_s" => f!(eps_s),
            "ring_boost" => f!(ring_boost),
            "time_rate" => f!(time_rate),
            "t_sim" => f!(t_sim),
            "turb_sigma" => f!(turb_sigma),
            "turb_corr" => f!(turb_corr),
            "flare_rate" => f!(flare_rate),
            "flare_brightness" => f!(flare_brightness),
            "lensing" => f!(lensing),
            "disk" => f!(disk),
            "stars" => f!(stars),
            "auto_orbit" => f!(auto_orbit),
            "hotspot" => f!(hotspot),
            "aces" => f!(aces),
            "ring_quality" => f!(ring_quality),
            "paused" => f!(paused),
            "auto_quality" => f!(auto_quality),
            "auto_zoom" => f!(auto_zoom),
            "integrator_kerr" => f!(integrator_kerr),
            "cpu_kerr" => f!(cpu_kerr),
            "annotations_enabled" => f!(annotations_enabled),
            "annotation_density" => f!(annotation_density),
            "annotation_timings" => f!(annotation_timings),
            "thread_budget_percent" => f!(thread_budget_percent),
            "eco_mode" => f!(eco_mode),
            "roll" => f!(roll),
            "cam_target_x" => { if let Ok(x) = v.parse() { state.cam_target[0] = x; } },
            "cam_target_y" => { if let Ok(x) = v.parse() { state.cam_target[1] = x; } },
            "cam_target_z" => { if let Ok(x) = v.parse() { state.cam_target[2] = x; } },
            "race_mode" => f!(race_mode),
            "eht_mode" => f!(eht_mode),
            "photon_tool" => f!(photon_tool),
            "spawn_tool" => f!(spawn_tool),
            "spawn_kind" => f!(spawn_kind),
            "spawn_mode" => f!(spawn_mode),
            "spawn_dist" => f!(spawn_dist),
            "spawn_inclination_deg" => f!(spawn_inclination_deg),
            "binary_mode" => f!(binary_mode),
            "binary_sep_rs" => f!(binary_sep_rs),
            "rk_order" => f!(rk_order),
            "ssaa" => f!(ssaa),
            "view" => f!(view),
            "seed" => f!(seed),
            "observer" => {
                if let Ok(x) = v.parse::<u8>() {
                    state.observer = match x {
                        1 => ObserverMode::Orbiting,
                        2 => ObserverMode::FreeFall,
                        _ => ObserverMode::Static,
                    };
                }
            }
            _ => {}
        }
    }
}

pub fn save(s: &AppState) {
    let observer = match s.observer {
        ObserverMode::Static => 0,
        ObserverMode::Orbiting => 1,
        ObserverMode::FreeFall => 2,
    };
    let text = format!(
        "dist={}\nlog_mass={}\nfov={}\nspin={}\ntemp={}\nthick={}\njet={}\nbrightness={}\n\
         doppler={}\nrotation={}\nexposure={}\nbloom={}\nrender_scale={}\nfps_cap={}\nsteps={}\n\
         yaw={}\npitch={}\ntier={}\nintegrator_kerr={}\nrk_order={}\neps_s={}\nring_quality={}\n\
         ring_boost={}\nssaa={}\nview={}\nt_sim={}\ntime_rate={}\npaused={}\nturb_sigma={}\n\
         turb_corr={}\nflare_rate={}\nflare_brightness={}\nseed={}\nlensing={}\ndisk={}\nstars={}\n\
         auto_orbit={}\ncpu_kerr={}\nannotations_enabled={}\nannotation_density={}\nannotation_timings={}\nthread_budget_percent={}\neco_mode={}\nroll={}\ncam_target_x={}\ncam_target_y={}\ncam_target_z={}\nrace_mode={}\neht_mode={}\nphoton_tool={}\nspawn_tool={}\nspawn_kind={}\nspawn_mode={}\nspawn_dist={}\nspawn_inclination_deg={}\nbinary_mode={}\nbinary_sep_rs={}\nhotspot={}\naces={}\nauto_quality={}\nauto_zoom={}\nobserver={}\n",
        s.dist, s.log_mass, s.fov, s.spin, s.temp, s.thick, s.jet, s.brightness,
        s.doppler, s.rotation, s.exposure, s.bloom, s.render_scale, s.fps_cap, s.steps,
        s.yaw, s.pitch, s.tier, s.integrator_kerr, s.rk_order, s.eps_s, s.ring_quality,
        s.ring_boost, s.ssaa, s.view, s.t_sim, s.time_rate, s.paused, s.turb_sigma,
        s.turb_corr, s.flare_rate, s.flare_brightness, s.seed, s.lensing, s.disk, s.stars,
        s.auto_orbit, s.cpu_kerr, s.annotations_enabled, s.annotation_density, s.annotation_timings, s.thread_budget_percent, s.eco_mode, s.roll, s.cam_target[0], s.cam_target[1], s.cam_target[2], s.race_mode, s.eht_mode, s.photon_tool, s.spawn_tool, s.spawn_kind, s.spawn_mode, s.spawn_dist, s.spawn_inclination_deg, s.binary_mode, s.binary_sep_rs, s.hotspot, s.aces, s.auto_quality, s.auto_zoom, observer,
    );
    let _ = std::fs::write(path(), text);
}
