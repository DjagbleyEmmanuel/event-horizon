mod annotations;
mod app;
mod checks;
mod cpu;
mod gpu;
mod kerr;
mod kerr_cpu;
mod objects;
mod params;
mod physics;
mod scene;
mod settings;
mod timetests;

use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::Parser;
use eframe::egui;
use eframe::wgpu;

use app::AppState;
use physics::ObserverMode;

#[derive(Parser, Debug)]
#[command(
    name = "event-horizon",
    version,
    about = "Event Horizon - native black hole simulator"
)]
struct Cli {
    /// Render one frame headlessly and exit
    #[arg(long)]
    screenshot: Option<PathBuf>,
    #[arg(long, default_value_t = 0.6)]
    yaw: f32,
    #[arg(long, default_value_t = 0.16)]
    pitch: f32,
    #[arg(long, default_value_t = 14.0)]
    dist: f32,
    #[arg(long = "a", default_value_t = 0.6)]
    spin: f32,
    #[arg(long, default_value_t = 60.0)]
    fov: f32,
    #[arg(long, default_value_t = 220)]
    steps: u32,
    #[arg(long, default_value_t = 3)]
    quality: u32,
    #[arg(long, default_value_t = 0.0)]
    thick: f32,
    #[arg(long, default_value_t = 0.5)]
    jet: f32,
    #[arg(long, default_value = "static")]
    obs: String,
    #[arg(long, default_value_t = 0)]
    view: u32,
    #[arg(long)]
    no_disk: bool,
    #[arg(long)]
    no_stars: bool,
    #[arg(long)]
    no_lens: bool,
    #[arg(long)]
    test_sky: bool,
    #[arg(long, default_value_t = 1280)]
    width: u32,
    #[arg(long, default_value_t = 720)]
    height: u32,
    #[arg(long)]
    cpu: bool,
    #[arg(long)]
    print_physics: bool,
    /// Run the f64 Kerr reference checks (section 13)
    #[arg(long)]
    kerr_checks: bool,
    #[arg(long)]
    check_gradients: bool,
    #[arg(long)]
    check_conservation: bool,
    #[arg(long)]
    check_deflection: bool,
    #[arg(long)]
    check_redshift: bool,
    #[arg(long)]
    ring_widths: bool,
    #[arg(long)]
    shadow_outline: bool,
    #[arg(long, default_value = "kerr")]
    integrator: String,
    #[arg(long, default_value_t = 4)]
    rk: u32,
    #[arg(long, default_value_t = 0.06)]
    eps: f32,
    #[arg(long)]
    ring_quality: bool,
    #[arg(long, default_value_t = 1)]
    ssaa: u32,
    #[arg(long, default_value_t = 1.0)]
    ring_boost: f32,
    #[arg(long, default_value_t = 8.0)]
    time_rate: f32,
    #[arg(long, default_value_t = 0.0)]
    time: f64,
    #[arg(long, default_value_t = 0.7)]
    turb: f32,
    #[arg(long, default_value_t = 1.5)]
    corr: f32,
    #[arg(long, default_value_t = 1.5)]
    flares: f32,
    #[arg(long, default_value_t = 3.0)]
    flare_brightness: f32,
    #[arg(long, default_value_t = 1)]
    seed: u64,
    #[arg(long)]
    test_flat_disk: bool,
    #[arg(long)]
    gen: Option<String>,
    #[arg(long)]
    time_checks: bool,
    #[arg(long)]
    dump_echo: bool,
    #[arg(long)]
    dump_period: bool,
    #[arg(long)]
    check_legacy: Option<f64>,
    #[arg(long)]
    check_orders: bool,
    #[arg(long)]
    annotations: bool,
    #[arg(long)]
    tour: bool,
    #[arg(long)]
    race: bool,
    #[arg(long)]
    eht: bool,
    #[arg(long)]
    binary: bool,
    #[arg(long)]
    photon_tool: bool,
    #[arg(long)]
    spawn_demo: bool,
    #[arg(long)]
    photon_demo: bool,
    #[arg(long)]
    gateway_demo: bool,
    #[arg(long, default_value_t = 50)]
    thread_budget: u32,
    #[arg(long)]
    eco: bool,
    #[arg(long, default_value_t = 1)]
    annotation_density: u32,
    #[arg(long, default_value_t = 14.0)]
    dist_rs: f32,
    #[arg(long, default_value_t = 6.63)]
    log_mass: f32,
    #[arg(long, default_value_t = 6500.0)]
    temp: f32,
    #[arg(long, default_value_t = 1.2)]
    brightness: f32,
    #[arg(long, default_value_t = 1.1)]
    exposure: f32,
    #[arg(long, default_value_t = 0.0)]
    bloom: f32,
    #[arg(long, default_value_t = 0.6)]
    render_scale: f32,
    /// Run the window for N seconds, print a smoke-test line, then exit
    #[arg(long)]
    smoke: Option<f32>,
}

