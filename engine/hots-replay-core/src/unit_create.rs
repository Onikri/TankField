//! Units made and missiles launched (Base98785):
//! - `0xc4c400(&ctx, &effect, &out)`: the missile of `CEffectLaunchMissile` ([`missile_launch`]);
//! - `0x996c50(&spec)`: a unit made from a spec, with the limits checked ([`unit_new`]);
//! - `0x9b3d10(unit, &spec.ctx)`: the unit's actor, seeded by one draw of the engine's stream 12 ([`unit_actor`]).
//!
//! - `0x9badb0(unit, &spec)`: the unit's init ([`unit_init`]).
//! The spec is the one of `CEffectCreateUnit` (`0x60` bytes, see [`crate::effect_classes::effect_create_unit`]).

use crate::effect_classes::{LAUNCH_KIND, LAUNCH_KIND_GLOBAL};

/// The keys (image globals) of `0xa224e0` in `0xc4c400`, for the record's `+0x10` and `+0x78`.
pub const MISSILE_KEYS: [u32; 2] = [0x3762fd8, 0x3763008];
/// The units' pool (an image global) of `0x9909b0(pool, 1)` in `0x996c50`.
pub const UNIT_POOL: u32 = 0x2f3d470;
/// Engine stream of the actor's seed (`0xb61e60(0xc)` at `0x9b4003`).
pub const ACTOR_STREAM: u32 = 0xc;

/// Globals of the image read by `0x9badb0`: the 16 bytes heading the text record of `0x679f10`, the empty
/// text, a byte copied to the unit's `+0xf1`, the base of the unit slots (`0x9b8050`), the table of the point hash
/// ([`point_hash`]), the message keys (`0x1b7a800` .. or `0x1b7a930`), the flag of `0x9d4d50`, the object of `0x1cf0320`.
pub const UNIT_NAME_HEAD: u32 = 0x2656360;
pub const EMPTY_TEXT: u32 = 0x2f2f7d0;
pub const UNIT_F1: u32 = 0x26ec970;
pub const UNIT_SLOTS: u32 = 0x2f3d468;
pub const POINT_HASH_TABLE: u32 = 0x32c1c90;
pub const UNIT_MESSAGE_KEYS: [u32; 3] = [0x35c7b08, 0x35c7be0, 0x35c7b90];
pub const UNIT_9D4D50_FLAG: u32 = 0x35c8cd9;
pub const UNIT_1CF0320_OBJECT: u32 = 0x35c7c20;

/// The texts of the debug warnings (image addresses, lengths).
pub const MISSING_AMMO: (u32, u32) = (0x26f0aa0, 0x15); // GameDebug/MissingAmmo
pub const ABILITY_LIMIT: (u32, u32) = (0x26a8850, 0x1d); // GameDebug/AbilityLimitReached
pub const BEHAVIOR_LIMIT: (u32, u32) = (0x26a8870, 0x1e); // GameDebug/BehaviorLimitReached
pub const UNIT_LIMIT: (u32, u32) = (0x26a8890, 0x1a); // GameDebug/UnitLimitReached

/// The engine calls of the three functions. `ctx` is the context value (the engine passes `&ctx`, `ctx & ~1` is the
/// object), `effect` the effect handle (the engine passes `&effect`).
pub trait LaunchHost {
    fn read_u8(&mut self, at: u64) -> u8;
    fn read_u16(&mut self, at: u64) -> u16;
    fn read_u32(&mut self, at: u64) -> u32;
    fn read_u64(&mut self, at: u64) -> u64;
    fn write_u8(&mut self, at: u64, value: u8);
    fn write_u16(&mut self, at: u64, value: u16);
    fn write_u32(&mut self, at: u64, value: u32);
    fn write_u64(&mut self, at: u64, value: u64);
    /// The address of the image's global at `rva`.
    fn global(&mut self, rva: u32) -> u64;
    /// A local of the engine function (stack memory) of `bytes`: its address.
    fn local(&mut self, bytes: u32) -> u64;
    /// The effect's record: `[object + 0x70][effect & 0x1f]` (object = `effect & ~0x1f`).
    fn record(&mut self, effect: u64) -> u64;
    /// A handle released: below `0x20` none; else `lock add [(h & ~0x1f) + 0x78], -0x100`, `0x16046d0` at 0.
    fn release(&mut self, handle: u64);
    /// The debug warning of a text (`0x280b70`, `0x2f7bf0(.., 0x3a74d30, 3, 0x2f36778, ..)`, `0x2f8330`, `0x2819e0`,
    /// `0x2f7fe0`, `0x2f7c20`, `0x280220`): a log only.
    fn warning(&mut self, text: (u32, u32));

    // 0xc4c400
    /// `0xb504f0(&scope, ctx, at, &{0x263ff08, 0})`: a scope, ended by [`Self::end_scope`] (`0xb4fbe0`).
    fn b504f0(&mut self, ctx: u64, at: u64) -> u64;
    fn end_scope(&mut self, scope: u64);
    /// `0xa1f4d0(&out, ctx, at)`: the address of `out` (its handle at `+8`).
    fn a1f4d0(&mut self, ctx: u64, at: u64) -> u64;
    /// `0xa224e0(ctx & ~1, key, at)` (`key` the address of an image global).
    fn a224e0(&mut self, ctx: u64, key: u64, at: u64);
    /// `0x63f2d0(&target)`: its unit (0 = none).
    fn f63f2d0(&mut self, target: u64) -> u64;
    /// `0xc44b70(ctx & ~1, at)`: the unit of a target field (0 = none).
    fn c44b70(&mut self, ctx: u64, at: u64) -> u64;
    /// `0xa0fcf0(at, unit, &ctx)`.
    fn a0fcf0(&mut self, at: u64, unit: u64, ctx: u64);
    /// `0xb2f0c0(unit, &effect, &ctx)`.
    fn b2f0c0(&mut self, unit: u64, effect: u64, ctx: u64);
    /// `0x63d5c0(at)`.
    fn f63d5c0(&mut self, at: u64) -> u8;
    /// `0xa27800(unit, 0, flag, 0)`.
    fn a27800(&mut self, unit: u64, flag: u8) -> bool;
    /// `0x63cfa0(at, &slot)`: a value (`slot` gets an object released by its virtual `+0x18`).
    fn f63cfa0(&mut self, at: u64, slot: u64) -> u64;
    /// `0x1b7a780(&message, value, &ctx)`: the message's address.
    fn f1b7a780(&mut self, message: u64, value: u64, ctx: u64) -> u64;
    /// `0x1aba6d0(actor, &message)`.
    fn f1aba6d0(&mut self, actor: u64, message: u64);
    /// `0x9b2ea0(&context)`: a context released.
    fn f9b2ea0(&mut self, at: u64);
    /// `0x1b7b740(&message)`.
    fn f1b7b740(&mut self, message: u64);
    /// The virtual function at `offset` of an object's vtable, `(object)`.
    fn virtual_call(&mut self, object: u64, offset: u32) -> u64;
    /// `0xc1eca0(&ctx, unit)`.
    fn c1eca0(&mut self, ctx: u64, unit: u64);
    /// `0x9b2e40(&context, flag)`: a context made in place.
    fn f9b2e40(&mut self, at: u64, flag: u8);
    /// `0xa1e490(ctx & ~1, at)`: a byte (the level).
    fn a1e490(&mut self, ctx: u64, at: u64) -> u8;
    /// `0x201a3e0(&handle, link, &level, 0)`: the catalog handle of a link.
    fn f201a3e0(&mut self, handle: u64, link: u64, level: u64);
    /// `0x201a3a0(&handle, &out)`: an address.
    fn f201a3a0(&mut self, handle: u64, out: u64) -> u64;
    /// One of [`LAUNCH_KIND`] `(&out, at)`.
    fn launch_kind(&mut self, function: u32, out: u64, at: u64);
    /// `0xa20a50(ctx & ~1, &out, at)`: an address (the point, `x`, `y`: i32).
    fn a20a50(&mut self, ctx: u64, out: u64, at: u64) -> u64;
    /// `0x30d620(dx, dy)`: the facing of a direction.
    fn f30d620(&mut self, dx: i32, dy: i32) -> u32;
    /// `0x9b3010(&context, &ctx)`: a context copied.
    fn f9b3010(&mut self, at: u64, ctx: u64);
    /// `0x996c50(&spec)`: the unit made (0 = none), [`unit_new`].
    fn unit_new(&mut self, spec: u64) -> u64
    where
        Self: Sized,
    {
        unit_new(self, spec)
    }
    /// `0xb7e790(unit, &ctx, &out)`: the missile started.
    fn b7e790(&mut self, unit: u64, ctx: u64, out: u64);

    // 0x996c50
    /// `0x99fd40(&handle)`: the unit type (0 = none).
    fn f99fd40(&mut self, handle: u64) -> u64;
    /// `0xb13450()`, `0xa963c0()`: the room left for abilities, behaviors.
    fn b13450(&mut self) -> u32;
    fn a963c0(&mut self) -> u32;
    /// `0x9909b0(pool, n)`: a unit of the pool (0 = none).
    fn f9909b0(&mut self, pool: u64, n: u32) -> u64;
    /// `0x9badb0(unit, &spec)`: the unit's init, [`unit_init`].
    fn f9badb0(&mut self, unit: u64, spec: u64)
    where
        Self: Sized,
    {
        unit_init(self, unit, spec)
    }

