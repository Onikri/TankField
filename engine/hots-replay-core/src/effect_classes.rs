//! The effect classes' execute functions (Base98785), called by the effect run [`crate::effect_run`] (`0xb2f150`)
//! through the per-class table `0x36de930`: every class has the same wrapper (a copy of the effect handle, the
//! class's execute function, the copy released) - [`EXECUTE`]; the execute functions of the classes run in the
//! traced window are ported below them.
//!
//! [сессия sim-host, 2026-12-04] Sources: machine code of the table's registration `0xb2bf50` (a block of 6
//! functions per class id passed to `0xb2be30`; the execute wrapper is the 5th, `+0x20`), the 40 wrappers (byte for
//! byte the same as `0xb25c40` but for the call), `0xc52a40` (`CEffectSet`), `0xc52ed0` (`CEffectSwitch`),
//! `0xc45ff0` (`CEffectEnumArea`)
//! (`decomp/scripts/dis_func.py`); checked call by call on every run of loops 1000-1019 of snapshot_07
//! (`full_trace_tree.py --fixtures .. --watch <wrappers, execute functions>`, `tests::check_*`).
//!
//! Effect handles: `handle & ~0x1f` the effect object (catalog instance; its fields per class below), its record
//! `[object + 0x70][handle & 0x1f]`. Contexts (`ctx & ~1`): `+0x50` the owner, whose byte `+0x13c` is the level the
//! catalog links are resolved at.

/// The execute wrapper and the execute function of each effect class (class id, wrapper, execute), from `0xb2bf50`.
pub const EXECUTE: [(u32, u32, u32); 40] = [
    (3, 0xb25b40, 0xc4b570),  // CEffectAbortMissile
    (4, 0xb25ac0, 0xc518f0),  // CEffectAbortChannelOrders
    (5, 0xb25bc0, 0xc310d0),  // CEffectAddTrackedUnit
    (6, 0xb25f40, 0xc31340),  // CEffectClearTrackedUnits
    (7, 0xb26ac0, 0xc317f0),  // CEffectRemoveTrackedUnit
    (8, 0xb25c40, 0xc3c510),  // CEffectApplyBehavior
    (9, 0xb25cc0, 0xc3b8f0),  // CEffectApplyForce
    (10, 0xb25d40, 0xc49ff0), // CEffectApplyKinetic
    (11, 0xb25e40, 0xc51a40), // CEffectCancelOrder
    (12, 0xb25fc0, 0xb32930), // CEffectCreateHealer
    (13, 0xb26040, 0xb563d0), // CEffectCreatePersistent
    (14, 0xb260c0, 0xc3e0e0), // CEffectCreateUnit
    (15, 0xb26140, 0xc41270), // CEffectDamage
    (16, 0xb261c0, 0xb32a20), // CEffectDestroyHealer
    (17, 0xb26240, 0xb56470), // CEffectDestroyPersistent
    (18, 0xb262c0, 0xc45ff0), // CEffectEnumArea
    (19, 0xb263c0, 0xc315b0), // CEffectEnumTrackedUnits
    (20, 0xb26340, 0xc46260), // CEffectEnumMagazine
    (21, 0xb26440, 0xc463d0), // CEffectEnumTransport
    (22, 0xb264c0, 0xc51c70), // CEffectIssueOrder
    (23, 0xb26540, 0xc4b620), // CEffectLaunchMissile
    (24, 0xb265c0, 0xc4b890), // CEffectLaunchMissileAdvanced
    (25, 0xb26640, 0xc3c6f0), // CEffectModifyBehaviorBuffDuration
    (26, 0xb26740, 0xc4deb0), // CEffectModifyPlayer
    (27, 0xb266c0, 0xc4dd80), // CEffectModifyCatalogNumeric
    (28, 0xb26840, 0xc4e3b0), // CEffectModifyUnit
    (29, 0xb268c0, 0xc4bbb0), // CEffectRedirectMissile
    (30, 0xb26940, 0xc4a6b0), // CEffectReleaseMagazine
    (31, 0xb269c0, 0xc3c9f0), // CEffectRemoveBehavior
    (32, 0xb26a40, 0xc4a190), // CEffectRemoveKinetic
    (33, 0xb26b40, 0xc4a790), // CEffectReturnMagazine
    (34, 0xb26bc0, 0xc52a40), // CEffectSet
    (35, 0xb26c40, 0xc52ed0), // CEffectSwitch
    (36, 0xb26cc0, 0xc53430), // CEffectTeleport
    (37, 0xb26d40, 0xc3cc10), // CEffectTransferBehavior
    (38, 0xb26dc0, 0xc543c0), // CEffectUseCalldown
    (39, 0xb26e40, 0xc4a870), // CEffectUseMagazine
    (40, 0xb267c0, 0xc50b40), // CEffectModifyTokenCount
    (41, 0xb25dc0, 0xc513e0), // CEffectApplyOffset
    (42, 0xb25ec0, 0xc3dc10), // CEffectCancelTargeting
];

/// The return address of the execute call inside a wrapper (`wrapper + 0x50`).
pub const WRAPPER_CALL_RET: u32 = 0x50;

/// The engine as the effect classes see it.
pub trait ClassHost {
    // the wrapper
    /// A counted copy of the effect handle (`lock xadd [object + 0x78], 0x100` unless the object is null).
    fn copy_handle(&mut self, effect: u64) -> u64;
    /// The copy released: `lock add [(handle & ~0x1f) + 0x78], -0x100`, `0x16046d0` when the count drops to 0;
    /// nothing for a handle below `0x20` (no object).
    fn drop_handle(&mut self, effect: u64);
    /// The class's execute function `execute(ctx, &copy)`.
    fn execute(&mut self, execute: u32, ctx: u64, effect: u64);

    // shared
    /// The context's level: `[[ctx & ~1] + 0x50] + 0x13c` (a byte).
    fn context_level(&mut self, ctx: u64) -> u8;
    /// Memory of the engine at `address`.
    fn read_u8(&mut self, address: u64) -> u8;
    fn read_u16(&mut self, address: u64) -> u16;
    fn read_u32(&mut self, address: u64) -> u32;
    fn read_u64(&mut self, address: u64) -> u64;
    /// The effect's record `[(effect & ~0x1f) + 0x70][effect & 0x1f]`.
    fn record(&mut self, effect: u64) -> u64;
    /// `0x5f1510(&link)`: the catalog link (a value) is empty.
    fn link_empty(&mut self, link: u64) -> bool;
    /// `0x5f2f90(&link, &out, level)`: the effect of a catalog link field at `at` (an address).
    fn effect_of(&mut self, at: u64, level: u8) -> u64;
    /// `0x9b2e40(&ctx, 1)`: a new context.
    fn new_context(&mut self) -> u64;
    /// `0xa1e7a0(parent & ~1, &tmp, target, 0)`, `0x9b2f70(&ctx, &tmp)`, `0x9b2ea0(&tmp)`: the context of a target
    /// link (`target` the address of the field).
    fn context_a1e7a0(&mut self, ctx: u64, parent: u64, target: u64) -> u64;
    /// `0xa1e880(parent & ~1, &tmp)`, `0x9b2f70(&ctx, &tmp)`, `0x9b2ea0(&tmp)`.
    fn context_a1e880(&mut self, ctx: u64, parent: u64) -> u64;
    /// `0xa1e580(parent & ~1, &tmp, 0)`, `0x9b2f70(&ctx, &tmp)`, `0x9b2ea0(&tmp)`.
    fn context_a1e580(&mut self, ctx: u64, parent: u64) -> u64;
    /// `0xa1e580(parent & ~1, &ctx, 0)`: a context made from the parent.
    fn context_of(&mut self, parent: u64) -> u64;
    /// `0x9b2ea0(&ctx)`.
    fn drop_context(&mut self, ctx: u64);
    /// `0xb2f150(&out, &effect, &ctx)`: a nested effect run ([`crate::effect_run`]); `out.0` (0 = it ran).
    fn run(&mut self, effect: u64, ctx: u64) -> u32;

    // CEffectSwitch
    /// `0xa24540(&local, &parent)`, local byte `+0x10` |= 6: the switch's validator context.
    fn validator_context(&mut self, parent: u64) -> u64;
    /// `0x5f3800(&link, &out, level)`: the validator of a link field at `at`.
    fn validator_of(&mut self, at: u64, level: u8) -> u64;
    /// `0x5f20d0(&validator)`.
    fn f20d0(&mut self, validator: u64) -> bool;
    /// `0xa256e0(&result, &validator, &local)`: `result.0` (0 = passes).
    fn validate(&mut self, validator: u64, local: u64) -> u32;
    /// The local's buffer `+8` freed (`0x646570`, `0x1a21c20(.., 0x18)`) when not 0, `0x9b30b0(&local, 0)`,
    /// `0x9b2ea0(&local)`.
    fn end_validator_context(&mut self, local: u64);

    // CEffectEnumArea
    /// `0xb504f0(&scope, ctx, at, &{0x263ff08, 0})`: the scope of a target field at `at`, ended by
    /// [`Self::end_scope`].
    fn b504f0(&mut self, ctx: u64, at: u64) -> u64;
    /// `0xb4fbe0(&scope)`: the end of a scope (`0xb504f0`, `0xb50600`).
    fn end_scope(&mut self, scope: u64);
    /// `0xa224e0(ctx & ~1, key, at)` (`key` the address of an image global).
    fn a224e0(&mut self, ctx: u64, key: u64, at: u64);
    /// `0x828a40(ctx & ~1, &where, object + 0x1a0)`: the area's center target (released at the end).
    fn area_center(&mut self, ctx: u64, effect: u64) -> u64;
    /// The center target's byte `+0x20`.
    fn target_flags(&mut self, target: u64) -> u8;
    /// `0x63f2d0(&target)`: its unit (0 = none).
    fn target_unit(&mut self, target: u64) -> u64;
    /// `0xb2f0c0(unit, &effect, ctx)`.
    fn b2f0c0(&mut self, unit: u64, effect: u64, ctx: u64);
    /// `0x97af80()`.
    fn f97af80(&mut self) -> u32;
    /// `0xc48870(&search)` on the search `{ctx, &effect, 0, ..}`; the enumerator `{0x26f0928, .., ctx}` with the
    /// object's area `+0x258` (16 bytes).
    fn area_search(&mut self, ctx: u64, effect: u64) -> u64;
    /// `0xc45da0(&enumerator, n)`: the units in the area ([`area_enumerate`]).
    fn area_enumerate(&mut self, search: u64, n: u32)
    where
        Self: Sized,
    {
        area_enumerate(self, search, n)
    }
    /// The debug drawing of the area (`0x1ac2930`, `0x1c103a0`, `0x1bffb00(0x3b5b140, ..)`; when that gives a
    /// drawer: `0x201f680(&effect)`, `0x6344a0`, `0x1b76730(.., 0x1a2, ..)`, the local's `vt + 0x18`, `0x1a9cf60`,
    /// `0x1b7b740`).
    fn area_debug_draw(&mut self, effect: u64, search: u64);
    /// `0x63d5c0([ctx & ~1 + 0x50] + 0x238)` (a byte).
    fn f63d5c0(&mut self, ctx: u64) -> u8;
    /// `0xc44f50(&enumerator, flag, &effect)`: the effects on the units found.
    fn area_apply(&mut self, search: u64, flag: u8, effect: u64);
    /// The center target's handle released, the enumerator's vtable `0x26f07c0`.
    fn end_area_search(&mut self, center: u64, search: u64);

    // the area's units (0xc45da0, 0xc45be0)
    /// `0xc49330(search, &n, -1)`: the number of units found and the found units per area (`0x18` bytes each:
    /// `+0` count, `+0x10` the units, 8 bytes each); released by `0x64c200(&results, n)`.
    fn area_results(&mut self, search: u64) -> (u32, u64);
    fn end_area_results(&mut self, results: u64);
    /// `0x1a28750(&limits, 0, 4 * areas)`: the per-area limits zeroed (a local array).
    fn zero_limits(&mut self, bytes: u64);
    /// `0xb9f3e0(object + 0x268, [search + 0x58], &results[area])`.
    fn b9f3e0(&mut self, effect: u64, search: u64, entry: u64);
    /// The search's virtual `+8` (`[[search] + 8](search)`).
    fn search_v8(&mut self, search: u64) -> u64;
    /// `0xa22240(parent & ~1, value)`.
    fn a22240(&mut self, parent: u64, value: u64);
    /// The new context's unit: `[c + 0x26c] += 1`, `0x63ef50(c + 0xa8, unit)`, byte `+0x267` = 0, `0xa23630(c)`
    /// (`c` = `ctx & ~1`).
    fn context_unit(&mut self, ctx: u64, unit: u64);
    /// `0x5f2940(&link, level)`: the effect of a catalog link (a value).
    fn link_effect(&mut self, link: u64, level: u8) -> u64;
    /// `0xa1d900(context, &id)` (context `& ~1`, may be 0).
    fn a1d900(&mut self, context: u64, id: u32);

    // memory of the image
    /// The address of the image's global at `rva`.
    fn global(&mut self, rva: u32) -> u64;
    fn write_u64(&mut self, address: u64, value: u64);
    fn write_u32(&mut self, address: u64, value: u32);
    fn write_u16(&mut self, address: u64, value: u16);
    fn write_u8(&mut self, address: u64, value: u8);

    // CEffectLaunchMissile
    /// `0xc44b70(ctx & ~1, record + 0x10)`: the launch unit (0 = none).
    fn c44b70(&mut self, ctx: u64, at: u64) -> u64;
    /// One of [`LAUNCH_KIND`] `(&out, at)`: `out` (initialised 0).
    fn launch_kind(&mut self, function: u32, at: u64) -> u64;
    /// `0xa20a50(ctx & ~1, &out, record + 0x10)`: `[out]`.
    fn a20a50(&mut self, ctx: u64, at: u64) -> u64;
    /// `0xc4cea0(&out, ctx, &value, record + 0x78, record + 0x140, -1, 0, -1, 0, 0)` (`out` initialised 0): the
    /// result and `out`.
    fn c4cea0(&mut self, ctx: u64, value: u64, at: u64, at2: u64) -> (bool, u64);
    /// `0xc4c400(ctx, &effect, &out or null)`: the missile launched.
    fn c4c400(&mut self, ctx: u64, effect: u64, out: Option<u64>);

