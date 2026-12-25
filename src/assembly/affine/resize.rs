// Resize in world millimetres. A cut can pass through a shaft along its
// length or a board in its plane. Hardware and edge-to-hole margins move
// as rigid intervals. Share the change between the remaining clear spans.
use super::*;

fn flexible(p: &Part, world: usize) -> Option<usize> {
    let dir = V::AXES[world];
    (0..3).find(|&i| {
        (if p.def().rod() {
            i == 1
        } else {
            p.def().panel() && i != 1
        }) && p.axis(i).cross(dir).length() < 1e-5
    })
}

fn edge_sign(h: &Bore, local: usize) -> Option<f32> {
    let axes = plane_axes(h.axis);
    let directions = h.nearest_corner().directions();
    if axes[0] == local {
        Some(-directions[0])
    } else if axes[1] == local {
        Some(-directions[1] * Bore::view_sign(h.axis))
    } else {
        None
    }
}

struct Spans {
    gaps: Vec<(f32, f32)>,
    free: f32,
}

impl Spans {
    fn new(mut fixed: Vec<(f32, f32)>, lo: f32, hi: f32) -> Self {
        fixed.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut gaps = Vec::new();
        let mid = (hi + lo) * 0.5;
        // Leave the overhang beyond the first and last supports unchanged.
        let has_right = fixed.iter().any(|r| r.0 > mid);
        let mut end = fixed.first().filter(|r| r.1 < mid).map_or(lo, |r| r.0);
        for (start, stop) in fixed {
            if start > end + 0.001 {
                gaps.push((end, start));
            }
            end = end.max(stop);
        }
        if !has_right && hi > end + 0.001 {
            gaps.push((end, hi));
        }
        let free = gaps.iter().map(|(l, h)| h - l).sum();
        Self { gaps, free }
    }

    fn shift(&self, x: f32, delta: f32, world: usize) -> f32 {
        let before: f32 = self.gaps.iter().map(|&(l, h)| x.clamp(l, h) - l).sum();
        delta * (before / self.free - if world == 1 { 0. } else { 0.5 })
    }
}