fn parse_obs(s: &str) -> ObserverMode {
    match s.to_ascii_lowercase().as_str() {
        "orbit" | "orbiting" => ObserverMode::Orbiting,
        "fall" | "freefall" | "free-fall" => ObserverMode::FreeFall,
        _ => ObserverMode::Static,
    }
}

fn state_from_cli(cli: &Cli) -> AppState {
    let mut st = AppState::default();
    st.yaw = cli.yaw;
    st.pitch = cli.pitch;
    st.dist = cli.dist;
    st.spin = cli.spin;
    st.fov = cli.fov;
    st.steps = cli.steps;
    st.tier = cli.quality.min(3) as usize;
    st.thick = cli.thick;
    st.jet = cli.jet;
    st.observer = parse_obs(&cli.obs);
    st.view = cli.view.min(3);
    st.disk = !cli.no_disk;
    st.stars = !cli.no_stars;
    st.lensing = !cli.no_lens;
    st.log_mass = cli.log_mass;
    st.temp = cli.temp;
    st.brightness = cli.brightness;
    st.exposure = cli.exposure;
    st.bloom = cli.bloom;
    st.render_scale = cli.render_scale;
    st.test_sky = cli.test_sky;
    st.auto_orbit = false;
    // Keep the hole in frame when zooming far out (headless screenshots too).
    st.fov = ((st.fov as f64 * 14.0 / st.dist.max(1.0) as f64) as f32).clamp(8.0, st.fov);
    st.auto_zoom = false; // already applied
    st.integrator_kerr = cli.integrator != "legacy";
    st.rk_order = cli.rk.clamp(2, 4);
    st.eps_s = cli.eps;
    st.ring_quality = cli.ring_quality;
    st.ring_boost = cli.ring_boost;
    st.ssaa = cli.ssaa.clamp(0, 2);
    st.time_rate = cli.time_rate;
    st.t_sim = cli.time;
    st.turb_sigma = cli.turb;
    st.turb_corr = cli.corr;
    st.flare_rate = cli.flares;
    st.flare_brightness = cli.flare_brightness;
    st.seed = cli.seed;
    st.annotations_enabled = cli.annotations;
    st.annotation_density = cli.annotation_density.min(1);
    st.thread_budget_percent = cli.thread_budget.clamp(10, 100);
    st.race_mode = cli.race;
    st.eht_mode = cli.eht;
    st.binary_mode = cli.binary;
    st.photon_tool = cli.photon_tool;
    st.eco_mode = cli.eco;
    st
}

fn check(
    name: &str,
    measured: f64,
    expected: f64,
    tol: f64,
    results: &mut Vec<(String, bool, String)>,
) {
    let ok = (measured - expected).abs() <= tol;
    results.push((
        name.to_string(),
        ok,
        format!("measured {measured:.8} expected {expected:.8} tol {tol:.2e}"),
    ));
}

