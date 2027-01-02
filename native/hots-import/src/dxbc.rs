//! Shader Model 4 (DXBC) bytecode -> WGSL translation for the retail
//! material shaders in `shadercache_dx11.bin`.
//!
//! Every pixel shader in the Base98785 cache is `ps_4_0` and uses 57 distinct
//! instructions (arithmetic, compares, bit ops, `movc`, `if/else`, `loop`,
//! `discard`, `sample[_l|_b|_d|_c_lz]`, derivatives, `sincos`). Registers are
//! typeless in DXBC, so the translation keeps every temp as `vec4<u32>` bits
//! and bitcasts to the instruction's operand type, which preserves integer
//! masks (`0xffffffff`) exactly.
//!
//! Format references: the public D3D10/11 tokenized program format
//! (`d3d10tokenizedprogramformat.h`); operand/opcode numbering below follows it.

use std::fmt::Write as _;

#[derive(Debug, Clone)]
pub struct DxbcError(pub String);

impl std::fmt::Display for DxbcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

fn err<T>(message: impl Into<String>) -> Result<T, DxbcError> {
    Err(DxbcError(message.into()))
}

/// Shader input/output signature element.
#[derive(Debug, Clone)]
pub struct SignatureElement {
    pub semantic: String,
    pub semantic_index: u32,
    pub system_value: u32,
    pub register: u32,
    pub mask: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceKind {
    Texture2D,
    TextureCube,
    Texture3D,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterpolationMode {
    Constant,
    Linear,
    LinearNoPerspective,
    LinearCentroid,
    Other,
}

/// What the generated WGSL declares, so the caller can build matching
/// pipelines and bind groups.
#[derive(Debug, Clone, Default)]
pub struct ShaderInterface {
    /// `(slot, vec4 count)`.
    pub constant_buffers: Vec<(u32, u32)>,
    /// `(slot, kind, used with a comparison sampler)`.
    pub resources: Vec<(u32, ResourceKind, bool)>,
    /// `(slot, comparison)`.
    pub samplers: Vec<(u32, bool)>,
    /// `(register, mask, interpolation)` of ordinary inputs.
    pub inputs: Vec<(u32, u8, InterpolationMode)>,
    pub position_input: Option<u32>,
    pub front_facing_input: Option<u32>,
    pub outputs: Vec<u32>,
}

/// Where the generated bindings live.
#[derive(Debug, Clone)]
pub struct BindingPlan {
    /// `(slot) -> (group, binding)` for constant buffers.
    pub constant_buffer: fn(u32) -> (u32, u32),
    pub resource: fn(u32) -> (u32, u32),
    pub sampler: fn(u32) -> (u32, u32),
    /// Emit only these output registers (others are computed and dropped).
    pub output_registers: Option<Vec<u32>>,
}

impl Default for BindingPlan {
    fn default() -> Self {
        Self {
            constant_buffer: |slot| (0, slot),
            resource: |slot| (1, slot),
            sampler: |slot| (2, slot),
            output_registers: None,
        }
    }
}

pub struct TranslatedShader {
    pub wgsl: String,
    pub interface: ShaderInterface,
    pub inputs: Vec<SignatureElement>,
    pub outputs: Vec<SignatureElement>,
}

// --- container ------------------------------------------------------------

fn u32_le(bytes: &[u8], offset: usize) -> Result<u32, DxbcError> {
    bytes
        .get(offset..offset + 4)
        .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
        .ok_or_else(|| DxbcError("truncated DXBC".into()))
}

fn chunks(dxbc: &[u8]) -> Result<Vec<([u8; 4], &[u8])>, DxbcError> {
    if dxbc.get(0..4) != Some(b"DXBC") {
        return err("not a DXBC container");
    }
    let count = u32_le(dxbc, 28)? as usize;
    let mut out = Vec::with_capacity(count);
    for index in 0..count {
        let offset = u32_le(dxbc, 32 + index * 4)? as usize;
        let tag: [u8; 4] = dxbc
            .get(offset..offset + 4)
            .ok_or_else(|| DxbcError("bad chunk".into()))?
            .try_into()
            .unwrap();
        let size = u32_le(dxbc, offset + 4)? as usize;
        let data = dxbc
            .get(offset + 8..offset + 8 + size)
            .ok_or_else(|| DxbcError("truncated chunk".into()))?;
        out.push((tag, data));
    }
    Ok(out)
}

fn signature(data: &[u8]) -> Result<Vec<SignatureElement>, DxbcError> {
    let count = u32_le(data, 0)? as usize;
    let mut out = Vec::with_capacity(count);
    for index in 0..count {
        let base = 8 + index * 24;
        let name_offset = u32_le(data, base)? as usize;
        let name_end = data[name_offset..]
            .iter()
            .position(|b| *b == 0)
            .map_or(data.len(), |p| name_offset + p);
        out.push(SignatureElement {
            semantic: String::from_utf8_lossy(&data[name_offset..name_end]).into_owned(),
            semantic_index: u32_le(data, base + 4)?,
            system_value: u32_le(data, base + 8)?,
            register: u32_le(data, base + 16)?,
            mask: data[base + 20],
        });
    }
    Ok(out)
}

// --- token stream -----------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RegisterType {
    Temp,
    Input,
    Output,
    IndexableTemp,
    Immediate32,
    Sampler,
    Resource,
    ConstantBuffer,
    ImmediateConstantBuffer,
    Null,
    Other(u32),
}

impl RegisterType {
    fn from(code: u32) -> Self {
        match code {
            0 => Self::Temp,
            1 => Self::Input,
            2 => Self::Output,
            3 => Self::IndexableTemp,
            4 => Self::Immediate32,
            6 => Self::Sampler,
            7 => Self::Resource,
            8 => Self::ConstantBuffer,
            9 => Self::ImmediateConstantBuffer,
            13 => Self::Null,
            other => Self::Other(other),
        }
    }
}

#[derive(Debug, Clone)]
enum Index {
    Immediate(u32),
    Relative(Box<Operand>, u32),
}

#[derive(Debug, Clone)]
struct Operand {
    kind: RegisterType,
    /// Component count of the operand (0, 1 or 4).
    components: u32,
    /// For sources: swizzle (4 lanes); for destinations: write mask.
    swizzle: [u8; 4],
    mask: u8,
    indices: Vec<Index>,
    immediate: [u32; 4],
    negate: bool,
    absolute: bool,
}

#[derive(Debug, Clone)]
struct Instruction {
    opcode: u32,
    saturate: bool,
    test_nonzero: bool,
    sample_offset: [i32; 3],
    operands: Vec<Operand>,
    /// Raw tokens for declarations that carry extra payload.
    extra: Vec<u32>,
}

struct Reader<'a> {
    tokens: &'a [u32],
    at: usize,
}