impl Assembly {
    pub(super) fn resize_members(
        &self,
        next: &mut Self,
        ids: &[u32],
        lo: V,
        hi: V,
        target: &mut V,
        drag: bool,
    ) -> Result<(), &'static str> {
        let mut members = Vec::new();
        for (i, p) in self.parts.iter().enumerate() {
            if ids.contains(&p.id) {
                if p.locked {
                    return Err(tr!("请先解锁选中的零件", "Unlock selected parts first"));
                }
                members.push((i, p.world_bounds()));
            } else if p.group.is_some()
                && self
                    .parts
                    .iter()
                    .any(|q| p.group == q.group && ids.contains(&q.id))
            {
                return Err(tr!("请选中完整编组", "Select the whole group"));
            }
        }
        for k in 0..3 {
            let delta = target[k] - (hi[k] - lo[k]);
            if delta.abs() < 0.0001 {
                continue;
            }
            let mut fixed = Vec::new();
            for &(i, (l, h)) in &members {
                let p = &self.parts[i];
                let Some(local) = flexible(p, k) else {
                    fixed.push((l[k], h[k]));
                    continue;
                };
                // Project the original corner datum, including mirrors and
                // reversed local axes. Protect it even without an explicit link.
                let step = (p.q() * p.linear().col(local))[k];
                let mut anchor = |at: f32, diameter: f32, sign: f32| {
                    let x = p.pos[k] + step * at;
                    let r = step.abs() * diameter * 0.5;
                    fixed.push(if step * sign < 0. {
                        (l[k], x + r)
                    } else {
                        (x - r, h[k])
                    });
                };
                for b in &p.bores {
                    if let Some(sign) = edge_sign(b, local) {
                        anchor(b.at[local], b.diameter, sign);
                    }
                }
                if p.def().family == "pegboard-600" {
                    for link in self
                        .links
                        .iter()
                        .filter(|l| l.joint == p.id && l.port < p.peg_count())
                    {
                        let at = p.peg_at(link.port)[local];
                        anchor(at, p.grid.diameter, if at > 0. { 1. } else { -1. });
                    }
                }
            }
            for a in &self.axial {
                if !matches!(a.datum, Datum::ShaftStart | Datum::ShaftEnd)
                    || !ids.contains(&a.link.shaft)
                    || !ids.contains(&a.link.joint)
                    || !a.current(self)
                {
                    continue;
                }
                let rod = self.get(a.link.shaft).unwrap();
                if flexible(rod, k).is_some() {
                    let sign = if a.datum == Datum::ShaftStart {
                        -1.
                    } else {
                        1.
                    };
                    let end = rod.pos[k] + sign * rod.axis(1)[k] * rod.factor(1) * rod.size.y * 0.5;
                    let x = self.get(a.link.joint).unwrap().port(a.link.port).0[k];
                    fixed.push((end.min(x), end.max(x)));
                }
            }
            let spans = Spans::new(fixed, lo[k], hi[k]);
            // A flat frame has no adjustable dimension through its thickness.
            // A drag can leave it alone, but typed dimensions must be exact.
            if drag && spans.free < 0.001 {
                target[k] = hi[k] - lo[k];
                continue;
            }
            if spans.free < 0.001 || spans.free + delta < -0.001 {
                return Err(tr!(
                    "这个方向没有足够空间，无法保留零件尺寸和孔边距",
                    "Not enough room to keep hardware and hole offsets on this axis"
                ));
            }
            for &(i, (low, high)) in &members {
                let p = &self.parts[i];
                let out = &mut next.parts[i];
                let left = spans.shift(low[k], delta, k);
                let right = spans.shift(high[k], delta, k);
                out.pos[k] += (left + right) * 0.5;
                if let Some(local) = flexible(p, k) {
                    let change = (right - left) / p.factor(local);
                    out.resize_span(local, change);
                }
            }
        }
        if drag && *target == hi - lo {
            return Err(tr!(
                "所选零件没有可调整的方向",
                "No adjustable dimension in this selection"
            ));
        }
        for &(i, _) in &members {
            let p = &next.parts[i];
            if !p.valid() || p.bores.iter().any(|b| p.hits_grid(b)) {
                return Err(tr!(
                    "请检查杆长、板材尺寸和孔位，未应用更改",
                    "Check shaft lengths, board sizes and hole clearance"
                ));
            }
        }
        for &(i, _) in &members {
            if self.parts[i].def().family == "pegboard-600" {
                next.remap_peg_links(&self.parts[i], None)?;
            }
        }
        Ok(())
    }

    // Column-major grid IDs change even for stationary holes when the row
    // count changes. A dragged edge anchors the opposite side of the grid.
    fn remap_peg_links(
        &mut self,
        old: &Part,
        dragged: Option<(usize, f32)>,
    ) -> Result<(), &'static str> {
        let (cols, rows) = old.peg_grid();
        let (new_cols, new_rows) = self.get(old.id).unwrap().peg_grid();
        if (cols, rows) == (new_cols, new_rows) {
            return Ok(());
        }
        let remap = |axis: usize, i: usize, n: usize, m: usize| {
            let from_start = match dragged {
                Some((k, sign)) if axis == k => sign > 0.,
                _ => i * 2 < n,
            };
            if from_start {
                Some(i).filter(|&i| i < m)
            } else {
                m.checked_sub(n - i)
            }
            .ok_or(tr!(
                "缩小后会移除已连接的孔",
                "A connected grid hole would be removed"
            ))
        };
        for link in self
            .links
            .iter_mut()
            .chain(&mut self.unresolved)
            .chain(self.axial.iter_mut().map(|a| &mut a.link))
        {
            if link.joint == old.id && link.port < cols * rows {
                link.port = remap(0, link.port / rows, cols, new_cols)? * new_rows
                    + remap(2, link.port % rows, rows, new_rows)?;
            }
        }
        Ok(())
    }

    pub fn drag_peg_edge(
        &mut self,
        id: u32,
        k: usize,
        sign: f32,
        change: f32,
    ) -> Result<(), &'static str> {
        let old = self
            .get(id)
            .filter(|p| p.def().family == "pegboard-600" && !p.locked && matches!(k, 0 | 2))
            .ok_or(tr!("请选择未锁定的洞洞板", "Select an unlocked pegboard"))?;
        let mut p = old.clone();
        // A connected grid can only move by whole pitches without pulling a
        // shaft off its hole. Otherwise snap the final length in world mm.
        let length = if self
            .links
            .iter()
            .any(|l| l.joint == id && l.port < old.peg_count())
        {
            (p.size[k] + (change / p.grid.pitch).round() * p.grid.pitch).clamp(50., 6000.)
        } else {
            let factor = p.factor(k);
            snap_mm((p.size[k] + change) * factor, 50. * factor, 6000. * factor) / factor
        };
        let delta = length - p.size[k];
        if delta == 0. {
            return Ok(());
        }
        p.pos += p.axis(k) * (sign * delta * p.factor(k) * 0.5);
        p.resize_span(k, delta);
        if p.peg_count() > 1600 {
            return Err(tr!(
                "孔阵超过 1600 孔，请先增大孔距",
                "More than 1600 grid holes. Increase pitch first."
            ));
        }
        if !p.cross_drill && p.bores.iter().any(|b| p.hits_grid(b)) {
            return Err(tr!(
                "新孔阵与安装孔相交，已保留原尺寸",
                "Grid overlaps a mounting hole. Dimensions unchanged."
            ));
        }
        if !p.valid() || !crate::scene::cuts_valid(&p) {
            return Err(tr!(
                "请检查孔阵和安装孔，板边至少留 2 mm",
                "Check grid and mounting holes. Keep 2 mm to the edge."
            ));
        }
        let mut next = self.clone();
        *next.get_mut(id).unwrap() = p;
        next.remap_peg_links(old, Some((k, sign * old.flip()[k])))?;
        if next.links.iter().any(|l| l.joint == id && !next.aligned(l))
            || self
                .surfaces
                .iter()
                .any(|s| s.has(id) && s.current(self) && !s.current(&next))
        {
            return Err(tr!(
                "调整会断开连接，请选中相关零件一起调整",
                "Select connected parts and resize them together"
            ));
        }
        *self = next;
        Ok(())
    }
}

