use std::time::Instant;

use eframe::egui;
use eframe::wgpu;

use crate::cpu;
use crate::gpu::GpuRenderer;
use crate::kerr_cpu;
use crate::params::{RenderParams, TIER_FRACTIONS};
use crate::physics::{self, ObserverMode};
use crate::settings;

const PANEL_BG: egui::Color32 = egui::Color32::from_rgba_premultiplied(8, 12, 20, 214);
const BORDER: egui::Color32 = egui::Color32::from_rgba_premultiplied(120, 190, 255, 71);
const TEXT: egui::Color32 = egui::Color32::from_rgb(207, 230, 255);
const DIM: egui::Color32 = egui::Color32::from_rgb(127, 155, 184);
const ACCENT: egui::Color32 = egui::Color32::from_rgb(255, 179, 92);
const HIGHLIGHT: egui::Color32 = egui::Color32::from_rgb(111, 211, 255);

#[derive(Clone)]
pub struct AppState {
    pub dist: f32,
    pub log_mass: f32,
    pub fov: f32,
    pub spin: f32,
    pub temp: f32,
    pub thick: f32,
    pub jet: f32,
    pub brightness: f32,
    pub doppler: f32,
    pub rotation: f32,
    pub lensing: bool,
    pub disk: bool,
    pub stars: bool,
    pub auto_orbit: bool,
    pub hotspot: bool,
    pub aces: bool,
    pub observer: ObserverMode,
    pub view: u32,
    pub exposure: f32,
    pub bloom: f32,
    pub render_scale: f32,
    pub steps: u32,
    pub yaw: f32,
    pub pitch: f32,
    pub tier: usize,
    pub test_sky: bool,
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
    pub fps_cap: u32,
    pub auto_quality: bool,
    pub auto_zoom: bool,
    pub cpu_kerr: bool,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            dist: 14.0,
            log_mass: 6.63,
            fov: 60.0,
            spin: 0.6,
            temp: 6500.0,
            thick: 0.0,
            jet: 0.5,
            brightness: 1.2,
            doppler: 1.0,
            rotation: 4.0,
            lensing: true,
            disk: true,
            stars: true,
            auto_orbit: true,
            hotspot: false,
            aces: false,
            observer: ObserverMode::Static,
            view: 0,
            exposure: 1.1,
            bloom: 0.0,
            render_scale: 0.6,
            steps: 220,
            yaw: 0.6,
            pitch: 0.16,
            tier: 0,
            test_sky: false,
            integrator_kerr: true,
            rk_order: 4,
            eps_s: 0.06,
            ring_quality: false,
            ring_boost: 1.0,
            ssaa: 2,
            t_sim: 0.0,
            time_rate: 8.0,
            paused: false,
            turb_sigma: 0.7,
            turb_corr: 1.5,
            flare_rate: 1.5,
            flare_brightness: 3.0,
            seed: 1,
            fps_cap: 60,
            auto_quality: false,
            auto_zoom: true,
            cpu_kerr: false,
        }
    }
}

impl AppState {
    pub fn params(&self, w: u32, h: u32, phase: f32) -> RenderParams {
        let effective_fov = if self.auto_zoom {
            ((self.fov as f64 * 14.0 / self.dist.max(1.0) as f64) as f32).clamp(8.0, self.fov)
        } else {
            self.fov
        };
        RenderParams {
            width: w,
            height: h,
            yaw: self.yaw,
            pitch: self.pitch,
            dist: self.dist,
            spin: self.spin,
            fov_deg: effective_fov,
            log_mass: self.log_mass,
            temp: self.temp,
            thick: self.thick,
            jet: self.jet,
            brightness: self.brightness,
            doppler: self.doppler,
            rotation: self.rotation,
            exposure: self.exposure,
            bloom: self.bloom,
            render_scale: self.render_scale,
            steps: self.steps,
            lensing: self.lensing,
            disk: self.disk,
            stars: self.stars,
            hotspot: self.hotspot,
            aces: self.aces,
            observer: self.observer,
            view: self.view,
            test_sky: self.test_sky,
            phase,
            tier: self.tier,
            integrator_kerr: self.integrator_kerr,
            rk_order: self.rk_order,
            eps_s: self.eps_s,
            ring_quality: self.ring_quality,
            ring_boost: self.ring_boost,
            ssaa: self.ssaa,
            t_sim: self.t_sim,
            time_rate: self.time_rate,
            paused: self.paused,
            turb_sigma: self.turb_sigma,
            turb_corr: self.turb_corr,
            flare_rate: self.flare_rate,
            flare_brightness: self.flare_brightness,
            seed: self.seed,
            test_flat_disk: false,
        }
    }
}

