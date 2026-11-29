// GLSL 430 shader sources. The black-hole fragment shader is a hand port of
// shared/reference.glsl with three deliberate additions required by the spec:
//   * `testSky` (constant 0.5 sky, no tone map / vignette / dither),
//   * `view` map modes already present in the reference,
//   * the position step keeps the un-normalised velocity so angular momentum
//     is conserved and the shadow radius matches section 14 (see README).
#pragma once

namespace eh {

static const char* kFullscreenVS = R"GLSL(
#version 430 core
void main() {
    vec2 p = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2);
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
)GLSL";

static const char* kBlackHoleFS = R"GLSL(
#version 430 core
out vec4 fragColor;
uniform vec2 R;
uniform vec3 C;
uniform float ph, fov, tK, br, dop, lens, ex, stars, steps, diskOn, rh, rin, spin, thick, jet, hs, aces, view, testSky;
uniform vec3 bv;

float h31(vec3 p) { p = fract(p * .3183099 + .1); p *= 17.; return fract(p.x * p.y * p.z * (p.x + p.y + p.z)); }
float n3(vec3 x) {
    vec3 i = floor(x), f = fract(x); f = f * f * (3. - 2. * f);
    return mix(mix(mix(h31(i), h31(i + vec3(1,0,0)), f.x), mix(h31(i + vec3(0,1,0)), h31(i + vec3(1,1,0)), f.x), f.y),
               mix(mix(h31(i + vec3(0,0,1)), h31(i + vec3(1,0,1)), f.x), mix(h31(i + vec3(0,1,1)), h31(i + vec3(1,1,1)), f.x), f.y), f.z);
}
float fbm(vec3 p) { float a = .5, s = 0.; for (int i = 0; i < 4; i++) { s += a * n3(p); p = p * 2.03 + 7.1; a *= .5; } return s; }

vec3 bb(float K) {
    float t = clamp(K, 1000., 40000.) / 100.; vec3 c;
    c.r = t <= 66. ? 1. : 1.292936 * pow(max(t - 60., 1.), -.1332047);
    c.g = t <= 66. ? (.390081 * log(t) - .631841) : 1.12989 * pow(max(t - 60., 1.), -.0755148);
    c.b = t >= 66. ? 1. : (t <= 19. ? 0. : (.543206 * log(max(t - 10., 1.)) - 1.196254));
    return pow(clamp(c, 0., 1.), vec3(2.2));
}

vec3 starf(vec3 d) {
    vec3 c = vec3(0);
    for (int i = 0; i < 3; i++) {
        float sc = 60. + float(i) * 55.; vec3 q = d * sc, id = floor(q), f = fract(q) - .5;
        float h = h31(id + float(i) * 13.);
        if (h > .93) {
            vec3 o = vec3(h31(id + 1.7), h31(id + 3.1), h31(id + 5.9)) - .5;
            float s = 1. - smoothstep(0., .13, length(f - o * .6));
            vec3 tn = mix(vec3(1., .7, .5), vec3(.6, .75, 1.), h31(id + 9.));
            c += tn * s * (.4 + 2. * fract(h * 91.)) * (h > .99 ? 2. : 1.);
        }
    }
    return c;
}
vec3 sky(vec3 d) {
    float b = dot(d, normalize(vec3(.35, .8, .3)));
    float m = exp(-b * b * 14.) * (.25 + .9 * fbm(d * 5.));
    return stars * (vec3(.55, .5, .7) * m * .22 + vec3(.9, .55, .4) * m * m * .12 + starf(d));
}

