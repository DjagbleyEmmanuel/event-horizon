// Silk.NET OpenGL renderer: main FBO, optional bloom/present, CPU texture upload.
using System.Runtime.InteropServices;
using Silk.NET.OpenGL;

namespace EventHorizon;

internal sealed class GpuRenderer : IDisposable
{
    readonly GL _gl;
    uint _progMain, _progBloom, _progPresent;
    uint _vao;
    uint _fboMain, _texMain, _fboBloom, _texBloom, _fboOut, _texOut, _cpuTex;
    int _w, _h, _cpuW, _cpuH;
    readonly Dictionary<string, int> _locMain = new();

    public GpuRenderer(GL gl)
    {
        _gl = gl;
        _progMain = Link(Shaders.KFullscreenVS, Shaders.KBlackHoleFS, "black-hole");
        _progBloom = Link(Shaders.KFullscreenVS, Shaders.KBloomFS, "bloom");
        _progPresent = Link(Shaders.KFullscreenVS, Shaders.KPresentFS, "present");
        _gl.GenVertexArrays(1, out _vao);
    }

    static string ShaderName(string prefix) => prefix;

    uint Compile(ShaderType type, string source, string name)
    {
        uint s = _gl.CreateShader(type);
        _gl.ShaderSource(s, source);
        _gl.CompileShader(s);
        _gl.GetShader(s, ShaderParameterName.CompileStatus, out int ok);
        if (ok == 0)
        {
            string log = _gl.GetShaderInfoLog(s) ?? "";
            Console.Error.WriteLine($"[{name}] {log}");
            throw new InvalidOperationException($"shader compile failed ({name}): {log}");
        }
        return s;
    }

    uint Link(string vs, string fs, string name)
    {
        uint v = Compile(ShaderType.VertexShader, vs, name);
        uint f = Compile(ShaderType.FragmentShader, fs, name);
        uint p = _gl.CreateProgram();
        _gl.AttachShader(p, v);
        _gl.AttachShader(p, f);
        _gl.LinkProgram(p);
        _gl.GetProgram(p, ProgramPropertyARB.LinkStatus, out int ok);
        if (ok == 0)
        {
            string log = _gl.GetProgramInfoLog(p) ?? "";
            Console.Error.WriteLine($"[{name}] {log}");
            throw new InvalidOperationException($"program link failed ({name}): {log}");
        }
        _gl.DeleteShader(v);
        _gl.DeleteShader(f);
        return p;
    }

    static uint MakeTexture(GL gl, int w, int h)
    {
        uint t = gl.GenTexture();
        gl.BindTexture(TextureTarget.Texture2D, t);
        gl.TexStorage2D((GLEnum)TextureTarget.Texture2D, 1, (GLEnum)InternalFormat.Rgba8, (uint)w, (uint)h);
        gl.TexParameter(TextureTarget.Texture2D, TextureParameterName.TextureMinFilter, (int)TextureMinFilter.Linear);
        gl.TexParameter(TextureTarget.Texture2D, TextureParameterName.TextureMagFilter, (int)TextureMagFilter.Linear);
        gl.TexParameter(TextureTarget.Texture2D, TextureParameterName.TextureWrapS, (int)TextureWrapMode.ClampToEdge);
        gl.TexParameter(TextureTarget.Texture2D, TextureParameterName.TextureWrapT, (int)TextureWrapMode.ClampToEdge);
        return t;
    }

    static uint MakeFbo(GL gl, uint tex)
    {
        uint f = gl.GenFramebuffer();
        gl.BindFramebuffer(FramebufferTarget.Framebuffer, f);
        gl.FramebufferTexture2D(FramebufferTarget.Framebuffer, FramebufferAttachment.ColorAttachment0,
            TextureTarget.Texture2D, tex, 0);
        var status = gl.CheckFramebufferStatus(FramebufferTarget.Framebuffer);
        gl.BindFramebuffer(FramebufferTarget.Framebuffer, 0);
        if (status != GLEnum.FramebufferComplete) throw new InvalidOperationException("framebuffer incomplete");
        return f;
    }