struct TelRow {
    label: String,
    value: String,
    color: egui::Color32,
}

pub struct App {
    pub state: AppState,
    gpu: Option<GpuRenderer>,
    gpu_error: Option<String>,
    cpu_mode: bool,
    adapter_name: String,
    present_id: Option<egui::TextureId>,
    present_size: (u32, u32),
    cpu_tex: Option<egui::TextureHandle>,
    cpu_size: (usize, usize),
    last_render_size: (u32, u32),
    last_time: Instant,
    fps: f32,
    gov_timer: f32,
    tel_timer: f32,
    telemetry: Vec<TelRow>,
    tau: f64,
    t: f64,
    phase: f32,
    plunging: bool,
    show_hud: bool,
    frame_count: u64,
    smoke_deadline: Option<Instant>,
    save_timer: f32,
    force_cpu: bool,
}

impl App {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        force_cpu: bool,
        smoke_seconds: Option<f32>,
    ) -> Self {
        setup_style(&cc.egui_ctx);
        let mut gpu = None;
        let mut gpu_error = None;
        let mut adapter_name = "unknown adapter".to_string();
        let mut cpu_mode = force_cpu;
        if force_cpu {
            gpu_error = Some("CPU mode forced on the command line".to_string());
        }

        if force_cpu {
            // skip GPU pipeline creation entirely
        } else if let Some(rs) = &cc.wgpu_render_state {
            let info = rs.adapter.get_info();
            adapter_name = format!("{} ({:?})", info.name, info.backend);
            match GpuRenderer::new(
                rs.device.clone(),
                rs.queue.clone(),
                rs.target_format,
                adapter_name.clone(),
            ) {
                Ok(g) => gpu = Some(g),
                Err(e) => {
                    eprintln!("GPU pipeline initialization failed: {e:#}");
                    eprintln!("Falling back to the multithreaded CPU renderer.");
                    gpu_error = Some(format!("{e:#}"));
                    cpu_mode = true;
                }
            }
        } else {
            gpu_error = Some("no wgpu render state available".to_string());
            cpu_mode = true;
        }

        let mut app = Self {
            state: AppState::default(),
            gpu,
            gpu_error,
            cpu_mode,
            adapter_name,
            present_id: None,
            present_size: (0, 0),
            cpu_tex: None,
            cpu_size: (0, 0),
            last_render_size: (0, 0),
            last_time: Instant::now(),
            fps: 60.0,
            gov_timer: 0.0,
            tel_timer: 1.0,
            telemetry: Vec::new(),
            tau: 0.0,
            t: 0.0,
            phase: 0.0,
            plunging: false,
            show_hud: true,
            frame_count: 0,
            smoke_deadline: smoke_seconds
                .map(|s| Instant::now() + std::time::Duration::from_secs_f32(s)),
            save_timer: 0.0,
            force_cpu,
        };
        settings::load(&mut app.state);
        app.refresh_telemetry();
        app
    }

    fn refresh_telemetry(&mut self) {
        let s = &self.state;
        let m = 10f64.powf(s.log_mass as f64);
        let rs_km = physics::schwarzschild_km(s.log_mass as f64);
        let rh = physics::horizon_rs(s.spin as f64);
        let rin = physics::isco_rs(s.spin as f64);
        let rate = physics::clock_rate(s.observer, s.dist as f64);
        let tidal = physics::tidal_g(s.log_mass as f64, s.dist as f64);
        let _ = m;

        let mut rows = Vec::with_capacity(18);
        rows.push(TelRow {
            label: "Schwarzschild radius".into(),
            value: physics::fmt_distance_km(rs_km),
            color: TEXT,
        });
        rows.push(TelRow {
            label: "Distance".into(),
            value: format!(
                "{} Rs · {}",
                physics::sig3(s.dist as f64),
                physics::fmt_distance_km(rs_km * s.dist as f64)
            ),
            color: TEXT,
        });
        rows.push(TelRow {
            label: "Inclination".into(),
            value: format!("{:.1}°", 90.0 - (s.pitch.to_degrees()).abs()),
            color: TEXT,
        });
        rows.push(TelRow {
            label: "Azimuth".into(),
            value: format!("{:.1}°", s.yaw.to_degrees().rem_euclid(360.0)),
            color: TEXT,
        });
        rows.push(TelRow {
            label: "Clock rate dτ/dt".into(),
            value: format!("{rate:.4}"),
            color: if rate < 0.5 { ACCENT } else { TEXT },
        });
        rows.push(TelRow {
            label: "Escape velocity".into(),
            value: format!(
                "{:.1} % c",
                physics::escape_velocity_fraction(s.dist as f64) * 100.0
            ),
            color: TEXT,
        });
        rows.push(TelRow {
            label: "Horizon".into(),
            value: format!("{rh:.3} Rs"),
            color: TEXT,
        });
        rows.push(TelRow {
            label: "ISCO (disk edge)".into(),
            value: format!("{rin:.3} Rs"),
            color: TEXT,
        });
        rows.push(TelRow {
            label: "Photon sphere".into(),
            value: "1.50 Rs".into(),
            color: TEXT,
        });
        rows.push(TelRow {
            label: "Tidal, 2 m body".into(),
            value: physics::fmt_g(tidal),
            color: if tidal > 10.0 { ACCENT } else { TEXT },
        });
        let crossed = s.dist < rh as f32 || (s.observer == ObserverMode::FreeFall && s.dist < 0.97);
        rows.push(TelRow {
            label: "Status".into(),
            value: if crossed {
                "HORIZON CROSSED".into()
            } else {
                "stable orbit".into()
            },
            color: if crossed { ACCENT } else { DIM },
        });
        rows.push(TelRow {
            label: "ISCO orbit period".into(),
            value: physics::fmt_time(physics::isco_period_s(s.log_mass as f64)),
            color: TEXT,
        });
        rows.push(TelRow {
            label: "Hawking temp".into(),
            value: format!("{:.2e} K", physics::hawking_temp_k(s.log_mass as f64)),
            color: TEXT,
        });
        rows.push(TelRow {
            label: "Your clock".into(),
            value: physics::fmt_time(self.tau),
            color: TEXT,
        });
        rows.push(TelRow {
            label: "Far-away clock".into(),
            value: physics::fmt_time(self.t),
            color: TEXT,
        });
        let (rw, rh_px) = self.last_render_size;
        rows.push(TelRow {
            label: "Frame rate".into(),
            value: format!("{:.0} fps · {}x{}", self.fps, rw, rh_px),
            color: TEXT,
        });
        rows.push(TelRow {
            label: "Quality tier".into(),
            value: format!("{} / 4", s.tier + 1),
            color: TEXT,
        });
        rows.push(TelRow {
            label: "T_sim".into(),
            value: format!(
                "{:.1} M / {}",
                self.state.t_sim,
                physics::fmt_time(self.state.t_sim * 4.925e-6 * 10.0f64.powf(s.log_mass as f64))
            ),
            color: TEXT,
        });
        rows.push(TelRow {
            label: "Active flares".into(),
            value: format!(
                "{}",
                (self.state.flare_rate * self.state.t_sim as f32 / 100.0).floor() as i32
            ),
            color: TEXT,
        });
        rows.push(TelRow {
            label: "Integrator".into(),
            value: if self.state.integrator_kerr {
                format!("Kerr RK{}", self.state.rk_order)
            } else {
                "Legacy".into()
            },
            color: TEXT,
        });
        rows.push(TelRow {
            label: "GPU".into(),
            value: if self.cpu_mode {
                "CPU safe mode".into()
            } else {
                self.adapter_name.clone()
            },
            color: if self.cpu_mode { ACCENT } else { DIM },
        });
        self.telemetry = rows;
    }

    fn reset(&mut self) {
        self.state = AppState::default();
        self.tau = 0.0;
        self.t = 0.0;
        self.phase = 0.0;
        self.plunging = false;
        self.tel_timer = 1.0;
        settings::save(&self.state);
    }

    fn try_gpu_retry(&mut self, frame: &eframe::Frame) {
        if let Some(rs) = frame.wgpu_render_state() {
            match GpuRenderer::new(
                rs.device.clone(),
                rs.queue.clone(),
                rs.target_format,
                self.adapter_name.clone(),
            ) {
                Ok(g) => {
                    self.gpu = Some(g);
                    self.cpu_mode = false;
                    self.gpu_error = None;
                    self.present_id = None;
                    self.present_size = (0, 0);
                }
                Err(e) => {
                    eprintln!("GPU retry failed: {e:#}");
                    self.gpu_error = Some(format!("{e:#}"));
                    self.cpu_mode = true;
                }
            }
        }
    }

    fn controls(&mut self, ui: &mut egui::Ui, frame: &eframe::Frame) {
        ui.label(
            egui::RichText::new("EVENT HORIZON")
                .color(ACCENT)
                .size(19.0)
                .strong(),
        );
        ui.label(
            egui::RichText::new("native black hole · G = c = 1 · Rs = 1")
                .color(DIM)
                .size(10.0),
        );
        ui.add_space(8.0);

        ui.horizontal_wrapped(|ui| {
            let btn = |ui: &mut egui::Ui, text: &str| {
                ui.add(
                    egui::Button::new(egui::RichText::new(text).size(11.0).color(TEXT))
                        .fill(egui::Color32::from_rgba_premultiplied(18, 28, 42, 220))
                        .stroke(egui::Stroke::new(1.0, BORDER)),
                )
            };
            if btn(ui, "Sgr A*").clicked() {
                self.state.log_mass = 6.63;
            }
            if btn(ui, "M87*").clicked() {
                self.state.log_mass = 9.81;
            }
            if btn(ui, "Cyg X-1").clicked() {
                self.state.log_mass = 1.32;
            }
            if btn(ui, "Plunge").clicked() {
                self.plunging = true;
            }
            if btn(ui, "Reset").clicked() {
                self.reset();
            }
            let label = if self.cpu_mode {
                "GPU mode"
            } else {
                "CPU mode"
            };
            if btn(ui, label).clicked() {
                if self.cpu_mode {
                    self.try_gpu_retry(frame);
                } else {
                    self.cpu_mode = true;
                }
            }
        });

        if let Some(e) = &self.gpu_error {
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(format!("GPU: {e}"))
                    .color(ACCENT)
                    .size(9.5),
            );
        }

        ui.spacing_mut().slider_width = 132.0;

        section(ui, "INTEGRATOR");
        egui::ComboBox::from_id_salt("integrator")
            .selected_text(if self.state.integrator_kerr {
                "Kerr (accurate)"
            } else {
                "Legacy (approximate)"
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.state.integrator_kerr, true, "Kerr (accurate)");
                ui.selectable_value(
                    &mut self.state.integrator_kerr,
                    false,
                    "Legacy (approximate)",
                );
            });
        ui.add(egui::Slider::new(&mut self.state.eps_s, 0.005..=0.15).text("Adaptive eps"));

        section(ui, "OBSERVER");
        ui.add(
            egui::Slider::new(&mut self.state.dist, 1.3..=60.0)
                .logarithmic(true)
                .text("Distance (Rs)"),
        );
        ui.add(egui::Slider::new(&mut self.state.log_mass, 0.5..=10.0).text("Mass log10(M☉)"));
        ui.add(egui::Slider::new(&mut self.state.fov, 35.0..=110.0).text("Field of view"));
        ui.add(egui::Slider::new(&mut self.state.spin, 0.0..=0.998).text("Spin a/M"));
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Observer").color(DIM).size(11.0));
            egui::ComboBox::from_id_salt("observer-mode")
                .selected_text(match self.state.observer {
                    ObserverMode::Static => "Static",
                    ObserverMode::Orbiting => "Orbiting (aberration)",
                    ObserverMode::FreeFall => "Free-fall plunge",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.state.observer, ObserverMode::Static, "Static");
                    ui.selectable_value(
                        &mut self.state.observer,
                        ObserverMode::Orbiting,
                        "Orbiting (aberration)",
                    );
                    ui.selectable_value(
                        &mut self.state.observer,
                        ObserverMode::FreeFall,
                        "Free-fall plunge",
                    );
                });
        });

        section(ui, "ACCRETION DISK");
        ui.add(egui::Slider::new(&mut self.state.temp, 3000.0..=12000.0).text("Inner temp (K)"));
        let thick_text = if self.state.thick < 0.01 {
            "Disk thickness (thin)"
        } else {
            "Disk thickness"
        };
        ui.add(egui::Slider::new(&mut self.state.thick, 0.0..=1.5).text(thick_text));
        ui.add(egui::Slider::new(&mut self.state.jet, 0.0..=2.0).text("Jet power"));
        ui.add(egui::Slider::new(&mut self.state.brightness, 0.2..=3.0).text("Brightness"));
        ui.add(egui::Slider::new(&mut self.state.doppler, 0.0..=1.0).text("Doppler beaming"));
        ui.add(egui::Slider::new(&mut self.state.rotation, 0.0..=20.0).text("Disk rotation rate"));

        section(ui, "PHYSICS");
        ui.checkbox(&mut self.state.lensing, "Gravitational lensing");
        ui.checkbox(&mut self.state.disk, "Accretion disk");
        ui.checkbox(&mut self.state.stars, "Starfield");
        ui.checkbox(&mut self.state.auto_orbit, "Auto orbit");
        ui.checkbox(&mut self.state.hotspot, "Orbiting hot spot");
        ui.checkbox(&mut self.state.aces, "Photographic tone map");
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("View").color(DIM).size(11.0));
            egui::ComboBox::from_id_salt("view-mode")
                .selected_text(match self.state.view {
                    0 => "Realistic",
                    1 => "Redshift map",
                    _ => "Image order",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.state.view, 0, "Realistic");
                    ui.selectable_value(&mut self.state.view, 1, "Redshift map");
                    ui.selectable_value(&mut self.state.view, 2, "Temperature map");
                    ui.selectable_value(&mut self.state.view, 3, "Image order");
                });
        });

        section(ui, "IMAGE");
        ui.checkbox(&mut self.state.ring_quality, "Ring quality (900 steps)");
        ui.add(
            egui::Slider::new(&mut self.state.ring_boost, 1.0..=20.0)
                .text("Ring boost (visual only)"),
        );
        egui::ComboBox::from_id_salt("ssaa")
            .selected_text(match self.state.ssaa {
                0 => "Off",
                1 => "2x2",
                _ => "Progressive",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.state.ssaa, 0, "Off");
                ui.selectable_value(&mut self.state.ssaa, 1, "2x2");
                ui.selectable_value(&mut self.state.ssaa, 2, "Progressive");
            });
        section(ui, "TIME");
        ui.add(
            egui::Slider::new(&mut self.state.time_rate, 0.0..=60.0)
                .logarithmic(true)
                .text("Time rate (M/s)"),
        );
        ui.horizontal(|ui| {
            if ui
                .button(if self.state.paused { "Play" } else { "Pause" })
                .clicked()
            {
                self.state.paused = !self.state.paused;
            }
            if ui.button("Step +10 M").clicked() {
                self.state.t_sim += 10.0;
            }
        });
        section(ui, "TURBULENCE");
        ui.add(egui::Slider::new(&mut self.state.turb_sigma, 0.0..=1.5).text("Turbulence sigma"));
        ui.add(
            egui::Slider::new(&mut self.state.turb_corr, 0.5..=4.0).text("Correlation length (M)"),
        );
        section(ui, "FLARES");
        ui.add(
            egui::Slider::new(&mut self.state.flare_rate, 0.0..=6.0).text("Flare rate (/100 M)"),
        );
        ui.add(
            egui::Slider::new(&mut self.state.flare_brightness, 0.0..=8.0).text("Flare brightness"),
        );
        ui.add(egui::Slider::new(&mut self.state.seed, 1..=9999).text("Seed"));
        if ui.button("Clear flares").clicked() {
            self.state.flare_rate = 0.0;
        }

        section(ui, "RENDER");
        ui.add(egui::Slider::new(&mut self.state.fps_cap, 15..=144).text("Frame rate cap"));
        ui.checkbox(&mut self.state.auto_quality, "Auto quality governor");
        ui.checkbox(&mut self.state.auto_zoom, "Auto zoom (keep hole visible)");
        ui.checkbox(&mut self.state.cpu_kerr, "Kerr on CPU (slow)");
        ui.add(egui::Slider::new(&mut self.state.tier, 0..=3).text("Quality tier"));
        ui.add(egui::Slider::new(&mut self.state.exposure, 0.3..=3.0).text("Exposure"));
        ui.add(egui::Slider::new(&mut self.state.bloom, 0.0..=1.2).text("Bloom"));
        ui.add(egui::Slider::new(&mut self.state.render_scale, 0.3..=1.0).text("Render scale"));
        ui.add(egui::Slider::new(&mut self.state.steps, 80..=420).text("Ray steps"));
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(format!(
                "pixel budget {:.2} MPix · effective steps {}",
                TIER_FRACTIONS[self.state.tier] * 0.7,
                (self.state.steps as f32 * (0.5 + 0.5 * TIER_FRACTIONS[self.state.tier])).round()
                    as u32
            ))
            .color(DIM)
            .size(9.5),
        );
    }

    fn telemetry_panel(&self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new("TELEMETRY")
                .color(ACCENT)
                .size(12.0)
                .strong(),
        );
        ui.add_space(6.0);
        for row in &self.telemetry {
            ui.horizontal(|ui| {
                ui.add_sized(
                    [142.0, 15.0],
                    egui::Label::new(egui::RichText::new(&row.label).color(DIM).size(10.5)),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new(&row.value).color(row.color).size(10.5));
                });
            });
        }
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(
                "Approximations: gravitomagnetic spin term, analytic disk, phenomenological jet, procedural sky.",
            )
            .color(DIM)
            .size(9.0),
        );
    }
}