    // CEffectCreatePersistent
    /// `0x828a40(ctx & ~1, &where, at)`: the target of a target field at `at` (released by [`Self::end_target`]).
    fn target_at(&mut self, ctx: u64, at: u64) -> u64;
    /// The target's handle (`where + 8`) released (`0x16046d0` when its count drops to 0).
    fn end_target(&mut self, target: u64);
    /// `0x1f1eb20(pool, n)`: `n` items of a pool.
    fn pool_alloc(&mut self, pool: u64, n: u32) -> u64;
    /// `0xb55c60(persistent)`: its construction.
    fn b55c60(&mut self, persistent: u64);
    /// `0xb57a70(persistent, ctx, &effect)`: the persistent effect started.
    fn b57a70(&mut self, persistent: u64, ctx: u64, effect: u64);

    // behaviors (CEffectModifyTokenCount, CEffectRemoveBehavior)
    /// `0x828fd0(ctx & ~1, at)`: the unit of a target field at `at` (0 = none).
    fn unit_of(&mut self, ctx: u64, at: u64) -> u64;
    /// `0x8298c0(value)`.
    fn f8298c0(&mut self, value: u32) -> u32;
    /// `0xa23e80(unit, value)`: the unit's object for `value` (0 = none).
    fn a23e80(&mut self, unit: u64, value: u32) -> u64;
    /// `0xa23ea0(unit, &out, value)`: `[out]`.
    fn a23ea0(&mut self, unit: u64, value: u32) -> u32;
    /// The virtual function at `offset` of an object's vtable, `(object)`: its result.
    fn virtual_call(&mut self, object: u64, offset: u32) -> u64;
    /// `0xa58ab0(at, &event)`, the event `{0x26f0be0, 0, token, a, b, value}` (`+0`, `+8`, `+0x10`, `+0x18`,
    /// `+0x1c`, `+0x20`; `a`, `b` the record's `+8`, `+0xc`).
    fn a58ab0(&mut self, at: u64, token: u64, a: u32, b: u32, value: u32);
    /// `0xb50600(&scope, ctx, at, &{0x263ff08, 0})`: a scope, ended by [`Self::end_scope`].
    fn b50600(&mut self, ctx: u64, at: u64) -> u64;
    /// `0xa22520(ctx & ~1, key, at)` (`key` the address of an image global).
    fn a22520(&mut self, ctx: u64, key: u64, at: u64);
    /// `0xa0fcf0([ctx & ~1 + 0x50] + 0x238, unit, ctx)`.
    fn a0fcf0(&mut self, ctx: u64, unit: u64);
    /// The behaviors removed: two function objects emptied (`0xc3c420`, `0xa57670`), made - the filter
    /// `{0x26f0628, &effect}` and the callback `{0x26f0658, &effect, ctx}` - and passed to
    /// `0xa59030(behaviors, count, &filter, &callback, all)`, then destroyed (`[vt + 0](f, 0)`, `0x280520` when on
    /// the heap).
    fn remove_behaviors(&mut self, behaviors: u64, count: u32, effect: u64, ctx: u64, all: bool);

    // tracked units (CEffectAddTrackedUnit, CEffectClearTrackedUnits, CEffectEnumTrackedUnits)
    /// `0x5f3950(at, &out, level)`: `out`, the link of a link field at `at`.
    fn f5f3950(&mut self, at: u64, level: u8) -> u64;
    /// `0x5f2290(&link)`.
    fn f5f2290(&mut self, link: u64) -> bool;
    /// `0xa963d0(behaviors, 2, &link, 0)`: the behavior of the link (0 = none).
    fn a963d0(&mut self, behaviors: u64, link: u64) -> u64;
    /// `0xb1fcf0(tracker)`: its list.
    fn b1fcf0(&mut self, tracker: u64) -> u64;
    /// `0x201d930(&handle, &link, &0x10u8, 0)`, the handle initialised `0x10`: the catalog handle of a link (a value).
    fn f201d930(&mut self, link: u64) -> u64;
    /// `0x201d7c0(&handle, 2)`.
    fn f201d7c0(&mut self, handle: &mut u64, n: u32) -> bool;
    /// `0x201d800(&handle, &out)`.
    fn f201d800(&mut self, handle: &mut u64) -> u64;
    /// `0x8214b0(value)`.
    fn f8214b0(&mut self, value: u64) -> u64;
    /// `0xb1fa20(value)`: the shared tracked list (0 = none).
    fn b1fa20(&mut self, value: u64) -> u64;
    /// `0xb1f6b0(value, 1, 0)`: the shared tracked list, made when there is none (0 = none).
    fn b1f6b0(&mut self, value: u64) -> u64;
    /// `0xc30250(list, &{ctx, &behaviors, &effect, object + 0x150})`: the tracked units' effect.
    fn c30250(&mut self, list: u64, ctx: u64, behaviors: u64, effect: u64, at: u64);
    /// `0xb1f130(tracker, &id)`: a unit tracked by a behavior.
    fn b1f130(&mut self, tracker: u64, id: u32);
    /// `0xb1f280(list, &handle, &id)`: a unit tracked in a shared list.
    fn b1f280(&mut self, list: u64, handle: &mut u64, id: u32);
    /// `0xb1f510(tracker)`: a behavior's tracked units cleared.
    fn b1f510(&mut self, tracker: u64);
    /// `0xc2fce0(list, &{&{&effect, ctx, owner, tracker}})`: a behavior's tracked units cleared one by one.
    fn c2fce0(&mut self, list: u64, effect: u64, ctx: u64, owner: u64, tracker: u64);
    /// `0xb1f5a0(list, &handle)`: a shared list's units cleared.
    fn b1f5a0(&mut self, list: u64, handle: &mut u64);
    /// `0xc30000(list, &{&{&effect, &handle, ctx, owner}, list})`: a shared list's units cleared one by one.
    fn c30000(&mut self, list: u64, effect: u64, handle: &mut u64, ctx: u64, owner: u64);

    // CEffectDamage
    /// `0xc40320(&damage, &effect, ctx & ~1)`: the damage (a local of `0x158` bytes), its address.
    fn damage_new(&mut self, ctx: u64, effect: u64) -> u64;
    /// `0x6474b0(dst, src)`: a target's handle copied.
    fn f6474b0(&mut self, dst: u64, src: u64);
    /// `0xc43570(&s)` on `s` = `{ctx, &effect, 0 ..}`: the address of `s` (its point at `+0x2c`, 12 bytes).
    fn c43570(&mut self, ctx: u64, effect: u64) -> u64;
    /// `0x63dc00(target, &out)`: the address of the target's point (12 bytes).
    fn f63dc00(&mut self, target: u64) -> u64;
    /// `0xa22400(ctx & ~1, target, &where)`.
    fn a22400(&mut self, ctx: u64, target: u64, at: u64);
    /// `0xa222f0(ctx & ~1)`.
    fn a222f0(&mut self, ctx: u64);
    /// `0xc403f0(&local)`: a validator context ([`Self::validator_context`]) ended.
    fn c403f0(&mut self, local: u64);
    /// `0xc40990(unit, ctx, &effect, kind, 0x1000, amount, &damage)`: the damage dealt.
    fn c40990(&mut self, unit: u64, ctx: u64, effect: u64, kind: u32, flags: u32, amount: u32, damage: u64);
    /// `0x71beb0(at, &out, &damage)`: `[result]`.
    fn f71beb0(&mut self, at: u64, damage: u64) -> u32;
    /// The splash event `{0x26f07e0, s, ctx, object + 0x308 (16 bytes)}`, `s` filled by `0xc43570` as in
    /// [`Self::c43570`]: its address.
    fn damage_event(&mut self, ctx: u64, effect: u64) -> u64;
    /// `0xc41020(&event, n)`.
    fn c41020(&mut self, event: u64, n: u32);
    /// `0xc3fb70(&event, flag, &effect)`.
    fn c3fb70(&mut self, event: u64, flag: u8, effect: u64);
    /// `0x9b2ea0(&damage)`: the damage's context released.
    fn end_damage(&mut self, damage: u64);

    // CEffectIssueOrder
    /// `0x202ab30(&order)`: the order (a local), its address.
    fn order_new(&mut self) -> u64;
    /// `0xc520b0(ctx, &effect, &order)`: the order filled in.
    fn c520b0(&mut self, ctx: u64, effect: u64, order: u64);
    /// `0xa53180(&order, behaviors)`: the order issued.
    fn a53180(&mut self, order: u64, behaviors: u64);

    // CEffectDestroyPersistent
    /// `0xa1e490(ctx & ~1, at)`: a byte (the level, `0x10` = any).
    fn a1e490(&mut self, ctx: u64, at: u64) -> u8;
    /// `0x63e130(at, &out)`: the address of a point (`x`, `y`: i32).
    fn f63e130(&mut self, at: u64) -> u64;
    /// `0x201f680(at, &out)`: the address of `out`.
    fn f201f680(&mut self, at: u64) -> u64;
    /// `0xb58510(persistent)`: the persistent destroyed.
    fn b58510(&mut self, persistent: u64);
    /// `0xb581d0(link & ~3)`, `0xb581b0(link & ~3)`: the element of a tagged list link (bit 1).
    fn b581d0(&mut self, link: u64) -> u64;
    fn b581b0(&mut self, link: u64) -> u64;

    // CEffectCreateUnit
    /// A local of the engine function (stack memory) of `bytes`: its address.
    fn local(&mut self, bytes: u32) -> u64;
    /// `0x980450()` (0 = no units can be made).
    fn f980450(&mut self) -> u64;
    /// `0xc3f6a0(&out, &spec.unit, ctx, &effect)`: `out.0` (0 = the unit type resolved into `spec + 0x10`).
    fn c3f6a0(&mut self, spec: u64, ctx: u64, effect: u64) -> u32;
    /// `0xc3e890(&out, &spec, &spec.unit, ctx, &effect, 1)`: the place of the next unit in the spec; `out.0`
    /// (0 = placed). Not ported: a function of `0x785` asm lines on the page of `0xc3e0e0`.
    fn place(&mut self, spec: u64, ctx: u64, effect: u64) -> u32;
    /// `0x30d620(dx, dy)`: the facing of a direction.
    fn f30d620(&mut self, dx: i32, dy: i32) -> u32;
    /// `0x996c50(&spec)`: the unit made (0 = none).
    fn unit_new(&mut self, spec: u64) -> u64;
    /// `0x75ff00(&value, &id, 0, 0, flag)`.
    fn f75ff00(&mut self, value: &mut u32, id: u32, flag: bool);
    /// `0x1b78040(&message, ctx, key)`, `key` the address of an image global.
    fn f1b78040(&mut self, message: u64, ctx: u64, key: u64);
    /// `0x1b951b0(&message, &point)` (12 bytes).
    fn f1b951b0(&mut self, message: u64, point: u64);
    /// `0x1aba6d0(at, &message)`.
    fn f1aba6d0(&mut self, at: u64, message: u64);
    /// `0x9961d0(unit, value)`.
    fn f9961d0(&mut self, unit: u64, value: u64);
    /// `0x8297f0()`.
    fn f8297f0(&mut self) -> u32;
    /// `0xb31990(ctx & ~1, &target, mode)`.
    fn b31990(&mut self, ctx: u64, target: u64, mode: u32);
    /// `0x9b2ea0(&message + 0x40)`, `0x1b7b740(&message)`: the message released.
    fn end_message(&mut self, message: u64);
}

/// The class's execute wrapper: the effect handle copied for the call.
pub fn execute_wrapper<H: ClassHost>(h: &mut H, execute: u32, ctx: u64, effect: u64) {
    let copy = h.copy_handle(effect);
    h.execute(execute, ctx, copy);
    h.drop_handle(copy);
}

/// An effect set executes its populated child slots in authored index order.
pub fn execute_set_slots<H, L, E>(
    host: &mut H,
    count: u32,
    mut link_at: impl FnMut(&mut H, u32) -> Option<L>,
    mut run_slot: impl FnMut(&mut H, u32, L) -> Result<(), E>,
) -> Result<(), E> {
    for slot in 0..count {
        if let Some(link) = link_at(host, slot) {
            run_slot(host, slot, link)?;
        }
    }
    Ok(())
}

/// `0xc52a40(ctx, &effect)` `CEffectSet`: every effect of the record's list (`+0x8` count, `+0x18` links, 8 bytes)
/// that is set runs in a new context: the target of the object's `+0x138` when that is set, else (object `+0x134`)
/// `0xa1e880`, else `0xa1e580`.
pub fn effect_set<H: ClassHost>(h: &mut H, ctx: u64, effect: u64) {
    let object = effect & !0x1f;
    let record = h.record(effect);
    let n = h.read_u32(record + 0x8);
    let _: Result<(), std::convert::Infallible> = execute_set_slots(h, n, |h, i| {
        let record = h.record(effect);
        let at = h.read_u64(record + 0x18) + 8 * u64::from(i);
        let link = h.read_u64(at);
        (link != 0 && !h.link_empty(link)).then_some(link)
    }, |h, i, _| {
        let mut c = h.new_context();
        let target = object + 0x138;
        let link = h.read_u64(target);
        if link != 0 && !h.link_empty(link) {
            c = h.context_a1e7a0(c, ctx, target);
        }
        if c & !1 == 0 && h.read_u8(object + 0x134) != 0 {
            c = h.context_a1e880(c, ctx);
        }
        if c & !1 == 0 {
            c = h.context_a1e580(c, ctx);
        }
        let level = h.context_level(ctx);
        let record = h.record(effect);
        let at = h.read_u64(record + 0x18) + 8 * u64::from(i);
        let child = h.effect_of(at, level);
        h.run(child, c);
        h.drop_context(c);
        Ok(())
    });
}

/// `0xc52ed0(ctx, &effect)` `CEffectSwitch`: the cases (object `+0x130` count, `+0x140` cases of `0x18` bytes:
/// `+0` validator, `+8` effect, `+0x10` go on) in order - a case whose validator passes (or has none) runs its effect
/// and stops the switch unless its `+0x10` is set; when no case stopped it, the default effect `+0x148` runs.
pub fn effect_switch<H: ClassHost>(h: &mut H, ctx: u64, effect: u64) {
    let object = effect & !0x1f;
    let level = h.context_level(ctx);
    let local = h.validator_context(ctx);
    let n = h.read_u32(object + 0x130);
    let mut stopped = false;
    for i in 0..n as u64 {
        let case = h.read_u64(object + 0x140) + 0x18 * i;
        let validator = h.validator_of(case, level);
        if validator != 0 && !h.f20d0(validator) && h.validate(validator, local) != 0 {
            continue;
        }
        let child = h.effect_of(case + 8, level);
        if child == 0 || h.link_empty(child) {
            continue;
        }
        let c = h.context_of(ctx);
        h.run(child, c);
        let case = h.read_u64(object + 0x140) + 0x18 * i;
        let go_on = h.read_u8(case + 0x10) != 0;
        h.drop_context(c);
        if !go_on {
            stopped = true;
            break;
        }
    }
    if !stopped {
        let child = h.effect_of(object + 0x148, level);
        if child != 0 && !h.link_empty(child) {
            let c = h.context_of(ctx);
            h.run(child, c);
            h.drop_context(c);
        }
    }
    h.end_validator_context(local);
}

