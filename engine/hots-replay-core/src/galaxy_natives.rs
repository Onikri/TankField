//! Galaxy natives that change units, run effects or draw the RNG for map scripts (Base98785): the natives' own code,
//! with the engine below them behind host traits.
//!
//! [сессия sim-host, 2026-12-03] Sources:
//! - machine code of the interpreter's handlers and of the implementations (`decomp/scripts/dis_func.py`; handler and
//!   implementation of each native from `galaxy_natives.py`): `RandomInt` `0x200077e` -> `0x2067bc0`, `UnitCreate`
//!   `0x2004d32` -> `0x204dd40` -> `0x205dfd0`, `PlayerCreateEffectPoint` `0x200237c` -> `0x20bce70` -> `0x20bcf90`,
//!   `UnitSetOwner` `0x2004fd5` -> `0x2055d80`, `UnitCreateEffectUnitWithSource` `0x2005806` -> `0x204dfc0` ->
//!   `0x204ee00`;
//! - names: the error texts these functions pass (`sUnitCreate`, `inUnitType`, `inPos`, `ErrorUnitTypeInvalid`,
//!   `ErrorInvalidPosition`, `UnitSetOwner`, `PlayerEffectPoint`, `effect`, `target`, the assertion of
//!   `UnitCreateEffectUnitWithSource`) and the Galaxy constants as the engine registers them (`0xaee970(name, len,
//!   value)` in `0xaee9d0`): `c_unitCreateConstruct` 1, `c_unitCreateIgnorePlacement` 2, `c_unitCreateIgnoreIslands`
//!   4, `c_gameCatalogAbil` 0, `c_gameCatalogBehavior` 13, `c_gameCatalogEffect` 29;
//! - the angle conversion of `0x204dd40`: vectors computed by the game's own instructions
//!   (`decomp/scripts/native_angle_oracle.py`, sample `testdata/native_angle_98785.txt`);
//! - checked call by call on a trace of loops 8016-8025 of snapshot_07 with the implementations' pages traced (and
//!   not the interpreter's): `snapshot_host.py --trace-step 8016:8025 --trace-region
//!   ac0000:ac2000,204d000:2060000,2067000:2068000,20bc000:20be000,20dd000:20de000`, cut by
//!   `decomp/scripts/native_fixture.py` (`testdata/natives_98785_snapshot07.txt`).
//!
//! What the trace shows: the natives are thin. The RNG and the unit grid change below them, in the engine:
//! the effect run `0xb2f150` (`PlayerCreateEffectPoint`: RNG and grid; `UnitCreateEffectUnitWithSource`: RNG, 20 of 20
//! calls), the unit creation `0x996c50` (`UnitCreate`: RNG and grid) and the owner change `0x9bbf40`
//! (`UnitSetOwner`). Those stay with the host here.
//!
//! Arguments: the interpreter's handler reads them below its stack pointer `rdi`, the first argument nearest:
//! argument `i` (from 0) at `[rdi - 4 * (i + 1)]` (e.g. `UnitCreate`: count `[rdi - 4]`, unit type `[rdi - 8]`, ...,
//! creator `[rdi - 0x1c]`). [`native_arg`] reads them the same way.

use crate::random::{EngineRandom, RandomTable, GALAXY_STREAM, STREAM_COUNT};

/// A call as the trace sees it: (return address, target), image RVAs; return address 0 = a tail jump.
pub type Call = (u32, u32);

/// Argument `index` of a native from the interpreter's stack (`stack` ends at the handler's `rdi`).
pub fn native_arg(stack: &[u32], index: usize) -> Option<u32> {
    stack.len().checked_sub(index + 1).map(|i| stack[i])
}

/// Players a native accepts: `cmp reg, 0xf; ja error` in every native here.
pub const MAX_PLAYER: u32 = 15;

/// `c_unitCreate*` flags (registered by the engine, see the module head).
pub const UNIT_CREATE_CONSTRUCT: u32 = 1;
pub const UNIT_CREATE_IGNORE_PLACEMENT: u32 = 2;
pub const UNIT_CREATE_IGNORE_ISLANDS: u32 = 4;

/// `c_gameCatalog*` values `UnitCreateEffectUnitWithSource` accepts for its source (-1 = none).
pub const CATALOG_NONE: i32 = -1;
pub const CATALOG_ABIL: i32 = 0;
pub const CATALOG_BEHAVIOR: i32 = 13;
pub const CATALOG_EFFECT: i32 = 29;

/// `0x204dfc0`: `lea eax, [r9 + 1]; cmp eax, 0x1e; ja error; bt 0x40004003, eax; jae error`.
pub fn source_catalog_allowed(catalog: i32) -> bool {
    let k = catalog.wrapping_add(1) as u32;
    k <= 0x1e && (0x4000_4003u32 >> k) & 1 != 0
}

/// The assertion text `UnitCreateEffectUnitWithSource` reports for another catalog (`0x29b5670`).
pub const SOURCE_CATALOG_ASSERT: &str =
    "inCatalog == -1 || inCatalog == e_gameCatalogAbil || inCatalog == e_gameCatalogBehavior || inCatalog == e_gameCatalogEffect";

/// `0x204dd40`: a Galaxy angle (fixed point, degrees << 12) as the engine's angle (a turn = `1 << 15`), turned by a
/// quarter: `q = trunc(angle / 45)` (multiplier `0xb60b60b7`), then `((q + 0x1fff) << 17 >> 17) + 1`. 0 degrees ->
/// `0x2000`, 90 -> `0x4000`, 180 -> `-0x2000`.
pub fn unit_create_angle(galaxy: i32) -> i32 {
    let high = ((i64::from(galaxy) * i64::from(0xb60b_60b7u32 as i32)) >> 32) as i32;
    let q = high.wrapping_add(galaxy) >> 5;
    let rounded = q.wrapping_add(0x1fff).wrapping_add((q as u32 >> 31) as i32);
    (rounded << 17 >> 17).wrapping_add(1)
}

/// Galaxy `RandomInt(min, max)`: `0x2067bc0` takes the stream `0xb61e60(11)` and tail-jumps into `0x1f1d530(min,
/// max + 1, stream)` ([`EngineRandom::random_int`]). Arguments: min `[rdi - 4]`, max `[rdi - 8]`.
pub fn random_int(streams: &mut [EngineRandom; STREAM_COUNT], table: &RandomTable, min: i32, max: i32) -> i32 {
    streams[GALAXY_STREAM].random_int(table, min, max)
}