    void Ensure(int w, int h)
    {
        if (_w == w && _h == h && _fboMain != 0) return;
        Destroy();
        _w = w; _h = h;
        _texMain = MakeTexture(_gl, w, h); _fboMain = MakeFbo(_gl, _texMain);
        int bw = Math.Max(1, w / 8), bh = Math.Max(1, h / 8);
        _texBloom = MakeTexture(_gl, bw, bh); _fboBloom = MakeFbo(_gl, _texBloom);
        _texOut = MakeTexture(_gl, w, h); _fboOut = MakeFbo(_gl, _texOut);
    }

    int Loc(string name)
    {
        if (!_locMain.TryGetValue(name, out int v))
        {
            v = _gl.GetUniformLocation(_progMain, name);
            _locMain[name] = v;
        }
        return v;
    }

    void U1(string name, float v) => _gl.Uniform1(Loc(name), v);
    void U2(string name, float x, float y) => _gl.Uniform2(Loc(name), x, y);
    void U3(string name, float x, float y, float z) => _gl.Uniform3(Loc(name), x, y, z);

    public uint Render(RenderParams p)
    {
        Ensure(Math.Max(1, p.Width), Math.Max(1, p.Height));
        var cam = p.CameraPos();
        var bv = p.Beta();
        _gl.BindFramebuffer(FramebufferTarget.Framebuffer, _fboMain);
        _gl.Viewport(0, 0, (uint)_w, (uint)_h);
        _gl.Disable(EnableCap.DepthTest);
        _gl.UseProgram(_progMain);
        U2("R", _w, _h);
        U3("C", cam.Item1, cam.Item2, cam.Item3);
        U1("ph", p.Phase);
        U1("fov", 1.0f / MathF.Tan(p.FovDeg * MathF.PI / 360.0f));
        U1("tK", p.Temp);
        U1("br", p.Brightness);
        U1("dop", p.Doppler);
        U1("lens", p.Lensing ? 1.0f : 0.0f);
        U1("ex", p.Exposure);
        U1("stars", p.Stars ? 1.0f : 0.0f);
        U1("steps", p.EffectiveSteps());
        U1("diskOn", p.Disk ? 1.0f : 0.0f);
        U1("rh", p.Rh());
        U1("rin", p.Rin());
        U1("spin", p.Spin);
        U1("thick", p.Thick);
        U1("jet", p.Jet);
        U1("hs", p.Hotspot ? 1.0f : 0.0f);
        U1("aces", p.Aces ? 1.0f : 0.0f);
        U1("view", p.View);
        U1("testSky", p.TestSky ? 1.0f : 0.0f);
        U3("bv", bv.Item1, bv.Item2, bv.Item3);
        _gl.BindVertexArray(_vao);
        _gl.DrawArrays(PrimitiveType.Triangles, 0, 3);

        uint display = _texMain;
        if (p.Bloom > 0.0f)
        {
            int bw = Math.Max(1, _w / 8), bh = Math.Max(1, _h / 8);
            _gl.BindFramebuffer(FramebufferTarget.Framebuffer, _fboBloom);
            _gl.Viewport(0, 0, (uint)bw, (uint)bh);
            _gl.UseProgram(_progBloom);
            _gl.ActiveTexture(TextureUnit.Texture0);
            _gl.BindTexture(TextureTarget.Texture2D, _texMain);
            _gl.Uniform1(_gl.GetUniformLocation(_progBloom, "uSrc"), 0);
            _gl.Uniform2(_gl.GetUniformLocation(_progBloom, "uTexel"), 1.0f / bw, 1.0f / bh);
            _gl.DrawArrays(PrimitiveType.Triangles, 0, 3);

            _gl.BindFramebuffer(FramebufferTarget.Framebuffer, _fboOut);
            _gl.Viewport(0, 0, (uint)_w, (uint)_h);
            _gl.UseProgram(_progPresent);
            _gl.ActiveTexture(TextureUnit.Texture0);
            _gl.BindTexture(TextureTarget.Texture2D, _texMain);
            _gl.ActiveTexture(TextureUnit.Texture1);
            _gl.BindTexture(TextureTarget.Texture2D, _texBloom);
            _gl.Uniform1(_gl.GetUniformLocation(_progPresent, "uMain"), 0);
            _gl.Uniform1(_gl.GetUniformLocation(_progPresent, "uBloom"), 1);
            _gl.Uniform1(_gl.GetUniformLocation(_progPresent, "uBloomStrength"), p.Bloom);
            _gl.DrawArrays(PrimitiveType.Triangles, 0, 3);
            _gl.ActiveTexture(TextureUnit.Texture0);
            display = _texOut;
        }
        _gl.BindFramebuffer(FramebufferTarget.Framebuffer, 0);
        _gl.UseProgram(0);
        _gl.BindVertexArray(0);
        return display;
    }

