//! Retail "Rail" MADD material graphs (M3 material family 12).
//!
//! A compiled MADD graph stores one module CRC and one instance-name CRC per
//! node plus the authored constants, but not the wiring between the nodes.
//! The wiring lives in the retail shader cache
//! (`mods/core.stormmod/base.stormdata/shadercache_dx11.bin`, Base98785):
//!
//! - the group table at 8 gives the place of the four quality groups (see
//!   `shader_cache.rs`);
//! - each group is a chain of `tag, u32 count` chunks: `BSDD` (32-byte module
//!   records), `CVDD` (32-byte records), `CPDD` (32-byte graph records),
//!   then byte-sized `BPDD`, `VDDD` and `TSDD` (the string table);
//! - a `CPDD` record is `{u64 TSDD offset, u64 constant list, u64 texture
//!   list, u16 count, u16 count, u32 graph hash}`. The graph hash is the u32
//!   at MADD v2/v3 record offset 120, so a material finds its own wiring
//!   string without any name or topology matching;
//! - a wiring string is `<Family><Module>[<Instance>,<Port>:<Ref>,...]...`
//!   followed by bracketless finalisation modules (`MaterialFinalizeFogFOW`).
//!   `<Ref>` is `<Module>_<Instance>_<Output>` of an earlier node. Node order
//!   equals the M3 root order, each module CRC is CRC32(module name) and each
//!   M3 instance CRC is CRC32 of the full bracket text.
//!
//! The graph is compiled into a small register program that the actor and
//! particle shaders evaluate (`direct_model.wgsl`, `particle.wgsl`). Every
//! module's math is taken from the disassembled retail pixel shaders of the
//! same cache (`D3DDisassemble` of the zlib DXBC that `CPDD`'s constant list
//! names; e.g. Deathwing `Fire_Stream` = group-4 PS 4675, `Flames` = 4674):
//!
//! - `RailConstantColor`: packed BGRA `InColor` expanded to a float4 constant;
//!   `RailFloat4`: float4 `InValue` constant; `RailFloat`: float `InValue`.
//! - `RailUVSelect`: one-hot float4 over the four interpolated UV channels
//!   (`dp4` of the U and V candidates), i.e. channel = `UVSelection`.
//! - `RailUVXForm`: two constant rows, `uv' = (dot(r0, (uv,1)), dot(r1, (uv,1)))`.
//! - `RailTex`: `sample` of the bound resource; `outRed..outAlpha` are
//!   component reads of the sample.
//! - `RailRGBAMulti` `mul`, `RailRGBAAdd` `add`, `RailRGBAInvert` `1 - x`,
//!   `RailRGBAClamp` `saturate`, `RailRGBACombineAll` component gather,
//!   `RailRGBACombineAlpha` (rgb, a), `RailRGBASplit*` component reads.
//! - `GradientColorize`: `C0 + sum_i (C[i+1] - C[i]) * sat((g - T[i]) / (T[i+1] - T[i]))`
//!   over `GradTimes` (x, y, z, w).
//! - `RailParticleAgePass`: the particle's normalized age (VS `o6.w`).
//! - `RailAlphaTest`: `discard` when `Alpha_Scalar * vertexAlpha - threshold < 0`;
//!   `Alpha_out` passes the scalar through (times MaterialAlpha = 1).
//! - `SurfaceBasic[DepthBlend]`: unlit `Diffuse.rgb + Emissive.rgb *
//!   EmissiveMultiplier`, alpha `Alpha_Scalar * MaterialAlpha`, both times the
//!   vertex colour, then `alpha *= sat(depthGap / DepthBlendThreshhold)`.
//!
//! `RailUVXForm` receives a CPU-built matrix in the retail cache. Its UV
//! transform payload uses the same type (26) as the StdMat `*UVTransform`
//! parameters, so the rows are built with the renderer's existing LAYR
//! convention (scale about the centre by tiling, rotate by the Z angle, add
//! the offset).

use super::{dd_crc32, f32_at, u32_at, u64_at, ImportError};
use engine_assets::{MaterialAsset, TextureSemantic};
use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
};

/// GPU program limits. They must match `direct_model.wgsl` / `particle.wgsl`.
pub const RAIL_MAX_CODE: usize = 64;
pub const RAIL_MAX_CONSTS: usize = 64;
pub const RAIL_MAX_REGISTERS: usize = 24;

/// Texture slot `n` of a rail program is bound as this semantic, so both the
/// actor and the particle material layouts already provide the binding.
pub const RAIL_TEXTURE_SEMANTICS: [TextureSemantic; 6] = [
    TextureSemantic::Diffuse,
    TextureSemantic::AlphaMask,
    TextureSemantic::AlphaMask2,
    TextureSemantic::Emissive,
    TextureSemantic::Specular,
    TextureSemantic::Normal,
];

pub mod op {
    pub const UV: u32 = 1;
    pub const UV_TRANSFORM: u32 = 2;
    pub const TEXTURE: u32 = 3;
    pub const MULTIPLY: u32 = 4;
    pub const ADD: u32 = 5;
    pub const INVERT: u32 = 6;
    pub const SATURATE: u32 = 7;
    pub const COMBINE: u32 = 8;
    pub const COMBINE_ALPHA: u32 = 9;
    pub const GRADIENT: u32 = 10;
    pub const PARTICLE_AGE: u32 = 11;
    pub const LERP: u32 = 12;
    pub const TEAM_COLOR: u32 = 13;
}

/// Header flag: the program has a `RailAlphaTest`.
pub const RAIL_FLAG_ALPHA_TEST: u32 = 0x1;
/// Header flag: `MaterialParticle` family (particle UV channels and age).
pub const RAIL_FLAG_PARTICLE: u32 = 0x2;

const OPERAND_CONSTANT: u32 = 0x80;
const PROGRAM_MAGIC: u32 = u32::from_le_bytes(*b"RAIL");