void main() {
    vec2 uv = (gl_FragCoord.xy - .5 * R) / R.y;
    vec3 ro = C, f = -normalize(ro), rt = normalize(cross(f, vec3(0, 1, 0))), up = cross(rt, f);
    vec3 v = normalize(f * fov + rt * uv.x + up * uv.y), p = ro;
    float bm = length(bv);
    if (bm > 1e-4) {
        vec3 bh = bv / bm; float pa = dot(v, bh), gm = 1. / sqrt(1. - bm * bm);
        v = normalize(bh * ((pa + bm) / (1. + bm * pa)) + (v - bh * pa) / (gm * (1. + bm * pa)));
    }
    vec3 L = cross(p, v); float h2 = dot(L, L) * lens;
    vec3 col = vec3(0); float tr = 1.; bool hor = false; const float rout = 13.;
    for (int i = 0; i < 420; i++) {
        if (float(i) >= steps) break;
        float r = length(p);
        if (r < rh) { hor = true; break; }
        if (r > 90. && dot(p, v) > 0.) break;
        float dt = clamp(.07 * (r - rh + .15), .015, 2.5);
        if (thick > .01 && r < rout + 2.) dt = min(dt, .22);
        vec3 a = -1.5 * h2 * p / (r * r * r * r * r);
        a += lens * spin * .5 * cross(v, (3. * p.y / r * p / r - vec3(0, 1, 0)) / (r * r * r));
        vec3 vraw = v + a * dt;          // un-normalised: conserves |p x v|
        vec3 vn = normalize(vraw);
        vec3 pn = p + vraw * dt;

        if (jet > 0. && testSky < .5) {
            float ay = abs(p.y), rho = length(p.xz), w = .12 * ay + .3;
            if (ay > rin * .6) {
                float Dj = .436 / (1. + .9 * sign(p.y) * vn.y);
                col += tr * vec3(.3, .5, 1.) * jet * exp(-rho * rho / (w * w)) / (1. + .3 * ay) * Dj * Dj * Dj * dt * .15;
            }
        }

        if (diskOn > .5 && thick > .01 && testSky < .5) {
            float rr = length(p.xz), H = thick * rr * .45 + .05, y2 = p.y / H;
            if (rr > rin * .7 && rr < rout && abs(y2) < 3.) {
                float om = sqrt(.5 / (rr * rr * rr)), a2 = atan(p.z, p.x) + ph * om;
                float n = fbm(vec3(rr * cos(a2) * 1.2, p.y * 2.5, rr * sin(a2) * 1.2));
                float dn = exp(-y2 * y2) * smoothstep(rin * .7, rin + .6, rr) * (1. - smoothstep(rout * .5, rout, rr)) * (.4 + 1.2 * n);
                float Tm = pow(rin / rr, .75), vk = min(sqrt(.5 / rr), .9);
                vec3 vel = vec3(p.z, 0., -p.x) / rr;
                float sh = mix(1., sqrt(1. - vk * vk) / (1. + vk * dot(vel, vn)), dop) * sqrt(max(1. - 1. / rr, .03));
                vec3 em = bb(tK * Tm * sh) * pow(sh, 4.) * Tm * Tm * br * 2.8;
                float al = 1. - exp(-dn * dt * 1.6);
                col += tr * al * em; tr *= 1. - al;
            }
        }

        if (diskOn > .5 && thick < .01 && p.y * pn.y < 0. && testSky < .5) {
            vec3 hp = mix(p, pn, p.y / (p.y - pn.y)); float rr = length(hp.xz);
            if (rr > rh && rr < rout) {
                float om = sqrt(.5 / (rr * rr * rr)), a2 = atan(hp.z, hp.x) + ph * om;
                vec2 q = rr * vec2(cos(a2), sin(a2));
                float n = fbm(vec3(q * 1.6, .3)), bd = n3(vec3(rr * 7., 0., 2.));
                float dens = mix(.22 * exp(min(rr - rin, 0.) * 2.), 1., smoothstep(rin, rin + .5, rr))
                           * (1. - smoothstep(rout * .55, rout, rr)) * (.35 + 1.1 * n) * (.7 + .6 * bd);
                float Tm = pow(rin / rr, .75) * pow(1. - sqrt(min(rin / rr, 1.)) + .03, .25) * 2.05;
                float vk = min(sqrt(.5 / rr), .8);
                vec3 vel = vec3(hp.z, 0., -hp.x) / rr;
                float D = sqrt(1. - vk * vk) / (1. + vk * dot(vel, vn));
                float sh = mix(1., D, dop) * sqrt(max(1. - 1. / rr, .03));
                vec2 hc = 5. * vec2(cos(ph * .0632), -sin(ph * .0632));
                vec3 em = bb(tK * Tm * sh) * pow(sh, 4.) * Tm * Tm * br * 2.6 * (.6 + .8 * n)
                        * (1. + hs * 5. * exp(-dot(hp.xz - hc, hp.xz - hc) / .5));
                if (view > .5) {
                    em = view < 1.5
                        ? mix(vec3(.1, .3, 1.), vec3(1., .2, .1), clamp((sh - .5) / 1., 0., 1.)) * (.4 + .6 * dens)
                        : bb(tK * Tm * sh) * (.4 + .6 * dens);
                }
                float al = clamp(dens * .9, 0., 1.);
                col += tr * al * em; tr *= 1. - al * .9;
            }
        }

        p = pn; v = vraw;
    }
    if (!hor) {
        if (testSky > .5) col += tr * vec3(.5);
        else col += tr * sky(normalize(v));
    }
    if (testSky > .5) { fragColor = vec4(col, 1.); return; }
    col *= ex;
    col = aces > .5 ? clamp((col * (2.51 * col + .03)) / (col * (2.43 * col + .59) + .14), 0., 1.) : 1. - exp(-col);
    col = pow(col, vec3(1. / 2.2));
    col *= 1. - .3 * dot(uv, uv);
    col += (h31(vec3(gl_FragCoord.xy, ph)) - .5) / 255.;
    fragColor = vec4(col, 1.);
}
)GLSL";

