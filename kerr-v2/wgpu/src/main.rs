use std::collections::HashMap;
use std::io::Write;
use wgpu::util::DeviceExt;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 { eprintln!("usage: wgpuh scene.txt out.f32 [jitter_frames]"); std::process::exit(1); }
    let mut sc: HashMap<String, Vec<f32>> = HashMap::new();
    for line in std::fs::read_to_string(&args[1]).unwrap().lines() {
        let mut it = line.split_whitespace();
        if let Some(k) = it.next() { sc.insert(k.to_string(), it.map(|x| x.parse::<f64>().unwrap() as f32).collect()); }
    }
    let g = |k: &str| sc[k][0];
    let (w, h) = (g("W") as u32, g("H") as u32);
    // uniform block (floats): rsz camPos camU camEf camEr camEu p0 p1 p2 p3 p4 spot jit fl[32]
    let mut ub: Vec<f32> = Vec::new();
    ub.extend([w as f32, h as f32, 0.0, 0.0]);
    ub.extend(&sc["camPos"]); ub.push(0.0);
    for k in ["camU", "camEf", "camEr", "camEu"] { ub.extend(&sc[k]); }
    ub.extend([g("A"), g("RPLUS"), g("RISCO"), g("F")]);
    ub.extend([g("EPS"), g("STEPS"), g("TSIM"), g("SIGMA")]);
    ub.extend([g("CORR"), g("NFL"), g("RINGB"), g("BR")]);
    ub.extend([g("TK"), g("DOP"), g("ROUT"), g("DISKON")]);
    ub.extend([g("SPOTON"), g("RK"), g("VIEW"), g("SKYMODE")]);
    ub.extend(&sc["SPOT"]);
    let jit_index = ub.len();
    ub.extend([0.0, 0.0, 0.0, 0.0]);
    for i in 0..32 {
        match sc.get(&format!("FL{}", i)) { Some(v) => ub.extend(v), None => ub.extend([0.0f32; 4]) }
    }
    assert_eq!(ub.len() % 4, 0);

    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends: wgpu::Backends::VULKAN, ..Default::default() });
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance, compatible_surface: None, force_fallback_adapter: false,
    })).expect("no Vulkan adapter");
    println!("adapter: {} ({:?})", adapter.get_info().name, adapter.get_info().backend);
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: None, required_features: wgpu::Features::empty(), required_limits: wgpu::Limits::default(),
    }, None)).expect("device");
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("kerr"), source: wgpu::ShaderSource::Wgsl(include_str!("kerr.wgsl").into()),
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("kerr"), layout: None, module: &module, entry_point: "main",
    });
    let ubuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("u"), contents: bytemuck::cast_slice(&ub), usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    });
    let out_size = (w as u64) * (h as u64) * 2 * 16;
    let obuf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("out"), size: out_size, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: false });
    let rbuf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("read"), size: out_size, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None, layout: &pipeline.get_bind_group_layout(0),
        entries: &[wgpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() },
                   wgpu::BindGroupEntry { binding: 1, resource: obuf.as_entire_binding() }],
    });
    let frames: usize = if args.len() > 3 { args[3].parse().unwrap() } else { 0 };
    let halton = |mut i: usize, b: usize| { let (mut f, mut r) = (1.0f64, 0.0f64); while i > 0 { f /= b as f64; r += f * (i % b) as f64; i /= b; } r };
    let run = |jx: f32, jy: f32| -> Vec<f32> {
        queue.write_buffer(&ubuf, (jit_index * 4) as u64, bytemuck::cast_slice(&[jx, jy, 0.0f32, 0.0f32]));
        let mut enc = device.create_command_encoder(&Default::default());
        { let mut pass = enc.begin_compute_pass(&Default::default()); pass.set_pipeline(&pipeline); pass.set_bind_group(0, &bg, &[]); pass.dispatch_workgroups((w + 7) / 8, (h + 7) / 8, 1); }
        enc.copy_buffer_to_buffer(&obuf, 0, &rbuf, 0, out_size);
        queue.submit(Some(enc.finish()));
        let slice = rbuf.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| { tx.send(r).unwrap(); });
        device.poll(wgpu::Maintain::Wait);
        rx.recv().unwrap().unwrap();
        let data = slice.get_mapped_range();
        let v: Vec<f32> = bytemuck::cast_slice(&data).to_vec();
        drop(data); rbuf.unmap();
        v
    };
    let t0 = std::time::Instant::now();
    let mut result = run(0.0, 0.0);
    if frames > 0 {   // progressive accumulation of the colour channels (jittered, Halton 2,3)
        let n = w as usize * h as usize;
        let mut acc = vec![0.0f64; n * 3];
        for fi in 1..=frames {
            let v = run((halton(fi, 2) - 0.5) as f32, (halton(fi, 3) - 0.5) as f32);
            for p in 0..n { for c in 0..3 { acc[p * 3 + c] += v[p * 8 + c] as f64; } }
        }
        for p in 0..n { for c in 0..3 { result[p * 8 + c] = (acc[p * 3 + c] / frames as f64) as f32; } }
    }
    eprintln!("wgpu render {}x{} in {:.3}s", w, h, t0.elapsed().as_secs_f64());
    // result layout per pixel: [r g b code][Ltot L0 L1 L2p]  -> same 8-float records as the other harnesses
    let mut f = std::fs::File::create(&args[2]).unwrap();
    for p in 0..(w * h) as usize {
        for c in 0..8 { f.write_all(&result[p * 8 + c].to_le_bytes()).unwrap(); }
    }
}