impl Reader<'_> {
    fn next(&mut self) -> Result<u32, DxbcError> {
        let value = *self
            .tokens
            .get(self.at)
            .ok_or_else(|| DxbcError("truncated token stream".into()))?;
        self.at += 1;
        Ok(value)
    }

    fn operand(&mut self) -> Result<Operand, DxbcError> {
        let token = self.next()?;
        let components = match token & 3 {
            0 => 0,
            1 => 1,
            2 => 4,
            _ => return err("N-component operand"),
        };
        let selection = (token >> 2) & 3;
        let mut swizzle = [0, 1, 2, 3];
        let mut mask = 0xf;
        if components == 4 {
            match selection {
                0 => mask = ((token >> 4) & 0xf) as u8,
                1 => {
                    for (lane, value) in swizzle.iter_mut().enumerate() {
                        *value = ((token >> (4 + lane * 2)) & 3) as u8;
                    }
                }
                2 => {
                    let lane = ((token >> 4) & 3) as u8;
                    swizzle = [lane; 4];
                }
                _ => return err("bad selection mode"),
            }
        }
        let kind = RegisterType::from((token >> 12) & 0xff);
        let dimension = (token >> 20) & 3;
        let representations = [(token >> 22) & 7, (token >> 25) & 7, (token >> 28) & 7];
        let mut negate = false;
        let mut absolute = false;
        if token & 0x8000_0000 != 0 {
            let extended = self.next()?;
            if extended & 0x3f == 1 {
                let modifier = (extended >> 6) & 0xff;
                negate = modifier & 1 != 0;
                absolute = modifier & 2 != 0;
            }
        }
        let mut immediate = [0_u32; 4];
        if kind == RegisterType::Immediate32 {
            for value in immediate.iter_mut().take(components.max(1) as usize) {
                *value = self.next()?;
            }
            if components == 1 {
                immediate = [immediate[0]; 4];
            }
        }
        let mut indices = Vec::new();
        for representation in representations.iter().take(dimension as usize) {
            indices.push(match representation {
                0 => Index::Immediate(self.next()?),
                1 => {
                    let low = self.next()?;
                    self.next()?;
                    Index::Immediate(low)
                }
                2 => Index::Relative(Box::new(self.operand()?), 0),
                3 => {
                    let base = self.next()?;
                    Index::Relative(Box::new(self.operand()?), base)
                }
                _ => return err("unsupported index representation"),
            });
        }
        Ok(Operand {
            kind,
            components,
            swizzle,
            mask,
            indices,
            immediate,
            negate,
            absolute,
        })
    }
}