/// Base of the normalized animation targets of rail constants:
/// `RAIL_CONSTANT_TARGET_BASE + material_slot * 64 + binding index`.
pub const RAIL_CONSTANT_TARGET_BASE: u32 = 0x5A00_0000;
/// Animated constants per material (rail_bind array in the renderer).
pub const RAIL_MAX_BINDINGS: usize = 32;

/// How an STC track writes a rail constant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RailBindingKind {
    /// Packed BGRA colour track (SDCC) -> whole float4.
    Color,
    /// Float track (SDR3) -> one lane.
    Lane(u8),
}

/// One animated graph parameter. `animation_id` is the STC id the retail
/// engine derives for it (see [`rail_animation_id`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RailBinding {
    pub animation_id: u32,
    pub constant: u16,
    pub kind: RailBindingKind,
}

/// STC animation id of a MADD graph parameter, as built by the retail engine
/// (Base98785 RVA 0x1297d10, running image): a CRC32 continued over the
/// material name, module name, parameter name, an optional component suffix
/// (`X`/`Y`/`Z`/`W`, `UOffset`..`FlipbookCurFrame`, `AlphaMultiplier`..) and,
/// when the record has one, the node's instance CRC (4 bytes LE); the result
/// has bit 31 cleared. Proven against the running game's binding tables for
/// Deathwing `Fire_Stream` (`6c84d33a`, `60bd8c14`) and `Flames` (`2466d52c`).
pub fn rail_animation_id(
    material: &str,
    module: &str,
    parameter: &str,
    component: &str,
    instance_crc: u32,
) -> u32 {
    let mut crc = 0xffff_ffff_u32;
    let mut update = |bytes: &[u8]| {
        for byte in bytes {
            crc ^= u32::from(*byte);
            for _ in 0..8 {
                crc = if crc & 1 != 0 { (crc >> 1) ^ 0xedb8_8320 } else { crc >> 1 };
            }
        }
    };
    update(material.as_bytes());
    update(module.as_bytes());
    update(parameter.as_bytes());
    update(component.as_bytes());
    if instance_crc != 0 {
        update(&instance_crc.to_le_bytes());
    }
    !crc & 0x7fff_ffff
}

/// A compiled rail graph.
///
/// `header[0]` = `{instruction count, flags, diffuse | emissive << 16, alpha}`;
/// `header[1]` = `{alpha-test value, alpha-test threshold, 0, 0}`.
/// An operand is `index | 0x80 (constant) | swizzle << 8` with swizzle 0 =
/// xyzw, 1..4 = broadcast x/y/z/w. An instruction is
/// `{op | dst << 8 | imm << 16, a | b << 16, c | d << 16, e | f << 16}`.
#[derive(Debug, Clone, PartialEq)]
pub struct RailProgram {
    pub header: [[u32; 4]; 2],
    pub code: Vec<[u32; 4]>,
    pub consts: Vec<[f32; 4]>,
    pub bindings: Vec<RailBinding>,
}

const TRAILER_BYTES: usize = 20;

impl RailProgram {
    fn append_to(&self, graph: &[u8]) -> Vec<u8> {
        let mut bytes = graph.to_vec();
        for word in self.header.iter().flatten() {
            bytes.extend_from_slice(&word.to_le_bytes());
        }
        for word in self.code.iter().flatten() {
            bytes.extend_from_slice(&word.to_le_bytes());
        }
        for value in self.consts.iter().flatten() {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        for binding in &self.bindings {
            bytes.extend_from_slice(&binding.animation_id.to_le_bytes());
            bytes.extend_from_slice(&binding.constant.to_le_bytes());
            let kind = match binding.kind {
                RailBindingKind::Color => 0xff_u16,
                RailBindingKind::Lane(lane) => u16::from(lane),
            };
            bytes.extend_from_slice(&kind.to_le_bytes());
        }
        for word in [
            self.code.len() as u32,
            self.consts.len() as u32,
            self.bindings.len() as u32,
            graph.len() as u32,
            PROGRAM_MAGIC,
        ] {
            bytes.extend_from_slice(&word.to_le_bytes());
        }
        bytes
    }

    /// The program the importer attached to a family-12 material, if any.
    pub fn from_material(material: &MaterialAsset) -> Option<Self> {
        if material.source_family != 12 {
            return None;
        }
        let bytes = crate::dxbc_material::strip_identity(&material.graph_data);
        let trailer = bytes.len().checked_sub(TRAILER_BYTES)?;
        if u32_at(bytes, trailer + 16).ok()? != PROGRAM_MAGIC {
            return None;
        }
        let code_len = u32_at(bytes, trailer).ok()? as usize;
        let const_len = u32_at(bytes, trailer + 4).ok()? as usize;
        let binding_len = u32_at(bytes, trailer + 8).ok()? as usize;
        let graph_len = u32_at(bytes, trailer + 12).ok()? as usize;
        if code_len > RAIL_MAX_CODE || const_len > RAIL_MAX_CONSTS || binding_len > 1024 {
            return None;
        }
        if graph_len + 32 + code_len * 16 + const_len * 16 + binding_len * 8 != trailer {
            return None;
        }
        let word = |offset: usize| u32_at(bytes, offset).ok();
        let mut cursor = graph_len;
        let mut header = [[0_u32; 4]; 2];
        for row in &mut header {
            for value in row.iter_mut() {
                *value = word(cursor)?;
                cursor += 4;
            }
        }
        let mut code = Vec::with_capacity(code_len);
        for _ in 0..code_len {
            let mut row = [0_u32; 4];
            for value in &mut row {
                *value = word(cursor)?;
                cursor += 4;
            }
            code.push(row);
        }
        let mut consts = Vec::with_capacity(const_len);
        for _ in 0..const_len {
            let mut row = [0_f32; 4];
            for value in &mut row {
                *value = f32_at(bytes, cursor).ok()?;
                cursor += 4;
            }
            consts.push(row);
        }
        let mut bindings = Vec::with_capacity(binding_len);
        for _ in 0..binding_len {
            let animation_id = word(cursor)?;
            let packed = word(cursor + 4)?;
            cursor += 8;
            let kind = match packed >> 16 {
                0xff => RailBindingKind::Color,
                lane @ 0..=3 => RailBindingKind::Lane(lane as u8),
                _ => return None,
            };
            bindings.push(RailBinding {
                animation_id,
                constant: (packed & 0xffff) as u16,
                kind,
            });
        }
        Some(Self {
            header,
            code,
            consts,
            bindings,
        })
    }
}

/// Graph hash -> wiring string of every rail graph in the shader cache.
#[derive(Debug, Default)]
pub struct RailShaderIndex {
    graphs: HashMap<u32, Box<str>>,
}

impl RailShaderIndex {
    pub fn parse(bytes: &[u8]) -> Result<Self, ImportError> {
        let chunk = |at: usize,
                     tag: &[u8; 4],
                     stride: usize|
         -> Result<(usize, usize, usize), ImportError> {
            if bytes.get(at..at + 4) != Some(&tag[..]) {
                return Err(ImportError::Invalid("unexpected shader cache chunk"));
            }
            let count = u32_at(bytes, at + 4)? as usize;
            let start = at + 8;
            let end = count
                .checked_mul(stride)
                .and_then(|size| start.checked_add(size))
                .ok_or(ImportError::Overflow)?;
            if end > bytes.len() {
                return Err(ImportError::Truncated);
            }
            Ok((start, count, end))
        };
        let (_, _, next) = chunk(crate::shader_cache::group_chunks(bytes)?[0], b"BSDD", 32)?;
        let (_, _, next) = chunk(next, b"CVDD", 32)?;
        let (graphs_start, graph_count, next) = chunk(next, b"CPDD", 32)?;
        let (_, _, next) = chunk(next, b"BPDD", 1)?;
        let (_, _, next) = chunk(next, b"VDDD", 1)?;
        let (strings_start, _, strings_end) = chunk(next, b"TSDD", 1)?;
        let strings = &bytes[strings_start..strings_end];
        let mut graphs = HashMap::new();
        for index in 0..graph_count {
            let record = graphs_start + index * 32;
            let offset =
                usize::try_from(u64_at(bytes, record)?).map_err(|_| ImportError::Overflow)?;
            let hash = u32_at(bytes, record + 28)?;
            let Some(tail) = strings.get(offset..) else {
                continue;
            };
            let end = tail
                .iter()
                .position(|byte| *byte == 0)
                .unwrap_or(tail.len());
            let Ok(text) = std::str::from_utf8(&tail[..end]) else {
                continue;
            };
            if text.contains('[') {
                graphs.insert(hash, Box::from(text));
            }
        }
        Ok(Self { graphs })
    }

