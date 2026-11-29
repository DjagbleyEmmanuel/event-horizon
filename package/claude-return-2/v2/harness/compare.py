import sys, numpy as np
name, w, h = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
ref = np.fromfile(f"{name}.ref.f32", dtype=np.float32).reshape(h,w,8).astype(np.float64)
gpu = np.fromfile(f"{name}.gpu.f32", dtype=np.float32).reshape(h,w,8).astype(np.float64)
def disp(a, exp=1.1): return np.clip(1-np.exp(-a[...,:3]*exp),0,1)**(1/2.2)
d = np.abs(disp(ref)-disp(gpu))
print(f"[{name}] {w}x{h}  NaN/Inf ref={not np.isfinite(ref).all()} gpu={not np.isfinite(gpu).all()}")
print(f"  mean |display diff| = {100*d.mean():.4f} %   (max {100*d.max():.2f} %)   pixels with diff>5%: {(d.max(axis=2)>0.05).mean()*100:.3f} %")
rl = ref[...,4]; gl = gpu[...,4]
print(f"  mean luminance ref={rl.mean():.6f} gpu={gl.mean():.6f}  rel.diff={abs(rl.mean()-gl.mean())/max(rl.mean(),1e-12):.3e}")
same = (ref[...,3]==gpu[...,3]).mean()
print(f"  image-order count identical in {100*same:.3f} % of pixels (ref max {ref[...,3].max():.0f}, gpu max {gpu[...,3].max():.0f})")
bad = np.argwhere(d.max(axis=2)>0.05)
if len(bad): 
    print("  worst pixels (row,col):", [tuple(b) for b in bad[:6]], "ref orders there:", [int(ref[b[0],b[1],3]) for b in bad[:6]], "gpu:", [int(gpu[b[0],b[1],3]) for b in bad[:6]])
for k,nm in [(5,'order0'),(6,'order1'),(7,'order2+')]:
    print(f"  lum {nm}: ref {ref[...,k].sum():.5f} gpu {gpu[...,k].sum():.5f}")
