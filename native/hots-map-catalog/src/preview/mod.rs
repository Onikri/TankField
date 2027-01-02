//! Small, independent render target for the map editor. The camera, light and
//! readback belong to the studio. The vertex and material shaders are the
//! very same ones used by the client's scene.
mod effects;
mod material;
use bytemuck::{Pod, Zeroable};
use engine_assets::{MaterialAsset, TextureSemantic};
use glam::{Mat4, Vec3};
use hots_formats::{dds, M3Document};
use hots_game_data::{CascAssetStorage, GameInstall};
use hots_import::{rail_material, ModelImporter};
use image::RgbaImage;
use std::{collections::HashMap, path::Path, sync::Arc};
use wgpu::{util::DeviceExt, *};

const SOURCE: &str = concat!(
    include_str!("../../../hots-native-app/src/scene_light.wgsl"),
    include_str!("../../../hots-native-app/src/direct_model.wgsl")
);
const COLOR: TextureFormat = TextureFormat::Rgba8Unorm;
const DEPTH: TextureFormat = TextureFormat::Depth24Plus;
pub const LIVE_SIZE: u32 = 256;
const SIDE: u32 = LIVE_SIZE;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex {
    position: [f32; 3],
    normal: [f32; 3],
    tangent: [f32; 4],
    uv: [[f32; 2]; 4],
    color: [f32; 4],
    indices: [u32; 4],
    weights: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Camera {
    view: [[f32; 4]; 4],
    shadow: [[f32; 4]; 4],
    eye: [f32; 4],
    ambient: [f32; 4],
    colors: [[f32; 4]; 3],
    directions: [[f32; 4]; 3],
    fog: [[f32; 4]; 2],
    terrain: [f32; 4],
    specular: [f32; 4],
    environment: [[f32; 4]; 3],
    regions: [[f32; 4]; 24],
    mapping: [[f32; 4]; 3],
}

fn basis(v: Vec3) -> Vec3 {
    Vec3::new(v.x, v.z, -v.y)
}

fn camera(vertices: &[Vec3], angle: f32) -> Camera {
    let dir = Vec3::new(angle.cos(), 0.72, angle.sin()).normalize();
    let right = Vec3::Y.cross(dir).normalize();
    let up = dir.cross(right);
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = Vec3::splat(f32::NEG_INFINITY);
    for v in vertices {
        let p = *v;
        let point = Vec3::new(right.dot(p), up.dot(p), dir.dot(p));
        lo = lo.min(point);
        hi = hi.max(point);
    }
    let half = (hi - lo).max_element().max(0.01) * 0.56;
    let mid = (hi + lo) * 0.5;
    let target = right * mid.x + up * mid.y + dir * mid.z;
    let eye = target + dir * (4.0 * half);
    let view = Mat4::look_at_rh(eye, target, Vec3::Y);
    let projection = Mat4::orthographic_rh(-half, half, -half, half, 0.01 * half, 8.0 * half);
    let mut c = Camera::zeroed();
    c.view = (projection * view).to_cols_array_2d();
    c.shadow = Mat4::IDENTITY.to_cols_array_2d();
    c.eye = eye.extend(1.).to_array();
    c.ambient = [0.52, 0.54, 0.59, 1.];
    c.colors = [
        [1.14, 1.06, 0.94, 1.],
        [0.47, 0.58, 0.69, 1.],
        [0.56, 0.56, 0.58, 1.],
    ];
    c.directions = [
        -right * 0.6 + up * 0.76 + dir * 0.57,
        right * 0.8 + dir * 0.6,
        -dir + up * 0.45,
    ]
    .map(|v| v.normalize().extend(0.).to_array());
    c.specular = [0.36, 0.36, 0.36, 1.];
    c.environment = [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.]];
    c
}

struct Draw {
    /// The numbers of the material, for the clips that move them, and the place of the material in the model.
    factors: Buffer,
    uniform: material::Uniform,
    slot: u32,
    group: BindGroup,
    pipeline: RenderPipeline,
    range: std::ops::Range<u32>,
    transparent: bool,
}

struct Prepared {
    path: String,
    /// The bone most of its corners hang on.
    bone: usize,
    points: Vec<Vec3>,
    v: Buffer,
    i: Buffer,
    draws: Vec<Draw>,
}