/// The key `0xa224e0` gets in `CEffectEnumArea` (an image global).
pub const ENUM_AREA_KEY: u32 = 0x3762eb0;

/// `0xc45ff0(ctx, &effect)` `CEffectEnumArea` (object `+0x1a0` the center, `+0x258` the area, `+0x2a8` bit 4 the
/// debug drawing): a unit at the center gets `0xb2f0c0`; the area is searched (`0xc45da0`) and its units get the
/// effects (`0xc44f50`).
pub fn effect_enum_area<H: ClassHost>(h: &mut H, ctx: u64, effect: u64) {
    let object = effect & !0x1f;
    let scope = h.b504f0(ctx, object + 0x1a0);
    let key = h.global(ENUM_AREA_KEY);
    h.a224e0(ctx, key, object + 0x1a0);
    let center = h.area_center(ctx, effect);
    if h.target_flags(center) >> 6 & 1 != 0 {
        let unit = h.target_unit(center);
        if unit != 0 {
            h.b2f0c0(unit, effect, ctx);
        }
    }
    let n = h.f97af80();
    let search = h.area_search(ctx, effect);
    h.area_enumerate(search, n);
    if h.read_u32(object + 0x2a8) >> 4 & 1 != 0 {
        h.area_debug_draw(effect, search);
    }
    let flag = h.f63d5c0(ctx);
    h.area_apply(search, flag, effect);
    h.end_area_search(center, search);
    h.end_scope(scope);
}

/// The size of one area of a `CEffectEnumArea` record (`record + 0x10` count, then the areas).
const AREA: u64 = 0x5c8;

/// `[[at]]`.
fn read_at<H: ClassHost>(h: &mut H, at: u64) -> u64 {
    let p = h.read_u64(at);
    h.read_u64(p)
}

/// `0xc45da0(&search, n)`: the units found go through the areas in order, each to at most its limit (record area
/// `+0xc`; -1: the units left of the total, record `+0x5cd4` (-1: all found; with the object's `+0x2a8` bit 5 less
/// the owner's `+0x1f0`)); every unit counts, but only the ones whose `+0x9c` is at most `n` get the area's effect
/// ([`area_unit`]).
pub fn area_enumerate<H: ClassHost>(h: &mut H, search: u64, n: u32) {
    let (found, results) = h.area_results(search);
    if found != 0 {
        let effect = read_at(h, search + 0x10);
        let object = effect & !0x1f;
        let record = h.record(effect);
        let mut left = h.read_u32(record + 0x5cd4);
        if left == u32::MAX {
            left = found;
        } else if h.read_u32(object + 0x2a8) >> 5 & 1 != 0 {
            let ctx = read_at(h, search + 0x58);
            let owner = h.read_u64((ctx & !1) + 0x50);
            left = left.wrapping_sub(h.read_u32(owner + 0x1f0));
        }
        let areas = h.read_u32(record + 0x10) as u64;
        if areas != 0 {
            h.zero_limits(4 * areas);
        }
        let mut limits = vec![0u32; areas as usize];
        for i in (0..areas).rev() {
            let limit = h.read_u32(record + 0x1c + AREA * i);
            limits[i as usize] = if limit == u32::MAX { left.min(h.read_u32(results + 0x18 * i)) } else { limit };
        }
        for i in 0..areas {
            if limits[i as usize] == 0 {
                continue;
            }
            let entry = results + 0x18 * i;
            h.b9f3e0(effect, search, entry);
            let count = h.read_u32(entry);
            for j in 0..count as u64 {
                if left == 0 || limits[i as usize] == 0 {
                    break;
                }
                let units = h.read_u64(entry + 0x10);
                let unit = h.read_u64(units + 8 * j);
                if h.read_u32(unit + 0x9c) <= n {
                    area_unit(h, search, unit, i);
                }
                left -= 1;
                limits[i as usize] -= 1;
            }
        }
    }
    h.end_area_results(results);
}

/// `0xc45be0(&search, unit, area)`: the area's effect (record area `+0x5c8`) on the unit, in a context made from the
/// search's (`[search + 0x58]`) with the unit; when it ran, `0xa1d900` with the unit's `+0x10` on the context - or,
/// with the object's link `+0x2b0` set, on the first context up the chain (`+8`) whose `+0x1a0` has its `+0x40`.
pub fn area_unit<H: ClassHost>(h: &mut H, search: u64, unit: u64, area: u64) {
    let effect = read_at(h, search + 0x10);
    let at = h.record(effect) + AREA * area + 0x5d8;
    let link = h.read_u64(at);
    if link == 0 || h.link_empty(link) {
        return;
    }
    let ctx = read_at(h, search + 0x58);
    let value = h.search_v8(search);
    h.a22240(ctx, value);
    let c = h.context_of(ctx);
    h.context_unit(c, unit);
    let record = h.record(effect);
    let link = h.read_u64(record + AREA * area + 0x5d8);
    let level = h.context_level(ctx);
    let child = h.link_effect(link, level);
    if h.run(child, c) == 0 {
        let id = h.read_u32(unit + 0x10);
        let object = effect & !0x1f;
        let mut to = read_at(h, search + 0x58) & !1;
        let filter = h.read_u64(object + 0x2b0);
        if filter != 0 && !h.link_empty(filter) && to != 0 {
            let want = h.read_u16(filter + 0x40);
            loop {
                let at = h.read_u64(to + 0x1a0);
                let have = if at != 0 { h.read_u16(at + 0x40) } else { 0xffff };
                if have == want {
                    break;
                }
                to = h.read_u64(to + 8);
                if to == 0 {
                    break;
                }
            }
        }
        h.a1d900(to, id);
    }
    h.drop_context(c);
}

/// `CEffectLaunchMissile`'s functions per kind: the jump table at `0xc4b84c` (cases `0xc4b690`..`0xc4b78f`), indexed by
/// the image's global [`LAUNCH_KIND_GLOBAL`] (a kind past the table: none, the value 0).
pub const LAUNCH_KIND: [u32; 16] = [
    0x3156a0, 0x315750, 0x315800, 0x3158b0, 0x315960, 0x315a10, 0x315ac0, 0x315b70, 0x315c20, 0x315cd0, 0x315d80,
    0x315e20, 0x315ed0, 0x315f80, 0x316030, 0x3160e0,
];
pub const LAUNCH_KIND_GLOBAL: u32 = 0x3366118;

/// `0xc4b620(ctx, &effect)` `CEffectLaunchMissile`: the launch value - from the launch unit (`0xc44b70` on the
/// record's `+0x10`) by the kind's function on its `+0x60`, or without one `0xa20a50` - gives the missile's target
/// (`0xc4cea0` with the record's `+0x78`, `+0x140`), and `0xc4c400` launches it.
pub fn effect_launch_missile<H: ClassHost>(h: &mut H, ctx: u64, effect: u64) {
    let record = h.record(effect);
    let unit = h.c44b70(ctx, record + 0x10);
    let value = if unit != 0 {
        let kind = h.global(LAUNCH_KIND_GLOBAL);
        let kind = h.read_u32(kind);
        match LAUNCH_KIND.get(kind as usize) {
            Some(&function) => h.launch_kind(function, unit + 0x60),
            None => 0,
        }
    } else {
        h.a20a50(ctx, record + 0x10)
    };
    let record = h.record(effect);
    let (made, out) = h.c4cea0(ctx, value, record + 0x78, record + 0x140);
    h.c4c400(ctx, effect, made.then_some(out));
}

/// The pool of persistent effects and their list (globals of the image, `0xb56130`).
pub const PERSISTENT_POOL: u32 = 0x37612f0;
pub const PERSISTENTS: u32 = 0x3761290;

/// `0xb563d0(ctx, &effect)` `CEffectCreatePersistent`: a unit at the target (object `+0x130`) gets `0xb2f0c0`; a new
/// persistent ([`persistent_new`]) starts (`0xb57a70`).
pub fn effect_create_persistent<H: ClassHost>(h: &mut H, ctx: u64, effect: u64) {
    let object = effect & !0x1f;
    let target = h.target_at(ctx, object + 0x130);
    if h.target_flags(target) >> 6 & 1 != 0 {
        let unit = h.target_unit(target);
        if unit != 0 {
            h.b2f0c0(unit, effect, ctx);
        }
    }
    h.end_target(target);
    let persistent = persistent_new(h);
    if persistent != 0 {
        h.b57a70(persistent, ctx, effect);
    }
}

/// `0xb56130()`: a persistent from the pool, constructed (`0xb55c60`), taken out of the list it is in (links `+0`,
/// `+8`, tagged in bit 0 at the list's ends) and put first in [`PERSISTENTS`].
pub fn persistent_new<H: ClassHost>(h: &mut H) -> u64 {
    let pool = h.global(PERSISTENT_POOL);
    let p = h.pool_alloc(pool, 1);
    h.b55c60(p);
    let first = h.read_u64(p);
    if first != 0 {
        let second = h.read_u64(p + 8);
        if first & 1 != 0 && second & 1 != 0 {
            h.write_u64((first & !3) + 8, 0);
            h.write_u64(first & !3, 0);
        } else {
            h.write_u64((first & !3) + 8, second);
            let second = h.read_u64(p + 8);
            let first = h.read_u64(p);
            h.write_u64(second & !3, first);
        }
        h.write_u64(p + 8, 0);
        h.write_u64(p, 0);
    }
    let list = h.global(PERSISTENTS);
    let head = h.read_u64(list);
    let link = if head != 0 {
        h.write_u64((head & !3) + 8, p);
        h.read_u64(list)
    } else {
        h.write_u64(list + 8, p);
        list | 1
    };
    h.write_u64(p, link);
    h.write_u64(p + 8, list | 1);
    h.write_u64(list, p);
    p
}

/// The token counts' modification: the bit of the behaviors' event mask (`+0x148`) for the event (`0x81` = its kind
/// `0` + `0x81`, `0xc50c6d`).
const TOKEN_EVENT_BIT: u64 = 0x81;

/// `0xc50b40(ctx, &effect)` `CEffectModifyTokenCount`: the unit (object `+0x130`) and its behaviors (`0xa23e80` with
/// the object's `+0x138`); the value from the unit of `+0x140` (`0xa23ea0` with `+0x148`, else 0); the event with the
/// token (object `+0x150`, held twice and let go once while the event is made) and the record's `+8`, `+0xc` goes
/// to `0xa58ab0` when the behaviors' mask has its bit.
pub fn effect_modify_token_count<H: ClassHost>(h: &mut H, ctx: u64, effect: u64) {
    let object = effect & !0x1f;
    let behaviors = behaviors_at(h, ctx, object + 0x130);
    if behaviors == 0 {
        return;
    }
    let other = h.unit_of(ctx, object + 0x140);
    let value = if other != 0 {
        let key = h.read_u32(object + 0x148);
        let key = h.f8298c0(key);
        h.a23ea0(other, key)
    } else {
        0
    };
    let record = h.record(effect);
    let token = h.read_u64(object + 0x150);
    if token != 0 {
        h.virtual_call(token, 0x10);
    }
    let at_c = h.read_u32(record + 0xc);
    let at_8 = h.read_u32(record + 8);
    if token != 0 {
        h.virtual_call(token, 0x10);
        h.virtual_call(token, 0x18);
    }
    let mask = behaviors + 0x148;
    if h.read_u8(mask + (TOKEN_EVENT_BIT >> 3)) >> (TOKEN_EVENT_BIT & 7) & 1 != 0 {
        h.a58ab0(mask, token, at_8, at_c, value);
    }
    if token != 0 {
        h.virtual_call(token, 0x18);
    }
}

/// The key `0xa22520` gets in `CEffectRemoveBehavior` (an image global).
pub const REMOVE_BEHAVIOR_KEY: u32 = 0x3762dc8;

/// `0xc3c9f0(ctx, &effect)` `CEffectRemoveBehavior`: in a scope of the target (object `+0x130`), the unit's
/// behaviors (`0xa23e80` with `+0x138`) get `0xb2f0c0` and `0xa0fcf0`, and the record's count (`+0x20`) of them
/// is removed (all when the record's `+0x24`).
pub fn effect_remove_behavior<H: ClassHost>(h: &mut H, ctx: u64, effect: u64) {
    let object = effect & !0x1f;
    let scope = h.b50600(ctx, object + 0x130);
    let key = h.global(REMOVE_BEHAVIOR_KEY);
    h.a22520(ctx, key, object + 0x130);
    let behaviors = behaviors_at(h, ctx, object + 0x130);
    if behaviors != 0 {
        h.b2f0c0(behaviors, effect, ctx);
        h.a0fcf0(ctx, behaviors);
        let record = h.record(effect);
        let count = h.read_u32(record + 0x20);
        let all = h.read_u8(record + 0x24) != 0;
        h.remove_behaviors(behaviors + 0x148, count, effect, ctx, all);
    }
    h.end_scope(scope);
}

/// The behaviors of the unit of a target field at `at` with the key at `at + 8` (`0x828fd0`, `0x8298c0`,
/// `0xa23e80`; 0 = no unit or none).
fn behaviors_at<H: ClassHost>(h: &mut H, ctx: u64, at: u64) -> u64 {
    let unit = h.unit_of(ctx, at);
    if unit == 0 {
        return 0;
    }
    let key = h.read_u32(at + 8);
    let key = h.f8298c0(key);
    h.a23e80(unit, key)
}

/// The behavior that tracks units for a link (`0xa963d0`; it is one when its virtual `+0x140` is 2).
fn tracker<H: ClassHost>(h: &mut H, behaviors: u64, link: u64) -> u64 {
    let tracker = h.a963d0(behaviors, link);
    if tracker != 0 && h.virtual_call(tracker, 0x140) == 2 { tracker } else { 0 }
}

/// The catalog handle of a link for a shared tracked list: `0x201d930`, and when `0x201d7c0(.., 2)` fails it is
/// released and `0x10` (no object); `Some(value)` (`0x201d800`, `0x8214b0`) when its record has `+0x1dc` and
/// `+0x1dd`.
fn shared_handle<H: ClassHost>(h: &mut H, link: u64) -> (u64, Option<u64>) {
    let mut handle = h.f201d930(link);
    if !h.f201d7c0(&mut handle, 2) {
        h.drop_handle(handle);
        handle = 0x10;
    }
    let record = handle & !0x1f;
    if h.read_u8(record + 0x1dc) == 0 || h.read_u8(record + 0x1dd) == 0 {
        return (handle, None);
    }
    let value = h.f201d800(&mut handle);
    let value = h.f8214b0(value);
    (handle, Some(value))
}