static const char* kBloomFS = R"GLSL(
#version 430 core
out vec4 fragColor;
uniform sampler2D uSrc;
uniform vec2 uTexel;
void main() {
    vec2 uv = gl_FragCoord.xy * uTexel;
    vec3 c = vec3(0.);
    float wsum = 0.;
    for (int y = -2; y <= 2; y++) {
        for (int x = -2; x <= 2; x++) {
            vec2 o = vec2(x, y);
            float w = exp(-dot(o, o) / 4.);
            c += texture(uSrc, uv + o * uTexel * 2.0).rgb * w;
            wsum += w;
        }
    }
    fragColor = vec4(c / wsum, 1.);
}
)GLSL";

static const char* kPresentFS = R"GLSL(
#version 430 core
out vec4 fragColor;
uniform sampler2D uMain;
uniform sampler2D uBloom;
uniform float uBloomStrength;
void main() {
    vec2 uv = gl_FragCoord.xy / vec2(textureSize(uMain, 0));
    vec3 c = texture(uMain, uv).rgb;
    c += texture(uBloom, uv).rgb * uBloomStrength;
    fragColor = vec4(c, 1.);
}
)GLSL";

static const char* kKerrFS = R"GLSL(
#version 330 core
// Kerr null-geodesic ray tracer, outgoing Kerr-Schild chart (M = 1), RK4/RK2, image orders,
// turbulence + shearing flares + persistent spot. Mirrors rust/src/scene.rs formula for formula.
const float CH = -1.0;
const float PI = 3.14159265358979;
uniform vec2 R;
uniform vec3 camPos; uniform vec4 camU, camEf, camEr, camEu;
uniform float A, RPLUS, RISCO, F, EPS, STEPS, TSIM, SIGMA, CORR, NFL, RINGB, BR, TK, DOP, ROUT, DISKON, SPOTON;
uniform int RK, VIEW, SKYMODE, OUTMODE;
uniform vec4 FL[32];
uniform vec4 SPOT;
uniform vec2 JIT;
out vec4 fragColor;

uint pcg3(uvec3 v){
  v = v*1664525u + 1013904223u;
  v.x += v.y*v.z; v.y += v.z*v.x; v.z += v.x*v.y;
  v ^= v >> 16u;
  v.x += v.y*v.z; v.y += v.z*v.x; v.z += v.x*v.y;
  return v.x;
}
float hv(ivec3 c){ return float(pcg3(uvec3(c))) * (1.0/4294967296.0); }
float vn3(vec3 x){
  vec3 i = floor(x), f = fract(x); f = f*f*(3.0-2.0*f); ivec3 c = ivec3(i);
  return mix(mix(mix(hv(c),hv(c+ivec3(1,0,0)),f.x), mix(hv(c+ivec3(0,1,0)),hv(c+ivec3(1,1,0)),f.x), f.y),
             mix(mix(hv(c+ivec3(0,0,1)),hv(c+ivec3(1,0,1)),f.x), mix(hv(c+ivec3(0,1,1)),hv(c+ivec3(1,1,1)),f.x), f.y), f.z);
}
float fbm3(vec3 p){ float a=0.5, s=0.0; for(int i=0;i<4;i++){ s+=a*vn3(p); p=p*2.03+7.1; a*=0.5; } return s; }

