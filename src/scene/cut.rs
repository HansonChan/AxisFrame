// Subtract a convex drill tool from a triangle soup. Catalog meshes contain
// T-junctions, so reconstruct the tool walls from plane sections, without
// requiring indexed, manifold input. Each successive cut sees prior walls.
use super::*;
use crate::assembly::{Bore, plane_axes};
use glam::DVec3 as D;
use std::{cell::RefCell, collections::VecDeque};

#[derive(Clone, Copy)]
struct Plane {
    n: D,
    h: f64,
}
impl Plane {
    fn side(self, p: D) -> f64 {
        self.n.dot(p) - self.h
    }
    fn clip(self, poly: &[D], positive: bool) -> Vec<D> {
        let mut dst = Vec::with_capacity(poly.len() + 1);
        let Some(&mut_prev) = poly.last() else {
            return dst;
        };
        let mut prev = mut_prev;
        let sign = if positive { 1. } else { -1. };
        let mut s = self.side(prev) * sign;
        for &p in poly {
            let t = self.side(p) * sign;
            if (s > 0. && t < 0.) || (s < 0. && t > 0.) {
                dst.push(prev.lerp(p, s / (s - t)));
            }
            if t >= 0. {
                dst.push(p);
            }
            s = t;
            prev = p;
        }
        dst
    }
}
fn emit(out: &mut Mesh, poly: &[D], n: V, color: Color) {
    for i in 2..poly.len() {
        let [a, b, c] = [poly[0], poly[i - 1], poly[i]].map(|v| v.as_vec3());
        let cross = (b - a).cross(c - a);
        if cross.length_squared() < 1e-14 {
            continue;
        }
        if cross.dot(n) > 0. {
            out.tri(a, b, c, n, color);
        } else {
            out.tri(a, c, b, n, color);
        }
    }
}
fn tri(v: &[Vertex]) -> [D; 3] {
    std::array::from_fn(|i| V::from(v[i].pos).as_dvec3())
}
fn section(
    input: &[Vertex],
    face: Plane,
    (u, w): (D, f64),
    origin: D,
    planes: &[Plane],
    out: &mut Mesh,
    color: Color,
) {
    let v = face.n.cross(u);
    let mut cuts = vec![-w, w];
    let mut lines = vec![];
    for t in input.chunks_exact(3) {
        let x = tri(t);
        let mut hits = [D::ZERO; 2];
        let mut count = 0;
        for i in 0..3 {
            let (a, b) = (x[i], x[(i + 1) % 3]);
            let (s, t) = (face.side(a), face.side(b));
            if (s > 0.) != (t > 0.) {
                hits[count] = a.lerp(b, s / (s - t)) - origin;
                count += 1;
            }
        }
        if count != 2 {
            continue;
        }
        let [mut a, mut b] = hits.map(|p| (u.dot(p), v.dot(p)));
        if a.0 > b.0 {
            std::mem::swap(&mut a, &mut b);
        }
        if b.0 <= -w || a.0 >= w || b.0 - a.0 < 1e-10 {
            continue;
        }
        cuts.extend([a.0.max(-w), b.0.min(w)]);
        let k = (b.1 - a.1) / (b.0 - a.0);
        lines.push((a.0, b.0, k, a.1 - k * a.0));
    }
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|a, b| (*a - *b).abs() < 1e-8);
    for pair in cuts.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let mid = (a + b) * 0.5;
        let mut spans: Vec<_> = lines
            .iter()
            .filter(|&&(l, h, _, _)| mid >= l && mid < h)
            .map(|&(_, _, k, c)| (mid * k + c, k * a + c, k * b + c))
            .collect();
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        spans.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-7);
        for s in spans.chunks_exact(2) {
            let xyz = |x, y| origin + u * x + v * y;
            let mut poly = vec![
                xyz(a, s[0].1),
                xyz(b, s[0].2),
                xyz(b, s[1].2),
                xyz(a, s[1].1),
            ];
            for &clip in planes {
                if (clip.n - face.n).length_squared() < 1e-14 {
                    continue;
                }
                if poly.iter().any(|p| clip.side(*p) > 1e-8) {
                    poly = clip.clip(&poly, false);
                }
                if poly.len() < 3 {
                    break;
                }
            }
            emit(out, &poly, -face.n.as_vec3(), color);
        }
    }
}
fn subtract(input: &[Vertex], p: &Part, h: &Bore, color: Color) -> Option<Vec<Vertex>> {
    const N: usize = 40;
    let [i, j] = plane_axes(h.axis);
    let center = (p.raw_bounds().0 + h.at).as_dvec3();
    let (u, v, w) = (D::AXES[i], D::AXES[j], D::AXES[h.axis]);
    let r = h.diameter as f64 * 0.5;
    let angle = std::f64::consts::PI / N as f64;
    let mut planes = Vec::new();
    for k in 0..N {
        let (s, c) = ((2 * k + 1) as f64 * angle).sin_cos();
        let n = u * c + v * s;
        planes.push(Plane {
            n,
            h: center.dot(n) + r * angle.cos(),
        });
    }
    if h.depth != 0. {
        let n = -w * (h.depth.signum() as f64);
        planes.push(Plane {
            n,
            h: center.dot(n) - p.raw_bounds().1[h.axis] as f64 + h.depth.abs() as f64,
        });
    }
    let mut out = Mesh(vec![]);
    let mut changed = false;
    for t in input.chunks_exact(3) {
        let points = tri(t);
        if planes
            .iter()
            .any(|plane| points.iter().all(|x| plane.side(*x) >= -1e-9))
        {
            out.0.extend_from_slice(t);
            continue;
        }
        let mut rem = points.to_vec();
        let start = out.0.len();
        for &plane in &planes {
            if rem.iter().any(|x| plane.side(*x) > 0.) {
                emit(
                    &mut out,
                    &plane.clip(&rem, true),
                    t[0].norm.into(),
                    t[0].paint,
                );
                rem = plane.clip(&rem, false);
                if rem.len() < 3 {
                    break;
                }
            }
        }
        if rem.len() < 3 {
            out.0.truncate(start);
            out.0.extend_from_slice(t);
        } else {
            changed = true;
        }
    }
    if !changed {
        return None;
    }
    for (k, &plane) in planes.iter().enumerate() {
        let origin = center - plane.n * plane.side(center);
        let (dir, width) = if k == N {
            (u, r)
        } else {
            (plane.n.cross(w), r * angle.sin())
        };
        section(input, plane, (dir, width), origin, &planes, &mut out, color);
    }
    (!out.0.is_empty() && out.0.len() <= 1800000).then_some(out.0)
}
type Cache = VecDeque<(Part, Color, Option<Vec<Vertex>>)>;
thread_local! {static CUTS:RefCell<Cache>=const{RefCell::new(VecDeque::new())};}
// Pull the transverse metric back into a frame where the tool is round.
// Preserve local depth so +/- still refer to the same entry faces.
fn compensated(input: Vec<Vertex>, p: &Part, h: &Bore, color: Color) -> Option<Vec<Vertex>> {
    if !p.round_bores || p.basis == glam::Mat3::IDENTITY {
        return subtract(&input, p, h, color);
    }
    let [u, v] = plane_axes(h.axis);
    let m = p.basis * glam::Mat3::from_diagonal(p.flip());
    let w = m.col(h.axis).normalize();
    let x = m.col(u).reject_from_normalized(w).normalize();
    let y = w.cross(x);
    let mut metric = glam::Mat3::IDENTITY;
    *metric.col_mut(u) = V::AXES[u] * x.dot(m.col(u));
    *metric.col_mut(v) = V::AXES[u] * x.dot(m.col(v)) + V::AXES[v] * y.dot(m.col(v)).abs();
    let center = p.raw_bounds().0 + h.at;
    let map = |mut tris: Vec<Vertex>, linear: glam::Mat3| {
        let n = linear.inverse().transpose();
        for a in &mut tris {
            a.pos = (center + linear * (V::from(a.pos) - center)).into();
            a.norm = (n * V::from(a.norm)).normalize_or_zero().into();
        }
        tris
    };
    let out = subtract(&map(input, metric), p, h, color)?;
    Some(map(out, metric.inverse()))
}
pub(super) fn apply(input: &[Vertex], p: &Part, color: Color) -> Option<Vec<Vertex>> {
    let mut key = p.clone();
    key.pos = V::ZERO;
    key.rot = V::ZERO;
    CUTS.with_borrow_mut(|cache| {
        if let Some((_, _, value)) = cache.iter().find(|(k, c, _)| *k == key && *c == color) {
            return value.clone();
        }
        let mut result = Some(input.to_vec());
        for h in &p.bores {
            result = result.and_then(|v| compensated(v, p, h, color));
        }
        while !cache.is_empty()
            && (cache.len() >= 12
                || cache
                    .iter()
                    .map(|e| e.2.as_ref().map_or(0, Vec::len))
                    .sum::<usize>()
                    > 800000)
        {
            cache.pop_front();
        }
        cache.push_back((key, color, result.clone()));
        result
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::assembly::spatial::ray;
    #[test]
    fn blind_and_intersecting() {
        let mut p = Part::new(1, "PANEL-001", V::ZERO);
        p.size = V::new(100., 12., 100.);
        p.bores.push(Bore {
            id: 0,
            axis: 1,
            diameter: 6.,
            depth: 4.,
            at: V::ZERO,
        });
        for sign in [1., -1.] {
            p.bores[0].depth = sign * 4.;
            assert!(p.bores_valid() && cuts_valid(&p));
            assert!((ray(&p, sign * V::Y * 100., -sign * V::Y).unwrap() - 98.).abs() < 0.01);
            assert!(!p.port_ids().any(|x| x == 0));
        }
        p.bores[0].depth = 0.;
        p.bores.push(Bore {
            id: 1,
            axis: 0,
            diameter: 6.,
            depth: 0.,
            at: V::ZERO,
        });
        p.cross_drill = true;
        assert!(p.bores_valid() && cuts_valid(&p));
        for axis in [V::X, V::Y] {
            assert_eq!(ray(&p, axis * 100., -axis), None);
        }
    }
    #[test]
    fn connector_drill_preserves_ports() {
        let mut p = Part::new(1, "ROUND-BASE-10-D49", V::ZERO);
        p.size = p.raw_bounds().1 * 2.;
        let old = p.port(0);
        let at = V::new(10., 0., 5.);
        let start = at + p.raw_bounds().0 + V::Y * 100.;
        assert!(ray(&p, start, -V::Y).is_some());
        p.bores.push(Bore {
            id: 2000,
            axis: 1,
            diameter: 3.,
            depth: 0.,
            at,
        });
        assert!(p.bores_valid() && cuts_valid(&p));
        assert_eq!(ray(&p, start, -V::Y), None);
        assert_eq!(old, p.port(0));
        assert_eq!(p.port(2000).0, at + p.raw_bounds().0);
    }
}
#[cfg(test)]
#[test]
fn compensated_circle() {
    let mut p = Part::new(1, "PANEL-001", V::ZERO);
    p.basis = glam::Mat3::from_diagonal(V::new(2., 1., 0.5));
    p.round_bores = true;
    p.bores.push(Bore {
        id: 0,
        axis: 1,
        diameter: 10.,
        depth: 0.,
        at: V::ZERO,
    });
    for axis in [V::X, V::Z] {
        for (r, hit) in [(4.8, false), (5.2, true)] {
            assert_eq!(
                crate::assembly::spatial::ray(&p, axis * r + V::Y * 25., -V::Y).is_some(),
                hit
            );
        }
    }
}
