// f64 camera tetrad for the Kerr shader (M=1, outgoing chart).
#pragma once
#include <cmath>
#include <array>

namespace ehk {

struct V { double x=0, y=0, z=0; };
inline V add(V a, V b) { return {a.x+b.x,a.y+b.y,a.z+b.z}; }
inline V mul(V a, double s) { return {a.x*s,a.y*s,a.z*s}; }
inline double dot(V a, V b) { return a.x*b.x+a.y*b.y+a.z*b.z; }
inline V cross(V a, V b) { return {a.y*b.z-a.z*b.y, a.z*b.x-a.x*b.z, a.x*b.y-a.y*b.x}; }
inline double norm(V a) { return std::sqrt(dot(a,a)); }
inline V normalized(V a) { return mul(a, 1.0/std::max(norm(a),1e-30)); }

inline V app_to_kerr(std::array<double,3> p) { return {2*p[0], -2*p[2], 2*p[1]}; }

inline double r_of(double a, V p) {
    double q = dot(p,p) - a*a;
    double r2 = 0.5*q + std::sqrt(0.25*q*q + a*a*p.z*p.z);
    return std::sqrt(std::max(r2,1e-12));
}

struct M { double r,f; V l; };
inline M metric(double a, V p) {
    double r=r_of(a,p), d=std::pow(r,4)+a*a*p.z*p.z, f=2.0*std::pow(r,3)/d;
    double den=r*r+a*a, aa=-a; // CH = -1
    return {r,f,{(r*p.x+aa*p.y)/den,(r*p.y-aa*p.x)/den,p.z/r}};
}

using V4 = std::array<double,4>;
inline std::array<std::array<double,4>,4> g_cov(double a, V p) {
    auto m=metric(a,p);
    std::array<double,4> lc={-1.0,m.l.x,m.l.y,m.l.z};
    std::array<std::array<double,4>,4> g{};
    for(int i=0;i<4;i++) for(int j=0;j<4;j++) {
        double eta=(i==j)?(i==0?-1.0:1.0):0.0;
        g[i][j]=eta + m.f*lc[i]*lc[j];
    }
    return g;
}
inline double inner(const std::array<std::array<double,4>,4>& g, V4 u, V4 vv) {
    double s=0; for(int i=0;i<4;i++) for(int j=0;j<4;j++) s+=g[i][j]*u[i]*vv[j]; return s;
}
inline V4 v4(V v) { return {0.0,v.x,v.y,v.z}; }

struct Camera { V pos; V4 u, ef, er, eu; };

inline Camera make_camera(double a, std::array<double,3> app, V forward, V right, V up) {
    Camera c;
    c.pos=app_to_kerr(app);
    auto m=metric(a,c.pos);
    auto g=g_cov(a,c.pos);
    if(m.f<0.98) { double s=1.0/std::sqrt(1.0-m.f); c.u={s,0,0,0}; }
    else { double s=std::sqrt(1.0+m.f); c.u={s, m.f*m.l.x/s, m.f*m.l.y/s, m.f*m.l.z/s}; }
    auto proj=[&](V4 v){ double gu=inner(g,v,c.u); V4 o=v; for(int i=0;i<4;i++) o[i]+=gu*c.u[i]; return o; };
    auto normalize=[&](V4 v){ double s=std::sqrt(std::max(inner(g,v,v),1e-30)); V4 o=v; for(int i=0;i<4;i++) o[i]/=s; return o; };
    auto orth=[&](V4 v, const V4* basis, int n){ V4 o=proj(v); for(int k=0;k<n;k++){ double gb=inner(g,o,basis[k]); for(int i=0;i<4;i++) o[i]-=gb*basis[k][i]; } return o; };
    c.ef=normalize(orth(v4(forward),nullptr,0));
    V4 b1[1]={c.ef}; c.er=normalize(orth(v4(right),b1,1));
    V4 b2[2]={c.ef,c.er}; c.eu=normalize(orth(v4(up),b2,2));
    return c;
}

inline double horizon_m(double a){ return 1.0+std::sqrt(std::max(0.0,1.0-a*a)); }
inline double isco_m(double a){
    a=std::min(std::abs(a),0.9999);
    double z1=1.0+std::cbrt(1.0-a*a)*(std::cbrt(1.0+a)+std::cbrt(1.0-a));
    double z2=std::sqrt(3.0*a*a+z1*z1);
    return 3.0+z2-std::sqrt((3.0-z1)*(3.0+z1+2.0*z2));
}
}