    // 0x9badb0
    /// `0x679f10(&record, 0x53, &text)`.
    fn f679f10(&mut self, name: u64, n: u32, text: u64);
    /// `0x989880()`, `0x978080()`, `0x97ab00()`: the unit's `+0x94`, `+0x98`, `+0x9c`.
    fn f989880(&mut self) -> u32;
    fn f978080(&mut self) -> u32;
    fn f97ab00(&mut self) -> u32;
    /// `0x6fe8a0(&dst, &src)`: a catalog handle copied.
    fn f6fe8a0(&mut self, dst: u64, src: u64);
    /// `0xaabf10(unit, i)`.
    fn faabf10(&mut self, unit: u64, i: u32);
    /// `0x9b8050(slot, at)`.
    fn f9b8050(&mut self, slot: u64, at: u64);
    /// `0x99c120(unit, &handle)`.
    fn f99c120(&mut self, unit: u64, handle: u64);
    /// `0x9b8030(unit, i)`.
    fn f9b8030(&mut self, unit: u64, i: u32);
    /// `0x99c5e0(unit, flag)`.
    fn f99c5e0(&mut self, unit: u64, flag: u8);
    /// `0xae4930()`, `0xae81d0(object, n, &id)`.
    fn fae4930(&mut self) -> u64;
    fn fae81d0(&mut self, object: u64, n: u32, id: u64);
    /// `0x99e170(unit, 0)`.
    fn f99e170(&mut self, unit: u64, value: u32);
    fn fb7deb0(&mut self, unit: u64);
    fn fb898f0(&mut self, unit: u64);
    fn f99c960(&mut self, unit: u64);
    fn f99c9a0(&mut self, unit: u64);
    /// `0x1f1d4e0(&out, min, max, stream)` (`RandomFixed`): the address of `out`.
    fn f1f1d4e0(&mut self, out: u64, min: i32, max: i32, stream: u64) -> u64;
    /// `0x997f00(unit, facing, 0)`.
    fn f997f00(&mut self, unit: u64, facing: u32, value: u32);
    /// `0x9984d0(unit, &spec)`.
    fn f9984d0(&mut self, unit: u64, spec: u64);
    /// `0x1a282e0(dst, src, n)`.
    fn f1a282e0(&mut self, dst: u64, src: u64, n: u32);
    /// `0x9b3d10(unit, &spec.ctx)`, [`unit_actor`].
    fn f9b3d10(&mut self, unit: u64, ctx: u64)
    where
        Self: Sized,
    {
        unit_actor(self, unit, ctx)
    }
    /// `0x1ab87e0(actor, 1)`.
    fn f1ab87e0(&mut self, actor: u64, value: u8);
    /// `0x1b7a800(&message, &slot, key)`, `0x1b7a930(&message, &slot, key)`.
    fn f1b7a800(&mut self, message: u64, slot: u64, key: u64);
    fn f1b7a930(&mut self, message: u64, slot: u64, key: u64);
    /// `0x9b4280(unit, &message, flags bit 8, &spec.ctx, &spec + 0x24, spec byte +0x30, flags bit 0, flags bit 10,
    /// spec +0x1c)`.
    #[allow(clippy::too_many_arguments)]
    fn f9b4280(&mut self, unit: u64, message: u64, bit8: u8, ctx: u64, at: u64, b30: u8, bit0: u8, bit10: u8, n: u32);
    /// `0x9b4470(unit)` (0 = none), `0x1b1a610(object, 0)`.
    fn f9b4470(&mut self, unit: u64) -> u64;
    fn f1b1a610(&mut self, object: u64, value: u32);
    /// `0x9ba850(unit, &spec.flags)`.
    fn f9ba850(&mut self, unit: u64, flags: u64);
    fn f133f530(&mut self, unit: u64);
    fn fa16a40(&mut self, unit: u64);
    fn f133ed50(&mut self, unit: u64);
    fn f96fba0(&mut self, unit: u64);
    fn f99aac0(&mut self, unit: u64);
    /// `0xb761b0(unit + 0x208, unit)`, `0xb76650(unit + 0x208, unit, &handle, &type)`.
    fn fb761b0(&mut self, at: u64, unit: u64);
    fn fb76650(&mut self, at: u64, unit: u64, handle: u64, type_at: u64);
    /// `0xaa4ea0(unit + 0x140, type, unit)`, `0xaa4cb0(unit + 0x140, type + 0x178)`.
    fn faa4ea0(&mut self, at: u64, unit_type: u64, unit: u64);
    fn faa4cb0(&mut self, at: u64, from: u64);
    /// `0xa40340(unit, &handle, &type)`.
    fn fa40340(&mut self, unit: u64, handle: u64, type_at: u64);
    fn f9b6a60(&mut self, unit: u64);
    /// `0xbe0720(unit, turn)`.
    fn fbe0720(&mut self, unit: u64, turn: i32);
    fn f1abd490(&mut self, actor: u64);
    /// `0x1b7b370(&message, &slot, 1)`: the message's address; `0x9b44b0(unit, message)`.
    fn f1b7b370(&mut self, message: u64, slot: u64, value: u8) -> u64;
    fn f9b44b0(&mut self, unit: u64, message: u64);
    /// `0x9a8fa0(unit)`: the unit put in the grid ([`crate::unit_grid`]).
    fn f9a8fa0(&mut self, unit: u64);
    fn f99ebb0(&mut self, unit: u64, value: u32);
    fn f1cf3990(&mut self, unit: u64);
    /// `0xadd2b0(&spec + 0x50, &id, &spec + 0x40, &spec + 0x48)`.
    fn fadd2b0(&mut self, at: u64, id: u64, at40: u64, at48: u64);
    /// `0xa18470(1, unit byte +0x5e, &id)`.
    fn fa18470(&mut self, value: u32, player: u8, id: u64);
    /// `0x9d4d50(unit byte +0x44, 0)`, `0x9db5f0(object, &id)`.
    fn f9d4d50(&mut self, player: u8, value: u32) -> u64;
    fn f9db5f0(&mut self, object: u64, id: u64);
    /// `0x1cfff00(text, 0x2d, 0x2d, 0x29)`.
    fn f1cfff00(&mut self, text: u64, a: u32, b: u32, c: u32);
    /// `0x137f780()`, `0x1cf0320(object, value, &id, 4)`.
    fn f137f780(&mut self) -> u64;
    fn f1cf0320(&mut self, object: u64, value: u64, id: u64, n: u32);
    /// `0x992980(unit, i)`.
    fn f992980(&mut self, unit: u64, i: u32);

    // 0x9b3d10
    /// `0x1ab6c10()`: the actor.
    fn f1ab6c10(&mut self) -> u64;
    /// The warning of a model unit without a context (`0x9b3d8c`..`0x9b3fce`: `0x280b70`, `0x2f7bf0`, `0x2f8330`,
    /// `0x1c2ecf0`, `0x9b3c90`, `0x634460`, `0x1c2e970`, ...): a log only.
    fn model_warning(&mut self, unit: u64);
    /// `0x63ef50(at, unit)`, `0x63f170(at)`.
    fn f63ef50(&mut self, at: u64, unit: u64);
    fn f63f170(&mut self, at: u64);
    /// `0xb61e60(n)`: the engine's random stream `n`; `0x1f1cf40(stream)`: its next value
    /// ([`crate::random::EngineRandom::next`]).
    fn b61e60(&mut self, n: u32) -> u64;
    fn f1f1cf40(&mut self, stream: u64) -> u32;
    /// `0x1abe7d0(actor, seed)`, `0x1abe8d0(actor, seed)`.
    fn f1abe7d0(&mut self, actor: u64, seed: u32);
    fn f1abe8d0(&mut self, actor: u64, seed: u32);
    /// The actor's transform (`0x9b4033`..`0x9b41e5`, not ported; display side): `0x991190(unit, &t)` with `t`
    /// `{0, 0, 0, 0x1000}`, the guard of `[0x3008804]`, float math on `t` (`[0x264262c]`, `[0x263ffc8]`,
    /// `[0x2649f94]`), `0x1a282e0(&q, &hash, 0xc)`, `0x1abe6d0(actor, &q, 1)`.
    fn actor_transform(&mut self, unit: u64);
    /// `0x6344a0(&slot, value)`.
    fn f6344a0(&mut self, slot: u64, value: u64);
    /// `0x1b7a9c0(&message, &slot)`: the message's address.
    fn f1b7a9c0(&mut self, message: u64, slot: u64) -> u64;
}

