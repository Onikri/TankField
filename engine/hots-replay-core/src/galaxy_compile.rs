//! Compile Galaxy source into the instruction and function-record layout of the replay VM.
//! Unsupported language constructs are reported before the program is installed.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const CODE_LIMIT: usize = (crate::galaxy_vm::MEMORY - crate::galaxy_vm::CODE) as usize;

fn numeric_opcode(kind: u8, integer_opcode: u8) -> Option<u8> {
    match (kind, integer_opcode) {
        (b'4', opcode) => Some(opcode),
        (b'3', 0x25 | 0x2a) => Some(integer_opcode),
        (b'3', 0x2c) => Some(0x2d),
        (b'3', 0x2e) => Some(0x2f),
        _ => None,
    }
}

fn type_code(name: &str) -> Option<u8> {
    Some(match name {
        "void" => b'-',
        "bool" => b'?',
        "int" => b'4',
        "fixed" => b'3',
        "color" => b'2',
        "abilcmd" => b'a',
        "bank" => b'b',
        "camerainfo" => b'c',
        "soundlink" => b'd',
        "actorscope" => b'e',
        "unitfilter" => b'f',
        "actor" => b'i',
        "effecthistory" => b'k',
        // `ShufflerCreate` returns type byte 0x67 and `ShufflerAdvance` takes it (native descriptors in
        // galaxy-abi-98785.json, `type_bytes` "6734" / "3467").
        "shuffler" => b'g',
        "playergroup" => b'l',
        "marker" => b'm',
        "sound" => b'n',
        "order" => b'o',
        "point" => b'p',
        "region" => b'r',
        "string" => b's',
        "timer" => b't',
        "unitgroup" => b'u',
        "unitref" => b'v',
        "text" => b'x',
        "transmissionsource" => b'y',
        "bitmask" => b'z',
        "trigger" => b'T',
        "unit" => b'U',
        "revealer" => b'R',
        "doodad" => b'M',
        _ => return None,
    })
}

pub struct Program {
    pub code: Vec<u8>,
    pub functions: Vec<Function>,
    pub initial_globals: Vec<u8>,
    /// The string constants in the order the engine gives them handles before any script runs: first the
    /// registered native constants (`0xaee910`: `0x1ff6b90(value)` stored in the constant's global), then every
    /// script `const string` as its declaration compiles (a literal cell whose handle cache is filled at once, and
    /// the constant's global holding the same handle: count 2).
    pub string_constants: Vec<StringConstant>,
    /// The script's `const int` declarations by name: what `0x206c190` reads for the engine's C++ callers (the
    /// global named, `0x8306e0` -> `0x830b30`, its compile-time value at `+0x80`), e.g. the AI's
    /// `libCore_ge_CustomValueIndexes_*` lookups in `0x1d6e6f0`.
    pub int_constants: BTreeMap<String, i32>,
    symbols: Symbols,
}

/// What `0x82f2a0` resolves a variable expression against: the script's globals and integer constants.
#[derive(Default)]
struct Symbols {
    globals: BTreeMap<String, Compound>,
    integers: BTreeMap<String, i32>,
}

impl Program {
    /// `0xae7510`: the offset from `MEMORY` of the unit variable an expression names (`name[index].field`), `None`
    /// when it names no unit variable (`+0x14` = -1).
    pub fn unit_variable(&self, expression: &str) -> Option<u32> {
        let mut parts = expression.split('.');
        let (name, indices) = self.variable_part(parts.next()?);
        let Compound { base: BaseAddress::Global(offset), mut shape } = self.symbols.globals.get(name)?.clone() else {
            return None;
        };
        let mut offset = offset + Self::element(&shape, &indices);
        for part in parts {
            let Layout::Struct(layout) = shape.layout else { return None };
            let (name, indices) = self.variable_part(part);
            let field = layout.fields.get(name)?;
            offset += field.offset as u32 + Self::element(&field.shape, &indices);
            shape = field.shape.clone();
        }
        matches!(shape.layout, Layout::Scalar(b'U')).then_some(offset)
    }

    /// `0x8319b0`: the texts between brackets that are numbers or integer constants; any other text is left out.
    fn variable_part<'t>(&self, part: &'t str) -> (&'t str, Vec<i32>) {
        let (name, rest) = part.split_at(part.find('[').unwrap_or(part.len()));
        let indices = rest
            .split(['[', ']'])
            .filter(|text| !text.is_empty())
            .filter_map(|text| text.parse().ok().or_else(|| self.symbols.integers.get(text).copied()))
            .collect();
        (name, indices)
    }

    /// `0x82f060`: the element's offset, 0 for a wrong number of indices or one past its bound (signed, no lower test).
    fn element(shape: &Shape, indices: &[i32]) -> u32 {
        if indices.len() != shape.bounds.len() || indices.iter().zip(&shape.bounds).any(|(&index, &bound)| index >= i32::from(bound)) {
            return 0;
        }
        let mut stride = shape.layout.size_align().0 as u32;
        let mut offset = 0u32;
        for (&index, &bound) in indices.iter().zip(&shape.bounds).rev() {
            offset = offset.wrapping_add((index as u32).wrapping_mul(stride));
            stride *= u32::from(bound);
        }
        offset
    }
}

pub struct StringConstant {
    /// The global (offset from `MEMORY`) the constant's handle is stored in.
    pub global: u32,
    /// A script constant's literal cell (its text at this offset, the handle cache 4 bytes before).
    pub literal: Option<u32>,
    pub text: String,
}

pub struct Function {
    pub name: String,
    pub code_offset: u32,
    pub stack_bytes: u32,
    pub argument_bytes: u32,
    pub local_words: u32,
    pub handle_locals: Vec<u16>,
}

impl Function {
    pub fn record(&self, handle_offsets: u64) -> [u8; 32] {
        let mut bytes = [0; 32];
        bytes[..4].copy_from_slice(&self.local_words.to_le_bytes());
        bytes[4..8].copy_from_slice(&self.stack_bytes.to_le_bytes());
        bytes[8..12].copy_from_slice(&self.code_offset.to_le_bytes());
        bytes[12..16].copy_from_slice(&self.argument_bytes.to_le_bytes());
        bytes[16..24].copy_from_slice(&handle_offsets.to_le_bytes());
        bytes[24..32].copy_from_slice(&(self.handle_locals.len() as u64).to_le_bytes());
        bytes
    }
}

#[derive(Clone, Debug)]
pub struct CompileError {
    pub source: String,
    pub line: usize,
    pub message: String,
}

impl std::fmt::Display for CompileError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "{}:{}: {}", self.source, self.line, self.message)
    }
}

impl std::error::Error for CompileError {}

pub fn compile(
    name: &str,
    source: &str,
    mut include: impl FnMut(&str) -> Result<String, String>,
    abi: &Abi,
) -> Result<Program, CompileError> {
    let mut compiler = Compiler::new(abi, false);
    compiler.module(name, source, &mut include)?;
    compiler.link()?;
    let globals = compiler.globals.into_iter().map(|(name, Global { offset, kind, bounds })| {
        (name, Compound { base: BaseAddress::Global(offset), shape: Shape { layout: Layout::Scalar(kind), bounds } })
    });
    let integers = compiler.constants.into_iter().filter_map(|(name, constant)| match constant {
        Constant::Scalar { kind: b'4', value } => Some((name, value as i32)),
        _ => None,
    });
    compiler.program.symbols = Symbols {
        globals: globals.chain(compiler.compound_globals).collect(),
        integers: integers.collect(),
    };
    Ok(compiler.program)
}

/// Diagnostics from one link unit, including successful bodies in a failed build.
/// A report with errors cannot be installed into the VM.
pub struct CompileReport {
    pub files: Vec<String>,
    pub functions: usize,
    pub native_sites: BTreeMap<u16, usize>,
    pub errors: Vec<CompileError>,
}

pub fn diagnose(
    name: &str,
    source: &str,
    mut include: impl FnMut(&str) -> Result<String, String>,
    abi: &Abi,
) -> CompileReport {
    let mut compiler = Compiler::new(abi, true);
    if let Err(error) = compiler.module(name, source, &mut include) {
        compiler.errors.push(error);
    }
    if let Err(error) = compiler.link() {
        compiler.errors.push(error);
    }
    let mut native_sites = BTreeMap::new();
    for index in compiler.native_calls {
        *native_sites.entry(index).or_insert(0) += 1;
    }
    CompileReport {
        files: compiler.included.into_iter().collect(),
        functions: compiler.program.functions.len(),
        errors: compiler.errors,
        native_sites,
    }
}

impl<'a> Compiler<'a> {
    fn new(abi: &'a Abi, recover: bool) -> Self {
        let mut compiler = Self {
            program: Program {
                code: vec![0; 4],
                functions: Vec::new(),
                initial_globals: Vec::new(),
                string_constants: Vec::new(),
                int_constants: BTreeMap::new(),
                symbols: Symbols::default(),
            },
            symbols: BTreeMap::new(),
            included: BTreeSet::new(),
            active: BTreeSet::new(),
            calls: Vec::new(),
            natives: &abi.natives,
            constants: abi
                .integer_constants
                .iter()
                .map(|(name, &value)| {
                    (
                        name.clone(),
                        Constant::Scalar {
                            kind: b'4',
                            value: value as u32,
                        },
                    )
                })
                .chain(abi.string_constants.iter().map(|(name, value)| {
                    let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
                    (name.clone(), Constant::String(escaped))
                }))
                .collect(),
            globals: BTreeMap::new(),
            prototypes: BTreeMap::new(),
            string_globals: BTreeMap::new(),
            call_depth: 0,
            loops: Vec::new(),
            recover,
            errors: Vec::new(),
            native_calls: Vec::new(),
            structures: BTreeMap::new(),
            compound_globals: BTreeMap::new(),
            marks: Vec::new(),
            scan: None,
            inlined_temporaries: 0,
            inline_depth: 0,
            inline: BTreeMap::new(),
        };
        // `0xaee910` per registered string constant: a global of its own holding the value's handle.
        for name in &abi.string_constant_order {
            let Some(text) = abi.string_constants.get(name) else {
                continue;
            };
            let data = &mut compiler.program.initial_globals;
            let offset = data.len().next_multiple_of(4);
            data.resize(offset + 4, 0);
            compiler.program.string_constants.push(StringConstant {
                global: offset as u32,
                literal: None,
                text: text.clone(),
            });
            compiler.string_globals.insert(
                name.clone(),
                Global {
                    offset: offset as u32,
                    kind: b's',
                    bounds: Vec::new(),
                },
            );
        }
        compiler
    }

    fn link(&mut self) -> Result<(), CompileError> {
        for call in self.calls.drain(..) {
            let result = if let Some(&index) = self.symbols.get(&call.name) {
                let (result, parameters) = &self.prototypes[&call.name];
                if call.result.is_some_and(|kind| *result != kind) {
                    Some("return type differs for")
                } else if call.arguments != *parameters {
                    Some("argument types differ for")
                } else {
                    self.program.code[call.at..call.at + 2].copy_from_slice(&index.to_le_bytes());
                    None
                }
            } else {
                Some("unresolved function")
            };
            if let Some(reason) = result {
                let error = call.location.error(format!("{reason} `{}`", call.name));
                if !self.recover {
                    return Err(error);
                }
                self.errors.push(error);
            }
        }
        Ok(())
    }
}

/// The native ABI descriptor from the target build's registration table.
pub struct NativeBinding {
    pub index: u16,
    /// Return type followed by parameter types in source order.
    pub types: Vec<u8>,
}

#[derive(Default)]
pub struct Abi {
    pub natives: BTreeMap<String, NativeBinding>,
    pub integer_constants: BTreeMap<String, i32>,
    pub string_constants: BTreeMap<String, String>,
    /// The registration order of `string_constants` (`0xaee910` calls in `0xaee9d0..0xb0d700`); empty when the
    /// native index has none, and then the constants compile as literals.
    pub string_constant_order: Vec<String>,
}

#[derive(Clone)]
struct Location {
    source: String,
    line: usize,
}

impl Location {
    fn error(&self, message: impl Into<String>) -> CompileError {
        CompileError {
            source: self.source.clone(),
            line: self.line,
            message: message.into(),
        }
    }
}

#[derive(Clone)]
struct Call {
    name: String,
    at: usize,
    result: Option<u8>,
    arguments: Vec<u8>,
    location: Location,
}

