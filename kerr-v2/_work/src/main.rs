#![allow(dead_code)]
mod checks;
mod kerr;
mod physics;
mod scene;
mod timetests;
use scene::*;

fn preset(name: &str) -> Scene {
    let mut sc = Scene::default_scene();
    match name {
        "a06" => { // spinning hole, turbulent disk, flares and a persistent spot
            let all = flare_schedule(1, sc.a, 6.0, 3.0, 60.0);
            sc.t_sim = 25.0; sc.flares = active_flares(&all, sc.t_sim);
            sc.spot = Some([6.0, 1.0, 0.5, 2.0]);
        }
        "a0998" => { sc.a = 0.998; sc.dist_m = 2.6; sc.theta_deg = 80.0; sc.focal = 0.9; sc.steps = 3000; sc.eps = 0.02; sc.w = 96; sc.h = 54; sc.t_sim = 10.0; }
        "faceon" => { sc.a = 0.0; sc.theta_deg = 0.0; sc.sigma = 0.0; sc.view = 3; sc.focal = 2.0; sc.steps = 3500; sc.eps = 0.02; sc.w = 160; sc.h = 160; sc.dist_m = 40.0; }
        "ergo" => { sc.a = 0.998; sc.dist_m = 2.05; sc.theta_deg = 90.0; sc.focal = 1.0; sc.steps = 3000; sc.eps = 0.02; sc.w = 96; sc.h = 54; sc.t_sim = 5.0; }
        "ergo60" => { sc.a = 0.998; sc.dist_m = 2.2; sc.theta_deg = 60.0; sc.focal = 1.0; sc.steps = 3000; sc.eps = 0.02; sc.w = 96; sc.h = 54; sc.t_sim = 5.0; }
        "a0pitch" => { sc.a = 0.0; sc.theta_deg = 89.0; sc.dist_m = 30.0; sc.focal = 1.5; sc.steps = 2500; sc.w = 96; sc.h = 54; sc.t_sim = 0.0; }
        "ergo2" => { sc.a = 0.998; sc.dist_m = 1.9; sc.theta_deg = 80.0; sc.focal = 1.0; sc.steps = 3000; sc.eps = 0.02; sc.w = 96; sc.h = 54; sc.t_sim = 5.0; }
        "ergo_out" => { sc.a = 0.998; sc.dist_m = 1.9; sc.theta_deg = 80.0; sc.focal = 1.0; sc.steps = 3000; sc.eps = 0.02; sc.w = 96; sc.h = 54; sc.t_sim = 5.0; sc.look_out = true; sc.sky_mode = 1; }
        "tiny" => { sc.w = 24; sc.h = 14; }
        _ => panic!("unknown preset"),
    }
    sc
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 4 && args[1] == "gen" {
        let sc = preset(&args[3]);
        write_scene(&sc, &format!("{}.scene.txt", args[2]));
        let t0 = std::time::Instant::now();
        let img = render(&sc);
        write_ref(&img, &format!("{}.ref.f32", args[2]));
        eprintln!("rendered {}x{} in {:.1}s", sc.w, sc.h, t0.elapsed().as_secs_f64());
        return;
    }
    if args.len() > 1 && args[1] == "dumpecho" { timetests::dump_echo_curve(); return; }
    if args.len() > 1 && args[1] == "dumpperiod" { timetests::dump_period_curve(); return; }
    if args.len() > 1 && args[1] == "time" { std::process::exit(timetests::run_time_checks()); }
    let code = if args.len() > 1 { checks::run_one(&args[1]) } else { checks::run_all() };
    std::process::exit(code);
}