fn print_physics_table() -> bool {
    let mut results: Vec<(String, bool, String)> = Vec::new();

    check("isco(a=0)", physics::isco_rs(0.0), 3.0, 1e-6, &mut results);
    check("rh(a=0)", physics::horizon_rs(0.0), 1.0, 1e-6, &mut results);
    check(
        "isco(a=0.998)",
        physics::isco_rs(0.998),
        0.62,
        0.02,
        &mut results,
    );
    check(
        "rh(a=0.998)",
        physics::horizon_rs(0.998),
        0.53,
        0.01,
        &mut results,
    );

    check(
        "Sgr A* Rs [km]",
        physics::schwarzschild_km(6.63),
        1.26e7,
        1.26e7 * 0.02,
        &mut results,
    );
    check(
        "Sgr A* ISCO period [s]",
        physics::isco_period_s(6.63),
        1940.0,
        1940.0 * 0.02,
        &mut results,
    );
    check(
        "Sgr A* Hawking T [K]",
        physics::hawking_temp_k(6.63),
        1.45e-14,
        1.45e-14 * 0.02,
        &mut results,
    );
    check(
        "M87* Rs [km]",
        physics::schwarzschild_km(9.81),
        1.9e10,
        1.9e10 * 0.03,
        &mut results,
    );
    check(
        "Cyg X-1 tidal [g]",
        physics::tidal_g(1.32, 3.0),
        1.8e5,
        1.8e5 * 0.05,
        &mut results,
    );

    check(
        "clock static r=4",
        physics::clock_rate(ObserverMode::Static, 4.0),
        0.8660254038,
        1e-3,
        &mut results,
    );
    check(
        "clock orbiting r=4",
        physics::clock_rate(ObserverMode::Orbiting, 4.0),
        0.7905694150,
        1e-3,
        &mut results,
    );
    check(
        "clock freefall r=4",
        physics::clock_rate(ObserverMode::FreeFall, 4.0),
        0.75,
        1e-3,
        &mut results,
    );

    let fmt_checks = [
        ("fmt km", physics::fmt_distance_km(950.0), "950 km"),
        (
            "fmt million km",
            physics::fmt_distance_km(1.26e7),
            "12.6 million km",
        ),
        ("fmt AU", physics::fmt_distance_km(1.9e10), "127 AU"),
        ("fmt ms", physics::fmt_time(0.5), "500 ms"),
        ("fmt s", physics::fmt_time(32.3), "32.3 s"),
        ("fmt min", physics::fmt_time(1940.0), "32.3 min"),
        ("fmt h", physics::fmt_time(7200.0), "2.00 h"),
        ("fmt d", physics::fmt_time(172800.0), "2.00 d"),
    ];
    for (name, got, want) in fmt_checks {
        let ok = got == want;
        results.push((name.to_string(), ok, format!("got {got:?} want {want:?}")));
    }

    println!("{:<24} {:<6} {}", "CHECK", "RESULT", "DETAIL");
    for (name, ok, detail) in &results {
        println!(
            "{:<24} {:<6} {}",
            name,
            if *ok { "PASS" } else { "FAIL" },
            detail
        );
    }
    let failed = results.iter().filter(|r| !r.1).count();
    println!();
    println!(
        "{} checks, {} passed, {} failed",
        results.len(),
        results.len() - failed,
        failed
    );
    failed == 0
}

fn save_rgba(path: &PathBuf, w: u32, h: u32, rgba: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    let img = image::RgbaImage::from_raw(w, h, rgba.to_vec())
        .context("pixel buffer size does not match image dimensions")?;
    img.save(path)
        .with_context(|| format!("failed to save {}", path.display()))?;
    Ok(())
}