/// A value an error report prints next to the native's name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArgText {
    /// `0x2814b0`: an int.
    Int(i32),
    /// `0x281560`: a string / handle argument as the interpreter names it.
    Handle(u32),
}

/// The script errors of these natives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScriptError {
    /// `0xa90850` + `0xacafb0`: an int argument outside `[min, max]` (texts: function, value, min, max).
    OutOfRange { function: &'static str, value: i32, min: i32, max: i32 },
    /// `0xa90660` + `0xacaf10`: a bad argument (texts: function, value, parameter or condition).
    BadArgument { function: &'static str, value: ArgText, detail: &'static str },
    /// `0x7c19e0` + `0x283600` + `0xa903a0`: a game message (text id, the token replaced in it).
    Message { text: &'static str, token: &'static str },
}

/// A Galaxy point: the handle table slot `[0x4020980] + (handle & 0xffff) * 16` must have type `+6 == 0xc` and an
/// object `+8`; (x, y) are decoded from the object's `+0x14` by the decoder of the image's codec variant
/// `[0x3366118]` ([`POINT_DECODERS`]); `z` is its `+0x20` (the point's height).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScriptPoint {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

/// Point decoders by codec variant (jump tables `0x205e9f0` / `0x20bd598`); a variant above 15 leaves (0, 0).
pub const POINT_DECODERS: [u32; 16] = [
    0x314c30, 0x314cd0, 0x314d80, 0x314e30, 0x314ed0, 0x314f70, 0x315020, 0x3150c0, 0x315170, 0x315220, 0x3152c0,
    0x315360, 0x315410, 0x3154b0, 0x315550, 0x315600,
];

/// What every native here asks of the engine.
pub trait NativeHost {
    /// The text of a Galaxy string handle, as `0x1ff6c20(handle, &holder)` gives it: handle 0 = none; 1 = the empty
    /// string (`0x263ff08`, nothing held); otherwise the slot `0x4020990 + (handle & 0xffff) * 16` must carry the
    /// handle's high half (`+0`) and an object (`+8`) of type 0x11 (`vt + 0x20`), which the holder then references
    /// (`0x47c3e0`). Catalog ids (unit types, effects, sources) are passed to these natives as such strings.
    type Str;
    type Unit: Copy;
    fn string(&mut self, handle: u32) -> Option<Self::Str>;
    /// The holder dropped at the end of the native: `vt + 0x18` of the held object (no call for the empty string).
    fn release_string(&mut self, string: Self::Str);
    /// `0x64bfe0(&handle)`: the unit of a unit handle.
    fn unit(&mut self, handle: u32) -> Option<Self::Unit>;
    /// The point of a point handle (see [`ScriptPoint`]).
    fn point(&mut self, handle: u32) -> Option<ScriptPoint>;
    fn report(&mut self, error: ScriptError);
}

// ---------------------------------------------------------------------------------------------------------------
// UnitSetOwner

/// What `UnitSetOwner` needs besides [`NativeHost`].
pub trait OwnerHost: NativeHost {
    /// `0x9bbf40(unit, player, change_color, 1)` (tail jump).
    fn set_owner(&mut self, unit: Self::Unit, player: u8, change_color: bool);
}

/// `UnitSetOwner(unit, player, changeColor)` (`0x2055d80`; arguments `[rdi - 4]` by address, `[rdi - 8]`,
/// byte `[rdi - 0xc]`): a dead handle does nothing; the player is checked after the unit.
pub fn unit_set_owner<H: OwnerHost>(host: &mut H, unit: u32, player: u32, change_color: bool) {
    let Some(unit) = host.unit(unit) else { return };
    if player > MAX_PLAYER {
        host.report(ScriptError::OutOfRange { function: "UnitSetOwner", value: player as i32, min: 0, max: 15 });
        return;
    }
    host.set_owner(unit, player as u8, change_color);
}

// ---------------------------------------------------------------------------------------------------------------
// Effects run by natives

/// The effect runs these natives make: an effect instance (`0x9b2bb0` over a context, `0x9b2ea0` releases it), its
/// source and target, and the run.
pub trait EffectHost: NativeHost {
    type Instance;
    /// The effect an id string names (`0x5df1f0(&effect, &holder)`).
    type Effect;
    fn effect(&mut self, id: &Self::Str) -> Self::Effect;
    /// `0x204dfc0`: a context on the unit (`+0 = 0`, `+8 = 0x10`, `0x63d3c0(+0x10)`, `+0x1c = 0x40000000`,
    /// `+0x20 = 0xf` (u16), `+0x22 = 0`, `0x63ef50(context, unit)`, `0xa22f20(context, unit)`), the instance
    /// `0x9b2bb0(&instance, &context, 1, 1, 1, 0)`, and the context released (`0x16046d0` when its count drops to 0).
    fn instance_on_unit(&mut self, unit: Self::Unit) -> Self::Instance;
    /// `0x20bcf90`: a context at a point of a player (`0x63d3c0`, `0x63ef80(context, player, player, &point)`, its
    /// copy `0x63d3c0` / `0x6474b0`, `0x63f2d0` when bit 6 of its `+0x20` is set, `0xa22f20`), the instance
    /// `0x9b2bb0(&instance, &copy, 1, 1, 1, 0)`, the copy released; the instance's source is then set from the context
    /// (`+0x268 += 1`, `0x6474b0` into `+0x58`, `+0x266 = 0`, `0xa234e0`). The context is kept until the run ends.
    fn instance_at_point(&mut self, player: u8, point: ScriptPoint) -> Self::Instance;
    /// `0x204dfc0`: `0xa22d00(instance, catalog, &holder)`: the instance's source (an id of `catalog`).
    fn set_source_entry(&mut self, instance: &mut Self::Instance, catalog: i32, source: &Self::Str);
    /// `0x204ee00`: `+0x268 += 1`, `0x63ef50(+0x58, unit)`, `+0x266 = 0`, `0xa234e0(instance)`.
    fn set_source_unit(&mut self, instance: &mut Self::Instance, unit: Self::Unit);
    /// `0x204ee00`: `+0x26c += 1`, `0x63ef50(+0xa8, unit)`, `+0x267 = 0`, `0xa23630(instance)`.
    fn set_target_unit(&mut self, instance: &mut Self::Instance, unit: Self::Unit);
    /// `0x20bcf90`: `+0x26c += 1`, `0x68fef0(+0xa8, &point)`, `+0x267 = 0`, `0xa23630(instance)`.
    fn set_target_point(&mut self, instance: &mut Self::Instance, point: ScriptPoint);
    /// `0xb2f150(&result, &effect, &instance)`: the effect runs now; the result word.
    fn run(&mut self, effect: &Self::Effect, instance: &Self::Instance) -> u32;
    /// Flag set (no native here sets it): `0xa24540`, `+0x10 |= 2`, `0xb30eb0`, the queued copy released
    /// (`0x646570` + `0x1a21c20(.., 0x18)`), `0x9b30b0`, `0x9b2ea0`.
    fn run_queued(&mut self, effect: &Self::Effect, instance: &Self::Instance) -> u32;
    /// `0x9b2ea0(&instance)`.
    fn release_instance(&mut self, instance: Self::Instance);
    /// `0x20bcf90`: the context of [`EffectHost::instance_at_point`] released (`0x16046d0` when its count drops to 0).
    fn release_point_context(&mut self);
    /// `0x7e46b0(height map, &out, &(x, y))`: the ground height (map `[0x34f0590]`, or `0x34f05a0` when unset).
    fn ground_height(&mut self, x: i32, y: i32) -> i32;
}

