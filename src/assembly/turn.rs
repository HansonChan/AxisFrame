// A single connector turns freely until a rod defines its actual pivot line.
// Use the live links, including off-centre and custom ports. Proximity alone
// must not attach a part to an unrelated shaft.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TurnAxis {
    pub origin: V,
    pub direction: V,
    pub shaft: Option<u32>,
}

impl Assembly {
    pub fn quick_turn_axis(&self, id: u32) -> Result<Option<TurnAxis>, &'static str> {
        let part = self
            .get(id)
            .filter(|p| !p.def().panel() && !p.locked && p.group.is_none())
            .ok_or(tr!("请先解锁或取消编组", "Unlock or ungroup first"))?;
        // A selected shaft pivots at its own center, even when it carries fittings.
        if part.def().rod() {
            return Ok(None);
        }
        let mut axis: Option<TurnAxis> = None;
        for link in self.links.iter().filter(|l| l.joint == id) {
            let Some(shaft) = self.get(link.shaft).filter(|s| s.def().rod()) else {
                continue;
            };
            let mut direction = shaft.axis(1).normalize();
            // Keep +/- consistent with the positive world axis for reversed rods.
            let major = direction.abs().max_position();
            if direction[major] < 0. {
                direction = -direction;
            }
            let origin = shaft.pos + direction * (part.pos - shaft.pos).dot(direction);
            if let Some(other) = axis {
                if direction.cross(other.direction).length() > 0.0001
                    || origin.distance(other.origin) > EPS
                {
                    return Err(tr!(
                        "已连接多根光轴，请先断开多余的连接",
                        "Disconnect other shafts before turning"
                    ));
                }
            } else {
                axis = Some(TurnAxis {
                    origin,
                    direction,
                    shaft: Some(shaft.id),
                });
            }
        }
        Ok(axis)
    }

    // Preview and commit use the same rigid transform. Return just the changed
    // part so neither validation nor hovering can prune unrelated links.
    pub fn turned_part(&self, id: u32, axis: TurnAxis, degrees: i32) -> Result<Part, &'static str> {
        let host = self.quick_turn_axis(id)?;
        let p = self.get(id).unwrap();
        if host.is_some_and(|h| h != axis)
            || (host.is_none()
                && (axis.shaft.is_some()
                    || axis.origin != p.pos
                    || !V::AXES.contains(&axis.direction)))
        {
            return Err(tr!("请重新选择转轴", "Choose the rotation axis again"));
        }
        let rotation = Quat::from_axis_angle(axis.direction, (degrees as f32).to_radians());
        let radial = p.pos - axis.origin;
        let mut candidate = self.clone();
        if !candidate.transform(&[id], rotation * radial - radial, rotation, 1.) {
            return Err(tr!("旋转后超出范围", "Rotation out of range"));
        }
        if self
            .links
            .iter()
            .any(|l| l.has(id) && !candidate.links.contains(l))
            || self
                .axial
                .iter()
                .any(|r| r.link.has(id) && r.current(self) && !r.current(&candidate))
            || self
                .surfaces
                .iter()
                .any(|s| s.has(id) && s.current(self) && !s.current(&candidate))
        {
            return Err(tr!(
                "这个角度会断开连接，请先断开再旋转",
                "This rotation would break a connection. Disconnect first."
            ));
        }
        Ok(candidate.get(id).unwrap().clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Project, decode, encode};

    #[test]
    fn quick_turn_offset_bores_keep_shaft_and_axial_position() {
        for slope in [V::ZERO, V::new(19., -27., 43.), V::Z * 180.] {
            let mut a = Assembly::default();
            let shaft = a.add("SHAFT-10-500", V::new(50., -83., 22.));
            let joint = a.add("EQUAL-CROSS-10-10", V::ZERO);
            a.get_mut(shaft).unwrap().rot = slope;
            a.get_mut(joint).unwrap().rot = slope;
            let rod = a.get(shaft).unwrap().clone();
            a.get_mut(joint).unwrap().pos = rod.pos + rod.q() * V::new(7.5, 0., 0.);
            let link = a.solve(joint, &[shaft], SNAP).unwrap().remove(0);
            a.solve_axial(Axial {
                link,
                moving: joint,
                datum: Datum::ShaftStart,
                offset: 138.,
                pending: false,
                note: String::new(),
                residual: 0.,
            })
            .unwrap();
            a.get_mut(shaft).unwrap().locked = true;
            let fixed = a.get(shaft).unwrap().clone();
            let original = a.get(joint).unwrap().clone();
            let hole = original.port(0).0;
            for step in 0..8 {
                let axis = a.quick_turn_axis(joint).unwrap().unwrap();
                assert!(axis.origin.distance(hole) < 0.002);
                let moved = a.turned_part(joint, axis, 45).unwrap();
                assert!(moved.port(0).0.distance(hole) < 0.002);
                assert!(moved.pos.distance(a.get(joint).unwrap().pos) > 5.);
                *a.get_mut(joint).unwrap() = moved;
                assert!(a.valid() && a.axial[0].current(&a), "{slope:?} {step}");
                assert_eq!(a.get(shaft), Some(&fixed));
            }
            let last = a.get(joint).unwrap();
            assert!(last.pos.distance(original.pos) < 0.002);
            assert!(last.q().dot(original.q()).abs() > 0.99999);
            let project = Project::free(a);
            assert_eq!(decode(&encode(&project)).unwrap(), project);
        }
    }

    #[test]
    fn quick_turn_respects_blind_socket_then_blocks_second_shaft() {
        let mut a = Assembly::default();
        let id = a.add("CORNER-3-10", V::ZERO);
        let rod = a.add("SHAFT-10-500", -V::X * 260.);
        a.get_mut(rod).unwrap().rot.z = 90.;
        a.solve(id, &[rod], SNAP).unwrap();
        let axis = a.quick_turn_axis(id).unwrap().unwrap();
        assert!(axis.direction.dot(V::X) > 0.999);
        let moved = a.turned_part(id, axis, -90).unwrap();
        assert!(moved.port(1).0.distance(-V::X * 10.) < 0.001);
        assert!((moved.q() * V::Y).distance(-V::Z) < 0.001);
        let other = a.add("SHAFT-10-500", V::ZERO);
        a.solve(id, &[rod, other], SNAP).unwrap();
        assert_eq!(a.links.len(), 2);
        assert!(a.quick_turn_axis(id).is_err());
        assert!(a.turned_part(id, axis, 90).is_err());
        assert!(a.valid());
    }

    #[test]
    fn quick_turn_shaft_keeps_center_and_protects_joint() {
        let mut a = Assembly::default();
        let center = V::new(23., -7., 51.);
        let rod = a.add("SHAFT-10-500", center);
        let joint = a.add("EQUAL-CROSS-10-10", center + V::X * 7.5);
        a.solve(joint, &[rod], SNAP).unwrap();
        let axis = TurnAxis {
            origin: center,
            direction: V::Y,
            shaft: None,
        };
        let before = a.clone();
        assert!(
            a.turned_part(
                rod,
                TurnAxis {
                    direction: V::X,
                    ..axis
                },
                45
            )
            .is_err()
        );
        assert_eq!(a, before);
        let turned = a.turned_part(rod, axis, -90).unwrap();
        assert_eq!(turned.pos, center);
        *a.get_mut(rod).unwrap() = turned;
        assert_eq!(a.links, before.links);
        assert!(a.valid());
        a.get_mut(rod).unwrap().locked = true;
        assert!(a.turned_part(rod, axis, 45).is_err());
    }

    #[test]
    fn quick_turn_rejects_locks_and_broken_surface_contacts() {
        let mut a = Assembly::default();
        let panel = a.add("PANEL-001", V::ZERO);
        let joint = a.add("LIMITER-D10-B10-OD30", V::Y * 80.);
        a.set_surface(panel, joint, 0., Some((3, 2))).unwrap();
        assert!(a.surfaces[0].current(&a));
        let axis = TurnAxis {
            origin: a.get(joint).unwrap().pos,
            direction: V::X,
            shaft: None,
        };
        assert!(a.turned_part(joint, axis, 90).is_err());
        a.get_mut(joint).unwrap().locked = true;
        assert!(a.quick_turn_axis(joint).is_err());
        assert!(a.quick_turn_axis(panel).is_err());
    }
}
