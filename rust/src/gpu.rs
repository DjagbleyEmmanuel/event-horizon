use anyhow::{anyhow, Result};
use bytemuck::{Pod, Zeroable};
use eframe::wgpu;

use crate::kerr::{self, app_to_kerr, Vec3 as KVec3};
use crate::kerr_cpu;
use crate::params::RenderParams;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniforms {
    r_size: [f32; 4],
    cam: [f32; 4],
    p0: [f32; 4],
    p1: [f32; 4],
    p2: [f32; 4],
    p3: [f32; 4],
    p4: [f32; 4],
    bv: [f32; 4],
}

struct Targets {
    w: u32,
    h: u32,
    main_tex: wgpu::Texture,
    main_view: wgpu::TextureView,
    bloom_tex: wgpu::Texture,
    bloom_view: wgpu::TextureView,
    present_tex: wgpu::Texture,
    present_view: wgpu::TextureView,
    present_bind: wgpu::BindGroup,
    bloom_bind: wgpu::BindGroup,
}

pub struct GpuRenderer {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    target_format: wgpu::TextureFormat,
    target_srgb: bool,

    main_pipeline: wgpu::RenderPipeline,
    bloom_pipeline: wgpu::RenderPipeline,
    present_pipeline: wgpu::RenderPipeline,

    uniform_buf: wgpu::Buffer,
    present_uniform: wgpu::Buffer,
    main_bind: wgpu::BindGroup,
    present_bgl: wgpu::BindGroupLayout,
    bloom_bgl: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    kerr_pipeline: Option<wgpu::ComputePipeline>,
    kerr_uniform: Option<wgpu::Buffer>,
    kerr_out: Option<wgpu::Buffer>,
    kerr_bind: Option<wgpu::BindGroup>,
    kerr_read: Option<wgpu::Buffer>,
    kerr_out_size: u64,
    targets: Option<Targets>,
    pub adapter_name: String,
}

pub fn create_headless_device() -> Result<(wgpu::Device, wgpu::Queue, String)> {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = wgpu::Backends::all();
    let instance = wgpu::Instance::new(desc);
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        force_fallback_adapter: false,
        compatible_surface: None,
    }))
    .map_err(|e| anyhow!("no suitable GPU adapter: {e}"))?;
    let info = adapter.get_info();
    let name = format!("{} ({:?}, {:?})", info.name, info.backend, info.device_type);
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("event-horizon"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::default(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|e| anyhow!("device request failed: {e}"))?;
    Ok((device, queue, name))
}

fn fullscreen_target(format: wgpu::TextureFormat) -> Option<wgpu::ColorTargetState> {
    Some(wgpu::ColorTargetState {
        format,
        blend: None,
        write_mask: wgpu::ColorWrites::ALL,
    })
}