mod opcode {
    pub const ADD: u32 = 0;
    pub const AND: u32 = 1;
    pub const BREAK: u32 = 2;
    pub const BREAKC: u32 = 3;
    pub const CONTINUE: u32 = 7;
    pub const CONTINUEC: u32 = 8;
    pub const DERIV_RTX: u32 = 11;
    pub const DERIV_RTY: u32 = 12;
    pub const DISCARD: u32 = 13;
    pub const DIV: u32 = 14;
    pub const DP2: u32 = 15;
    pub const DP3: u32 = 16;
    pub const DP4: u32 = 17;
    pub const ELSE: u32 = 18;
    pub const ENDIF: u32 = 21;
    pub const ENDLOOP: u32 = 22;
    pub const EQ: u32 = 24;
    pub const EXP: u32 = 25;
    pub const FRC: u32 = 26;
    pub const FTOI: u32 = 27;
    pub const FTOU: u32 = 28;
    pub const GE: u32 = 29;
    pub const IADD: u32 = 30;
    pub const IF: u32 = 31;
    pub const IEQ: u32 = 32;
    pub const IGE: u32 = 33;
    pub const ILT: u32 = 34;
    pub const IMAD: u32 = 35;
    pub const IMAX: u32 = 36;
    pub const IMIN: u32 = 37;
    pub const IMUL: u32 = 38;
    pub const INE: u32 = 39;
    pub const INEG: u32 = 40;
    pub const ISHL: u32 = 41;
    pub const ISHR: u32 = 42;
    pub const ITOF: u32 = 43;
    pub const LOG: u32 = 47;
    pub const LOOP: u32 = 48;
    pub const LT: u32 = 49;
    pub const MAD: u32 = 50;
    pub const MIN: u32 = 51;
    pub const MAX: u32 = 52;
    pub const CUSTOMDATA: u32 = 53;
    pub const MOV: u32 = 54;
    pub const MOVC: u32 = 55;
    pub const MUL: u32 = 56;
    pub const NE: u32 = 57;
    pub const NOP: u32 = 58;
    pub const NOT: u32 = 59;
    pub const OR: u32 = 60;
    pub const RET: u32 = 62;
    pub const RETC: u32 = 63;
    pub const ROUND_NE: u32 = 64;
    pub const ROUND_NI: u32 = 65;
    pub const ROUND_PI: u32 = 66;
    pub const ROUND_Z: u32 = 67;
    pub const RSQ: u32 = 68;
    pub const SAMPLE: u32 = 69;
    pub const SAMPLE_C: u32 = 70;
    pub const SAMPLE_C_LZ: u32 = 71;
    pub const SAMPLE_L: u32 = 72;
    pub const SAMPLE_D: u32 = 73;
    pub const SAMPLE_B: u32 = 74;
    pub const SQRT: u32 = 75;
    pub const SINCOS: u32 = 77;
    pub const UDIV: u32 = 78;
    pub const ULT: u32 = 79;
    pub const UGE: u32 = 80;
    pub const UMUL: u32 = 81;
    pub const UMAD: u32 = 82;
    pub const UMAX: u32 = 83;
    pub const UMIN: u32 = 84;
    pub const USHR: u32 = 85;
    pub const UTOF: u32 = 86;
    pub const XOR: u32 = 87;
    pub const DCL_RESOURCE: u32 = 88;
    pub const DCL_CONSTANT_BUFFER: u32 = 89;
    pub const DCL_SAMPLER: u32 = 90;
    pub const DCL_INPUT: u32 = 95;
    pub const DCL_INPUT_SGV: u32 = 96;
    pub const DCL_INPUT_SIV: u32 = 97;
    pub const DCL_INPUT_PS: u32 = 98;
    pub const DCL_INPUT_PS_SGV: u32 = 99;
    pub const DCL_INPUT_PS_SIV: u32 = 100;
    pub const DCL_OUTPUT: u32 = 101;
    pub const DCL_OUTPUT_SGV: u32 = 102;
    pub const DCL_OUTPUT_SIV: u32 = 103;
    pub const DCL_TEMPS: u32 = 104;
    pub const DCL_INDEXABLE_TEMP: u32 = 105;
    pub const DCL_GLOBAL_FLAGS: u32 = 106;
}

/// Operand count of each executable opcode (destinations first).
fn operand_count(op: u32) -> Option<usize> {
    use opcode::*;
    Some(match op {
        BREAK | CONTINUE | ELSE | ENDIF | ENDLOOP | LOOP | NOP | RET => 0,
        BREAKC | CONTINUEC | DISCARD | IF | RETC => 1,
        DERIV_RTX | DERIV_RTY | EXP | FRC | FTOI | FTOU | ITOF | LOG | MOV | NOT | INEG
        | ROUND_NE | ROUND_NI | ROUND_PI | ROUND_Z | RSQ | SQRT | UTOF => 2,
        ADD | AND | DIV | DP2 | DP3 | DP4 | EQ | GE | IADD | IEQ | IGE | ILT | IMAX | IMIN
        | INE | ISHL | ISHR | LT | MIN | MAX | MUL | NE | OR | ULT | UGE | UMAX | UMIN
        | USHR | XOR => 3,
        MAD | MOVC | IMAD | UMAD => 4,
        SINCOS => 3,
        IMUL | UMUL | UDIV => 4,
        SAMPLE => 4,
        SAMPLE_C | SAMPLE_C_LZ | SAMPLE_L | SAMPLE_B => 5,
        SAMPLE_D => 6,
        _ => return None,
    })
}

struct Program {
    stage: u32,
    instructions: Vec<Instruction>,
    temps: u32,
    indexable: Vec<(u32, u32)>,
    immediate_constants: Vec<u32>,
}

fn parse_program(code: &[u8]) -> Result<Program, DxbcError> {
    let tokens = code
        .chunks_exact(4)
        .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
        .collect::<Vec<_>>();
    if tokens.len() < 2 {
        return err("empty shader");
    }
    let stage = (tokens[0] >> 16) & 0xffff;
    let length = tokens[1] as usize;
    let tokens = &tokens[..length.min(tokens.len())];
    let mut reader = Reader { tokens, at: 2 };
    let mut program = Program {
        stage,
        instructions: Vec::new(),
        temps: 0,
        indexable: Vec::new(),
        immediate_constants: Vec::new(),
    };
    while reader.at < tokens.len() {
        let start = reader.at;
        let token = reader.next()?;
        let op = token & 0x7ff;
        if op == opcode::CUSTOMDATA {
            let class = token >> 11;
            let total = reader.next()? as usize;
            if total < 2 {
                return err("bad customdata");
            }
            let payload = tokens
                .get(reader.at..start + total)
                .ok_or_else(|| DxbcError("truncated customdata".into()))?;
            if class == 3 {
                program.immediate_constants = payload.to_vec();
            }
            reader.at = start + total;
            continue;
        }
        let length = ((token >> 24) & 0x7f) as usize;
        if length == 0 {
            return err(format!("zero-length opcode {op}"));
        }
        let end = start + length;
        let mut sample_offset = [0_i32; 3];
        let mut extended = token & 0x8000_0000 != 0;
        while extended {
            let ext = reader.next()?;
            extended = ext & 0x8000_0000 != 0;
            if ext & 0x3f == 1 {
                let field = |shift: u32| (((ext >> shift) & 0xf) as i32) << 28 >> 28;
                sample_offset = [field(9), field(13), field(17)];
            }
        }
        let saturate = token & (1 << 13) != 0;
        let test_nonzero = token & (1 << 18) != 0;
        let mut instruction = Instruction {
            opcode: op,
            saturate,
            test_nonzero,
            sample_offset,
            operands: Vec::new(),
            extra: Vec::new(),
        };
        match op {
            opcode::DCL_TEMPS => program.temps = reader.next()?,
            opcode::DCL_INDEXABLE_TEMP => {
                let register = reader.next()?;
                let count = reader.next()?;
                reader.next()?;
                program.indexable.push((register, count));
            }
            opcode::DCL_GLOBAL_FLAGS => {}
            opcode::DCL_RESOURCE
            | opcode::DCL_CONSTANT_BUFFER
            | opcode::DCL_SAMPLER
            | opcode::DCL_INPUT
            | opcode::DCL_INPUT_SGV
            | opcode::DCL_INPUT_SIV
            | opcode::DCL_INPUT_PS
            | opcode::DCL_INPUT_PS_SGV
            | opcode::DCL_INPUT_PS_SIV
            | opcode::DCL_OUTPUT
            | opcode::DCL_OUTPUT_SGV
            | opcode::DCL_OUTPUT_SIV => {
                instruction.operands.push(reader.operand()?);
                while reader.at < end {
                    instruction.extra.push(reader.next()?);
                }
                instruction.extra.insert(0, token);
                program.instructions.push(instruction);
            }
            _ => {
                if (88..=106).contains(&op) || op > 106 {
                    // other declarations (index ranges, ...): skip payload
                } else {
                    let Some(count) = operand_count(op) else {
                        return err(format!("unsupported opcode {op}"));
                    };
                    for _ in 0..count {
                        instruction.operands.push(reader.operand()?);
                    }
                    program.instructions.push(instruction);
                }
            }
        }
        reader.at = end;
    }
    Ok(program)
}

