mod grid;
mod postcard;
use crate::{model::Project, scene::*};
use eframe::egui::TextureId;
use egui_wgpu::RenderState;
#[cfg(test)]
pub(crate) use postcard::read_pixels;
use wgpu::{self as w, util::DeviceExt};
const COLOR: w::TextureFormat = w::TextureFormat::Rgba8Unorm;
const DEPTH: w::TextureFormat = w::TextureFormat::Depth32Float;
struct Targets {
    size: [u32; 2],
    id: TextureId,
    output: w::TextureView,
    aa: w::TextureView,
    z: w::TextureView,
    edge_group: w::BindGroup,
}
pub struct Renderer {
    pub wireframe: bool,
    pub outlines: bool,
    rs: RenderState,
    pipeline: w::RenderPipeline,
    edges: w::RenderPipeline,
    grid: grid::Ground,
    uniform: w::Buffer,
    group: w::BindGroup,
    targets: Option<Targets>,
    glass: Vec<ClearPanel>,
    geometry: Option<(Project, Option<usize>, w::Buffer, u32)>,
}
impl Renderer {
    pub fn new(rs: RenderState) -> Self {
        let d = &rs.device;
        let module = d.create_shader_module(w::include_wgsl!("studio.wgsl"));
        let pipeline = d.create_render_pipeline(&w::RenderPipelineDescriptor {
            label: Some("AxisFrame 3D"),
            layout: None,
            vertex: w::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[w::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: w::VertexStepMode::Vertex,
                    attributes: &w::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x4],
                }],
            },
            fragment: Some(w::FragmentState {
                module: &module,
                entry_point: Some("fs"),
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
                depth_write_enabled: Some(true),
                depth_compare: Some(w::CompareFunction::Less),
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
        let uniform = d.create_buffer(&w::BufferDescriptor {
            size: 112,
            label: None,
            usage: w::BufferUsages::UNIFORM | w::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = d.create_bind_group(&w::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[w::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        let edge = d.create_shader_module(w::include_wgsl!("outline.wgsl"));
        let edges = d.create_render_pipeline(&w::RenderPipelineDescriptor {
            label: Some("Visible contours"),
            layout: None,
            vertex: w::VertexState {
                module: &edge,
                entry_point: Some("screen"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(w::FragmentState {
                module: &edge,
                entry_point: Some("outline"),
                compilation_options: Default::default(),
                targets: &[Some(w::ColorTargetState {
                    format: COLOR,
                    blend: Some(w::BlendState::ALPHA_BLENDING),
                    write_mask: w::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        Self {
            grid: grid::Ground::new(d),
            rs,
            wireframe: false,
            outlines: true,
            edges,
            pipeline,
            uniform,
            group,
            targets: None,
            glass: Vec::new(),
            geometry: None,
        }
    }
    pub fn draw(
        &mut self,
        p: &Project,
        selected: Option<usize>,
        view: &View,
        ppp: f32,
        grid: bool,
        contrast: bool,
    ) -> TextureId {
        let d = &self.rs.device;
        let size = [view.rect.width(), view.rect.height()]
            .map(|v| (v * ppp).round().clamp(1., 4096.) as u32);
        if self.targets.as_ref().map(|v| v.size) != Some(size) {
            let texture = |format, sample_count| {
                d.create_texture(&w::TextureDescriptor {
                    label: None,
                    format,
                    sample_count,
                    dimension: w::TextureDimension::D2,
                    size: w::Extent3d {
                        width: size[0],
                        height: size[1],
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    view_formats: &[],
                    usage: w::TextureUsages::RENDER_ATTACHMENT
                        | if sample_count == 1 || format == DEPTH {
                            w::TextureUsages::TEXTURE_BINDING
                        } else {
                            w::TextureUsages::empty()
                        },
                })
                .create_view(&Default::default())
            };
            let output = texture(COLOR, 1);
            let mut renderer = self.rs.renderer.write();
            let id = if let Some(old) = self.targets.take() {
                renderer.update_egui_texture_from_wgpu_texture(
                    d,
                    &output,
                    w::FilterMode::Linear,
                    old.id,
                );
                old.id
            } else {
                renderer.register_native_texture(d, &output, w::FilterMode::Linear)
            };
            let z = texture(DEPTH, 4);
            let edge_group = d.create_bind_group(&w::BindGroupDescriptor {
                label: Some("Depth edges"),
                layout: &self.edges.get_bind_group_layout(0),
                entries: &[
                    w::BindGroupEntry {
                        binding: 0,
                        resource: self.uniform.as_entire_binding(),
                    },
                    w::BindGroupEntry {
                        binding: 1,
                        resource: w::BindingResource::TextureView(&z),
                    },
                ],
            });
            self.targets = Some(Targets {
                size,
                id,
                output,
                aa: texture(COLOR, 4),
                z,
                edge_group,
            });
        }
        if !self
            .geometry
            .as_ref()
            .is_some_and(|(old, sel, ..)| old == p && *sel == selected)
        {
            self.glass.clear();
            let data = mesh(p, selected, &mut self.glass);
            let buf = d.create_buffer_init(&w::util::BufferInitDescriptor {
                contents: bytemuck::cast_slice(&data),
                usage: w::BufferUsages::VERTEX,
                label: None,
            });
            self.geometry = Some((p.clone(), selected, buf, data.len() as u32));
        }
        let (_, _, buf, count) = self.geometry.as_ref().unwrap();
        let t = self.targets.as_ref().unwrap();
        let mut u = [0f32; 28];
        if let Some((focus, inv)) = view.perspective {
            u[24..27].copy_from_slice(&focus.to_array());
            u[27] = inv;
        }
        u[..16].copy_from_slice(&view.m.to_cols_array());
        u[16..19].copy_from_slice(&view.eye.to_array());
        u[19] = if p.assembly.is_some() { contrast } else { grid } as u8 as f32;
        u[20] = p.width as f32 / 2.;
        u[21] = p.depth as f32 / 2.;
        u[22] = if self.wireframe && p.assembly.is_some() {
            -1.
        } else {
            p.height as f32
        };
        self.rs
            .queue
            .write_buffer(&self.uniform, 0, bytemuck::cast_slice(&u));
        let mut enc = d.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&w::RenderPassDescriptor {
                label: None,
                timestamp_writes: None,
                multiview_mask: None,
                occlusion_query_set: None,
                color_attachments: &[Some(w::RenderPassColorAttachment {
                    view: &t.aa,
                    depth_slice: None,
                    resolve_target: Some(&t.output),
                    ops: w::Operations {
                        load: w::LoadOp::Clear(w::Color {
                            r: if p.assembly.is_some() { 0. } else { 0.941 },
                            g: if p.assembly.is_some() { 0. } else { 0.949 },
                            b: if p.assembly.is_some() { 0. } else { 0.96 },
                            a: if p.assembly.is_some() { 0. } else { 1. },
                        }),
                        store: w::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(w::RenderPassDepthStencilAttachment {
                    view: &t.z,
                    depth_ops: Some(w::Operations {
                        load: w::LoadOp::Clear(1.),
                        store: w::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
            });
            if grid && p.assembly.is_some() {
                self.grid
                    .draw(&mut pass, &self.rs.queue, view, size, contrast);
            }
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.group, &[]);
            pass.set_vertex_buffer(0, buf.slice(..));
            let opaque = self
                .glass
                .iter()
                .map(|b| b.range.start)
                .min()
                .unwrap_or(*count);
            pass.draw(0..opaque, 0..1);
            self.glass
                .sort_by(|a, b| a.center.dot(view.eye).total_cmp(&b.center.dot(view.eye)));
            for panel in &self.glass {
                pass.draw(panel.range.clone(), 0..1);
            }
        }
        if self.outlines && p.assembly.is_some() && *count > 0 {
            let mut pass = enc.begin_render_pass(&w::RenderPassDescriptor {
                label: Some("Assembly outlines"),
                color_attachments: &[Some(w::RenderPassColorAttachment {
                    view: &t.output,
                    depth_slice: None,
                    resolve_target: None,
                    ops: w::Operations {
                        load: w::LoadOp::Load,
                        store: w::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.edges);
            pass.set_bind_group(0, &t.edge_group, &[]);
            pass.draw(0..3, 0..1);
        }
        self.rs.queue.submit(Some(enc.finish()));
        t.id
    }
}