vec3 bb(float K){
  float t = clamp(K,1000.0,40000.0)/100.0; float p = max(t-60.0,1.0); vec3 c;
  c.r = t<=66.0 ? 1.0 : 1.292936*pow(p,-0.1332047);
  c.g = t<=66.0 ? 0.390081*log(t)-0.631841 : 1.12989*pow(p,-0.0755148);
  c.b = t>=66.0 ? 1.0 : (t<=19.0 ? 0.0 : 0.543206*log(max(t-10.0,1.0))-1.196254);
  return pow(clamp(c,0.0,1.0), vec3(2.2));
}
float sstep(float e0,float e1,float x){ float t=clamp((x-e0)/(e1-e0),0.0,1.0); return t*t*(3.0-2.0*t); }
float omegaK(float r){ return 1.0/(pow(r,1.5)+A); }
float wrapPi(float x){ return atan(sin(x),cos(x)); }

float rOf(vec3 p){ float q=dot(p,p)-A*A; float r2=0.5*q+sqrt(0.25*q*q+A*A*p.z*p.z); return sqrt(max(r2,1e-12)); }
void metricF(vec3 p, out float r, out float f, out vec3 l){
  r = rOf(p); float d = r*r*r*r + A*A*p.z*p.z; f = 2.0*r*r*r/d;
  float den = r*r + A*A; float aa = CH*A;
  l = vec3((r*p.x+aa*p.y)/den, (r*p.y-aa*p.x)/den, p.z/r);
}
void rhs(vec3 x, vec3 p, out vec3 dx, out vec3 dp, out float dt){
  float r,f; vec3 l; metricF(x,r,f,l);
  float d = r*r*r*r + A*A*x.z*x.z; float den = r*r + A*A; float aa = CH*A;
  vec3 dr = vec3(r*r*r*x.x/d, r*r*r*x.y/d, r*den*x.z/d);
  vec3 dd = 4.0*r*r*r*dr + vec3(0.0,0.0,2.0*A*A*x.z);
  vec3 df = (6.0*r*r*dr*d - 2.0*r*r*r*dd)/(d*d);
  float nx = r*x.x + aa*x.y, ny = r*x.y - aa*x.x;
  vec3 dlx = ((dr*x.x + r*vec3(1,0,0) + aa*vec3(0,1,0))*den - nx*2.0*r*dr)/(den*den);
  vec3 dly = ((dr*x.y + r*vec3(0,1,0) - aa*vec3(1,0,0))*den - ny*2.0*r*dr)/(den*den);
  vec3 dlz = vec3(0,0,1)/r - x.z*dr/(r*r);
  float q = CH + dot(l,p);
  dx = p - f*q*l;
  dp = 0.5*q*q*df + f*q*(p.x*dlx + p.y*dly + p.z*dlz);
  dt = 1.0 + CH*f*q;
}
void step4(inout vec3 x, inout vec3 p, inout float t, float h){
  vec3 dx1,dp1,dx2,dp2,dx3,dp3,dx4,dp4; float t1,t2,t3,t4;
  rhs(x,p,dx1,dp1,t1);
  rhs(x+0.5*h*dx1, p+0.5*h*dp1, dx2,dp2,t2);
  rhs(x+0.5*h*dx2, p+0.5*h*dp2, dx3,dp3,t3);
  rhs(x+h*dx3, p+h*dp3, dx4,dp4,t4);
  x += h*(dx1+2.0*dx2+2.0*dx3+dx4)/6.0; p += h*(dp1+2.0*dp2+2.0*dp3+dp4)/6.0; t += h*(t1+2.0*t2+2.0*t3+t4)/6.0;
}
void step2(inout vec3 x, inout vec3 p, inout float t, float h){
  vec3 dx1,dp1,dx2,dp2; float t1,t2;
  rhs(x,p,dx1,dp1,t1);
  rhs(x+0.5*h*dx1, p+0.5*h*dp1, dx2,dp2,t2);
  x += h*dx2; p += h*dp2; t += h*t2;
}

