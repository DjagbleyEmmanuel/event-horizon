import sys, os, time, numpy as np
os.environ.setdefault("EGL_PLATFORM", "surfaceless")
import moderngl
shader, scene, out = sys.argv[1], sys.argv[2], sys.argv[3]
U = {}
for line in open(scene):
    p = line.split()
    if p: U[p[0]] = [float(x) for x in p[1:]]
W, H = int(U["W"][0]), int(U["H"][0])
ctx = moderngl.create_standalone_context(backend="egl", require=330)
vs = "#version 330 core\nvoid main(){vec2 p=vec2((gl_VertexID<<1)&2,gl_VertexID&2);gl_Position=vec4(p*2.-1.,0,1);}"
prog = ctx.program(vertex_shader=vs, fragment_shader=open(shader).read())
tex = ctx.texture((W, H), 4, dtype="f4"); fbo = ctx.framebuffer(color_attachments=[tex]); fbo.use()
def setu(n, v):
    if n in prog:
        prog[n].value = v
setu("R", (float(W), float(H)))
setu("camPos", tuple(U["camPos"])); 
for n in ("camU", "camEf", "camEr", "camEu", "SPOT"): setu(n, tuple(U[n]))
for n in ("A","RPLUS","RISCO","F","EPS","STEPS","TSIM","SIGMA","CORR","NFL","RINGB","BR","TK","DOP","ROUT","DISKON","SPOTON"): setu(n, float(U[n][0]))
for n in ("RK","VIEW","SKYMODE"): setu(n, int(U[n][0]))
setu("JIT", (0.0, 0.0))
fl = np.zeros((32, 4), dtype="f4")
for i in range(32):
    k = f"FL{i}"
    if k in U: fl[i] = U[k]
prog["FL"].write(fl.tobytes())
vao = ctx.vertex_array(prog, [])
def draw(mode):
    setu("OUTMODE", mode); fbo.clear(0, 0, 0, 0); vao.render(moderngl.TRIANGLES, vertices=3); ctx.finish()
    return np.frombuffer(fbo.read(components=4, dtype="f4"), dtype=np.float32).reshape(H, W, 4)
t0 = time.time(); rgb = draw(0); od = draw(2); dt = time.time() - t0
print(f"python moderngl render {W}x{H} in {dt:.1f}s", file=sys.stderr)
res = np.zeros((H, W, 8), dtype=np.float32)
rgb = rgb[::-1]; od = od[::-1]
res[..., 0:3] = rgb[..., 0:3]; res[..., 3] = od[..., 0]
res[..., 4] = od[..., 1] + od[..., 2] + od[..., 3]; res[..., 5:8] = od[..., 1:4]
res.tofile(out)
