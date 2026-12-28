use super::*;
use mp4::{AvcConfig, Mp4Config, Mp4Sample, Mp4Writer, TrackConfig};
use openh264::{
    OpenH264API,
    encoder::{Encoder, EncoderConfig, FrameRate, IntraFramePeriod, QpRange, RateControlMode},
    formats::{RgbaSliceU8, YUVBuffer},
};
use std::{
    fs::File,
    io::{BufWriter, Write},
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
};

pub(super) const SECONDS: u32 = 20;
const FPS: u32 = 30;
const COUNT: u32 = FPS * SECONDS;
const CLOCK: u32 = 30_000;
const STEP: u32 = CLOCK / FPS;
pub(super) const SIZES: [[u32; 2]; 4] = [[1080, 1440], [1080, 1080], [1080, 1920], [1920, 1080]];

pub(super) struct Job {
    progress: AtomicU32,
    cancel: AtomicBool,
    result: Mutex<Option<Result<PathBuf, String>>>,
}

impl Job {
    pub(super) fn poll(&self) -> Option<Result<PathBuf, String>> {
        self.result.lock().unwrap().take()
    }
    pub(super) fn status(&self, ui: &mut Ui) {
        let pct = self.progress.load(Ordering::Relaxed) as f32 / COUNT as f32;
        ui.horizontal(|ui| {
            ui.strong(tr!("正在导出视频", "Exporting video"));
            if ui.button(tr!("取消导出", "Cancel")).clicked() {
                self.cancel.store(true, Ordering::Relaxed);
            }
        });
        ui.add(ProgressBar::new(pct).show_percentage());
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(120));
    }
    pub(super) fn start(
        mut state: Showcase,
        app: &Studio,
        ctx: &Context,
        dir: &Path,
    ) -> Result<Arc<Self>, String> {
        let mut output = app.gpu.compositor(
            state.bg.as_ref().map(TextureHandle::id),
            app.bench.logo.id(),
        )?;
        let path = picture::destination(dir, "mp4")?;
        let job = Arc::new(Self {
            progress: AtomicU32::new(0),
            cancel: AtomicBool::new(false),
            result: Mutex::new(None),
        });
        let token = Arc::downgrade(&job);
        let ctx = ctx.clone();
        let english = crate::language::english();
        std::thread::Builder::new()
            .name("AxisFrame MP4".into())
            .spawn(move || {
                crate::language::set(english);
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let mut gpu = output.renderer();
                    gpu.outlines = false;
                    let dims = SIZES[state.format];
                    let density = dims[0] as f32 / state.size().x;
                    let initial = state.cam.yaw;
                    encode(&path, dims, &token, |i| {
                        // Half-open interval [0, 2π). The player supplies the next frame at 0.
                        state.cam.yaw = angle(initial, i);
                        let view = state.view();
                        let model = gpu.draw(&state.scene, None, &view, density, false, false);
                        output.frame(dims, model, |paint, r, model, bg, logo| {
                            state.compose(paint, r, &view, model, bg, logo)
                        })
                    })
                    .map(|_| path)
                    .map_err(|e| e.to_string())
                }))
                .unwrap_or_else(|_| Err(tr!("视频导出失败", "Video export failed").into()));
                if let Some(job) = token.upgrade() {
                    *job.result.lock().unwrap() = Some(result);
                    ctx.request_repaint();
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(job)
    }
}

fn angle(start: f32, i: u32) -> f32 {
    start + std::f32::consts::TAU * (i as f32 / COUNT as f32)
}

type Res<T> = Result<T, Box<dyn std::error::Error>>;

