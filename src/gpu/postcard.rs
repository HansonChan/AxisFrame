// Export only the composed picture, independent of the window, display DPI,
// editor chrome and desktop visibility. Use a private texture/font namespace.
use super::*;
use eframe::egui::{self, Context, FullOutput, Painter, Pos2, RawInput, Rect, vec2};

impl Renderer {
    pub(crate) fn postcard(
        &self,
        size: [u32; 2],
        background: Option<TextureId>,
        logo: TextureId,
        paint: impl Fn(&Painter, Rect, TextureId, Option<TextureId>, TextureId),
    ) -> Result<image::RgbaImage, String> {
        let mut out = self.compositor(background, logo)?;
        let model = out.rs.renderer.write().register_native_texture(
            &out.rs.device,
            &self.targets.as_ref().ok_or("Missing scene")?.output,
            w::FilterMode::Linear,
        );
        out.frame(size, model, paint)
    }
    pub(crate) fn compositor(
        &self,
        background: Option<TextureId>,
        logo: TextureId,
    ) -> Result<Compositor, String> {
        let mut rs = self.rs.clone();
        let device = &rs.device;
        rs.target_format = COLOR;
        let mut renderer = egui_wgpu::Renderer::new(device, COLOR, Default::default());
        let mut register = |view: &w::TextureView| {
            renderer.register_native_texture(device, view, w::FilterMode::Linear)
        };

        let (bg, mark) = {
            let shared = self.rs.renderer.read();
            let mut import = |id| {
                let src = shared.texture(&id).and_then(|t| t.texture.as_ref()).ok_or(
                    tr!("图片加载中，请稍后再试", "Image is loading, try again").to_string(),
                )?;
                Ok::<_, String>(register(&src.create_view(&Default::default())))
            };
            (background.map(&mut import).transpose()?, import(logo)?)
        };
        rs.renderer = std::sync::Arc::new(egui::mutex::RwLock::new(renderer));
        let ctx = Context::default();
        crate::configure(&ctx);
        Ok(Compositor { rs, ctx, bg, mark })
    }
}

pub(crate) struct Compositor {
    rs: RenderState,
    ctx: Context,
    bg: Option<TextureId>,
    mark: TextureId,
}
impl Compositor {
    pub(crate) fn renderer(&self) -> Renderer {
        Renderer::new(self.rs.clone())
    }
    pub(crate) fn frame(
        &mut self,
        size: [u32; 2],
        model: TextureId,
        paint: impl Fn(&Painter, Rect, TextureId, Option<TextureId>, TextureId),
    ) -> Result<image::RgbaImage, String> {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(size[0] as f32, size[1] as f32));
        let output = self.ctx.run_ui(
            RawInput {
                screen_rect: Some(rect),
                ..Default::default()
            },
            |ui| {
                paint(ui.painter(), rect, model, self.bg, self.mark);
            },
        );
        read_pixels(&self.rs, &self.ctx, output, size)
    }
}
pub(crate) fn read_pixels(
    rs: &egui_wgpu::RenderState,
    ctx: &Context,
    output: FullOutput,
    size_in_pixels: [u32; 2],
) -> Result<image::RgbaImage, String> {
    let device = &rs.device;
    let queue = &rs.queue;
    let mut renderer = rs.renderer.write();
    for (id, delta) in &output.textures_delta.set {
        renderer.update_texture(device, queue, *id, delta);
    }
    let screen = egui_wgpu::ScreenDescriptor {
        size_in_pixels,
        pixels_per_point: output.pixels_per_point,
    };
    let jobs = ctx.tessellate(output.shapes, output.pixels_per_point);
    let mut encoder = device.create_command_encoder(&Default::default());
    let buffers = renderer.update_buffers(device, queue, &mut encoder, &jobs, &screen);
    let [width, height] = screen.size_in_pixels;
    let size = w::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&w::TextureDescriptor {
        label: Some("Picture"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: w::TextureDimension::D2,
        format: rs.target_format,
        usage: w::TextureUsages::RENDER_ATTACHMENT | w::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    {
        let pass = encoder.begin_render_pass(&w::RenderPassDescriptor {
            color_attachments: &[Some(w::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: w::Operations {
                    load: w::LoadOp::Clear(w::Color::BLACK),
                    store: w::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        renderer.render(&mut pass.forget_lifetime(), &jobs, &screen);
    }
    let stride = (width * 4).next_multiple_of(w::COPY_BYTES_PER_ROW_ALIGNMENT);
    let read = device.create_buffer(&w::BufferDescriptor {
        label: None,
        size: u64::from(stride * height),
        usage: w::BufferUsages::COPY_DST | w::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        w::TexelCopyBufferInfo {
            buffer: &read,
            layout: w::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(stride),
                rows_per_image: Some(height),
            },
        },
        size,
    );
    queue.submit(buffers.into_iter().chain([encoder.finish()]));
    for id in &output.textures_delta.free {
        renderer.free_texture(id);
    }
    drop(renderer);
    let (tx, rx) = std::sync::mpsc::channel();
    read.slice(..).map_async(w::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    device
        .poll(w::PollType::wait_indefinitely())
        .map_err(|e| e.to_string())?;
    rx.recv()
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    let bytes = read.slice(..).get_mapped_range();
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for row in bytes.chunks_exact(stride as usize) {
        pixels.extend_from_slice(&row[..width as usize * 4]);
    }
    if matches!(
        rs.target_format,
        w::TextureFormat::Bgra8Unorm | w::TextureFormat::Bgra8UnormSrgb
    ) {
        for px in pixels.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
    }
    image::RgbaImage::from_raw(width, height, pixels).ok_or_else(|| "Invalid frame size".into())
}