/// The result of a run that did not happen (`mov ebx, 1`).
pub const EFFECT_NOT_RUN: u32 = 1;

/// `0x204ee00(caster, effect id, &target handle, &instance, queued)`: runs an effect from a unit on a unit.
pub fn effect_on_unit<H: EffectHost>(
    host: &mut H,
    caster: Option<H::Unit>,
    effect: u32,
    target: u32,
    instance: &mut H::Instance,
    queued: bool,
) -> u32 {
    let Some(caster) = caster else { return EFFECT_NOT_RUN };
    let Some(id) = host.string(effect) else { return EFFECT_NOT_RUN };
    let effect = host.effect(&id);
    let result = match host.unit(target) {
        None => EFFECT_NOT_RUN,
        Some(target) => {
            host.set_source_unit(instance, caster);
            host.set_target_unit(instance, target);
            if queued { host.run_queued(&effect, instance) } else { host.run(&effect, instance) }
        }
    };
    host.release_string(id);
    result
}

/// `UnitCreateEffectUnitWithSource(unit, effect, target, catalog, source)` (`0x204dfc0`; arguments `[rdi - 4]` by
/// address, `[rdi - 8]`, `[rdi - 0xc]` by address, `[rdi - 0x10]`, `[rdi - 0x14]`).
pub fn unit_create_effect_unit_with_source<H: EffectHost>(
    host: &mut H,
    unit: u32,
    effect: u32,
    target: u32,
    catalog: i32,
    source: u32,
) {
    if !source_catalog_allowed(catalog) {
        host.report(ScriptError::BadArgument {
            function: "UnitCreateEffectUnitWithSource",
            value: ArgText::Int(catalog),
            detail: SOURCE_CATALOG_ASSERT,
        });
        return;
    }
    let Some(caster) = host.unit(unit) else { return };
    let mut instance = host.instance_on_unit(caster);
    let source = host.string(source);
    if let Some(source) = &source {
        host.set_source_entry(&mut instance, catalog, source);
    }
    effect_on_unit(host, Some(caster), effect, target, &mut instance, false);
    if let Some(source) = source {
        host.release_string(source);
    }
    host.release_instance(instance);
}

/// `PlayerCreateEffectPoint(player, effect, point)` (`0x20bce70` = `0x20bcf90(.., queued = false)`; arguments
/// `[rdi - 4]`, `[rdi - 8]`, `[rdi - 0xc]`): runs an effect of a player at a point (height: ground + the point's z).
pub fn player_create_effect_point<H: EffectHost>(host: &mut H, player: u32, effect: u32, point: u32, queued: bool) -> u32 {
    if player > MAX_PLAYER {
        host.report(ScriptError::OutOfRange { function: "PlayerEffectPoint", value: player as i32, min: 0, max: 15 });
        return EFFECT_NOT_RUN;
    }
    let Some(id) = host.string(effect) else {
        host.report(ScriptError::BadArgument {
            function: "PlayerEffectPoint",
            value: ArgText::Handle(effect),
            detail: "effect",
        });
        return EFFECT_NOT_RUN;
    };
    let effect = host.effect(&id);
    let result = match host.point(point) {
        None => {
            host.report(ScriptError::BadArgument {
                function: "PlayerEffectPoint",
                value: ArgText::Handle(point),
                detail: "target",
            });
            EFFECT_NOT_RUN
        }
        Some(p) => {
            let at = ScriptPoint { z: host.ground_height(p.x, p.y).wrapping_add(p.z), ..p };
            let mut instance = host.instance_at_point(player as u8, at);
            host.set_target_point(&mut instance, at);
            let result = if queued { host.run_queued(&effect, &instance) } else { host.run(&effect, &instance) };
            host.release_instance(instance);
            host.release_point_context();
            result
        }
    };
    host.release_string(id);
    result
}

// ---------------------------------------------------------------------------------------------------------------
// UnitCreate

/// The creation parameters `0x205dfd0` builds on its stack at `rsp + 0x40` and hands to `0x996c50`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitCreateParams {
    /// `+0`, `+4`: the position (set per unit; `0x7fffffff` before).
    pub x: i32,
    pub y: i32,
    /// `+8`: the engine angle ([`unit_create_angle`]; `0x7fffffff` before).
    pub angle: i32,
    /// `+0x10`: the unit type reference (`0x201a3e0`); `0x10` = none (a reference below 0x20 is not counted).
    pub unit_type: u64,
    /// `+0x18`: 3 with [`UNIT_CREATE_CONSTRUCT`], else 4 (the initial 0x204 / 0x203 with bit 9 cleared).
    pub mode: u32,
    /// `+0x20`: 0; `+0x24`, `+0x28`, `+0x2c`: 0x1000 each; `+0x30`: 0xff (u16).
    pub word_20: u32,
    pub words_24: [u32; 3],
    pub word_30: u16,
    /// `+0x50`: the creator unit (`*arg7`).
    pub creator: u32,
}