impl GpuRenderer {
    pub fn new(
        device: wgpu::Device,
        queue: wgpu::Queue,
        target_format: wgpu::TextureFormat,
        adapter_name: String,
    ) -> Result<Self> {
        let target_srgb = matches!(
            target_format,
            wgpu::TextureFormat::Rgba8UnormSrgb | wgpu::TextureFormat::Bgra8UnormSrgb
        );

        let main_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("main-bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let present_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("present-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        let bloom_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bloom-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let error_scope = device.push_error_scope(wgpu::ErrorFilter::Validation);

        let main_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("black-hole"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });
        let bloom_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("bloom"),
            source: wgpu::ShaderSource::Wgsl(include_str!("bloom.wgsl").into()),
        });
        let present_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("present"),
            source: wgpu::ShaderSource::Wgsl(include_str!("present.wgsl").into()),
        });

        let main_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("main-layout"),
            bind_group_layouts: &[Some(&main_bgl)],
            immediate_size: 0,
        });
        let bloom_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("bloom-layout"),
            bind_group_layouts: &[Some(&bloom_bgl)],
            immediate_size: 0,
        });
        let present_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("present-layout"),
            bind_group_layouts: &[Some(&present_bgl)],
            immediate_size: 0,
        });

        let make_pipeline = |module: &wgpu::ShaderModule,
                             layout: &wgpu::PipelineLayout,
                             format: wgpu::TextureFormat,
                             label: &str| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),
                    targets: &[fullscreen_target(format)],
                }),
                multiview_mask: None,
                cache: None,
            })
        };

        let main_pipeline = make_pipeline(
            &main_module,
            &main_layout,
            wgpu::TextureFormat::Rgba8Unorm,
            "main-pipeline",
        );
        let bloom_pipeline = make_pipeline(
            &bloom_module,
            &bloom_layout,
            wgpu::TextureFormat::Rgba8Unorm,
            "bloom-pipeline",
        );
        let present_pipeline = make_pipeline(
            &present_module,
            &present_layout,
            target_format,
            "present-pipeline",
        );

        let err = pollster::block_on(error_scope.pop());
        if let Some(e) = err {
            for (name, module) in [
                ("shader.wgsl", &main_module),
                ("bloom.wgsl", &bloom_module),
                ("present.wgsl", &present_module),
            ] {
                let info = pollster::block_on(module.get_compilation_info());
                for m in info.messages {
                    let loc = m
                        .location
                        .map(|l| format!("{}:{}", l.line_number, l.line_position))
                        .unwrap_or_else(|| "?".to_string());
                    eprintln!("[shader {name}] {loc} {:?} {}", m.message_type, m.message);
                }
            }
            return Err(anyhow!("GPU pipeline validation failed: {e}"));
        }

        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("uniforms"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let present_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("present-uniform"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let main_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("main-bind"),
            layout: &main_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buf.as_entire_binding(),
            }],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("linear-sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        let kerr_pipeline = match device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("kerr"),
            source: wgpu::ShaderSource::Wgsl(include_str!("kerr.wgsl").into()),
        }) {
            module => Some(
                device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some("kerr"),
                    layout: None,
                    module: &module,
                    entry_point: Some("main"),
                    compilation_options: Default::default(),
                    cache: None,
                }),
            ),
        };
        let kerr_uniform = Some(device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("kerr-uniform"),
            size: 720,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        }));
        let kerr_out: Option<wgpu::Buffer> = None;
        let kerr_bind: Option<wgpu::BindGroup> = None;
        let kerr_read: Option<wgpu::Buffer> = None;

        Ok(Self {
            device,
            queue,
            target_format,
            target_srgb,
            main_pipeline,
            bloom_pipeline,
            present_pipeline,
            uniform_buf,
            present_uniform,
            main_bind,
            present_bgl,
            bloom_bgl,
            sampler,
            kerr_pipeline,
            kerr_uniform,
            kerr_out,
            kerr_bind,
            kerr_read,
            kerr_out_size: 0,
            targets: None,
            adapter_name,
        })
    }

    fn ensure_targets(&mut self, w: u32, h: u32) {
        if let Some(t) = &self.targets {
            if t.w == w && t.h == h {
                return;
            }
        }
        let main_tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("main-target"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let main_view = main_tex.create_view(&wgpu::TextureViewDescriptor::default());

        let bw = (w / 8).max(1);
        let bh = (h / 8).max(1);
        let bloom_tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("bloom-target"),
            size: wgpu::Extent3d {
                width: bw,
                height: bh,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let bloom_view = bloom_tex.create_view(&wgpu::TextureViewDescriptor::default());

        let present_tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("present-target"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.target_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let present_view = present_tex.create_view(&wgpu::TextureViewDescriptor::default());

        let present_bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("present-bind"),
            layout: &self.present_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&main_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&bloom_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: self.present_uniform.as_entire_binding(),
                },
            ],
        });
        let bloom_bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bloom-bind"),
            layout: &self.bloom_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&main_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });

        self.targets = Some(Targets {
            w,
            h,
            main_tex,
            main_view,
            bloom_tex,
            bloom_view,
            present_tex,
            present_view,
            present_bind,
            bloom_bind,
        });
    }

    fn uniforms(&self, p: &RenderParams) -> Uniforms {
        let cam = p.camera_pos();
        let bv = p.beta();
        Uniforms {
            r_size: [p.width as f32, p.height as f32, 0.0, 0.0],
            cam: [cam[0], cam[1], cam[2], 0.0],
            p0: [
                p.phase,
                1.0 / (p.fov_deg.to_radians() * 0.5).tan(),
                p.temp,
                p.brightness,
            ],
            p1: [
                p.doppler,
                if p.lensing { 1.0 } else { 0.0 },
                p.exposure,
                if p.stars { 1.0 } else { 0.0 },
            ],
            p2: [
                p.effective_steps() as f32,
                if p.disk { 1.0 } else { 0.0 },
                p.rh(),
                p.rin(),
            ],
            p3: [p.spin, p.thick, p.jet, if p.hotspot { 1.0 } else { 0.0 }],
            p4: [
                if p.aces { 1.0 } else { 0.0 },
                p.view as f32,
                if p.test_sky { 1.0 } else { 0.0 },
                0.0,
            ],
            bv: [bv[0], bv[1], bv[2], 0.0],
        }
    }

    pub fn render(&mut self, p: &RenderParams, do_present: bool) -> Result<()> {
        let w = p.width.max(1);
        let h = p.height.max(1);
        self.ensure_targets(w, h);
        let u = self.uniforms(p);
        self.queue
            .write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(&u));

        let targets = self.targets.as_ref().unwrap();
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame"),
            });

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("main-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &targets.main_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.main_pipeline);
            pass.set_bind_group(0, &self.main_bind, &[]);
            pass.draw(0..3, 0..1);
        }

        if p.bloom > 0.0 {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("bloom-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &targets.bloom_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.bloom_pipeline);
            pass.set_bind_group(0, &targets.bloom_bind, &[]);
            pass.draw(0..3, 0..1);
        }

        if do_present {
            let pb = [
                p.bloom,
                if self.target_srgb { 1.0f32 } else { 0.0 },
                0.0,
                0.0,
            ];
            self.queue
                .write_buffer(&self.present_uniform, 0, bytemuck::cast_slice(&pb));
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("present-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &targets.present_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.present_pipeline);
            pass.set_bind_group(0, &targets.present_bind, &[]);
            pass.draw(0..3, 0..1);
        }

        self.queue.submit(Some(encoder.finish()));
        Ok(())
    }

    pub fn present_view(&self) -> Option<&wgpu::TextureView> {
        self.targets.as_ref().map(|t| &t.present_view)
    }

    pub fn render_size(&self) -> (u32, u32) {
        self.targets.as_ref().map(|t| (t.w, t.h)).unwrap_or((0, 0))
    }

    pub fn read_main(&mut self) -> Result<(u32, u32, Vec<u8>)> {
        let (w, h) = {
            let t = self
                .targets
                .as_ref()
                .ok_or_else(|| anyhow!("no render target"))?;
            (t.w, t.h)
        };
        let padded_row = ((w * 4 + 255) / 256) * 256;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: (padded_row as u64) * (h as u64),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let targets = self.targets.as_ref().unwrap();
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("readback-encoder"),
            });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &targets.main_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_row),
                    rows_per_image: Some(h),
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(Some(encoder.finish()));

        let slice = buffer.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| anyhow!("poll failed: {e:?}"))?;
        rx.recv()
            .map_err(|e| anyhow!("map channel failed: {e}"))?
            .map_err(|e| anyhow!("buffer map failed: {e}"))?;

        let data = slice.get_mapped_range();
        let mut out = vec![0u8; (w * h * 4) as usize];
        for y in 0..h as usize {
            let src = &data[y * padded_row as usize..y * padded_row as usize + (w * 4) as usize];
            let dst = &mut out[y * (w * 4) as usize..(y + 1) * (w * 4) as usize];
            dst.copy_from_slice(src);
        }
        drop(data);
        buffer.unmap();
        Ok((w, h, out))
    }
    /// Render one frame with the Kerr WGSL compute shader; returns RGBA8 (top-down).
    pub fn render_kerr(&mut self, p: &RenderParams) -> Result<Vec<u8>> {
        let pipe = self
            .kerr_pipeline
            .as_ref()
            .ok_or_else(|| anyhow!("no Kerr pipeline"))?;
        let ubuf = self
            .kerr_uniform
            .as_ref()
            .ok_or_else(|| anyhow!("no Kerr uniform buffer"))?;
        let w = p.width.max(1) as u32;
        let h = p.height.max(1) as u32;
        let out_size = w as u64 * h as u64 * 2 * 16;

        if self.kerr_out.is_none() || self.kerr_out_size != out_size {
            let out = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("kerr-out"),
                size: out_size,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            });
            self.kerr_out_size = out_size;
            let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("kerr-bind"),
                layout: &pipe.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: ubuf.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: out.as_entire_binding(),
                    },
                ],
            });
            self.kerr_read = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("kerr-read"),
                size: out_size,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
            self.kerr_out = Some(out);
            self.kerr_bind = Some(bind);
        }
        let out = self.kerr_out.as_ref().unwrap();
        let bind = self.kerr_bind.as_ref().unwrap().clone();

        let a = p.spin as f64;
        let ap = p.camera_pos();
        let app_pos = [ap[0] as f64, ap[1] as f64, ap[2] as f64];
        let pk = app_to_kerr(app_pos);
        let forward = pk.mul(-1.0).normalized();
        let mut right = forward.cross(KVec3(0.0, 0.0, 1.0));
        if right.norm() < 1e-9 {
            right = KVec3(1.0, 0.0, 0.0);
        }
        let right = right.normalized();
        let up = right.cross(forward);
        let cam = kerr::Camera::new(a, app_pos, p.observer, forward, right, up);
        let eps = if p.ring_quality { 0.03 } else { p.eps_s as f64 };
        let steps = if p.ring_quality {
            900
        } else {
            (p.effective_steps() as usize)
                .max((p.dist as usize) * 8)
                .min(1500)
        };
        let flares = kerr_cpu::make_flares(p);
        let mut u: Vec<f32> = Vec::with_capacity(180);
        u.extend_from_slice(&[w as f32, h as f32, 0.0, 0.0]);
        u.extend_from_slice(&[cam.pos.0 as f32, cam.pos.1 as f32, cam.pos.2 as f32, 0.0]);
        for v in [cam.u, cam.ef, cam.er, cam.eu] {
            u.extend_from_slice(&[v[0] as f32, v[1] as f32, v[2] as f32, v[3] as f32]);
        }
        u.extend_from_slice(&[
            p.spin,
            kerr::horizon_rs_m(a) as f32,
            kerr::isco_m(a) as f32,
            1.0 / (p.fov_deg.to_radians() * 0.5).tan(),
        ]);
        u.extend_from_slice(&[eps as f32, steps as f32, p.t_sim as f32, p.turb_sigma]);
        u.extend_from_slice(&[p.turb_corr, flares.len() as f32, p.ring_boost, p.brightness]);
        u.extend_from_slice(&[p.temp, p.doppler, 26.0, if p.disk { 1.0 } else { 0.0 }]);
        let spot = if p.hotspot {
            [6.0, 1.0, 0.5, 2.0 * p.flare_brightness]
        } else {
            [0.0; 4]
        };
        u.extend_from_slice(&[
            if p.hotspot { 1.0 } else { 0.0 },
            p.rk_order as f32,
            p.view as f32,
            if p.test_sky {
                1.0
            } else if p.stars {
                0.0
            } else {
                2.0
            },
        ]);
        u.extend_from_slice(&spot);
        u.extend_from_slice(&[0.0, 0.0, 0.0, 0.0]);
        for i in 0..32 {
            let f = flares.get(i / 2);
            let v = if i % 2 == 0 {
                f.map(|x| [x.r0 as f32, x.phi0 as f32, x.t0 as f32, x.amp as f32])
            } else {
                f.map(|x| {
                    [
                        x.tau_r as f32,
                        x.tau_d as f32,
                        x.sig_r as f32,
                        x.sig_phi as f32,
                    ]
                })
            };
            u.extend_from_slice(&v.unwrap_or([0.0; 4]));
        }
        self.queue.write_buffer(ubuf, 0, bytemuck::cast_slice(&u));

        let read = self.kerr_read.as_ref().unwrap().clone();
        let mut enc = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_compute_pass(&Default::default());
            pass.set_pipeline(pipe);
            pass.set_bind_group(0, &bind, &[]);
            pass.dispatch_workgroups((w + 7) / 8, (h + 7) / 8, 1);
        }
        enc.copy_buffer_to_buffer(out, 0, &read, 0, out_size);
        self.queue.submit(Some(enc.finish()));
        let slice = read.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| anyhow!("poll failed: {e:?}"))?;
        rx.recv()
            .map_err(|e| anyhow!("map channel failed: {e}"))?
            .map_err(|e| anyhow!("buffer map failed: {e}"))?;
        let data = slice.get_mapped_range();
        let floats: &[f32] = bytemuck::cast_slice(&data);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for i in 0..(w * h) as usize {
            let c = [floats[8 * i], floats[8 * i + 1], floats[8 * i + 2]];
            for ch in 0..3 {
                let mut v = c[ch] * p.exposure;
                v = if p.aces {
                    (v * (2.51 * v + 0.03) / (v * (2.43 * v + 0.59) + 0.14)).clamp(0.0, 1.0)
                } else {
                    1.0 - (-v).exp()
                };
                rgba[i * 4 + ch] = (v.powf(1.0 / 2.2).clamp(0.0, 1.0) * 255.0) as u8;
            }
            rgba[i * 4 + 3] = 255;
        }
        drop(data);
        read.unmap();
        Ok(rgba)
    }
}