struct PartialFile(PathBuf);
impl Drop for PartialFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn encode(
    path: &Path,
    [w, h]: [u32; 2],
    job: &Weak<Job>,
    mut render: impl FnMut(u32) -> Result<image::RgbaImage, String>,
) -> Res<()> {
    let tmp = path.with_extension("mp4.part");
    let file = File::create_new(&tmp)?;
    let partial = PartialFile(tmp);
    let mut writer = Mp4Writer::write_start(
        BufWriter::new(file),
        &Mp4Config {
            major_brand: "isom".parse()?,
            minor_version: 512,
            compatible_brands: vec!["isom".parse()?, "avc1".parse()?, "mp42".parse()?],
            timescale: CLOCK,
        },
    )?;
    let config = EncoderConfig::new()
        .max_frame_rate(FrameRate::from_hz(FPS as f32))
        .rate_control_mode(RateControlMode::Off)
        .skip_frames(false)
        .intra_frame_period(IntraFramePeriod::from_num_frames(FPS * 2))
        .num_threads(2)
        .qp(QpRange::new(18, 18));
    let mut encoder = Encoder::with_api_config(OpenH264API::from_source(), config)?;
    let size = (w as usize, h as usize);
    let mut yuv = YUVBuffer::new(size.0, size.1);
    for i in 0..COUNT {
        let Some(job) = job.upgrade().filter(|j| !j.cancel.load(Ordering::Relaxed)) else {
            return Err(tr!("已取消导出", "Export cancelled").into());
        };
        let image = render(i)?;
        yuv.read_rgba8(RgbaSliceU8::new(&image, size));
        let packet = encoder.encode(&yuv)?;
        // OpenH264 emits Annex B. MP4 stores parameter sets in avcC and
        // length-prefixed NAL units in the samples, with no Annex B start codes.
        let (mut sps, mut pps, mut sample, mut key) = (None, None, Vec::new(), false);
        for layer in 0..packet.num_layers() {
            let layer = packet.layer(layer).ok_or("Missing video layer")?;
            for n in 0..layer.nal_count() {
                let raw = layer.nal_unit(n).ok_or("Missing video data")?;
                let unit = raw
                    .strip_prefix(&[0, 0, 0, 1])
                    .or_else(|| raw.strip_prefix(&[0, 0, 1]))
                    .ok_or("Invalid H.264 start code")?;
                let kind = unit.first().ok_or("Empty H.264 unit")? & 31;
                match kind {
                    7 => sps = Some(unit.to_vec()),
                    8 => pps = Some(unit.to_vec()),
                    _ => {
                        key |= kind == 5;
                        sample.extend_from_slice(&(unit.len() as u32).to_be_bytes());
                        sample.extend_from_slice(unit);
                    }
                }
            }
        }
        if i == 0 {
            if !key {
                return Err("Missing keyframe".into());
            }
            let mut track = TrackConfig::from(AvcConfig {
                width: w as u16,
                height: h as u16,
                seq_param_set: sps.ok_or("Missing SPS")?,
                pic_param_set: pps.ok_or("Missing PPS")?,
            });
            track.timescale = CLOCK;
            writer.add_track(&track)?;
        }
        if sample.is_empty() {
            return Err("Video encoder skipped a frame".into());
        }
        writer.write_sample(
            1,
            &Mp4Sample {
                start_time: u64::from(i * STEP),
                duration: STEP,
                rendering_offset: 0,
                is_sync: key,
                bytes: sample.into(),
            },
        )?;
        job.progress.store(i + 1, Ordering::Relaxed);
    }
    writer.write_end()?;
    let mut file = writer.into_writer();
    file.flush()?;
    drop(file);
    if job
        .upgrade()
        .is_none_or(|j| j.cancel.load(Ordering::Relaxed))
    {
        return Err(tr!("已取消导出", "Export cancelled").into());
    }
    // Publish without replacing an existing file, including on removable media.
    let mut target = File::create_new(path)?;
    if let Err(e) = File::open(&partial.0)
        .and_then(|mut src| std::io::copy(&mut src, &mut target))
        .and_then(|_| target.flush())
    {
        drop(target);
        let _ = std::fs::remove_file(path);
        return Err(e.into());
    }
    Ok(())
}

#[test]
fn loop_has_one_uniform_step_across_the_seam() {
    for start in [-2.7, 0., 1.42, 6.27] {
        let step = std::f32::consts::TAU / COUNT as f32;
        for i in 0..COUNT {
            let a = angle(start, i);
            let b = angle(start, (i + 1) % COUNT);
            assert!(((b - a).rem_euclid(std::f32::consts::TAU) - step).abs() < 0.000003);
        }
    }
}