impl UnitCreateParams {
    /// `0x205dfd0` before the checks (with `0x9b2e40(&params + 0x38, 1)` for the part at `+0x38`).
    pub fn new(flags: u32, creator: u32) -> Self {
        let mode = if flags & UNIT_CREATE_CONSTRUCT != 0 { 0x203 } else { 0x204 } & !0x200;
        Self {
            x: 0x7fff_ffff,
            y: 0x7fff_ffff,
            angle: 0x7fff_ffff,
            unit_type: 0x10,
            mode,
            word_20: 0,
            words_24: [0x1000; 3],
            word_30: 0xff,
            creator,
        }
    }
}

/// A unit group as `0x205dfd0` fills it (object of 0x40 bytes).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UnitGroup {
    /// `+8`: the handle the native returns.
    pub handle: u32,
    /// `+0x10`: bit `(tag >> 22) & 63` set per unit added.
    pub filter: u64,
    /// `+0x18` count, `+0x20` capacity (grown by `0x64ed80`), `+0x28` array: unit tags.
    pub units: Vec<u32>,
    /// `+0x38`: index in the list of [`GroupRegistry`]; -1 = not listed yet.
    pub listed: i32,
}

/// Globals `0x205dfd0` updates when it adds a unit to a group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupRegistry {
    /// `0x3676570 + (tag >> 22)`: u8 per unit slot, `+= 1` for every group the unit is added to (wraps).
    pub unit_groups: Vec<u8>,
    /// `[0x2f72330]` (count `[0x2f72320]`, capacity `[0x2f72328]`): groups listed (growth by `0x24bce0` /
    /// `0x280320`, the step `[0x2f7232c] & 0x7fffffff`; not modelled).
    pub listed: Vec<u32>,
}

impl Default for GroupRegistry {
    fn default() -> Self {
        Self { unit_groups: vec![0; 1024], listed: Vec::new() }
    }
}

impl GroupRegistry {
    /// The inline add of `0x205dfd0` (`0x205e6b3..0x205e7ba`).
    pub fn add(&mut self, group: &mut UnitGroup, tag: u32) {
        group.units.push(tag);
        let slot = (tag >> 22) as usize;
        group.filter |= 1u64 << (slot & 63);
        self.unit_groups[slot] = self.unit_groups[slot].wrapping_add(1);
        if group.listed == -1 {
            group.listed = self.listed.len() as i32;
            self.listed.push(group.handle);
        }
    }
}

/// What `UnitCreate` needs besides [`NativeHost`].
pub trait UnitCreateHost: NativeHost {
    /// Placement data from `0xa41d80(&info, &params.unit_type, 0)` (released at the end, `0x16046d0` when its count
    /// drops to 0).
    type Placement;
    /// A group from the free list `[0x3676568]` (else `0x136f010(0x40)` + `0xae3190`), then `0x1ff7280(group)` and
    /// `vt + 0x50` of the group.
    fn new_group(&mut self) -> UnitGroup;
    /// `0x9fafd0()` `+0x2c` (the script's last created unit).
    fn set_last_created_unit(&mut self, tag: u32);
    /// `0x9fd640(0x9fafd0() + 0x38, handle)` (the script's last created unit group).
    fn set_last_created_group(&mut self, handle: u32);
    /// `0x9b2e40(&params + 0x38, 1)`.
    fn init_params(&mut self, params: &mut UnitCreateParams);
    /// `0x5e2530(&creator slot, &holder)` + `0x201a3e0(&params.unit_type, .., &player, 0)`: the unit type reference
    /// for this player.
    fn resolve_unit_type(&mut self, params: &mut UnitCreateParams, unit_type: &Self::Str, player: u8);
    /// `0x980ca0(&point)`: inside the playable area.
    fn in_bounds(&mut self, x: i32, y: i32) -> bool;
    /// `0xa41d80(&info, &params.unit_type, 0)`; its flags word `+0x34`.
    fn placement(&mut self, params: &UnitCreateParams) -> (Self::Placement, u16);
    fn set_placement_flags(&mut self, placement: &mut Self::Placement, flags: u16);
    /// `0xa44200(&out, &point, &info)`: a free spot near the point (written back into it); false = none (`[out] != 0`).
    fn find_placement(&mut self, x: &mut i32, y: &mut i32, placement: &Self::Placement) -> bool;
    /// `0x996c50(&params)`: the unit's tag (`unit + 0x10`), or none when it could not be made (type / unit limits).
    fn create_unit(&mut self, params: &UnitCreateParams) -> Option<u32>;
    fn release_placement(&mut self, placement: Self::Placement);
    /// `0x9b2ea0(&params + 0x38)` and the unit type reference released (`0x16046d0` when its count drops to 0).
    fn release_params(&mut self, params: UnitCreateParams);
    fn registry(&mut self) -> &mut GroupRegistry;
}

/// Arguments of `UnitCreate` (handler `0x2004d32`: `[rdi - 4]` .. `[rdi - 0x1c]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnitCreateArgs {
    pub count: i32,
    /// string id of the unit type
    pub unit_type: u32,
    pub flags: u32,
    pub player: u32,
    /// point handle
    pub point: u32,
    /// Galaxy angle (fixed, degrees)
    pub angle: i32,
    /// creator unit (passed by address)
    pub creator: u32,
}