struct Compiler<'a> {
    program: Program,
    symbols: BTreeMap<String, u16>,
    included: BTreeSet<String>,
    active: BTreeSet<String>,
    calls: Vec<Call>,
    natives: &'a BTreeMap<String, NativeBinding>,
    constants: BTreeMap<String, Constant>,
    globals: BTreeMap<String, Global>,
    prototypes: BTreeMap<String, (u8, Vec<u8>)>,
    /// Named string constants compiled as globals (`Program::string_constants`).
    string_globals: BTreeMap<String, Global>,
    call_depth: usize,
    loops: Vec<LoopJumps>,
    recover: bool,
    errors: Vec<CompileError>,
    native_calls: Vec<u16>,
    structures: BTreeMap<String, Arc<StructLayout>>,
    compound_globals: BTreeMap<String, Compound>,
    /// Positions to move with the code of the current function.
    marks: Vec<Mark>,
    /// The inline check of the function being compiled.
    scan: Option<InlineScan>,
    /// Temporaries the inlined bodies of the current function need.
    inlined_temporaries: u32,
    /// The deepest inlined call of the function being compiled: 0x1fe8310 raises the frame's depth (0x3b8c8d0) to
    /// the depth at the call plus the callee's record `+4` (its stack bytes, added as words: 0x1fe83c4).
    inline_depth: u32,
    /// The functions compiled so far whose record would get the inline flag, by name.
    inline: BTreeMap<String, InlineBody>,
}

/// A code position the compiler must move with the code (see `call_arguments`) or patch at the end of a function.
#[derive(Clone, Copy)]
struct Mark {
    /// The instruction's opcode byte (its `i16` operand follows).
    at: usize,
    kind: MarkKind,
}

#[derive(Clone, Copy)]
enum MarkKind {
    /// A load (`0x04`..`0x06`) of the parameter with this index, in a function that may be inlined.
    Parameter(u8),
    /// A load or store of one of this compiler's own temporaries (offset in the current frame): no local of the
    /// engine's code, so it does not block inlining and is moved to the caller's frame when inlined.
    Temporary(i16),
    /// A temporary of an inlined body, numbered in the current function; its offset is set when the function ends.
    InlinedTemporary(u32),
    /// A node the inline check rejects: a jump or a local aggregate.
    Blocking,
    /// A store to a declared local or a parameter (offset, value class 0 int / 1 bool / 2 handle). The engine's
    /// unoptimized code stores with `push 0; 0x1c..0x1e offset` (the peephole pass 0x1fed590, run after every
    /// function is compiled, folds it into `0x0a`..`0x0c`), so 0x1fea6a0 rejects it unless it stores local 0 and the
    /// next instruction loads local 0 of the same class; 0x1fe8310 drops that pair from the copy.
    LocalStore(i16, u8),
    /// A load of a declared local (offset >= 0, class as above): rejected unless it ends such a pair.
    LocalLoad(i16, u8),
}

/// What the engine's function codegen 0x1fea6a0 checks after the body to set the record's inline flag `+0x80`:
/// fewer than two local words (record `+0`), at most 0x80 argument bytes (`+0xc`), and in the instruction list no
/// jump (node kind 7), no read of a local (`0x04`..`0x06` with an offset >= 0), no parameter read twice, no indexed
/// local (`0x13`..`0x15`, `0x1c`..`0x1e`) and no local address (`0x6a`). The nodes are this function's marks.
#[derive(Default)]
struct InlineScan {
    local_words: u32,
    /// The first `0x44` / `0x45`: 0x1fe8310 copies the body up to it.
    end: Option<usize>,
}

/// An inlinable function's body as 0x1fe8310 copies it into a caller: the code before its first return, the
/// parameter reads it replaces by the argument's code, its script calls and temporaries (offsets from `code`).
struct InlineBody {
    code: Vec<u8>,
    marks: Vec<Mark>,
    calls: Vec<Call>,
    /// The callee's record `+4` (stack bytes).
    stack_bytes: u32,
}

/// One compiled call argument, before it is placed (`call_arguments`).
struct ArgumentCode {
    code: Vec<u8>,
    calls: Vec<Call>,
    marks: Vec<Mark>,
}

struct LoopJumps {
    continue_at: Option<usize>,
    continues: Vec<usize>,
    breaks: Vec<usize>,
}

#[derive(Clone, Default)]
struct Parameters {
    scalars: BTreeMap<String, Local>,
    compounds: BTreeMap<String, Compound>,
    constants: BTreeMap<String, Constant>,
}

impl Parameters {
    fn new() -> Self {
        Self::default()
    }

    fn len(&self) -> usize {
        self.scalars.len()
    }

    fn is_empty(&self) -> bool {
        self.scalars.is_empty()
    }

    fn contains_key(&self, name: &str) -> bool {
        self.scalars.contains_key(name)
    }

    fn get(&self, name: &str) -> Option<&Local> {
        self.scalars.get(name)
    }

    fn insert(&mut self, name: String, local: Local) -> Option<Local> {
        self.scalars.insert(name, local)
    }
}

#[derive(Clone)]
enum Layout {
    Scalar(u8),
    Struct(Arc<StructLayout>),
}

impl Layout {
    fn size_align(&self) -> (usize, usize) {
        match self {
            Self::Scalar(b'?') => (1, 1),
            Self::Scalar(_) => (4, 4),
            Self::Struct(layout) => (layout.size, layout.align),
        }
    }
}

#[derive(Clone)]
struct Shape {
    layout: Layout,
    bounds: Vec<u16>,
}

impl Shape {
    fn size(&self) -> Option<usize> {
        self.bounds
            .iter()
            .try_fold(self.layout.size_align().0, |size, &bound| {
                size.checked_mul(usize::from(bound))
            })
    }

    fn handles(&self, base: usize, offsets: &mut Vec<u16>) {
        let chunk = self.layout.size_align().0;
        let count = self
            .bounds
            .iter()
            .map(|&n| usize::from(n))
            .product::<usize>();
        match &self.layout {
            Layout::Scalar(kind) if kind.is_ascii_lowercase() => {
                offsets.extend((0..count).map(|i| (base + i * chunk) as u16));
            }
            Layout::Struct(layout) => {
                for index in 0..count {
                    for field in layout.fields.values() {
                        field
                            .shape
                            .handles(base + index * chunk + field.offset, offsets);
                    }
                }
            }
            _ => {}
        }
    }
}

struct StructLayout {
    fields: BTreeMap<String, StructField>,
    size: usize,
    align: usize,
}

struct StructField {
    offset: usize,
    shape: Shape,
}

#[derive(Clone, Copy)]
enum BaseAddress {
    Global(u32),
    Local(i16),
}

#[derive(Clone)]
struct Compound {
    base: BaseAddress,
    shape: Shape,
}

#[derive(Clone, Copy)]
struct Local {
    offset: i16,
    kind: u8,
    read_only: bool,
    /// A slot this compiler adds for its own code (an index or address), not a declared local.
    temporary: bool,
}

#[derive(Default)]
struct FrameSize {
    local_words: u32,
    pushes: u32,
    handle_locals: Vec<u16>,
}

impl FrameSize {
    fn allocate_local(&mut self, parser: &Parser<'_>, kind: u8) -> Result<Local, CompileError> {
        let offset = i16::try_from(self.local_words * 4)
            .map_err(|_| parser.error("locals exceed VM frame"))?;
        self.local_words += 1;
        if kind.is_ascii_lowercase() {
            self.handle_locals.push(offset as u16);
        }
        Ok(Local {
            offset,
            kind,
            read_only: false,
            temporary: false,
        })
    }
}

#[derive(Clone)]
struct Global {
    offset: u32,
    kind: u8,
    bounds: Vec<u16>,
}

enum Argument {
    Constant(u32),
    Local(Local),
    NullHandle,
    Global(Global),
    StringLiteral(u32),
}

#[derive(Clone)]
enum Constant {
    Scalar { kind: u8, value: u32 },
    String(String),
    Null(u8),
}

