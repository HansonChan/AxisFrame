use super::{COLOR, DEPTH, View, w};
use glam::{Mat3, Vec4Swizzles};

// Restrict the actual clip matrix to y = 0. Its inverse maps a screen point
// to (x/w, z/w, 1/w), including camera pan and perspective foreshortening.
fn ground_map(view: &View) -> Option<Mat3> {
    let m = view.m;
    let map = Mat3::from_cols(m.x_axis.xyw(), m.z_axis.xyw(), m.w_axis.xyw());
    if map.determinant() == 0. {
        return None;
    }
    let inv = map.inverse();
    inv.is_finite().then_some(inv)
}

pub(super) struct Ground {
    pipeline: w::RenderPipeline,
    params: w::Buffer,
    group: w::BindGroup,
}
impl Ground {
    pub fn new(d: &w::Device) -> Self {
        let module = d.create_shader_module(w::include_wgsl!("grid.wgsl"));
        let pipeline = d.create_render_pipeline(&w::RenderPipelineDescriptor {
            label: Some("Ground grid"),
            layout: None,
            vertex: w::VertexState {
                module: &module,
                entry_point: Some("screen"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(w::FragmentState {
                module: &module,
                entry_point: Some("floor_grid"),
                compilation_options: Default::default(),
                targets: &[Some(w::ColorTargetState {
                    format: COLOR,
                    blend: Some(w::BlendState::ALPHA_BLENDING),
                    write_mask: w::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: Some(w::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(false),
                depth_compare: Some(w::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: w::MultisampleState {
                count: 4,
                ..Default::default()
            },
            multiview_mask: None,
            cache: None,
        });
        let params = d.create_buffer(&w::BufferDescriptor {
            label: Some("Screen to ground"),
            size: 48,
            usage: w::BufferUsages::UNIFORM | w::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = d.create_bind_group(&w::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[w::BindGroupEntry {
                binding: 0,
                resource: params.as_entire_binding(),
            }],
        });
        Self {
            pipeline,
            params,
            group,
        }
    }
    pub fn draw(
        &self,
        pass: &mut w::RenderPass<'_>,
        queue: &w::Queue,
        view: &View,
        size: [u32; 2],
        contrast: bool,
    ) {
        let Some(map) = ground_map(view) else { return };
        let ppp = (size[0] as f32 / view.rect.width()).min(size[1] as f32 / view.rect.height());
        let data = [
            map.x_axis.extend(ppp),
            map.y_axis.extend(contrast as u8 as f32),
            map.z_axis.extend(view.camera.map_or(0., |(_, d)| d)),
        ]
        .map(|v| v.to_array());
        queue.write_buffer(&self.params, 0, bytemuck::cast_slice(&data));
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[test]
fn grid_tracks_world_across_camera_changes() {
    use crate::scene::Camera;
    use eframe::egui::{Rect, pos2, vec2};
    use glam::Vec3;
    let r = Rect::from_min_size(pos2(190., 40.), vec2(1680., 690.));
    for perspective in [true, false] {
        for zoom in [0.03, 0.5, 1., 5., 35.] {
            for tilt in [-0.44, 0.07, 0.55, 1.56] {
                let cam = Camera {
                    tilt,
                    perspective,
                    zoom,
                    pan: vec2(89., -73.),
                    ..Default::default()
                };
                let view = cam.assembly_view(r, Vec3::new(31., 0., -42.), 900.);
                let map = ground_map(&view).unwrap();
                for (x, y) in [
                    (-0.99, -0.99),
                    (0.99, 0.99),
                    (-0.97, 0.9),
                    (0.99, -0.98),
                    (0., 0.),
                ] {
                    let hit = map * Vec3::new(x, y, 1.);
                    if hit.z <= 0. {
                        continue;
                    }
                    let pos = view.project(Vec3::new(hit.x / hit.z, 0., hit.y / hit.z));
                    let want = r.center() + vec2(x, -y) * r.size() * 0.5;
                    assert!(
                        pos.distance(want) < 0.25,
                        "{pos:?} {want:?} at {zoom} {tilt}"
                    );
                }
            }
        }
    }
    let front = Camera {
        tilt: 0.,
        ..Default::default()
    }
    .assembly_view(r, Vec3::ZERO, 500.);
    assert!(ground_map(&front).is_none());
}
