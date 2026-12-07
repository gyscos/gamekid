"""Lumped acoustic comparison: old P4 (closed 9 mm pocket behind 4 mm holes in 5.16 mm U4) vs new P4L (grille on the
cone + open funnel). Cone = volume-velocity source; output = volume velocity reaching the radiating aperture, times its
radiation; result is SPL relative to the bare cone radiating directly (baffled piston of the cone recess area)."""
import numpy as np
from scipy.special import j1, struve

RHO, C, ETA = 1.2, 343.0, 1.8e-5

def z_rad(area_m2, w):
    a = np.sqrt(area_m2 / np.pi); x = 2 * w / C * a
    return RHO * C / area_m2 * ((1 - 2 * j1(x) / x) + 1j * 2 * struve(1, x) / x)

def z_perforate(d, t, n_holes, w):
    """Maa: n_holes holes of diameter d, length t, in parallel (acoustic impedance, Pa s/m3)."""
    x = d * np.sqrt(w * RHO / (4 * ETA))
    r = 32 * ETA * t / d ** 2 * (np.sqrt(1 + x ** 2 / 32) + np.sqrt(2) / 32 * x * d / t)
    m = w * RHO * t * (1 + 1 / np.sqrt(9 + x ** 2 / 2) + 0.85 * d / t)
    return (r + 1j * m) / (n_holes * np.pi * d ** 2 / 4)

def response(f, v_cav, z_grille, z_path, area_out):
    w = 2 * np.pi * f
    zc = 1 / (1j * w * v_cav / (RHO * C ** 2))
    zl = z_grille(w) + z_path(w) + z_rad(area_out, w)
    u_out = zc / (zc + zl)
    return u_out * np.sqrt(np.real(z_rad(area_out, w)))

f = np.array([300, 500, 1000, 2000, 3000, 4000, 5000, 6000, 7000, 8000, 10000, 12000, 14000, 16000])
recess = np.pi * 13.25 ** 2 + 4 * 13.25 * 5.9                       # mm2, cone recess opening
free = np.sqrt(np.real(z_rad(recess * 1e-6, 2 * np.pi * f)))
# old: speaker recess (~1.5 mm) + P4 cutout 28 x 60 stadium x 9 deep; 59 holes 4 mm through 5.16 U4; aperture = cutout
cut = np.pi * 14 ** 2 + 28 * 32
old = response(f, (recess * 1.5 + cut * 9) * 1e-9, lambda w: z_perforate(4e-3, 5.16e-3, 59, w), lambda w: 0, cut * 1e-6)
# new: speaker recess + gasket (~1.5 mm); 60 triangles 5.39 mm2 (hydraulic d 2.04) x 2 mm; funnel 12 long 864 -> 2464 mm2
s1, s2 = recess * 1e-6, 2464e-6
funnel = lambda w: 1j * w * RHO * 0.012 / np.sqrt(s1 * s2)
d_h = 2.04e-3; n_tri = 60
def z_tri(w):  # scale the circular-hole formula to the real open area (60 x 5.39 mm2)
    return z_perforate(d_h, 2e-3, n_tri, w) * (n_tri * np.pi * d_h ** 2 / 4) / (n_tri * 5.39e-6)
new = response(f, recess * 1.5e-9, z_tri, funnel, s2)
for name, h in (("old", old), ("new", new)):
    print(name, " ".join(f"{fi/1000:g}k:{20*np.log10(abs(hi)/fr):+.1f}" for fi, hi, fr in zip(f, h, free)))
print("new - old", " ".join(f"{fi/1000:g}k:{20*np.log10(abs(a)/abs(b)):+.1f}" for fi, a, b in zip(f, new, old)))