// --- WGSL emission ------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ty {
    F,
    I,
    U,
}

impl Ty {
    fn vec(self) -> &'static str {
        match self {
            Ty::F => "vec4<f32>",
            Ty::I => "vec4<i32>",
            Ty::U => "vec4<u32>",
        }
    }
}

const LANES: [char; 4] = ['x', 'y', 'z', 'w'];

struct Emitter<'p> {
    program: &'p Program,
    out: String,
    indent: usize,
    used_compare_resources: Vec<u32>,
}

impl Emitter<'_> {
    fn line(&mut self, text: &str) {
        for _ in 0..self.indent {
            self.out.push_str("    ");
        }
        self.out.push_str(text);
        self.out.push('\n');
    }

    fn index_expr(&self, index: &Index) -> Result<String, DxbcError> {
        Ok(match index {
            Index::Immediate(value) => format!("{value}"),
            Index::Relative(operand, base) => {
                let lane = operand.swizzle[0] as usize;
                let value = self.raw(operand)?;
                format!("(i32({value}.{}) + {base})", LANES[lane])
            }
        })
    }

    /// The register as `vec4<u32>` (no swizzle/modifiers).
    fn raw(&self, operand: &Operand) -> Result<String, DxbcError> {
        let first = |n: usize| -> Result<String, DxbcError> {
            match operand.indices.get(n) {
                Some(index) => self.index_expr(index),
                None => err("missing register index"),
            }
        };
        Ok(match operand.kind {
            RegisterType::Temp => format!("r{}", first(0)?),
            RegisterType::Input => format!("v{}", first(0)?),
            RegisterType::Output => format!("o{}", first(0)?),
            RegisterType::IndexableTemp => format!("x{}[{}]", first(0)?, first(1)?),
            RegisterType::ConstantBuffer => format!("cb{}.v[{}]", first(0)?, first(1)?),
            RegisterType::ImmediateConstantBuffer => format!("icb[{}]", first(0)?),
            RegisterType::Immediate32 => format!(
                "vec4<u32>({}u, {}u, {}u, {}u)",
                operand.immediate[0], operand.immediate[1], operand.immediate[2], operand.immediate[3]
            ),
            other => return err(format!("unsupported register {other:?}")),
        })
    }

    /// Source operand read as `ty` with swizzle and modifiers.
    fn src(&self, operand: &Operand, ty: Ty) -> Result<String, DxbcError> {
        let raw = self.raw(operand)?;
        let swizzle: String = operand.swizzle.iter().map(|lane| LANES[*lane as usize]).collect();
        let bits = format!("{raw}.{swizzle}");
        let mut value = match ty {
            Ty::U => bits,
            Ty::F => format!("bitcast<vec4<f32>>({bits})"),
            Ty::I => format!("bitcast<vec4<i32>>({bits})"),
        };
        if operand.absolute {
            value = format!("abs({value})");
        }
        if operand.negate {
            value = match ty {
                Ty::U => format!("(vec4<u32>(0u) - {value})"),
                _ => format!("(-{value})"),
            };
        }
        Ok(value)
    }

    /// Write `value` (a `vec4` of `ty`) to the destination honoring the mask.
    fn store(&mut self, dest: &Operand, value: &str, ty: Ty, saturate: bool) -> Result<(), DxbcError> {
        if dest.kind == RegisterType::Null {
            return Ok(());
        }
        let mut value = value.to_owned();
        if saturate && ty == Ty::F {
            value = format!("clamp({value}, vec4<f32>(0.0), vec4<f32>(1.0))");
        }
        let bits = match ty {
            Ty::U => value,
            _ => format!("bitcast<vec4<u32>>({value})"),
        };
        let raw = self.raw(dest)?;
        let mask = if dest.components == 4 { dest.mask } else { 1 };
        self.line(&format!("t = {bits};"));
        for (lane, name) in LANES.iter().enumerate() {
            if mask & (1 << lane) != 0 {
                self.line(&format!("{raw}.{name} = t.{name};"));
            }
        }
        Ok(())
    }

    fn cond(&self, operand: &Operand, nonzero: bool) -> Result<String, DxbcError> {
        let raw = self.raw(operand)?;
        let lane = LANES[operand.swizzle[0] as usize];
        Ok(format!("({raw}.{lane} {} 0u)", if nonzero { "!=" } else { "==" }))
    }

    fn texture_coords(&self, resource: u32, coordinate: &str) -> String {
        match self.resource_kind(resource) {
            ResourceKind::Texture2D => format!("{coordinate}.xy"),
            _ => format!("{coordinate}.xyz"),
        }
    }

    fn resource_kind(&self, slot: u32) -> ResourceKind {
        for instruction in &self.program.instructions {
            if instruction.opcode == opcode::DCL_RESOURCE {
                if let Some(Index::Immediate(index)) = instruction.operands[0].indices.first() {
                    if *index == slot {
                        return match (instruction.extra[0] >> 11) & 0x1f {
                            5 => ResourceKind::Texture3D,
                            6 => ResourceKind::TextureCube,
                            _ => ResourceKind::Texture2D,
                        };
                    }
                }
            }
        }
        ResourceKind::Texture2D
    }

    fn offset_arg(&self, instruction: &Instruction, resource: u32) -> String {
        let o = instruction.sample_offset;
        if o == [0, 0, 0] {
            return String::new();
        }
        match self.resource_kind(resource) {
            ResourceKind::Texture2D => format!(", vec2<i32>({}, {})", o[0], o[1]),
            ResourceKind::Texture3D => format!(", vec3<i32>({}, {}, {})", o[0], o[1], o[2]),
            ResourceKind::TextureCube => String::new(),
        }
    }

    fn instruction(&mut self, instruction: &Instruction) -> Result<(), DxbcError> {
        use opcode::*;
        let o = &instruction.operands;
        let sat = instruction.saturate;
        let unary_f = |e: &Self, f: &str| -> Result<String, DxbcError> {
            Ok(format!("{f}({})", e.src(&o[1], Ty::F)?))
        };
        match instruction.opcode {
            MOV => {
                // mov is typeless unless saturated.
                if sat {
                    let v = self.src(&o[1], Ty::F)?;
                    self.store(&o[0], &v, Ty::F, true)?;
                } else {
                    let v = if o[1].negate || o[1].absolute {
                        format!("bitcast<vec4<u32>>({})", self.src(&o[1], Ty::F)?)
                    } else {
                        self.src(&o[1], Ty::U)?
                    };
                    self.store(&o[0], &v, Ty::U, false)?;
                }
            }
            ADD | MUL | DIV | MIN | MAX => {
                let a = self.src(&o[1], Ty::F)?;
                let b = self.src(&o[2], Ty::F)?;
                let v = match instruction.opcode {
                    ADD => format!("({a} + {b})"),
                    MUL => format!("({a} * {b})"),
                    DIV => format!("({a} / {b})"),
                    MIN => format!("min({a}, {b})"),
                    _ => format!("max({a}, {b})"),
                };
                self.store(&o[0], &v, Ty::F, sat)?;
            }
            MAD => {
                let v = format!(
                    "fma({}, {}, {})",
                    self.src(&o[1], Ty::F)?,
                    self.src(&o[2], Ty::F)?,
                    self.src(&o[3], Ty::F)?
                );
                self.store(&o[0], &v, Ty::F, sat)?;
            }
            DP2 | DP3 | DP4 => {
                let (a, b) = (self.src(&o[1], Ty::F)?, self.src(&o[2], Ty::F)?);
                let v = match instruction.opcode {
                    DP2 => format!("vec4<f32>(dot(({a}).xy, ({b}).xy))"),
                    DP3 => format!("vec4<f32>(dot(({a}).xyz, ({b}).xyz))"),
                    _ => format!("vec4<f32>(dot({a}, {b}))"),
                };
                self.store(&o[0], &v, Ty::F, sat)?;
            }
            EXP | LOG | FRC | RSQ | SQRT | ROUND_NE | ROUND_NI | ROUND_PI | ROUND_Z
            | DERIV_RTX | DERIV_RTY => {
                let f = match instruction.opcode {
                    EXP => "exp2",
                    LOG => "log2",
                    FRC => "fract",
                    RSQ => "inverseSqrt",
                    SQRT => "sqrt",
                    ROUND_NE => "round",
                    ROUND_NI => "floor",
                    ROUND_PI => "ceil",
                    ROUND_Z => "trunc",
                    DERIV_RTX => "dpdx",
                    _ => "dpdy",
                };
                let v = unary_f(self, f)?;
                self.store(&o[0], &v, Ty::F, sat)?;
            }
            SINCOS => {
                let x = self.src(&o[2], Ty::F)?;
                self.store(&o[0], &format!("sin({x})"), Ty::F, sat)?;
                self.store(&o[1], &format!("cos({x})"), Ty::F, sat)?;
            }
            EQ | NE | LT | GE => {
                let (a, b) = (self.src(&o[1], Ty::F)?, self.src(&o[2], Ty::F)?);
                let op = match instruction.opcode {
                    EQ => "==",
                    NE => "!=",
                    LT => "<",
                    _ => ">=",
                };
                let v = format!("select(vec4<u32>(0u), vec4<u32>(0xffffffffu), {a} {op} {b})");
                self.store(&o[0], &v, Ty::U, false)?;
            }
            IEQ | INE | ILT | IGE | ULT | UGE => {
                let ty = if matches!(instruction.opcode, ULT | UGE) { Ty::U } else { Ty::I };
                let (a, b) = (self.src(&o[1], ty)?, self.src(&o[2], ty)?);
                let op = match instruction.opcode {
                    IEQ => "==",
                    INE => "!=",
                    ILT | ULT => "<",
                    _ => ">=",
                };
                let v = format!("select(vec4<u32>(0u), vec4<u32>(0xffffffffu), {a} {op} {b})");
                self.store(&o[0], &v, Ty::U, false)?;
            }
            AND | OR | XOR => {
                let (a, b) = (self.src(&o[1], Ty::U)?, self.src(&o[2], Ty::U)?);
                let op = match instruction.opcode {
                    AND => "&",
                    OR => "|",
                    _ => "^",
                };
                self.store(&o[0], &format!("({a} {op} {b})"), Ty::U, false)?;
            }
            NOT => {
                let a = self.src(&o[1], Ty::U)?;
                self.store(&o[0], &format!("(~{a})"), Ty::U, false)?;
            }
            IADD | IMAX | IMIN => {
                let (a, b) = (self.src(&o[1], Ty::I)?, self.src(&o[2], Ty::I)?);
                let v = match instruction.opcode {
                    IADD => format!("({a} + {b})"),
                    IMAX => format!("max({a}, {b})"),
                    _ => format!("min({a}, {b})"),
                };
                self.store(&o[0], &v, Ty::I, false)?;
            }
            UMAX | UMIN => {
                let (a, b) = (self.src(&o[1], Ty::U)?, self.src(&o[2], Ty::U)?);
                let f = if instruction.opcode == UMAX { "max" } else { "min" };
                self.store(&o[0], &format!("{f}({a}, {b})"), Ty::U, false)?;
            }
            INEG => {
                let a = self.src(&o[1], Ty::I)?;
                self.store(&o[0], &format!("(-{a})"), Ty::I, false)?;
            }
            ISHL | ISHR | USHR => {
                let a = self.src(&o[1], if instruction.opcode == ISHR { Ty::I } else { Ty::U })?;
                let b = self.src(&o[2], Ty::U)?;
                let op = if instruction.opcode == ISHL { "<<" } else { ">>" };
                let v = format!("({a} {op} ({b} & vec4<u32>(31u)))");
                let ty = if instruction.opcode == ISHR { Ty::I } else { Ty::U };
                self.store(&o[0], &v, ty, false)?;
            }
            IMUL | UMUL => {
                let ty = if instruction.opcode == IMUL { Ty::I } else { Ty::U };
                let (a, b) = (self.src(&o[2], ty)?, self.src(&o[3], ty)?);
                if o[0].kind != RegisterType::Null {
                    return err("imul high result");
                }
                self.store(&o[1], &format!("({a} * {b})"), ty, false)?;
            }
            IMAD | UMAD => {
                let ty = if instruction.opcode == IMAD { Ty::I } else { Ty::U };
                let v = format!(
                    "({} * {} + {})",
                    self.src(&o[1], ty)?,
                    self.src(&o[2], ty)?,
                    self.src(&o[3], ty)?
                );
                self.store(&o[0], &v, ty, false)?;
            }
            UDIV => {
                let (a, b) = (self.src(&o[2], Ty::U)?, self.src(&o[3], Ty::U)?);
                self.store(&o[0], &format!("({a} / {b})"), Ty::U, false)?;
                self.store(&o[1], &format!("({a} % {b})"), Ty::U, false)?;
            }
            FTOI => {
                let v = format!("vec4<i32>({})", self.src(&o[1], Ty::F)?);
                self.store(&o[0], &v, Ty::I, false)?;
            }
            FTOU => {
                let v = format!("vec4<u32>({})", self.src(&o[1], Ty::F)?);
                self.store(&o[0], &v, Ty::U, false)?;
            }
            ITOF | UTOF => {
                let ty = if instruction.opcode == ITOF { Ty::I } else { Ty::U };
                let v = format!("vec4<f32>({})", self.src(&o[1], ty)?);
                self.store(&o[0], &v, Ty::F, sat)?;
            }
            MOVC => {
                // movc tests each selected 32-bit lane of the condition.
                let c = self.src(&o[1], Ty::U)?;
                let (a, b) = (self.src(&o[2], Ty::U)?, self.src(&o[3], Ty::U)?);
                if sat {
                    let v = format!("bitcast<vec4<f32>>(select({b}, {a}, {c} != vec4<u32>(0u)))");
                    self.store(&o[0], &v, Ty::F, true)?;
                } else {
                    let v = format!("select({b}, {a}, {c} != vec4<u32>(0u))");
                    self.store(&o[0], &v, Ty::U, false)?;
                }
            }
            SAMPLE | SAMPLE_L | SAMPLE_B | SAMPLE_D | SAMPLE_C | SAMPLE_C_LZ => {
                let coordinate = self.src(&o[1], Ty::F)?;
                let resource = match o[2].indices.first() {
                    Some(Index::Immediate(slot)) => *slot,
                    _ => return err("dynamic resource index"),
                };
                let sampler = match o[3].indices.first() {
                    Some(Index::Immediate(slot)) => *slot,
                    _ => return err("dynamic sampler index"),
                };
                let uv = self.texture_coords(resource, &format!("({coordinate})"));
                let offset = self.offset_arg(instruction, resource);
                let swizzle: String = o[2].swizzle.iter().map(|lane| LANES[*lane as usize]).collect();
                let call = match instruction.opcode {
                    SAMPLE => format!("textureSample(t{resource}, s{sampler}, {uv}{offset})"),
                    SAMPLE_L => format!(
                        "textureSampleLevel(t{resource}, s{sampler}, {uv}, ({}).x{offset})",
                        self.src(&o[4], Ty::F)?
                    ),
                    SAMPLE_B => format!(
                        "textureSampleBias(t{resource}, s{sampler}, {uv}, clamp(({}).x, -16.0, 15.99){offset})",
                        self.src(&o[4], Ty::F)?
                    ),
                    SAMPLE_D => {
                        let (dx, dy) = (
                            self.texture_coords(resource, &format!("({})", self.src(&o[4], Ty::F)?)),
                            self.texture_coords(resource, &format!("({})", self.src(&o[5], Ty::F)?)),
                        );
                        format!("textureSampleGrad(t{resource}, s{sampler}, {uv}, {dx}, {dy}{offset})")
                    }
                    SAMPLE_C => {
                        if !self.used_compare_resources.contains(&resource) {
                            self.used_compare_resources.push(resource);
                        }
                        format!(
                            "vec4<f32>(textureSampleCompare(t{resource}, s{sampler}, {uv}, ({}).x{offset}))",
                            self.src(&o[4], Ty::F)?
                        )
                    }
                    _ => {
                        if !self.used_compare_resources.contains(&resource) {
                            self.used_compare_resources.push(resource);
                        }
                        format!(
                            "vec4<f32>(textureSampleCompareLevel(t{resource}, s{sampler}, {uv}, ({}).x{offset}))",
                            self.src(&o[4], Ty::F)?
                        )
                    }
                };
                let v = format!("({call}).{swizzle}");
                self.store(&o[0], &v, Ty::F, sat)?;
            }
            DISCARD => {
                let c = self.cond(&o[0], instruction.test_nonzero)?;
                self.line(&format!("if {c} {{ discard; }}"));
            }
            IF => {
                let c = self.cond(&o[0], instruction.test_nonzero)?;
                self.line(&format!("if {c} {{"));
                self.indent += 1;
            }
            ELSE => {
                self.indent = self.indent.saturating_sub(1);
                self.line("} else {");
                self.indent += 1;
            }
            ENDIF | ENDLOOP => {
                self.indent = self.indent.saturating_sub(1);
                self.line("}");
            }
            LOOP => {
                self.line("loop {");
                self.indent += 1;
            }
            BREAK => self.line("break;"),
            CONTINUE => self.line("continue;"),
            BREAKC | CONTINUEC => {
                let c = self.cond(&o[0], instruction.test_nonzero)?;
                let what = if instruction.opcode == BREAKC { "break" } else { "continue" };
                self.line(&format!("if {c} {{ {what}; }}"));
            }
            RET => self.line("return finish();"),
            RETC => {
                let c = self.cond(&o[0], instruction.test_nonzero)?;
                self.line(&format!("if {c} {{ return finish(); }}"));
            }
            NOP => {}
            other => return err(format!("unsupported instruction {other}")),
        }
        Ok(())
    }
}