/// `UnitCreate` (`0x204dd40` -> `0x205dfd0`): makes up to `count` units and returns the group holding them. The
/// group becomes the script's last created group before any check (so an error returns an empty group) and again
/// at the end; every unit made becomes the last created unit. Placement is searched per unit unless
/// [`UNIT_CREATE_IGNORE_PLACEMENT`]; the first failure (no spot, or the engine refused the unit) ends the loop.
pub fn unit_create<H: UnitCreateHost>(host: &mut H, args: UnitCreateArgs) -> UnitGroup {
    let mut group = host.new_group();
    host.set_last_created_unit(0);
    host.set_last_created_group(group.handle);
    let mut params = UnitCreateParams::new(args.flags, args.creator);
    host.init_params(&mut params);
    if args.player > MAX_PLAYER {
        host.report(ScriptError::OutOfRange { function: "sUnitCreate", value: args.player as i32, min: 0, max: 15 });
        host.release_params(params);
        return group;
    }
    let Some(unit_type) = host.string(args.unit_type) else {
        host.report(ScriptError::BadArgument {
            function: "sUnitCreate",
            value: ArgText::Handle(args.unit_type),
            detail: "inUnitType",
        });
        host.release_params(params);
        return group;
    };
    host.resolve_unit_type(&mut params, &unit_type, args.player as u8);
    if params.unit_type & !0x1f == 0 {
        host.report(ScriptError::Message { text: "ErrorUnitTypeInvalid", token: "TYPE" });
    } else if let Some(point) = host.point(args.point) {
        if !host.in_bounds(point.x, point.y) {
            host.report(ScriptError::Message { text: "ErrorInvalidPosition", token: "LOC" });
        } else {
            params.angle = unit_create_angle(args.angle);
            let (mut placement, mut flags) = host.placement(&params);
            flags &= !1;
            if args.flags & UNIT_CREATE_IGNORE_ISLANDS != 0 {
                flags &= !0x10;
            }
            host.set_placement_flags(&mut placement, flags);
            for _ in 0..args.count.max(0) {
                let (mut x, mut y) = (point.x, point.y);
                if args.flags & UNIT_CREATE_IGNORE_PLACEMENT == 0 && !host.find_placement(&mut x, &mut y, &placement) {
                    break;
                }
                params.x = x;
                params.y = y;
                let Some(tag) = host.create_unit(&params) else { break };
                host.registry().add(&mut group, tag);
                host.set_last_created_unit(tag);
            }
            host.set_last_created_group(group.handle);
            host.release_placement(placement);
        }
    } else {
        host.report(ScriptError::BadArgument {
            function: "sUnitCreate",
            value: ArgText::Handle(args.point),
            detail: "inPos",
        });
    }
    host.release_string(unit_type);
    host.release_params(params);
    group
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn angle_matches_the_game_code() {
        let text = include_str!("../testdata/native_angle_98785.txt");
        let mut n = 0;
        for line in text.lines().filter(|l| l.starts_with("angle ")) {
            let mut f = line.split_whitespace().skip(1).map(|v| u32::from_str_radix(v, 16).unwrap());
            let (input, output) = (f.next().unwrap(), f.next().unwrap());
            assert_eq!(unit_create_angle(input as i32) as u32, output, "angle {input:x}");
            n += 1;
        }
        assert!(n > 2000, "{n}");
        assert_eq!((unit_create_angle(0), unit_create_angle(90 << 12), unit_create_angle(180 << 12)), (0x2000, 0x4000, -0x2000));
    }

    /// The full vector file: `NATIVE_ANGLE=<native_angle_oracle.py output>`.
    #[test]
    fn angle_matches_a_full_vector_file() {
        let Ok(path) = std::env::var("NATIVE_ANGLE") else { return };
        for line in std::fs::read_to_string(path).unwrap().lines() {
            let mut f = line.split_whitespace().skip(1).map(|v| u32::from_str_radix(v, 16).unwrap());
            let (input, output) = (f.next().unwrap(), f.next().unwrap());
            assert_eq!(unit_create_angle(input as i32) as u32, output, "angle {input:x}");
        }
    }

    #[test]
    fn catalogs_and_arguments() {
        let allowed: Vec<i32> = (-3..40).filter(|&c| source_catalog_allowed(c)).collect();
        assert_eq!(allowed, vec![CATALOG_NONE, CATALOG_ABIL, CATALOG_BEHAVIOR, CATALOG_EFFECT]);
        assert!(!source_catalog_allowed(i32::MAX) && !source_catalog_allowed(i32::MIN));
        let stack = [9, 7, 5, 3]; // rdi points past 3: first argument [rdi - 4]
        assert_eq!((native_arg(&stack, 0), native_arg(&stack, 3), native_arg(&stack, 4)), (Some(3), Some(9), None));
        assert_eq!(UnitCreateParams::new(0, 0).mode, 4);
        assert_eq!(UnitCreateParams::new(UNIT_CREATE_CONSTRUCT, 0).mode, 3);
    }

    // -------------------------------------------------------------------------------------------------------------
    // Call-by-call check against the trace: a recorder host writes down the calls the machine code makes for each
    // host step (return address, target) and answers from what the trace shows.

    struct Native {
        loop_: u32,
        name: String,
        rcx: u64,
        rdx: u64,
        r8: u64,
        calls: Vec<Call>,
        rng: Vec<bool>,
        grid: Vec<bool>,
    }

    fn parse(text: &str) -> Vec<Native> {
        let mut out = Vec::new();
        for line in text.lines().filter(|l| l.starts_with("native ")) {
            let mut parts = line.split_whitespace().skip(1);
            let loop_ = parts.next().unwrap().parse().unwrap();
            let name = parts.next().unwrap().to_string();
            let mut reg = || u64::from_str_radix(parts.next().unwrap(), 16).unwrap();
            let (rcx, rdx, r8) = (reg(), reg(), reg());
            let (mut calls, mut rng, mut grid) = (Vec::new(), Vec::new(), Vec::new());
            for item in parts {
                let mut f = item.split(':');
                let site = u32::from_str_radix(f.next().unwrap(), 16).unwrap();
                let target = u32::from_str_radix(f.next().unwrap(), 16).unwrap();
                let flags: Vec<&str> = f.collect();
                calls.push((site, target));
                rng.push(flags.contains(&"R"));
                grid.push(flags.contains(&"G"));
            }
            out.push(Native { loop_, name, rcx, rdx, r8, calls, rng, grid });
        }
        out
    }

    /// Which native's code the recorder plays, for the return addresses.
    #[derive(Clone, Copy, PartialEq)]
    enum Site {
        UnitCreate,
        EffectWithSource,
        /// `0x204ee00` alone (the full-trace fixtures)
        EffectOnUnit,
        EffectPoint,
        SetOwner,
    }

    struct Recorder {
        site: Site,
        calls: Vec<Call>,
        /// the traced call list: answers (found / made / ...) are read from it
        traced: Vec<Call>,
        variant: usize,
        reported: Vec<ScriptError>,
        registry: GroupRegistry,
        /// target of the group's `vt + 0x50` and of the holder's `vt + 0x18` (indirect calls)
        group_reset: u32,
        holder_release: u32,
    }

    impl Recorder {
        fn new(site: Site, traced: &[Call]) -> Self {
            let target_at = |s: u32| traced.iter().find(|c| c.0 == s).map_or(0, |c| c.1);
            let decoder = traced.iter().find(|c| POINT_DECODERS.contains(&c.1)).map(|c| c.1);
            Self {
                site,
                calls: Vec::new(),
                traced: traced.to_vec(),
                variant: decoder.map_or(0, |d| POINT_DECODERS.iter().position(|&x| x == d).unwrap()),
                reported: Vec::new(),
                registry: GroupRegistry::default(),
                group_reset: target_at(0x205e047),
                holder_release: [0x205e8d7, 0x20bd4c4, 0x204ef66, 0x204e106]
                    .iter()
                    .map(|&s| target_at(s))
                    .find(|&t| t != 0)
                    .unwrap_or(0x25d5a0),
            }
        }
        fn traced_has(&self, call: Call) -> bool {
            self.traced.contains(&call)
        }
        /// Number of calls of `call` recorded so far.
        fn made(&self, call: Call) -> usize {
            self.calls.iter().filter(|&&c| c == call).count()
        }
    }

    /// `0x204ee00` checked on the full-trace fixtures: a caster, the effect run on the target.
    pub(crate) fn check_effect_on_unit(run: &crate::trace_fixture::Run) {
        let traced = run.call_list();
        let mut r = Recorder::new(Site::EffectOnUnit, &traced);
        effect_on_unit(&mut r, Some(1), 0, 0, &mut (), false);
        crate::trace_fixture::assert_same_calls(&r.calls, &traced);
    }

    #[derive(Clone, Copy)]
    struct Str;

    impl NativeHost for Recorder {
        type Str = Str;
        type Unit = u32;
        fn string(&mut self, _: u32) -> Option<Str> {
            let (site, found) = match self.site {
                Site::UnitCreate => (0x205e113, self.traced_has((0x205e1de, 0x5e2530))),
                Site::EffectPoint => (0x20bcfdc, self.traced_has((0x20bd08e, 0x5df1f0))),
                Site::EffectWithSource if self.made((0x204e0b8, 0x1ff6c20)) == 0 => {
                    (0x204e0b8, self.traced_has((0x204e0d2, 0xa22d00)))
                }
                Site::EffectWithSource | Site::EffectOnUnit => (0x204ee4e, self.traced_has((0x204ee66, 0x5df1f0))),
                Site::SetOwner => unreachable!(),
            };
            self.calls.push((site, 0x1ff6c20));
            found.then_some(Str)
        }
        fn release_string(&mut self, _: Str) {
            let site = match self.site {
                Site::UnitCreate => 0x205e8d7,
                Site::EffectPoint => 0x20bd4c4,
                Site::EffectWithSource if self.made((0x204ef66, self.holder_release)) == 0
                    && self.made((0x204ee4e, 0x1ff6c20)) == 1 => 0x204ef66,
                Site::EffectWithSource => 0x204e106,
                Site::EffectOnUnit => 0x204ef66,
                Site::SetOwner => unreachable!(),
            };
            self.calls.push((site, self.holder_release));
        }
        fn unit(&mut self, _: u32) -> Option<u32> {
            let site = match self.site {
                Site::SetOwner => 0x2055d98,
                Site::EffectWithSource if self.made((0x204e009, 0x64bfe0)) == 0 => 0x204e009,
                Site::EffectWithSource | Site::EffectOnUnit => 0x204ee6e,
                _ => unreachable!(),
            };
            self.calls.push((site, 0x64bfe0));
            Some(1)
        }
        fn point(&mut self, _: u32) -> Option<ScriptPoint> {
            let (table, ok) = match self.site {
                Site::UnitCreate => (0x205e9f0, self.traced_has((0x205e474, 0x980ca0))),
                Site::EffectPoint => (0x20bd598, self.traced_has((0x20bd1ea, 0x7e46b0))),
                _ => unreachable!(),
            };
            // return addresses of the 16 decoder calls (jump table entries in order, see POINT_DECODERS)
            let sites: [u32; 16] = if table == 0x205e9f0 {
                [0x205e3a7, 0x205e3b6, 0x205e3c5, 0x205e3d4, 0x205e3e3, 0x205e3f2, 0x205e3fe, 0x205e40a, 0x205e416,
                 0x205e422, 0x205e42e, 0x205e43a, 0x205e446, 0x205e452, 0x205e45e, 0x205e46a]
            } else {
                [0x20bd0ea, 0x20bd0f9, 0x20bd108, 0x20bd117, 0x20bd126, 0x20bd135, 0x20bd141, 0x20bd14d, 0x20bd159,
                 0x20bd165, 0x20bd171, 0x20bd17d, 0x20bd189, 0x20bd195, 0x20bd1a1, 0x20bd1ad]
            };
            if ok {
                self.calls.push((sites[self.variant], POINT_DECODERS[self.variant]));
            }
            ok.then_some(ScriptPoint::default())
        }
        fn report(&mut self, error: ScriptError) {
            self.reported.push(error);
        }
    }

    impl OwnerHost for Recorder {
        fn set_owner(&mut self, _: u32, _: u8, _: bool) {
            self.calls.push((0, 0x9bbf40));
        }
    }

    impl EffectHost for Recorder {
        type Instance = ();
        type Effect = ();
        fn effect(&mut self, _: &Str) {
            let site = if self.site == Site::EffectPoint { 0x20bd08e } else { 0x204ee66 };
            self.calls.push((site, 0x5df1f0));
        }
        fn instance_on_unit(&mut self, _: u32) {
            self.calls.extend([(0x204e030, 0x63d3c0), (0x204e054, 0x63ef50), (0x204e061, 0xa22f20), (0x204e081, 0x9b2bb0)]);
            if self.traced_has((0x204e09f, 0x16046d0)) {
                self.calls.push((0x204e09f, 0x16046d0));
            }
        }
        fn instance_at_point(&mut self, _: u8, _: ScriptPoint) {
            self.calls.extend([(0x20bd209, 0x63d3c0), (0x20bd232, 0x63ef80), (0x20bd246, 0x63d3c0), (0x20bd26a, 0x6474b0)]);
            if self.traced_has((0x20bd291, 0x63f2d0)) {
                self.calls.push((0x20bd291, 0x63f2d0));
            }
            self.calls.extend([(0x20bd2a0, 0xa22f20), (0x20bd2bf, 0x9b2bb0)]);
            if self.traced_has((0x20bd2dd, 0x16046d0)) {
                self.calls.push((0x20bd2dd, 0x16046d0));
            }
            self.calls.extend([(0x20bd30e, 0x6474b0), (0x20bd32e, 0xa234e0)]);
        }
        fn set_source_entry(&mut self, _: &mut (), _: i32, _: &Str) {
            self.calls.push((0x204e0d2, 0xa22d00));
        }
        fn set_source_unit(&mut self, _: &mut (), _: u32) {
            self.calls.extend([(0x204ee93, 0x63ef50), (0x204eea2, 0xa234e0)]);
        }
        fn set_target_unit(&mut self, _: &mut (), _: u32) {
            self.calls.extend([(0x204eebe, 0x63ef50), (0x204eecd, 0xa23630)]);
        }
        fn set_target_point(&mut self, _: &mut (), _: ScriptPoint) {
            self.calls.extend([(0x20bd345, 0x68fef0), (0x20bd354, 0xa23630)]);
        }
        fn run(&mut self, _: &(), _: &()) -> u32 {
            let site = if self.site == Site::EffectPoint { 0x20bd3c4 } else { 0x204ef48 };
            self.calls.push((site, 0xb2f150));
            0
        }
        fn run_queued(&mut self, _: &(), _: &()) -> u32 {
            unreachable!("no native here queues")
        }
        fn release_instance(&mut self, _: ()) {
            let site = if self.site == Site::EffectPoint { 0x20bd3d0 } else { 0x204e119 };
            self.calls.push((site, 0x9b2ea0));
        }
        fn release_point_context(&mut self) {
            if self.traced_has((0x20bd3fb, 0x16046d0)) {
                self.calls.push((0x20bd3fb, 0x16046d0));
            }
        }
        fn ground_height(&mut self, _: i32, _: i32) -> i32 {
            self.calls.push((0x20bd1ea, 0x7e46b0));
            0
        }
    }

    impl UnitCreateHost for Recorder {
        type Placement = ();
        fn new_group(&mut self) -> UnitGroup {
            // a group from the free list makes no call; a new one: 0x136f010 + 0xae3190
            if self.traced_has((0x205e021, 0x136f010)) {
                self.calls.extend([(0x205e021, 0x136f010), (0x205e02e, 0xae3190)]);
            }
            self.calls.extend([(0x205e03e, 0x1ff7280), (0x205e047, self.group_reset)]);
            UnitGroup { handle: 0x1234, listed: -1, ..Default::default() }
        }
        fn set_last_created_unit(&mut self, _: u32) {
            let site = if self.made((0x205e04c, 0x9fafd0)) == 0 { 0x205e04c } else { 0x205e7c3 };
            self.calls.push((site, 0x9fafd0));
        }
        fn set_last_created_group(&mut self, _: u32) {
            if self.made((0x205e058, 0x9fafd0)) == 0 {
                self.calls.extend([(0x205e058, 0x9fafd0), (0x205e063, 0x9fd640)]);
            } else {
                self.calls.extend([(0x205e7da, 0x9fafd0), (0x205e7e5, 0x9fd640)]);
            }
        }
        fn init_params(&mut self, _: &mut UnitCreateParams) {
            self.calls.push((0x205e0b6, 0x9b2e40));
        }
        fn resolve_unit_type(&mut self, params: &mut UnitCreateParams, _: &Str, _: u8) {
            self.calls.extend([(0x205e1de, 0x5e2530), (0x205e1f5, 0x201a3e0)]);
            params.unit_type = if self.traced_has((0x205e218, 0x280b70)) { 0x10 } else { 0x1000 };
        }
        fn in_bounds(&mut self, _: i32, _: i32) -> bool {
            self.calls.push((0x205e474, 0x980ca0));
            self.traced_has((0x205e62e, 0xa41d80))
        }
        fn placement(&mut self, _: &UnitCreateParams) -> ((), u16) {
            self.calls.push((0x205e62e, 0xa41d80));
            ((), 0x11)
        }
        fn set_placement_flags(&mut self, _: &mut (), _: u16) {}
        fn find_placement(&mut self, _: &mut i32, _: &mut i32, _: &()) -> bool {
            self.calls.push((0x205e694, 0xa44200));
            let n = self.made((0x205e694, 0xa44200));
            // found while the trace has a unit created after this search
            self.traced.iter().filter(|&&c| c == (0x205e6a7, 0x996c50)).count() >= n
        }
        fn create_unit(&mut self, _: &UnitCreateParams) -> Option<u32> {
            self.calls.push((0x205e6a7, 0x996c50));
            let n = self.made((0x205e6a7, 0x996c50));
            (self.traced.iter().filter(|&&c| c == (0x205e7c3, 0x9fafd0)).count() >= n).then_some(0x0040_0001 * n as u32)
        }
        fn release_placement(&mut self, _: ()) {
            if self.traced_has((0x205e810, 0x16046d0)) {
                self.calls.push((0x205e810, 0x16046d0));
            }
        }
        fn release_params(&mut self, _: UnitCreateParams) {
            self.calls.push((0x205e9ae, 0x9b2ea0));
            if self.traced_has((0x205e9d3, 0x16046d0)) {
                self.calls.push((0x205e9d3, 0x16046d0));
            }
        }
        fn registry(&mut self) -> &mut GroupRegistry {
            &mut self.registry
        }
    }

    /// Plays one traced native and returns the calls its port makes.
    fn replay(native: &Native) -> Vec<Call> {
        match native.name.as_str() {
            "RandomInt" => {
                // 0x2067bc0: the stream 0xb61e60(11), then the tail jump 0x1f1d530 (the port: EngineRandom::random_int)
                vec![(0x2067bd8, 0xb61e60), (0, 0x1f1d530)]
            }
            "UnitSetOwner" => {
                let mut r = Recorder::new(Site::SetOwner, &native.calls);
                unit_set_owner(&mut r, 1, native.rdx as u32, native.r8 & 0xff != 0);
                assert!(r.reported.is_empty());
                r.calls
            }
            "UnitCreateEffectUnitWithSource" => {
                let mut r = Recorder::new(Site::EffectWithSource, &native.calls);
                // r9 (the catalog) is not logged: the trace took the allowed branch (no error calls)
                unit_create_effect_unit_with_source(&mut r, 1, native.rdx as u32, 2, CATALOG_NONE, 3);
                assert!(r.reported.is_empty());
                r.calls
            }
            "PlayerCreateEffectPoint" => {
                let mut r = Recorder::new(Site::EffectPoint, &native.calls);
                player_create_effect_point(&mut r, native.rcx as u32, native.rdx as u32, native.r8 as u32, false);
                assert!(r.reported.is_empty());
                r.calls
            }
            "UnitCreate" => {
                let mut r = Recorder::new(Site::UnitCreate, &native.calls);
                let args = UnitCreateArgs {
                    count: native.rcx as i32,
                    unit_type: native.rdx as u32,
                    flags: native.r8 as u32,
                    player: 0, // r9 is not logged: the trace took the valid branch
                    point: 0,
                    angle: 0,
                    creator: 0,
                };
                let group = unit_create(&mut r, args);
                assert!(r.reported.is_empty());
                let made = native.calls.iter().filter(|c| c.1 == 0x996c50).count();
                assert_eq!(group.units.len(), made);
                assert_eq!(group.listed, if made > 0 { 0 } else { -1 });
                r.calls
            }
            other => panic!("native {other} is not ported"),
        }
    }

    fn check(natives: &[Native]) -> std::collections::BTreeMap<String, usize> {
        let mut seen = std::collections::BTreeMap::new();
        for native in natives {
            assert_eq!(replay(native), native.calls, "loop {} {}", native.loop_, native.name);
            // the RNG and the unit grid change only in the engine below the native
            for (i, &(_, target)) in native.calls.iter().enumerate() {
                if native.rng[i] {
                    assert!([0xb2f150, 0x996c50].contains(&target), "loop {} {} RNG {target:x}", native.loop_, native.name);
                }
                if native.grid[i] {
                    assert!([0xb2f150, 0x996c50].contains(&target), "loop {} {} grid {target:x}", native.loop_, native.name);
                }
            }
            *seen.entry(native.name.clone()).or_insert(0) += 1;
        }
        seen
    }

    #[test]
    fn natives_match_the_traced_loops() {
        let natives = parse(include_str!("../testdata/natives_98785_snapshot07.txt"));
        let seen = check(&natives);
        assert_eq!(seen.get("UnitCreate"), Some(&1));
        assert_eq!(seen.get("PlayerCreateEffectPoint"), Some(&1));
        assert_eq!(seen.get("UnitSetOwner"), Some(&1));
        assert_eq!(seen.get("UnitCreateEffectUnitWithSource"), Some(&20));
        assert_eq!(seen.get("RandomInt"), Some(&7));
        // where the state changed in the trace
        let create = natives.iter().find(|n| n.name == "UnitCreate").unwrap();
        let i = create.calls.iter().position(|c| c.1 == 0x996c50).unwrap();
        assert!(create.rng[i] && create.grid[i]);
        assert_eq!(create.r8 as u32, UNIT_CREATE_IGNORE_PLACEMENT); // hence no 0xa44200 search
        let point = natives.iter().find(|n| n.name == "PlayerCreateEffectPoint").unwrap();
        let i = point.calls.iter().position(|c| c.1 == 0xb2f150).unwrap();
        assert!(point.rng[i] && point.grid[i]);
        for n in natives.iter().filter(|n| n.name == "UnitCreateEffectUnitWithSource") {
            let i = n.calls.iter().position(|c| c.1 == 0xb2f150).unwrap();
            assert!(n.rng[i] && !n.grid[i]);
        }
    }

    /// Branches the trace does not take, from the machine code.
    #[test]
    fn error_paths() {
        let mut r = Recorder::new(Site::SetOwner, &[]);
        unit_set_owner(&mut r, 1, 16, true);
        assert_eq!(r.calls, vec![(0x2055d98, 0x64bfe0)]);
        assert_eq!(r.reported, vec![ScriptError::OutOfRange { function: "UnitSetOwner", value: 16, min: 0, max: 15 }]);

        let mut r = Recorder::new(Site::EffectWithSource, &[]);
        unit_create_effect_unit_with_source(&mut r, 1, 2, 3, 1, 4);
        assert!(r.calls.is_empty());
        assert!(matches!(r.reported[..], [ScriptError::BadArgument { value: ArgText::Int(1), .. }]));

        let mut r = Recorder::new(Site::EffectPoint, &[]);
        assert_eq!(player_create_effect_point(&mut r, 16, 1, 2, false), EFFECT_NOT_RUN);
        assert!(r.calls.is_empty());
        let mut r = Recorder::new(Site::EffectPoint, &[]); // effect id unknown
        assert_eq!(player_create_effect_point(&mut r, 3, 1, 2, false), EFFECT_NOT_RUN);
        assert_eq!(r.calls, vec![(0x20bcfdc, 0x1ff6c20)]);
        assert_eq!(r.reported, vec![ScriptError::BadArgument { function: "PlayerEffectPoint", value: ArgText::Handle(1), detail: "effect" }]);

        let args = UnitCreateArgs { count: 2, unit_type: 5, flags: 0, player: 16, point: 0, angle: 0, creator: 0 };
        let mut r = Recorder::new(Site::UnitCreate, &[]);
        let group = unit_create(&mut r, args);
        assert!(group.units.is_empty());
        assert_eq!(r.reported, vec![ScriptError::OutOfRange { function: "sUnitCreate", value: 16, min: 0, max: 15 }]);
        assert_eq!(r.calls.last(), Some(&(0x205e9ae, 0x9b2ea0)));
        let mut r = Recorder::new(Site::UnitCreate, &[]); // unit type unknown
        unit_create(&mut r, UnitCreateArgs { player: 1, ..args });
        assert!(matches!(r.reported[..], [ScriptError::BadArgument { detail: "inUnitType", .. }]));

        // two units with placement searched: the second search finds no spot and ends the loop
        let traced = [(0x205e1de, 0x5e2530), (0x205e474, 0x980ca0), (0x205e62e, 0xa41d80), (0x205e6a7, 0x996c50),
                      (0x205e7c3, 0x9fafd0)];
        let mut r = Recorder::new(Site::UnitCreate, &traced);
        let group = unit_create(&mut r, UnitCreateArgs { player: 1, ..args });
        assert_eq!(group.units.len(), 1);
        assert_eq!(r.made((0x205e694, 0xa44200)), 2);
        assert_eq!(r.registry.listed, vec![0x1234]);
        assert_eq!(r.registry.unit_groups[1], 1);
    }

    #[test]
    fn group_registry_adds_like_the_inline_code() {
        let mut registry = GroupRegistry::default();
        let mut a = UnitGroup { handle: 7, listed: -1, ..Default::default() };
        let mut b = UnitGroup { handle: 8, listed: -1, ..Default::default() };
        registry.add(&mut a, 0x0100_0003); // slot 4
        registry.add(&mut a, 0x1100_0000); // slot 68 -> filter bit 4 again
        registry.add(&mut b, 0x0100_0003);
        assert_eq!((a.listed, b.listed), (0, 1));
        assert_eq!(registry.listed, vec![7, 8]);
        assert_eq!(a.filter, 1 << 4);
        assert_eq!((registry.unit_groups[4], registry.unit_groups[68]), (2, 1));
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