    pub fn len(&self) -> usize {
        self.graphs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.graphs.is_empty()
    }

    pub fn wiring(&self, hash: u32) -> Option<&str> {
        self.graphs.get(&hash).map(|text| &**text)
    }
}

static INSTALLED: RwLock<Option<Arc<RailShaderIndex>>> = RwLock::new(None);

/// Make the shader-cache wiring available to [`crate::ModelImporter`]. The
/// importer has no CASC access; the renderer loads the cache once.
pub fn install_rail_shader_index(index: Arc<RailShaderIndex>) {
    if let Ok(mut slot) = INSTALLED.write() {
        *slot = Some(index);
    }
}

pub fn installed_rail_shader_index() -> Option<Arc<RailShaderIndex>> {
    INSTALLED.read().ok().and_then(|slot| slot.clone())
}

/// Result of compiling one rail material.
pub(crate) struct CompiledRail {
    pub program: RailProgram,
    /// Resource index per texture slot (see [`RAIL_TEXTURE_SEMANTICS`]).
    pub textures: Vec<usize>,
    pub depth_blend_threshold: Option<f32>,
}

impl CompiledRail {
    pub fn graph_data(&self, graph: &[u8]) -> Vec<u8> {
        self.program.append_to(graph)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Source {
    Instruction(usize),
    Constant(usize),
}

#[derive(Clone, Copy, Debug)]
struct Operand {
    source: Source,
    swizzle: u8,
}

impl Operand {
    fn with_swizzle(self, swizzle: u8) -> Self {
        // A broadcast already holds one component in all four lanes.
        if self.swizzle == 0 {
            Self { swizzle, ..self }
        } else {
            self
        }
    }
}

struct Instruction {
    op: u32,
    imm: u32,
    args: Vec<Operand>,
}

/// Value a node exposes to later nodes.
#[derive(Clone, Copy)]
enum NodeValue {
    /// Outputs are component reads of one operand.
    Value(Operand),
    /// No outputs (surface).
    None,
}

struct Node<'t> {
    module: &'t str,
    instance: &'t str,
    /// Full bracket text; its CRC32 is the M3 instance CRC.
    inner: &'t str,
    ports: Vec<(&'t str, &'t str)>,
}

/// One authored parameter of a compiled MADD root, looked up by name CRC.
/// Rail graphs leave unused port slots uninitialised, so a slot is trusted
/// only when its name CRC is the requested one and its type byte is 1.
pub(crate) fn root_parameter<'g>(
    graph: &'g [u8],
    node: usize,
    name: u32,
) -> Result<Option<&'g [u8]>, ImportError> {
    let count = u32_at(graph, node)? as usize;
    if count > 64 {
        return Err(ImportError::Invalid("too many MADD rail parameters"));
    }
    let offset = |at: usize| -> Result<usize, ImportError> {
        usize::try_from(u64_at(graph, at)?).map_err(|_| ImportError::Overflow)
    };
    let names = offset(node + 4)?;
    for slot in 0..count {
        if u32_at(graph, names + slot * 4)? != name {
            continue;
        }
        let sizes = offset(node + 12)?;
        let types = offset(node + 20)?;
        let values = offset(node + 28)?;
        let size = super::u16_at(graph, sizes + slot * 2)? as usize;
        if graph.get(types + slot) != Some(&1) {
            continue;
        }
        let start = offset(values + slot * 8)?;
        let end = start.checked_add(size).ok_or(ImportError::Overflow)?;
        return Ok(Some(
            graph
                .get(start..end)
                .ok_or(ImportError::Invalid("truncated MADD rail parameter"))?,
        ));
    }
    Ok(None)
}