fn run_screenshot(cli: &Cli) -> Result<()> {
    let path = cli.screenshot.clone().unwrap();
    let st = state_from_cli(cli);
    let w = cli.width.max(16);
    let h = cli.height.max(16);
    let params = st.params(w, h, 0.0);

    if !cli.cpu && st.integrator_kerr {
        match gpu::create_headless_device() {
            Ok((device, queue, name)) => {
                println!("headless GPU: {name}");
                match gpu::GpuRenderer::new(
                    device,
                    queue,
                    wgpu::TextureFormat::Rgba8UnormSrgb,
                    name,
                ) {
                    Ok(mut renderer) => match renderer.render_kerr(&params) {
                        Ok(pixels) => {
                            save_rgba(&path, w, h, &pixels)?;
                            println!("wrote {} ({}x{}, Kerr GPU)", path.display(), w, h);
                            return Ok(());
                        }
                        Err(e) => eprintln!("Kerr GPU render failed: {e:#}"),
                    },
                    Err(e) => eprintln!("GPU renderer failed: {e:#}"),
                }
                eprintln!("Falling back to the multithreaded CPU renderer.");
            }
            Err(e) => {
                eprintln!("GPU unavailable: {e:#}");
                eprintln!("Falling back to the multithreaded CPU renderer.");
            }
        }
    }
    if !cli.cpu && !st.integrator_kerr {
        match gpu::create_headless_device() {
            Ok((device, queue, name)) => {
                println!("headless GPU: {name}");
                match gpu::GpuRenderer::new(
                    device,
                    queue,
                    wgpu::TextureFormat::Rgba8UnormSrgb,
                    name.clone(),
                ) {
                    Ok(mut renderer) => {
                        renderer.render(&params, false)?;
                        let (gw, gh, pixels) = renderer.read_main()?;
                        save_rgba(&path, gw, gh, &pixels)?;
                        println!(
                            "wrote {} ({}x{}, {} effective steps)",
                            path.display(),
                            gw,
                            gh,
                            params.effective_steps()
                        );
                        return Ok(());
                    }
                    Err(e) => {
                        eprintln!("GPU renderer failed: {e:#}");
                        eprintln!("Falling back to the multithreaded CPU renderer.");
                    }
                }
            }
            Err(e) => {
                eprintln!("GPU unavailable: {e:#}");
                eprintln!("Falling back to the multithreaded CPU renderer.");
            }
        }
    }

    let (cw, ch) = if params.integrator_kerr {
        kerr_cpu::kerr_cpu_dims(cli.render_scale, w as f32 / h as f32)
    } else {
        cpu::cpu_dims(cli.render_scale, w as f32 / h as f32)
    };
    let pixels = if params.integrator_kerr {
        kerr_cpu::render_kerr(&params, cw, ch)
    } else {
        cpu::render_cpu(&params, cw, ch)
    };
    let img = image::RgbaImage::from_raw(cw as u32, ch as u32, pixels)
        .context("CPU buffer size mismatch")?;
    let out = image::imageops::resize(&img, w, h, image::imageops::FilterType::Triangle);
    save_rgba(&path, w, h, out.as_raw())?;
    println!(
        "wrote {} (CPU {}x{} upscaled to {}x{}, {} effective steps)",
        path.display(),
        cw,
        ch,
        w,
        h,
        params.effective_steps()
    );
    Ok(())
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    if let Some(name) = &cli.gen {
        let sc = match name.as_str() {
            "a06" => {
                let mut sc = scene::Scene::default_scene();
                let all = scene::flare_schedule(1, sc.a, 6.0, 3.0, 60.0);
                sc.t_sim = 25.0;
                sc.flares = scene::active_flares(&all, sc.t_sim);
                sc.spot = Some([6.0, 1.0, 0.5, 2.0]);
                sc
            }
            "a0998" => {
                let mut sc = scene::Scene::default_scene();
                sc.a = 0.998;
                sc.dist_m = 2.6;
                sc.theta_deg = 80.0;
                sc.focal = 0.9;
                sc.steps = 3000;
                sc.eps = 0.02;
                sc.w = 96;
                sc.h = 54;
                sc.t_sim = 10.0;
                sc
            }
            "faceon" => {
                let mut sc = scene::Scene::default_scene();
                sc.a = 0.0;
                sc.theta_deg = 0.0;
                sc.sigma = 0.0;
                sc.view = 3;
                sc.focal = 2.0;
                sc.steps = 3500;
                sc.eps = 0.02;
                sc.w = 160;
                sc.h = 160;
                sc.dist_m = 40.0;
                sc
            }
            "ergo_out" => {
                let mut sc = scene::Scene::default_scene();
                sc.a = 0.998;
                sc.dist_m = 1.9;
                sc.theta_deg = 80.0;
                sc.focal = 1.0;
                sc.steps = 3000;
                sc.eps = 0.02;
                sc.w = 96;
                sc.h = 54;
                sc.t_sim = 5.0;
                sc.look_out = true;
                sc.sky_mode = 1;
                sc
            }
            _ => {
                eprintln!("unknown scene preset {name}");
                std::process::exit(2);
            }
        };
        let img = scene::render(&sc);
        let stem = format!("scene-{}", name);
        scene::write_ref(&img, &format!("{stem}.ref.f32"));
        println!("rendered {}x{} -> {stem}.ref.f32", sc.w, sc.h);
        return Ok(());
    }
    if let Some(u) = cli.check_legacy {
        let c = checks::check_legacy_consistency(u);
        println!(
            "CHECK {} {} {} {} {}",
            c.name,
            if c.pass { "PASS" } else { "FAIL" },
            c.measured,
            c.expected,
            c.tolerance
        );
        std::process::exit(if c.pass { 0 } else { 1 });
    }
    if cli.check_orders {
        let c = checks::orders_at_camera();
        println!(
            "CHECK {} {} {} {} {}",
            c.name,
            if c.pass { "PASS" } else { "FAIL" },
            c.measured,
            c.expected,
            c.tolerance
        );
        std::process::exit(if c.pass { 0 } else { 1 });
    }
    if cli.time_checks {
        std::process::exit(timetests::run_time_checks());
    }
    if cli.dump_echo {
        timetests::dump_echo_curve();
        return Ok(());
    }
    if cli.dump_period {
        timetests::dump_period_curve();
        return Ok(());
    }

    if cli.kerr_checks {
        std::process::exit(if checks::run_all() == 0 { 0 } else { 1 });
    }
    if cli.check_gradients {
        let c = checks::check_gradients();
        println!(
            "CHECK {} {} {} {} {}",
            c.name,
            if c.pass { "PASS" } else { "FAIL" },
            c.measured,
            c.expected,
            c.tolerance
        );
        std::process::exit(if c.pass { 0 } else { 1 });
    }
    if cli.check_conservation {
        let c = checks::check_conservation();
        println!(
            "CHECK {} {} {} {} {}",
            c.name,
            if c.pass { "PASS" } else { "FAIL" },
            c.measured,
            c.expected,
            c.tolerance
        );
        std::process::exit(if c.pass { 0 } else { 1 });
    }
    if cli.check_deflection {
        let c = checks::check_deflection();
        println!(
            "CHECK {} {} {} {} {}",
            c.name,
            if c.pass { "PASS" } else { "FAIL" },
            c.measured,
            c.expected,
            c.tolerance
        );
        std::process::exit(if c.pass { 0 } else { 1 });
    }
    if cli.check_redshift {
        let c = checks::check_redshift();
        println!(
            "CHECK {} {} {} {} {}",
            c.name,
            if c.pass { "PASS" } else { "FAIL" },
            c.measured,
            c.expected,
            c.tolerance
        );
        std::process::exit(if c.pass { 0 } else { 1 });
    }
    if cli.ring_widths {
        let c = checks::ring_widths();
        println!(
            "CHECK {} {} {} {} {}",
            c.name,
            if c.pass { "PASS" } else { "FAIL" },
            c.measured,
            c.expected,
            c.tolerance
        );
        std::process::exit(if c.pass { 0 } else { 1 });
    }
    if cli.shadow_outline {
        let c = checks::check_shadow_outline(0.02);
        println!(
            "CHECK {} {} {} {} {}",
            c.name,
            if c.pass { "PASS" } else { "FAIL" },
            c.measured,
            c.expected,
            c.tolerance
        );
        std::process::exit(if c.pass { 0 } else { 1 });
    }

    if cli.print_physics {
        let ok = print_physics_table();
        std::process::exit(if ok { 0 } else { 1 });
    }

    if cli.screenshot.is_some() {
        return run_screenshot(&cli);
    }

    let force_cpu = cli.cpu;
    let start_tour = cli.tour;
    let spawn_demo = cli.spawn_demo;
    let photon_demo = cli.photon_demo;
    let gateway_demo = cli.gateway_demo;
    let smoke = cli.smoke;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 720.0])
            .with_title("Event Horizon")
            .with_resizable(true),
        wgpu_options: eframe::WgpuConfiguration {
            surface: eframe::SurfaceConfig {
                present_mode: wgpu::PresentMode::AutoVsync,
                desired_maximum_frame_latency: Some(1),
            },
            ..Default::default()
        },
        ..Default::default()
    };

    eframe::run_native(
        "Event Horizon",
        options,
        Box::new(move |cc| {
            let mut app = app::App::new(cc, force_cpu, smoke);
            if start_tour {
                app.start_tour();
            }
            if spawn_demo {
                app.spawn_demo();
            }
            if photon_demo {
                app.fire_demo_photon();
            }
            if gateway_demo {
                app.spawn_gateway();
            }
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| anyhow::anyhow!("eframe failed: {e}"))?;
    Ok(())
}