impl Compiler<'_> {
    fn module(
        &mut self,
        name: &str,
        source: &str,
        include: &mut impl FnMut(&str) -> Result<String, String>,
    ) -> Result<(), CompileError> {
        let mut parser = Parser::new(name, source);
        let key = name.to_ascii_lowercase();
        if self.active.len() >= 128 {
            return Err(parser.error("excessively nested Galaxy include"));
        }
        self.active.insert(key.clone());
        let result = self.module_body(&mut parser, include);
        self.active.remove(&key);
        self.included.insert(key);
        result
    }

    fn module_body(
        &mut self,
        parser: &mut Parser<'_>,
        include: &mut impl FnMut(&str) -> Result<String, String>,
    ) -> Result<(), CompileError> {
        while let Some(token) = parser.peek()? {
            if token == "include" {
                if let Err(error) = self.include(parser, include) {
                    if !self.recover {
                        return Err(error);
                    }
                    self.errors.push(error);
                }
                continue;
            }
            let start = parser.clone();
            let code = self.program.code.len();
            let calls = self.calls.len();
            let natives = self.native_calls.len();
            let declaration = if token == "const" {
                self.declare_constant(parser)
            } else if token == "struct" {
                self.declare_structure(parser)
            } else {
                self.declaration(parser)
            };
            if let Err(error) = declaration {
                if !self.recover {
                    return Err(error);
                }
                self.errors.push(error);
                self.program.code.truncate(code);
                self.calls.truncate(calls);
                self.native_calls.truncate(natives);
                self.loops.clear();
                *parser = start;
                parser.skip_declaration()?;
            }
        }
        Ok(())
    }

    fn include(
        &mut self,
        parser: &mut Parser<'_>,
        load: &mut impl FnMut(&str) -> Result<String, String>,
    ) -> Result<(), CompileError> {
        let location = parser.location();
        parser.take()?;
        let path = parser
            .take()?
            .strip_prefix('"')
            .and_then(|path| path.strip_suffix('"'))
            .filter(|path| !path.is_empty())
            .ok_or_else(|| location.error("expected a quoted include path"))?;
        let mut path = path.replace('\\', "/");
        if !path.to_ascii_lowercase().ends_with(".galaxy") {
            path.push_str(".galaxy");
        }
        let key = path.to_ascii_lowercase();
        if !self.included.contains(&key) && !self.active.contains(&key) {
            let contents = load(&path)
                .map_err(|error| location.error(format!("include `{path}`: {error}")))?;
            self.module(&path, &contents, load)?;
        }
        Ok(())
    }

    fn declare_constant(&mut self, parser: &mut Parser<'_>) -> Result<(), CompileError> {
        parser.expect("const")?;
        let name = parser.take()?;
        let kind = type_code(name)
            .filter(|kind| *kind != b'-')
            .ok_or_else(|| parser.error(format!("unsupported constant type `{name}`")))?;
        let name = parser.identifier()?;
        parser.expect("=")?;
        let value = self.constant_value(parser, kind, 0, 0)?;
        parser.expect(";")?;
        if self.constants.contains_key(name) {
            return Err(parser.error(format!("duplicate constant `{name}`")));
        }
        if let Constant::String(text) = &value {
            let Argument::StringLiteral(literal) = self.string_literal(parser, text)? else {
                unreachable!("string literals compile to cells")
            };
            let global = self.string_global(parser)?;
            let data = &self.program.initial_globals[literal as usize..];
            let end = data.iter().position(|&byte| byte == 0).unwrap_or(data.len());
            let text = String::from_utf8_lossy(&data[..end]).into_owned();
            self.program.string_constants.push(StringConstant {
                global: global.offset,
                literal: Some(literal),
                text,
            });
            self.string_globals.insert(name.into(), global);
        }
        if let Constant::Scalar { kind: b'4', value } = value {
            self.program.int_constants.insert(name.into(), value as i32);
        }
        self.constants.insert(name.into(), value);
        Ok(())
    }

    /// A four-byte global for a string constant's handle.
    fn string_global(&mut self, parser: &Parser<'_>) -> Result<Global, CompileError> {
        let data = &mut self.program.initial_globals;
        let offset = data.len().next_multiple_of(4);
        let limit = (crate::galaxy_vm::STACK - crate::galaxy_vm::MEMORY) as usize;
        if offset + 4 > limit {
            return Err(parser.error("global storage exceeds VM capacity"));
        }
        data.resize(offset + 4, 0);
        Ok(Global {
            offset: offset as u32,
            kind: b's',
            bounds: Vec::new(),
        })
    }

    fn constant_value(
        &self,
        parser: &mut Parser<'_>,
        kind: u8,
        minimum: u8,
        depth: usize,
    ) -> Result<Constant, CompileError> {
        self.constant_in_scope(parser, kind, minimum, depth, None)
    }

    fn constant_in_scope(
        &self,
        parser: &mut Parser<'_>,
        kind: u8,
        minimum: u8,
        depth: usize,
        locals: Option<&Parameters>,
    ) -> Result<Constant, CompileError> {
        if depth >= 128 {
            return Err(parser.error("constant nesting limit exceeded"));
        }
        let token = parser
            .peek()?
            .ok_or_else(|| parser.error("expected a constant expression"))?;
        let mut left = if token == "(" {
            parser.take()?;
            let value = self.constant_in_scope(parser, kind, 0, depth + 1, locals)?;
            parser.expect(")")?;
            value
        } else if let Some(value) = locals
            .and_then(|scope| scope.constants.get(token))
            .or_else(|| self.constants.get(token))
        {
            parser.take()?;
            match value {
                Constant::Scalar { kind: actual, .. } if kind == *actual => value.clone(),
                Constant::String(value) if kind == b's' => Constant::String(value.clone()),
                Constant::Null(actual) if kind == *actual => Constant::Null(kind),
                _ => return Err(parser.error(format!("constant `{token}` has a different type"))),
            }
        } else if token == "null" && (kind.is_ascii_lowercase() || matches!(kind, b'T' | b'U')) {
            parser.take()?;
            Constant::Null(kind)
        } else if kind == b's' {
            parser.take()?;
            let text = token
                .strip_prefix('"')
                .and_then(|token| token.strip_suffix('"'))
                .ok_or_else(|| parser.error("expected a string literal"))?;
            Constant::String(text.into())
        } else {
            Constant::Scalar {
                kind,
                value: parser.native_literal(kind)?,
            }
        };
        while let Some((precedence, opcode)) = parser.binary_operator()? {
            if precedence < minimum {
                break;
            }
            if !matches!(kind, b'3' | b'4') || numeric_opcode(kind, opcode).is_none() {
                return Err(parser.error("operator is unavailable for this constant type"));
            }
            parser.take()?;
            let right = self.constant_in_scope(parser, kind, precedence + 1, depth + 1, locals)?;
            let (Constant::Scalar { value: a, .. }, Constant::Scalar { value: b, .. }) =
                (&left, right)
            else {
                return Err(parser.error("operator requires integer constants"));
            };
            let value = match opcode {
                0x25 => a.wrapping_add(b),
                0x2a => a.wrapping_sub(b),
                0x2c if kind == b'3' => crate::engine_math::mul(*a as i32, b as i32) as u32,
                0x2c => a.wrapping_mul(b),
                0x2e if kind == b'3' => {
                    let result = (i64::from(*a as i32) << 12)
                        .checked_div(i64::from(b as i32))
                        .and_then(|value| i32::try_from(value).ok())
                        .ok_or_else(|| parser.error("invalid fixed constant division"))?;
                    result as u32
                }
                0x2e => (*a as i32)
                    .checked_div(b as i32)
                    .ok_or_else(|| parser.error("invalid integer constant division"))?
                    as u32,
                0x30 => {
                    if (b as i32).wrapping_abs() <= 1 {
                        0
                    } else {
                        (*a as i32 % b as i32) as u32
                    }
                }
                0x31 => a.wrapping_shl(b),
                0x32 => (*a as i32).wrapping_shr(b) as u32,
                0x33 => a & b,
                0x34 => a | b,
                0x35 => a ^ b,
                _ => unreachable!("binary_operator only returns integer operations"),
            };
            left = Constant::Scalar { kind, value };
        }
        Ok(left)
    }

    fn declaration(&mut self, parser: &mut Parser<'_>) -> Result<(), CompileError> {
        let start = parser.take()?;
        let layout = self.layout(start, parser)?;
        let bounds = self.bounds(parser)?;
        let name = parser.identifier()?;
        let Layout::Scalar(kind) = layout else {
            parser.expect(";")?;
            if self.compound_globals.contains_key(name) || self.globals.contains_key(name) {
                return Err(parser.error(format!("duplicate global `{name}`")));
            }
            let shape = Shape { layout, bounds };
            let (_, align) = shape.layout.size_align();
            let data = &mut self.program.initial_globals;
            let offset = data.len().next_multiple_of(align);
            let end = offset
                .checked_add(shape.size().unwrap_or(usize::MAX))
                .filter(|&end| end <= (crate::galaxy_vm::STACK - crate::galaxy_vm::MEMORY) as usize)
                .ok_or_else(|| parser.error("global structure exceeds VM capacity"))?;
            data.resize(end, 0);
            self.compound_globals.insert(
                name.into(),
                Compound {
                    base: BaseAddress::Global(offset as u32),
                    shape,
                },
            );
            return Ok(());
        };
        if parser.peek()? != Some("(") {
            return self.global(parser, name, kind, bounds);
        }
        if !bounds.is_empty() {
            return Err(parser.error("array return types are unsupported"));
        }
        self.function(parser, name, kind)
    }

    fn layout(&self, name: &str, parser: &Parser<'_>) -> Result<Layout, CompileError> {
        type_code(name)
            .map(Layout::Scalar)
            .or_else(|| self.structures.get(name).cloned().map(Layout::Struct))
            .ok_or_else(|| parser.error(format!("unsupported declaration starting with `{name}`")))
    }

    fn bounds(&self, parser: &mut Parser<'_>) -> Result<Vec<u16>, CompileError> {
        self.bounds_in_scope(parser, None)
    }

    fn bounds_in_scope(
        &self,
        parser: &mut Parser<'_>,
        locals: Option<&Parameters>,
    ) -> Result<Vec<u16>, CompileError> {
        let mut bounds = Vec::new();
        while parser.peek()? == Some("[") {
            parser.take()?;
            let Constant::Scalar { value, .. } =
                self.constant_in_scope(parser, b'4', 0, 0, locals)?
            else {
                return Err(parser.error("array bound must be an integer"));
            };
            let bound = u16::try_from(value)
                .ok()
                .filter(|bound| *bound > 0)
                .ok_or_else(|| parser.error("array bound must be in 1..65535"))?;
            parser.expect("]")?;
            bounds.push(bound);
        }
        Ok(bounds)
    }

    fn declare_structure(&mut self, parser: &mut Parser<'_>) -> Result<(), CompileError> {
        parser.expect("struct")?;
        let name = parser.identifier()?;
        parser.expect("{")?;
        let mut fields = BTreeMap::new();
        let (mut size, mut align) = (0usize, 1usize);
        while parser.peek()? != Some("}") {
            let type_name = parser.identifier()?;
            let layout = self.layout(type_name, parser)?;
            if matches!(layout, Layout::Scalar(b'-')) {
                return Err(parser.error("void structure field"));
            }
            let bounds = self.bounds(parser)?;
            let field = parser.identifier()?;
            parser.expect(";")?;
            let (_, field_align) = layout.size_align();
            align = align.max(field_align);
            let offset = size.next_multiple_of(field_align);
            let shape = Shape { layout, bounds };
            size = offset
                .checked_add(shape.size().unwrap_or(usize::MAX))
                .filter(|&size| {
                    size <= (crate::galaxy_vm::STACK - crate::galaxy_vm::MEMORY) as usize
                })
                .ok_or_else(|| parser.error("structure exceeds VM capacity"))?;
            if fields
                .insert(field.into(), StructField { offset, shape })
                .is_some()
            {
                return Err(parser.error(format!("duplicate field `{field}` in `{name}`")));
            }
        }
        parser.expect("}")?;
        parser.expect(";")?;
        if self.structures.contains_key(name) {
            return Err(parser.error(format!("duplicate structure `{name}`")));
        }
        self.structures.insert(
            name.into(),
            Arc::new(StructLayout {
                fields,
                size: size.next_multiple_of(align),
                align,
            }),
        );
        Ok(())
    }

    fn global(
        &mut self,
        parser: &mut Parser<'_>,
        name: &str,
        kind: u8,
        bounds: Vec<u16>,
    ) -> Result<(), CompileError> {
        if kind == b'-' || self.globals.contains_key(name) || self.constants.contains_key(name) {
            return Err(parser.error(format!("invalid or duplicate global `{name}`")));
        }
        let value = if parser.peek()? == Some("=") {
            if !bounds.is_empty() {
                return Err(parser.error("array initializers are unsupported"));
            }
            parser.take()?;
            match self.constant_value(parser, kind, 0, 0)? {
                Constant::Scalar { value, .. } => value,
                Constant::Null(_) => 0,
                Constant::String(_) => {
                    return Err(parser.error("global string initializers need VM handle allocation"))
                }
            }
        } else {
            0
        };
        parser.expect(";")?;
        let width = if kind == b'?' { 1 } else { 4 };
        let size = bounds
            .iter()
            .try_fold(width, |length: usize, &bound| {
                length.checked_mul(usize::from(bound))
            })
            .ok_or_else(|| parser.error("array exceeds VM capacity"))?;
        let data = &mut self.program.initial_globals;
        let offset = data.len().next_multiple_of(width);
        let limit = (crate::galaxy_vm::STACK - crate::galaxy_vm::MEMORY) as usize;
        if size > limit - offset {
            return Err(parser.error("global storage exceeds VM capacity"));
        }
        data.resize(offset + size, 0);
        data[offset..offset + width].copy_from_slice(&value.to_le_bytes()[..width]);
        self.globals.insert(
            name.into(),
            Global {
                offset: offset as u32,
                kind,
                bounds,
            },
        );
        Ok(())
    }

    fn function(
        &mut self,
        parser: &mut Parser<'_>,
        name: &str,
        result: u8,
    ) -> Result<(), CompileError> {
        parser.expect("(")?;
        let mut parameters = Parameters::new();
        let mut signature = Vec::new();
        while parser.peek()? != Some(")") {
            if parameters.len() == 16 {
                return Err(parser.error("a function cannot have more than 16 parameters"));
            }
            if !parameters.is_empty() {
                parser.expect(",")?;
            }
            let kind = parser.take()?;
            let kind = type_code(kind)
                .filter(|kind| *kind != b'-')
                .ok_or_else(|| parser.error(format!("unsupported parameter type `{kind}`")))?;
            let parameter = parser.identifier()?;
            // VM entry pushes the declared arguments in reverse above the caller frame.
            let offset = -12 - 4 * parameters.len() as i16;
            if parameters
                .insert(
                    parameter.into(),
                    Local {
                        offset,
                        kind,
                        read_only: false,
                        temporary: false,
                    },
                )
                .is_some()
            {
                return Err(parser.error(format!("duplicate parameter `{parameter}`")));
            }
            signature.push(kind);
        }
        parser.expect(")")?;
        let prototype = (result, signature);
        let previous = self
            .prototypes
            .entry(name.into())
            .or_insert_with(|| prototype.clone());
        if *previous != prototype {
            return Err(parser.error(format!("conflicting signatures for `{name}`")));
        }
        if parser.peek()? == Some(";") {
            parser.take()?;
            return Ok(());
        }
        let index = u16::try_from(self.program.functions.len())
            .ok()
            .filter(|index| *index < 0x8000)
            .ok_or_else(|| parser.error("too many script functions"))?;
        if self.symbols.contains_key(name) {
            return Err(parser.error(format!("duplicate function `{name}`")));
        }
        let start = self.program.code.len();
        let calls_start = self.calls.len();
        let mut frame = FrameSize::default();
        let argument_bytes = parameters.len() as u32 * 4;
        self.marks.clear();
        self.inlined_temporaries = 0;
        self.inline_depth = 0;
        self.scan = Some(InlineScan::default());
        let returned = self.block(parser, result, &mut parameters, &mut frame, 0);
        let mut scan = self.scan.take().expect("inline scan of the function");
        let returned = returned?;
        if !returned {
            if result != b'-' {
                return Err(parser.error(format!("missing return value in `{name}`")));
            }
            scan.end.get_or_insert(self.program.code.len());
            self.program.code.push(0x44);
        }
        // The inlined bodies' temporaries go after this function's own locals.
        let base = frame.local_words;
        frame.local_words += self.inlined_temporaries;
        for mark in &mut self.marks {
            if let MarkKind::InlinedTemporary(number) = mark.kind {
                let offset = i16::try_from((base + number) * 4)
                    .map_err(|_| parser.error("locals exceed VM frame"))?;
                self.program.code[mark.at + 1..mark.at + 3].copy_from_slice(&offset.to_le_bytes());
                mark.kind = MarkKind::Temporary(offset);
            }
        }
        let mut reads = [0u8; 16];
        let mut blocked = false;
        let mut pair_loads = BTreeSet::new();
        for mark in &self.marks {
            match mark.kind {
                MarkKind::Blocking => blocked = true,
                MarkKind::Parameter(index) => {
                    reads[usize::from(index)] += 1;
                    blocked |= reads[usize::from(index)] > 1;
                }
                MarkKind::LocalStore(offset, class) => {
                    let paired = offset == 0
                        && self.marks.iter().any(|load| {
                            load.at == mark.at + 3 && matches!(load.kind, MarkKind::LocalLoad(0, c) if c == class)
                        });
                    if paired {
                        pair_loads.insert(mark.at + 3);
                    } else {
                        blocked = true;
                    }
                }
                _ => {}
            }
        }
        blocked |= self
            .marks
            .iter()
            .any(|mark| matches!(mark.kind, MarkKind::LocalLoad(..)) && !pair_loads.contains(&mark.at));
        // DEBT: the engine's frame depth is the deepest evaluation stack of the unoptimized code (0x3b8c8d0, raised
        // to `depth + 1` at every push: 0x1fe69a0, 0x1fe7840, 0x1fe8730, ...); `frame.pushes` counts every push of
        // the function instead (an over-estimate; the VM only checks it against the stack at a call, 0x1ffa5b0).
        let stack_bytes = 8 + (frame.local_words + frame.pushes.max(self.inline_depth)) * 4;
        if !blocked && scan.local_words < 2 && argument_bytes <= 0x80 {
            let end = scan.end.expect("a compiled body ends in a return");
            let calls = self.calls[calls_start..]
                .iter()
                .filter(|call| call.at < end)
                .map(|call| Call { at: call.at - start, ..call.clone() })
                .collect();
            let marks = self
                .marks
                .iter()
                .filter(|mark| mark.at < end)
                .map(|mark| Mark { at: mark.at - start, ..*mark })
                .collect();
            self.inline.insert(
                name.into(),
                InlineBody {
                    code: self.program.code[start..end].to_vec(),
                    marks,
                    calls,
                    stack_bytes,
                },
            );
        }
        self.marks.clear();
        if self.program.code.len() > CODE_LIMIT || stack_bytes >= 0x4000 {
            return Err(parser.error(format!(
                "compiled function `{name}` exceeds VM capacity ({} code bytes, {stack_bytes} stack bytes)",
                self.program.code.len()
            )));
        }
        self.symbols.insert(name.into(), index);
        self.program.functions.push(Function {
            name: name.into(),
            code_offset: start as u32,
            stack_bytes,
            argument_bytes,
            local_words: frame.local_words,
            handle_locals: frame.handle_locals,
        });
        Ok(())
    }

    fn block(
        &mut self,
        parser: &mut Parser<'_>,
        result: u8,
        locals: &mut Parameters,
        frame: &mut FrameSize,
        depth: usize,
    ) -> Result<bool, CompileError> {
        if depth >= 128 {
            return Err(parser.error("statement nesting limit exceeded"));
        }
        parser.expect("{")?;
        let mut returned = false;
        while parser.peek()? != Some("}") {
            let token = parser
                .peek()?
                .ok_or_else(|| parser.error("expected a statement"))?;
            if token == "for" {
                self.for_loop(parser, result, locals, frame, depth)?;
                continue;
            }
            if token == "while" {
                self.while_loop(parser, result, locals, frame, depth)?;
                continue;
            }
            if token == "do" {
                self.do_while_loop(parser, result, locals, frame, depth)?;
                continue;
            }
            if matches!(token, "break" | "continue") {
                parser.take()?;
                parser.expect(";")?;
                let jump = self.branch(0x47);
                let active = self
                    .loops
                    .last_mut()
                    .ok_or_else(|| parser.error(format!("`{token}` outside a loop")))?;
                if token == "break" {
                    active.breaks.push(jump);
                } else if let Some(target) = active.continue_at {
                    self.patch_branch(parser, jump, target)?;
                } else {
                    active.continues.push(jump);
                }
                continue;
            }
            if token == "if" {
                returned |= self.if_statement(parser, result, locals, frame, depth)?;
                continue;
            }
            if token == "return" {
                parser.take()?;
                match result {
                    b'4' => self.expression(parser, 0, &mut frame.pushes, 0, locals)?,
                    b'?' => self.boolean_expression(parser, &mut frame.pushes, locals)?,
                    b'-' => {}
                    kind => self.typed_value(parser, kind, &mut frame.pushes, locals)?,
                }
                parser.expect(";")?;
                if let Some(scan) = &mut self.scan {
                    scan.end.get_or_insert(self.program.code.len());
                }
                self.program
                    .code
                    .push(if result == b'-' { 0x44 } else { 0x45 });
                returned = true;
                continue;
            }
            if token == "const"
                || type_code(token).is_some_and(|kind| kind != b'-')
                || self.structures.contains_key(token)
            {
                let read_only = token == "const";
                let type_name = if read_only {
                    parser.take()?;
                    parser.take()?
                } else {
                    parser.take()?
                };
                let layout = self.layout(type_name, parser)?;
                let bounds = self.bounds_in_scope(parser, Some(locals))?;
                let name = parser.identifier()?;
                if locals.contains_key(name) || locals.compounds.contains_key(name) {
                    return Err(parser.error(format!("duplicate local `{name}`")));
                }
                if !bounds.is_empty() || matches!(layout, Layout::Struct(_)) {
                    if read_only {
                        return Err(parser.error("constant aggregates are unsupported"));
                    }
                    let shape = Shape { layout, bounds };
                    let offset = frame.local_words as usize * 4;
                    let size = shape
                        .size()
                        .filter(|&size| size < 0x3ff0usize.saturating_sub(offset))
                        .ok_or_else(|| parser.error("local aggregate exceeds VM frame"))?;
                    shape.handles(offset, &mut frame.handle_locals);
                    frame.local_words += size.div_ceil(4) as u32;
                    if let Some(scan) = &mut self.scan {
                        scan.local_words += size.div_ceil(4) as u32;
                    }
                    locals.compounds.insert(
                        name.into(),
                        Compound {
                            base: BaseAddress::Local(offset as i16),
                            shape,
                        },
                    );
                    parser.expect(";")?;
                    continue;
                }
                let Layout::Scalar(kind) = layout else {
                    unreachable!("struct allocated above")
                };
                let mut local = frame.allocate_local(parser, kind)?;
                local.read_only = read_only;
                if let Some(scan) = &mut self.scan {
                    scan.local_words += 1;
                }
                if read_only || parser.peek()? == Some("=") {
                    parser.expect("=")?;
                    if read_only {
                        let mut probe = parser.clone();
                        let value = self.constant_in_scope(&mut probe, kind, 0, 0, Some(locals))?;
                        locals.constants.insert(name.into(), value);
                    }
                    self.typed_value(parser, kind, &mut frame.pushes, locals)?;
                    self.store_local(local);
                }
                locals.insert(name.into(), local);
            } else if locals.contains_key(token) {
                self.local_assignment(parser, locals, frame)?;
            } else if self.compound(token, locals).is_some() {
                let kind = self.compound_address(parser, locals, Some(&mut frame.pushes))?;
                let mut address = frame.allocate_local(parser, b'4')?;
                address.temporary = true;
                self.store_local(address);
                let operation = self.assignment_operator(parser, kind)?;
                if operation.is_some() {
                    self.emit_argument(Argument::Local(address), &mut frame.pushes);
                    self.load_unified(kind);
                }
                self.typed_value(parser, kind, &mut frame.pushes, locals)?;
                if let Some(opcode) = operation {
                    self.program.code.push(opcode);
                }
                self.emit_argument(Argument::Local(address), &mut frame.pushes);
                let store = match kind {
                    b'?' => 0x23,
                    b'a'..=b'z' => 0x24,
                    _ => 0x22,
                };
                self.program.code.extend([store, 0]);
            } else if let Some(global) = self.globals.get(token).cloned() {
                parser.take()?;
                let index_local = if global.bounds.is_empty() {
                    None
                } else {
                    let mut local = frame.allocate_local(parser, b'4')?;
                    local.temporary = true;
                    self.array_offset(parser, &global, &mut frame.pushes, 0, locals)?;
                    self.store_local(local);
                    Some(local)
                };
                let operation = self.assignment_operator(parser, global.kind)?;
                if operation.is_some() {
                    if let Some(local) = index_local {
                        self.emit_argument(Argument::Local(local), &mut frame.pushes);
                        let load = match global.kind {
                            b'?' => 0x17,
                            b'a'..=b'z' => 0x18,
                            _ => 0x16,
                        };
                        self.global_instruction(load, global.clone());
                    } else {
                        self.emit_argument(Argument::Global(global.clone()), &mut frame.pushes);
                    }
                }
                self.typed_value(parser, global.kind, &mut frame.pushes, locals)?;
                if let Some(opcode) = operation {
                    self.program.code.push(opcode);
                }
                let opcode = match (global.kind, index_local) {
                    (b'?', None) => 0x0e,
                    (b'?', Some(_)) => 0x20,
                    (b'a'..=b'z', None) => 0x0f,
                    (b'a'..=b'z', Some(_)) => 0x21,
                    (_, None) => 0x0d,
                    (_, Some(_)) => 0x1f,
                };
                if let Some(local) = index_local {
                    self.emit_argument(Argument::Local(local), &mut frame.pushes);
                }
                self.global_instruction(opcode, global);
            } else {
                self.call(parser, None, &mut frame.pushes, locals)?;
            }
            parser.expect(";")?;
        }
        parser.expect("}")?;
        Ok(returned)
    }

    fn if_statement(
        &mut self,
        parser: &mut Parser<'_>,
        result: u8,
        locals: &Parameters,
        frame: &mut FrameSize,
        depth: usize,
    ) -> Result<bool, CompileError> {
        if depth >= 128 {
            return Err(parser.error("statement nesting limit exceeded"));
        }
        parser.expect("if")?;
        parser.expect("(")?;
        // 0x1feaaa0: when both blocks hold just `return <constant>`, the `then` one 1 and the `else` one 0, the
        // bool condition is compiled as the returned value (0x1fe69a0) and a `0x45`, with no jump.
        if self.returns_condition(parser.clone(), result, locals) {
            self.boolean_expression(parser, &mut frame.pushes, locals)?;
            for token in [")", "{", "return"] {
                parser.expect(token)?;
            }
            self.constant_in_scope(parser, result, 0, 0, Some(locals))?;
            for token in [";", "}", "else", "{", "return"] {
                parser.expect(token)?;
            }
            self.constant_in_scope(parser, result, 0, 0, Some(locals))?;
            parser.expect(";")?;
            parser.expect("}")?;
            if let Some(scan) = &mut self.scan {
                scan.end.get_or_insert(self.program.code.len());
            }
            self.program.code.push(0x45);
            return Ok(true);
        }
        self.boolean_expression(parser, &mut frame.pushes, locals)?;
        parser.expect(")")?;
        let branch = self.branch(0x48);
        let then_returns = self.block(parser, result, &mut locals.clone(), frame, depth + 1)?;
        if parser.peek()? != Some("else") {
            self.patch_branch(parser, branch, self.program.code.len())?;
            return Ok(false);
        }
        parser.take()?;
        let done = self.branch(0x47);
        self.patch_branch(parser, branch, self.program.code.len())?;
        let else_returns = if parser.peek()? == Some("if") {
            self.if_statement(parser, result, locals, frame, depth + 1)?
        } else {
            self.block(parser, result, &mut locals.clone(), frame, depth + 1)?
        };
        self.patch_branch(parser, done, self.program.code.len())?;
        Ok(then_returns && else_returns)
    }

    /// The check of 0x1feaaa0 after `if (`: a `then` block whose only statement is `return` of a constant 1 and an
    /// `else` block whose only statement is `return` of a constant 0 (the constants' raw values, in a function
    /// returning bool or int). `parser` is a copy; the condition is skipped to its closing parenthesis.
    fn returns_condition(&self, mut parser: Parser<'_>, result: u8, locals: &Parameters) -> bool {
        if !matches!(result, b'?' | b'4') {
            return false;
        }
        let mut depth = 1usize;
        while depth > 0 {
            match parser.take() {
                Ok("(") => depth += 1,
                Ok(")") => depth -= 1,
                Ok(_) => {}
                Err(_) => return false,
            }
        }
        let returns = |parser: &mut Parser<'_>, value: u32| {
            for token in ["{", "return"] {
                if parser.expect(token).is_err() {
                    return false;
                }
            }
            matches!(
                self.constant_in_scope(parser, result, 0, 0, Some(locals)),
                Ok(Constant::Scalar { value: actual, .. }) if actual == value
            ) && parser.expect(";").is_ok()
                && parser.expect("}").is_ok()
        };
        returns(&mut parser, 1) && parser.expect("else").is_ok() && returns(&mut parser, 0)
    }

    fn local_assignment(
        &mut self,
        parser: &mut Parser<'_>,
        locals: &Parameters,
        frame: &mut FrameSize,
    ) -> Result<(), CompileError> {
        let name = parser.identifier()?;
        let local = *locals
            .get(name)
            .ok_or_else(|| parser.error(format!("unknown integer local `{name}`")))?;
        if local.read_only {
            return Err(parser.error(format!("assignment to constant `{name}`")));
        }
        let operation = self.assignment_operator(parser, local.kind)?;
        if operation.is_some() {
            self.emit_argument(Argument::Local(local), &mut frame.pushes);
        }
        self.typed_value(parser, local.kind, &mut frame.pushes, locals)?;
        if let Some(opcode) = operation {
            self.program.code.push(opcode);
        }
        self.store_local(local);
        Ok(())
    }

    fn assignment_operator(
        &self,
        parser: &mut Parser<'_>,
        kind: u8,
    ) -> Result<Option<u8>, CompileError> {
        let operation = match parser.take()? {
            "=" => None,
            "+=" => Some(0x25),
            "-=" => Some(0x2a),
            "*=" => Some(0x2c),
            "/=" => Some(0x2e),
            "%=" => Some(0x30),
            "|=" => Some(0x34),
            "&=" => Some(0x33),
            "^=" => Some(0x35),
            token => return Err(parser.error(format!("unsupported assignment operator `{token}`"))),
        };
        match operation {
            Some(0x25) if matches!(kind, b's' | b'x') => Ok(Some(0x27)),
            Some(opcode) if matches!(kind, b'3' | b'4') => numeric_opcode(kind, opcode)
                .map(Some)
                .ok_or_else(|| parser.error("unsupported numeric compound assignment")),
            Some(_) => Err(parser.error("compound assignment is unavailable for this type")),
            None => Ok(None),
        }
    }

    fn for_loop(
        &mut self,
        parser: &mut Parser<'_>,
        result: u8,
        locals: &Parameters,
        frame: &mut FrameSize,
        depth: usize,
    ) -> Result<(), CompileError> {
        parser.expect("for")?;
        parser.expect("(")?;
        if parser.peek()? != Some(";") {
            self.local_assignment(parser, locals, frame)?;
        }
        parser.expect(";")?;
        let test = self.program.code.len();
        self.program.code.push(0x6c);
        if parser.peek()? == Some(";") {
            self.constant(1, &mut frame.pushes);
        } else {
            self.boolean_expression(parser, &mut frame.pushes, locals)?;
        }
        parser.expect(";")?;
        let done = self.branch(0x48);
        let skip_update = self.branch(0x47);
        let update = self.program.code.len();
        if parser.peek()? != Some(")") {
            self.local_assignment(parser, locals, frame)?;
        }
        parser.expect(")")?;
        let repeat = self.branch(0x47);
        self.patch_branch(parser, repeat, test)?;
        self.patch_branch(parser, skip_update, self.program.code.len())?;
        self.loops.push(LoopJumps {
            continue_at: Some(update),
            continues: Vec::new(),
            breaks: Vec::new(),
        });
        self.block(parser, result, &mut locals.clone(), frame, depth + 1)?;
        self.finish_loop(parser, done)
    }

    fn while_loop(
        &mut self,
        parser: &mut Parser<'_>,
        result: u8,
        locals: &Parameters,
        frame: &mut FrameSize,
        depth: usize,
    ) -> Result<(), CompileError> {
        parser.expect("while")?;
        parser.expect("(")?;
        let test = self.program.code.len();
        self.program.code.push(0x6c);
        self.boolean_expression(parser, &mut frame.pushes, locals)?;
        parser.expect(")")?;
        let done = self.branch(0x48);
        self.loops.push(LoopJumps {
            continue_at: Some(test),
            continues: Vec::new(),
            breaks: Vec::new(),
        });
        self.block(parser, result, &mut locals.clone(), frame, depth + 1)?;
        self.finish_loop(parser, done)
    }

    fn finish_loop(&mut self, parser: &Parser<'_>, done: usize) -> Result<(), CompileError> {
        let active = self.loops.pop().expect("paired loop compilation");
        let next = self.branch(0x47);
        self.patch_branch(parser, next, active.continue_at.expect("loop continuation"))?;
        let end = self.program.code.len();
        for exit in active.breaks.into_iter().chain([done]) {
            self.patch_branch(parser, exit, end)?;
        }
        Ok(())
    }

    fn do_while_loop(
        &mut self,
        parser: &mut Parser<'_>,
        result: u8,
        locals: &Parameters,
        frame: &mut FrameSize,
        depth: usize,
    ) -> Result<(), CompileError> {
        parser.expect("do")?;
        let body = self.program.code.len();
        self.program.code.push(0x6c);
        self.loops.push(LoopJumps {
            continue_at: None,
            continues: Vec::new(),
            breaks: Vec::new(),
        });
        self.block(parser, result, &mut locals.clone(), frame, depth + 1)?;
        let active = self.loops.pop().expect("paired loop compilation");
        let condition = self.program.code.len();
        for jump in active.continues {
            self.patch_branch(parser, jump, condition)?;
        }
        parser.expect("while")?;
        parser.expect("(")?;
        self.boolean_expression(parser, &mut frame.pushes, locals)?;
        parser.expect(")")?;
        parser.expect(";")?;
        let repeat = self.branch(0x49);
        self.patch_branch(parser, repeat, body)?;
        for jump in active.breaks {
            self.patch_branch(parser, jump, self.program.code.len())?;
        }
        Ok(())
    }

    fn branch(&mut self, opcode: u8) -> usize {
        self.mark(MarkKind::Blocking);
        let offset = self.program.code.len();
        self.program.code.extend([opcode, 0, 0]);
        offset
    }

    fn patch_branch(
        &mut self,
        parser: &Parser<'_>,
        from: usize,
        target: usize,
    ) -> Result<(), CompileError> {
        let relative = i16::try_from(target as i64 - from as i64)
            .map_err(|_| parser.error("branch exceeds VM relative address range"))?;
        self.program.code[from + 1..from + 3].copy_from_slice(&relative.to_le_bytes());
        Ok(())
    }

    fn store_local(&mut self, local: Local) {
        let opcode = match local.kind {
            b'?' => 0x0b,
            b'a'..=b'z' => 0x0c,
            _ => 0x0a,
        };
        self.mark_local(local, false);
        self.program.code.push(opcode);
        self.program.code.extend(local.offset.to_le_bytes());
    }

    /// A mark at the current position, while a function compiles.
    fn mark(&mut self, kind: MarkKind) {
        if self.scan.is_some() {
            let at = self.program.code.len();
            self.marks.push(Mark { at, kind });
        }
    }

    /// The mark of a local's load or store at the current position.
    fn mark_local(&mut self, local: Local, load: bool) {
        let class = match local.kind {
            b'?' => 1,
            b'a'..=b'z' => 2,
            _ => 0,
        };
        self.mark(if local.temporary {
            MarkKind::Temporary(local.offset)
        } else if !load {
            MarkKind::LocalStore(local.offset, class)
        } else if local.offset < 0 {
            MarkKind::Parameter(((-12 - i32::from(local.offset)) / 4) as u8)
        } else {
            MarkKind::LocalLoad(local.offset, class)
        });
    }

    fn typed_value(
        &mut self,
        parser: &mut Parser<'_>,
        kind: u8,
        pushes: &mut u32,
        locals: &Parameters,
    ) -> Result<(), CompileError> {
        match kind {
            b'4' => self.expression(parser, 0, pushes, 0, locals),
            b'3' => self.numeric_expression(parser, kind, 0, pushes, 0, locals),
            b'?' => self.boolean_expression(parser, pushes, locals),
            b's' | b'x' => self.string_expression(parser, kind, pushes, locals, 0),
            kind => {
                let source = parser
                    .peek()?
                    .ok_or_else(|| parser.error("expected a value"))?;
                if self.compound(source, locals).is_some() {
                    let actual = self.compound_address(parser, locals, Some(pushes))?;
                    if actual != kind {
                        return Err(parser.error("aggregate field has a different type"));
                    }
                    self.load_unified(kind);
                    return Ok(());
                }
                if self.array_value(parser, source, kind, pushes, locals)? {
                    return Ok(());
                }
                if source.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '"' | '-'))
                    || source == "null"
                    || source == "("
                    || locals.contains_key(source)
                    || self.globals.contains_key(source)
                    || self.constants.contains_key(source)
                {
                    let argument = self.argument(parser, kind, locals)?;
                    self.emit_argument(argument, pushes);
                } else {
                    self.call(parser, Some(kind), pushes, locals)?;
                    *pushes += 1;
                }
                Ok(())
            }
        }
    }

    fn string_expression(
        &mut self,
        parser: &mut Parser<'_>,
        kind: u8,
        pushes: &mut u32,
        locals: &Parameters,
        depth: usize,
    ) -> Result<(), CompileError> {
        if depth >= 128 {
            return Err(parser.error("string expression nesting limit exceeded"));
        }
        self.string_atom(parser, kind, pushes, locals, depth)?;
        // A chain of three or more strings is one `0x29` (`n + 3` parts, joined into one new handle before the parts
        // are released): the snapshot's handle table at loop 1 (`snap0_handles`, libGDHL_InitVariables:
        // `"ConditionalEvents[" + IntToString(0) + "].CompareValue"`) holds the three parts and a single result.
        // Two strings, and texts, stay the pair operation `0x27`.
        let mut parts = 1usize;
        while parser.peek()? == Some("+") {
            parser.take()?;
            self.string_atom(parser, kind, pushes, locals, depth)?;
            parts += 1;
            if kind != b's' {
                self.program.code.push(0x27);
            }
        }
        if kind == b's' {
            match parts {
                1 => {}
                2 => self.program.code.push(0x27),
                3..=258 => self.program.code.extend([0x29, (parts - 3) as u8]),
                _ => return Err(parser.error("a chain of more than 258 strings needs the engine's split of 0x29")),
            }
        }
        Ok(())
    }

    fn string_atom(
        &mut self,
        parser: &mut Parser<'_>,
        kind: u8,
        pushes: &mut u32,
        locals: &Parameters,
        depth: usize,
    ) -> Result<(), CompileError> {
        let token = parser
            .peek()?
            .ok_or_else(|| parser.error("expected a string expression"))?;
        if token == "(" {
            parser.take()?;
            self.string_expression(parser, kind, pushes, locals, depth + 1)?;
            return parser.expect(")");
        }
        if let Some(text) = token
            .strip_prefix('"')
            .and_then(|token| token.strip_suffix('"'))
        {
            if kind != b's' {
                return Err(
                    parser.error("string-to-text conversion requires an explicit native call")
                );
            }
            parser.take()?;
            let value = self.string_literal(parser, text)?;
            self.emit_argument(value, pushes);
        } else if self.compound(token, locals).is_some() {
            let actual = self.compound_address(parser, locals, Some(pushes))?;
            if actual != kind {
                return Err(parser.error("aggregate field has a different string type"));
            }
            self.load_unified(kind);
        } else if self.array_value(parser, token, kind, pushes, locals)? {
            return Ok(());
        } else if let Some(global) = (!locals.contains_key(token))
            .then(|| self.string_globals.get(token).cloned())
            .flatten()
        {
            if kind != b's' {
                return Err(
                    parser.error("string-to-text conversion requires an explicit native call")
                );
            }
            parser.take()?;
            self.emit_argument(Argument::Global(global), pushes);
        } else if !locals.contains_key(token)
            && matches!(self.constants.get(token), Some(Constant::String(_)))
        {
            let Some(Constant::String(text)) = self.constants.get(token).cloned() else {
                unreachable!()
            };
            if kind != b's' {
                return Err(
                    parser.error("string-to-text conversion requires an explicit native call")
                );
            }
            parser.take()?;
            let value = self.string_literal(parser, &text)?;
            self.emit_argument(value, pushes);
        } else if token == "null"
            || self.constants.contains_key(token)
            || self.globals.contains_key(token)
            || locals.contains_key(token)
        {
            let value = self.argument(parser, kind, locals)?;
            self.emit_argument(value, pushes);
        } else {
            self.call(parser, Some(kind), pushes, locals)?;
            *pushes += 1;
        }
        Ok(())
    }

    fn compound(&self, name: &str, locals: &Parameters) -> Option<Compound> {
        locals
            .compounds
            .get(name)
            .or_else(|| {
                (!locals.contains_key(name))
                    .then(|| self.compound_globals.get(name))
                    .flatten()
            })
            .cloned()
    }

    fn compound_address(
        &mut self,
        parser: &mut Parser<'_>,
        locals: &Parameters,
        mut pushes: Option<&mut u32>,
    ) -> Result<u8, CompileError> {
        let name = parser.take()?;
        let Compound { base, mut shape } = self
            .compound(name, locals)
            .ok_or_else(|| parser.error(format!("unknown aggregate `{name}`")))?;
        if let Some(pushes) = pushes.as_deref_mut() {
            match base {
                BaseAddress::Global(offset) => self.constant(offset, pushes),
                BaseAddress::Local(offset) => {
                    self.mark(MarkKind::Blocking);
                    self.program.code.push(0x6b);
                    self.program.code.extend(offset.to_le_bytes());
                    *pushes += 1;
                }
            }
        }
        loop {
            let width = shape.layout.size_align().0;
            for (index, &bound) in shape.bounds.iter().enumerate() {
                parser.expect("[")?;
                if let Some(pushes) = pushes.as_deref_mut() {
                    self.expression(parser, 0, pushes, 0, locals)?;
                    parser.expect("]")?;
                    let stride = shape.bounds[index + 1..]
                        .iter()
                        .fold(width, |stride, &dimension| stride * usize::from(dimension));
                    if let Ok(stride) = u16::try_from(stride) {
                        self.program.code.push(0x67);
                        self.program.code.extend(bound.to_le_bytes());
                        self.program.code.extend(stride.to_le_bytes());
                    } else {
                        self.program.code.push(0x65);
                        self.program.code.extend(bound.to_le_bytes());
                        self.constant(stride as u32, pushes);
                        self.program.code.push(0x2c);
                    }
                    self.program.code.push(0x25);
                } else {
                    parser.skip_index()?;
                }
            }
            match shape.layout {
                Layout::Scalar(kind) => return Ok(kind),
                Layout::Struct(layout) => {
                    parser.expect(".")?;
                    let member = parser.identifier()?;
                    let field = layout
                        .fields
                        .get(member)
                        .ok_or_else(|| parser.error(format!("unknown field `{member}`")))?;
                    if field.offset != 0 {
                        if let Some(pushes) = pushes.as_deref_mut() {
                            self.constant(field.offset as u32, pushes);
                            self.program.code.push(0x25);
                        }
                    }
                    shape = field.shape.clone();
                }
            }
        }
    }

    fn load_unified(&mut self, kind: u8) {
        let opcode = match kind {
            b'?' => 0x1a,
            b'a'..=b'z' => 0x1b,
            _ => 0x19,
        };
        self.program.code.extend([opcode, 0]);
    }

    fn array_value(
        &mut self,
        parser: &mut Parser<'_>,
        token: &str,
        kind: u8,
        pushes: &mut u32,
        locals: &Parameters,
    ) -> Result<bool, CompileError> {
        let Some(global) = self
            .globals
            .get(token)
            .filter(|global| !global.bounds.is_empty())
            .cloned()
        else {
            return Ok(false);
        };
        if global.kind != kind {
            return Err(parser.error("array element has a different type"));
        }
        parser.take()?;
        self.array_offset(parser, &global, pushes, 0, locals)?;
        let opcode = match kind {
            b'?' => 0x17,
            b'a'..=b'z' => 0x18,
            _ => 0x16,
        };
        self.global_instruction(opcode, global);
        Ok(true)
    }

    fn call(
        &mut self,
        parser: &mut Parser<'_>,
        expected: Option<u8>,
        pushes: &mut u32,
        locals: &Parameters,
    ) -> Result<(), CompileError> {
        if self.call_depth >= 128 {
            return Err(parser.error("function argument nesting limit exceeded"));
        }
        self.call_depth += 1;
        let result = self.emit_call(parser, expected, pushes, locals);
        self.call_depth -= 1;
        result
    }

    fn emit_call(
        &mut self,
        parser: &mut Parser<'_>,
        expected: Option<u8>,
        pushes: &mut u32,
        locals: &Parameters,
    ) -> Result<(), CompileError> {
        let location = parser.location();
        let name = parser.identifier()?;
        parser.expect("(")?;
        if let Some(binding) = self.natives.get(name) {
            let stub = crate::galaxy_vm_natives::NATIVE_STUBS
                .get(usize::from(binding.index))
                .ok_or_else(|| location.error(format!("invalid native index for `{name}`")))?;
            let Some((&result, parameters)) = binding.types.split_first() else {
                return Err(location.error(format!("missing native signature for `{name}`")));
            };
            if parameters.len() != usize::from(stub.pops)
                || expected.is_some_and(|kind| kind != result)
            {
                return Err(location.error(format!("unsupported native signature for `{name}`")));
            }
            let native = binding.index;
            let parameters = parameters.to_vec();
            let (arguments, emitted) =
                self.call_arguments(parser, &location, name, Some(&parameters), pushes, locals)?;
            if emitted != parameters {
                return Err(location.error(format!("argument count differs for `{name}`")));
            }
            self.place_reversed(arguments);
            self.program
                .code
                .push(if expected.is_some() { 0x43 } else { 0x42 });
            self.program.code.extend(native.to_le_bytes());
            self.native_calls.push(native);
            return Ok(());
        }
        let signature = self.prototypes.get(name).map(|(_, kinds)| kinds.clone());
        let (arguments, emitted_types) = self.call_arguments(
            parser,
            &location,
            name,
            signature.as_deref(),
            pushes,
            locals,
        )?;
        // 0x1fe8310: a call of a function whose record has the inline flag (only a function compiled before the
        // call has a record) is replaced by its body when the call's value is used exactly when the function
        // returns one (`void` and the statement flag agree).
        let result = self.prototypes.get(name).map(|(result, _)| *result);
        if self.inline.contains_key(name) && (result == Some(b'-')) == expected.is_none() {
            if expected.is_some_and(|kind| result != Some(kind)) {
                return Err(location.error(format!("return type differs for `{name}`")));
            }
            if signature.as_deref() != Some(emitted_types.as_slice()) {
                return Err(location.error(format!("argument types differ for `{name}`")));
            }
            return self.inline_call(&location, name, arguments, pushes);
        }
        self.place_reversed(arguments);
        self.program
            .code
            .push(if expected.is_some() { 0x41 } else { 0x40 });
        self.calls.push(Call {
            name: name.into(),
            at: self.program.code.len(),
            result: expected,
            arguments: emitted_types,
            location,
        });
        self.program.code.extend([0, 0]);
        Ok(())
    }

    fn call_arguments(
        &mut self,
        parser: &mut Parser<'_>,
        location: &Location,
        name: &str,
        signature: Option<&[u8]>,
        pushes: &mut u32,
        locals: &Parameters,
    ) -> Result<(Vec<ArgumentCode>, Vec<u8>), CompileError> {
        let mut arguments = Vec::new();
        let mut emitted_types = Vec::new();
        while parser.peek()? != Some(")") {
            if arguments.len() == 16 {
                return Err(parser.error("a call cannot have more than 16 arguments"));
            }
            if !arguments.is_empty() {
                parser.expect(",")?;
            }
            let kind = match signature {
                Some(kinds) => *kinds
                    .get(arguments.len())
                    .ok_or_else(|| location.error(format!("too many arguments for `{name}`")))?,
                None => b'4',
            };
            let code_start = self.program.code.len();
            let calls_start = self.calls.len();
            let marks_start = self.marks.len();
            self.typed_value(parser, kind, pushes, locals)?;
            let code = self.program.code.split_off(code_start);
            let calls = self.calls.split_off(calls_start);
            let marks = self.marks.split_off(marks_start);
            arguments.push(ArgumentCode {
                code,
                calls: calls
                    .into_iter()
                    .map(|call| Call { at: call.at - code_start, ..call })
                    .collect(),
                marks: marks
                    .into_iter()
                    .map(|mark| Mark { at: mark.at - code_start, ..mark })
                    .collect(),
            });
            emitted_types.push(kind);
        }
        parser.expect(")")?;
        Ok((arguments, emitted_types))
    }

    /// An argument's code at the current position, with its relative branches, script calls and marks.
    fn place(&mut self, argument: ArgumentCode) {
        let here = self.program.code.len();
        self.program.code.extend(argument.code);
        self.calls
            .extend(argument.calls.into_iter().map(|call| Call { at: call.at + here, ..call }));
        self.marks
            .extend(argument.marks.into_iter().map(|mark| Mark { at: mark.at + here, ..mark }));
    }

    /// The VM's native and script entry ABIs take the first argument from the top.
    fn place_reversed(&mut self, arguments: Vec<ArgumentCode>) {
        for argument in arguments.into_iter().rev() {
            self.place(argument);
        }
    }

    /// 0x1fe8310 on an inlined call: the callee's instructions up to its return, each parameter read (`0x04`..`0x06`)
    /// replaced by the code of that argument (`0x1fe69a0` at the read); an argument whose parameter is never read is
    /// not compiled at all. The body's literal cells are its own (shared with every copy).
    fn inline_call(
        &mut self,
        location: &Location,
        name: &str,
        arguments: Vec<ArgumentCode>,
        pushes: &mut u32,
    ) -> Result<(), CompileError> {
        let body = &self.inline[name];
        let code = body.code.clone();
        let marks = body.marks.clone();
        let calls = body.calls.clone();
        self.inline_depth = self.inline_depth.max(*pushes + body.stack_bytes);
        // Parameter reads become the argument's code; a store / load pair of local 0 is dropped.
        let mut edits: Vec<(usize, Option<u8>)> = marks
            .iter()
            .filter_map(|mark| match mark.kind {
                MarkKind::Parameter(index) => Some((mark.at, Some(index))),
                MarkKind::LocalStore(..) => Some((mark.at, None)),
                _ => None,
            })
            .collect();
        edits.sort_unstable();
        let mut arguments: Vec<Option<ArgumentCode>> = arguments.into_iter().map(Some).collect();
        let base = self.program.code.len();
        // (body offset of an edit, growth of the code there)
        let mut growth: Vec<(usize, isize)> = Vec::new();
        let mut last = 0;
        for (at, index) in edits {
            self.program.code.extend(&code[last..at]);
            let Some(index) = index else {
                growth.push((at, -6));
                last = at + 6;
                continue;
            };
            let argument = arguments
                .get_mut(usize::from(index))
                .and_then(Option::take)
                .ok_or_else(|| location.error(format!("inlined `{name}` reads a missing argument {index}")))?;
            growth.push((at, argument.code.len() as isize - 3));
            self.place(argument);
            last = at + 3;
        }
        self.program.code.extend(&code[last..]);
        let moved = |at: usize| -> usize {
            let shift: isize = growth.iter().filter(|(read, _)| *read < at).map(|(_, grow)| grow).sum();
            (base as isize + at as isize + shift) as usize
        };
        for call in calls {
            self.calls.push(Call { at: moved(call.at), ..call });
        }
        let mut temporaries: BTreeMap<i16, u32> = BTreeMap::new();
        for mark in marks {
            if let MarkKind::Temporary(offset) = mark.kind {
                let number = *temporaries.entry(offset).or_insert_with(|| {
                    self.inlined_temporaries += 1;
                    self.inlined_temporaries - 1
                });
                self.marks.push(Mark { at: moved(mark.at), kind: MarkKind::InlinedTemporary(number) });
            }
        }
        Ok(())
    }

    fn expression(
        &mut self,
        parser: &mut Parser<'_>,
        minimum: u8,
        pushes: &mut u32,
        depth: usize,
        locals: &Parameters,
    ) -> Result<(), CompileError> {
        self.numeric_expression(parser, b'4', minimum, pushes, depth, locals)
    }

    fn numeric_expression(
        &mut self,
        parser: &mut Parser<'_>,
        kind: u8,
        minimum: u8,
        pushes: &mut u32,
        depth: usize,
        locals: &Parameters,
    ) -> Result<(), CompileError> {
        if depth >= 128 {
            return Err(parser.error("expression nesting limit exceeded"));
        }
        match parser.peek()? {
            Some("(") => {
                parser.take()?;
                self.numeric_expression(parser, kind, 0, pushes, depth + 1, locals)?;
                parser.expect(")")?;
            }
            Some("-") => {
                parser.take()?;
                self.numeric_expression(parser, kind, 7, pushes, depth + 1, locals)?;
                self.program.code.push(0x10);
            }
            Some("~") if kind == b'4' => {
                parser.take()?;
                self.numeric_expression(parser, kind, 7, pushes, depth + 1, locals)?;
                self.program.code.push(0x11);
            }
            Some(token)
                if token.starts_with(|c: char| c.is_ascii_digit())
                    || (kind == b'3' && token == ".") =>
            {
                let number = parser.native_literal(kind)?;
                self.constant(number, pushes);
            }
            Some(token) if self.compound(token, locals).is_some() => {
                let actual = self.compound_address(parser, locals, Some(pushes))?;
                self.numeric_source_type(kind, actual, parser)?;
                self.load_unified(actual);
                self.promote_numeric(actual, kind, pushes);
            }
            Some(token)
                if kind == b'4'
                    && (matches!(token, "true" | "false")
                        || self.known_type(token, locals) == Some(b'?')) =>
            {
                // Galaxy permits promoting a boolean argument to int (0 or 1).
                self.boolean_atom(parser, pushes, locals)?;
            }
            Some(token) if locals.contains_key(token) => {
                let actual = self.numeric_source_type(kind, locals.scalars[token].kind, parser)?;
                let argument = self.argument(parser, actual, locals)?;
                self.emit_argument(argument, pushes);
                self.promote_numeric(actual, kind, pushes);
            }
            Some(token) if self.constants.contains_key(token) => {
                parser.take()?;
                let Some(Constant::Scalar {
                    kind: actual,
                    value,
                }) = self.constants.get(token)
                else {
                    return Err(parser.error("expected a numeric expression"));
                };
                let (actual, value) = (*actual, *value);
                self.numeric_source_type(kind, actual, parser)?;
                self.constant(value, pushes);
                self.promote_numeric(actual, kind, pushes);
            }
            Some(token) if self.globals.contains_key(token) => {
                let global = self.globals[token].clone();
                parser.take()?;
                let actual = self.numeric_source_type(kind, global.kind, parser)?;
                if global.bounds.is_empty() {
                    self.emit_argument(Argument::Global(global), pushes);
                } else {
                    self.array_offset(parser, &global, pushes, depth, locals)?;
                    self.global_instruction(0x16, global);
                }
                self.promote_numeric(actual, kind, pushes);
            }
            Some(token) => {
                let actual = self.known_type(token, locals).unwrap_or(kind);
                self.numeric_source_type(kind, actual, parser)?;
                self.call(parser, Some(actual), pushes, locals)?;
                *pushes += 1;
                self.promote_numeric(actual, kind, pushes);
            }
            _ => {
                return Err(parser.error("expected a numeric expression"));
            }
        }
        while let Some((precedence, opcode)) = parser.binary_operator()? {
            if precedence < minimum {
                break;
            }
            parser.take()?;
            let opcode = numeric_opcode(kind, opcode)
                .ok_or_else(|| parser.error("operator is unavailable for this numeric type"))?;
            self.numeric_expression(parser, kind, precedence + 1, pushes, depth + 1, locals)?;
            self.program.code.push(opcode);
        }
        Ok(())
    }

    fn numeric_source_type(
        &self,
        expected: u8,
        actual: u8,
        parser: &Parser<'_>,
    ) -> Result<u8, CompileError> {
        if expected == actual || (expected == b'3' && actual == b'4') {
            Ok(actual)
        } else {
            Err(parser.error(format!(
                "numeric type differs: expected `{}`, found `{}`",
                char::from(expected),
                char::from(actual)
            )))
        }
    }

    fn promote_numeric(&mut self, actual: u8, expected: u8, pushes: &mut u32) {
        if actual == b'4' && expected == b'3' {
            self.constant(12, pushes);
            self.program.code.push(0x31);
        }
    }

    fn boolean_expression(
        &mut self,
        parser: &mut Parser<'_>,
        pushes: &mut u32,
        locals: &Parameters,
    ) -> Result<(), CompileError> {
        self.boolean_or(parser, pushes, locals, 0)
    }

    fn boolean_or(
        &mut self,
        parser: &mut Parser<'_>,
        pushes: &mut u32,
        locals: &Parameters,
        depth: usize,
    ) -> Result<(), CompileError> {
        self.boolean_and(parser, pushes, locals, depth)?;
        while parser.peek()? == Some("||") {
            parser.take()?;
            let short = self.branch(0x49);
            self.boolean_and(parser, pushes, locals, depth)?;
            self.short_circuit(parser, pushes, short, 1)?;
        }
        Ok(())
    }

    fn boolean_and(
        &mut self,
        parser: &mut Parser<'_>,
        pushes: &mut u32,
        locals: &Parameters,
        depth: usize,
    ) -> Result<(), CompileError> {
        self.boolean_expression_at(parser, pushes, locals, depth)?;
        while parser.peek()? == Some("&&") {
            parser.take()?;
            let short = self.branch(0x48);
            self.boolean_expression_at(parser, pushes, locals, depth)?;
            self.short_circuit(parser, pushes, short, 0)?;
        }
        Ok(())
    }

    fn short_circuit(
        &mut self,
        parser: &Parser<'_>,
        pushes: &mut u32,
        branch: usize,
        value: u32,
    ) -> Result<(), CompileError> {
        let done = self.branch(0x47);
        self.patch_branch(parser, branch, self.program.code.len())?;
        self.constant(value, pushes);
        self.patch_branch(parser, done, self.program.code.len())
    }

    fn boolean_expression_at(
        &mut self,
        parser: &mut Parser<'_>,
        pushes: &mut u32,
        locals: &Parameters,
        depth: usize,
    ) -> Result<(), CompileError> {
        if depth >= 128 {
            return Err(parser.error("boolean expression nesting limit exceeded"));
        }
        if parser.peek()? == Some("!") {
            parser.take()?;
            self.boolean_expression_at(parser, pushes, locals, depth + 1)?;
            self.program.code.push(0x12);
            return Ok(());
        }
        let value_kind = self.value_kind(parser, locals)?;
        if parser.peek()? == Some("(") && (parser.boolean_group()? || value_kind == Some(b'?')) {
            parser.take()?;
            self.boolean_or(parser, pushes, locals, depth + 1)?;
            parser.expect(")")?;
            return self.boolean_comparison_tail(parser, pushes, locals, depth);
        }
        match parser.peek()? {
            Some("true" | "false") => {
                self.boolean_operand(parser, pushes, locals)?;
            }
            Some(_) if value_kind == Some(b'?') => {
                self.boolean_operand(parser, pushes, locals)?;
            }
            _ => {
                let kind = value_kind
                    .filter(|kind| {
                        matches!(kind, b'2' | b'3' | b'T' | b'U') || kind.is_ascii_lowercase()
                    })
                    .unwrap_or(b'4');
                self.typed_value(parser, kind, pushes, locals)?;
                let operator = parser.take()?;
                let (opcode, invert) = match (kind, operator) {
                    (b's', "==") => (0x38, false),
                    (b's', "!=") => (0x3b, false),
                    (b'a'..=b'z', "==") => (0x37, false),
                    (b'a'..=b'z', "!=") => (0x3a, false),
                    (b'2' | b'3' | b'4' | b'T' | b'U', "==") => (0x36, false),
                    (b'2' | b'3' | b'4' | b'T' | b'U', "!=") => (0x39, false),
                    (b'3' | b'4', ">") => (0x3c, false),
                    (b'3' | b'4', ">=") => (0x3d, false),
                    (b'3' | b'4', "<=") => (0x3c, true),
                    (b'3' | b'4', "<") => (0x3d, true),
                    (_, token) => {
                        return Err(
                            parser.error(format!("unsupported boolean expression at `{token}`"))
                        )
                    }
                };
                self.typed_value(parser, kind, pushes, locals)?;
                self.program.code.push(opcode);
                if invert {
                    self.program.code.push(0x12);
                }
            }
        }
        Ok(())
    }

    fn boolean_operand(
        &mut self,
        parser: &mut Parser<'_>,
        pushes: &mut u32,
        locals: &Parameters,
    ) -> Result<(), CompileError> {
        self.boolean_atom(parser, pushes, locals)?;
        self.boolean_comparison_tail(parser, pushes, locals, 0)
    }

    fn boolean_comparison_tail(
        &mut self,
        parser: &mut Parser<'_>,
        pushes: &mut u32,
        locals: &Parameters,
        depth: usize,
    ) -> Result<(), CompileError> {
        let opcode = match parser.peek()? {
            Some("==") => 0x36,
            Some("!=") => 0x39,
            _ => return Ok(()),
        };
        parser.take()?;
        if parser.peek()? == Some("(") {
            parser.take()?;
            self.boolean_or(parser, pushes, locals, depth + 1)?;
            parser.expect(")")?;
        } else {
            self.boolean_atom(parser, pushes, locals)?;
        }
        self.program.code.push(opcode);
        Ok(())
    }

    fn boolean_atom(
        &mut self,
        parser: &mut Parser<'_>,
        pushes: &mut u32,
        locals: &Parameters,
    ) -> Result<(), CompileError> {
        let token = parser
            .peek()?
            .ok_or_else(|| parser.error("expected a boolean expression"))?;
        if self.prototypes.contains_key(token) || self.natives.contains_key(token) {
            self.call(parser, Some(b'?'), pushes, locals)?;
            *pushes += 1;
        } else if self.compound(token, locals).is_some() {
            let kind = self.compound_address(parser, locals, Some(pushes))?;
            if kind != b'?' {
                return Err(parser.error("expected a boolean aggregate field"));
            }
            self.load_unified(kind);
        } else if let Some(global) = self
            .globals
            .get(token)
            .filter(|global| !global.bounds.is_empty())
            .cloned()
        {
            parser.take()?;
            self.array_offset(parser, &global, pushes, 0, locals)?;
            self.global_instruction(0x17, global);
        } else {
            let argument = self.argument(parser, b'?', locals)?;
            self.emit_argument(argument, pushes);
        }
        Ok(())
    }

    fn known_type(&self, name: &str, locals: &Parameters) -> Option<u8> {
        locals
            .get(name)
            .map(|local| local.kind)
            .or_else(|| self.globals.get(name).map(|global| global.kind))
            .or_else(|| match self.constants.get(name) {
                Some(Constant::Scalar { kind, .. } | Constant::Null(kind)) => Some(*kind),
                Some(Constant::String(_)) => Some(b's'),
                None => None,
            })
            .or_else(|| self.prototypes.get(name).map(|(kind, _)| *kind))
            .or_else(|| {
                self.natives
                    .get(name)
                    .and_then(|binding| binding.types.first().copied())
            })
    }

    fn value_kind(
        &mut self,
        parser: &mut Parser<'_>,
        locals: &Parameters,
    ) -> Result<Option<u8>, CompileError> {
        let mut probe = parser.clone();
        let mut nesting = 0;
        loop {
            let Some(token) = probe.peek()? else {
                return Ok(None);
            };
            match token {
                "(" => {
                    if nesting == 128 {
                        return Err(probe.error("expression nesting limit exceeded"));
                    }
                    nesting += 1;
                    probe.take()?;
                    if probe.group_has_comparison()? {
                        return Ok(Some(b'?'));
                    }
                }
                "-" | "~" => {
                    probe.take()?;
                }
                "!" | "true" | "false" => return Ok(Some(b'?')),
                "." => return Ok(Some(b'3')),
                _ if self.compound(token, locals).is_some() => {
                    return self.compound_address(&mut probe, locals, None).map(Some)
                }
                _ if token.starts_with(|c: char| c.is_ascii_digit()) => {
                    probe.take()?;
                    return Ok(Some(if probe.peek()? == Some(".") {
                        b'3'
                    } else {
                        b'4'
                    }));
                }
                _ if token.starts_with('"') => return Ok(Some(b's')),
                _ => return Ok(self.known_type(token, locals)),
            }
        }
    }

    fn argument(
        &mut self,
        parser: &mut Parser<'_>,
        kind: u8,
        locals: &Parameters,
    ) -> Result<Argument, CompileError> {
        let mut parentheses = 0;
        let mut probe = parser.clone();
        while probe.peek()? == Some("(") {
            probe.take()?;
            parentheses += 1;
        }
        let grouped_variable = probe
            .peek()?
            .is_some_and(|token| locals.contains_key(token) || self.globals.contains_key(token));
        if !grouped_variable {
            return self.argument_value(parser, kind, locals);
        }
        *parser = probe;
        let value = self.argument_value(parser, kind, locals)?;
        for _ in 0..parentheses {
            parser.expect(")")?;
        }
        Ok(value)
    }

    fn argument_value(
        &mut self,
        parser: &mut Parser<'_>,
        kind: u8,
        locals: &Parameters,
    ) -> Result<Argument, CompileError> {
        if let Some(local) = parser.peek()?.and_then(|token| locals.get(token)) {
            parser.take()?;
            if kind != local.kind {
                return Err(parser.error("argument parameter has a different type"));
            }
            return Ok(Argument::Local(*local));
        }
        if let Some(global) = parser.peek()?.and_then(|token| self.globals.get(token)) {
            parser.take()?;
            if global.kind != kind {
                return Err(parser.error("global argument has a different type"));
            }
            if !global.bounds.is_empty() {
                return Err(parser.error("indexed arrays in call arguments are unsupported"));
            }
            return Ok(Argument::Global(global.clone()));
        }
        if let Some(global) = parser.peek()?.and_then(|token| self.string_globals.get(token)) {
            if kind != b's' {
                return Err(parser.error("string constant argument has a different type"));
            }
            let global = global.clone();
            parser.take()?;
            return Ok(Argument::Global(global));
        }
        match self.constant_value(parser, kind, 0, 0)? {
            Constant::Scalar { value, .. } => Ok(Argument::Constant(value)),
            Constant::String(text) => self.string_literal(parser, &text),
            Constant::Null(kind) if kind.is_ascii_lowercase() => Ok(Argument::NullHandle),
            Constant::Null(_) => Ok(Argument::Constant(0)),
        }
    }

    fn emit_argument(&mut self, argument: Argument, pushes: &mut u32) {
        match argument {
            Argument::Constant(value) => self.constant(value, pushes),
            Argument::Local(local) => {
                let opcode = match local.kind {
                    b'?' => 0x05,
                    b'a'..=b'z' => 0x06,
                    _ => 0x04,
                };
                self.mark_local(local, true);
                self.program.code.push(opcode);
                self.program.code.extend(local.offset.to_le_bytes());
                *pushes += 1;
            }
            Argument::NullHandle => {
                self.program.code.push(0x00);
                *pushes += 1;
            }
            Argument::Global(global) => {
                let opcode = match global.kind {
                    b'?' => 0x08,
                    b'a'..=b'z' => 0x09,
                    _ => 0x07,
                };
                self.global_instruction(opcode, global);
                *pushes += 1;
            }
            Argument::StringLiteral(offset) => {
                self.program.code.push(0x03);
                self.program.code.extend(&offset.to_le_bytes()[..3]);
                *pushes += 1;
            }
        }
    }

    fn string_literal(
        &mut self,
        parser: &Parser<'_>,
        source: &str,
    ) -> Result<Argument, CompileError> {
        let mut text = String::new();
        let mut chars = source.chars();
        while let Some(ch) = chars.next() {
            text.push(if ch == '\\' {
                match chars.next() {
                    Some('\\') => '\\',
                    Some('"') => '"',
                    Some('n') => '\n',
                    Some('r') => '\r',
                    Some('t') => '\t',
                    _ => return Err(parser.error("unsupported string escape")),
                }
            } else {
                ch
            });
        }
        if text.contains('\0') {
            return Err(parser.error("embedded zero in string literal"));
        }
        // Every occurrence gets its own cell (the engine's globals hold one per occurrence: 62 cells of one text in
        // the image of big_98785_04); the VM lazily fills its four-byte handle cache before the zero-terminated text.
        let data = &mut self.program.initial_globals;
        let offset = data.len().next_multiple_of(4) + 4;
        let limit = (crate::galaxy_vm::STACK - crate::galaxy_vm::MEMORY) as usize;
        if offset + text.len() >= limit {
            return Err(parser.error("literal storage exceeds VM capacity"));
        }
        data.resize(offset, 0);
        data.extend_from_slice(text.as_bytes());
        data.push(0);
        Ok(Argument::StringLiteral(offset as u32))
    }

    fn constant(&mut self, value: u32, pushes: &mut u32) {
        self.program.code.push(0x02);
        self.program.code.extend(value.to_le_bytes());
        *pushes += 1;
    }

    fn global_instruction(&mut self, opcode: u8, global: Global) {
        self.program.code.push(opcode);
        self.program.code.extend(&global.offset.to_le_bytes()[..3]);
    }

    fn array_offset(
        &mut self,
        parser: &mut Parser<'_>,
        global: &Global,
        pushes: &mut u32,
        depth: usize,
        locals: &Parameters,
    ) -> Result<(), CompileError> {
        let width = if global.kind == b'?' { 1 } else { 4 };
        for (index, &bound) in global.bounds.iter().enumerate() {
            let stride = global.bounds[index + 1..]
                .iter()
                .fold(width, |stride, &dimension| stride * usize::from(dimension));
            let stride = u16::try_from(stride)
                .map_err(|_| parser.error("array stride exceeds VM instruction capacity"))?;
            parser.expect("[")?;
            self.expression(parser, 0, pushes, depth + 1, locals)?;
            parser.expect("]")?;
            self.program.code.push(0x67);
            self.program.code.extend(bound.to_le_bytes());
            self.program.code.extend(stride.to_le_bytes());
            if index != 0 {
                self.program.code.push(0x25);
            }
        }
        Ok(())
    }
}