const FAMILIES: [(&str, bool); 4] = [
    ("MaterialParticle", true),
    ("MaterialSimple", false),
    ("MaterialMedium", false),
    ("Material", false),
];

/// Bracketless modules without colour math (finalisation, fog, fog of war).
/// They are M3 roots too; any other bracketless module rejects the graph.
const PASS_THROUGH_MODULES: [&str; 4] = ["MaterialFinalize", "Fog", "FOW", "FogAmount"];

/// Split a wiring string into `(token, bracket text)` segments; the text after
/// the last `]` is a final segment without brackets. A token holds zero or more
/// bracketless modules followed by the bracketed module's name.
fn parse_segments(text: &str) -> Option<Vec<(&str, Option<&str>)>> {
    let mut segments = Vec::new();
    let mut cursor = 0;
    while let Some(open) = text[cursor..].find('[').map(|at| cursor + at) {
        let close = text[open..].find(']').map(|at| open + at)?;
        segments.push((&text[cursor..open], Some(&text[open + 1..close])));
        cursor = close + 1;
    }
    if segments.is_empty() {
        return None;
    }
    if cursor < text.len() {
        segments.push((&text[cursor..], None));
    }
    Some(segments)
}

fn bracket_node<'t>(module: &'t str, inner: &'t str) -> Option<Node<'t>> {
    let mut parts = inner.split(',');
    let instance = parts.next().unwrap_or("");
    let mut ports = Vec::new();
    for part in parts {
        let (port, reference) = part.split_once(':')?;
        ports.push((port, reference));
    }
    Some(Node {
        module,
        instance,
        inner,
        ports,
    })
}

/// Turn the segments into one node per M3 root. Module boundaries inside a
/// token are found with the M3 module CRCs (shortest CRC-matching prefix), so
/// no module list decides where a name ends. Returns the family flag.
fn match_nodes<'t>(
    segments: &[(&'t str, Option<&'t str>)],
    module_crcs: &[u32],
) -> Option<(Vec<Node<'t>>, bool)> {
    let mut nodes = Vec::new();
    let mut particle = None;
    for (index, (token, inner)) in segments.iter().enumerate() {
        let mut token = *token;
        if index == 0 {
            // Family prefix (not an M3 root): the longest family that leaves a
            // CRC-matching first module.
            let first = *module_crcs.first()?;
            let (length, is_particle) = FAMILIES.iter().find_map(|(family, is_particle)| {
                let rest = token.strip_prefix(family)?;
                (1..=rest.len())
                    .any(|end| rest.is_char_boundary(end) && dd_crc32(&rest[..end]) == first)
                    .then_some((family.len(), *is_particle))
            })?;
            particle = Some(is_particle);
            token = &token[length..];
        }
        while !token.is_empty() {
            let expected = *module_crcs.get(nodes.len())?;
            if inner.is_some() && dd_crc32(token) == expected {
                break;
            }
            let end = (1..=token.len()).find(|end| {
                token.is_char_boundary(*end) && dd_crc32(&token[..*end]) == expected
            })?;
            if inner.is_some() && end == token.len() {
                break;
            }
            nodes.push(Node {
                module: &token[..end],
                instance: "",
                inner: "",
                ports: Vec::new(),
            });
            token = &token[end..];
        }
        if let Some(inner) = inner {
            if token.is_empty() {
                return None;
            }
            nodes.push(bracket_node(token, inner)?);
        }
    }
    Some((nodes, particle?))
}

fn bgra_color(value: &[u8]) -> Option<[f32; 4]> {
    (value.len() == 4).then(|| {
        [
            f32::from(value[2]) / 255.0,
            f32::from(value[1]) / 255.0,
            f32::from(value[0]) / 255.0,
            f32::from(value[3]) / 255.0,
        ]
    })
}

/// UVTrans payload (type 26): U/V offset, U/V tiling, X/Y/Z angle degrees.
/// Returns `[(uOffset, vOffset, uTiling, vTiling), (zAngle degrees, 0, 0, 0)]`;
/// the shader builds the retail 2x3 matrix from these animatable values.
fn uv_transform_params(value: &[u8]) -> Result<[[f32; 4]; 2], ImportError> {
    if value.len() < 28 {
        return Err(ImportError::Invalid("truncated MADD rail UV transform"));
    }
    Ok([
        [f32_at(value, 0)?, f32_at(value, 4)?, f32_at(value, 8)?, f32_at(value, 12)?],
        [f32_at(value, 24)?, 0.0, 0.0, 0.0],
    ])
}

/// The retail RailUVXForm rows for `uv_transform_params` (the shaders repeat
/// this): `uv' = R(angle) * ((uv - 0.5) * tiling) + 0.5 - offset`. Proven on
/// the running game's constant buffers: a 180-degree Z angle gives rows
/// `(-1, 0, 1)` / `(0, -1, 1)`, and an STC VOffset of -2t gives a row
/// translation of +2t.
#[cfg(test)]
fn uv_transform_rows(params: [[f32; 4]; 2]) -> [[f32; 4]; 2] {
    let [offset_u, offset_v, tiling_u, tiling_v] = params[0];
    let (sin, cos) = params[1][0].to_radians().sin_cos();
    let a = cos * tiling_u;
    let b = -sin * tiling_v;
    let c = sin * tiling_u;
    let d = cos * tiling_v;
    [
        [a, b, 0.5 - 0.5 * (a + b) - offset_u, 0.0],
        [c, d, 0.5 - 0.5 * (c + d) - offset_v, 0.0],
    ]
}

