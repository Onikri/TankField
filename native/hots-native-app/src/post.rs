//! The passes after the scene, as the game runs them: the scene goes into a
//! quarter size glow target (less `HDRBloomThreshold`), that is blurred along X
//! into a second one and along Y back, and the tone mapping pass adds the glow
//! to the scene, maps the luminance and looks the result up in the colour table
//! of the map's light. Shaders: `postprocess.wgsl`.

use bytemuck::{Pod, Zeroable};
use eframe::wgpu;
use hots_import::color_map::{ColorMapParameters, COLOR_MAP_SIZE};

const GLOW_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// Side of the glow targets for a side of the scene, engine code `0x117ab40`.
fn glow_side(side: u32) -> u32 {
    ((side / 4) & !1).max(1)
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(crate) struct PostprocessUniform {
    // x=exposure, y=white point, z=bloom threshold, w=HDR operator.
    pub(crate) hdr: [f32; 4],
    pub(crate) inverse_view_projection: [[f32; 4]; 4],
    // x=min map X, y=min map Y, z=1/span X, w=1/span Y.
    pub(crate) fog_world: [f32; 4],
    // x=enabled, y=team, z=explored light, w=unexplored light.
    pub(crate) fog_params: [f32; 4],
}

#[derive(Clone)]
pub(crate) struct PostPipelines {
    /// Source texture, sampler, constants: the glow passes.
    glow_layout: wgpu::BindGroupLayout,
    /// The same three and depth, team fog, glow, colour table.
    tone_layout: wgpu::BindGroupLayout,
    downsample: wgpu::RenderPipeline,
    blur_x: wgpu::RenderPipeline,
    blur_y: wgpu::RenderPipeline,
    tone: wgpu::RenderPipeline,
}

impl PostPipelines {
    pub(crate) fn new(device: &wgpu::Device, output_format: wgpu::TextureFormat) -> Self {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let texture = |sample_type, view_dimension| wgpu::BindingType::Texture {
            sample_type,
            view_dimension,
            multisampled: false,
        };
        let float = wgpu::TextureSampleType::Float { filterable: true };
        let flat = wgpu::TextureViewDimension::D2;
        let sampler = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let common = [
            entry(0, texture(float, flat)),
            entry(1, sampler),
            entry(
                2,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
            ),
        ];
        let glow_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("glow layout"),
            entries: &common,
        });
        let mut entries = common.to_vec();
        entries.extend([
            entry(3, texture(wgpu::TextureSampleType::Depth, flat)),
            entry(4, texture(float, flat)),
            entry(5, sampler),
            entry(6, texture(float, flat)),
            entry(7, texture(float, wgpu::TextureViewDimension::D3)),
        ]);
        let tone_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tone mapping + team fog layout"),
            entries: &entries,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("glow + tone mapping shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("postprocess.wgsl").into()),
        });
        let pipeline = |label, layout: &wgpu::BindGroupLayout, fragment, format| {
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[layout],
                push_constant_ranges: &[],
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_fullscreen"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fragment),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview: None,
                cache: None,
            })
        };
        Self {
            downsample: pipeline("glow downsample", &glow_layout, "fs_glow_downsample", GLOW_FORMAT),
            blur_x: pipeline("glow blur X", &glow_layout, "fs_glow_blur_x", GLOW_FORMAT),
            blur_y: pipeline("glow blur Y", &glow_layout, "fs_glow_blur_y", GLOW_FORMAT),
            tone: pipeline("tone mapping", &tone_layout, "fs_tonemap", output_format),
            glow_layout,
            tone_layout,
        }
    }
}

/// What the passes read, besides what they make themselves.
pub(crate) struct PostViews<'a> {
    pub(crate) scene: &'a wgpu::TextureView,
    pub(crate) constants: &'a wgpu::Buffer,
    pub(crate) depth: &'a wgpu::TextureView,
    pub(crate) fog: &'a wgpu::TextureView,
    pub(crate) fog_sampler: &'a wgpu::Sampler,
}

/// The passes of one scene: its glow targets, colour table and bind groups.
pub(crate) struct PostChain {
    pipelines: PostPipelines,
    // Behind `glow_views`; the test reads the first one back.
    #[cfg_attr(not(test), allow(dead_code))]
    glow: [wgpu::Texture; 2],
    glow_views: [wgpu::TextureView; 2],
    downsample_group: wgpu::BindGroup,
    blur_x_group: wgpu::BindGroup,
    blur_y_group: wgpu::BindGroup,
    tone_group: wgpu::BindGroup,
}