#[derive(Clone)]
struct Parser<'a> {
    name: &'a str,
    rest: &'a str,
    line: usize,
}

impl<'a> Parser<'a> {
    fn new(name: &'a str, source: &'a str) -> Self {
        Self {
            name,
            rest: source.trim_start_matches('\u{feff}'),
            line: 1,
        }
    }

    fn location(&self) -> Location {
        Location {
            source: self.name.into(),
            line: self.line,
        }
    }

    fn error(&self, message: impl Into<String>) -> CompileError {
        self.location().error(message)
    }

    fn advance(&mut self, length: usize) {
        self.line += self.rest[..length].bytes().filter(|&b| b == b'\n').count();
        self.rest = &self.rest[length..];
    }

    fn skip_declaration(&mut self) -> Result<(), CompileError> {
        let mut braces = 0u32;
        while self.peek()?.is_some() {
            match self.take()? {
                "{" => braces += 1,
                "}" => {
                    braces = braces.saturating_sub(1);
                    if braces == 0 {
                        if self.peek()? == Some(";") {
                            self.take()?;
                        }
                        break;
                    }
                }
                ";" if braces == 0 => break,
                _ => {}
            }
        }
        Ok(())
    }

    fn skip_index(&mut self) -> Result<(), CompileError> {
        let mut depth = 1u32;
        while depth != 0 {
            match self.take()? {
                "[" => depth += 1,
                "]" => depth -= 1,
                _ => {}
            }
        }
        Ok(())
    }