/// `0xc315b0(ctx, &effect)` `CEffectEnumTrackedUnits`: the units the behaviors (unit of object `+0x138`, key
/// `+0x140`) track for the link `+0x130` get the effect (`0xc30250` with `+0x150`): a tracking behavior's list, or
/// the shared list of the link's handle.
pub fn effect_enum_tracked_units<H: ClassHost>(h: &mut H, ctx: u64, effect: u64) {
    let object = effect & !0x1f;
    let behaviors = behaviors_at(h, ctx, object + 0x138);
    if behaviors == 0 {
        return;
    }
    let link = h.read_u64(object + 0x130);
    if link == 0 {
        return;
    }
    let level = h.context_level(ctx);
    let id = h.f5f3950(object + 0x130, level);
    let tracker = tracker(h, behaviors, id);
    if tracker != 0 {
        let list = h.b1fcf0(tracker);
        h.c30250(list, ctx, behaviors, effect, object + 0x150);
        return;
    }
    let (handle, value) = shared_handle(h, link);
    if let Some(value) = value {
        let list = h.b1fa20(value);
        if list == 0 {
            h.drop_handle(handle);
            return;
        }
        h.c30250(list + 8, ctx, behaviors, effect, object + 0x150);
    }
    h.drop_handle(handle);
}

/// `0xc310d0(ctx, &effect)` `CEffectAddTrackedUnit`: the unit with behaviors at object `+0x148` (key `+0x150`) is
/// tracked (its `+0x10`) for the link `+0x130` by the behaviors at `+0x138` (key `+0x140`): by their tracking
/// behavior, or in the shared list of the link's handle (made when there is none).
pub fn effect_add_tracked_unit<H: ClassHost>(h: &mut H, ctx: u64, effect: u64) {
    let object = effect & !0x1f;
    if h.read_u64(object + 0x130) == 0 {
        return;
    }
    let owner = behaviors_at(h, ctx, object + 0x138);
    let tracked = behaviors_at(h, ctx, object + 0x148);
    if tracked == 0 {
        return;
    }
    let level = h.context_level(ctx);
    let link = h.f5f3950(object + 0x130, level);
    if link == 0 || h.f5f2290(link) {
        return;
    }
    if owner != 0 {
        let tracker = tracker(h, owner, link);
        if tracker != 0 {
            let id = h.read_u32(tracked + 0x10);
            h.b1f130(tracker, id);
            return;
        }
    }
    let (mut handle, value) = shared_handle(h, link);
    if let Some(value) = value {
        let list = h.b1f6b0(value);
        if list == 0 {
            h.drop_handle(handle);
            return;
        }
        let id = h.read_u32(tracked + 0x10);
        h.b1f280(list + 8, &mut handle, id);
    }
    h.drop_handle(handle);
}

/// `0xc31340(ctx, &effect)` `CEffectClearTrackedUnits`: the units tracked for the link `+0x130` by the behaviors at
/// `+0x138` (key `+0x140`) are cleared - all at once, or with object `+0x148` set one by one (`0xc2fce0`,
/// `0xc30000`) - in their tracking behavior or the shared list of the link's handle (when it has any).
pub fn effect_clear_tracked_units<H: ClassHost>(h: &mut H, ctx: u64, effect: u64) {
    let object = effect & !0x1f;
    if h.read_u64(object + 0x130) == 0 {
        return;
    }
    let owner = behaviors_at(h, ctx, object + 0x138);
    let level = h.context_level(ctx);
    let link = h.f5f3950(object + 0x130, level);
    if owner != 0 {
        let tracker = tracker(h, owner, link);
        if tracker != 0 {
            if h.read_u32(object + 0x148) == 0 {
                h.b1f510(tracker);
            } else {
                let list = h.b1fcf0(tracker);
                h.c2fce0(list, effect, ctx, owner, tracker);
            }
            return;
        }
    }
    let (mut handle, value) = shared_handle(h, link);
    if let Some(value) = value {
        let list = h.b1fa20(value);
        let any = list != 0 && {
            let a = h.read_u32(list + 0x38);
            let b = h.read_u32(list + 0x10);
            a.wrapping_add(b) != 0
        };
        if !any {
            h.drop_handle(handle);
            return;
        }
        if h.read_u32(object + 0x148) == 0 {
            h.b1f5a0(list + 8, &mut handle);
        } else {
            h.c30000(list + 8, effect, &mut handle, ctx, owner);
        }
    }
    h.drop_handle(handle);
}

/// A target (`0x24` bytes: `+0` a u32, `+8` a handle (`0x18` bytes, copied by `0x6474b0`), `+0x20` a u16, `+0x22`
/// a byte) copied from `src` to `dst`.
fn copy_target<H: ClassHost>(h: &mut H, dst: u64, src: u64) {
    let v = h.read_u32(src);
    h.write_u32(dst, v);
    h.f6474b0(dst + 8, src + 8);
    let v = h.read_u16(src + 0x20);
    h.write_u16(dst + 0x20, v);
    let v = h.read_u8(src + 0x22);
    h.write_u8(dst + 0x22, v);
}

/// `0xc41270(ctx, &effect)` `CEffectDamage`, in the scope of the target (object `+0x1a0`): the damage (`0xc40320`)
/// gets the owner's source target (`+0x288`) and player (`+0x2b0`) and the target; the point (the record's `+0x3c8`:
/// `0xc43570`, else the target's `0x63dc00`) goes to `0xa22240`; the object's `+0x130` target to `0xa22400`; when
/// the validator `+0x208` passes, a unit at the target takes the damage (`0xc40990`, the record's `+0x1b0`); the
/// damage's two u32 at `+0x6c`, `+0x80` (or `0x71beb0`, `0x97af80`) go to the context's `+0x27c`; with the record's
/// `+0x3c8` the splash event follows.
pub fn effect_damage<H: ClassHost>(h: &mut H, ctx: u64, effect: u64) {
    let object = effect & !0x1f;
    let scope = h.b504f0(ctx, object + 0x1a0);
    let target = h.target_at(ctx, object + 0x1a0);
    let damage = h.damage_new(ctx, effect);
    let owner = h.read_u64((ctx & !1) + 0x50);
    if owner + 0x288 != damage + 0x10 {
        copy_target(h, damage + 0x10, owner + 0x288);
    }
    let owner = h.read_u64((ctx & !1) + 0x50);
    let player = h.read_u32(owner + 0x2b0);
    h.write_u32(damage + 0x38, player);
    copy_target(h, damage + 0x40, target);
    let record = h.record(effect);
    let point = if h.read_u32(record + 0x3c8) != 0 { h.c43570(ctx, effect) + 0x2c } else { h.f63dc00(target) };
    h.a22240(ctx, point);
    let other = h.target_at(ctx, object + 0x130);
    h.a22400(ctx, other, target);
    h.end_target(other);
    h.a222f0(ctx);
    let validator = h.read_u64(object + 0x208);
    let passes = if validator != 0 && !h.f20d0(validator) {
        let local = h.validator_context(ctx);
        let result = h.validate(validator, local);
        h.c403f0(local);
        result == 0
    } else {
        true
    };
    if passes && h.target_flags(target) >> 6 & 1 != 0 {
        let unit = h.target_unit(target);
        if unit != 0 {
            let n = h.f97af80();
            h.write_u32(damage + 0x80, n);
            h.write_u32(damage + 0x140, 0x1000);
            let record = h.record(effect);
            let amount = h.read_u32(record + 0x1b0);
            let kind = h.read_u32((ctx & !1) + 0x1cc);
            h.c40990(unit, ctx, effect, kind, 0x1000, amount, damage);
        }
    }
    let n = h.read_u32(damage + 0x80);
    let (lo, hi) = if n != u32::MAX {
        (h.read_u32(damage + 0x6c), n)
    } else {
        let hi = h.f97af80();
        h.write_u32(damage + 0x154, hi);
        let handle = read_at(h, damage + 8);
        let record = h.record(handle);
        (h.f71beb0(record + 0x1c0, damage), hi)
    };
    h.write_u32(damage + 0x150, lo);
    h.write_u32(damage + 0x154, hi);
    h.write_u64((ctx & !1) + 0x27c, lo as u64 | (hi as u64) << 32);
    let record = h.record(effect);
    if h.read_u32(record + 0x3c8) != 0 {
        let event = h.damage_event(ctx, effect);
        let n = h.read_u32(damage + 0x80);
        h.c41020(event, n);
        let flag = h.f63d5c0(ctx);
        h.c3fb70(event, flag, effect);
    }
    let handle = h.read_u64(damage + 0x48);
    h.drop_handle(handle);
    let handle = h.read_u64(damage + 0x18);
    h.drop_handle(handle);
    h.end_damage(damage);
    h.end_target(target);
    h.end_scope(scope);
}

/// The keys `0xa22520` / `0xa224e0` get in `CEffectIssueOrder` (image globals).
pub const ISSUE_ORDER_KEYS: [u32; 2] = [0x3763090, 0x3763068];

/// `0xc51c70(ctx, &effect)` `CEffectIssueOrder`: in the scopes of the unit (object `+0x130`) and the target
/// (`+0x160`), the order (`0x202ab30`, `0xc520b0`) goes to the unit's behaviors (key `+0x138`; those get
/// `0xb2f0c0`) by `0xa53180`.
pub fn effect_issue_order<H: ClassHost>(h: &mut H, ctx: u64, effect: u64) {
    let object = effect & !0x1f;
    let unit_scope = h.b50600(ctx, object + 0x130);
    let target_scope = h.b504f0(ctx, object + 0x160);
    let key = h.global(ISSUE_ORDER_KEYS[0]);
    h.a22520(ctx, key, object + 0x130);
    let key = h.global(ISSUE_ORDER_KEYS[1]);
    h.a224e0(ctx, key, object + 0x160);
    let order = h.order_new();
    h.c520b0(ctx, effect, order);
    let behaviors = behaviors_at(h, ctx, object + 0x130);
    if behaviors != 0 {
        h.b2f0c0(behaviors, effect, ctx);
    }
    h.a0fcf0(ctx, behaviors);
    h.a53180(order, behaviors);
    let handle = h.read_u64(order + 0x18);
    h.drop_handle(handle);
    h.end_scope(target_scope);
    h.end_scope(unit_scope);
}

/// The key `0xa224e0` gets in `CEffectDestroyPersistent` (an image global).
pub const DESTROY_PERSISTENT_KEY: u32 = 0x37612c8;

/// `0xb56470(ctx, &effect)` `CEffectDestroyPersistent`, in the scope of the target (object `+0x130`): a unit at the
/// target gets `0xb2f0c0`; the persistents around the target's point are destroyed ([`persistents_destroy`]: the
/// record's `+0x1c` radius, `+0x18` count, `+0x10` link; the value of the unit of `+0x198` (key `+0x1a0`); the level
/// `0xa1e490` of `+0x1a8`).
pub fn effect_destroy_persistent<H: ClassHost>(h: &mut H, ctx: u64, effect: u64) {
    let object = effect & !0x1f;
    let scope = h.b504f0(ctx, object + 0x130);
    let key = h.global(DESTROY_PERSISTENT_KEY);
    h.a224e0(ctx, key, object + 0x130);
    let target = h.target_at(ctx, object + 0x130);
    if h.target_flags(target) >> 6 & 1 != 0 {
        let unit = h.target_unit(target);
        if unit != 0 {
            h.b2f0c0(unit, effect, ctx);
        }
    }
    let unit = h.unit_of(ctx, object + 0x198);
    let value = if unit != 0 {
        let key = h.read_u32(object + 0x1a0);
        let key = h.f8298c0(key);
        h.a23ea0(unit, key)
    } else {
        0
    };
    let record = h.record(effect);
    let level = h.a1e490(ctx, object + 0x1a8);
    let point = h.f63e130(target);
    let radius = h.read_u32(record + 0x1c) as i32;
    let count = h.read_u32(record + 0x18);
    persistents_destroy(h, point, radius, count, record + 0x10, value, level);
    h.end_target(target);
    h.end_scope(scope);
}

/// A tagged list link (`0xb561e0`): untagged the element, bit 0 the end, else (bit 1) through `0xb581b0`.
fn list_next<H: ClassHost>(h: &mut H, link: u64) -> u64 {
    if link & 3 == 0 {
        link
    } else if link & 1 != 0 {
        0
    } else {
        h.b581b0(link & !3)
    }
}

/// `0xb561e0(&point, radius, count, &link, &value, level)`: the persistents (the list at [`PERSISTENTS`] `+ 8`, on
/// through `+8`) that are not ending (`+0x34` = 4), whose owner (`[[+0x18] & ~1 + 0x50]`) matches - the value (not 0
/// or -1) its `+0x288` (when its `+0x2a8` bit 6), the level (not `0x10`) its `+0x13c` - whose effect (`0x201f680` of
/// `+0x20`) has the link's `+0x40` (when the link is set) and whose point (`+0x48`) is within the radius
/// (`(d * d) >> 12` per axis against `(r * r) >> 12`) are destroyed (`0xb58510`), at most `count` (0: as many as the
/// list has).
pub fn persistents_destroy<H: ClassHost>(h: &mut H, point: u64, radius: i32, count: u32, link: u64, value: u32,
                                         level: u8) {
    let list = h.global(PERSISTENTS) + 8;
    let first = h.read_u64(list);
    let mut left = count;
    if left == 0 && first & 1 == 0 {
        let mut at = if first & 3 == 0 { first } else { h.b581d0(first & !3) };
        while at != 0 {
            let next = h.read_u64(at + 8);
            left += 1;
            if next & 3 == 0 {
                at = next;
            } else if next & 1 != 0 {
                break;
            } else {
                at = h.b581d0(next & !3);
            }
        }
    }
    let mut p = list_next(h, first);
    while p != 0 {
        if left == 0 {
            return;
        }
        if persistent_matches(h, p, point, radius, link, value, level) {
            h.b58510(p);
            left -= 1;
        }
        let next = h.read_u64(p + 8);
        p = list_next(h, next);
    }
}