float emissivity(float r, float phi, float te){
  float om = omegaK(r); float php = phi - om*te;
  vec3 q = vec3(r*cos(php)/CORR, r*sin(php)/CORR, te*0.02);
  float tot = exp(SIGMA*(2.0*fbm3(q)-1.0) - 0.5*SIGMA*SIGMA);
  for(int i=0;i<16;i++){
    if(float(i)>=NFL) break;
    vec4 a0 = FL[2*i], a1 = FL[2*i+1];       // a0 = r0,phi0,t0,amp ; a1 = tauR,tauD,sigR,sigPhi
    float dt = te - a0.z;
    if(dt < 0.0) continue;
    float dphi = wrapPi(phi - a0.y - om*dt);
    float env = (1.0-exp(-dt/a1.x))*exp(-dt/a1.y);
    tot += a0.w*env*exp(-0.5*pow((r-a0.x)/a1.z,2.0) - 0.5*pow(dphi/a1.w,2.0));
  }
  if(SPOTON > 0.5){
    float dphi = wrapPi(phi - SPOT.y - omegaK(SPOT.x)*te); float sp = SPOT.z/SPOT.x;
    tot += SPOT.w*exp(-0.5*pow((r-SPOT.x)/SPOT.z,2.0) - 0.5*pow(dphi/sp,2.0));
  }
  return tot;
}

vec3 skyColor(vec3 dKerr){
  if(SKYMODE==1) return vec3(0.5);
  if(SKYMODE==2) return vec3(0.0);
  vec3 d = vec3(dKerr.x, dKerr.z, -dKerr.y);                 // Kerr -> app coordinates
  vec3 c = vec3(0.0);
  for(int i=0;i<3;i++){
    float sc = 60.0 + float(i)*55.0; vec3 q = d*sc; ivec3 id = ivec3(floor(q)); vec3 f = fract(q)-0.5;
    float h = hv(id + ivec3(i*13));
    if(h>0.93){ vec3 o = vec3(hv(id+ivec3(1)),hv(id+ivec3(3)),hv(id+ivec3(5)))-0.5;
      float s = 1.0 - sstep(0.0,0.13,length(f-o*0.6));
      c += mix(vec3(1.0,0.7,0.5),vec3(0.6,0.75,1.0),hv(id+ivec3(9)))*s*(0.4+2.0*fract(h*91.0))*(h>0.99?2.0:1.0); }
  }
  float b = dot(d, normalize(vec3(0.35,0.8,0.3)));
  float m = exp(-b*b*14.0)*(0.25+0.9*fbm3(d*5.0));
  return c + vec3(0.55,0.5,0.7)*m*0.22 + vec3(0.9,0.55,0.4)*m*m*0.12;
}