    public (int, int, byte[]) ReadMain()
    {
        if (_fboMain == 0) throw new InvalidOperationException("no render target");
        byte[] raw = new byte[_w * _h * 4];
        _gl.BindFramebuffer(FramebufferTarget.Framebuffer, _fboMain);
        _gl.PixelStore(PixelStoreParameter.PackAlignment, 1);
        unsafe
        {
            fixed (byte* ptr = raw)
                _gl.ReadPixels(0, 0, (uint)_w, (uint)_h, PixelFormat.Rgba, PixelType.UnsignedByte, ptr);
        }
        _gl.BindFramebuffer(FramebufferTarget.Framebuffer, 0);
        byte[] flipped = new byte[raw.Length];
        for (int y = 0; y < _h; y++)
            System.Buffer.BlockCopy(raw, (_h - 1 - y) * _w * 4, flipped, y * _w * 4, _w * 4);
        return (_w, _h, flipped);
    }

    public uint UploadCpu(byte[] rgba, int w, int h)
    {
        if (_cpuTex == 0 || _cpuW != w || _cpuH != h)
        {
            if (_cpuTex != 0) _gl.DeleteTexture(_cpuTex);
            _cpuTex = MakeTexture(_gl, w, h);
            _cpuW = w; _cpuH = h;
        }
        byte[] flipped = new byte[rgba.Length];
        for (int y = 0; y < h; y++) System.Buffer.BlockCopy(rgba, (h - 1 - y) * w * 4, flipped, y * w * 4, w * 4);
        _gl.BindTexture(TextureTarget.Texture2D, _cpuTex);
        _gl.PixelStore(PixelStoreParameter.UnpackAlignment, 1);
        unsafe
        {
            fixed (byte* ptr = flipped)
                _gl.TexSubImage2D(TextureTarget.Texture2D, 0, 0, 0, (uint)w, (uint)h,
                    PixelFormat.Rgba, PixelType.UnsignedByte, ptr);
        }
        return _cpuTex;
    }

    void Destroy()
    {
        if (_fboMain != 0) _gl.DeleteFramebuffer(_fboMain);
        if (_fboBloom != 0) _gl.DeleteFramebuffer(_fboBloom);
        if (_fboOut != 0) _gl.DeleteFramebuffer(_fboOut);
        if (_texMain != 0) _gl.DeleteTexture(_texMain);
        if (_texBloom != 0) _gl.DeleteTexture(_texBloom);
        if (_texOut != 0) _gl.DeleteTexture(_texOut);
        _fboMain = _fboBloom = _fboOut = _texMain = _texBloom = _texOut = 0;
        _w = _h = 0;
    }

    public void Dispose()
    {
        Destroy();
        if (_cpuTex != 0) _gl.DeleteTexture(_cpuTex);
        if (_vao != 0) _gl.DeleteVertexArray(_vao);
        if (_progMain != 0) _gl.DeleteProgram(_progMain);
        if (_progBloom != 0) _gl.DeleteProgram(_progBloom);
        if (_progPresent != 0) _gl.DeleteProgram(_progPresent);
    }
}