/// One persistent of [`persistents_destroy`].
fn persistent_matches<H: ClassHost>(h: &mut H, p: u64, point: u64, radius: i32, link: u64, value: u32, level: u8)
                                    -> bool {
    if h.read_u32(p + 0x34) == 4 {
        return false;
    }
    if value.wrapping_sub(1) <= 0xffff_fffd {
        let c = h.read_u64(p + 0x18);
        let owner = h.read_u64((c & !1) + 0x50);
        let has = if h.read_u8(owner + 0x2a8) >> 6 & 1 != 0 { h.read_u32(owner + 0x288) } else { 0 };
        if has != value {
            return false;
        }
    }
    if level != 0x10 {
        let c = h.read_u64(p + 0x18);
        let owner = h.read_u64((c & !1) + 0x50);
        if level != h.read_u8(owner + 0x13c) {
            return false;
        }
    }
    let want = h.read_u64(link);
    if want != 0 {
        let out = h.f201f680(p + 0x20);
        let effect = h.read_u64(out);
        let has = if effect != 0 { h.read_u16(effect + 0x40) } else { 0xffff };
        let want = h.read_u16(want + 0x40);
        if has != want {
            return false;
        }
    }
    let at = h.f63e130(p + 0x48);
    let (x, px) = (h.read_u32(point), h.read_u32(at));
    let (y, py) = (h.read_u32(point + 4), h.read_u32(at + 4));
    let dx = x.wrapping_sub(px) as i32 as i64;
    let dy = y.wrapping_sub(py) as i32 as i64;
    let r = radius as i64;
    let d = ((dy * dy) >> 12) as i32;
    let d = d.wrapping_add(((dx * dx) >> 12) as i32);
    d <= ((r * r) >> 12) as i32
}

/// The key `0x1b78040` gets in `CEffectCreateUnit` (an image global).
pub const CREATE_UNIT_MESSAGE_KEY: u32 = 0x3762e00;

/// `CEffectCreateUnit`'s functions per kind: the jump table at `0xc3e83c` (cases `0xc3e4d0`..`0xc3e5b4`) has the
/// functions of [`LAUNCH_KIND`] in the same order, indexed by [`LAUNCH_KIND_GLOBAL`].
pub const CREATE_UNIT_KIND: [u32; 16] = LAUNCH_KIND;

/// `0xc3e0e0(ctx, &effect)` `CEffectCreateUnit`, in the scopes of the unit (object `+0x130`) and the place
/// (`+0x198`): a unit at `+0x130` gets `0xb2f0c0`, `0xa0fcf0`; the spec (`0x60` bytes: `+0` x, `+4` y, `+8` facing
/// (`0x7fffffff` = none), `+0x10` the unit type's handle (`0xc3f6a0`), `+0x18` flags `0x204` with bits 2, 9, 13 from
/// the object's `+0x200` bits 9, 0, 6, `+0x24`..`+0x2c` `0x1000`, `+0x30` `0xff`, `+0x38` a context, `+0x40` the
/// owner's `+0x128`, `+0x50` its `+0x210` (with its `+0x230` bit 6)) makes the record's count (`+0x20`) of units,
/// each placed (`0xc3e890`), facing away from the place (object `+0x200` bit 7, the type's `+0xdc` bit 1), made
/// (`0x996c50`), told (`0x1b78040` .. `0x9961d0`) and given the record's effect (`+0x10`) in a context of its own.
pub fn effect_create_unit<H: ClassHost>(h: &mut H, ctx: u64, effect: u64) {
    let object = effect & !0x1f;
    let unit_scope = h.b504f0(ctx, object + 0x130);
    let place_scope = h.b504f0(ctx, object + 0x198);
    let place = h.target_at(ctx, object + 0x198);
    let point = h.f63e130(place);
    let target = h.target_at(ctx, object + 0x130);
    let unit = if h.target_flags(target) >> 6 & 1 != 0 { h.target_unit(target) } else { 0 };
    let record = h.record(effect);
    let count = h.read_u32(record + 0x20);
    if unit != 0 {
        h.b2f0c0(unit, effect, ctx);
        h.a0fcf0(ctx, unit);
    }
    if h.f980450() != 0 {
        create_units(h, ctx, effect, count, point, place);
    }
    h.end_target(target);
    h.end_target(place);
    h.end_scope(place_scope);
    h.end_scope(unit_scope);
}

/// The spec and the units of [`effect_create_unit`] (`0xc3e226`..`0xc3e7b1`).
fn create_units<H: ClassHost>(h: &mut H, ctx: u64, effect: u64, count: u32, point: u64, place: u64) {
    let object = effect & !0x1f;
    let spec = h.local(0x60);
    h.write_u32(spec, 0x7fff_ffff);
    h.write_u64(spec + 4, 0x7fff_ffff);
    h.write_u64(spec + 0x10, 0x10);
    h.write_u64(spec + 0x18, 0x204);
    h.write_u32(spec + 0x20, 0);
    for at in [0x24, 0x28, 0x2c] {
        h.write_u32(spec + at, 0x1000);
    }
    h.write_u16(spec + 0x30, 0xff);
    let c = h.new_context();
    h.write_u64(spec + 0x38, c);
    h.write_u64(spec + 0x40, 0);
    h.write_u64(spec + 0x48, 0);
    h.write_u32(spec + 0x50, 0);
    h.write_u64(spec + 0x58, 0);
    h.write_u32(spec + 8, 0x7fff_ffff);
    if h.c3f6a0(spec, ctx, effect) == 0 {
        let owner = h.read_u64((ctx & !1) + 0x50);
        let v = h.read_u64(owner + 0x128);
        h.write_u64(spec + 0x40, v);
        let owner = h.read_u64((ctx & !1) + 0x50);
        let player = if h.read_u8(owner + 0x230) >> 6 & 1 != 0 { h.read_u32(owner + 0x210) } else { 0 };
        h.write_u32(spec + 0x50, player);
        let mut flags = h.read_u32(spec + 0x18);
        let bits = h.read_u32(object + 0x200);
        flags = if bits >> 9 & 1 != 0 { flags | 4 } else { flags & !4 };
        h.write_u32(spec + 0x18, flags);
        let bits = h.read_u8(object + 0x200);
        flags = if bits & 1 != 0 { flags | 1 << 9 } else { flags & !(1 << 9) };
        h.write_u32(spec + 0x18, flags);
        let bits = h.read_u32(object + 0x200);
        flags = if bits >> 6 & 1 != 0 { flags | 1 << 13 } else { flags & !(1 << 13) };
        h.write_u32(spec + 0x18, flags);
        let owner_unit = h.unit_of(ctx, object + 0x230);
        let mut value = if owner_unit != 0 {
            let key = h.read_u32(object + 0x238);
            let key = h.f8298c0(key);
            h.a23ea0(owner_unit, key)
        } else {
            0
        };
        let flag = value.wrapping_sub(1) <= 0xffff_fffd && h.read_u32(object + 0x200) >> 8 & 1 != 0;
        for _ in 0..count {
            if h.place(spec, ctx, effect) != 0 {
                break;
            }
            if h.read_u32(object + 0x200) >> 7 & 1 != 0 {
                let unit_type = h.read_u64(spec + 0x10) & !0x1f;
                if h.read_u8(unit_type + 0xdc) & 2 != 0 {
                    let (x, px) = (h.read_u32(spec), h.read_u32(point));
                    let (y, py) = (h.read_u32(spec + 4), h.read_u32(point + 4));
                    let facing = h.f30d620(x.wrapping_sub(px) as i32, py.wrapping_sub(y) as i32);
                    h.write_u32(spec + 8, facing);
                }
            }
            let unit = h.unit_new(spec);
            if unit != 0 {
                create_unit_told(h, ctx, effect, unit, place, &mut value, flag);
            }
        }
    }
    let c = h.read_u64(spec + 0x38);
    h.drop_context(c);
    let handle = h.read_u64(spec + 0x10);
    h.drop_handle(handle);
}