pub struct Studio {
    prepared: [Option<Prepared>; 2],
    storage: CascAssetStorage,
    device: Device,
    queue: Queue,
    shader: ShaderModule,
    pipelines: HashMap<(u8, bool), RenderPipeline>,
    samplers: [Sampler; 4],
    textures: HashMap<String, TextureView>,
    shadow: TextureView,
    shadow_sampler: Sampler,
    empty: TextureView,
    cube: TextureView,
    identity: Buffer,
    bones: Buffer,
    lights: Buffer,
    target: Texture,
    depth: TextureView,
    readback: Buffer,
    effects: Option<effects::Kit>,
    /// The last ones shown, the newest first.
    scenes: Vec<effects::Scene>,
}

fn image(device: &Device, format: TextureFormat, size: u32, usage: TextureUsages) -> Texture {
    device.create_texture(&TextureDescriptor {
        label: None,
        size: Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

fn texture(
    device: &Device,
    queue: &Queue,
    width: u32,
    height: u32,
    data: &[u8],
    cube: bool,
) -> TextureView {
    let size = Extent3d {
        width,
        height,
        depth_or_array_layers: if cube { 6 } else { 1 },
    };
    let texture = device.create_texture(&TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: COLOR,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        texture.as_image_copy(),
        data,
        TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * 4),
            rows_per_image: Some(height),
        },
        size,
    );
    texture.create_view(&TextureViewDescriptor {
        dimension: Some(if cube {
            TextureViewDimension::Cube
        } else {
            TextureViewDimension::D2
        }),
        ..Default::default()
    })
}

fn buffer(device: &Device, usage: BufferUsages, data: &[u8]) -> Buffer {
    device.create_buffer_init(&util::BufferInitDescriptor {
        label: None,
        contents: data,
        usage,
    })
}

fn group(
    device: &Device,
    pipeline: &RenderPipeline,
    index: u32,
    items: &[(u32, BindingResource<'_>)],
) -> BindGroup {
    let entries: Vec<_> = items
        .iter()
        .map(|(binding, resource)| BindGroupEntry {
            binding: *binding,
            resource: resource.clone(),
        })
        .collect();
    device.create_bind_group(&BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(index),
        entries: &entries,
    })
}

impl Studio {
    pub fn new(game: &GameInstall, cache: &Path) -> Result<Self, String> {
        let storage = crate::open(game, cache)?;
        if rail_material::installed_rail_shader_index().is_none() {
            let blob = storage
                .open_virtual("mods/core.stormmod/base.stormdata/shadercache_dx11.bin")
                .map_err(|why| why.to_string())?;
            let index = rail_material::RailShaderIndex::parse(blob.bytes())
                .map_err(|why| why.to_string())?;
            rail_material::install_rail_shader_index(Arc::new(index));
        }
        let instance = Instance::new(&InstanceDescriptor::default());
        let adapter =
            pollster::block_on(instance.request_adapter(&RequestAdapterOptions::default()))
                .map_err(|why| why.to_string())?;
        let (device, queue) =
            pollster::block_on(adapter.request_device(&DeviceDescriptor::default()))
                .map_err(|why| why.to_string())?;
        let shader = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("M3 studio"),
            source: ShaderSource::Wgsl(SOURCE.into()),
        });
        let samplers =
            [(false, false), (false, true), (true, false), (true, true)].map(|(u, v)| {
                let address = |clamp| {
                    if clamp {
                        AddressMode::ClampToEdge
                    } else {
                        AddressMode::Repeat
                    }
                };
                device.create_sampler(&SamplerDescriptor {
                    address_mode_u: address(u),
                    address_mode_v: address(v),
                    min_filter: FilterMode::Linear,
                    mag_filter: FilterMode::Linear,
                    ..Default::default()
                })
            });
        let shadow = image(&device, DEPTH, 1, TextureUsages::TEXTURE_BINDING)
            .create_view(&Default::default());
        let shadow_sampler = device.create_sampler(&SamplerDescriptor {
            compare: Some(CompareFunction::Always),
            ..Default::default()
        });
        let empty = texture(&device, &queue, 1, 1, &[255; 4], false);
        let cube = texture(&device, &queue, 1, 1, &[0; 24], true);
        let mut transform = [[0f32; 4]; 6];
        transform[..4].copy_from_slice(&Mat4::IDENTITY.to_cols_array_2d());
        transform[5] = [1.; 4];
        let identity = buffer(
            &device,
            BufferUsages::VERTEX,
            bytemuck::cast_slice(&transform),
        );
        let bones = buffer(
            &device,
            BufferUsages::STORAGE,
            bytemuck::cast_slice(&[Mat4::IDENTITY.to_cols_array(); 256]),
        );
        let lights = buffer(&device, BufferUsages::STORAGE, &[0; 48]);
        let target = image(
            &device,
            COLOR,
            SIDE,
            TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
        );
        let depth = image(&device, DEPTH, SIDE, TextureUsages::RENDER_ATTACHMENT)
            .create_view(&Default::default());
        let readback = device.create_buffer(&BufferDescriptor {
            label: None,
            size: (SIDE * SIDE * 4) as u64,
            usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Ok(Self {
            prepared: [None, None],
            storage,
            device,
            queue,
            shader,
            pipelines: HashMap::new(),
            samplers,
            textures: HashMap::new(),
            shadow,
            shadow_sampler,
            empty,
            cube,
            identity,
            bones,
            lights,
            target,
            depth,
            readback,
            effects: None,
            scenes: Vec::new(),
        })
    }

    fn pipeline(&mut self, material: &MaterialAsset) -> RenderPipeline {
        let mode = material.blend_mode;
        self.pipelines.entry((mode, material.two_sided)).or_insert_with(|| {
            let attributes = vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x4,3=>Float32x2,
                4=>Float32x2,5=>Float32x2,6=>Float32x2,14=>Float32x4,11=>Uint32x4,12=>Float32x4];
            let instance = vertex_attr_array![7=>Float32x4,8=>Float32x4,9=>Float32x4,10=>Float32x4,13=>Float32x4,15=>Float32x4];
            let blend = match mode {
                0 => None,
                2 | 3 | 7 => Some(BlendState { color:BlendComponent {src_factor:if mode == 3 {BlendFactor::SrcAlpha} else {BlendFactor::One},
                    dst_factor:BlendFactor::One,operation:BlendOperation::Add}, alpha:BlendComponent::OVER }),
                _ => Some(BlendState::ALPHA_BLENDING),
            };
            let layout = |entries: &[BindGroupLayoutEntry]| self.device.create_bind_group_layout(&BindGroupLayoutDescriptor {label:None, entries});
            let binding = |binding, visibility, ty| BindGroupLayoutEntry { binding,visibility,ty,count:None };
            let both = ShaderStages::VERTEX_FRAGMENT;
            let fragment = ShaderStages::FRAGMENT;
            let uniform = BindingType::Buffer {ty:BufferBindingType::Uniform,has_dynamic_offset:false,min_binding_size:None};
            let storage = BindingType::Buffer {ty:BufferBindingType::Storage {read_only:true},has_dynamic_offset:false,min_binding_size:None};
            let sampled = |view_dimension| BindingType::Texture {sample_type:TextureSampleType::Float {filterable:true},view_dimension,multisampled:false};
            let sampler = BindingType::Sampler(SamplerBindingType::Filtering);
            let camera = layout(&[
                binding(0,both,uniform),
                binding(1,fragment,BindingType::Texture {sample_type:TextureSampleType::Depth,view_dimension:TextureViewDimension::D2,multisampled:false}),
                binding(2,fragment,BindingType::Sampler(SamplerBindingType::Comparison)),
                binding(3,both,sampled(TextureViewDimension::D2)),binding(4,both,sampler),
            ]);
            let layers: Vec<_> = (0..20).filter(|i| !matches!(i,10|11)).map(|i| binding(i,fragment,match i {
                8|17..=19 => sampler, 9 => uniform,
                12 => sampled(TextureViewDimension::Cube), _ => sampled(TextureViewDimension::D2),
            })).collect();
            let materials = layout(&layers);
            let bones = layout(&[binding(0,ShaderStages::VERTEX,storage)]);
            let lights = layout(&[binding(0,fragment,storage)]);
            let layout = self.device.create_pipeline_layout(&PipelineLayoutDescriptor {label:None,bind_group_layouts:&[&camera,&materials,&bones,&lights],push_constant_ranges:&[]});
            self.device.create_render_pipeline(&RenderPipelineDescriptor {
                label:Some("M3 studio"),layout:Some(&layout), vertex:VertexState {module:&self.shader,entry_point:Some("vs_main"),
                    buffers:&[VertexBufferLayout { array_stride:std::mem::size_of::<Vertex>() as u64,
                        step_mode:VertexStepMode::Vertex, attributes:&attributes },
                        VertexBufferLayout {array_stride:96,step_mode:VertexStepMode::Instance,attributes:&instance}],
                    compilation_options:Default::default() },
                fragment:Some(FragmentState {module:&self.shader,entry_point:Some("fs_main"),compilation_options:Default::default(),
                    targets:&[Some(ColorTargetState {format:COLOR,blend,write_mask:ColorWrites::ALL})]}),
                primitive:PrimitiveState {cull_mode:(!material.two_sided).then_some(Face::Back),..Default::default()},
                depth_stencil:Some(DepthStencilState {format:DEPTH, depth_write_enabled:matches!(mode,0|6),
                    depth_compare:CompareFunction::LessEqual,stencil:Default::default(),bias:Default::default()}),
                multisample:Default::default(),multiview:None,cache:None,
            })
        }).clone()
    }
    fn view(
        &mut self,
        material: &MaterialAsset,
        semantic: TextureSemantic,
    ) -> Result<TextureView, String> {
        let cube = semantic == TextureSemantic::Environment;
        let fallback = if cube { &self.cube } else { &self.empty };
        let Some(layer) = material::layer(material, semantic) else {
            return Ok(fallback.clone());
        };
        if layer.logical_path.is_empty() || layer.flags & 0x400 != 0 {
            return Ok(fallback.clone());
        }
        let path = layer.logical_path.clone();
        self.view_of(&path, cube)
    }

    fn view_of(&mut self, path: &str, cube: bool) -> Result<TextureView, String> {
        if let Some(view) = self.textures.get(path) {
            return Ok(view.clone());
        }
        let blob = self
            .storage
            .open_virtual(path)
            .map_err(|why| why.to_string())?;
        let view = if cube {
            let pixels = dds::decode_cube_rgba8(&blob).map_err(|why| why.to_string())?;
            texture(
                &self.device,
                &self.queue,
                pixels.width,
                pixels.height,
                &pixels.levels[0].concat(),
                true,
            )
        } else {
            let pixels = dds::decode_rgba8(&blob).map_err(|why| why.to_string())?;
            texture(
                &self.device,
                &self.queue,
                pixels.width,
                pixels.height,
                &pixels.rgba8,
                false,
            )
        };
        if self.textures.len() >= 32 {
            self.textures.clear();
        }
        self.textures.insert(path.to_owned(), view.clone());
        Ok(view)
    }

    fn draw(
        &mut self,
        material: &MaterialAsset,
        slot: u32,
        range: std::ops::Range<u32>,
    ) -> Result<Draw, String> {
        let uniform = material::Uniform::from(material)?;
        let factors = buffer(
            &self.device,
            BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            bytemuck::bytes_of(&uniform),
        );
        let pipeline = self.pipeline(material);
        let views = material::LAYERS[..13]
            .iter()
            .map(|&semantic| self.view(material, semantic))
            .collect::<Result<Vec<_>, _>>()?;
        let mut items = vec![
            (8, BindingResource::Sampler(&self.samplers[0])),
            (9, factors.as_entire_binding()),
        ];
        for (i, view) in views.iter().enumerate() {
            items.push((
                if i < 8 { i as u32 } else { i as u32 + 4 },
                BindingResource::TextureView(view),
            ));
        }
        for i in 1..4 {
            items.push((16 + i as u32, BindingResource::Sampler(&self.samplers[i])));
        }
        let group = group(&self.device, &pipeline, 1, &items);
        Ok(Draw {
            factors,
            uniform,
            slot,
            group,
            pipeline,
            range,
            transparent: material.blend_mode != 0,
        })
    }

    fn prepare(&mut self, path: &str) -> Result<Prepared, String> {
        let blob = self
            .storage
            .open_virtual(path)
            .map_err(|why| why.to_string())?;
        let model = M3Document::parse(blob).map_err(|why| why.to_string())?;
        let imported = ModelImporter::import(&model).map_err(|why| why.to_string())?;
        let mesh = imported
            .asset
            .meshes
            .first()
            .and_then(|h| imported.meshes.get(h))
            .ok_or("no mesh")?;
        let vertices: Vec<_> = mesh
            .vertices
            .iter()
            .map(|v| Vertex {
                position: basis(v.position).to_array(),
                normal: basis(v.normal).to_array(),
                tangent: basis(v.tangent.truncate()).extend(v.tangent.w).to_array(),
                uv: v.uv.map(|v| v.to_array()),
                color: v.color.to_array(),
                indices: v.bone_indices.map(u32::from),
                weights: v.bone_weights,
            })
            .collect();
        let skeleton = imported
            .asset
            .skeleton
            .as_ref()
            .and_then(|h| imported.skeletons.get(h));
        let visible = |index: u32| {
            let Some(v) = vertices.get(index as usize) else {
                return false;
            };
            skeleton.as_ref().is_none_or(|s| {
                v.indices.iter().zip(v.weights).all(|(&id, weight)| {
                    weight == 0. || s.bones.get(id as usize).is_none_or(|bone| bone.visible)
                })
            })
        };
        let mut drawn_indices = Vec::new();
        let mut draws = Vec::new();
        let mut points = Vec::new();
        let mut failure = "no visible geometry".to_owned();
        for part in mesh
            .submeshes
            .iter()
            .filter(|s| !s.is_projection && s.index_count > 0)
        {
            let Some(mat) = imported
                .asset
                .materials
                .get(part.material_slot as usize)
                .and_then(|h| imported.materials.get(h))
            else {
                continue;
            };
            if mat.source_family == 1
                && mat.graph_data.len() >= 280
                && mat.render_flags & 0x80000000 == 0
            {
                continue;
            }
            if !matches!(mat.source_family, 1 | 12) || mat.layers.is_empty() {
                continue;
            }
            let range = part.first_index..part.first_index + part.index_count;
            let indices = mesh
                .indices
                .get(range.start as usize..range.end as usize)
                .ok_or("bad index range")?;
            let start = drawn_indices.len();
            for triangle in indices
                .chunks_exact(3)
                .filter(|tri| tri.iter().any(|&i| visible(i)))
            {
                drawn_indices.extend_from_slice(triangle);
            }
            if drawn_indices.len() == start {
                continue;
            }
            match self.draw(&mat, part.material_slot.into(), start as u32..drawn_indices.len() as u32) {
                Ok(draw) => {
                    draws.push(draw);
                    points.extend(
                        drawn_indices[start..]
                            .iter()
                            .filter_map(|&i| vertices.get(i as usize).copied()),
                    );
                }
                Err(why) => failure = why,
            }
        }
        if points.is_empty() {
            return Err(failure);
        }
        draws.sort_by_key(|d| d.transparent);

        let v = buffer(
            &self.device,
            BufferUsages::VERTEX,
            bytemuck::cast_slice(&vertices),
        );
        let i = buffer(
            &self.device,
            BufferUsages::INDEX,
            bytemuck::cast_slice(&drawn_indices),
        );
        let points = points
            .into_iter()
            .map(|vertex| Vec3::from(vertex.position))
            .collect();
        let mut hung = HashMap::<u32, usize>::new();
        for vertex in drawn_indices.iter().filter_map(|&i| vertices.get(i as usize)) {
            *hung.entry(vertex.indices[0]).or_default() += 1;
        }
        let bone = hung.into_iter().max_by_key(|&(bone, count)| (count, bone)).map_or(0, |(bone, _)| bone as usize);
        Ok(Prepared {
            path: path.to_owned(),
            bone,
            points,
            v,
            i,
            draws,
        })
    }

    fn put(
        &self,
        pass: &mut RenderPass<'_>,
        model: &Prepared,
        place: &Buffer,
        camera: &Buffer,
        bones: &Buffer,
        lights: &Buffer,
    ) {
        pass.set_vertex_buffer(0, model.v.slice(..));
        pass.set_vertex_buffer(1, place.slice(..));
        pass.set_index_buffer(model.i.slice(..), IndexFormat::Uint32);
        for draw in &model.draws {
            let pipeline = &draw.pipeline;
            pass.set_pipeline(pipeline);
            pass.set_bind_group(
                0,
                &group(
                    &self.device,
                    pipeline,
                    0,
                    &[
                        (0, camera.as_entire_binding()),
                        (1, BindingResource::TextureView(&self.shadow)),
                        (2, BindingResource::Sampler(&self.shadow_sampler)),
                        (3, BindingResource::TextureView(&self.empty)),
                        (4, BindingResource::Sampler(&self.samplers[3])),
                    ],
                ),
                &[],
            );
            pass.set_bind_group(1, &draw.group, &[]);
            pass.set_bind_group(
                2,
                &group(
                    &self.device,
                    pipeline,
                    2,
                    &[(0, bones.as_entire_binding())],
                ),
                &[],
            );
            pass.set_bind_group(
                3,
                &group(
                    &self.device,
                    pipeline,
                    3,
                    &[(0, lights.as_entire_binding())],
                ),
                &[],
            );
            pass.draw_indexed(draw.range.clone(), 0, 0..1);
        }
    }

    fn read(&self, mut encoder: CommandEncoder) -> Result<RgbaImage, String> {
        encoder.copy_texture_to_buffer(
            self.target.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &self.readback,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(SIDE * 4),
                    rows_per_image: None,
                },
            },
            self.target.size(),
        );
        self.queue.submit([encoder.finish()]);
        let slice = self.readback.slice(..);
        let (send, recv) = std::sync::mpsc::channel();
        slice.map_async(MapMode::Read, move |r| {
            let _ = send.send(r);
        });
        self.device
            .poll(PollType::wait_indefinitely())
            .map_err(|why| why.to_string())?;
        recv.recv()
            .map_err(|why| why.to_string())?
            .map_err(|why| why.to_string())?;
        let bytes = slice.get_mapped_range().to_vec();
        self.readback.unmap();
        RgbaImage::from_raw(SIDE, SIDE, bytes).ok_or("readback size".into())
    }

    pub fn render(&mut self, path: &str, angle: f32, size: u32) -> Result<RgbaImage, String> {
        // A thumbnail request must not evict the model being turned.
        let slot = usize::from(size == LIVE_SIZE);
        if self.prepared[slot]
            .as_ref()
            .is_none_or(|model| model.path != path)
        {
            self.prepared[slot] = Some(self.prepare(path)?);
        }
        let model = self.prepared[slot].as_ref().unwrap();
        let camera = buffer(
            &self.device,
            BufferUsages::UNIFORM,
            bytemuck::bytes_of(&camera(&model.points, angle)),
        );
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let target = self.target.create_view(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color::TRANSPARENT),
                        store: StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &self.depth,
                    depth_ops: Some(Operations {
                        load: LoadOp::Clear(1.),
                        store: StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            self.put(&mut pass, model, &self.identity, &camera, &self.bones, &self.lights);
        }
        let pixels = self.read(encoder)?;
        if !pixels.pixels().any(|p| p[3] != 0) {
            return Err("empty image".into());
        }
        if size == SIDE {
            return Ok(pixels);
        }
        Ok(image::imageops::resize(
            &pixels,
            size,
            size,
            image::imageops::FilterType::Triangle,
        ))
    }
}

// SPDX-License-Identifier: CPAL-1.0
// The contents of this file are subject to the Common Public Attribution License Version 1.0 (the
// "License"); you may not use this file except in compliance with the License. You may obtain a
// copy of the License at https://github.com/Onikri/TankField/blob/main/LICENSE. The License is
// based on the Mozilla Public License Version 1.1 but Sections 14 and 15 have been added to cover
// use of software over a computer network and provide for limited attribution for the Original
// Developer. In addition, Exhibit A has been modified to be consistent with Exhibit B.
// Software distributed under the License is distributed on an "AS IS" basis, WITHOUT WARRANTY OF
// ANY KIND, either express or implied. See the License for the specific language governing rights
// and limitations under the License.
// The Original Code is Tank Field (the original project code by Onikri).
// The Initial Developer of the Original Code is Onikri.
// All portions of the code written by Onikri are Copyright (c) 2026-2027 Onikri.
// All Rights Reserved.