/// Compile one MADD rail graph. Returns `Ok(None)` when the material is not a
/// rail graph known to the shader cache, or uses a module this compiler does
/// not reproduce (the caller then keeps its previous fallback).
pub(crate) fn compile_rail_material(
    index: &RailShaderIndex,
    material_name: &str,
    graph_hash: u32,
    graph: &[u8],
    instance_crcs: &[u32],
    resource_count: usize,
) -> Result<Option<CompiledRail>, ImportError> {
    let Some(text) = index.wiring(graph_hash) else {
        return Ok(None);
    };
    let Some(segments) = parse_segments(text) else {
        return Ok(None);
    };
    let roots = super::buffer_graph_roots(graph)?;
    let module_table = usize::try_from(u64_at(graph, 4)?).map_err(|_| ImportError::Overflow)?;
    let module_crcs = (0..roots.len())
        .map(|root| u32_at(graph, module_table + root * 4))
        .collect::<Result<Vec<_>, _>>()?;
    if module_crcs.is_empty() || instance_crcs.len() != module_crcs.len() {
        return Ok(None);
    }
    let Some((nodes, particle)) = match_nodes(&segments, &module_crcs) else {
        return Ok(None);
    };
    if nodes.len() != module_crcs.len() {
        return Ok(None);
    }
    for (position, node) in nodes.iter().enumerate() {
        // Instance CRC = CRC32 of the whole bracket text (0 when bracketless).
        if dd_crc32(node.module) != module_crcs[position]
            || dd_crc32(node.inner) != instance_crcs[position]
        {
            return Ok(None);
        }
    }

    let mut compiler = Compiler {
        particle,
        material_name: material_name.to_owned(),
        ..Compiler::default()
    };
    for (position, node) in nodes.iter().enumerate() {
        compiler.instance_crc = instance_crcs[position];
        let value = match compiler.node(
            graph,
            roots[position].0,
            &nodes[..position],
            node,
            resource_count,
        )? {
            Some(value) => value,
            None => return Ok(None),
        };
        compiler.values.push(value);
    }
    compiler.finish()
}

#[derive(Default)]
struct Compiler {
    particle: bool,
    material_name: String,
    /// Instance CRC of the node being compiled (animation ids).
    instance_crc: u32,
    bindings: Vec<RailBinding>,
    values: Vec<NodeValue>,
    instructions: Vec<Instruction>,
    consts: Vec<[f32; 4]>,
    textures: Vec<usize>,
    surface: Option<(Operand, Operand, Operand)>,
    depth_blend: Option<Operand>,
    alpha_test: Option<(Operand, Operand)>,
}

impl Compiler {
    fn constant(&mut self, value: [f32; 4]) -> Operand {
        self.consts.push(value);
        Operand {
            source: Source::Constant(self.consts.len() - 1),
            swizzle: 0,
        }
    }

    /// Record that `component` of `parameter` animates `constant`.
    fn bind(
        &mut self,
        module: &str,
        parameter: &str,
        component: &str,
        constant: Operand,
        kind: RailBindingKind,
    ) {
        let Source::Constant(index) = constant.source else {
            return;
        };
        self.bindings.push(RailBinding {
            animation_id: rail_animation_id(
                &self.material_name,
                module,
                parameter,
                component,
                self.instance_crc,
            ),
            constant: index as u16,
            kind,
        });
    }

    fn emit(&mut self, op: u32, imm: u32, args: Vec<Operand>) -> Operand {
        self.instructions.push(Instruction { op, imm, args });
        Operand {
            source: Source::Instruction(self.instructions.len() - 1),
            swizzle: 0,
        }
    }