/// One unit made by [`effect_create_unit`] (`0xc3e450`..`0xc3e762`).
fn create_unit_told<H: ClassHost>(h: &mut H, ctx: u64, effect: u64, unit: u64, place: u64, value: &mut u32,
                                  flag: bool) {
    let object = effect & !0x1f;
    if value.wrapping_sub(1) <= 0xffff_fffd {
        let id = h.read_u32(unit + 0x10);
        h.f75ff00(value, id, flag);
    }
    let message = h.local(0x50);
    let key = h.global(CREATE_UNIT_MESSAGE_KEY);
    h.f1b78040(message, ctx, key);
    let kind = h.global(LAUNCH_KIND_GLOBAL);
    let kind = h.read_u32(kind);
    let b = h.read_u8(message + 0x48);
    h.write_u8(message + 0x48, b | 2);
    let out = match CREATE_UNIT_KIND.get(kind as usize) {
        Some(&function) => h.launch_kind(function, unit + 0x60),
        None => 0,
    };
    let at = h.local(12);
    h.write_u64(at, out);
    let z = h.read_u32(unit + 0x68);
    h.write_u32(at + 8, z);
    h.f1b951b0(message, at);
    let actor = h.read_u64(unit + 0x210);
    h.f1aba6d0(actor, message);
    let value_248 = h.read_u64((ctx & !1) + 0x248);
    h.f9961d0(unit, value_248);
    let record = h.record(effect);
    let link = h.read_u64(record + 0x10);
    if link != 0 && !h.link_empty(link) {
        let c = h.context_of(ctx);
        let mode = if h.read_u32(object + 0x1a0) != 0x19 && h.read_u64(object + 0x198) == 0 {
            match h.f8297f0() {
                5 => 1,
                6 => 2,
                7 => 3,
                8 => 4,
                _ => 0,
            }
        } else {
            0
        };
        h.b31990(c, place, mode);
        h.context_unit(c, unit);
        let level = h.context_level(c);
        let record = h.record(effect);
        let child = h.effect_of(record + 0x10, level);
        h.run(child, c);
        h.drop_context(c);
    }
    h.end_message(message);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::trace_fixture::{parse, Run};

    type Call = (u32, u32);

    /// The recorder: calls in order; a decision is whether the trace's next call is the one the code makes on that
    /// path (both lists are in the same order, so the comparison checks the order and the conditions together).
    pub(crate) struct Recorder {
        pub traced: Vec<Call>,
        pub calls: Vec<Call>,
    }

    impl Recorder {
        pub fn new(run: &Run) -> Self {
            Recorder { traced: run.call_list(), calls: Vec::new() }
        }
        pub fn next_is(&self, site: u32) -> bool {
            self.traced.get(self.calls.len()).is_some_and(|c| c.0 == site)
        }
        pub fn call(&mut self, site: u32, target: u32) {
            self.calls.push((site, target));
        }
        /// A virtual call at `site`: the trace's target.
        pub fn virtual_call(&mut self, site: u32) {
            let target = self.traced.get(self.calls.len()).filter(|c| c.0 == site).map_or(0, |c| c.1);
            self.call(site, target);
        }
        pub fn check(&self) {
            crate::trace_fixture::assert_same_calls(&self.calls, &self.traced);
        }
    }

    /// The function the recorder is in (the sites of the shared host calls differ per class).
    struct Classes {
        r: Recorder,
        func: u32,
        wrapper: u32,
        /// 0xc45da0: the units per area (one 0xc45be0 per unit that shows, its 0x5f1510 at c45c2c)
        units: Vec<u32>,
    }

    /// 0xc45da0's recorder memory: the search, its effect pointer and context pointer, the found units per area
    /// (`0x18` each), the units arrays, the unit.
    const SEARCH: u64 = 0x3000;
    const RESULTS: u64 = 0x40_0000;
    const UNITS: u64 = 0x50_0000;
    const UNIT: u64 = 0x60_0000;

    impl Classes {
        fn site(&self, by: &[(u32, u32)]) -> u32 {
            by.iter().find(|(f, _)| *f == self.func).unwrap_or_else(|| panic!("no site in {:x}", self.func)).1
        }
        fn site2(&self, by: &[(u32, (u32, u32))]) -> (u32, u32) {
            by.iter().find(|(f, _)| *f == self.func).unwrap_or_else(|| panic!("no site in {:x}", self.func)).1
        }
        fn sites(&self, by: Sites) -> &'static [u32] {
            by.iter().find(|(f, _)| *f == self.func).unwrap_or_else(|| panic!("no sites in {:x}", self.func)).1
        }
        /// How many calls to `target` the recorder has made.
        fn nth(&self, target: u32) -> usize {
            self.r.calls.iter().filter(|c| c.1 == target).count()
        }
    }

    impl ClassHost for Classes {
        fn copy_handle(&mut self, effect: u64) -> u64 {
            effect
        }
        fn drop_handle(&mut self, _: u64) {}
        fn execute(&mut self, execute: u32, _: u64, _: u64) {
            self.r.call(self.wrapper + WRAPPER_CALL_RET, execute);
        }
        fn context_level(&mut self, _: u64) -> u8 {
            0
        }
        fn read_u8(&mut self, at: u64) -> u8 {
            match self.func {
                // CEffectSet +0x134: 0xa1e880 next
                0xc52a40 => self.r.next_is(0xc52b55) as u8,
                // CEffectSwitch case +0x10: the loop goes on (another case or the default) after the context drop
                0xc52ed0 => {
                    let after = self.r.traced.get(self.r.calls.len() + 1).map(|c| c.0);
                    matches!(after, Some(0xc52f6d) | Some(0xc53046)) as u8
                }
                // the token event's bit: set when 0xa58ab0 follows
                0xc50b40 => (self.r.next_is(0xc50ca6) as u8) << 1,
                0xc3c9f0 | 0xc41270 | 0xb56470 => 0,
                // CreateUnit: the unit type turns its units (+0xdc bit 1); the object's +0x200 byte, the message
                0xc3e0e0 if at == 0xdc => 2,
                0xc3e0e0 => 0,
                // a shared handle's record +0x1dc, +0x1dd: set when its 0x201d800 follows
                0xc315b0 | 0xc310d0 | 0xc31340 => {
                    [0xc31763, 0xc312a3, 0xc314d5].iter().any(|&s| self.r.next_is(s)) as u8
                }
                f => panic!("byte in {f:x}"),
            }
        }
        fn read_u16(&mut self, at: u64) -> u16 {
            match self.func {
                0xc41270 => 0,
                // a persistent's effect has the link's +0x40 when its point is asked for next
                0xb56470 if at == 0x41 => 1,
                0xb56470 => if self.r.next_is(0xb56345) { 1 } else { 2 },
                _ => panic!("u16 at {at:x}"),
            }
        }
        fn read_u32(&mut self, at: u64) -> u32 {
            match (self.func, at) {
                (0xc50b40, _) | (0xc3c9f0, _) => 0,
                // Damage: the record's +0x3c8 (the point by 0xc43570, the splash) shows as its 0xc43570; the damage's
                // +0x80 is -1 when the second 0x97af80 follows
                (0xc41270, 0x13c8) => (self.r.next_is(0xc413df) || self.r.next_is(0xc41635)) as u32,
                (0xc41270, a) if a == DAMAGE + 0x80 => if self.r.next_is(0xc41589) { u32::MAX } else { 0 },
                (0xc41270, _) => 0,
                (0xc51c70, _) => 0,
                // CreateUnit: the count (one 0x996c50 per unit), the object's +0x200 (bit 7: the facing shows as its
                // 0x30d620; bit 9 / 6 / 8 make no calls)
                (0xc3e0e0, a) if a == LAUNCH_KIND_GLOBAL as u64 => {
                    let next = self.r.traced.get(self.r.calls.len()).map(|c| c.1);
                    LAUNCH_KIND.iter().position(|&f| Some(f) == next).unwrap_or(16) as u32
                }
                (0xc3e0e0, 0x1020) => self.r.traced.iter().filter(|c| c.0 == 0xc3e444).count() as u32,
                (0xc3e0e0, 0x220) => (self.r.next_is(0xc3e436) as u32) << 7,
                (0xc3e0e0, _) => 0,
                // DestroyPersistent: the count is the destroyed ones when the walk ends at a 0xb58510 (else all);
                // a persistent's point is at the target's when it is destroyed next
                (0xb56470, 0x1018) => {
                    let last = self.r.traced.iter().rev().find(|c| c.0 != 0xb565fe).map(|c| c.0);
                    let destroyed = self.r.traced.iter().filter(|c| c.0 == 0xb56386).count() as u32;
                    if last == Some(0xb56386) { destroyed } else { 0 }
                }
                (0xb56470, PERSISTENT_POINT) => if self.r.next_is(0xb56386) { 0 } else { 0x10000 },
                (0xb56470, _) => 0,
                // ClearTrackedUnits +0x148: one by one when 0xc2fce0 / 0xc30000 follows; a shared list has units
                (0xc31340, 0x168) => (self.r.next_is(0xc31446) || self.r.next_is(0xc31589)) as u32,
                (0xc31340, _) => 1,
                (0xc315b0, _) | (0xc310d0, _) => 0,
                // the launch kind: the case whose call follows (past the table: none)
                (0xc4b620, a) if a == LAUNCH_KIND_GLOBAL as u64 => {
                    let next = self.r.traced.get(self.r.calls.len()).map(|c| c.1);
                    LAUNCH_KIND.iter().position(|&f| Some(f) == next).unwrap_or(16) as u32
                }
                // all found units count (-1: the total is the found units, 1000), every area has no own limit
                (0xc45da0, 0x6cd4) => u32::MAX,
                (0xc45da0, 0x1010) => self.units.len() as u32,
                (0xc45da0, a) if (0x101c..RESULTS).contains(&a) && (a - 0x101c) % AREA == 0 => u32::MAX,
                (0xc45da0, a) if (RESULTS..UNITS).contains(&a) => self.units[((a - RESULTS) / 0x18) as usize],
                // the unit: +0x9c within n, +0x10 its id
                (0xc45da0, a) if a == UNIT + 0x9c || a == UNIT + 0x10 => 0,
                // the debug drawing shows as its 0x1ac2930
                (0xc45ff0, 0x2c8) => (self.r.next_is(0xc4612e) as u32) << 4,
                // the counts: one 0x5f1510 per set entry / one 0x5f3800 per switch case
                (0xc52a40, 0x1008) => self.r.traced.iter().filter(|c| c.0 == 0xc52aab).count() as u32,
                (0xc52ed0, 0x150) => self.r.traced.iter().filter(|c| c.0 == 0xc52f6d).count() as u32,
                other => panic!("u32 at {other:x?}"),
            }
        }
        fn read_u64(&mut self, at: u64) -> u64 {
            match (self.func, at) {
                // the new persistent's links and the list: empty
                (0xb563d0, _) => 0,
                // Damage: the validator +0x208 shows as its 0x5f20d0; the owner, the damage's handles
                (0xc41270, 0x228) => self.r.next_is(0xc4149d) as u64,
                (0xc41270, 0x50) => 0x4000,
                (0xc41270, _) => 0,
                (0xc51c70, _) => 0,
                // CreateUnit: the unit type's handle (no object), the record's effect link (shows as its
                // 0x5f1510), the object's +0x198 (0: 0x8297f0 asked for the mode)
                (0xc3e0e0, a) if a == SPEC + 0x10 => 0x10,
                (0xc3e0e0, 0x1010) => self.r.next_is(0xc3e633) as u64,
                (0xc3e0e0, 0x1b8) => !self.r.next_is(0xc3e670) as u64,
                (0xc3e0e0, _) => 0,
                // DestroyPersistent: the list of the persistents that show, the link set when an effect is asked for
                (0xb56470, a) if a == PERSISTENTS as u64 + 8 => (self.persistents() != 0) as u64 * PERSISTENT,
                (0xb56470, a) if a >= PERSISTENT && a < PERSISTENT + 0x100 * self.persistents() && a & 0xff == 8 => {
                    let next = a - 8 + 0x100;
                    if next < PERSISTENT + 0x100 * self.persistents() { next } else { 0 }
                }
                (0xb56470, 0x1010) => self.r.traced.iter().any(|c| c.0 == 0xb5630c) as u64,
                (0xb56470, PERSISTENT_EFFECT) => 0x300_0000,
                (0xb56470, _) => 0,
                // the token: set when it is held
                (0xc50b40, 0x170) => self.r.next_is(0xc50c14) as u64,
                // the tracked units' link +0x130: set when the class goes on
                (0xc315b0, 0x150) => self.r.next_is(0xc31662) as u64,
                (0xc310d0, 0x150) => self.r.next_is(0xc31118) as u64,
                (0xc31340, 0x150) => self.r.next_is(0xc3138f) as u64,
                (0xc45da0, a) if a == SEARCH + 0x10 => SEARCH + 0x100,
                (0xc45da0, a) if a == SEARCH + 0x100 => 0x20,
                (0xc45da0, a) if a == SEARCH + 0x58 => SEARCH + 0x200,
                (0xc45da0, a) if a == SEARCH + 0x200 => 0,
                // the object's +0x2b0: set when its 0x5f1510 follows
                (0xc45da0, 0x2d0) => self.r.next_is(0xc45d33) as u64,
                // an area's effect link: set (a unit that shows calls its 0x5f1510)
                (0xc45da0, a) if (0x15d8..RESULTS).contains(&a) && (a - 0x15d8) % AREA == 0 => 1,
                (0xc45da0, a) if (RESULTS..UNITS).contains(&a) => UNITS,
                (0xc45da0, a) if (UNITS..UNIT).contains(&a) => UNIT,
                (_, 0x1018) | (_, 0x160) => 0x10_0000, // the set's list, the switch's cases
                // the set's target +0x138: set when its 0x5f1510 follows
                (0xc52a40, 0x158) => self.r.next_is(0xc52adb) as u64,
                // the set's entries: set (each shows as its 0x5f1510)
                (0xc52a40, _) => 1,
                other => panic!("u64 at {other:x?}"),
            }
        }
        fn record(&mut self, _: u64) -> u64 {
            0x1000
        }
        fn link_empty(&mut self, _: u64) -> bool {
            if self.func == 0xc45da0 {
                if self.r.next_is(0xc45d33) {
                    self.r.call(0xc45d33, 0x5f1510);
                    return false;
                }
                self.r.call(0xc45c2c, 0x5f1510);
                return !self.r.next_is(0xc45c58);
            }
            let (site, then) = match self.func {
                0xc52a40 if self.r.next_is(0xc52adb) => (0xc52adb, 0xc52b04),
                0xc52a40 => (0xc52aab, 0xc52ac2),
                0xc52ed0 if self.r.next_is(0xc52fd3) => (0xc52fd3, 0xc52feb),
                0xc52ed0 => (0xc53056, 0xc5306e),
                0xc3e0e0 => (0xc3e633, 0xc3e64f),
                f => panic!("0x5f1510 in {f:x}"),
            };
            self.r.call(site, 0x5f1510);
            !self.r.next_is(then)
        }
        fn effect_of(&mut self, _: u64, _: u8) -> u64 {
            let site = if self.func == 0xc52ed0 && !self.r.next_is(0xc52fc3) { 0xc53046 } else {
                self.site(&[(0xc52a40, 0xc52bec), (0xc52ed0, 0xc52fc3), (0xc3e0e0, 0xc3e71b)])
            };
            self.r.call(site, 0x5f2f90);
            // a set effect shows as its 0x5f1510 next
            (self.r.next_is(0xc52fd3) || self.r.next_is(0xc53056) || self.func == 0xc52a40) as u64
        }
        fn new_context(&mut self) -> u64 {
            let site = self.site(&[(0xc52a40, 0xc52ac2), (0xc3e0e0, 0xc3e278)]);
            self.r.call(site, 0x9b2e40);
            0
        }
        fn context_a1e7a0(&mut self, _: u64, _: u64, _: u64) -> u64 {
            self.r.call(0xc52b04, 0xa1e7a0);
            self.r.call(0xc52b14, 0x9b2f70);
            self.r.call(0xc52b21, 0x9b2ea0);
            (!self.r.next_is(0xc52b55) && !self.r.next_is(0xc52b96)) as u64 * 2
        }
        fn context_a1e880(&mut self, _: u64, _: u64) -> u64 {
            self.r.call(0xc52b55, 0xa1e880);
            self.r.call(0xc52b65, 0x9b2f70);
            self.r.call(0xc52b72, 0x9b2ea0);
            (!self.r.next_is(0xc52b96)) as u64 * 2
        }
        fn context_a1e580(&mut self, _: u64, _: u64) -> u64 {
            self.r.call(0xc52b96, 0xa1e580);
            self.r.call(0xc52ba6, 0x9b2f70);
            self.r.call(0xc52bb0, 0x9b2ea0);
            2
        }
        fn context_of(&mut self, _: u64) -> u64 {
            let site = if self.func == 0xc45da0 {
                0xc45c70
            } else if self.func == 0xc3e0e0 {
                0xc3e64f
            } else if self.r.next_is(0xc52feb) {
                0xc52feb
            } else {
                0xc5306e
            };
            self.r.call(site, 0xa1e580);
            2
        }
        fn drop_context(&mut self, _: u64) {
            let site = match self.func {
                0xc45da0 => 0xc45d8f,
                0xc52a40 => 0xc52c0e,
                0xc3e0e0 if self.r.next_is(0xc3e793) => 0xc3e793,
                0xc3e0e0 => 0xc3e739,
                _ if self.r.calls.last().is_some_and(|c| c.0 == 0xc52ffc) => 0xc53018,
                _ => 0xc53088,
            };
            self.r.call(site, 0x9b2ea0);
        }
        fn run(&mut self, _: u64, _: u64) -> u32 {
            let site = match self.func {
                0xc45da0 => 0xc45cf7,
                0xc52a40 => 0xc52c01,
                0xc3e0e0 => 0xc3e72f,
                _ if self.r.calls.last().is_some_and(|c| c.0 == 0xc52feb) => 0xc52ffc,
                _ => 0xc5307f,
            };
            self.r.call(site, 0xb2f150);
            // 0xc45be0: ran when the unit's 0xa1d900 follows
            !(self.r.next_is(0xc45d33) || self.r.next_is(0xc45d85)) as u32
        }
        fn validator_context(&mut self, _: u64) -> u64 {
            let site = self.site(&[(0xc52ed0, 0xc52f1d), (0xc41270, 0xc414ad)]);
            self.r.call(site, 0xa24540);
            0
        }
        fn validator_of(&mut self, _: u64, _: u8) -> u64 {
            self.r.call(0xc52f6d, 0x5f3800);
            self.r.next_is(0xc52f7d) as u64
        }
        fn f20d0(&mut self, _: u64) -> bool {
            let (site, then) = self.site2(&[(0xc52ed0, (0xc52f7d, 0xc52f9c)), (0xc41270, (0xc4149d, 0xc414ad))]);
            self.r.call(site, 0x5f20d0);
            !self.r.next_is(then)
        }
        fn validate(&mut self, _: u64, _: u64) -> u32 {
            if self.func == 0xc41270 {
                // Damage: passes when the target's unit is asked for after the context's end
                self.r.call(0xc414cf, 0xa256e0);
                let after = self.r.traced.get(self.r.calls.len() + 1).map(|c| c.0);
                return (after != Some(0xc414f8)) as u32;
            }
            self.r.call(0xc52f9c, 0xa256e0);
            !self.r.next_is(0xc52fc3) as u32
        }
        fn end_validator_context(&mut self, _: u64) {
            if self.r.next_is(0xc530c0) {
                self.r.call(0xc530c0, 0x646570);
                self.r.call(0xc530cd, 0x1a21c20);
            }
            self.r.call(0xc530d8, 0x9b30b0);
            self.r.call(0xc530e1, 0x9b2ea0);
        }
        fn b504f0(&mut self, _: u64, _: u64) -> u64 {
            let site = match self.func {
                0xc3e0e0 => [0xc3e139, 0xc3e15f][self.nth(0xb504f0)],
                _ => self.site(&[(0xc45ff0, 0xc46039), (0xc41270, 0xc412c4), (0xc51c70, 0xc51cf0),
                                 (0xb56470, 0xb564bd)]),
            };
            self.r.call(site, 0xb504f0);
            0
        }
        fn end_scope(&mut self, _: u64) {
            let site = match self.func {
                0xc51c70 => [0xc51deb, 0xc51df5][self.nth(0xb4fbe0)],
                0xc3e0e0 => [0xc3e825, 0xc3e82e][self.nth(0xb4fbe0)],
                _ => self.site(&[(0xc45ff0, 0xc46249), (0xc3c9f0, 0xc3cbf7), (0xc41270, 0xc41703),
                                 (0xb56470, 0xb565fe)]),
            };
            self.r.call(site, 0xb4fbe0);
        }
        fn a224e0(&mut self, _: u64, _: u64, _: u64) {
            let site = self.site(&[(0xc45ff0, 0xc4605a), (0xc51c70, 0xc51d32), (0xb56470, 0xb564de)]);
            self.r.call(site, 0xa224e0);
        }
        fn area_center(&mut self, _: u64, _: u64) -> u64 {
            self.r.call(0xc46078, 0x828a40);
            0
        }
        fn target_flags(&mut self, _: u64) -> u8 {
            let site = self.site(&[(0xc45ff0, 0xc4608c), (0xb563d0, 0xb56413), (0xc41270, 0xc414f8),
                                   (0xb56470, 0xb56513), (0xc3e0e0, 0xc3e1bc)]);
            (self.r.next_is(site) as u8) << 6
        }
        fn target_unit(&mut self, _: u64) -> u64 {
            let (site, then) = (self.site(&[(0xc45ff0, 0xc4608c), (0xb563d0, 0xb56413), (0xc41270, 0xc414f8),
                                            (0xb56470, 0xb56513), (0xc3e0e0, 0xc3e1bc)]),
                                self.site(&[(0xc45ff0, 0xc4609f), (0xb563d0, 0xb56426), (0xc41270, 0xc41505),
                                            (0xb56470, 0xb56526), (0xc3e0e0, 0xc3e1f5)]));
            self.r.call(site, 0x63f2d0);
            self.r.next_is(then) as u64
        }
        fn b2f0c0(&mut self, _: u64, _: u64, _: u64) {
            let site = self.site(&[(0xc45ff0, 0xc4609f), (0xb563d0, 0xb56426), (0xc3c9f0, 0xc3cab7),
                                   (0xc51c70, 0xc51d99), (0xb56470, 0xb56526), (0xc3e0e0, 0xc3e1f5)]);
            self.r.call(site, 0xb2f0c0);
        }
        fn f97af80(&mut self) -> u32 {
            let k = self.nth(0x97af80);
            self.r.call(self.sites(F97AF80)[k], 0x97af80);
            0
        }
        fn area_search(&mut self, _: u64, _: u64) -> u64 {
            self.r.call(0xc460e2, 0xc48870);
            0
        }
        fn area_enumerate(&mut self, _: u64, _: u32) {
            self.r.call(0xc46110, 0xc45da0);
        }
        fn area_debug_draw(&mut self, _: u64, _: u64) {
            for c in [(0xc4612e, 0x1ac2930), (0xc4613a, 0x1c103a0), (0xc4614d, 0x1bffb00)] {
                self.r.call(c.0, c.1);
            }
            if self.r.next_is(0xc46168) {
                for c in [(0xc46168, 0x201f680), (0xc4617e, 0x6344a0), (0xc461b3, 0x1b76730)] {
                    self.r.call(c.0, c.1);
                }
                if self.r.next_is(0xc461d9) {
                    self.r.virtual_call(0xc461d9);
                }
                self.r.call(0xc461e5, 0x1a9cf60);
                self.r.call(0xc461ee, 0x1b7b740);
            }
        }
        fn f63d5c0(&mut self, _: u64) -> u8 {
            let site = self.site(&[(0xc45ff0, 0xc46205), (0xc41270, 0xc41677)]);
            self.r.call(site, 0x63d5c0);
            0
        }
        fn area_apply(&mut self, _: u64, _: u8, _: u64) {
            self.r.call(0xc46217, 0xc44f50);
        }
        fn end_area_search(&mut self, _: u64, _: u64) {}
        fn area_results(&mut self, _: u64) -> (u32, u64) {
            self.r.call(0xc45dc8, 0xc49330);
            (1000, RESULTS)
        }
        fn end_area_results(&mut self, _: u64) {
            self.r.call(0xc45fdf, 0x64c200);
        }
        fn zero_limits(&mut self, _: u64) {
            self.r.call(0xc45e6e, 0x1a28750);
        }
        fn b9f3e0(&mut self, _: u64, _: u64, _: u64) {
            self.r.call(0xc45f31, 0xb9f3e0);
        }
        fn search_v8(&mut self, _: u64) -> u64 {
            if self.r.next_is(0xc45c4d) {
                self.r.virtual_call(0xc45c4d);
            }
            0
        }
        fn a22240(&mut self, _: u64, _: u64) {
            let site = self.site(&[(0xc45da0, 0xc45c58), (0xc41270, 0xc41422)]);
            self.r.call(site, 0xa22240);
        }
        fn context_unit(&mut self, _: u64, _: u64) {
            let (a, b) = self.site2(&[(0xc45da0, (0xc45c8e, 0xc45c9d)), (0xc3e0e0, (0xc3e6d5, 0xc3e6e4))]);
            self.r.call(a, 0x63ef50);
            self.r.call(b, 0xa23630);
        }
        fn link_effect(&mut self, _: u64, _: u8) -> u64 {
            self.r.call(0xc45ce3, 0x5f2940);
            1
        }
        fn a1d900(&mut self, _: u64, _: u32) {
            self.r.call(0xc45d85, 0xa1d900);
        }
        fn global(&mut self, rva: u32) -> u64 {
            rva as u64
        }
        fn write_u64(&mut self, _: u64, _: u64) {}
        fn write_u32(&mut self, _: u64, _: u32) {}
        fn write_u16(&mut self, _: u64, _: u16) {}
        fn write_u8(&mut self, _: u64, _: u8) {}
        fn c44b70(&mut self, _: u64, _: u64) -> u64 {
            self.r.call(0xc4b65a, 0xc44b70);
            !self.r.next_is(0xc4b7c9) as u64
        }
        fn launch_kind(&mut self, function: u32, _: u64) -> u64 {
            let k = LAUNCH_KIND.iter().position(|&f| f == function).unwrap();
            let site = if self.func == 0xc3e0e0 { CREATE_UNIT_KIND_SITES[k] } else { LAUNCH_KIND_SITES[k] };
            self.r.call(site, function);
            0
        }
        fn a20a50(&mut self, _: u64, _: u64) -> u64 {
            self.r.call(0xc4b7c9, 0xa20a50);
            0
        }
        fn c4cea0(&mut self, _: u64, _: u64, _: u64, _: u64) -> (bool, u64) {
            self.r.call(0xc4b827, 0xc4cea0);
            (true, 0)
        }
        fn c4c400(&mut self, _: u64, _: u64, _: Option<u64>) {
            self.r.call(0xc4b83c, 0xc4c400);
        }
        fn target_at(&mut self, _: u64, _: u64) -> u64 {
            let k = self.nth(0x828a40);
            self.r.call(self.sites(TARGET_AT)[k], 0x828a40);
            0
        }
        fn end_target(&mut self, _: u64) {}
        fn pool_alloc(&mut self, _: u64, _: u32) -> u64 {
            self.r.call(0xb56147, 0x1f1eb20);
            0x7000
        }
        fn b55c60(&mut self, _: u64) {
            self.r.call(0xb56152, 0xb55c60);
        }
        fn b57a70(&mut self, _: u64, _: u64, _: u64) {
            self.r.call(0xb5645c, 0xb57a70);
        }
        fn unit_of(&mut self, _: u64, _: u64) -> u64 {
            let k = self.nth(0x828fd0);
            self.r.call(self.sites(UNIT_OF)[k], 0x828fd0);
            self.r.next_is(self.sites(F8298C0)[k]) as u64
        }
        fn f8298c0(&mut self, _: u32) -> u32 {
            let k = self.nth(0x8298c0);
            self.r.call(self.sites(F8298C0)[k], 0x8298c0);
            0
        }
        fn a23e80(&mut self, _: u64, _: u32) -> u64 {
            let k = self.nth(0xa23e80);
            self.r.call(self.sites(A23E80)[k], 0xa23e80);
            let has = |s: u32| self.r.traced.iter().any(|c| c.0 == s);
            let found = match (self.func, k) {
                (0xc50b40, _) => self.r.next_is(0xc50bc1),
                (0xc3c9f0, _) => self.r.next_is(0xc3cab7),
                (0xc310d0, 0) => has(0xc311e2),
                (0xc310d0, _) => self.r.next_is(0xc311ab),
                (0xc31340, _) => has(0xc313f3),
                (0xc51c70, _) => self.r.next_is(0xc51d99),
                _ => true,
            };
            found as u64 * BEHAVIORS
        }
        fn a23ea0(&mut self, _: u64, _: u32) -> u32 {
            let site = self.site(&[(0xc50b40, 0xc50be4), (0xb56470, 0xb56570), (0xc3e0e0, 0xc3e375)]);
            self.r.call(site, 0xa23ea0);
            // CreateUnit: a value that is not 0 / -1 shows as its 0x75ff00
            (self.func == 0xc3e0e0 && self.r.traced.iter().any(|c| c.0 == 0xc3e484)) as u32 * 5
        }
        fn virtual_call(&mut self, _: u64, offset: u32) -> u64 {
            // a tracking behavior's +0x140: 2 when what it does with its list follows
            let (site, two): (u32, &[u32]) = match self.func {
                0xc315b0 => (0xc31692, &[0xc3169f]),
                0xc310d0 => (0xc311f6, &[0xc31215]),
                0xc31340 => (0xc31407, &[0xc31424, 0xc31446]),
                _ => {
                    // ModifyTokenCount: the token held twice, let go twice
                    let sites: &[u32] = if offset == 0x10 { &[0xc50c14, 0xc50c44] } else { &[0xc50c68, 0xc50cb9] };
                    let k = self.r.calls.iter().filter(|c| sites.contains(&c.0)).count();
                    self.r.virtual_call(sites[k]);
                    return 0;
                }
            };
            self.r.virtual_call(site);
            if two.iter().any(|&s| self.r.next_is(s)) { 2 } else { 0 }
        }
        fn a58ab0(&mut self, _: u64, _: u64, _: u32, _: u32, _: u32) {
            self.r.call(0xc50ca6, 0xa58ab0);
        }
        fn b50600(&mut self, _: u64, _: u64) -> u64 {
            let site = self.site(&[(0xc3c9f0, 0xc3ca41), (0xc51c70, 0xc51cc6)]);
            self.r.call(site, 0xb50600);
            0
        }
        fn a22520(&mut self, _: u64, _: u64, _: u64) {
            let site = self.site(&[(0xc3c9f0, 0xc3ca62), (0xc51c70, 0xc51d11)]);
            self.r.call(site, 0xa22520);
        }
        fn a0fcf0(&mut self, _: u64, _: u64) {
            let site = self.site(&[(0xc3c9f0, 0xc3cad4), (0xc51c70, 0xc51db6), (0xc3e0e0, 0xc3e212)]);
            self.r.call(site, 0xa0fcf0);
        }
        fn remove_behaviors(&mut self, _: u64, _: u32, _: u64, _: u64, _: bool) {
            self.r.call(0xc3cb29, 0xa57670);
            self.r.call(0xc3cb6e, 0xa59030);
        }
        fn f5f3950(&mut self, _: u64, _: u8) -> u64 {
            let site = self.site(&[(0xc315b0, 0xc31662), (0xc310d0, 0xc311ab), (0xc31340, 0xc313db)]);
            self.r.call(site, 0x5f3950);
            // AddTrackedUnit: a link that is set shows as its 0x5f2290
            (self.func != 0xc310d0 || self.r.next_is(0xc311c1)) as u64
        }
        fn f5f2290(&mut self, _: u64) -> bool {
            self.r.call(0xc311c1, 0x5f2290);
            !(self.r.next_is(0xc311e2) || self.r.next_is(0xc3123f))
        }
        fn a963d0(&mut self, _: u64, _: u64) -> u64 {
            let (site, then) = self.site2(&[(0xc315b0, (0xc3167e, 0xc31692)), (0xc310d0, (0xc311e2, 0xc311f6)),
                                            (0xc31340, (0xc313f3, 0xc31407))]);
            self.r.call(site, 0xa963d0);
            self.r.next_is(then) as u64 * 0xa000
        }
        fn b1fcf0(&mut self, _: u64) -> u64 {
            let site = self.site(&[(0xc315b0, 0xc3169f), (0xc31340, 0xc31446)]);
            self.r.call(site, 0xb1fcf0);
            0xb000
        }
        fn f201d930(&mut self, _: u64) -> u64 {
            let site = self.site(&[(0xc315b0, 0xc316f0), (0xc310d0, 0xc3123f), (0xc31340, 0xc31477)]);
            self.r.call(site, 0x201d930);
            0x10
        }
        fn f201d7c0(&mut self, _: &mut u64, _: u32) -> bool {
            let site = self.site(&[(0xc315b0, 0xc31700), (0xc310d0, 0xc3124c), (0xc31340, 0xc31483)]);
            self.r.call(site, 0x201d7c0);
            true
        }
        fn f201d800(&mut self, _: &mut u64) -> u64 {
            let site = self.site(&[(0xc315b0, 0xc31763), (0xc310d0, 0xc312a3), (0xc31340, 0xc314d5)]);
            self.r.call(site, 0x201d800);
            0
        }
        fn f8214b0(&mut self, _: u64) -> u64 {
            let site = self.site(&[(0xc315b0, 0xc3176b), (0xc310d0, 0xc312ab), (0xc31340, 0xc314dd)]);
            self.r.call(site, 0x8214b0);
            0
        }
        fn b1fa20(&mut self, _: u64) -> u64 {
            let (site, then): (u32, &[u32]) = match self.func {
                0xc315b0 => (0xc31773, &[0xc317b6]),
                _ => (0xc314e5, &[0xc31517, 0xc31589]),
            };
            self.r.call(site, 0xb1fa20);
            then.iter().any(|&s| self.r.next_is(s)) as u64 * 0xc000
        }
        fn b1f6b0(&mut self, _: u64) -> u64 {
            self.r.call(0xc312b8, 0xb1f6b0);
            self.r.next_is(0xc31300) as u64 * 0xc000
        }
        fn c30250(&mut self, _: u64, _: u64, _: u64, _: u64, _: u64) {
            let site = if self.r.next_is(0xc317b6) { 0xc317b6 } else { 0xc316ac };
            self.r.call(site, 0xc30250);
        }
        fn b1f130(&mut self, _: u64, _: u32) {
            self.r.call(0xc31215, 0xb1f130);
        }
        fn b1f280(&mut self, _: u64, _: &mut u64, _: u32) {
            self.r.call(0xc31300, 0xb1f280);
        }
        fn b1f510(&mut self, _: u64) {
            self.r.call(0xc31424, 0xb1f510);
        }
        fn c2fce0(&mut self, _: u64, _: u64, _: u64, _: u64, _: u64) {
            self.r.call(0xc31452, 0xc2fce0);
        }
        fn b1f5a0(&mut self, _: u64, _: &mut u64) {
            self.r.call(0xc31517, 0xb1f5a0);
        }
        fn c30000(&mut self, _: u64, _: u64, _: &mut u64, _: u64, _: u64) {
            self.r.call(0xc31589, 0xc30000);
        }
        fn damage_new(&mut self, _: u64, _: u64) -> u64 {
            self.r.call(0xc412f9, 0xc40320);
            DAMAGE
        }
        fn f6474b0(&mut self, _: u64, _: u64) {
            let k = self.nth(0x6474b0);
            self.r.call([0xc41332, 0xc41379][k], 0x6474b0);
        }
        fn c43570(&mut self, _: u64, _: u64) -> u64 {
            self.r.call(0xc413df, 0xc43570);
            0xe000
        }
        fn f63dc00(&mut self, _: u64) -> u64 {
            self.r.call(0xc41400, 0x63dc00);
            0xe000
        }
        fn a22400(&mut self, _: u64, _: u64, _: u64) {
            self.r.call(0xc41456, 0xa22400);
        }
        fn a222f0(&mut self, _: u64) {
            self.r.call(0xc41485, 0xa222f0);
        }
        fn c403f0(&mut self, _: u64) {
            self.r.call(0xc414da, 0xc403f0);
        }
        fn c40990(&mut self, _: u64, _: u64, _: u64, _: u32, _: u32, _: u32, _: u64) {
            self.r.call(0xc41565, 0xc40990);
        }
        fn f71beb0(&mut self, _: u64, _: u64) -> u32 {
            self.r.call(0xc415c5, 0x71beb0);
            0
        }
        fn damage_event(&mut self, _: u64, _: u64) -> u64 {
            self.r.call(0xc41635, 0xc43570);
            0xf000
        }
        fn c41020(&mut self, _: u64, _: u32) {
            self.r.call(0xc41665, 0xc41020);
        }
        fn c3fb70(&mut self, _: u64, _: u8, _: u64) {
            self.r.call(0xc4168c, 0xc3fb70);
        }
        fn end_damage(&mut self, _: u64) {
            self.r.call(0xc416d2, 0x9b2ea0);
        }
        fn order_new(&mut self) -> u64 {
            self.r.call(0xc51d3c, 0x202ab30);
            0x8800
        }
        fn c520b0(&mut self, _: u64, _: u64, _: u64) {
            self.r.call(0xc51d4c, 0xc520b0);
        }
        fn a53180(&mut self, _: u64, _: u64) {
            self.r.call(0xc51dc3, 0xa53180);
        }
        fn a1e490(&mut self, _: u64, _: u64) -> u8 {
            self.r.call(0xb5659d, 0xa1e490);
            0x10
        }
        fn f63e130(&mut self, _: u64) -> u64 {
            if self.func == 0xc3e0e0 {
                self.r.call(0xc3e18a, 0x63e130);
                return POINT;
            }
            // the target's point, then a persistent's
            if self.nth(0x63e130) == 0 {
                self.r.call(0xb565b2, 0x63e130);
                POINT
            } else {
                self.r.call(0xb56345, 0x63e130);
                PERSISTENT_POINT
            }
        }
        fn f201f680(&mut self, _: u64) -> u64 {
            self.r.call(0xb5630c, 0x201f680);
            PERSISTENT_EFFECT
        }
        fn b58510(&mut self, _: u64) {
            self.r.call(0xb56386, 0xb58510);
        }
        fn b581d0(&mut self, _: u64) -> u64 {
            panic!("a tagged persistent link")
        }
        fn b581b0(&mut self, _: u64) -> u64 {
            panic!("a tagged persistent link")
        }
        fn local(&mut self, bytes: u32) -> u64 {
            match bytes {
                0x60 => SPEC,
                0x50 => 0x6100,
                _ => 0x6200,
            }
        }
        fn f980450(&mut self) -> u64 {
            self.r.call(0xc3e217, 0x980450);
            self.r.next_is(0xc3e278) as u64
        }
        fn c3f6a0(&mut self, _: u64, _: u64, _: u64) -> u32 {
            self.r.call(0xc3e2a6, 0xc3f6a0);
            !self.r.next_is(0xc3e353) as u32
        }
        fn place(&mut self, _: u64, _: u64, _: u64) -> u32 {
            // 0xc3e890 is on CreateUnit's page: its calls are in CreateUnit's list
            while let Some(&c) = self.r.traced.get(self.r.calls.len()).filter(|c| (0xc3e890..0xc3f4fb).contains(&c.0)) {
                self.r.call(c.0, c.1);
            }
            !(self.r.next_is(0xc3e436) || self.r.next_is(0xc3e444)) as u32
        }
        fn f30d620(&mut self, _: i32, _: i32) -> u32 {
            self.r.call(0xc3e436, 0x30d620);
            0
        }
        fn unit_new(&mut self, _: u64) -> u64 {
            self.r.call(0xc3e444, 0x996c50);
            self.r.next_is(0xc3e484) as u64 | self.r.next_is(0xc3e497) as u64
        }
        fn f75ff00(&mut self, _: &mut u32, _: u32, _: bool) {
            self.r.call(0xc3e484, 0x75ff00);
        }
        fn f1b78040(&mut self, _: u64, _: u64, _: u64) {
            self.r.call(0xc3e497, 0x1b78040);
        }
        fn f1b951b0(&mut self, _: u64, _: u64) {
            self.r.call(0xc3e5e5, 0x1b951b0);
        }
        fn f1aba6d0(&mut self, _: u64, _: u64) {
            self.r.call(0xc3e5f5, 0x1aba6d0);
        }
        fn f9961d0(&mut self, _: u64, _: u64) {
            self.r.call(0xc3e60b, 0x9961d0);
        }
        fn f8297f0(&mut self) -> u32 {
            self.r.call(0xc3e670, 0x8297f0);
            5
        }
        fn b31990(&mut self, _: u64, _: u64, _: u32) {
            self.r.call(0xc3e6b7, 0xb31990);
        }
        fn end_message(&mut self, _: u64) {
            let (a, b) = if self.r.next_is(0xc3e745) { (0xc3e745, 0xc3e74e) } else { (0xc3e75e, 0xc3e767) };
            self.r.call(a, 0x9b2ea0);
            self.r.call(b, 0x1b7b740);
        }
    }

    /// DestroyPersistent's recorder memory: the persistents (`0x100` apart), the target's point, a persistent's
    /// point, a persistent's effect.
    const PERSISTENT: u64 = 0x100_0000;
    const POINT: u64 = 0x500_0000;
    const PERSISTENT_POINT: u64 = 0x400_0000;
    const PERSISTENT_EFFECT: u64 = 0x200_0000;

    impl Classes {
        /// DestroyPersistent: the persistents that show (each shows as its 0x201f680 or its 0x63e130).
        fn persistents(&self) -> u64 {
            let n = |s: u32| self.r.traced.iter().filter(|c| c.0 == s).count() as u64;
            n(0xb5630c).max(n(0xb56345))
        }
    }

    /// The damage `0xc40320` gives the recorder.
    const DAMAGE: u64 = 0xd000;
    const F97AF80: Sites = &[(0xc45ff0, &[0xc460a4]), (0xc41270, &[0xc41505, 0xc41589])];
    const TARGET_AT: Sites = &[(0xb563d0, &[0xb563ff]), (0xc41270, &[0xc412e3, 0xc41446]), (0xb56470, &[0xb564fd]),
                               (0xc3e0e0, &[0xc3e17d, 0xc3e1a8])];
    /// The return addresses of CreateUnit's [`CREATE_UNIT_KIND`] calls: the cases at `0xc3e83c`, + 0xc.
    const CREATE_UNIT_KIND_SITES: [u32; 16] = [
        0xc3e4dc, 0xc3e4ed, 0xc3e4fe, 0xc3e50f, 0xc3e520, 0xc3e531, 0xc3e542, 0xc3e550, 0xc3e55e, 0xc3e56c, 0xc3e57a,
        0xc3e588, 0xc3e596, 0xc3e5a4, 0xc3e5b2, 0xc3e5c0,
    ];
    /// CreateUnit's spec, from its `local`.
    const SPEC: u64 = 0x6000;

    /// The sites (return addresses) of the calls the classes make more than once, in order.
    type Sites = &'static [(u32, &'static [u32])];
    const UNIT_OF: Sites = &[(0xc50b40, &[0xc50b6d, 0xc50bc1]), (0xc3c9f0, &[0xc3ca7c]), (0xc315b0, &[0xc315da]),
                             (0xc310d0, &[0xc31118, 0xc31153]), (0xc31340, &[0xc3138f]), (0xc51c70, &[0xc51d66]),
                             (0xb56470, &[0xb5654d]), (0xc3e0e0, &[0xc3e353])];
    const F8298C0: Sites = &[(0xc50b40, &[0xc50b8c, 0xc50bd4]), (0xc3c9f0, &[0xc3ca93]), (0xc315b0, &[0xc315ed]),
                             (0xc310d0, &[0xc31128, 0xc3116a]), (0xc31340, &[0xc3139f]), (0xc51c70, &[0xc51d79]),
                             (0xb56470, &[0xb5655d]), (0xc3e0e0, &[0xc3e363])];
    const A23E80: Sites = &[(0xc50b40, &[0xc50b96]), (0xc3c9f0, &[0xc3ca9d]), (0xc315b0, &[0xc315f7]),
                            (0xc310d0, &[0xc31132, 0xc31174]), (0xc31340, &[0xc313a9]), (0xc51c70, &[0xc51d83])];

    /// The behaviors `0xa23e80` gives the recorder.
    const BEHAVIORS: u64 = 0x9000;

    /// The return addresses of the [`LAUNCH_KIND`] calls: the cases of the jump table at `0xc4b84c`, + 9.
    const LAUNCH_KIND_SITES: [u32; 16] = [
        0xc4b699, 0xc4b6ab, 0xc4b6bd, 0xc4b6cf, 0xc4b6e1, 0xc4b6f3, 0xc4b705, 0xc4b717, 0xc4b729, 0xc4b73b, 0xc4b74d,
        0xc4b75c, 0xc4b76b, 0xc4b77a, 0xc4b789, 0xc4b798,
    ];

    fn classes(run: &Run, func: u32) -> Classes {
        Classes { r: Recorder::new(run), func, wrapper: 0, units: Vec::new() }
    }

    /// One traced run of `0xc45da0` (with the `0xc45be0`s it entered inside its page). The areas are the ones whose
    /// `0xb9f3e0` shows (an area with no limit makes no call), their units the `0xc45be0`s that show (an area effect
    /// link of 0 makes none). Frames the trace put in without a call (caller 0) are left out: `0xc45da0` is only
    /// called from `0xc46110` on another page, so such a frame comes from a passage inside `0xb9f3e0` whose `[rsp]`
    /// still holds the return address `0xc45f31`.
    pub(crate) fn check_area_enumerate(run: &Run) {
        if run.caller == 0 {
            return;
        }
        let mut c = classes(run, 0xc45da0);
        for call in &c.r.traced {
            match call.0 {
                0xc45f31 => c.units.push(0),
                0xc45c2c => *c.units.last_mut().expect("a unit after an area") += 1,
                _ => {}
            }
        }
        area_enumerate(&mut c, SEARCH, 0);
        c.r.check();
    }

    /// One traced wrapper run (`wrapper`'s own fixture: the execute call).
    pub(crate) fn check_wrapper(run: &Run, wrapper: u32) {
        let &(_, _, execute) = EXECUTE.iter().find(|e| e.1 == wrapper).expect("a class wrapper");
        let mut c = classes(run, wrapper);
        c.wrapper = wrapper;
        execute_wrapper(&mut c, execute, 0, 0x20);
        c.r.check();
    }

    pub(crate) fn check_set(run: &Run) {
        let mut c = classes(run, 0xc52a40);
        effect_set(&mut c, 0, 0x20);
        c.r.check();
    }

    pub(crate) fn check_enum_area(run: &Run) {
        let mut c = classes(run, 0xc45ff0);
        effect_enum_area(&mut c, 0, 0x20);
        c.r.check();
    }

    pub(crate) fn check_launch_missile(run: &Run) {
        let mut c = classes(run, 0xc4b620);
        effect_launch_missile(&mut c, 0, 0x20);
        c.r.check();
    }

    pub(crate) fn check_create_persistent(run: &Run) {
        let mut c = classes(run, 0xb563d0);
        effect_create_persistent(&mut c, 0, 0x20);
        c.r.check();
    }

    pub(crate) fn check_modify_token_count(run: &Run) {
        let mut c = classes(run, 0xc50b40);
        effect_modify_token_count(&mut c, 0, 0x20);
        c.r.check();
    }

    pub(crate) fn check_remove_behavior(run: &Run) {
        let mut c = classes(run, 0xc3c9f0);
        effect_remove_behavior(&mut c, 0, 0x20);
        c.r.check();
    }

    pub(crate) fn check_enum_tracked_units(run: &Run) {
        let mut c = classes(run, 0xc315b0);
        effect_enum_tracked_units(&mut c, 0, 0x20);
        c.r.check();
    }

    pub(crate) fn check_add_tracked_unit(run: &Run) {
        let mut c = classes(run, 0xc310d0);
        effect_add_tracked_unit(&mut c, 0, 0x20);
        c.r.check();
    }

    pub(crate) fn check_clear_tracked_units(run: &Run) {
        let mut c = classes(run, 0xc31340);
        effect_clear_tracked_units(&mut c, 0, 0x20);
        c.r.check();
    }

    pub(crate) fn check_damage(run: &Run) {
        let mut c = classes(run, 0xc41270);
        effect_damage(&mut c, 0, 0x20);
        c.r.check();
    }

    pub(crate) fn check_issue_order(run: &Run) {
        let mut c = classes(run, 0xc51c70);
        effect_issue_order(&mut c, 0, 0x20);
        c.r.check();
    }

    pub(crate) fn check_destroy_persistent(run: &Run) {
        let mut c = classes(run, 0xb56470);
        effect_destroy_persistent(&mut c, 0, 0x20);
        c.r.check();
    }

    pub(crate) fn check_create_unit(run: &Run) {
        let mut c = classes(run, 0xc3e0e0);
        effect_create_unit(&mut c, 0, 0x20);
        c.r.check();
    }

    pub(crate) fn check_switch(run: &Run) {
        let mut c = classes(run, 0xc52ed0);
        effect_switch(&mut c, 0, 0x20);
        c.r.check();
    }

    #[test]
    fn the_table_is_the_registration() {
        // 40 classes 3..=42, each wrapper once, ApplyBehavior's execute is the ported 0xc3c510
        let mut ids: Vec<u32> = EXECUTE.iter().map(|e| e.0).collect();
        ids.sort();
        assert_eq!(ids, (3..=42).collect::<Vec<_>>());
        assert!(EXECUTE.contains(&(8, 0xb25c40, 0xc3c510)));
    }

    #[test]
    fn sets_and_switches_in_the_trace_format() {
        let set = "c52aab:5f1510 c52ac2:9b2e40 c52b96:a1e580 c52ba6:9b2f70 c52bb0:9b2ea0 c52bec:5f2f90 c52c01:b2f150 \
                   c52c0e:9b2ea0";
        check_set(&parse(&format!("call 1 0 c52a40 b26c10 {set} {set}\n"), None)[0]);
        check_set(&parse("call 1 0 c52a40 b26c10\n", None)[0]);
        check_switch(&parse("call 1 0 c52ed0 b26c90 c52f1d:a24540 c52f6d:5f3800 c52f7d:5f20d0 c52f9c:a256e0 \
                             c52f6d:5f3800 c52f7d:5f20d0 c52f9c:a256e0 c52fc3:5f2f90 c52fd3:5f1510 c52feb:a1e580 \
                             c52ffc:b2f150 c53018:9b2ea0 c530d8:9b30b0 c530e1:9b2ea0\n", None)[0]);
        check_wrapper(&parse("call 1 0 b26bc0 b2f989 b26c10:c52a40:R\n", None)[0], 0xb26bc0);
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
