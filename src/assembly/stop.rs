use super::*;
impl Assembly {
    pub fn host_rod(&self, id: u32) -> Option<&Part> {
        let p = self.get(id)?;
        if p.def().family != "fixed-ring-10"
            && p.ports().first().is_none_or(|port| port.id != "collar")
        {
            return None;
        }
        let l = self.links.iter().find(|l| l.joint == id)?;
        self.get(l.shaft).filter(|p| p.def().rod())
    }
    pub fn slide_stop(
        &mut self,
        id: u32,
        travel: f32,
        shown: impl Fn(&Part) -> bool,
    ) -> Result<bool, &'static str> {
        let shaft = self
            .host_rod(id)
            .ok_or(tr!("尚未连接光轴", "No host shaft"))?;
        let p = self.get(id).unwrap();
        if p.locked || p.group.is_some() {
            return Err(tr!("请先解锁或取消编组", "Unlock or ungroup first"));
        }
        let axis = shaft.axis(1);
        let half = shaft.size.y * shaft.factor(1) * 0.5;
        let t = (p.port(0).0 - shaft.pos).dot(axis);
        let delta = axis * ((t + travel).clamp(-half, half) - t);
        let mut moved = self.clone();
        if !moved.transform(&[id], delta, Quat::IDENTITY, 1.) || moved.host_rod(id).is_none() {
            return Err(tr!("超出原光轴范围", "Outside host shaft"));
        }
        let mut best = None;
        let mut dist = SNAP;
        for panel in self.parts.iter().filter(|p| p.def().panel() && shown(p)) {
            let mut contact = moved.clone();
            if contact
                .apply_surface(
                    &Surface {
                        fixed: panel.id,
                        moving: id,
                        face: 0,
                        mate: 1,
                        gap: 0.,
                        pending: false,
                        nearest: false,
                    },
                    true,
                    true,
                )
                .is_ok()
            {
                let d = contact
                    .get(id)
                    .unwrap()
                    .pos
                    .distance(moved.get(id).unwrap().pos);
                if d <= dist {
                    dist = d;
                    best = Some(contact);
                }
            }
        }
        let snapped = best.is_some();
        *self = best.unwrap_or(moved);
        Ok(snapped)
    }
}
#[cfg(test)]
#[test]
fn stop_sticks_to_original_shaft_and_board() {
    let mut a = Assembly::default();
    let host = a.add("SHAFT-10-500", V::ZERO);
    let board = a.add("PANEL-001", V::ZERO);
    let ring = a.add("LIMITER-D10-B10-OD30", -V::Y * 100.);
    a.solve(ring, &[host], SNAP).unwrap();
    a.add("SHAFT-10-500", V::X * 15.);
    a.transform(&[1, 2, 3, 4], V::ZERO, Quat::from_rotation_x(0.87), 1.);
    let original = a.get(ring).unwrap().rot;
    assert!(a.slide_stop(ring, 82., |_| true).unwrap());
    assert_eq!(a.host_rod(ring).unwrap().id, host);
    assert_eq!(a.get(ring).unwrap().rot, original);
    assert!(a.surface_pair(board, ring).unwrap().current(&a));
    let old = a.clone();
    assert!(a.set_surface(board, ring, 900., None).is_err());
    assert_eq!(old, a);
    assert!(!a.slide_stop(ring, 650., |_| true).unwrap());
    assert!(a.valid() && a.host_rod(ring).is_some());
}