impl PostChain {
    pub(crate) fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        pipelines: PostPipelines,
        views: PostViews<'_>,
        scene_size: [u32; 2],
        color_map: &ColorMapParameters,
    ) -> Self {
        let glow = ["glow", "glow blur X"].map(|label| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: glow_side(scene_size[0]),
                    height: glow_side(scene_size[1]),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: GLOW_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            })
        });
        let glow_views = [0, 1].map(|index| glow[index].create_view(&Default::default()));

        let table_size = wgpu::Extent3d {
            width: COLOR_MAP_SIZE,
            height: COLOR_MAP_SIZE,
            depth_or_array_layers: COLOR_MAP_SIZE,
        };
        let table = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("colour table of the map's light"),
            size: table_size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            table.as_image_copy(),
            &color_map.table(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * COLOR_MAP_SIZE),
                rows_per_image: Some(COLOR_MAP_SIZE),
            },
            table_size,
        );
        let table_view = table.create_view(&Default::default());

        // Linear, clamped on all axes.
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("glow + tone mapping sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        let view = wgpu::BindingResource::TextureView;
        let common = |source| {
            [
                entry(0, view(source)),
                entry(1, wgpu::BindingResource::Sampler(&sampler)),
                entry(2, views.constants.as_entire_binding()),
            ]
        };
        let glow_group = |label, source| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &pipelines.glow_layout,
                entries: &common(source),
            })
        };
        let mut tone_entries = common(views.scene).to_vec();
        tone_entries.extend([
            entry(3, view(views.depth)),
            entry(4, view(views.fog)),
            entry(5, wgpu::BindingResource::Sampler(views.fog_sampler)),
            entry(6, view(&glow_views[0])),
            entry(7, view(&table_view)),
        ]);
        let tone_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tone mapping + team fog group"),
            layout: &pipelines.tone_layout,
            entries: &tone_entries,
        });
        Self {
            downsample_group: glow_group("glow downsample group", views.scene),
            blur_x_group: glow_group("glow blur X group", &glow_views[0]),
            blur_y_group: glow_group("glow blur Y group", &glow_views[1]),
            tone_group,
            pipelines,
            glow,
            glow_views,
        }
    }

    /// The glow passes and the tone mapping into `target`.
    pub(crate) fn encode(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        let passes = [
            ("glow downsample pass", &self.pipelines.downsample, &self.downsample_group, &self.glow_views[0]),
            ("glow blur X pass", &self.pipelines.blur_x, &self.blur_x_group, &self.glow_views[1]),
            ("glow blur Y pass", &self.pipelines.blur_y, &self.blur_y_group, &self.glow_views[0]),
            ("tone mapping pass", &self.pipelines.tone, &self.tone_group, target),
        ];
        for (label, pipeline, group, output) in passes {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(label),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: output,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};
    use wgpu::util::DeviceExt;

    const WIDTH: u32 = 2560;
    const HEIGHT: u32 = 1440;

    /// Frame, HDRExposure, HDRBloomThreshold. Their lights all set
    /// `ColorizationInputHigh` 0.975, `ColorizationBlend` 0 and `Colorize`.
    const FRAMES: [(&str, f32, f32); 3] =
        [("b45207", 1.623133, 0.946267), ("b31448", 1.65, 1.0), ("b21006", 1.6, 0.9)];

    fn block_on<F: std::future::Future>(future: F) -> F::Output {
        let mut future = std::pin::pin!(future);
        let mut context = std::task::Context::from_waker(std::task::Waker::noop());
        loop {
            if let std::task::Poll::Ready(value) = future.as_mut().poll(&mut context) {
                return value;
            }
            std::thread::yield_now();
        }
    }

    /// The textures saved at the glow's last pass and at the tone pass, the
    /// table saved at the first one: `<frame>/e<event>_r<id>_<size>.bin`.
    fn saved(frame: &Path, event: usize, size: &str) -> Vec<u8> {
        let mut files: Vec<(u32, PathBuf)> = std::fs::read_dir(frame)
            .unwrap()
            .filter_map(|entry| {
                let path = entry.ok()?.path();
                let name = path.file_name()?.to_str()?.to_owned();
                let (event, _) = name.strip_prefix('e')?.split_once('_')?;
                Some((event.parse().ok()?, path))
            })
            .collect();
        let mut events: Vec<u32> = files.iter().map(|file| file.0).collect();
        events.sort_unstable();
        events.dedup();
        files.retain(|(of, path)| *of == events[event] && path.to_string_lossy().contains(size));
        assert_eq!(files.len(), 1, "{size} of event {event} in {}", frame.display());
        std::fs::read(&files[0].1).unwrap()
    }

    fn half(bytes: &[u8]) -> f32 {
        let bits = u16::from_le_bytes([bytes[0], bytes[1]]);
        let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
        let exponent = i32::from(bits >> 10 & 31);
        let mantissa = f32::from(bits & 1023);
        sign * match exponent {
            0 => mantissa * 2.0_f32.powi(-24),
            31 if mantissa == 0.0 => f32::INFINITY,
            31 => f32::NAN,
            _ => (1.0 + mantissa / 1024.0) * 2.0_f32.powi(exponent - 15),
        }
    }

    /// Greatest difference of the colour channels and the share of pixels that
    /// differ by more than 1/255, between two RGBA16F images.
    fn compare(own: &[u8], game: &[u8]) -> (f32, f64) {
        assert_eq!(own.len(), game.len());
        let (mut worst, mut over) = (0.0_f32, 0_usize);
        for (own, game) in own.chunks_exact(8).zip(game.chunks_exact(8)) {
            let off = (0..3)
                .map(|channel| (half(&own[channel * 2..]) - half(&game[channel * 2..])).abs())
                .fold(0.0, |most: f32, off| if off.is_nan() { f32::INFINITY } else { most.max(off) });
            worst = worst.max(off);
            over += usize::from(off > 1.0 / 255.0);
        }
        (worst, over as f64 / (own.len() / 8) as f64)
    }

    fn read_back(device: &wgpu::Device, queue: &wgpu::Queue, texture: &wgpu::Texture) -> Vec<u8> {
        let row = (texture.width() * 8).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(row) * u64::from(texture.height()),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            texture.size(),
        );
        queue.submit([encoder.finish()]);
        buffer.slice(..).map_async(wgpu::MapMode::Read, |result| result.unwrap());
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let bytes = buffer
            .slice(..)
            .get_mapped_range()
            .chunks_exact(row as usize)
            .flat_map(|line| &line[..texture.width() as usize * 8])
            .copied()
            .collect();
        bytes
    }

    /// `TANK_FIELD_POST_CAPTURE`: folder with the textures of the captured
    /// frames' glow and tone passes. The passes run on the game's scene and
    /// must give the game's picture.
    #[test]
    fn the_captured_frames_come_out_as_in_the_game() {
        let Ok(captures) = std::env::var("TANK_FIELD_POST_CAPTURE") else {
            eprintln!("skipped: TANK_FIELD_POST_CAPTURE is not set");
            return;
        };
        let instance = wgpu::Instance::default();
        let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        }))
        .unwrap();
        let (device, queue) = block_on(adapter.request_device(&Default::default())).unwrap();
        let pipelines = PostPipelines::new(&device, wgpu::TextureFormat::Rgba16Float);
        let light = ColorMapParameters {
            input_high: 0.975,
            blend: 0.0,
            colorize: true,
            ..Default::default()
        };

        let texture = |width, height, format, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let scene = texture(
            WIDTH,
            HEIGHT,
            wgpu::TextureFormat::Rgba16Float,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        let output = texture(
            WIDTH,
            HEIGHT,
            wgpu::TextureFormat::Rgba16Float,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        );
        // The fog is off: depth and fog state are bound and not read.
        let depth = texture(
            WIDTH,
            HEIGHT,
            wgpu::TextureFormat::Depth32Float,
            wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let fog = texture(1, 1, wgpu::TextureFormat::R8Unorm, wgpu::TextureUsages::TEXTURE_BINDING);
        let fog_sampler = device.create_sampler(&Default::default());
        let views = [&scene, &output, &depth, &fog].map(|texture| texture.create_view(&Default::default()));

        for (frame, exposure, threshold) in FRAMES {
            let frame_dir = Path::new(&captures).join(frame);
            // BGRA in the game, RGBA here.
            let game_table = saved(&frame_dir, 0, "16x16x16");
            let table_off = light
                .table()
                .chunks_exact(4)
                .zip(game_table.chunks_exact(4))
                .map(|(own, game)| {
                    own[0].abs_diff(game[2]).max(own[1].abs_diff(game[1])).max(own[2].abs_diff(game[0]))
                })
                .max()
                .unwrap();
            queue.write_texture(
                scene.as_image_copy(),
                &saved(&frame_dir, 1, "2560x1440"),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(WIDTH * 8),
                    rows_per_image: None,
                },
                scene.size(),
            );
            let constants = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: None,
                contents: bytemuck::bytes_of(&PostprocessUniform {
                    hdr: [exposure, 1.0, threshold, 4.0],
                    inverse_view_projection: [[0.0; 4]; 4],
                    fog_world: [0.0; 4],
                    fog_params: [0.0; 4],
                }),
                usage: wgpu::BufferUsages::UNIFORM,
            });
            let chain = PostChain::new(
                &device,
                &queue,
                pipelines.clone(),
                PostViews {
                    scene: &views[0],
                    constants: &constants,
                    depth: &views[2],
                    fog: &views[3],
                    fog_sampler: &fog_sampler,
                },
                [WIDTH, HEIGHT],
                &light,
            );
            let mut encoder = device.create_command_encoder(&Default::default());
            chain.encode(&mut encoder, &views[1]);
            queue.submit([encoder.finish()]);

            let glow = compare(
                &read_back(&device, &queue, &chain.glow[0]),
                &saved(&frame_dir, 1, "640x360"),
            );
            let picture = compare(
                &read_back(&device, &queue, &output),
                &saved(&frame_dir, 2, "2560x1440"),
            );
            eprintln!(
                "{frame}: colour table off by {table_off}; glow max {:.3}/255; picture max {:.3}/255, \
                 over 1/255 {:.4}%",
                glow.0 * 255.0,
                picture.0 * 255.0,
                picture.1 * 100.0,
            );
            assert_eq!(table_off, 0, "{frame}: colour table");
            assert!(picture.0 <= 2.0 / 255.0, "{frame}: greatest difference");
            assert!(picture.1 < 0.001, "{frame}: share of differing pixels");
        }
    }
}