/// Translate one `ps_4_0` DXBC blob to a WGSL fragment shader (`fs_main`).
pub fn translate_pixel_shader(dxbc: &[u8], plan: &BindingPlan) -> Result<TranslatedShader, DxbcError> {
    let mut code = None;
    let mut inputs = Vec::new();
    let mut outputs = Vec::new();
    for (tag, data) in chunks(dxbc)? {
        match &tag {
            b"SHDR" | b"SHEX" => code = Some(data),
            b"ISGN" => inputs = signature(data)?,
            b"OSGN" => outputs = signature(data)?,
            _ => {}
        }
    }
    let program = parse_program(code.ok_or_else(|| DxbcError("no shader code".into()))?)?;
    if program.stage != 0 {
        return err("not a pixel shader");
    }
    let mut interface = ShaderInterface::default();
    let mut emitter = Emitter {
        program: &program,
        out: String::new(),
        indent: 1,
        used_compare_resources: Vec::new(),
    };
    // Body first: it decides which textures are depth-compared.
    for instruction in program.instructions.iter().filter(|i| i.opcode < opcode::DCL_RESOURCE) {
        emitter.instruction(instruction)?;
    }
    let body = std::mem::take(&mut emitter.out);
    let compare = emitter.used_compare_resources.clone();

    let mut head = String::new();
    head.push_str("diagnostic(off, derivative_uniformity);\n\n");
    let mut input_fields = Vec::new();
    for instruction in &program.instructions {
        let operand = &instruction.operands.first();
        let Some(operand) = operand else { continue };
        let slot = match operand.indices.first() {
            Some(Index::Immediate(value)) => *value,
            _ => continue,
        };
        match instruction.opcode {
            opcode::DCL_CONSTANT_BUFFER => {
                let count = match operand.indices.get(1) {
                    Some(Index::Immediate(value)) => *value,
                    _ => 4096,
                };
                let (group, binding) = (plan.constant_buffer)(slot);
                let _ = writeln!(
                    head,
                    "struct CB{slot} {{ v: array<vec4<u32>, {count}> }}\n@group({group}) @binding({binding}) var<uniform> cb{slot}: CB{slot};"
                );
                interface.constant_buffers.push((slot, count));
            }
            opcode::DCL_RESOURCE => {
                let kind = emitter.resource_kind(slot);
                let is_compare = compare.contains(&slot);
                let ty = match (kind, is_compare) {
                    (ResourceKind::Texture2D, true) => "texture_depth_2d",
                    (ResourceKind::TextureCube, true) => "texture_depth_cube",
                    (ResourceKind::Texture2D, false) => "texture_2d<f32>",
                    (ResourceKind::TextureCube, false) => "texture_cube<f32>",
                    (ResourceKind::Texture3D, _) => "texture_3d<f32>",
                };
                let (group, binding) = (plan.resource)(slot);
                let _ = writeln!(head, "@group({group}) @binding({binding}) var t{slot}: {ty};");
                interface.resources.push((slot, kind, is_compare));
            }
            opcode::DCL_SAMPLER => {
                let comparison = (instruction.extra[0] >> 11) & 0xf == 1;
                let (group, binding) = (plan.sampler)(slot);
                let ty = if comparison { "sampler_comparison" } else { "sampler" };
                let _ = writeln!(head, "@group({group}) @binding({binding}) var s{slot}: {ty};");
                interface.samplers.push((slot, comparison));
            }
            opcode::DCL_INPUT_PS | opcode::DCL_INPUT_PS_SIV | opcode::DCL_INPUT_PS_SGV => {
                let interpolation = match (instruction.extra[0] >> 11) & 0xf {
                    1 => InterpolationMode::Constant,
                    2 => InterpolationMode::Linear,
                    3 => InterpolationMode::LinearCentroid,
                    4 => InterpolationMode::LinearNoPerspective,
                    _ => InterpolationMode::Other,
                };
                let system_value = instruction.extra.get(1).copied().unwrap_or(0);
                if instruction.opcode != opcode::DCL_INPUT_PS && system_value == 1 {
                    interface.position_input = Some(slot);
                } else if instruction.opcode != opcode::DCL_INPUT_PS && system_value == 9 {
                    interface.front_facing_input = Some(slot);
                } else if !interface.inputs.iter().any(|(register, _, _)| *register == slot) {
                    interface.inputs.push((slot, operand.mask, interpolation));
                } else if let Some(entry) = interface.inputs.iter_mut().find(|(register, _, _)| *register == slot) {
                    entry.1 |= operand.mask;
                }
            }
            opcode::DCL_OUTPUT => {
                if !interface.outputs.contains(&slot) {
                    interface.outputs.push(slot);
                }
            }
            _ => {}
        }
    }
    if !program.immediate_constants.is_empty() {
        let values = program
            .immediate_constants
            .chunks(4)
            .map(|lane| {
                let get = |i: usize| lane.get(i).copied().unwrap_or(0);
                format!("vec4<u32>({}u, {}u, {}u, {}u)", get(0), get(1), get(2), get(3))
            })
            .collect::<Vec<_>>();
        let _ = writeln!(
            head,
            "var<private> icb: array<vec4<u32>, {}> = array<vec4<u32>, {}>({});",
            values.len(),
            values.len(),
            values.join(", ")
        );
    }
    // Input struct.
    head.push_str("struct PsIn {\n");
    if let Some(slot) = interface.position_input {
        let _ = writeln!(head, "    @builtin(position) v{slot}: vec4<f32>,");
    }
    if let Some(slot) = interface.front_facing_input {
        let _ = writeln!(head, "    @builtin(front_facing) v{slot}: bool,");
    }
    for (register, _, interpolation) in &interface.inputs {
        let attribute = match interpolation {
            InterpolationMode::Constant => " @interpolate(flat)",
            InterpolationMode::LinearNoPerspective => " @interpolate(linear)",
            InterpolationMode::LinearCentroid => " @interpolate(perspective, centroid)",
            _ => "",
        };
        input_fields.push(*register);
        let _ = writeln!(head, "    @location({register}){attribute} v{register}: vec4<f32>,");
    }
    if interface.position_input.is_none() && interface.front_facing_input.is_none() && interface.inputs.is_empty() {
        head.push_str("    @builtin(position) unused_position: vec4<f32>,\n");
    }
    head.push_str("}\n");
    let emitted_outputs: Vec<u32> = match &plan.output_registers {
        Some(list) => interface.outputs.iter().copied().filter(|r| list.contains(r)).collect(),
        None => interface.outputs.clone(),
    };
    head.push_str("struct PsOut {\n");
    for register in &emitted_outputs {
        let _ = writeln!(head, "    @location({register}) o{register}: vec4<f32>,");
    }
    head.push_str("}\n");
    for register in &interface.outputs {
        let _ = writeln!(head, "var<private> o{register}: vec4<u32>;");
    }
    head.push_str("fn finish() -> PsOut {\n    var result: PsOut;\n");
    for register in &emitted_outputs {
        let _ = writeln!(head, "    result.o{register} = bitcast<vec4<f32>>(o{register});");
    }
    head.push_str("    return result;\n}\n");
    head.push_str("@fragment fn fs_main(input: PsIn) -> PsOut {\n");
    let max_input = interface
        .inputs
        .iter()
        .map(|(r, _, _)| *r)
        .chain(interface.position_input)
        .chain(interface.front_facing_input)
        .max();
    if let Some(max_input) = max_input {
        for register in 0..=max_input {
            let _ = writeln!(head, "    var v{register}: vec4<u32> = vec4<u32>(0u);");
        }
    }
    if let Some(slot) = interface.position_input {
        let _ = writeln!(head, "    v{slot} = bitcast<vec4<u32>>(input.v{slot});");
    }
    if let Some(slot) = interface.front_facing_input {
        let _ = writeln!(head, "    v{slot} = vec4<u32>(select(0u, 0xffffffffu, input.v{slot}));");
    }
    for register in &input_fields {
        let _ = writeln!(head, "    v{register} = bitcast<vec4<u32>>(input.v{register});");
    }
    for register in 0..program.temps {
        let _ = writeln!(head, "    var r{register}: vec4<u32> = vec4<u32>(0u);");
    }
    for (register, count) in &program.indexable {
        let _ = writeln!(head, "    var x{register}: array<vec4<u32>, {count}>;");
    }
    head.push_str("    var t: vec4<u32>;\n");
    let mut wgsl = head;
    wgsl.push_str(&body);
    // `ret` is the last instruction and already returns; keep a fallback.
    if !body.trim_end().ends_with("return finish();") {
        wgsl.push_str("    return finish();\n");
    }
    wgsl.push_str("}\n");
    Ok(TranslatedShader {
        wgsl,
        interface,
        inputs,
        outputs,
    })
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