/// `0xc4c400(&ctx, &effect, &out)`, the missile of `CEffectLaunchMissile` (`0xc4b620`), in the scopes of the
/// record's `+0x10` (launch) and `+0x78` (impact): the launch unit (`0xc44b70` on `+0x10`) gets `0xa0fcf0`, the
/// impact unit (on `+0x78`) `0xb2f0c0`; unless the owner's target unit (its `+0x2a8` bit 6, `0x63f2d0` on `+0x288`)
/// has `+0x14e` bit 5 or the impact unit bit 6, the object's `+0x148` (1: a message to the impact unit's actor when
/// `0xa27800` refuses; 2: `0xc1eca0`). The spec of the ammo unit (object `+0x138` with the level `0xa1e490`) is made
/// at the launch point (the launch unit's by the kind's function, or `0xa20a50`), facing as the launch unit or toward
/// the impact point (`0x30d620`), by `0x996c50`; without an ammo link the launch unit itself is the missile. The
/// missile then starts (`0xb7e790`).
pub fn missile_launch<H: LaunchHost>(h: &mut H, ctx: u64, effect: u64, out: Option<u64>) {
    let c = ctx & !1;
    let object = effect & !0x1f;
    let record = h.record(effect);
    let launch_scope = h.b504f0(ctx, record + 0x10);
    let record = h.record(effect);
    let impact_scope = h.b504f0(ctx, record + 0x78);
    let record = h.record(effect);
    let target = h.a1f4d0(ctx, record + 0x78);
    let handle = h.read_u64(target + 8);
    h.release(handle);
    for (key, at) in MISSILE_KEYS.into_iter().zip([0x10, 0x78]) {
        let key = h.global(key);
        let record = h.record(effect);
        h.a224e0(c, key, record + at);
    }
    let owner = h.read_u64(c + 0x50);
    let owner_target = if h.read_u8(owner + 0x2a8) >> 6 & 1 != 0 { h.f63f2d0(owner + 0x288) } else { 0 };
    let record = h.record(effect);
    let launcher = h.c44b70(c, record + 0x10);
    if launcher != 0 {
        let owner = h.read_u64(c + 0x50);
        h.a0fcf0(owner + 0x238, launcher, ctx);
    }
    let record = h.record(effect);
    let impact = h.c44b70(c, record + 0x78);
    if impact != 0 {
        h.b2f0c0(impact, effect, ctx);
    }
    let held = (owner_target != 0 && h.read_u8(owner_target + 0x14e) & 0x20 != 0)
        || (impact != 0 && h.read_u8(impact + 0x14e) & 0x40 != 0);
    if !held {
        if h.read_u32(object + 0x148) == 1 && impact != 0 {
            let owner = h.read_u64(c + 0x50);
            let flag = h.f63d5c0(owner + 0x238);
            if !h.a27800(impact, flag) {
                let actor = h.read_u64(impact + 0x210);
                let slot = h.local(8);
                let owner = h.read_u64(c + 0x50);
                let value = h.f63cfa0(owner + 0x288, slot);
                let message = h.local(0x50);
                let m = h.f1b7a780(message, value, ctx);
                h.f1aba6d0(actor, m);
                h.f9b2ea0(message + 0x40);
                h.f1b7b740(message);
                let o = h.read_u64(slot);
                if o != 0 {
                    h.virtual_call(o, 0x18);
                }
            }
        }
        if h.read_u32(object + 0x148) == 2 {
            h.c1eca0(ctx, impact);
        }
    }
    let spec = h.local(0x60);
    h.write_u32(spec, 0x7fff_ffff);
    h.write_u32(spec + 0x20, 0);
    h.write_u64(spec + 4, 0x7fff_ffff);
    h.write_u64(spec + 0x10, 0x10);
    h.write_u64(spec + 0x18, 0x204);
    for at in [0x24, 0x28, 0x2c] {
        h.write_u32(spec + at, 0x1000);
    }
    h.write_u16(spec + 0x30, 0xff);
    h.f9b2e40(spec + 0x38, 1);
    h.write_u64(spec + 0x40, 0);
    h.write_u64(spec + 0x48, 0);
    h.write_u32(spec + 0x50, 0);
    h.write_u64(spec + 0x58, 0);
    h.write_u32(spec + 8, 0x7fff_ffff);
    let owner = h.read_u64(c + 0x50);
    let v = h.read_u64(owner + 0x128);
    h.write_u64(spec + 0x40, v);
    let owner = h.read_u64(c + 0x50);
    let player = if h.read_u8(owner + 0x230) >> 6 & 1 != 0 { h.read_u32(owner + 0x210) } else { 0 };
    h.write_u32(spec + 0x50, player);
    let level = h.a1e490(c, object + 0x138);
    let level_at = h.local(1);
    h.write_u8(level_at, level);
    let record = h.record(effect);
    h.f201a3e0(spec + 0x10, record + 0x138, level_at);
    let tmp = h.local(8);
    let r = h.f201a3a0(spec + 0x10, tmp);
    let kind = |h: &mut H| {
        let at = h.global(LAUNCH_KIND_GLOBAL);
        LAUNCH_KIND.get(h.read_u32(at) as usize).copied()
    };
    let missile = if h.read_u64(r) != 0 {
        if h.read_u64(spec + 0x10) & !0x1f == 0 {
            h.warning(MISSING_AMMO);
            0
        } else {
            let point = if launcher != 0 {
                let at = h.local(8);
                h.write_u64(at, 0);
                if let Some(function) = kind(h) {
                    h.launch_kind(function, at, launcher + 0x60);
                }
                h.read_u64(at)
            } else {
                let at = h.local(12);
                let record = h.record(effect);
                let p = h.a20a50(c, at, record + 0x10);
                h.read_u64(p)
            };
            h.write_u64(spec, point);
            let at = h.local(12);
            let record = h.record(effect);
            let p = h.a20a50(c, at, record + 0x78);
            let (px, py) = (h.read_u32(p), h.read_u32(p + 4));
            let dx = px.wrapping_sub(h.read_u32(spec)) as i32;
            let dy = py.wrapping_sub(h.read_u32(spec + 4)) as i32;
            let facing = if launcher != 0 { h.read_u32(launcher + 0x7c) } else { h.f30d620(dx, dy.wrapping_neg()) };
            h.write_u32(spec + 8, facing);
            h.f9b3010(spec + 0x38, ctx);
            h.unit_new(spec)
        }
    } else {
        if launcher != 0 {
            if let Some(function) = kind(h) {
                h.launch_kind(function, spec, launcher + 0x60);
            }
        }
        launcher
    };
    if missile != 0 {
        h.b7e790(missile, ctx, out.unwrap_or(0));
    }
    h.f9b2ea0(spec + 0x38);
    let handle = h.read_u64(spec + 0x10);
    h.release(handle);
    h.end_scope(impact_scope);
    h.end_scope(launch_scope);
}

/// `0x996c50(&spec)`: the unit type (`0x99fd40` on the spec's `+0x10`); the unit is made from [`UNIT_POOL`] and
/// initialised (`0x9badb0`) unless the type's abilities (`+0x40`, a byte) are more than `0xb13450()`, its behaviors
/// (`+0x380`) more than `0xa963c0()`, or the pool is out (each a debug warning, no unit).
pub fn unit_new<H: LaunchHost>(h: &mut H, spec: u64) -> u64 {
    let unit_type = h.f99fd40(spec + 0x10);
    if unit_type == 0 {
        return 0;
    }
    let room = h.b13450();
    if h.read_u8(unit_type + 0x40) as u32 > room {
        h.warning(ABILITY_LIMIT);
        return 0;
    }
    let handle = h.read_u64(spec + 0x10);
    let behaviors = h.read_u32((handle & !0x1f) + 0x380);
    if behaviors > h.a963c0() {
        h.warning(BEHAVIOR_LIMIT);
        return 0;
    }
    let pool = h.global(UNIT_POOL);
    let unit = h.f9909b0(pool, 1);
    if unit == 0 {
        h.warning(UNIT_LIMIT);
        return 0;
    }
    h.f9badb0(unit, spec);
    unit
}

/// `0x9b3d10(unit, &spec.ctx)`: the unit's actor (`0x1ab6c10`, kept at `+0x210`); a model unit (its type's - the
/// handle at `+0x20` with `+0x3a` bit 2, else `+0x18` - `+0xde` bit 3) is put in the spec context's list (`+0x120`,
/// `0x63ef50`, `0x63f170`, the word `+0x140` bits 1, 0 cleared) or warned about without a context. The actor is seeded
/// by one draw of [`ACTOR_STREAM`] (`0x1abe7d0`, `0x1abe8d0`), placed ([`LaunchHost::actor_transform`]) and sent the
/// message of the unit's catalog handle (`+0x20` with `+0x39` bit 6, else `+0x18`).
pub fn unit_actor<H: LaunchHost>(h: &mut H, unit: u64, ctx: u64) {
    let actor = h.f1ab6c10();
    h.write_u64(unit + 0x210, actor);
    let at = if h.read_u8(unit + 0x3a) & 4 != 0 { 0x20 } else { 0x18 };
    let unit_type = h.read_u64(unit + at) & !0x1f;
    if h.read_u8(unit_type + 0xde) & 8 != 0 {
        let c = h.read_u64(ctx) & !1;
        if c == 0 {
            h.model_warning(unit);
        } else {
            h.f63ef50(c + 0x120, unit);
            let w = h.read_u16(c + 0x140);
            h.write_u16(c + 0x140, w & 0xfffd);
            h.f63f170(c + 0x120);
            let w = h.read_u16(c + 0x140);
            h.write_u16(c + 0x140, w & 0xfffe);
        }
    }
    let stream = h.b61e60(ACTOR_STREAM);
    let seed = h.f1f1cf40(stream);
    let actor = h.read_u64(unit + 0x210);
    h.f1abe7d0(actor, seed);
    let actor = h.read_u64(unit + 0x210);
    h.f1abe8d0(actor, seed);
    h.actor_transform(unit);
    let at = if h.read_u8(unit + 0x39) & 0x40 != 0 { 0x20 } else { 0x18 };
    let tmp = h.local(8);
    let value = h.f201a3a0(unit + at, tmp);
    let slot = h.local(8);
    h.write_u64(slot, 0);
    h.f6344a0(slot, value);
    let message = h.local(0x50);
    let m = h.f1b7a9c0(message, slot);
    let actor = h.read_u64(unit + 0x210);
    h.f1aba6d0(actor, m);
    h.f1b7b740(message);
    let o = h.read_u64(slot);
    if o != 0 {
        h.virtual_call(o, 0x18);
    }
}

/// The `+0x20` handle of a unit when its byte at `at` has `bit`, else the `+0x18` one: the offset.
fn side<H: LaunchHost>(h: &mut H, unit: u64, at: u64, bit: u8) -> u64 {
    if h.read_u8(unit + at) & bit != 0 { 0x20 } else { 0x18 }
}

/// The catalog record of a handle: `[(handle & ~0x1f) + 0x70][handle & 0x1f]`.
fn catalog_record<H: LaunchHost>(h: &mut H, handle: u64) -> u64 {
    let records = h.read_u64((handle & !0x1f) + 0x70);
    h.read_u64(records + (handle & 0x1f) * 8)
}

/// A text record `{len << 2, flags, inline or pointer}`: its characters (`+8`, or the pointer there with flag bit 1).
fn text_of<H: LaunchHost>(h: &mut H, text: u64) -> u64 {
    if h.read_u32(text + 4) >> 1 & 1 != 0 { h.read_u64(text + 8) } else { text + 8 }
}

/// The hash of a point `(x, y)` (`0x9bb476`..`0x9bb4e6`) through [`POINT_HASH_TABLE`] (`t`, `0x1000` u32): the bits of
/// `x` and `y` interleaved (`m` = `0x55555555`) into `a = ((x ^ y) & m) ^ y`, `b = ((x ^ y) & m) ^ x`; then
/// `lo = !b + t[((a >> 12) + a) & 0xfff]`, `hi = !a + t[(lo - (lo >> 12)) & 0xfff]`: `(lo, hi)`.
pub fn point_hash<H: LaunchHost>(h: &mut H, x: u32, y: u32) -> (u32, u32) {
    let t = h.global(POINT_HASH_TABLE);
    let a = ((x ^ y) & 0x5555_5555) ^ y;
    let b = ((x ^ y) & 0x5555_5555) ^ x;
    let i = (a >> 12).wrapping_add(a) & 0xfff;
    let lo = (!b).wrapping_add(h.read_u32(t + i as u64 * 4));
    let j = lo.wrapping_sub(lo >> 12) & 0xfff;
    let hi = (!a).wrapping_add(h.read_u32(t + j as u64 * 4));
    (lo, hi)
}