void main(){
  vec2 fc = gl_FragCoord.xy + JIT;
  float uu = (fc.x - 0.5*R.x)/R.y, ww = (fc.y - 0.5*R.y)/R.y;
  vec4 n = (F*camEf + uu*camEr + ww*camEu)/sqrt(F*F+uu*uu+ww*ww);
  vec4 k = camU - n;
  float r0,f0; vec3 l0; metricF(camPos,r0,f0,l0);
  float s0 = CH*k.x + dot(l0,k.yzw); float kt = -k.x + f0*CH*s0;
  vec3 p = (k.yzw + f0*l0*s0)*(-1.0/kt);
  vec3 x = camPos; float t = 0.0;
  vec3 col = vec3(0.0); float tr = 1.0; bool hor=false, esc=false; int ord = 0;
  vec4 L = vec4(0.0);
  for(int i=0;i<4000;i++){
    if(float(i)>=STEPS) break;
    float r = rOf(x);
    if(r < RPLUS+0.01){ hor=true; break; }
    if(r > 120.0){ vec3 dx,dp; float dt0; rhs(x,p,dx,dp,dt0); if(dot(x,dx)<0.0){ esc=true; break; } }
    float h = -min(clamp(EPS*max(r-RPLUS,0.05),1e-5,0.1*r),0.5);
    vec3 x1=x, p1=p; float t1=t;
    if(RK==2) step2(x1,p1,t1,h); else step4(x1,p1,t1,h);
    if(rOf(x1) < RPLUS+0.01){ hor=true; break; }
    if(x.z*x1.z < 0.0){
      float ta = x.z/(x.z-x1.z);
      vec3 hx = x + (x1-x)*ta; vec3 hp = p + (p1-p)*ta; float ht = t + (t1-t)*ta;
      float rr = length(hx.xy);
      if(rr > A){
        float rh = sqrt(rr*rr - A*A);
        float lz = hx.x*hp.y - hx.y*hp.x;
        if(DISKON>0.5 && rh>RPLUS && rh<ROUT){
          float rq, fq; vec3 lq; metricF(vec3(hx.xy,0.0), rq, fq, lq);
          float g;
          if(rh >= RISCO){
            float om = omegaK(rh);
            float gvv = -1.0 + om*om*rr*rr + fq*pow(CH + om*(hx.x*lq.y - hx.y*lq.x), 2.0);
            float ut = 1.0/sqrt(max(-gvv,1e-9));
            g = camU.x/(ut*(1.0-om*lz));
          } else {
            float ut = sqrt(1.0+fq); vec3 ui = -CH*fq*lq/ut;
            g = camU.x/(ut - dot(ui,hp));
          }
          float ge = pow(max(abs(g),1e-6), DOP);
          float tm = pow(RISCO/rh,0.75)*pow(1.0-sqrt(min(RISCO/rh,1.0))+0.03,0.25)*2.05;
          float ss = sstep(RISCO,RISCO+1.0,rh);
          float dens = (0.22*exp(min(rh-RISCO,0.0)*2.0)*(1.0-ss) + ss)*(1.0-sstep(ROUT*0.55,ROUT,rh));
          float phi = atan(hx.y,hx.x); float te = TSIM + ht;
          float emis = emissivity(rh,phi,te);
          vec3 bbc = bb(TK*tm*ge);
          vec3 em = bbc*(pow(ge,4.0)*tm*tm*BR*2.6*emis);
          if(VIEW==1) em = mix(vec3(0.1,0.3,1.0),vec3(1.0,0.2,0.1),clamp((ge-0.5)/1.0,0.0,1.0))*(0.4+0.6*dens);
          else if(VIEW==2) em = bbc*(0.4+0.6*dens);
          else if(VIEW==3){
            vec3 oc = ord==0 ? vec3(1.0,0.7,0.4) : (ord==1 ? vec3(0.3,0.9,1.0) : (ord==2 ? vec3(1.0,0.3,1.0) : vec3(0.4,1.0,0.4)));
            em = oc*(0.4+0.6*dens);
          }
          float alpha = clamp(dens*0.9,0.0,1.0);
          float boost = ord>=1 ? RINGB : 1.0;
          vec3 contrib = tr*alpha*em*boost;
          col += contrib;
          float lm = dot(contrib, vec3(0.2126,0.7152,0.0722));
          L.x += lm; if(ord==0) L.y += lm; else if(ord==1) L.z += lm; else L.w += lm;
          tr *= 1.0 - alpha*0.9;
        }
        ord++;
      }
    }
    x = x1; p = p1; t = t1;
  }
  if(!hor && !esc){ if(rOf(x) < 6.0) hor = true; }
  if(!hor){
    vec3 dx,dp; float dt0; rhs(x,p,dx,dp,dt0);
    col += tr*skyColor(normalize(-dx));
  }
  if(OUTMODE==2) fragColor = vec4(float(ord) + (hor ? 100.0 : 0.0), L.y, L.z, L.w);
  else if(OUTMODE==3){ vec3 c = 1.0-exp(-col*1.1); fragColor = vec4(pow(c,vec3(1.0/2.2)),1.0); }
  else fragColor = vec4(col,1.0);
}

)GLSL";

}  // namespace eh