    fn peek(&mut self) -> Result<Option<&'a str>, CompileError> {
        loop {
            self.advance(self.rest.len() - self.rest.trim_start().len());
            if self.rest.starts_with("//") {
                self.advance(self.rest.find('\n').unwrap_or(self.rest.len()));
            } else if let Some(comment) = self.rest.strip_prefix("/*") {
                let end = comment
                    .find("*/")
                    .ok_or_else(|| self.error("unterminated block comment"))?;
                self.advance(end + 4);
            } else {
                break;
            }
        }
        let Some(first) = self.rest.chars().next() else {
            return Ok(None);
        };
        let end = if first == '"' {
            let mut escaped = false;
            self.rest[1..]
                .char_indices()
                .find_map(|(offset, ch)| {
                    if escaped {
                        escaped = false;
                    } else if ch == '\\' {
                        escaped = true;
                    } else if ch == '"' {
                        return Some(offset + 2);
                    }
                    None
                })
                .ok_or_else(|| self.error("unterminated quoted token"))?
        } else if [
            "<<", ">>", "==", "!=", ">=", "<=", "+=", "-=", "*=", "/=", "%=", "|=", "&=", "^=",
            "||", "&&",
        ]
        .iter()
        .any(|token| self.rest.starts_with(token))
        {
            2
        } else if first.is_ascii_alphanumeric() || first == '_' {
            self.rest
                .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .unwrap_or(self.rest.len())
        } else {
            first.len_utf8()
        };
        Ok(Some(&self.rest[..end]))
    }

    fn take(&mut self) -> Result<&'a str, CompileError> {
        let token = self
            .peek()?
            .ok_or_else(|| self.error("unexpected end of source"))?;
        self.advance(token.len());
        Ok(token)
    }

    fn expect(&mut self, expected: &str) -> Result<(), CompileError> {
        let actual = self.take()?;
        if actual != expected {
            return Err(self.error(format!("expected `{expected}`, found `{actual}`")));
        }
        Ok(())
    }

    fn identifier(&mut self) -> Result<&'a str, CompileError> {
        let token = self.take()?;
        if !token.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
            return Err(self.error(format!("expected an identifier, found `{token}`")));
        }
        Ok(token)
    }

    fn binary_operator(&mut self) -> Result<Option<(u8, u8)>, CompileError> {
        Ok(match self.peek()? {
            Some("|") => Some((1, 0x34)),
            Some("^") => Some((2, 0x35)),
            Some("&") => Some((3, 0x33)),
            Some("<<") => Some((4, 0x31)),
            Some(">>") => Some((4, 0x32)),
            Some("+") => Some((5, 0x25)),
            Some("-") => Some((5, 0x2a)),
            Some("*") => Some((6, 0x2c)),
            Some("/") => Some((6, 0x2e)),
            Some("%") => Some((6, 0x30)),
            _ => None,
        })
    }

    fn boolean_group(&self) -> Result<bool, CompileError> {
        let mut probe = self.clone();
        probe.expect("(")?;
        let mut opens = 1u32;
        while opens != 0 {
            match probe.take()? {
                "(" => opens += 1,
                ")" => opens -= 1,
                _ => {}
            }
        }
        Ok(matches!(
            probe.peek()?,
            None | Some(")" | ";" | "," | "||" | "&&")
        ))
    }

    fn group_has_comparison(&self) -> Result<bool, CompileError> {
        let mut probe = self.clone();
        let (mut parens, mut brackets) = (0u32, 0u32);
        loop {
            match probe.take()? {
                "(" => parens += 1,
                ")" if parens == 0 => return Ok(false),
                ")" => parens -= 1,
                "[" => brackets += 1,
                "]" => brackets = brackets.saturating_sub(1),
                "==" | "!=" | "<" | ">" | "<=" | ">=" | "&&" | "||"
                    if parens == 0 && brackets == 0 =>
                {
                    return Ok(true)
                }
                _ => {}
            }
        }
    }

    fn native_literal(&mut self, kind: u8) -> Result<u32, CompileError> {
        let token = self.take()?;
        if kind == b'?' {
            return match token {
                "true" => Ok(1),
                "false" => Ok(0),
                _ => Err(self.error(format!("expected a boolean literal, found `{token}`"))),
            };
        }
        let (negative, token) = if token == "-" {
            (true, self.take()?)
        } else {
            (false, token)
        };
        let mut literal = if negative {
            format!("-{token}")
        } else {
            token.to_owned()
        };
        if kind == b'3' && token == "." {
            literal.push_str(self.take()?);
        } else if kind == b'3' && self.peek()? == Some(".") {
            self.take()?;
            literal.push('.');
            literal.push_str(self.take()?);
        }
        let number = match kind {
            b'3' => crate::catalog_value::parse_fixed(&literal),
            b'4' => match literal
                .strip_prefix("0x")
                .or_else(|| literal.strip_prefix("0X"))
            {
                Some(digits) => u32::from_str_radix(digits, 16)
                    .ok()
                    .map(|value| value as i32),
                None => literal.parse::<i32>().ok(),
            },
            _ => {
                return Err(
                    self.error("native parameter type requires handle or compound value support")
                )
            }
        };
        number.map(|value| value as u32).ok_or_else(|| {
            self.error(format!(
                "expected a scalar native argument, found `{literal}`"
            ))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bodies(source: &str) -> BTreeMap<String, Vec<u8>> {
        let abi = Abi {
            natives: BTreeMap::new(),
            integer_constants: BTreeMap::new(),
            string_constants: BTreeMap::new(),
            string_constant_order: Vec::new(),
        };
        let program = compile("MapScript.galaxy", source, |_| Err("no includes".into()), &abi).unwrap();
        let mut starts: Vec<usize> = program.functions.iter().map(|f| f.code_offset as usize).collect();
        starts.push(program.code.len());
        starts.sort_unstable();
        program
            .functions
            .iter()
            .map(|f| {
                let start = f.code_offset as usize;
                let end = *starts.iter().find(|&&s| s > start).unwrap();
                (f.name.clone(), program.code[start..end].to_vec())
            })
            .collect()
    }

    /// 0x1fea6a0 flags a body without jumps, locals or repeated parameter reads; 0x1fe8310 copies it into a later
    /// caller up to its return, each parameter read replaced by the argument's code.
    #[test]
    fn small_bodies_are_inlined_into_later_callers() {
        let code = bodies(
            "int Four() { return 4; } int Twice(int a) { return a + a; } int Add(int a, int b) { return a + b; } \
             int Use() { return Four(); } int UseTwice() { return Twice(3); } int UseAdd() { return Add(1, 2); }",
        );
        // `Use` holds Four's body (no call), `UseTwice` calls `Twice` (its parameter is read twice).
        assert_eq!(code["Use"], code["Four"]);
        assert!(code["UseTwice"].contains(&0x41), "{:02x?}", code["UseTwice"]);
        assert!(!code["UseAdd"].contains(&0x41), "{:02x?}", code["UseAdd"]);
    }

    /// A store to a declared local not followed by its load blocks inlining (`lv = ""; ...`).
    #[test]
    fn a_local_store_blocks_inlining() {
        let code = bodies("int Keep(int a) { int lv; lv = 2; return a; } int Use() { return Keep(1); }");
        assert!(code["Use"].contains(&0x41), "{:02x?}", code["Use"]);
    }

    /// 0x1feaaa0: `if (c) { return true; } else { return false; }` compiles to `return c` (no jump), so the body is
    /// inlined (the engine's libNtve_gf_ConvertStringToBoolean); the reverse order keeps its jump.
    #[test]
    fn if_returning_true_then_false_returns_the_condition() {
        let code = bodies(
            "bool Is(int a) { if (a == 1) { return true; } else { return false; } }              bool Not(int a) { if (a == 1) { return false; } else { return true; } }              bool UseIs() { return Is(2); } bool UseNot() { return Not(2); }",
        );
        assert!(!code["Is"].contains(&0x48), "{:02x?}", code["Is"]);
        assert!(!code["UseIs"].contains(&0x41), "{:02x?}", code["UseIs"]);
        assert!(code["UseNot"].contains(&0x41), "{:02x?}", code["UseNot"]);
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
