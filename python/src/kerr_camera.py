"""f64 camera tetrad for the Kerr shader (M=1, outgoing chart for backward rays)."""
import math

CH = -1.0
PI = math.pi


def app_to_kerr(p):
    x, y, z = p
    return (2.0 * x, -2.0 * z, 2.0 * y)


def r_of(a, p):
    x, y, z = p
    rho2 = x*x + y*y + z*z
    q = rho2 - a*a
    r2 = 0.5*q + math.sqrt(0.25*q*q + a*a*z*z)
    return math.sqrt(max(r2, 1e-12))


def metric(a, p):
    x, y, z = p
    r = r_of(a, p)
    den = r**4 + a*a*z*z
    f = 2.0*r**3/den
    d = r*r + a*a
    aa = CH*a
    l = ((r*x + aa*y)/d, (r*y - aa*x)/d, z/r)
    return r, f, l


def g_cov(a, p):
    r, f, l = metric(a, p)
    lc = [CH, l[0], l[1], l[2]]
    eta = [-1.0, 1.0, 1.0, 1.0]
    g = [[0.0]*4 for _ in range(4)]
    for i in range(4):
        for j in range(4):
            g[i][j] = (eta[i] if i == j else 0.0) + f*lc[i]*lc[j]
    return g


def inner(g, u, v):
    return sum(g[i][j]*u[i]*v[j] for i in range(4) for j in range(4))


def make_camera(a, app_pos, forward, right, up):
    pos = app_to_kerr(app_pos)
    r, f, l = metric(a, pos)
    g = g_cov(a, pos)
    if f < 0.98:
        s = 1.0/math.sqrt(1.0-f)
        u = [s, 0.0, 0.0, 0.0]
    else:
        s = math.sqrt(1.0+f)
        u = [s, -CH*f*l[0]/s, -CH*f*l[1]/s, -CH*f*l[2]/s]

    def proj(v):
        gu = inner(g, v, u)
        return [v[i] + gu*u[i] for i in range(4)]

    def normalize(v):
        n = math.sqrt(max(inner(g, v, v), 1e-30))
        return [x/n for x in v]

    def orth(v, basis):
        o = proj(v)
        for b in basis:
            gb = inner(g, o, b)
            o = [o[i] - gb*b[i] for i in range(4)]
        return o

    def v4(v):
        return [0.0, v[0], v[1], v[2]]

    ef = normalize(orth(v4(forward), []))
    er = normalize(orth(v4(right), [ef]))
    eu = normalize(orth(v4(up), [ef, er]))
    return pos, u, ef, er, eu


def horizon_rs_m(a):
    return 1.0 + math.sqrt(max(0.0, 1.0-a*a))


def isco_m(a):
    a = min(abs(a), 0.9999)
    z1 = 1.0 + math.cbrt(1.0-a*a)*(math.cbrt(1.0+a)+math.cbrt(1.0-a))
    z2 = math.sqrt(3.0*a*a + z1*z1)
    return 3.0 + z2 - math.sqrt((3.0-z1)*(3.0+z1+2.0*z2))