    /// Resolve `<Module>_<Instance>_<Output>` against the earlier nodes.
    fn input(&self, earlier: &[Node<'_>], node: &Node<'_>, port: &str) -> Option<Operand> {
        let reference = node
            .ports
            .iter()
            .find_map(|(name, reference)| (*name == port).then_some(*reference))?;
        let (source, output) = earlier
            .iter()
            .enumerate()
            .rev()
            .filter_map(|(position, candidate)| {
                let prefix_len = candidate.module.len() + candidate.instance.len() + 2;
                let matches = reference.len() > prefix_len
                    && reference.starts_with(candidate.module)
                    && reference[candidate.module.len()..].starts_with('_')
                    && reference[candidate.module.len() + 1..].starts_with(candidate.instance)
                    && reference.as_bytes()[prefix_len - 1] == b'_';
                matches.then(|| (position, &reference[prefix_len..], prefix_len))
            })
            .max_by_key(|(_, _, prefix_len)| *prefix_len)
            .map(|(position, output, _)| (position, output))?;
        let NodeValue::Value(value) = self.values[source] else {
            return None;
        };
        let swizzle = output_swizzle(earlier[source].module, output)?;
        Some(value.with_swizzle(swizzle))
    }

    fn node(
        &mut self,
        graph: &[u8],
        root: usize,
        earlier: &[Node<'_>],
        node: &Node<'_>,
        resource_count: usize,
    ) -> Result<Option<NodeValue>, ImportError> {
        let param = |name: &str| root_parameter(graph, root, dd_crc32(name));
        let required = |compiler: &Compiler, ports: &[&str]| -> Option<Vec<Operand>> {
            ports
                .iter()
                .map(|port| compiler.input(earlier, node, port))
                .collect()
        };
        let value = match node.module {
            "RailConstantColor" => {
                let Some(color) = param("InColor")?.and_then(bgra_color) else {
                    return Ok(None);
                };
                let constant = self.constant(color);
                self.bind(node.module, "InColor", "", constant, RailBindingKind::Color);
                NodeValue::Value(constant)
            }
            "RailFloat4" => {
                let Some(value) = param("InValue")?.filter(|value| value.len() == 16) else {
                    return Ok(None);
                };
                let vector = [
                    f32_at(value, 0)?,
                    f32_at(value, 4)?,
                    f32_at(value, 8)?,
                    f32_at(value, 12)?,
                ];
                let constant = self.constant(vector);
                for (lane, component) in ["X", "Y", "Z", "W"].into_iter().enumerate() {
                    self.bind(node.module, "InValue", component, constant, RailBindingKind::Lane(lane as u8));
                }
                NodeValue::Value(constant)
            }
            "RailFloat" => {
                // BPDD: one type-0 (float) parameter `InValue`.
                let Some(value) = param("InValue")?.filter(|value| value.len() == 4) else {
                    return Ok(None);
                };
                let value = f32_at(value, 0)?;
                let constant = self.constant([value, value, value, value]);
                self.bind(node.module, "InValue", "X", constant, RailBindingKind::Lane(0));
                NodeValue::Value(constant)
            }
            "RailUVSelect" => {
                let channel = match param("UVSelection")? {
                    Some(value) => u32_at(value, 0)?,
                    None => 0,
                };
                if channel > 3 {
                    return Ok(None);
                }
                NodeValue::Value(self.emit(op::UV, channel, Vec::new()))
            }
            "RailUVXForm" => {
                let Some(uv) = required(self, &["UV"]) else {
                    return Ok(None);
                };
                let raw = match param("UVTrans")? {
                    Some(value) => uv_transform_params(value)?,
                    None => [[0.0, 0.0, 1.0, 1.0], [0.0; 4]],
                };
                let scale_offset = self.constant(raw[0]);
                let angle = self.constant(raw[1]);
                for (component, constant, lane) in [
                    ("UOffset", scale_offset, 0),
                    ("VOffset", scale_offset, 1),
                    ("UTiling", scale_offset, 2),
                    ("VTiling", scale_offset, 3),
                    ("ZAngle", angle, 0),
                ] {
                    self.bind(node.module, "UVTrans", component, constant, RailBindingKind::Lane(lane));
                }
                NodeValue::Value(self.emit(op::UV_TRANSFORM, 0, vec![uv[0], scale_offset, angle]))
            }
            "RailTex" => {
                let Some(uv) = required(self, &["UV"]) else {
                    return Ok(None);
                };
                let Some(resource) = param("Tex")? else {
                    return Ok(None);
                };
                let Ok(resource) = super::decode_buffer_texture_resource(resource) else {
                    return Ok(None);
                };
                if resource >= resource_count {
                    return Ok(None);
                }
                let slot = match self
                    .textures
                    .iter()
                    .position(|existing| *existing == resource)
                {
                    Some(slot) => slot,
                    None => {
                        if self.textures.len() == RAIL_TEXTURE_SEMANTICS.len() {
                            return Ok(None);
                        }
                        self.textures.push(resource);
                        self.textures.len() - 1
                    }
                };
                NodeValue::Value(self.emit(op::TEXTURE, slot as u32, uv))
            }
            "RailRGBAMulti" | "RailRGBAAdd" => {
                let Some(args) = required(self, &["Color", "Color2"]) else {
                    return Ok(None);
                };
                let code = if node.module == "RailRGBAMulti" {
                    op::MULTIPLY
                } else {
                    op::ADD
                };
                NodeValue::Value(self.emit(code, 0, args))
            }
            "RailRGBAInvert" | "RailRGBAClamp" => {
                let Some(args) = required(self, &["InColor"]) else {
                    return Ok(None);
                };
                let code = if node.module == "RailRGBAInvert" {
                    op::INVERT
                } else {
                    op::SATURATE
                };
                NodeValue::Value(self.emit(code, 0, args))
            }
            "RailRGBASplitAll" | "RailRGBASplitAlpha" => {
                let Some(args) = required(self, &["Color"]) else {
                    return Ok(None);
                };
                NodeValue::Value(args[0])
            }
            "RailRGBACombineAll" => {
                let Some(args) = required(self, &["Red", "Green", "Blue", "Alpha"]) else {
                    return Ok(None);
                };
                NodeValue::Value(self.emit(op::COMBINE, 0, args))
            }
            "RailRGBACombineAlpha" => {
                let Some(args) = required(self, &["RGBColor", "Alpha"]) else {
                    return Ok(None);
                };
                NodeValue::Value(self.emit(op::COMBINE_ALPHA, 0, args))
            }
            "GradientColorize" => {
                let Some(mut args) = required(
                    self,
                    &["Gradient", "GradCol0", "GradCol1", "GradCol2", "GradCol3"],
                ) else {
                    return Ok(None);
                };
                let Some(times) = param("GradTimes")?.filter(|value| value.len() == 16) else {
                    return Ok(None);
                };
                let times = [
                    f32_at(times, 0)?,
                    f32_at(times, 4)?,
                    f32_at(times, 8)?,
                    f32_at(times, 12)?,
                ];
                let times = self.constant(times);
                for (lane, component) in ["X", "Y", "Z", "W"].into_iter().enumerate() {
                    self.bind(node.module, "GradTimes", component, times, RailBindingKind::Lane(lane as u8));
                }
                args.push(times);
                NodeValue::Value(self.emit(op::GRADIENT, 0, args))
            }
            "RailParticleAgePass" => {
                if !self.particle {
                    return Ok(None);
                }
                NodeValue::Value(self.emit(op::PARTICLE_AGE, 0, Vec::new()))
            }
            "RailAlphaTest" => {
                let Some(args) = required(self, &["Alpha_Scalar", "AlphaTestThreshold"]) else {
                    return Ok(None);
                };
                if self.alpha_test.replace((args[0], args[1])).is_some() {
                    return Ok(None);
                }
                NodeValue::Value(args[0])
            }
            module if node.inner.is_empty() && PASS_THROUGH_MODULES.contains(&module) => {
                NodeValue::None
            }
            "RailRGBMulti" | "RailRGBAdd" => {
                let Some(args) = required(self, &["Color", "Color2"]) else {
                    return Ok(None);
                };
                let code = if node.module == "RailRGBMulti" { op::MULTIPLY } else { op::ADD };
                NodeValue::Value(self.emit(code, 0, args))
            }
            "RailRGBInvert" | "RailRGBClamp" => {
                let Some(args) = required(self, &["InColor"]) else {
                    return Ok(None);
                };
                let code = if node.module == "RailRGBInvert" { op::INVERT } else { op::SATURATE };
                NodeValue::Value(self.emit(code, 0, args))
            }
            "RailRGBSplitAll" => {
                let Some(args) = required(self, &["Color"]) else {
                    return Ok(None);
                };
                NodeValue::Value(args[0])
            }
            "RailLowFilterRGB" => {
                // Compiled as a pass-through of its input (group-4 PS of
                // graph 0x0197e8d3 reads the source channel directly).
                let Some(args) = required(self, &["RGBColor"]) else {
                    return Ok(None);
                };
                NodeValue::Value(args[0])
            }
            "RailRGBCombineAll" => {
                let Some(mut args) = required(self, &["Red", "Green", "Blue"]) else {
                    return Ok(None);
                };
                args.push(args[0]);
                NodeValue::Value(self.emit(op::COMBINE, 0, args))
            }
            "RailRGBLerp" | "RailRGBALerp" => {
                let Some(args) = required(self, &["Color", "Color2", "Scalar"]) else {
                    return Ok(None);
                };
                NodeValue::Value(self.emit(op::LERP, 0, args))
            }
            "RailScalarMulti" | "RailScalarAdd" => {
                let Some(args) = required(self, &["ScalarA", "ScalarB"]) else {
                    return Ok(None);
                };
                let code = if node.module == "RailScalarMulti" { op::MULTIPLY } else { op::ADD };
                NodeValue::Value(self.emit(code, 0, args))
            }
            "RailScalarLerp" => {
                let Some(args) = required(self, &["ScalarA", "ScalarB", "LerpAmount"]) else {
                    return Ok(None);
                };
                NodeValue::Value(self.emit(op::LERP, 0, args))
            }
            "RailTeamColor" => {
                // DiffuseTeamColor / EmissiveTeamColor are runtime constants
                // (BPDD type 3): the owner's team colour.
                NodeValue::Value(self.emit(op::TEAM_COLOR, 0, Vec::new()))
            }
            "SurfaceBasic" | "SurfaceBasicDepthBlend" => {
                let Some(args) =
                    required(self, &["Diffuse_Color", "Emissive_Color", "Alpha_Scalar"])
                else {
                    return Ok(None);
                };
                if self.surface.replace((args[0], args[1], args[2])).is_some() {
                    return Ok(None);
                }
                if node.module == "SurfaceBasicDepthBlend" {
                    let Some(threshold) = self.input(earlier, node, "DepthBlendThreshhold") else {
                        return Ok(None);
                    };
                    self.depth_blend = Some(threshold);
                }
                NodeValue::None
            }
            _ => return Ok(None),
        };
        Ok(Some(value))
    }

    fn constant_scalar(&self, operand: Operand) -> Option<f32> {
        let Source::Constant(index) = operand.source else {
            return None;
        };
        let value = self.consts.get(index)?;
        Some(value[usize::from(operand.swizzle.max(1) - 1)])
    }

    fn finish(self) -> Result<Option<CompiledRail>, ImportError> {
        let Some((diffuse, emissive, alpha)) = self.surface else {
            return Ok(None);
        };
        if self.instructions.len() > RAIL_MAX_CODE || self.consts.len() > RAIL_MAX_CONSTS {
            return Ok(None);
        }
        let depth_blend_threshold = match self.depth_blend {
            Some(operand) => match self.constant_scalar(operand) {
                Some(value) if value.is_finite() && value >= 0.0 => Some(value),
                _ => return Ok(None),
            },
            None => None,
        };
        let mut roots = vec![diffuse, emissive, alpha];
        if let Some((value, threshold)) = self.alpha_test {
            roots.extend([value, threshold]);
        }
        // Linear-scan register allocation over the instruction order.
        let mut last_use = vec![0_usize; self.instructions.len()];
        for (position, instruction) in self.instructions.iter().enumerate() {
            last_use[position] = last_use[position].max(position);
            for arg in &instruction.args {
                if let Source::Instruction(source) = arg.source {
                    last_use[source] = last_use[source].max(position);
                }
            }
        }
        for root in &roots {
            if let Source::Instruction(source) = root.source {
                last_use[source] = usize::MAX;
            }
        }
        let mut register_of = vec![0_u32; self.instructions.len()];
        let mut owner: Vec<Option<usize>> = vec![None; RAIL_MAX_REGISTERS];
        for position in 0..self.instructions.len() {
            for slot in owner.iter_mut() {
                if slot.is_some_and(|value| last_use[value] < position) {
                    *slot = None;
                }
            }
            let Some(register) = owner.iter().position(Option::is_none) else {
                return Ok(None);
            };
            owner[register] = Some(position);
            register_of[position] = register as u32;
        }
        let encode = |operand: Operand| -> u32 {
            let index = match operand.source {
                Source::Instruction(position) => register_of[position],
                Source::Constant(index) => index as u32 | OPERAND_CONSTANT,
            };
            index | (u32::from(operand.swizzle) << 8)
        };
        let code = self
            .instructions
            .iter()
            .enumerate()
            .map(|(position, instruction)| {
                let mut args = [0_u32; 6];
                for (slot, arg) in instruction.args.iter().enumerate().take(6) {
                    args[slot] = encode(*arg);
                }
                [
                    instruction.op | (register_of[position] << 8) | (instruction.imm << 16),
                    args[0] | (args[1] << 16),
                    args[2] | (args[3] << 16),
                    args[4] | (args[5] << 16),
                ]
            })
            .collect::<Vec<_>>();
        let mut flags = 0;
        if self.particle {
            flags |= RAIL_FLAG_PARTICLE;
        }
        let mut test = [0_u32; 4];
        if let Some((value, threshold)) = self.alpha_test {
            flags |= RAIL_FLAG_ALPHA_TEST;
            test = [encode(value), encode(threshold), 0, 0];
        }
        Ok(Some(CompiledRail {
            program: RailProgram {
                header: [
                    [
                        code.len() as u32,
                        flags,
                        encode(diffuse) | (encode(emissive) << 16),
                        encode(alpha),
                    ],
                    test,
                ],
                code,
                consts: self.consts,
                bindings: self.bindings,
            },
            textures: self.textures,
            depth_blend_threshold,
        }))
    }
}

/// Swizzle of a named module output (0 = all four lanes, 1..4 = x/y/z/w).
fn output_swizzle(module: &str, output: &str) -> Option<u8> {
    let swizzle = match (module, output) {
        ("RailConstantColor" | "RailTex", "Color" | "outColor") => 0,
        ("RailConstantColor" | "RailTex", "outRed") => 1,
        ("RailConstantColor" | "RailTex", "outGreen") => 2,
        ("RailConstantColor" | "RailTex", "outBlue") => 3,
        ("RailConstantColor" | "RailTex", "outAlpha") => 4,
        ("RailFloat4", "outRGBA" | "outRGB" | "outVector") => 0,
        ("RailFloat", "outX") => 1,
        ("RailFloat4", "outX") => 1,
        ("RailFloat4", "outY") => 2,
        ("RailFloat4", "outZ") => 3,
        ("RailFloat4", "outW") => 4,
        ("RailUVSelect", "UV") | ("RailUVXForm", "UVOut") => 0,
        ("RailRGBAMulti" | "RailRGBAAdd" | "RailRGBAInvert" | "RailRGBAClamp", "OutColor") => 0,
        ("RailRGBACombineAll", "RGBAColor" | "RGBColor") => 0,
        ("RailRGBACombineAlpha", "Color") => 0,
        ("RailRGBASplitAll", "Red") => 1,
        ("RailRGBASplitAll", "Green") => 2,
        ("RailRGBASplitAll", "Blue") => 3,
        ("RailRGBASplitAll" | "RailRGBASplitAlpha", "Alpha") => 4,
        ("RailRGBASplitAlpha", "RGBColor") => 0,
        ("GradientColorize", "outColorFull" | "outColor") => 0,
        ("GradientColorize", "outGreen") => 2,
        ("GradientColorize", "outAlpha") => 4,
        ("RailParticleAgePass", "OutAge") => 1,
        ("RailAlphaTest", "Alpha_out") => 0,
        ("RailRGBMulti" | "RailRGBAdd" | "RailRGBInvert" | "RailRGBClamp", "OutColor") => 0,
        ("RailRGBLerp" | "RailRGBALerp", "OutColor") => 0,
        ("RailRGBCombineAll", "RGBColor") => 0,
        ("RailRGBSplitAll", "Red") => 1,
        ("RailRGBSplitAll", "Green") => 2,
        ("RailRGBSplitAll", "Blue") => 3,
        ("RailLowFilterRGB", "RGBColorOut") => 0,
        ("RailScalarMulti" | "RailScalarAdd" | "RailScalarLerp", "Scalarout") => 1,
        ("RailTeamColor", "outEmisTeamColor" | "outDiffTeamColor") => 0,
        _ => return None,
    };
    Some(swizzle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_family_bracketless_modules_and_trailer_by_crc() {
        let text = "MaterialSimpleRailConstantColor[RailConstantColor]RailFresnelSetupRailUVSelect[Alpha]RailUVXForm[Alpha,UV:RailUVSelect_Alpha_UV]SurfaceBasic[,Diffuse_Color:RailConstantColor_RailConstantColor_Color]MaterialFinalizeFogFOW";
        let segments = parse_segments(text).unwrap();
        let names = [
            "RailConstantColor",
            "RailFresnelSetup",
            "RailUVSelect",
            "RailUVXForm",
            "SurfaceBasic",
            "MaterialFinalize",
            "Fog",
            "FOW",
        ];
        let crcs = names.iter().map(|name| dd_crc32(name)).collect::<Vec<_>>();
        let (nodes, particle) = match_nodes(&segments, &crcs).unwrap();
        assert!(!particle);
        assert_eq!(nodes.iter().map(|node| node.module).collect::<Vec<_>>(), names);
        assert_eq!(nodes[3].ports, vec![("UV", "RailUVSelect_Alpha_UV")]);
        assert_eq!(nodes[3].inner, "Alpha,UV:RailUVSelect_Alpha_UV");
        assert_eq!(nodes[1].inner, "");
        assert_eq!(dd_crc32("RailConstantColor"), 0x8c55_9ab7);
    }

    #[test]
    fn animation_ids_match_the_running_game() {
        assert_eq!(
            rail_animation_id("Fire_Stream", "RailConstantColor", "InColor", "", 0x1121_166e),
            0x6c84_d33a
        );
        assert_eq!(
            rail_animation_id("Fire_Stream", "RailUVXForm", "UVTrans", "VOffset", 0x3a10_7a50),
            0x60bd_8c14
        );
        assert_eq!(
            rail_animation_id("Flames", "RailConstantColor", "InColor", "", 0x500c_e0de),
            0x2466_d52c
        );
    }

    #[test]
    fn uv_transform_rotates_about_the_centre() {
        let mut payload = Vec::new();
        for value in [0.0_f32, 0.0, 1.0, 1.0, 0.0, 0.0, 180.0, 0.0] {
            payload.extend_from_slice(&value.to_le_bytes());
        }
        let rows = uv_transform_rows(uv_transform_params(&payload).unwrap());
        let apply = |row: [f32; 4], u: f32, v: f32| row[0] * u + row[1] * v + row[2];
        assert!((apply(rows[0], 0.25, 0.75) - 0.75).abs() < 1e-5);
        assert!((apply(rows[1], 0.25, 0.75) - 0.25).abs() < 1e-5);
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