impl Part {
    fn resize_span(&mut self, local: usize, change: f32) {
        self.size[local] += change;
        for hole in &mut self.bores {
            if let Some(sign) = edge_sign(hole, local) {
                hole.at[local] += sign * change * 0.5;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Project, decode, encode};

    #[test]
    fn resize_frame_keeps_sockets_seated_and_corner_offsets() {
        let mut a = Assembly::default();
        let board = a.add("PANEL-001", V::Y * 100.);
        a.parts[0].size = V::new(600., 18., 300.);
        let rail = a.add("SHAFT-10-500", V::Z * 110.);
        a.parts[1].size.y = 508.;
        a.parts[1].rot.z = -90.;
        for (port, sign) in [(0, -1.), (1, 1.)] {
            let at = V::new(sign * 264., 0., 110.);
            let shaft = a.add("SHAFT-10-500", at);
            let corner = a.add("CORNER-3-10", at);
            a.get_mut(corner).unwrap().mirror = sign < 0.;
            a.parts[0].bores.push(Bore {
                id: port,
                axis: 1,
                at,
                diameter: 11.,
                depth: 0.,
            });
            a.links.extend([
                Link {
                    joint: board,
                    port,
                    shaft,
                },
                Link {
                    joint: corner,
                    port: 0,
                    shaft,
                },
                Link {
                    joint: corner,
                    port: 1,
                    shaft: rail,
                },
            ]);
        }
        for p in &mut a.parts {
            p.group = Some(1);
        }
        assert!(a.valid());
        let orig = a.clone();
        let ids = [6, 5, 4, 3, 2, 1];
        for width in [900., 450., 600.] {
            a.resize_selection(&ids, V::new(width, 500., 300.)).unwrap();
            assert_eq!(a.links, orig.links);
            assert!(a.valid());
            assert!((a.parts[1].size.y - (width - 92.)).abs() < 0.001);
            assert_eq!(a.parts[0].size, V::new(width, 18., 300.));
            for (old, new) in orig.parts.iter().zip(&a.parts) {
                assert_eq!(
                    (old.scale, old.linear(), old.rot),
                    (new.scale, new.linear(), new.rot)
                );
                if new.id != board && new.id != rail {
                    assert_eq!(new.size, old.size);
                    assert!((new.pos.x.abs() - (width / 2. - 36.)).abs() < 0.001);
                }
            }
            for b in &a.parts[0].bores {
                assert_eq!(b.diameter, 11.);
                assert_eq!(b.nearest_corner().offsets(b, &a.parts[0]), [36., 40.]);
            }
            let project = Project::free(a.clone());
            assert_eq!(decode(&encode(&project)).unwrap(), project);
        }
        let before = a.clone();
        assert!(a.resize_axis(0, 80., false).is_err());
        assert_eq!(a, before);
    }

    #[test]
    fn resize_rotated_board_and_blind_holes_from_their_original_edges() {
        let mut a = Assembly::default();
        let id = a.add("PANEL-001", V::ZERO);
        let p = &mut a.parts[0];
        p.rot.y = 90.;
        p.mirror = true;
        p.size = V::new(360., 24., 200.);
        p.scale = 1.5;
        for (id, axis, at) in [
            (0, 1, V::new(132., 0., -74.)),
            (1, 0, V::new(0., 5., 78.)),
            (2, 2, V::new(-145., -5., 0.)),
        ] {
            p.bores.push(Bore {
                id,
                axis,
                at,
                diameter: 6.,
                depth: 5.,
            });
        }
        assert!(a.valid());
        let before = a.parts[0].clone();
        let size = a.selected_size(&[id]);
        a.resize_selection(&[id], size + V::new(90., 0., 150.))
            .unwrap();
        let p = &a.parts[0];
        assert!(p.size.abs_diff_eq(V::new(460., 24., 260.), 0.001));
        assert_eq!(p.linear(), before.linear());
        for (b, c) in before.bores.iter().zip(&p.bores) {
            let corner = b.nearest_corner();
            assert_eq!(corner.offsets(b, &before), corner.offsets(c, p));
            assert_eq!((b.diameter, b.depth), (c.diameter, c.depth));
        }
    }

    #[test]
    fn resize_flat_pegboard_stand_leaves_the_thickness_axis_alone() {
        let mut a = decode(include_str!(
            "../../../assets/templates/洞洞板支架.axisframe"
        ))
        .unwrap()
        .assembly
        .unwrap();
        let ids: Vec<_> = a.parts.iter().map(|p| p.id).collect();
        let before = a.clone();
        let size = a.selected_size(&ids);
        assert!(a.resize_axis(0, size.x + 100., false).is_err());
        assert_eq!(a, before);
        a.drag_resize(&ids, 1.2).unwrap();
        assert!(
            a.selected_size(&ids)
                .abs_diff_eq(size * V::new(1., 1.2, 1.2), 0.005)
        );
        assert!(a.valid());
        assert_eq!(a.links, before.links);
        for (p, q) in before.parts.iter().zip(&a.parts) {
            assert_eq!(p.linear(), q.linear());
            if p.def().panel() {
                assert_eq!(p.size.y, q.size.y);
            } else if !p.def().rod() {
                assert_eq!(p.size, q.size);
            }
        }
    }

    #[test]
    fn resize_pegboard_preserves_grid_link_and_mounting_hole() {
        let mut a = Assembly::default();
        let joint = a.add("PEGBOARD-600-450-P25", V::ZERO);
        let p = &mut a.parts[0];
        let port = p.peg_count() - 1;
        let at = p.peg_at(port);
        p.bores.push(Bore {
            id: 2000,
            axis: 1,
            at: p.size * V::new(0.5, 0., 0.5) - V::new(12., 0., 12.),
            diameter: 6.,
            depth: 0.,
        });
        let shaft = a.add("SHAFT-6-500", at);
        a.links.push(Link { joint, port, shaft });
        assert!(a.valid());
        let size = a.selected_size(&[joint, shaft]);
        a.resize_selection(&[joint, shaft], size + V::new(50., 0., 50.))
            .unwrap();
        let p = &a.parts[0];
        assert_eq!(a.links[0].port, p.peg_count() - 1);
        assert_eq!(
            p.bores[0].nearest_corner().offsets(&p.bores[0], p),
            [12., 12.]
        );
        assert!(a.valid());
    }
}

#[cfg(test)]
#[test]
fn resize_local_project_in_memory() {
    let Some(path) = std::env::var_os("AXISFRAME_RESIZE_SAMPLE") else {
        return;
    };
    let before = crate::model::decode(&std::fs::read_to_string(path).unwrap())
        .unwrap()
        .assembly
        .unwrap();
    for k in 0..3 {
        let mut a = before.clone();
        let (l, h) = a.extents(false);
        a.resize_axis(k, (h - l)[k] + 100., false).unwrap();
        assert_eq!(a.links, before.links);
        assert_eq!(a.stale_count(), before.stale_count());
        assert!(a.valid());
        for (p, q) in before.parts.iter().zip(&a.parts) {
            assert_eq!(p.linear(), q.linear());
            if !p.def().rod() && !p.def().panel() {
                assert_eq!(p.size, q.size);
            }
            if p.def().rod() {
                println!(
                    "axis {k} diameter {} length {} -> {}",
                    p.size.x, p.size.y, q.size.y
                );
            }
        }
    }
}

#[cfg(test)]
#[test]
fn peg_edge_drag_preserves_grid_shaft_and_rejects_invalid_cuts() {
    let mut a = Assembly::default();
    let id = a.add("PEGBOARD-600-450-P25", V::ZERO);
    let p = &mut a.parts[0];
    p.rot.z = 90.;
    p.flip_z = true;
    let port = p.peg_count() - 1;
    let at = p.port(port).0;
    let shaft = a.add("SHAFT-6-500", at);
    a.parts[1].rot.z = 90.;
    a.links.push(Link {
        joint: id,
        port,
        shaft,
    });
    assert!(a.valid());
    let original = a.clone();
    a.drag_peg_edge(id, 2, 1., 54.).unwrap();
    assert_eq!(a.parts[0].size.z, original.parts[0].size.z + 50.);
    assert_eq!(a.links[0].port, a.parts[0].peg_count() - 1);
    assert!(a.parts[0].port(a.links[0].port).0.abs_diff_eq(at, 0.001));
    assert_eq!(a.parts[1], original.parts[1]);
    assert!(a.valid());
    let before = a.clone();
    assert!(a.drag_peg_edge(id, 2, -1., -50.).is_err());
    assert_eq!(a, before);
    assert!(a.drag_peg_edge(id, 0, 1., 5000.).is_err());
    assert_eq!(a, before);
}