/// `0x9badb0(unit, &spec)`: the unit's init from the spec (layout in [`missile_launch`]) and its type (the handle at
/// `+0x18` / `+0x20`): the text record (`0x679f10`, flags bit 10 clear), the flags (bits 12, 13 into `+0x40`, `+0x41`),
/// the player (`+0x2c`), the handles (`+0x18`, `+0x20`), the scales (`0x1000`) and vitals (`+0x22c`, `+0x230`, `+0x234`
/// from the type's `+0x4c`, `+0x74`, `+0x60`), the catalog values, the slot (`0x9b8050`), the facing - the spec's, or
/// with `+0x8` = `0x7fffffff` and the type's `+0xdc` bit 1 one `RandomFixed(0, 0x8000)` of stream 12, or the type's
/// `+0xc8` - the point hashes (`+0xd8`, `+0xe0`), the actor ([`unit_actor`]), the messages (`0x9b4280`), the calls
/// `0xb761b0` .. `0xa40340`, the grid (`0x9a8fa0`), `0xa18470`, `0x9db5f0`, `0x1cf0320`, `0x992980`.
pub fn unit_init<H: LaunchHost>(h: &mut H, unit: u64, spec: u64) {
    let flags = h.read_u32(spec + 0x18);
    if flags >> 10 & 1 == 0 {
        let name = h.local(0x38);
        for i in 0..4 {
            h.write_u64(name + 0x18 + i * 8, 0);
        }
        h.write_u32(name + 0x14, u32::MAX);
        let level = h.read_u8(spec + 0x10) & 0x1f;
        h.write_u32(name + 0x10, 1 << level);
        let head = h.global(UNIT_NAME_HEAD);
        for i in [0, 8] {
            let v = h.read_u64(head + i);
            h.write_u64(name + i, v);
        }
        let bit = h.read_u8(spec + 0x30);
        if bit != 0xff {
            let at = name + 0x18 + (bit >> 3) as u64;
            let v = h.read_u8(at);
            h.write_u8(at, v | 1 << (bit & 7));
        }
        let out = h.local(8);
        let r = h.f201a3a0(spec + 0x10, out);
        let o = h.read_u64(r);
        let names = if o != 0 { h.read_u64(o + 0x30) } else { 0 };
        let t = if names != 0 { names + 0x18 } else { h.global(EMPTY_TEXT) };
        let chars = text_of(h, t);
        let len = h.read_u32(t) >> 2;
        let text = h.local(16);
        h.write_u64(text, chars);
        h.write_u64(text + 8, len as u64);
        h.f679f10(name, 0x53, text);
    }
    if h.read_u32(spec + 0x18) >> 12 & 1 != 0 {
        let v = h.read_u8(unit + 0x40);
        h.write_u8(unit + 0x40, v | 0x10);
    }
    if h.read_u32(spec + 0x18) >> 13 & 1 != 0 {
        let v = h.read_u8(unit + 0x41);
        h.write_u8(unit + 0x41, v | 1);
    }
    let id = h.local(4);
    let v = h.read_u32(unit + 0x10);
    h.write_u32(id, v);
    let v = h.read_u32(spec + 0x50);
    h.write_u32(unit + 0x2c, v);
    let v = h.f989880();
    h.write_u32(unit + 0x94, v);
    let v = h.f978080();
    h.write_u32(unit + 0x98, v);
    let v = h.f97ab00();
    h.write_u32(unit + 0x9c, v);
    h.f6fe8a0(unit + 0x18, spec + 0x10);
    h.f6fe8a0(unit + 0x20, spec + 0x10);
    let level = h.read_u8(spec + 0x10) & 0x1f;
    h.write_u8(unit + 0x44, level);
    let v = h.read_u8(spec + 0x10) & 0x1f;
    h.write_u8(unit + 0x5e, v);
    let v = h.read_u8(spec + 0x10) & 0x1f;
    h.write_u8(unit + 0x298, level);
    h.write_u8(unit + 0x5f, v);
    for at in [0x244, 0x248, 0x24c, 0x250, 0x254, 0x258, 0x268, 0x270, 0x26c] {
        h.write_u32(unit + at, 0x1000);
    }
    for i in 0..3 {
        h.faabf10(unit, i);
    }
    // the vitals: max - max(0, type value * scale >> 12 + bonus), the third max(0, ..)
    for (value, scale, bonus, max, to) in
        [(0x4c, 0x244, 0x238, Some(0x220), 0x22c), (0x74, 0x248, 0x23c, Some(0x224), 0x230), (0x60, 0x24c, 0x240, None, 0x234)]
    {
        let at = side(h, unit, 0x3a, 4);
        let handle = h.read_u64(unit + at);
        let record = catalog_record(h, handle);
        let scale = h.read_u32(unit + scale) as i32 as i64;
        let value = h.read_u32(record + value) as i32 as i64;
        let v = ((value * scale) >> 12) as i32;
        let v = v.wrapping_add(h.read_u32(unit + bonus) as i32).max(0);
        let v = match max {
            Some(max) => (h.read_u32(unit + max) as i32).wrapping_sub(v),
            None => v,
        };
        h.write_u32(unit + to, v as u32);
    }
    let at = side(h, unit, 0x3a, 2);
    let unit_type = h.read_u64(unit + at) & !0x1f;
    let v = h.read_u32(unit_type + 0x14c).wrapping_add(h.read_u32(spec + 0x20));
    h.write_u32(unit + 0x6c, v);
    h.write_u32(unit + 0x70, v);
    for (from, to) in [(0x90, 0x10c), (0xa4, 0x110), (0xa8, 0x114), (0xb4, 0x118), (0xb0, 0x11c)] {
        let handle = h.read_u64(spec + 0x10);
        let record = catalog_record(h, handle);
        let v = h.read_u32(record + from);
        h.write_u32(unit + to, v);
    }
    h.write_u16(unit + 0xa2, 0x10);
    let at = h.global(UNIT_F1);
    let v = h.read_u8(at);
    h.write_u8(unit + 0xf1, v);
    let v = h.read_u64(spec + 0x58);
    h.write_u64(unit + 0x200, v);
    let out = h.local(8);
    let r = h.f201a3a0(unit + 0x18, out);
    let o = h.read_u64(r);
    let index = if o != 0 { h.read_u16(o + 0x40) as u64 } else { 0xffff };
    let player = h.read_u8(unit + 0x5e) as u64;
    let at = h.global(UNIT_SLOTS);
    let slots = h.read_u64(at);
    h.f9b8050((((index << 4) + player) << 4).wrapping_add(slots), unit + 0x2b8);
    let b = h.read_u8(spec + 0x31);
    if b != 0 {
        h.write_u8(unit + 0xa0, b);
        let v = h.read_u8(unit + 0x3f);
        h.write_u8(unit + 0x3f, v | 0x40);
    } else {
        let handle = h.read_u64(spec + 0x10);
        let v = h.read_u8((handle & !0x1f) + 0x154);
        h.write_u8(unit + 0xa0, v);
    }
    h.f99c120(unit, spec + 0x10);
    for i in 0..2u32 {
        let at = side(h, unit, 0x3a, 2);
        let unit_type = h.read_u64(unit + at) & !0x1f;
        if h.read_u8(unit_type + 0xed + (i >> 3) as u64) & 1 << i != 0 {
            h.f9b8030(unit, i);
        }
    }
    h.f99c5e0(unit, 1);
    let n = h.read_u32(spec + 0x1c);
    if n != 0 {
        let o = h.fae4930();
        h.fae81d0(o, n, id);
    }
    if h.read_u32(spec + 0x18) >> 8 & 1 != 0 {
        h.f99e170(unit, 0);
    }
    h.fb7deb0(unit);
    h.fb898f0(unit);
    h.f99c960(unit);
    h.f99c9a0(unit);
    let b = h.read_u8(unit + 0x3a);
    let at = if b & 2 != 0 { 0x20 } else { 0x18 };
    let unit_type = h.read_u64(unit + at) & !0x1f;
    let facing = if h.read_u8(unit_type + 0xdc) & 2 == 0 {
        let handle = h.read_u64(unit + 0x18 + (b & 1) as u64 * 8);
        h.read_u32((handle & !0x1f) + 0xc8)
    } else {
        let facing = h.read_u32(spec + 8);
        if facing == 0x7fff_ffff {
            let out = h.local(8);
            h.write_u32(out, 0);
            let stream = h.b61e60(ACTOR_STREAM);
            let r = h.f1f1d4e0(out + 4, 0, 0x8000, stream);
            h.read_u32(r)
        } else {
            facing
        }
    };
    h.f997f00(unit, facing, 0);
    h.f9984d0(unit, spec);
    for to in [0xd8, 0xe0] {
        let out = h.local(8);
        h.write_u64(out, 0);
        let at = h.global(LAUNCH_KIND_GLOBAL);
        if let Some(&function) = LAUNCH_KIND.get(h.read_u32(at) as usize) {
            h.launch_kind(function, out, unit + 0x60);
        }
        let (x, y) = (h.read_u32(out), h.read_u32(out + 4));
        let (lo, hi) = point_hash(h, x, y);
        h.write_u32(unit + to + 4, hi);
        h.write_u32(unit + to, lo);
    }
    h.f1a282e0(unit + 0xd0, unit + 0x60, 8);
    h.f9b3d10(unit, spec + 0x38);
    let mut flags = h.read_u32(spec + 0x18);
    if flags >> 11 & 1 != 0 {
        let actor = h.read_u64(unit + 0x210);
        h.f1ab87e0(actor, 1);
        flags = h.read_u32(spec + 0x18);
    }
    if flags >> 13 & 1 == 0 {
        let bit0 = (flags & 1) as u8;
        let plain = flags >> 7 & 1 == 0 && flags >> 9 & 1 != 0;
        let key = h.global(if plain { UNIT_MESSAGE_KEYS[1] } else { UNIT_MESSAGE_KEYS[0] });
        let first = h.local(0x40);
        let second = h.local(0x40);
        for (message, key) in [(first, Some(key)), (second, None)] {
            let at = side(h, unit, 0x39, 0x40);
            let out = h.local(8);
            let r = h.f201a3a0(unit + at, out);
            let slot = h.local(8);
            h.write_u64(slot, 0);
            h.f6344a0(slot, r);
            match key {
                Some(key) => h.f1b7a800(message, slot, key),
                None => {
                    let key = h.global(UNIT_MESSAGE_KEYS[2]);
                    h.f1b7a930(message, slot, key)
                }
            }
            let o = h.read_u64(slot);
            if o != 0 {
                h.virtual_call(o, 0x18);
            }
        }
        let flags = h.read_u32(spec + 0x18);
        let message = if bit0 != 0 { second } else { first };
        let n = h.read_u32(spec + 0x1c);
        let b30 = h.read_u8(spec + 0x30);
        h.f9b4280(unit, message, (flags >> 8 & 1) as u8, spec + 0x38, spec + 0x24, b30, bit0, (flags >> 10 & 1) as u8, n);
        if plain {
            let o = h.f9b4470(unit);
            if o != 0 {
                h.f1b1a610(o, 0);
            }
        }
        h.f1b7b740(second);
        h.f1b7b740(first);
    }
    h.f9ba850(unit, spec + 0x18);
    if h.read_u32(spec + 0x18) >> 13 & 1 == 0 {
        let at = side(h, unit, 0x3a, 4);
        let unit_type = h.read_u64(unit + at) & !0x1f;
        if h.read_u8(unit_type + 0xde) & 8 == 0 {
            if h.read_u8(unit + 0x38) & 8 != 0 {
                h.f133f530(unit);
            } else {
                h.fa16a40(unit);
                h.f133ed50(unit);
                if h.read_u32(spec + 0x18) >> 9 & 1 != 0 {
                    h.f96fba0(unit);
                }
            }
        }
    }
    h.f99aac0(unit);
    if h.read_u32(spec + 0x18) >> 13 & 1 == 0 {
        let handle = h.local(8);
        h.write_u64(handle, 0x10);
        h.fb761b0(unit + 0x208, unit);
        let at = side(h, unit, 0x3a, 4);
        h.fb76650(unit + 0x208, unit, handle, unit + at);
        let at = side(h, unit, 0x3a, 4);
        let unit_type = h.f99fd40(unit + at);
        h.faa4ea0(unit + 0x140, unit_type, unit);
        let at = side(h, unit, 0x3a, 4);
        let t = h.read_u64(unit + at) & !0x1f;
        h.faa4cb0(unit + 0x140, t + 0x178);
        let at = side(h, unit, 0x3a, 4);
        h.fa40340(unit, handle, unit + at);
        let v = h.read_u64(handle);
        h.release(v);
    }
    if h.read_u8(unit + 0x38) & 8 == 0 {
        h.f9b6a60(unit);
    }
    let turned = h.read_u8(unit + 0x4e) as i8 > 0
        || (h.read_u8(unit + 0x3b) as i8) < 0
        || h.read_u8(unit + 0x43) & 2 != 0;
    if turned {
        let facing = h.read_u32(spec + 8);
        if facing != 0x7fff_ffff {
            let now = h.read_u32(unit + 0x7c);
            h.fbe0720(unit, facing.wrapping_sub(now) as i32);
        }
    }
    let mut flags = h.read_u32(spec + 0x18);
    if flags >> 13 & 1 == 0 {
        let actor = h.read_u64(unit + 0x210);
        if h.read_u64(actor + 0x260) == 0 {
            h.f1abd490(actor);
            flags = h.read_u32(spec + 0x18);
        }
        if h.read_u8(unit + 0x3a) & 8 == 0 && flags >> 8 & 1 == 0 {
            let at = side(h, unit, 0x39, 0x40);
            let out = h.local(8);
            let r = h.f201a3a0(unit + at, out);
            let slot = h.local(8);
            h.write_u64(slot, 0);
            h.f6344a0(slot, r);
            let message = h.local(0x40);
            let m = h.f1b7b370(message, slot, 1);
            h.f9b44b0(unit, m);
            h.f1b7b740(message);
            let o = h.read_u64(slot);
            if o != 0 {
                h.virtual_call(o, 0x18);
            }
        }
    }
    h.f9a8fa0(unit);
    if h.read_u32(spec + 0x18) >> 8 & 1 != 0 {
        h.f99ebb0(unit, 0);
    }
    h.f1cf3990(unit);
    let id2 = h.local(4);
    let v = h.read_u32(unit + 0x10);
    h.write_u32(id2, v);
    h.fadd2b0(spec + 0x50, id2, spec + 0x40, spec + 0x48);
    if h.read_u32(spec + 0x18) >> 13 & 1 != 0 {
        return;
    }
    let at = side(h, unit, 0x3a, 4);
    let unit_type = h.read_u64(unit + at) & !0x1f;
    if h.read_u8(unit_type + 0xdd) & 0x10 != 0 {
        let player = h.read_u8(unit + 0x5e);
        let at = h.local(4);
        let v = h.read_u32(unit + 0x10);
        h.write_u32(at, v);
        h.fa18470(1, player, at);
    }
    if h.read_u8(unit + 0x38) & 8 == 0 {
        let at = side(h, unit, 0x3a, 4);
        let unit_type = h.read_u64(unit + at) & !0x1f;
        if h.read_u8(unit_type + 0xe2) & 0x40 != 0
            && h.read_u32(unit_type + 0x98) != 0
            && (h.read_u32(unit_type + 0xb8) as i32) < 0x7fff_ffff
        {
            let flag = h.global(UNIT_9D4D50_FLAG);
            let flag = h.read_u8(flag);
            let at = h.local(4);
            let v = h.read_u32(unit + 0x10);
            h.write_u32(at, v);
            let o = if flag != 0 {
                let player = h.read_u8(unit + 0x44);
                h.f9d4d50(player, 0)
            } else {
                0
            };
            h.f9db5f0(o, at);
        }
    }
    let handle = h.read_u64(unit + 0x18);
    let record = catalog_record(h, handle);
    let names = h.read_u64(record + 0x298);
    let t = if names != 0 { names + 0x18 } else { h.global(EMPTY_TEXT) };
    if h.read_u32(t) & 0xffff_fffc != 0 {
        let chars = text_of(h, t);
        h.f1cfff00(chars, 0x2d, 0x2d, 0x29);
    }
    let handle = h.read_u64(unit + 0x18);
    if h.read_u8((handle & !0x1f) + 0xe2) & 0x10 != 0 {
        let record = catalog_record(h, handle);
        if h.read_u64(record + 0x110) != 0 {
            let at = h.global(UNIT_1CF0320_OBJECT);
            let object = h.read_u64(at);
            let v = h.f137f780();
            let at = h.local(4);
            let first = h.read_u32(id);
            h.write_u32(at, first);
            h.f1cf0320(object, v, at, 4);
        }
    }
    for (to, from) in [(0x2ac, 0xf0), (0x2b0, 0x868)] {
        let at = if (h.read_u8(unit + 0x39) as i8) < 0 { 0x20 } else { 0x18 };
        let handle = h.read_u64(unit + at);
        let v = h.read_u32((handle & !0x1f) + from);
        h.write_u32(unit + to, v);
    }
    h.f992980(unit, 0);
    if h.read_u8(unit + 0x38) & 8 == 0 {
        h.f992980(unit, 1);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::effect_classes::tests::Recorder;
    use crate::trace_fixture::{parse, Run};

    /// The recorder of the three functions: a decision is whether the trace's next call is the one the code makes on
    /// that path.
    struct Launch {
        r: Recorder,
        func: u32,
        locals: u64,
        spec: u64,
    }

    const OWNER: u64 = 0x4000;
    const LAUNCHER: u64 = 0x5000;
    const IMPACT: u64 = 0x5800;
    const TYPE: u64 = 0x7000;
    const UNIT: u64 = 0x8000;
    const RECORD: u64 = 0x1000;
    const EFFECT: u64 = 0x20;
    const OBJECT: u64 = EFFECT & !0x1f;
    const RESULT: u64 = 0x9000;
    const SLOT_OBJECT: u64 = 0xa000;
    const SPEC: u64 = 0x6000;
    const ACTOR: u64 = 0xb000;
    const RECORDS: u64 = 0xc000;
    const CATALOG: u64 = 0xd000;
    const NAMES: u64 = 0xe000;
    /// The return sites of [`LAUNCH_KIND`]'s calls in `0x9badb0`: the first point hash (`0x9bb363`..), the second
    /// (`0x9bb50e`..).
    const KIND_HASH: [[u32; 16]; 2] = [
        [
            0x9bb371, 0x9bb384, 0x9bb397, 0x9bb3aa, 0x9bb3bd, 0x9bb3d0, 0x9bb3e3, 0x9bb3f6, 0x9bb406, 0x9bb416, 0x9bb426,
            0x9bb436, 0x9bb446, 0x9bb456, 0x9bb466, 0x9bb476,
        ],
        [
            0x9bb51c, 0x9bb52f, 0x9bb542, 0x9bb555, 0x9bb568, 0x9bb57b, 0x9bb58e, 0x9bb5a1, 0x9bb5b1, 0x9bb5c1, 0x9bb5d1,
            0x9bb5e1, 0x9bb5f1, 0x9bb601, 0x9bb611, 0x9bb621,
        ],
    ];

    /// The return sites of [`LAUNCH_KIND`]'s calls in `0xc4c400`: into the launch point (`0xc4ca8d`..) and into the
    /// spec (`0xc4ccda`..).
    const KIND_POINT: [u32; 16] = [
        0xc4ca99, 0xc4cab1, 0xc4cac9, 0xc4cae1, 0xc4caf9, 0xc4cb11, 0xc4cb29, 0xc4cb41, 0xc4cb59, 0xc4cb71, 0xc4cb89,
        0xc4cba1, 0xc4cbb9, 0xc4cbce, 0xc4cbe3, 0xc4cbf8,
    ];
    const KIND_SPEC: [u32; 16] = [
        0xc4cce4, 0xc4ccf3, 0xc4cd02, 0xc4cd11, 0xc4cd20, 0xc4cd2f, 0xc4cd3b, 0xc4cd47, 0xc4cd53, 0xc4cd5f, 0xc4cd6b,
        0xc4cd77, 0xc4cd83, 0xc4cd8f, 0xc4cd9b, 0xc4cda7,
    ];

    impl Launch {
        fn new(run: &Run, func: u32) -> Self {
            Launch { r: Recorder::new(run), func, locals: 0x10_0000, spec: 0 }
        }
        fn call(&mut self, site: u32, target: u32) {
            self.r.call(site, target);
        }
        fn traced(&self, target: u32) -> bool {
            self.r.traced.iter().any(|c| c.1 == target)
        }
        fn next_target(&self) -> Option<u32> {
            self.r.traced.get(self.r.calls.len()).map(|c| c.1)
        }
        fn nth(&self, target: u32) -> usize {
            self.r.calls.iter().filter(|c| c.1 == target).count()
        }
        /// `0x9badb0` past `0x99aac0` (the late message).
        fn late(&self) -> bool {
            self.r.calls.iter().any(|c| c.1 == 0x99aac0)
        }
    }

    impl LaunchHost for Launch {
        fn read_u8(&mut self, at: u64) -> u8 {
            match (self.func, at) {
                // the owner's target unit: set when its 0x63f2d0 follows
                (0xc4c400, a) if a == OWNER + 0x2a8 => (self.r.next_is(0xc4c569) as u8) << 6,
                (0xc4c400, _) => 0,
                (0x996c50, _) => 0,
                // a model unit when its 0x63ef50 follows
                (0x9b3d10, a) if a == TYPE + 0xde => (self.r.next_is(0x9b3fdf) as u8) << 3,
                (0x9b3d10, _) => 0,
                (0x9badb0, a) if a == SPEC + 0x30 => 0xff,
                // the type: random facing (+0xdc bit 1), the slot calls (+0xed), not a model (+0xde bit 3), the
                // player lists (+0xdd, +0xe2)
                (0x9badb0, a) if a == TYPE + 0xdc => (self.traced(0xb61e60) as u8) << 1,
                (0x9badb0, a) if a == TYPE + 0xed => self.traced(0x9b8030) as u8,
                (0x9badb0, a) if a == TYPE + 0xde => {
                    (!(self.traced(0xa16a40) || self.traced(0x133f530)) as u8) << 3
                }
                (0x9badb0, a) if a == TYPE + 0xdd => (self.traced(0xa18470) as u8) << 4,
                (0x9badb0, a) if a == TYPE + 0xe2 => {
                    (self.traced(0x9db5f0) as u8) << 6 | (self.traced(0x1cf0320) as u8) << 4
                }
                (0x9badb0, a) if a == UNIT + 0x4e => self.traced(0xbe0720) as u8,
                (0x9badb0, a) if a == UNIT + 0x38 => (self.traced(0x133f530) as u8) << 3,
                (0x9badb0, a) if a == UNIT_9D4D50_FLAG as u64 => self.traced(0x9d4d50) as u8,
                (0x9badb0, _) => 0,
                other => panic!("u8 at {other:x?}"),
            }
        }
        fn read_u16(&mut self, _: u64) -> u16 {
            0
        }
        fn read_u32(&mut self, at: u64) -> u32 {
            match (self.func, at) {
                // the kind: the case whose call follows (past the table: none)
                (0xc4c400, a) if a == LAUNCH_KIND_GLOBAL as u64 => {
                    let next = self.next_target();
                    LAUNCH_KIND.iter().position(|&f| Some(f) == next).unwrap_or(16) as u32
                }
                // the object's +0x148: 1 when 0x63d5c0 follows, 2 when 0xc1eca0 does
                (0xc4c400, a) if a == OBJECT + 0x148 => {
                    if self.r.next_is(0xc4c64f) { 1 } else if self.r.next_is(0xc4c6eb) { 2 } else { 0 }
                }
                (0xc4c400, _) => 0,
                (0x996c50, _) => 0,
                // the spec's flags: bit 10 no name, 8 shows as its 0x99e170, 11 as 0x1ab87e0, 13 no messages, 9 (bit 7
                // clear) as 0x9b4470 or 0x96fba0
                (0x9badb0, a) if a == SPEC + 0x18 => {
                    (!self.traced(0x679f10) as u32) << 10
                        | (self.traced(0x99e170) as u32) << 8
                        | (self.traced(0x1ab87e0) as u32) << 11
                        | (!self.traced(0x9b4280) as u32) << 13
                        | ((self.traced(0x9b4470) || self.traced(0x96fba0)) as u32) << 9
                }
                (0x9badb0, a) if a == SPEC + 0x1c => self.traced(0xae4930) as u32,
                (0x9badb0, a) if a == SPEC + 8 => if self.traced(0xb61e60) { 0x7fff_ffff } else { 0 },
                (0x9badb0, a) if a == LAUNCH_KIND_GLOBAL as u64 => {
                    let next = self.next_target();
                    LAUNCH_KIND.iter().position(|&f| Some(f) == next).unwrap_or(16) as u32
                }
                (0x9badb0, a) if a == TYPE + 0x98 => 1,
                (0x9badb0, a) if a == NAMES + 0x18 => 4,
                (0x9badb0, _) => 0,
                other => panic!("u32 at {other:x?}"),
            }
        }
        fn read_u64(&mut self, at: u64) -> u64 {
            match (self.func, at) {
                (0xc4c400, a) if a == 0x50 => OWNER,
                // the ammo link resolved when a unit is made or the warning shows
                (0xc4c400, RESULT) => (self.traced(0x996c50) || self.r.next_is(0xc4c826)) as u64,
                (0xc4c400, a) if self.spec != 0 && a == self.spec + 0x10 => {
                    if self.r.next_is(0xc4c826) { 0x10 } else { 0x30 }
                }
                (0xc4c400, a) if a >= 0x10_0000 && self.r.next_is(0xc4c6d0) => SLOT_OBJECT,
                (0xc4c400, _) => 0,
                (0x996c50, _) => 0x20,
                (0x9b3d10, a) if a == UNIT + 0x18 => TYPE,
                (0x9b3d10, 0x38) => 2,
                (0x9b3d10, a) if a >= 0x10_0000 && self.r.next_is(0x9b4254) => SLOT_OBJECT,
                (0x9b3d10, _) => 0,
                (0x9badb0, a) if a == SPEC + 0x10 || a == UNIT + 0x18 || a == UNIT + 0x20 => TYPE,
                (0x9badb0, a) if a == TYPE + 0x70 => RECORDS,
                (0x9badb0, RECORDS) => CATALOG,
                (0x9badb0, a) if a == CATALOG + 0x298 => self.traced(0x1cfff00) as u64 * NAMES,
                (0x9badb0, a) if a == CATALOG + 0x110 => 1,
                (0x9badb0, a) if a == UNIT + 0x210 => ACTOR,
                (0x9badb0, a) if a == ACTOR + 0x260 => !self.traced(0x1abd490) as u64,
                (0x9badb0, a) if a >= 0x10_0000 && [0x9bb763, 0x9bb7b1, 0x9bba46].iter().any(|&s| self.r.next_is(s)) => {
                    SLOT_OBJECT
                }
                (0x9badb0, _) => 0,
                other => panic!("u64 at {other:x?}"),
            }
        }
        fn write_u8(&mut self, _: u64, _: u8) {}
        fn write_u16(&mut self, _: u64, _: u16) {}
        fn write_u32(&mut self, _: u64, _: u32) {}
        fn write_u64(&mut self, _: u64, _: u64) {}
        fn global(&mut self, rva: u32) -> u64 {
            rva as u64
        }
        fn local(&mut self, bytes: u32) -> u64 {
            let at = self.locals;
            self.locals += 0x1000;
            if bytes == 0x60 {
                self.spec = at;
            }
            at
        }
        fn record(&mut self, _: u64) -> u64 {
            RECORD
        }
        fn release(&mut self, _: u64) {}
        fn warning(&mut self, text: (u32, u32)) {
            let site = match text {
                MISSING_AMMO => 0xc4c826,
                ABILITY_LIMIT => 0x996ca8,
                BEHAVIOR_LIMIT => 0x996d52,
                _ => 0x996e9c,
            };
            self.call(site, 0x280b70);
        }
        fn b504f0(&mut self, _: u64, _: u64) -> u64 {
            let site = [0xc4c465, 0xc4c498][self.nth(0xb504f0)];
            self.call(site, 0xb504f0);
            self.nth(0xb504f0) as u64
        }
        fn end_scope(&mut self, _: u64) {
            let site = [0xc4cdf2, 0xc4cdfb][self.nth(0xb4fbe0)];
            self.call(site, 0xb4fbe0);
        }
        fn a1f4d0(&mut self, _: u64, _: u64) -> u64 {
            self.call(0xc4c4c2, 0xa1f4d0);
            0x20_0000
        }
        fn a224e0(&mut self, _: u64, _: u64, _: u64) {
            let site = [0xc4c513, 0xc4c541][self.nth(0xa224e0)];
            self.call(site, 0xa224e0);
        }
        fn f63f2d0(&mut self, _: u64) -> u64 {
            self.call(0xc4c569, 0x63f2d0);
            0x6000
        }
        fn c44b70(&mut self, _: u64, at: u64) -> u64 {
            let (site, then, unit) =
                if at == RECORD + 0x10 { (0xc4c596, 0xc4c5bb, LAUNCHER) } else { (0xc4c5e0, 0xc4c5f6, IMPACT) };
            self.call(site, 0xc44b70);
            if self.r.next_is(then) { unit } else { 0 }
        }
        fn a0fcf0(&mut self, _: u64, _: u64, _: u64) {
            self.call(0xc4c5bb, 0xa0fcf0);
        }
        fn b2f0c0(&mut self, _: u64, _: u64, _: u64) {
            self.call(0xc4c5f6, 0xb2f0c0);
        }
        fn f63d5c0(&mut self, _: u64) -> u8 {
            self.call(0xc4c64f, 0x63d5c0);
            0
        }
        fn a27800(&mut self, _: u64, _: u8) -> bool {
            self.call(0xc4c660, 0xa27800);
            !self.r.next_is(0xc4c689)
        }
        fn f63cfa0(&mut self, _: u64, _: u64) -> u64 {
            self.call(0xc4c689, 0x63cfa0);
            0
        }
        fn f1b7a780(&mut self, message: u64, _: u64, _: u64) -> u64 {
            self.call(0xc4c69b, 0x1b7a780);
            message
        }
        fn f1aba6d0(&mut self, _: u64, _: u64) {
            let site = if self.func == 0x9b3d10 { 0x9b4238 } else { 0xc4c6a6 };
            self.call(site, 0x1aba6d0);
        }
        fn f9b2ea0(&mut self, at: u64) {
            let site = if at == self.spec + 0x38 { 0xc4cdc4 } else { 0xc4c6b2 };
            self.call(site, 0x9b2ea0);
        }
        fn f1b7b740(&mut self, _: u64) {
            let site = match self.func {
                0x9b3d10 => 0x9b4242,
                0x9badb0 if self.late() => 0x9bba37,
                0x9badb0 => [0x9bb82d, 0x9bb836][self.nth(0x1b7b740)],
                _ => 0xc4c6be,
            };
            self.call(site, 0x1b7b740);
        }
        fn virtual_call(&mut self, _: u64, _: u32) -> u64 {
            let site = match self.func {
                0x9b3d10 => 0x9b4254,
                0x9badb0 if self.late() => 0x9bba46,
                0x9badb0 if self.nth(0x1b7a930) == 0 => 0x9bb763,
                0x9badb0 => 0x9bb7b1,
                _ => 0xc4c6d0,
            };
            self.r.virtual_call(site);
            0
        }
        fn c1eca0(&mut self, _: u64, _: u64) {
            self.call(0xc4c6eb, 0xc1eca0);
        }
        fn f9b2e40(&mut self, _: u64, _: u8) {
            self.call(0xc4c73f, 0x9b2e40);
        }
        fn a1e490(&mut self, _: u64, _: u64) -> u8 {
            self.call(0xc4c7a3, 0xa1e490);
            0
        }
        fn f201a3e0(&mut self, _: u64, _: u64, _: u64) {
            self.call(0xc4c7d9, 0x201a3e0);
        }
        fn f201a3a0(&mut self, handle: u64, _: u64) -> u64 {
            let site = match self.func {
                0x9b3d10 => 0x9b4202,
                0x9badb0 if handle == SPEC + 0x10 => 0x9bae5a,
                0x9badb0 if self.nth(0x9b8050) == 0 => 0x9bb19f,
                0x9badb0 if self.late() => 0x9bb9fd,
                0x9badb0 => [0x9bb730, 0x9bb77a][self.nth(0x6344a0)],
                _ => 0xc4c7e7,
            };
            self.call(site, 0x201a3a0);
            RESULT
        }
        fn launch_kind(&mut self, function: u32, out: u64, _: u64) {
            let i = LAUNCH_KIND.iter().position(|&f| f == function).unwrap();
            let site = if self.func == 0x9badb0 {
                let n = self.r.calls.iter().filter(|c| LAUNCH_KIND.contains(&c.1)).count();
                KIND_HASH[n][i]
            } else if out == self.spec {
                KIND_SPEC[i]
            } else {
                KIND_POINT[i]
            };
            self.call(site, function);
        }
        fn a20a50(&mut self, _: u64, at: u64, record_at: u64) -> u64 {
            let site = if record_at == RECORD + 0x10 { 0xc4cc2f } else { 0xc4cc65 };
            self.call(site, 0xa20a50);
            at
        }
        fn f30d620(&mut self, _: i32, _: i32) -> u32 {
            self.call(0xc4cc88, 0x30d620);
            0
        }
        fn f9b3010(&mut self, _: u64, _: u64) {
            self.call(0xc4cc99, 0x9b3010);
        }
        fn unit_new(&mut self, _: u64) -> u64 {
            self.call(0xc4cca3, 0x996c50);
            self.r.next_is(0xc4cdba) as u64 * UNIT
        }
        fn b7e790(&mut self, _: u64, _: u64, _: u64) {
            self.call(0xc4cdba, 0xb7e790);
        }
        fn f99fd40(&mut self, _: u64) -> u64 {
            if self.func == 0x9badb0 {
                self.call(0x9bb904, 0x99fd40);
                return TYPE;
            }
            self.call(0x996c78, 0x99fd40);
            if self.r.next_is(0x996c89) { TYPE } else { 0 }
        }
        fn b13450(&mut self) -> u32 {
            self.call(0x996c89, 0xb13450);
            u32::MAX
        }
        fn a963c0(&mut self) -> u32 {
            self.call(0x996d37, 0xa963c0);
            u32::MAX
        }
        fn f9909b0(&mut self, _: u64, _: u32) -> u64 {
            self.call(0x996e7d, 0x9909b0);
            if self.r.next_is(0x996f1f) { UNIT } else { 0 }
        }
        fn f9badb0(&mut self, _: u64, _: u64) {
            self.call(0x996f1f, 0x9badb0);
        }
        fn f1ab6c10(&mut self) -> u64 {
            self.call(0x9b3d49, 0x1ab6c10);
            0xb000
        }
        fn model_warning(&mut self, _: u64) {
            self.call(0x9b3d9d, 0x280b70);
        }
        fn f63ef50(&mut self, _: u64, _: u64) {
            self.call(0x9b3fdf, 0x63ef50);
        }
        fn f63f170(&mut self, _: u64) {
            self.call(0x9b3ff7, 0x63f170);
        }
        fn b61e60(&mut self, n: u32) -> u64 {
            assert_eq!(n, ACTOR_STREAM);
            let site = if self.func == 0x9badb0 { 0x9bb30c } else { 0x9b400d };
            self.call(site, 0xb61e60);
            0
        }
        fn f1f1cf40(&mut self, _: u64) -> u32 {
            self.call(0x9b4015, 0x1f1cf40);
            0
        }
        fn f1abe7d0(&mut self, _: u64, _: u32) {
            self.call(0x9b4025, 0x1abe7d0);
        }
        fn f1abe8d0(&mut self, _: u64, _: u32) {
            self.call(0x9b4033, 0x1abe8d0);
        }
        fn actor_transform(&mut self, _: u64) {
            self.call(0x9b4057, 0x991190);
            self.call(0x9b41d4, 0x1a282e0);
            self.call(0x9b41ea, 0x1abe6d0);
        }
        fn f6344a0(&mut self, _: u64, _: u64) {
            let site = match self.func {
                0x9b3d10 => 0x9b4218,
                _ if self.late() => 0x9bba0d,
                _ => [0x9bb742, 0x9bb78c][self.nth(0x6344a0)],
            };
            self.call(site, 0x6344a0);
        }
        fn f1b7a9c0(&mut self, message: u64, _: u64) -> u64 {
            self.call(0x9b4229, 0x1b7a9c0);
            message
        }
        fn f9b3d10(&mut self, _: u64, _: u64) {
            self.call(0x9bb6b0, 0x9b3d10);
        }
        fn f679f10(&mut self, _: u64, _: u32, _: u64) {
            self.call(0x9baea4, 0x679f10);
        }
        fn f989880(&mut self) -> u32 {
            self.call(0x9baeda, 0x989880);
            0
        }
        fn f978080(&mut self) -> u32 {
            self.call(0x9baee5, 0x978080);
            0
        }
        fn f97ab00(&mut self) -> u32 {
            self.call(0x9baef0, 0x97ab00);
            0
        }
        fn f6fe8a0(&mut self, _: u64, _: u64) {
            let site = [0x9baf06, 0x9baf12][self.nth(0x6fe8a0)];
            self.call(site, 0x6fe8a0);
        }
        fn faabf10(&mut self, _: u64, i: u32) {
            self.call([0x9baf95, 0x9bafa2, 0x9bafaf][i as usize], 0xaabf10);
        }
        fn f9b8050(&mut self, _: u64, _: u64) {
            self.call(0x9bb1d7, 0x9b8050);
        }
        fn f99c120(&mut self, _: u64, _: u64) {
            self.call(0x9bb20b, 0x99c120);
        }
        fn f9b8030(&mut self, _: u64, _: u32) {
            self.call(0x9bb24e, 0x9b8030);
        }
        fn f99c5e0(&mut self, _: u64, _: u8) {
            self.call(0x9bb265, 0x99c5e0);
        }
        fn fae4930(&mut self) -> u64 {
            self.call(0x9bb272, 0xae4930);
            0
        }
        fn fae81d0(&mut self, _: u64, _: u32, _: u64) {
            self.call(0x9bb283, 0xae81d0);
        }
        fn f99e170(&mut self, _: u64, _: u32) {
            self.call(0x9bb298, 0x99e170);
        }
        fn fb7deb0(&mut self, _: u64) {
            self.call(0x9bb2a0, 0xb7deb0);
        }
        fn fb898f0(&mut self, _: u64) {
            self.call(0x9bb2a8, 0xb898f0);
        }
        fn f99c960(&mut self, _: u64) {
            self.call(0x9bb2b0, 0x99c960);
        }
        fn f99c9a0(&mut self, _: u64) {
            self.call(0x9bb2b8, 0x99c9a0);
        }
        fn f1f1d4e0(&mut self, out: u64, _: i32, _: i32, _: u64) -> u64 {
            self.call(0x9bb320, 0x1f1d4e0);
            out
        }
        fn f997f00(&mut self, _: u64, _: u32, _: u32) {
            self.call(0x9bb32d, 0x997f00);
        }
        fn f9984d0(&mut self, _: u64, _: u64) {
            self.call(0x9bb338, 0x9984d0);
        }
        fn f1a282e0(&mut self, _: u64, _: u64, _: u32) {
            self.call(0x9bb6a4, 0x1a282e0);
        }
        fn f1ab87e0(&mut self, _: u64, _: u8) {
            self.call(0x9bb6cb, 0x1ab87e0);
        }
        fn f1b7a800(&mut self, _: u64, _: u64, _: u64) {
            self.call(0x9bb753, 0x1b7a800);
        }
        fn f1b7a930(&mut self, _: u64, _: u64, _: u64) {
            self.call(0x9bb7a1, 0x1b7a930);
        }
        fn f9b4280(&mut self, _: u64, _: u64, _: u8, _: u64, _: u64, _: u8, _: u8, _: u8, _: u32) {
            self.call(0x9bb804, 0x9b4280);
        }
        fn f9b4470(&mut self, _: u64) -> u64 {
            self.call(0x9bb815, 0x9b4470);
            self.r.next_is(0x9bb824) as u64
        }
        fn f1b1a610(&mut self, _: u64, _: u32) {
            self.call(0x9bb824, 0x1b1a610);
        }
        fn f9ba850(&mut self, _: u64, _: u64) {
            self.call(0x9bb845, 0x9ba850);
        }
        fn f133f530(&mut self, _: u64) {
            self.call(0x9bb87c, 0x133f530);
        }
        fn fa16a40(&mut self, _: u64) {
            self.call(0x9bb883, 0xa16a40);
        }
        fn f133ed50(&mut self, _: u64) {
            self.call(0x9bb88b, 0x133ed50);
        }
        fn f96fba0(&mut self, _: u64) {
            self.call(0x9bb89e, 0x96fba0);
        }
        fn f99aac0(&mut self, _: u64) {
            self.call(0x9bb8a6, 0x99aac0);
        }
        fn fb761b0(&mut self, _: u64, _: u64) {
            self.call(0x9bb8cf, 0xb761b0);
        }
        fn fb76650(&mut self, _: u64, _: u64, _: u64, _: u64) {
            self.call(0x9bb8f1, 0xb76650);
        }
        fn faa4ea0(&mut self, _: u64, _: u64, _: u64) {
            self.call(0x9bb916, 0xaa4ea0);
        }
        fn faa4cb0(&mut self, _: u64, _: u64) {
            self.call(0x9bb93c, 0xaa4cb0);
        }
        fn fa40340(&mut self, _: u64, _: u64, _: u64) {
            self.call(0x9bb957, 0xa40340);
        }
        fn f9b6a60(&mut self, _: u64) {
            self.call(0x9bb982, 0x9b6a60);
        }
        fn fbe0720(&mut self, _: u64, _: i32) {
            self.call(0x9bb9ab, 0xbe0720);
        }
        fn f1abd490(&mut self, _: u64) {
            self.call(0x9bb9d4, 0x1abd490);
        }
        fn f1b7b370(&mut self, message: u64, _: u64, _: u8) -> u64 {
            self.call(0x9bba20, 0x1b7b370);
            message
        }
        fn f9b44b0(&mut self, _: u64, _: u64) {
            self.call(0x9bba2b, 0x9b44b0);
        }
        fn f9a8fa0(&mut self, _: u64) {
            self.call(0x9bba4e, 0x9a8fa0);
        }
        fn f99ebb0(&mut self, _: u64, _: u32) {
            self.call(0x9bba63, 0x99ebb0);
        }
        fn f1cf3990(&mut self, _: u64) {
            self.call(0x9bba6b, 0x1cf3990);
        }
        fn fadd2b0(&mut self, _: u64, _: u64, _: u64, _: u64) {
            self.call(0x9bba8c, 0xadd2b0);
        }
        fn fa18470(&mut self, _: u32, _: u8, _: u64) {
            self.call(0x9bbad5, 0xa18470);
        }
        fn f9d4d50(&mut self, _: u8, _: u32) -> u64 {
            self.call(0x9bbb26, 0x9d4d50);
            0
        }
        fn f9db5f0(&mut self, _: u64, _: u64) {
            self.call(0x9bbb38, 0x9db5f0);
        }
        fn f1cfff00(&mut self, _: u64, _: u32, _: u32, _: u32) {
            self.call(0x9bbbaa, 0x1cfff00);
        }
        fn f137f780(&mut self) -> u64 {
            self.call(0x9bbbef, 0x137f780);
            0
        }
        fn f1cf0320(&mut self, _: u64, _: u64, _: u64, _: u32) {
            self.call(0x9bbc05, 0x1cf0320);
        }
        fn f992980(&mut self, _: u64, i: u32) {
            self.call([0x9bbc51, 0x9bbc64][i as usize], 0x992980);
        }
    }

    pub(crate) fn check_missile_launch(run: &Run) {
        let mut l = Launch::new(run, 0xc4c400);
        missile_launch(&mut l, 0, EFFECT, Some(0x30));
        l.r.check();
    }

    pub(crate) fn check_unit_new(run: &Run) {
        let mut l = Launch::new(run, 0x996c50);
        unit_new(&mut l, 0x6000);
        l.r.check();
    }

    pub(crate) fn check_unit_init(run: &Run) {
        let mut l = Launch::new(run, 0x9badb0);
        unit_init(&mut l, UNIT, SPEC);
        l.r.check();
    }

    pub(crate) fn check_unit_actor(run: &Run) {
        let mut l = Launch::new(run, 0x9b3d10);
        unit_actor(&mut l, UNIT, 0x38);
        l.r.check();
    }

    #[test]
    fn launches_and_units_in_the_trace_format() {
        check_missile_launch(&parse(
            "call 1 0 c4c400 c4b83c c4c465:b504f0 c4c498:b504f0 c4c4c2:a1f4d0 c4c513:a224e0 c4c541:a224e0 \
             c4c569:63f2d0 c4c596:c44b70 c4c5bb:a0fcf0 c4c5e0:c44b70 c4c5f6:b2f0c0 c4c64f:63d5c0 c4c660:a27800 \
             c4c689:63cfa0 c4c69b:1b7a780 c4c6a6:1aba6d0 c4c6b2:9b2ea0 c4c6be:1b7b740 c4c6d0:25d5a0 c4c73f:9b2e40 \
             c4c7a3:a1e490 c4c7d9:201a3e0 c4c7e7:201a3a0 c4cbe3:316030 c4cc65:a20a50 c4cc99:9b3010 c4cca3:996c50 \
             c4cdba:b7e790 c4cdc4:9b2ea0 c4cdf2:b4fbe0 c4cdfb:b4fbe0\n",
            None,
        )[0]);
        // no launch unit, no impact unit: the launch point by 0xa20a50, the facing toward the impact point
        check_missile_launch(&parse(
            "call 1 0 c4c400 c4b83c c4c465:b504f0 c4c498:b504f0 c4c4c2:a1f4d0 c4c513:a224e0 c4c541:a224e0 \
             c4c596:c44b70 c4c5e0:c44b70 c4c73f:9b2e40 c4c7a3:a1e490 c4c7d9:201a3e0 c4c7e7:201a3a0 c4cc2f:a20a50 \
             c4cc65:a20a50 c4cc88:30d620 c4cc99:9b3010 c4cca3:996c50 c4cdba:b7e790 c4cdc4:9b2ea0 c4cdf2:b4fbe0 \
             c4cdfb:b4fbe0\n",
            None,
        )[0]);
        check_unit_new(&parse(
            "call 1 0 996c50 c4cca3 996c78:99fd40 996c89:b13450 996d37:a963c0 996e7d:9909b0 996f1f:9badb0\n",
            None,
        )[0]);
        // the random facing (stream 12) and the model unit's calls
        check_unit_init(&parse(
            "call 1 0 9badb0 996f1f 9bae5a:201a3a0 9baea4:679f10 9baeda:989880 9baee5:978080 9baef0:97ab00              9baf06:6fe8a0 9baf12:6fe8a0 9baf95:aabf10 9bafa2:aabf10 9bafaf:aabf10 9bb19f:201a3a0 9bb1d7:9b8050              9bb20b:99c120 9bb24e:9b8030 9bb265:99c5e0 9bb2a0:b7deb0 9bb2a8:b898f0 9bb2b0:99c960 9bb2b8:99c9a0              9bb30c:b61e60 9bb320:1f1d4e0 9bb32d:997f00 9bb338:9984d0 9bb466:316030 9bb611:316030 9bb6a4:1a282e0              9bb6b0:9b3d10 9bb730:201a3a0 9bb742:6344a0 9bb753:1b7a800 9bb763:25d5a0 9bb77a:201a3a0 9bb78c:6344a0              9bb7a1:1b7a930 9bb7b1:25d5a0 9bb804:9b4280 9bb815:9b4470 9bb824:1b1a610 9bb82d:1b7b740 9bb836:1b7b740              9bb845:9ba850 9bb883:a16a40 9bb88b:133ed50 9bb89e:96fba0 9bb8a6:99aac0 9bb8cf:b761b0 9bb8f1:b76650              9bb904:99fd40 9bb916:aa4ea0 9bb93c:aa4cb0 9bb957:a40340 9bb982:9b6a60 9bb9fd:201a3a0 9bba0d:6344a0              9bba20:1b7b370 9bba2b:9b44b0 9bba37:1b7b740 9bba46:25d5a0 9bba4e:9a8fa0 9bba6b:1cf3990 9bba8c:add2b0              9bbc51:992980 9bbc64:992980
",
            None,
        )[0]);
        check_unit_actor(&parse(
            "call 1 0 9b3d10 9bb6b0 9b3d49:1ab6c10 9b3fdf:63ef50 9b3ff7:63f170 9b400d:b61e60 9b4015:1f1cf40 \
             9b4025:1abe7d0 9b4033:1abe8d0 9b4057:991190 9b41d4:1a282e0 9b41ea:1abe6d0 9b4202:201a3a0 9b4218:6344a0 \
             9b4229:1b7a9c0 9b4238:1aba6d0 9b4242:1b7b740 9b4254:25d5a0\n",
            None,
        )[0]);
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