fn section(ui: &mut egui::Ui, text: &str) {
    ui.add_space(9.0);
    ui.label(egui::RichText::new(text).color(ACCENT).size(10.5).strong());
    ui.add_space(1.0);
}

fn setup_style(ctx: &egui::Context) {
    ctx.all_styles_mut(|style| {
        style
            .text_styles
            .insert(egui::TextStyle::Body, egui::FontId::monospace(12.0));
        style
            .text_styles
            .insert(egui::TextStyle::Button, egui::FontId::monospace(11.0));
        style
            .text_styles
            .insert(egui::TextStyle::Small, egui::FontId::monospace(10.0));
        style
            .text_styles
            .insert(egui::TextStyle::Heading, egui::FontId::monospace(14.0));
        style.spacing.item_spacing = egui::vec2(6.0, 5.0);
        let mut v = egui::Visuals::dark();
        v.override_text_color = Some(TEXT);
        v.panel_fill = egui::Color32::TRANSPARENT;
        v.window_fill = PANEL_BG;
        v.extreme_bg_color = egui::Color32::from_rgb(12, 18, 28);
        v.widgets.inactive.bg_fill = egui::Color32::from_rgb(18, 26, 38);
        v.widgets.hovered.bg_fill = egui::Color32::from_rgb(28, 40, 58);
        v.widgets.active.bg_fill = egui::Color32::from_rgb(36, 54, 76);
        v.selection.bg_fill = egui::Color32::from_rgb(30, 70, 105);
        style.visuals = v;
    });
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.frame_count += 1;
        if let Some(deadline) = self.smoke_deadline {
            if Instant::now() >= deadline {
                let (rw, rh) = self.last_render_size;
                println!(
                    "SMOKE frames={} fps={:.1} phase={:.4} tau={:.4} t={:.4} render={}x{} cpu={} dist={:.1} fov={:.1} tier={} cap={}",
                    self.frame_count, self.fps, self.phase, self.tau, self.t, rw, rh, self.cpu_mode,
                    self.state.dist, self.state.fov, self.state.tier, self.state.fps_cap
                );
                self.smoke_deadline = None;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        if ctx.input(|i| i.viewport().minimized.unwrap_or(false)) {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
            return;
        }

        let now = Instant::now();
        let raw_dt = (now - self.last_time).as_secs_f32();
        self.last_time = now;
        let dt = raw_dt.clamp(0.0, 0.05);
        if raw_dt > 1e-5 {
            self.fps += (1.0 / raw_dt - self.fps) * 0.05;
        }

        // --- input -------------------------------------------------------
        let (delta, scroll, primary_down) = ctx.input(|i| {
            (
                i.pointer.delta(),
                i.smooth_scroll_delta.y,
                i.pointer.primary_down(),
            )
        });
        if primary_down && (delta.x.abs() > 0.0 || delta.y.abs() > 0.0) {
            self.plunging = false;
        }
        let over_hud = ctx.is_pointer_over_egui();
        if !over_hud && primary_down {
            self.state.yaw -= delta.x * 0.005;
            self.state.pitch = (self.state.pitch + delta.y * 0.005).clamp(-1.5, 1.5);
        }
        if !over_hud && scroll.abs() > 0.0 {
            self.state.dist = (self.state.dist * (scroll * 0.0012).exp()).clamp(1.3, 60.0);
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Space)) {
            self.state.paused = !self.state.paused;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::O)) {
            self.state.auto_orbit = !self.state.auto_orbit;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::H)) {
            self.show_hud = !self.show_hud;
        }

        // --- state update ------------------------------------------------
        if self.state.observer == ObserverMode::Orbiting {
            self.state.yaw +=
                dt * self.state.rotation * 0.5 * (0.5 / self.state.dist.powi(3)).sqrt();
        } else if self.state.auto_orbit {
            self.state.yaw += 0.06 * dt;
        }
        self.phase += dt * self.state.rotation * 0.5;
        if !self.state.paused {
            self.state.t_sim += (dt * self.state.time_rate) as f64;
        }
        let rate = physics::clock_rate(self.state.observer, self.state.dist as f64) as f32;
        self.tau += (dt * rate) as f64;
        self.t += dt as f64;

        if self.plunging {
            if self.state.observer == ObserverMode::FreeFall {
                self.state.dist -= (1.0 / self.state.dist).sqrt() * dt * 3.0;
                if self.state.dist < 0.97 {
                    self.state.dist = 0.96;
                }
            } else {
                let l = self.state.dist.ln();
                let nl = l + (1.3f32.ln() - l) * (dt * 0.3).min(1.0);
                self.state.dist = nl.exp().max(1.32);
            }
        }
        self.state.dist = self.state.dist.clamp(0.9, 60.0);

        // --- render target size -----------------------------------------
        let screen = ctx.content_rect();
        let ppp = ctx.pixels_per_point();
        let aspect = (screen.width() / screen.height().max(1.0)).max(0.1);
        let base_w = (screen.width() * ppp * self.state.render_scale)
            .round()
            .max(1.0) as u32;
        let base_h = (screen.height() * ppp * self.state.render_scale)
            .round()
            .max(1.0) as u32;
        let budget = (700000.0 * TIER_FRACTIONS[self.state.tier]) as u32;
        let mut w = base_w;
        let mut h = base_h;
        if w.saturating_mul(h) > budget {
            let s = (budget as f32 / (w as f32 * h as f32)).sqrt();
            w = ((w as f32 * s).round() as u32).max(1);
            h = ((h as f32 * s).round() as u32).max(1);
        }

        let black = self.state.observer == ObserverMode::FreeFall && self.state.dist < 0.97;
        let params = self.state.params(w, h, self.phase);

        // --- GPU / CPU image ---------------------------------------------
        let mut drawn = false;
        let mut kerr_gpu_pixels: Option<Vec<u8>> = None;
        if !black && !self.cpu_mode && self.state.integrator_kerr {
            if let Some(gpu) = &mut self.gpu {
                match gpu.render_kerr(&params) {
                    Ok(px) => {
                        kerr_gpu_pixels = Some(px);
                    }
                    Err(e) => {
                        let msg = format!("Kerr GPU render failed: {e}");
                        eprintln!("{msg}");
                        self.gpu_error = Some(msg);
                        self.cpu_mode = true;
                    }
                }
            }
        }
        if !black && !self.cpu_mode && !self.state.integrator_kerr {
            let mut failed: Option<String> = None;
            if let Some(gpu) = &mut self.gpu {
                match gpu.render(&params, true) {
                    Ok(()) => drawn = true,
                    Err(e) => failed = Some(format!("{e:#}")),
                }
            }
            if let Some(e) = failed {
                eprintln!("GPU render failed: {e}");
                eprintln!("Switching to the CPU renderer.");
                self.gpu_error = Some(e);
                self.cpu_mode = true;
                drawn = false;
            }
        }

        let mut image_id: Option<egui::TextureId> = None;
        if let Some(pixels) = kerr_gpu_pixels {
            let (gw, gh) = (params.width as usize, params.height as usize);
            let img = egui::ColorImage::from_rgba_unmultiplied([gw, gh], &pixels);
            if let Some(t) = &mut self.cpu_tex {
                t.set(img, egui::TextureOptions::LINEAR);
            } else {
                self.cpu_tex =
                    Some(ctx.load_texture("kerr-gpu-frame", img, egui::TextureOptions::LINEAR));
            }
            image_id = self.cpu_tex.as_ref().map(|t| t.id());
            self.last_render_size = (gw as u32, gh as u32);
        } else if drawn {
            let (gw, gh) = self.gpu.as_ref().unwrap().render_size();
            if self.present_id.is_none() || self.present_size != (gw, gh) {
                if let Some(view) = self.gpu.as_ref().and_then(|g| g.present_view()).cloned() {
                    if let Some(rs) = frame.wgpu_render_state() {
                        let mut renderer = rs.renderer.write();
                        if let Some(id) = self.present_id.take() {
                            renderer.free_texture(&id);
                        }
                        self.present_id = Some(renderer.register_native_texture(
                            &rs.device,
                            &view,
                            wgpu::FilterMode::Linear,
                        ));
                    }
                }
                self.present_size = (gw, gh);
            }
            image_id = self.present_id;
            self.last_render_size = (gw, gh);
        } else if !black {
            // CPU path
            let mut kp = params.clone();
            kp.ring_quality = false;
            kp.rk_order = 2;
            kp.steps = kp.steps.min(150);
            let use_kerr = self.state.integrator_kerr && self.state.cpu_kerr;
            let (cw, ch) = if use_kerr {
                cpu::cpu_dims((self.state.render_scale * 0.7).min(0.56), aspect)
            } else {
                cpu::cpu_dims(self.state.render_scale, aspect)
            };
            let pixels = if use_kerr {
                kerr_cpu::render_kerr(&kp, cw, ch)
            } else {
                cpu::render_cpu(&params, cw, ch)
            };
            let img = egui::ColorImage::from_rgba_unmultiplied([cw, ch], &pixels);
            if let Some(t) = &mut self.cpu_tex {
                t.set(img, egui::TextureOptions::LINEAR);
            } else {
                self.cpu_tex =
                    Some(ctx.load_texture("cpu-frame", img, egui::TextureOptions::LINEAR));
            }
            image_id = self.cpu_tex.as_ref().map(|t| t.id());
            self.last_render_size = (cw as u32, ch as u32);
        } else {
            self.last_render_size = (0, 0);
        }

        // --- paint background -------------------------------------------
        let painter = ctx.layer_painter(egui::LayerId::background());
        if let Some(id) = image_id {
            painter.image(
                id,
                screen,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        } else {
            painter.rect_filled(screen, 0.0, egui::Color32::BLACK);
        }

        // --- HUD ---------------------------------------------------------
        if self.show_hud {
            let frame_style = egui::Frame::new()
                .fill(PANEL_BG)
                .stroke(egui::Stroke::new(1.0, BORDER))
                .inner_margin(egui::Margin::same(12));
            egui::Panel::left("controls")
                .resizable(false)
                .exact_size(300.0)
                .frame(frame_style)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        self.controls(ui, frame);
                    });
                });
            egui::Panel::right("telemetry")
                .resizable(false)
                .exact_size(300.0)
                .frame(frame_style)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        self.telemetry_panel(ui);
                    });
                });

            let reticle = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("reticle"),
            ));
            let c = screen.center();
            let col = egui::Color32::from_rgba_unmultiplied(180, 220, 255, 90);
            reticle.circle_stroke(c, 42.0, egui::Stroke::new(1.0, col));
            reticle.line_segment(
                [egui::pos2(c.x - 7.0, c.y), egui::pos2(c.x + 7.0, c.y)],
                egui::Stroke::new(1.0, col),
            );
            reticle.line_segment(
                [egui::pos2(c.x, c.y - 7.0), egui::pos2(c.x, c.y + 7.0)],
                egui::Stroke::new(1.0, col),
            );

            egui::Area::new(egui::Id::new("footer"))
                .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -10.0))
                .interactable(false)
                .show(&ctx, |ui| {
                    ui.label(
                        egui::RichText::new(
                            "drag: orbit · wheel/pinch: distance · space: pause time · O: toggle orbit · H: hide HUD",
                        )
                        .color(DIM)
                        .size(10.0),
                    );
                });
        }

        // --- telemetry / governor ---------------------------------------
        self.tel_timer += dt;
        if self.tel_timer >= 0.2 {
            self.tel_timer = 0.0;
            self.refresh_telemetry();
        }
        self.save_timer += dt;
        if self.save_timer >= 1.0 {
            self.save_timer = 0.0;
            settings::save(&self.state);
        }
        self.gov_timer += dt;
        if self.state.auto_quality && self.gov_timer >= 1.5 {
            self.gov_timer = 0.0;
            let cap = self.state.fps_cap as f32;
            if self.fps > cap * 0.75 && self.state.tier < 3 {
                self.state.tier += 1;
            } else if self.fps < cap * 0.33 && self.state.tier > 0 {
                self.state.tier -= 1;
            }
        }

        let _ = HIGHLIGHT;
        let cap = self.state.fps_cap.clamp(15, 240) as f32;
        ctx.request_repaint_after(std::time::Duration::from_secs_f32(1.0 / cap));
    }
}
