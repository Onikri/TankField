# hots-replay-core

[Все разделы](README.md)

## [engine/hots-replay-core/src/weapon_tick.rs](../../../engine/hots-replay-core/src/weapon_tick.rs)

A weapon&#x27;s tick (Base98785): &#96;0xc888d0&#96; (weapon &#96;vt + 0x60&#96;, called by the weapons tick

Типы и модули <code>WeaponHost, tests</code>

- [L34](../../../engine/hots-replay-core/src/weapon_tick.rs#L34) <code>fn enter(&amp;mut self, _ret: u32, _target: u32)</code> The code calls ported function &#96;target&#96; with return address &#96;ret&#96; (no work in the engine; the checks use it to rebuild the trace&#x27;s view: a call inside one page is not seen, its callee&#x27;s calls count as the caller&#x27;s).
- [L35](../../../engine/hots-replay-core/src/weapon_tick.rs#L35) <code>fn leave(&amp;mut self)</code>
- [L37](../../../engine/hots-replay-core/src/weapon_tick.rs#L37) <code>fn tail(&amp;mut self)</code> The next call is a tail jump (&#96;jmp&#96;): its return address is the current function&#x27;s own.
- [L39](../../../engine/hots-replay-core/src/weapon_tick.rs#L39) <code>fn u8_at(&amp;mut self, w: Self::Weapon, offset: u32) -&gt; u8;</code>
- [L40](../../../engine/hots-replay-core/src/weapon_tick.rs#L40) <code>fn set_u8(&amp;mut self, w: Self::Weapon, offset: u32, value: u8);</code>
- [L41](../../../engine/hots-replay-core/src/weapon_tick.rs#L41) <code>fn u32_at(&amp;mut self, w: Self::Weapon, offset: u32) -&gt; u32;</code>
- [L42](../../../engine/hots-replay-core/src/weapon_tick.rs#L42) <code>fn set_u32(&amp;mut self, w: Self::Weapon, offset: u32, value: u32);</code>
- [L43](../../../engine/hots-replay-core/src/weapon_tick.rs#L43) <code>fn i32_at(&amp;mut self, w: Self::Weapon, offset: u32) -&gt; i32</code> Вызовы и конструкции <code>u32_at</code>
- [L46](../../../engine/hots-replay-core/src/weapon_tick.rs#L46) <code>fn set_i32(&amp;mut self, w: Self::Weapon, offset: u32, value: i32)</code> Вызовы и конструкции <code>set_u32</code>
- [L50](../../../engine/hots-replay-core/src/weapon_tick.rs#L50) <code>fn unit_flags(&amp;mut self, w: Self::Weapon) -&gt; u64;</code> &#96;[[w + 0x10] + 0x30]&#96;.
- [L52](../../../engine/hots-replay-core/src/weapon_tick.rs#L52) <code>fn record_flags(&amp;mut self, w: Self::Weapon) -&gt; u32;</code> The weapon link&#x27;s record: &#96;[([w + 8] &amp; ~0x1f) + 0x70][[w + 8] &amp; 0x1f]&#96;, its &#96;+0x10&#96;.
- [L56](../../../engine/hots-replay-core/src/weapon_tick.rs#L56) <code>fn bde3c0(&amp;mut self, w: Self::Weapon);</code> 0xc888d0 &#96;0xbde3c0(w)&#96;.
- [L59](../../../engine/hots-replay-core/src/weapon_tick.rs#L59) <code>fn time_step(&amp;mut self, w: Self::Weapon) -&gt; i32;</code> &#96;*0xb17a60(scale, &amp;tmp)&#96;: the time step; scale = unit &#96;+0x294&#96;, or the global &#96;0x2f3d450&#96; when unit &#96;+0x3b &amp; 0x20&#96;.
- [L61](../../../engine/hots-replay-core/src/weapon_tick.rs#L61) <code>fn new_target(&amp;mut self) -&gt; Self::Target;</code> The local target &#96;{0, handle 0x10, 0x63d3c0(..), +0x1c = 0x40000000, +0x20 = 0xf, +0x22 = 0}&#96;.
- [L63](../../../engine/hots-replay-core/src/weapon_tick.rs#L63) <code>fn target_in_range(&amp;mut self, w: Self::Weapon) -&gt; bool;</code> &#96;0xbddce0(w, w + 0x28, 0x11)&#96;.
- [L65](../../../engine/hots-replay-core/src/weapon_tick.rs#L65) <code>fn target_point_in_range(&amp;mut self, w: Self::Weapon) -&gt; bool;</code> &#96;0xbdde20(w, 0x63e130(w + 0x28, &amp;tmp), 0x10)&#96;.
- [L67](../../../engine/hots-replay-core/src/weapon_tick.rs#L67) <code>fn copy_target(&amp;mut self, w: Self::Weapon, t: &amp;mut Self::Target);</code> The local target = &#96;w + 0x28&#96; (u32, handle &#96;0x6474b0&#96;, u16 &#96;+0x20&#96;, u8 &#96;+0x22&#96;).
- [L69](../../../engine/hots-replay-core/src/weapon_tick.rs#L69) <code>fn bdc330(&amp;mut self, w: Self::Weapon, t: &amp;mut Self::Target, mode: u32);</code> &#96;0xbdc330(w, t, 1)&#96;.
- [L71](../../../engine/hots-replay-core/src/weapon_tick.rs#L71) <code>fn target_flags(&amp;mut self, t: &amp;Self::Target) -&gt; u8;</code> The byte &#96;+0x20&#96; of the local target.
- [L73](../../../engine/hots-replay-core/src/weapon_tick.rs#L73) <code>fn drop_target(&amp;mut self, t: Self::Target);</code> The local target&#x27;s handle released (&#96;0x16046d0&#96; when its count drops to 0).
- [L75](../../../engine/hots-replay-core/src/weapon_tick.rs#L75) <code>fn stop(&amp;mut self, w: Self::Weapon);</code> &#96;vt + 0xe8&#96; (stop).
- [L77](../../../engine/hots-replay-core/src/weapon_tick.rs#L77) <code>fn busy(&amp;mut self, w: Self::Weapon) -&gt; bool;</code> &#96;vt + 0x90&#96; (busy: &#96;0xc88380&#96; for this class).
- [L79](../../../engine/hots-replay-core/src/weapon_tick.rs#L79) <code>fn search(&amp;mut self, w: Self::Weapon, active: bool) -&gt; u32;</code> &#96;0xc87480(w, active)&#96;: the search (states 0 / 5, the attack reset).
- [L81](../../../engine/hots-replay-core/src/weapon_tick.rs#L81) <code>fn c86700(&amp;mut self, w: Self::Weapon, active: bool) -&gt; u32;</code> &#96;0xc86700(w, active)&#96; (state 2).
- [L83](../../../engine/hots-replay-core/src/weapon_tick.rs#L83) <code>fn c86ae0(&amp;mut self, w: Self::Weapon, active: bool) -&gt; u32;</code> &#96;0xc86ae0(w, active)&#96; (state 3).
- [L87](../../../engine/hots-replay-core/src/weapon_tick.rs#L87) <code>fn bde190(&amp;mut self, w: Self::Weapon, what: u32);</code> 0xc88740 &#96;0xbde190(w, what)&#96; (&#96;what&#96; an address: &#96;0x37633e8&#96;, &#96;0x3763368&#96;, &#96;0x37632f0&#96;).
- [L90](../../../engine/hots-replay-core/src/weapon_tick.rs#L90) <code>fn bda090(&amp;mut self, w: Self::Weapon) -&gt; u64;</code> &#96;0xbda090(w)&#96;: an object (the attack step compares its byte &#96;+0x94&#96; across &#96;0xbdc9e0&#96;; the search divides by its i32 &#96;+0x78&#96;).
- [L91](../../../engine/hots-replay-core/src/weapon_tick.rs#L91) <code>fn object_u8(&amp;mut self, object: u64, offset: u32) -&gt; u8;</code>
- [L92](../../../engine/hots-replay-core/src/weapon_tick.rs#L92) <code>fn object_i32(&amp;mut self, object: u64, offset: u32) -&gt; i32;</code>
- [L94](../../../engine/hots-replay-core/src/weapon_tick.rs#L94) <code>fn bde0b0(&amp;mut self, w: Self::Weapon);</code> &#96;0xbde0b0(w)&#96;.
- [L96](../../../engine/hots-replay-core/src/weapon_tick.rs#L96) <code>fn bdc9e0(&amp;mut self, w: Self::Weapon, t: &amp;Self::Target);</code> &#96;0xbdc9e0(w, t)&#96;: the fire ([&#96;crate::weapon_fire::fire&#96;]).
- [L98](../../../engine/hots-replay-core/src/weapon_tick.rs#L98) <code>fn c868a0_150(&amp;mut self, w: Self::Weapon) -&gt; i32;</code> &#96;0xc868a0(w, &amp;local)&#96; -&gt; the handle&#x27;s record, its i32 &#96;+0x150&#96; (the handle released after).
- [L100](../../../engine/hots-replay-core/src/weapon_tick.rs#L100) <code>fn bdc7a0(&amp;mut self, w: Self::Weapon);</code> &#96;0xbdc7a0(w)&#96;.
- [L105](../../../engine/hots-replay-core/src/weapon_tick.rs#L105) <code>fn stop_event(&amp;mut self, w: Self::Weapon);</code> 0xc886b0 The event: &#96;0x2020ae0(w + 8, &amp;tmp)&#96;, &#96;0x6344a0(&amp;local, ..)&#96;, &#96;0x1b7b6b0(&amp;event, &amp;local, 0x37633b8)&#96;, &#96;0x1aba6d0([unit + 0x210], ..)&#96;, &#96;0x1b7b740(&amp;event)&#96;, the local&#x27;s &#96;vt + 0x18&#96; when not 0.
- [L109](../../../engine/hots-replay-core/src/weapon_tick.rs#L109) <code>fn bdbe10(&amp;mut self, w: Self::Weapon) -&gt; bool;</code> 0xc884e0 &#96;0xbdbe10(w, w + 0x28, 0xc)&#96;.
- [L111](../../../engine/hots-replay-core/src/weapon_tick.rs#L111) <code>fn link_record_120(&amp;mut self, w: Self::Weapon) -&gt; i32;</code> A copy of the weapon link checked by &#96;0x2020aa0(&amp;copy, 1)&#96; (failed: the handle &#96;0x10&#96;), its record&#x27;s i32 &#96;+0x120&#96;.
- [L115](../../../engine/hots-replay-core/src/weapon_tick.rs#L115) <code>fn game_time(&amp;mut self) -&gt; u32;</code> 0xc88670 &#96;0x980420()&#96;.
- [L117](../../../engine/hots-replay-core/src/weapon_tick.rs#L117) <code>fn tick_virtual(&amp;mut self, w: Self::Weapon);</code> &#96;vt + 0x60(w, 0, 0)&#96; (&#96;0xc888d0&#96; for this class: [&#96;weapon_tick&#96;]).
- [L122](../../../engine/hots-replay-core/src/weapon_tick.rs#L122) <code>fn unit_u8(&amp;mut self, w: Self::Weapon, offset: u32) -&gt; u8;</code>
- [L123](../../../engine/hots-replay-core/src/weapon_tick.rs#L123) <code>fn unit_i32(&amp;mut self, w: Self::Weapon, offset: u32) -&gt; i32;</code>
- [L125](../../../engine/hots-replay-core/src/weapon_tick.rs#L125) <code>fn bdc820(&amp;mut self, w: Self::Weapon) -&gt; i32;</code> &#96;0xbdc820(w, &amp;a)&#96;: &#96;a&#96; (i32; &lt; 0, = 0 or &gt; 0: the time left).
- [L127](../../../engine/hots-replay-core/src/weapon_tick.rs#L127) <code>fn bdc2e0(&amp;mut self, w: Self::Weapon);</code> &#96;0xbdc2e0(w)&#96;.
- [L129](../../../engine/hots-replay-core/src/weapon_tick.rs#L129) <code>fn link_checked(&amp;mut self, w: Self::Weapon) -&gt; u64;</code> A copy of the weapon link &#96;[w + 8]&#96; checked by &#96;0x2020aa0(&amp;copy, 1)&#96; (failed: the handle &#96;0x10&#96;).
- [L131](../../../engine/hots-replay-core/src/weapon_tick.rs#L131) <code>fn link_drop(&amp;mut self, link: u64);</code> The copy released (&#96;0x16046d0&#96; when its count drops to 0).
- [L133](../../../engine/hots-replay-core/src/weapon_tick.rs#L133) <code>fn link_record_u32(&amp;mut self, link: u64, offset: u32) -&gt; u32;</code> The link&#x27;s record (&#96;[(link &amp; ~0x1f) + 0x70][link &amp; 0x1f]&#96;): its u32 at &#96;offset&#96;.
- [L135](../../../engine/hots-replay-core/src/weapon_tick.rs#L135) <code>fn link_object_i32(&amp;mut self, link: u64, offset: u32) -&gt; i32;</code> The link&#x27;s object (&#96;link &amp; ~0x1f&#96;): its i32 at &#96;offset&#96;.
- [L137](../../../engine/hots-replay-core/src/weapon_tick.rs#L137) <code>fn load_target(&amp;mut self, w: Self::Weapon) -&gt; Self::Target;</code> The local target = &#96;w + 0x28&#96; (u32, handle &#96;0x645c50&#96;, u16 &#96;+0x20&#96;, u8 &#96;+0x22&#96;).
- [L139](../../../engine/hots-replay-core/src/weapon_tick.rs#L139) <code>fn be0110(&amp;mut self, w: Self::Weapon, t: &amp;Self::Target, flags: u32) -&gt; u32;</code> &#96;0xbe0110(w, &amp;result, t, flags)&#96;: the result&#x27;s code (its handle copied by &#96;0x335b20&#96;).
- [L141](../../../engine/hots-replay-core/src/weapon_tick.rs#L141) <code>fn be02a0(&amp;mut self, w: Self::Weapon, point: u64, flags: u32) -&gt; u32;</code> &#96;0xbe02a0(w, &amp;result, point, flags)&#96;: the result&#x27;s code (its handle copied by &#96;0x335b20&#96;).
- [L143](../../../engine/hots-replay-core/src/weapon_tick.rs#L143) <code>fn bdbe10_at(&amp;mut self, w: Self::Weapon, t: &amp;Self::Target) -&gt; bool;</code> &#96;0xbdbe10(w, t, 0xc)&#96;.
- [L145](../../../engine/hots-replay-core/src/weapon_tick.rs#L145) <code>fn target_point(&amp;mut self, t: &amp;Self::Target) -&gt; u64;</code> &#96;0x63e130(t, &amp;tmp)&#96;: the target&#x27;s point.
- [L147](../../../engine/hots-replay-core/src/weapon_tick.rs#L147) <code>fn target_unit(&amp;mut self, t: &amp;Self::Target) -&gt; u64;</code> &#96;0x63f2d0(t)&#96;: the target&#x27;s unit (0 = none).
- [L149](../../../engine/hots-replay-core/src/weapon_tick.rs#L149) <code>fn point_variant(&amp;mut self) -&gt; u32;</code> The point codec&#x27;s variant &#96;[0x3366118]&#96;.
- [L151](../../../engine/hots-replay-core/src/weapon_tick.rs#L151) <code>fn decode_point(&amp;mut self, variant: usize, unit: u64) -&gt; u64;</code> Decoder &#96;variant&#96; ([&#96;crate::unit_pass::POINT_DECODERS&#96;]) on the unit&#x27;s point &#96;unit + 0x60&#96;.
- [L153](../../../engine/hots-replay-core/src/weapon_tick.rs#L153) <code>fn bdd320(&amp;mut self, w: Self::Weapon, point: u64, early: bool) -&gt; bool;</code> &#96;0xbdd320(w, point, early)&#96;: facing the point.
- [L157](../../../engine/hots-replay-core/src/weapon_tick.rs#L157) <code>fn effect_from_record(&amp;mut self, w: Self::Weapon, link: u64, object: u64, unit_44: u8) -&gt; Self::Effect;</code> &#96;0x5f83f0(&amp;e)&#96;, then &#96;e&#96; = the record&#x27;s &#96;+0x68..+0xf0&#96; (the references &#96;+0x98&#96; / &#96;+0xb0&#96; taken by their &#96;vt + 0x10&#96;, the local&#x27;s old ones released by &#96;vt + 0x18&#96;), &#96;e + 0x88&#96; = the unit, &#96;e + 0x78&#96; = &#96;object&#96;, &#96;e + 0x98&#96; / &#96;+0x99&#96; = unit &#96;+0x44&#96;.
- [L159](../../../engine/hots-replay-core/src/weapon_tick.rs#L159) <code>fn aae400(&amp;mut self, e: &amp;Self::Effect) -&gt; u32;</code> &#96;0xaae400(&amp;out, &amp;e, 0)&#96;: &#96;out.0&#96; (0 = the effect can run).
- [L161](../../../engine/hots-replay-core/src/weapon_tick.rs#L161) <code>fn aacd60(&amp;mut self, e: &amp;Self::Effect);</code> &#96;0xaacd60(&amp;e)&#96;: the effect launched.
- [L163](../../../engine/hots-replay-core/src/weapon_tick.rs#L163) <code>fn effect_drop(&amp;mut self, e: Self::Effect);</code> The local effect&#x27;s references &#96;+0x38&#96;, &#96;+0x20&#96; released (&#96;vt + 0x18&#96; when not 0).
- [L165](../../../engine/hots-replay-core/src/weapon_tick.rs#L165) <code>fn random_stream(&amp;mut self, stream: u32) -&gt; u64;</code> &#96;0xb61e60(stream)&#96;.
- [L167](../../../engine/hots-replay-core/src/weapon_tick.rs#L167) <code>fn random_next(&amp;mut self, stream: u64) -&gt; u32;</code> &#96;0x1f1cf40(stream)&#96; ([&#96;crate::random::EngineRandom::next&#96;]).
- [L169](../../../engine/hots-replay-core/src/weapon_tick.rs#L169) <code>fn random_fixed(&amp;mut self, lo: i32, hi: i32, stream: u64) -&gt; i32;</code> &#96;*0x1f22b70(&amp;[lo, hi], &amp;out, stream)&#96;.
- [L171](../../../engine/hots-replay-core/src/weapon_tick.rs#L171) <code>fn warn_period_limits(&amp;mut self, link: u64);</code> The warning &#96;0x280e60(.., 0x26f1b40)&#96; .. &#96;0x280220&#96; (link object &#96;+0x13c&#96; &gt; &#96;+0x140&#96;).
- [L173](../../../engine/hots-replay-core/src/weapon_tick.rs#L173) <code>fn warn_period_short(&amp;mut self, link: u64);</code> The warning &#96;0x280e60(.., 0x26f1bc0)&#96; .. &#96;0x280220&#96; (link object &#96;+0x13c&#96; &lt; &#96;0x1000&#96;).
- [L177](../../../engine/hots-replay-core/src/weapon_tick.rs#L177) <code>fn attack_event(&amp;mut self, w: Self::Weapon, factor: i32);</code> The attack event: &#96;0x2020ae0(w + 8, &amp;tmp)&#96;, &#96;0x6344a0(&amp;local, ..)&#96;, &#96;0x1b7b5f0(&amp;event, &amp;local, 0x3763410, w + 0x28, factor * 2^-12 as f32)&#96;, &#96;0x1aba6d0([unit + 0x210], ..)&#96;, &#96;0x1b7b740(&amp;event)&#96;, the local&#x27;s &#96;vt + 0x18&#96; when not 0.
- [L179](../../../engine/hots-replay-core/src/weapon_tick.rs#L179) <code>fn bde370(&amp;mut self, w: Self::Weapon, period: i32);</code> &#96;0xbde370(w, period)&#96;.
- [L181](../../../engine/hots-replay-core/src/weapon_tick.rs#L181) <code>fn target_unit_event(&amp;mut self, w: Self::Weapon, link: u64, unit: u64);</code> &#96;0xaddd80(&amp;[unit + 0x10], &amp;[target unit + 0x10], 0x2020ae0(&amp;link, &amp;tmp))&#96;.
- [L185](../../../engine/hots-replay-core/src/weapon_tick.rs#L185) <code>fn record_u32(&amp;mut self, w: Self::Weapon, offset: u32) -&gt; u32;</code> 0xbdeff0 The weapon link&#x27;s record (&#96;[w + 8]&#96;): its u32 at &#96;offset&#96;.
- [L188](../../../engine/hots-replay-core/src/weapon_tick.rs#L188) <code>fn chance_modifiers(&amp;mut self, w: Self::Weapon) -&gt; (i32, i32, i32);</code> The chance modifiers (multiplier, addend, flat) of the local &#96;{6, 0, 0x1000, 0, 0}&#96;, changed by &#96;0xa58e90(unit + 0x148, &amp;local)&#96; when unit &#96;+0x154 &amp; 2&#96;.
- [L191](../../../engine/hots-replay-core/src/weapon_tick.rs#L191) <code>fn chance_event(&amp;mut self, w: Self::Weapon, on: bool);</code> The event of bit 14 switched: &#96;0x2020ae0(w + 8, &amp;tmp)&#96;, &#96;0x6344a0(&amp;local, ..)&#96;, &#96;0x1b7b560(&amp;event, &amp;local, on ? 0x37622f8 : 0x37622d0)&#96;, &#96;0x9b44b0(unit, ..)&#96;, &#96;0x1b7b740(&amp;event)&#96;, the local&#x27;s &#96;vt + 0x18&#96; when not 0.
- [L194](../../../engine/hots-replay-core/src/weapon_tick.rs#L194) <code>fn update_u32&lt;H: WeaponHost&gt;(h: &amp;mut H, w: H::Weapon, offset: u32, f: impl FnOnce(u32) -&gt; u32)</code> Вызовы и конструкции <code>u32_at, set_u32</code>
- [L200](../../../engine/hots-replay-core/src/weapon_tick.rs#L200) <code>pub fn weapon_tick&lt;H: WeaponHost&gt;(h: &amp;mut H, w: H::Weapon, active: bool, tick: bool)</code> &#96;0xc888d0(w, active, tick)&#96;: one weapon tick. · Вызовы и конструкции <code>bde3c0, i32_at, time_step, wrapping_sub, set_i32, update_u32</code>
- [L249](../../../engine/hots-replay-core/src/weapon_tick.rs#L249) <code>fn state_attack&lt;H: WeaponHost&gt;(h: &amp;mut H, w: H::Weapon, active: bool) -&gt; u32</code> State 1 of &#96;0xc888d0&#96; (&#96;0xc889d9&#96;): the target still in range -&gt; the attack step on a copy of it; else stop, and the attack step on the empty copy only when the stop left the state at 1. · Вызовы и конструкции <code>new_target, u32_at, target_in_range, target_point_in_range, copy_target, bdc330</code>
- [L274](../../../engine/hots-replay-core/src/weapon_tick.rs#L274) <code>pub fn attack_step&lt;H: WeaponHost&gt;(h: &amp;mut H, w: H::Weapon, active: bool, t: &amp;mut H::Target) -&gt; u32</code> &#96;0xc88740(w, active, target)&#96;: the attack step. 1 = still attacking (the object&#x27;s &#96;+0x94&#96; changed across &#96;0xbdc9e0&#96;); a reset (the queued cooldown ran out or unit bit 51) re-enters the search; otherwise, once the cooldown is over, state 2 with the cooldown += &#96;(record +0x150 &lt;&lt; 12) / +0x90&#96; and on to &#96;0xc86700&#96;. · Вызовы и конструкции <code>update_u32, u32_at, bde190, u8_at, i32_at, set_u8</code>
- [L326](../../../engine/hots-replay-core/src/weapon_tick.rs#L326) <code>pub fn stop_event&lt;H: WeaponHost&gt;(h: &amp;mut H, w: H::Weapon)</code> &#96;0xc886b0(w)&#96;: the stop event, once per &#96;+0x50&#96; bit 22. · Вызовы и конструкции <code>u32_at, set_u32, stop_event</code>
- [L337](../../../engine/hots-replay-core/src/weapon_tick.rs#L337) <code>pub fn state_4&lt;H: WeaponHost&gt;(h: &amp;mut H, w: H::Weapon, active: bool) -&gt; u32</code> &#96;0xc884e0(w, active)&#96; (state 4): the bit-18 target check, wait for the cooldown, then back to the search (state 0; the cooldown cleared when the link record&#x27;s &#96;+0x120&#96; &gt; 0). · Вызовы и конструкции <code>u32_at, bdbe10, update_u32, i32_at, link_record_120, set_i32</code>
- [L354](../../../engine/hots-replay-core/src/weapon_tick.rs#L354) <code>pub fn refresh&lt;H: WeaponHost&gt;(h: &amp;mut H, w: H::Weapon)</code> &#96;0xc88670(w)&#96;: the refresh time, and an idle weapon (state 0) ticks once more without time (&#96;vt + 0x60(w, 0, 0)&#96;). · Вызовы и конструкции <code>game_time, set_u32, u8_at, tail, tick_virtual</code>
- [L364](../../../engine/hots-replay-core/src/weapon_tick.rs#L364) <code>fn clear_23&lt;H: WeaponHost&gt;(h: &amp;mut H, w: H::Weapon)</code> Bit 23 of &#96;+0x50&#96; cleared with &#96;0xbde190(w, 0x3763368)&#96; (the search&#x27;s exits). · Вызовы и конструкции <code>u32_at, set_u32, bde190</code>
- [L378](../../../engine/hots-replay-core/src/weapon_tick.rs#L378) <code>pub fn search&lt;H: WeaponHost&gt;(h: &amp;mut H, w: H::Weapon, active: bool) -&gt; u32</code> &#96;0xc87480(w, active)&#96;: the search. Bits 18..21 of &#96;+0x50&#96; cleared (19 restored before the attack); the time left &#96;a&#96; (&#96;0xbdc820&#96;); no target (bit 25, no bit 5 or target flags &#96;+0x48 &amp; 0x30&#96; = 0) or bit 26 -&gt; 0. The target check (&#96;0xbe0110&#96;, or for a point target &#96;0xbdc330&#96; + &#96;0xbe02a0&#96;; codes &#96;0xbf&#96; / &#96;0x46&#96; with &#96;0xbdbe10&#96;: dro · Вызовы и конструкции <code>u32_at, let, set_u32, bdc820, bdc2e0, u8_at</code>
- [L579](../../../engine/hots-replay-core/src/weapon_tick.rs#L579) <code>pub fn chance_roll&lt;H: WeaponHost&gt;(h: &amp;mut H, w: H::Weapon)</code> &#96;0xbdeff0(w)&#96;: the chance roll before an attack: bit 14 of &#96;+0x50&#96; = a draw of stream &#96;0xe&#96; (&#96;&amp; 0xfff&#96;) below &#96;((record +0x100 + addend) * multiplier &gt;&gt; 12) + flat&#96;; a switch of the bit sends its event. · Вызовы и конструкции <code>let, chance_modifiers, u32_at, record_u32, wrapping_add, wrapping_mul</code>
- [L638](../../../engine/hots-replay-core/src/weapon_tick.rs#L638) <code>fn Recorder::new(run: &amp;Run, root: u32) -&gt; Self</code> Вызовы и конструкции <code>call_list, bit, has, any, marker, extend</code>
- [L675](../../../engine/hots-replay-core/src/weapon_tick.rs#L675) <code>fn Recorder::has(&amp;self, site: u32) -&gt; bool</code> Вызовы и конструкции <code>any</code>
- [L679](../../../engine/hots-replay-core/src/weapon_tick.rs#L679) <code>fn Recorder::marker(&amp;self, target: u32) -&gt; bool</code> Вызовы и конструкции <code>contains</code>
- [L683](../../../engine/hots-replay-core/src/weapon_tick.rs#L683) <code>fn Recorder::current(&amp;self) -&gt; u32</code> Вызовы и конструкции <code>last, map_or</code>
- [L687](../../../engine/hots-replay-core/src/weapon_tick.rs#L687) <code>fn Recorder::emit(&amp;mut self, c: Call)</code> Вызовы и конструкции <code>all</code>
- [L694](../../../engine/hots-replay-core/src/weapon_tick.rs#L694) <code>fn Recorder::leaf(&amp;mut self, site: u32, target: u32)</code> A call of a function behind the host from &#96;site&#96; (or, after [&#96;WeaponHost::tail&#96;], a tail jump to it). · Вызовы и конструкции <code>take, emit, last, position, expect, copied</code>
- [L717](../../../engine/hots-replay-core/src/weapon_tick.rs#L717) <code>fn Recorder::virtual_call(&amp;mut self, site: u32, default: u32)</code> A virtual call at &#96;site&#96;: the trace&#x27;s target, else &#96;default&#96; when it is on another page. · Вызовы и конструкции <code>find, map_or, emit</code>
- [L725](../../../engine/hots-replay-core/src/weapon_tick.rs#L725) <code>fn Recorder::virtual_if_traced(&amp;mut self, site: u32)</code> A virtual call at &#96;site&#96; made when the trace shows it (a reference that is not 0). · Вызовы и конструкции <code>has, virtual_call</code>
- [L731](../../../engine/hots-replay-core/src/weapon_tick.rs#L731) <code>fn Recorder::site(&amp;self, by: &amp;[(u32, u32)]) -&gt; u32</code> Вызовы и конструкции <code>current, find, unwrap_or_else</code>
- [L737](../../../engine/hots-replay-core/src/weapon_tick.rs#L737) <code>fn Recorder::handler_result(&amp;self) -&gt; u32</code> The handlers&#x27; result: not 1 when the tail&#x27;s stop event shows. · Вызовы и конструкции <code>marker</code>
- [L741](../../../engine/hots-replay-core/src/weapon_tick.rs#L741) <code>fn Recorder::decoder(&amp;self) -&gt; Option&lt;usize&gt;</code> Вызовы и конструкции <code>find_map, position</code>
- [L746](../../../engine/hots-replay-core/src/weapon_tick.rs#L746) <code>fn Recorder::search_fires(&amp;self) -&gt; bool</code> The search goes on to the attack (the time left &#96;a&#96; &lt;= 0 and facing). · Вызовы и конструкции <code>has</code>
- [L756](../../../engine/hots-replay-core/src/weapon_tick.rs#L756) <code>fn Recorder::enter(&amp;mut self, ret: u32, target: u32)</code> Вызовы и конструкции <code>emit</code>
- [L763](../../../engine/hots-replay-core/src/weapon_tick.rs#L763) <code>fn Recorder::leave(&amp;mut self)</code> Вызовы и конструкции <code>pop</code>
- [L766](../../../engine/hots-replay-core/src/weapon_tick.rs#L766) <code>fn Recorder::tail(&amp;mut self)</code>
- [L769](../../../engine/hots-replay-core/src/weapon_tick.rs#L769) <code>fn Recorder::u8_at(&amp;mut self, _: (), o: u32) -&gt; u8</code> Вызовы и конструкции <code>u32_at</code>
- [L772](../../../engine/hots-replay-core/src/weapon_tick.rs#L772) <code>fn Recorder::set_u8(&amp;mut self, _: (), o: u32, v: u8)</code> Вызовы и конструкции <code>insert</code>
- [L775](../../../engine/hots-replay-core/src/weapon_tick.rs#L775) <code>fn Recorder::u32_at(&amp;mut self, _: (), o: u32) -&gt; u32</code> Вызовы и конструкции <code>unwrap_or_else</code>
- [L778](../../../engine/hots-replay-core/src/weapon_tick.rs#L778) <code>fn Recorder::set_u32(&amp;mut self, _: (), o: u32, v: u32)</code> Вызовы и конструкции <code>insert</code>
- [L781](../../../engine/hots-replay-core/src/weapon_tick.rs#L781) <code>fn Recorder::unit_flags(&amp;mut self, _: ()) -&gt; u64</code> Вызовы и конструкции <code>contains</code>
- [L785](../../../engine/hots-replay-core/src/weapon_tick.rs#L785) <code>fn Recorder::record_flags(&amp;mut self, _: ()) -&gt; u32</code>
- [L788](../../../engine/hots-replay-core/src/weapon_tick.rs#L788) <code>fn Recorder::bde3c0(&amp;mut self, _: ())</code> Вызовы и конструкции <code>leaf</code>
- [L791](../../../engine/hots-replay-core/src/weapon_tick.rs#L791) <code>fn Recorder::time_step(&amp;mut self, _: ()) -&gt; i32</code> Вызовы и конструкции <code>has, leaf</code>
- [L798](../../../engine/hots-replay-core/src/weapon_tick.rs#L798) <code>fn Recorder::new_target(&amp;mut self)</code> Вызовы и конструкции <code>leaf</code>
- [L801](../../../engine/hots-replay-core/src/weapon_tick.rs#L801) <code>fn Recorder::target_in_range(&amp;mut self, _: ()) -&gt; bool</code> Вызовы и конструкции <code>leaf, has</code>
- [L805](../../../engine/hots-replay-core/src/weapon_tick.rs#L805) <code>fn Recorder::target_point_in_range(&amp;mut self, _: ()) -&gt; bool</code> Вызовы и конструкции <code>leaf, has</code>
- [L810](../../../engine/hots-replay-core/src/weapon_tick.rs#L810) <code>fn Recorder::copy_target(&amp;mut self, _: (), _: &amp;mut ())</code> Вызовы и конструкции <code>leaf</code>
- [L813](../../../engine/hots-replay-core/src/weapon_tick.rs#L813) <code>fn Recorder::bdc330(&amp;mut self, _: (), _: &amp;mut (), _: u32)</code> Вызовы и конструкции <code>site, leaf</code>
- [L817](../../../engine/hots-replay-core/src/weapon_tick.rs#L817) <code>fn Recorder::target_flags(&amp;mut self, _: &amp;()) -&gt; u8</code> Вызовы и конструкции <code>has</code>
- [L820](../../../engine/hots-replay-core/src/weapon_tick.rs#L820) <code>fn Recorder::drop_target(&amp;mut self, _: ())</code>
- [L821](../../../engine/hots-replay-core/src/weapon_tick.rs#L821) <code>fn Recorder::stop(&amp;mut self, _: ())</code> Вызовы и конструкции <code>site, virtual_call, marker, insert</code>
- [L828](../../../engine/hots-replay-core/src/weapon_tick.rs#L828) <code>fn Recorder::busy(&amp;mut self, _: ()) -&gt; bool</code> Вызовы и конструкции <code>virtual_call</code>
- [L832](../../../engine/hots-replay-core/src/weapon_tick.rs#L832) <code>fn Recorder::search(&amp;mut self, w: (), active: bool) -&gt; u32</code> Вызовы и конструкции <code>is_empty, replace, search, site, leaf, handler_result</code>
- [L845](../../../engine/hots-replay-core/src/weapon_tick.rs#L845) <code>fn Recorder::c86700(&amp;mut self, _: (), _: bool) -&gt; u32</code> Вызовы и конструкции <code>site, leaf, handler_result</code>
- [L850](../../../engine/hots-replay-core/src/weapon_tick.rs#L850) <code>fn Recorder::c86ae0(&amp;mut self, _: (), _: bool) -&gt; u32</code> Вызовы и конструкции <code>leaf, handler_result</code>
- [L854](../../../engine/hots-replay-core/src/weapon_tick.rs#L854) <code>fn Recorder::bde190(&amp;mut self, _: (), what: u32)</code> Вызовы и конструкции <code>current, leaf</code>
- [L871](../../../engine/hots-replay-core/src/weapon_tick.rs#L871) <code>fn Recorder::bda090(&amp;mut self, _: ()) -&gt; u64</code> Вызовы и конструкции <code>site, leaf</code>
- [L876](../../../engine/hots-replay-core/src/weapon_tick.rs#L876) <code>fn Recorder::object_u8(&amp;mut self, _: u64, o: u32) -&gt; u8</code> Вызовы и конструкции <code>has</code>
- [L882](../../../engine/hots-replay-core/src/weapon_tick.rs#L882) <code>fn Recorder::object_i32(&amp;mut self, _: u64, o: u32) -&gt; i32</code>
- [L886](../../../engine/hots-replay-core/src/weapon_tick.rs#L886) <code>fn Recorder::bde0b0(&amp;mut self, _: ())</code> Вызовы и конструкции <code>leaf</code>
- [L889](../../../engine/hots-replay-core/src/weapon_tick.rs#L889) <code>fn Recorder::bdc9e0(&amp;mut self, _: (), _: &amp;())</code> Вызовы и конструкции <code>leaf</code>
- [L892](../../../engine/hots-replay-core/src/weapon_tick.rs#L892) <code>fn Recorder::c868a0_150(&amp;mut self, _: ()) -&gt; i32</code> Вызовы и конструкции <code>leaf</code>
- [L896](../../../engine/hots-replay-core/src/weapon_tick.rs#L896) <code>fn Recorder::bdc7a0(&amp;mut self, _: ())</code> Вызовы и конструкции <code>leaf</code>
- [L899](../../../engine/hots-replay-core/src/weapon_tick.rs#L899) <code>fn Recorder::stop_event(&amp;mut self, _: ())</code> Вызовы и конструкции <code>leaf, virtual_if_traced</code>
- [L906](../../../engine/hots-replay-core/src/weapon_tick.rs#L906) <code>fn Recorder::bdbe10(&amp;mut self, _: ()) -&gt; bool</code> Вызовы и конструкции <code>leaf</code>
- [L910](../../../engine/hots-replay-core/src/weapon_tick.rs#L910) <code>fn Recorder::link_record_120(&amp;mut self, _: ()) -&gt; i32</code> Вызовы и конструкции <code>leaf</code>
- [L914](../../../engine/hots-replay-core/src/weapon_tick.rs#L914) <code>fn Recorder::game_time(&amp;mut self) -&gt; u32</code> Вызовы и конструкции <code>site, leaf</code>
- [L919](../../../engine/hots-replay-core/src/weapon_tick.rs#L919) <code>fn Recorder::tick_virtual(&amp;mut self, w: ())</code> Вызовы и конструкции <code>take, is_empty, marker, replace, weapon_tick</code>
- [L928](../../../engine/hots-replay-core/src/weapon_tick.rs#L928) <code>fn Recorder::unit_u8(&amp;mut self, _: (), o: u32) -&gt; u8</code> Вызовы и конструкции <code>has</code>
- [L935](../../../engine/hots-replay-core/src/weapon_tick.rs#L935) <code>fn Recorder::unit_i32(&amp;mut self, _: (), o: u32) -&gt; i32</code>
- [L941](../../../engine/hots-replay-core/src/weapon_tick.rs#L941) <code>fn Recorder::bdc820(&amp;mut self, _: ()) -&gt; i32</code> Вызовы и конструкции <code>leaf, has, search_fires</code>
- [L946](../../../engine/hots-replay-core/src/weapon_tick.rs#L946) <code>fn Recorder::bdc2e0(&amp;mut self, _: ())</code> Вызовы и конструкции <code>leaf</code>
- [L949](../../../engine/hots-replay-core/src/weapon_tick.rs#L949) <code>fn Recorder::link_checked(&amp;mut self, _: ()) -&gt; u64</code> Вызовы и конструкции <code>leaf</code>
- [L953](../../../engine/hots-replay-core/src/weapon_tick.rs#L953) <code>fn Recorder::link_drop(&amp;mut self, _: u64)</code>
- [L954](../../../engine/hots-replay-core/src/weapon_tick.rs#L954) <code>fn Recorder::link_record_u32(&amp;mut self, _: u64, o: u32) -&gt; u32</code>
- [L962](../../../engine/hots-replay-core/src/weapon_tick.rs#L962) <code>fn Recorder::link_object_i32(&amp;mut self, _: u64, o: u32) -&gt; i32</code> Вызовы и конструкции <code>has, marker</code>
- [L976](../../../engine/hots-replay-core/src/weapon_tick.rs#L976) <code>fn Recorder::load_target(&amp;mut self, _: ())</code> Вызовы и конструкции <code>leaf</code>
- [L979](../../../engine/hots-replay-core/src/weapon_tick.rs#L979) <code>fn Recorder::be0110(&amp;mut self, _: (), _: &amp;(), _: u32) -&gt; u32</code> Вызовы и конструкции <code>leaf, has</code>
- [L984](../../../engine/hots-replay-core/src/weapon_tick.rs#L984) <code>fn Recorder::be02a0(&amp;mut self, _: (), _: u64, _: u32) -&gt; u32</code> Вызовы и конструкции <code>leaf, has</code>
- [L989](../../../engine/hots-replay-core/src/weapon_tick.rs#L989) <code>fn Recorder::bdbe10_at(&amp;mut self, _: (), _: &amp;()) -&gt; bool</code> Вызовы и конструкции <code>leaf, has</code>
- [L993](../../../engine/hots-replay-core/src/weapon_tick.rs#L993) <code>fn Recorder::target_point(&amp;mut self, _: &amp;()) -&gt; u64</code> Вызовы и конструкции <code>leaf</code>
- [L998](../../../engine/hots-replay-core/src/weapon_tick.rs#L998) <code>fn Recorder::target_unit(&amp;mut self, _: &amp;()) -&gt; u64</code> Вызовы и конструкции <code>leaf, decoder, is_some</code>
- [L1003](../../../engine/hots-replay-core/src/weapon_tick.rs#L1003) <code>fn Recorder::point_variant(&amp;mut self) -&gt; u32</code> Вызовы и конструкции <code>decoder, map_or</code>
- [L1006](../../../engine/hots-replay-core/src/weapon_tick.rs#L1006) <code>fn Recorder::decode_point(&amp;mut self, variant: usize, _: u64) -&gt; u64</code> Вызовы и конструкции <code>leaf</code>
- [L1010](../../../engine/hots-replay-core/src/weapon_tick.rs#L1010) <code>fn Recorder::bdd320(&amp;mut self, _: (), _: u64, _: bool) -&gt; bool</code> Вызовы и конструкции <code>leaf, search_fires, has</code>
- [L1014](../../../engine/hots-replay-core/src/weapon_tick.rs#L1014) <code>fn Recorder::effect_from_record(&amp;mut self, _: (), _: u64, _: u64, _: u8)</code> Вызовы и конструкции <code>leaf, virtual_if_traced</code>
- [L1020](../../../engine/hots-replay-core/src/weapon_tick.rs#L1020) <code>fn Recorder::aae400(&amp;mut self, _: &amp;()) -&gt; u32</code> Вызовы и конструкции <code>leaf, has</code>
- [L1024](../../../engine/hots-replay-core/src/weapon_tick.rs#L1024) <code>fn Recorder::aacd60(&amp;mut self, _: &amp;())</code> Вызовы и конструкции <code>leaf</code>
- [L1027](../../../engine/hots-replay-core/src/weapon_tick.rs#L1027) <code>fn Recorder::effect_drop(&amp;mut self, _: ())</code> Вызовы и конструкции <code>virtual_if_traced</code>
- [L1031](../../../engine/hots-replay-core/src/weapon_tick.rs#L1031) <code>fn Recorder::random_stream(&amp;mut self, stream: u32) -&gt; u64</code> Вызовы и конструкции <code>site, leaf</code>
- [L1037](../../../engine/hots-replay-core/src/weapon_tick.rs#L1037) <code>fn Recorder::random_next(&amp;mut self, _: u64) -&gt; u32</code> Вызовы и конструкции <code>leaf</code>
- [L1041](../../../engine/hots-replay-core/src/weapon_tick.rs#L1041) <code>fn Recorder::record_u32(&amp;mut self, _: (), o: u32) -&gt; u32</code> Вызовы и конструкции <code>has</code>
- [L1046](../../../engine/hots-replay-core/src/weapon_tick.rs#L1046) <code>fn Recorder::chance_modifiers(&amp;mut self, _: ()) -&gt; (i32, i32, i32)</code> Вызовы и конструкции <code>has, leaf</code>
- [L1052](../../../engine/hots-replay-core/src/weapon_tick.rs#L1052) <code>fn Recorder::chance_event(&amp;mut self, _: (), _: bool)</code> Вызовы и конструкции <code>leaf, virtual_if_traced</code>
- [L1059](../../../engine/hots-replay-core/src/weapon_tick.rs#L1059) <code>fn Recorder::random_fixed(&amp;mut self, _: i32, _: i32, _: u64) -&gt; i32</code> Вызовы и конструкции <code>leaf</code>
- [L1063](../../../engine/hots-replay-core/src/weapon_tick.rs#L1063) <code>fn Recorder::warn_period_limits(&amp;mut self, _: u64)</code>
- [L1066](../../../engine/hots-replay-core/src/weapon_tick.rs#L1066) <code>fn Recorder::warn_period_short(&amp;mut self, _: u64)</code>
- [L1069](../../../engine/hots-replay-core/src/weapon_tick.rs#L1069) <code>fn Recorder::attack_event(&amp;mut self, _: (), _: i32)</code> Вызовы и конструкции <code>leaf, virtual_if_traced</code>
- [L1076](../../../engine/hots-replay-core/src/weapon_tick.rs#L1076) <code>fn Recorder::bde370(&amp;mut self, _: (), _: i32)</code> Вызовы и конструкции <code>leaf</code>
- [L1079](../../../engine/hots-replay-core/src/weapon_tick.rs#L1079) <code>fn Recorder::target_unit_event(&amp;mut self, _: (), _: u64, _: u64)</code> Вызовы и конструкции <code>leaf</code>
- [L1085](../../../engine/hots-replay-core/src/weapon_tick.rs#L1085) <code>fn check(run: &amp;Run, root: u32, body: impl FnOnce(&amp;mut Recorder))</code> Вызовы и конструкции <code>body, assert_same_calls</code>
- [L1092](../../../engine/hots-replay-core/src/weapon_tick.rs#L1092) <code>pub(crate) fn check_tick(run: &amp;Run)</code> One traced &#96;0xc888d0&#96; (the tick flag: a time step in the list; &#96;active&#96; changes no call). · Вызовы и конструкции <code>any, check, weapon_tick</code>
- [L1097](../../../engine/hots-replay-core/src/weapon_tick.rs#L1097) <code>pub(crate) fn check_attack_step(run: &amp;Run)</code> Вызовы и конструкции <code>check, attack_step, mut</code>
- [L1103](../../../engine/hots-replay-core/src/weapon_tick.rs#L1103) <code>pub(crate) fn check_state_4(run: &amp;Run)</code> Вызовы и конструкции <code>check, state_4</code>
- [L1109](../../../engine/hots-replay-core/src/weapon_tick.rs#L1109) <code>pub(crate) fn check_refresh(run: &amp;Run)</code> Вызовы и конструкции <code>check, refresh</code>
- [L1113](../../../engine/hots-replay-core/src/weapon_tick.rs#L1113) <code>pub(crate) fn check_chance(run: &amp;Run)</code> Вызовы и конструкции <code>check, chance_roll</code>
- [L1118](../../../engine/hots-replay-core/src/weapon_tick.rs#L1118) <code>pub(crate) fn check_search(run: &amp;Run)</code> One traced &#96;0xc87480&#96; (not active: bit 23 cleared after facing). · Вызовы и конструкции <code>any, check, search</code>
- [L1126](../../../engine/hots-replay-core/src/weapon_tick.rs#L1126) <code>fn ticks_in_the_trace_format()</code> Вызовы и конструкции <code>parse, check_tick, check_refresh, check_state_4, check_attack_step</code>
- [L1144](../../../engine/hots-replay-core/src/weapon_tick.rs#L1144) <code>fn searches_in_the_trace_format()</code> Вызовы и конструкции <code>check_search, parse</code>
- [L1159](../../../engine/hots-replay-core/src/weapon_tick.rs#L1159) <code>fn swing_adds_to_the_cooldown_like_idiv()</code>

## [engine/hots-replay-core/src/weapon_timing.rs](../../../engine/hots-replay-core/src/weapon_timing.rs)

hots-replay-core

Типы и модули <code>SustainedAttackTiming, AttackCycle, tests</code>

- [L28](../../../engine/hots-replay-core/src/weapon_timing.rs#L28) <code>pub fn SustainedAttackTiming::new( period: Fixed, damage_point: Fixed, backswing: Fixed, preswing_between_attacks: Fixed, ) -&gt; Option&lt;Self&gt;</code> The phases must fit within one period for this continuous-order model. · Вызовы и конструкции <code>raw</code>
- [L55](../../../engine/hots-replay-core/src/weapon_timing.rs#L55) <code>pub fn SustainedAttackTiming::cycle(self, first_windup: u32, ordinal: u32) -&gt; Option&lt;AttackCycle&gt;</code> Resolve an attack by its zero-based ordinal within the same order. Retain the fractional deadline across attacks and round at observation. · Вызовы и конструкции <code>raw, try_from, div_ceil, tick, from_raw, remaining</code>
- [L88](../../../engine/hots-replay-core/src/weapon_timing.rs#L88) <code>fn continuous_muradin_attack_matches_the_base98785_trace()</code> Вызовы и конструкции <code>from_raw, from_int, into_iter, enumerate, cycle, raw</code>
- [L137](../../../engine/hots-replay-core/src/weapon_timing.rs#L137) <code>fn continuous_timing_rejects_unrepresentable_cycles()</code> Вызовы и конструкции <code>from_int, is_none, cycle, from_raw</code>

## [engine/hots-replay-core/src/world.rs](../../../engine/hots-replay-core/src/world.rs)

hots-replay-core

Типы и модули <code>UnitConfig, CommandKind, ReplayCommand, WorldEvent, CombatTickPhase, AbilityEndReason, VitalState, VitalCostConfig, AbilityResourceScope, AbilityChargeConfig, AbilityConfig, AbilityStageMask, AbilityLifecycleConfig, AbilityState, AbilityTimingStage, ActiveAbilityTiming, Unit, GroundMotion, UnitHandle, QueuedOrder, QueuedOrderKind, ActiveAbilityOrder, TraceSample, World, tests</code>

- [L180](../../../engine/hots-replay-core/src/world.rs#L180) <code>pub const fn AbilityStageMask::union(self, other: Self) -&gt; Self</code> Вызовы и конструкции <code>Self</code>
- [L184](../../../engine/hots-replay-core/src/world.rs#L184) <code>pub const fn AbilityStageMask::contains(self, stage: AbilityTimingStage) -&gt; bool</code>
- [L300](../../../engine/hots-replay-core/src/world.rs#L300) <code>fn QueuedOrder::command(&amp;self) -&gt; CommandKind</code>
- [L341](../../../engine/hots-replay-core/src/world.rs#L341) <code>fn active_stage_at_loop(active: &amp;ActiveAbilityOrder, game_loop: u32) -&gt; AbilityTimingStage</code> Вызовы и конструкции <code>is_some_and</code>
- [L358](../../../engine/hots-replay-core/src/world.rs#L358) <code>fn validation_stage_at_loop(active: &amp;ActiveAbilityOrder, game_loop: u32) -&gt; AbilityTimingStage</code> Вызовы и конструкции <code>saturating_sub, max, active_stage_at_loop</code>
- [L368](../../../engine/hots-replay-core/src/world.rs#L368) <code>fn Unit::active_approach(&amp;self) -&gt; Option&lt;&amp;QueuedOrder&gt;</code> Вызовы и конструкции <code>front, filter, is_some</code>
- [L372](../../../engine/hots-replay-core/src/world.rs#L372) <code>fn Unit::cancel_approach(&amp;mut self)</code> Вызовы и конструкции <code>active_approach, is_some, pop_front, clear</code>
- [L383](../../../engine/hots-replay-core/src/world.rs#L383) <code>pub fn Unit::planned_path(&amp;self) -&gt; impl Iterator&lt;Item = Vec2Fixed&gt; + &#x27;_</code> Exact remaining result of the deterministic pathfinder. Renderers may visualize it, but cannot mutate simulation state through this view. · Вызовы и конструкции <code>copied</code>
- [L424](../../../engine/hots-replay-core/src/world.rs#L424) <code>pub fn World::new(pathing: PathingGrid) -&gt; Self</code>
- [L448](../../../engine/hots-replay-core/src/world.rs#L448) <code>pub const fn World::game_loop(&amp;self) -&gt; u32</code>
- [L452](../../../engine/hots-replay-core/src/world.rs#L452) <code>pub fn World::spawn(&amp;mut self, id: u32, position: Vec2Fixed, config: UnitConfig) -&gt; bool</code> Вызовы и конструкции <code>spawn_with_vision</code>
- [L456](../../../engine/hots-replay-core/src/world.rs#L456) <code>pub fn World::spawn_with_vision( &amp;mut self, id: u32, position: Vec2Fixed, config: UnitConfig, team: u8, sight: Fixed, ) -&gt; bool</code> Вызовы и конструкции <code>contains_key, position_is_clear, insert, from_ints, wrapping_add</code>
- [L492](../../../engine/hots-replay-core/src/world.rs#L492) <code>pub fn World::unit(&amp;self, id: u32) -&gt; Option&lt;&amp;Unit&gt;</code>
- [L496](../../../engine/hots-replay-core/src/world.rs#L496) <code>pub fn World::unit_handle(&amp;self, id: u32) -&gt; Option&lt;UnitHandle&gt;</code> Вызовы и конструкции <code>unit</code>
- [L500](../../../engine/hots-replay-core/src/world.rs#L500) <code>pub fn World::resolve_unit_handle(&amp;self, handle: UnitHandle) -&gt; Option&lt;&amp;Unit&gt;</code> Вызовы и конструкции <code>unit, filter</code>
- [L504](../../../engine/hots-replay-core/src/world.rs#L504) <code>pub fn World::despawn(&amp;mut self, id: u32) -&gt; bool</code> Вызовы и конструкции <code>remove, is_some, retain</code>
- [L520](../../../engine/hots-replay-core/src/world.rs#L520) <code>pub fn World::set_unit_player_owner(&amp;mut self, unit_id: u32, player_id: u32) -&gt; bool</code> Assigns the owning player used by retail resource pools whose &#96;Location&#96; is &#96;Player&#96;. Unit-scoped pools remain isolated. · Вызовы и конструкции <code>contains_key, insert</code>
- [L528](../../../engine/hots-replay-core/src/world.rs#L528) <code>fn World::resource_unit_ids(&amp;self, unit_id: u32, scope: AbilityResourceScope) -&gt; Vec&lt;u32&gt;</code> Вызовы и конструкции <code>copied, unwrap_or, filter_map, contains_key, then_some</code>
- [L542](../../../engine/hots-replay-core/src/world.rs#L542) <code>fn World::resource_owner_key(&amp;self, unit_id: u32, scope: AbilityResourceScope) -&gt; u32</code> Вызовы и конструкции <code>copied, unwrap_or</code>
- [L551](../../../engine/hots-replay-core/src/world.rs#L551) <code>pub fn World::set_unit_facing(&amp;mut self, id: u32, facing: Vec2Fixed) -&gt; bool</code> Вызовы и конструкции <code>get_mut, with_length, from_int</code>
- [L562](../../../engine/hots-replay-core/src/world.rs#L562) <code>pub fn World::configure_ground_motion(&amp;mut self, id: u32, deceleration: i32, lateral_acceleration: i32) -&gt; bool</code> Вызовы и конструкции <code>get_mut, saturating_mul</code>
- [L576](../../../engine/hots-replay-core/src/world.rs#L576) <code>pub fn World::set_recorded_motion( &amp;mut self, id: u32, position: Vec2Fixed, velocity: Vec2Fixed, facing: Vec2Fixed, ) -&gt; bool</code> Installs the displacement and orientation sampled in the same recorded tick. · Вызовы и конструкции <code>get_mut, with_length, from_int</code>
- [L593](../../../engine/hots-replay-core/src/world.rs#L593) <code>pub fn World::relocate_unit(&amp;mut self, id: u32, position: Vec2Fixed) -&gt; bool</code> Effect movers own their collision/arrival semantics, so projectiles need a deterministic relocation primitive that does not invoke the ground pathfinder used by ordinary Move orders. · Вызовы и конструкции <code>get_mut</code>
- [L605](../../../engine/hots-replay-core/src/world.rs#L605) <code>pub fn World::displace_unit(&amp;mut self, id: u32, delta: Vec2Fixed, allow_unpathable: bool) -&gt; bool</code> Applies one authored simulation-loop displacement without changing the unit&#x27;s facing. HotS force effects are commonly repeated by a behavior at 1/16 s intervals, so the effect runtime converts force speed to this per-loop delta before calling the deterministic world. · Вызовы и конструкции <code>segment_is_clear_at, get_mut</code>
- [L635](../../../engine/hots-replay-core/src/world.rs#L635) <code>pub fn World::cancel_unit_order(&amp;mut self, id: u32) -&gt; bool</code> Вызовы и конструкции <code>get_mut, cancel_approach, clear, remove</code>
- [L647](../../../engine/hots-replay-core/src/world.rs#L647) <code>pub fn World::units(&amp;self) -&gt; impl Iterator&lt;Item = &amp;Unit&gt;</code> Вызовы и конструкции <code>values</code>
- [L651](../../../engine/hots-replay-core/src/world.rs#L651) <code>pub fn World::current_unit_order(&amp;self, unit_id: u32) -&gt; Option&lt;CommandKind&gt;</code> Вызовы и конструкции <code>unit, active_approach, command</code>
- [L659](../../../engine/hots-replay-core/src/world.rs#L659) <code>pub fn World::queued_unit_orders(&amp;self, unit_id: u32) -&gt; impl Iterator&lt;Item = CommandKind&gt; + &#x27;_</code> Вызовы и конструкции <code>into_iter, flat_map, filter, is_none</code>
- [L665](../../../engine/hots-replay-core/src/world.rs#L665) <code>pub fn World::unit_order_may_be_ability_approach(&amp;self, unit_id: u32) -&gt; bool</code> Вызовы и конструкции <code>unit, is_some</code>
- [L669](../../../engine/hots-replay-core/src/world.rs#L669) <code>pub fn World::configure_unit_vital( &amp;mut self, unit_id: u32, vital_link: u32, state: VitalState, ) -&gt; bool</code> Вызовы и конструкции <code>contains_key, entry, or_default, insert, clamp</code>
- [L688](../../../engine/hots-replay-core/src/world.rs#L688) <code>pub fn World::unit_vital(&amp;self, unit_id: u32, vital_link: u32) -&gt; Option&lt;&amp;VitalState&gt;</code>
- [L692](../../../engine/hots-replay-core/src/world.rs#L692) <code>pub fn World::modify_unit_vital(&amp;mut self, unit_id: u32, vital_link: u32, delta: Fixed) -&gt; bool</code> Вызовы и конструкции <code>get_mut, clamp</code>
- [L704](../../../engine/hots-replay-core/src/world.rs#L704) <code>pub fn World::unit_vitals(&amp;self, unit_id: u32) -&gt; impl Iterator&lt;Item = (&amp;u32, &amp;VitalState)&gt;</code> Вызовы и конструкции <code>into_iter, flatten</code>
- [L708](../../../engine/hots-replay-core/src/world.rs#L708) <code>pub fn World::configure_unit_ability(&amp;mut self, unit_id: u32, config: AbilityConfig) -&gt; bool</code> Вызовы и конструкции <code>contains_key, resource_unit_ids, into_iter, find_map, values, is_some_and</code>
- [L780](../../../engine/hots-replay-core/src/world.rs#L780) <code>pub fn World::set_unit_ability_enabled( &amp;mut self, unit_id: u32, ability_link: u32, enabled: bool, ) -&gt; bool</code> Вызовы и конструкции <code>get_mut, active_approach, is_some_and, cancel_approach, copied, remove</code>
- [L829](../../../engine/hots-replay-core/src/world.rs#L829) <code>pub fn World::set_unit_move_ability_enabled(&amp;mut self, unit_id: u32, enabled: bool) -&gt; bool</code> Вызовы и конструкции <code>get_mut</code>
- [L840](../../../engine/hots-replay-core/src/world.rs#L840) <code>pub fn World::update_unit_ability_config(&amp;mut self, unit_id: u32, config: AbilityConfig) -&gt; bool</code> Replaces authored cooldown/cost data without resetting an in-flight cooldown. This is used when CTalent catalog modifications become active during a deterministic match. · Вызовы и конструкции <code>get_mut</code>
- [L852](../../../engine/hots-replay-core/src/world.rs#L852) <code>pub fn World::unit_ability(&amp;self, unit_id: u32, ability_link: u32) -&gt; Option&lt;&amp;AbilityState&gt;</code>
- [L858](../../../engine/hots-replay-core/src/world.rs#L858) <code>pub fn World::unit_charge_pool_balance( &amp;self, unit_id: u32, pool_link: u32, scope: AbilityResourceScope, ) -&gt; Option&lt;(u32, u32)&gt;</code> Read a named charge pool in its authored scope. Conflicting pool maxima/counts across aliases have no single observable value here. · Вызовы и конструкции <code>resource_unit_ids, into_iter, filter_map, flat_map, then, flatten</code>
- [L882](../../../engine/hots-replay-core/src/world.rs#L882) <code>pub fn World::set_unit_ability_approach_range( &amp;mut self, unit_id: u32, ability_link: u32, maximum_range: Option&lt;Fixed&gt;, ) -&gt; bool</code> Installs the exact runtime distance accepted by the native catalog resolver for a unit-target command. &#96;None&#96; explicitly disables approach behavior for point/instant commands. · Вызовы и конструкции <code>is_none, insert, max, remove</code>
- [L909](../../../engine/hots-replay-core/src/world.rs#L909) <code>pub fn World::set_unit_ability_turn_deviation( &amp;mut self, unit_id: u32, ability_link: u32, maximum_deviation: Option&lt;Fixed&gt;, ) -&gt; bool</code> Installs the effective authored ability half-arc used by the deterministic pre-cast turn. &#96;None&#96; retains legacy immediate execution for callers without catalog data; zero requires exact facing. · Вызовы и конструкции <code>is_none, insert, clamp, from_int, remove</code>
- [L935](../../../engine/hots-replay-core/src/world.rs#L935) <code>pub fn World::active_ability_timing(&amp;self, unit_id: u32) -&gt; Option&lt;ActiveAbilityTiming&gt;</code> Вызовы и конструкции <code>saturating_sub, let, is_some_and, unwrap_or</code>
- [L985](../../../engine/hots-replay-core/src/world.rs#L985) <code>pub fn World::active_ability_validation_stage(&amp;self, unit_id: u32) -&gt; Option&lt;AbilityTimingStage&gt;</code> Вызовы и конструкции <code>validation_stage_at_loop</code>
- [L991](../../../engine/hots-replay-core/src/world.rs#L991) <code>pub fn World::active_ability_target_unit(&amp;self, unit_id: u32) -&gt; Option&lt;&amp;Unit&gt;</code> Вызовы и конструкции <code>resolve_unit_handle</code>
- [L998](../../../engine/hots-replay-core/src/world.rs#L998) <code>pub fn World::interrupt_active_ability(&amp;mut self, unit_id: u32, sequence: u32) -&gt; bool</code> Apply a deterministic external interrupt (stun, silence or behavior transition). The authored stage arrays decide whether it succeeds. · Вызовы и конструкции <code>end_active_ability</code>
- [L1006](../../../engine/hots-replay-core/src/world.rs#L1006) <code>pub fn World::invalidate_active_ability(&amp;mut self, unit_id: u32, sequence: u32) -&gt; bool</code> Ends an order whose authored CAbil validators failed in a stage marked by &#96;ValidatedArray&#96;. Validation failure is an engine-owned cancellation: it bypasses the user &#96;CancelableArray&#96; gate but keeps authored refund and cancel-cost semantics for the exact current stage. · Вызовы и конструкции <code>cloned, validation_stage_at_loop, contains, retain, end_active_ability_checked</code>
- [L1040](../../../engine/hots-replay-core/src/world.rs#L1040) <code>pub fn World::begin_behavior_channel( &amp;mut self, unit_id: u32, sequence: u32, ability_link: u32, target: Vec2Fixed, target_unit: Option&lt;u32&gt;, channel_end_loop: u32, ) -&gt; bool</code> Hand the post-cast stage to an authored effect/behavior lifetime. The caller supplies the exact expiration loop compiled from GameData. · Вызовы и конструкции <code>contains_key, saturating_add, get_mut, filter, unit_handle, insert</code>
- [L1112](../../../engine/hots-replay-core/src/world.rs#L1112) <code>pub fn World::finish_behavior_channel(&amp;mut self, unit_id: u32, ability_link: u32) -&gt; bool</code> End a channel because its authoritative behavior/effect owner ended. This is a normal graph completion, not a user cancel or external interrupt, so refund/interrupt arrays are intentionally not applied. · Вызовы и конструкции <code>cloned, active_stage_at_loop, remove, get_mut, push_back</code>
- [L1138](../../../engine/hots-replay-core/src/world.rs#L1138) <code>pub fn World::set_unit_ability_cooldown_duration( &amp;mut self, unit_id: u32, ability_link: u32, cooldown_loops: u32, ) -&gt; bool</code> Вызовы и конструкции <code>get_mut</code>
- [L1155](../../../engine/hots-replay-core/src/world.rs#L1155) <code>pub fn World::set_unit_ability_vital_cost( &amp;mut self, unit_id: u32, ability_link: u32, vital_link: u32, amount: Fixed, ) -&gt; bool</code> Вызовы и конструкции <code>get_mut, iter_mut, find, max</code>
- [L1185](../../../engine/hots-replay-core/src/world.rs#L1185) <code>pub fn World::set_unit_ability_cooldown_remaining( &amp;mut self, unit_id: u32, ability_link: u32, remaining_loops: u32, ) -&gt; bool</code> Вызовы и конструкции <code>saturating_add, resource_unit_ids, get_mut, values_mut, filter, is_some_and</code>
- [L1231](../../../engine/hots-replay-core/src/world.rs#L1231) <code>pub fn World::add_unit_ability_cooldown( &amp;mut self, unit_id: u32, ability_link: u32, delta_loops: i32, ) -&gt; bool</code> Вызовы и конструкции <code>saturating_sub, saturating_add, unsigned_abs, set_unit_ability_cooldown_remaining</code>
- [L1253](../../../engine/hots-replay-core/src/world.rs#L1253) <code>pub const fn World::pathing(&amp;self) -&gt; &amp;PathingGrid</code>
- [L1257](../../../engine/hots-replay-core/src/world.rs#L1257) <code>pub fn World::pathing_mut(&amp;mut self) -&gt; &amp;mut PathingGrid</code>
- [L1261](../../../engine/hots-replay-core/src/world.rs#L1261) <code>pub const fn World::fog(&amp;self) -&gt; &amp;FogOfWar</code>
- [L1265](../../../engine/hots-replay-core/src/world.rs#L1265) <code>pub fn World::fog_mut(&amp;mut self) -&gt; &amp;mut FogOfWar</code>
- [L1273](../../../engine/hots-replay-core/src/world.rs#L1273) <code>pub fn World::upsert_static_sight_source(&amp;mut self, id: u64, source: SightSource)</code> Registers a stationary retail visibility emitter without forcing it onto the movement grid. Structures normally occupy their own blocked footprint, so representing them as movable &#96;Unit&#96;s would reject the spawn and silently remove their vision. · Вызовы и конструкции <code>insert</code>
- [L1280](../../../engine/hots-replay-core/src/world.rs#L1280) <code>pub fn World::remove_static_sight_source(&amp;mut self, id: u64) -&gt; Option&lt;SightSource&gt;</code> Вызовы и конструкции <code>remove, is_some</code>
- [L1286](../../../engine/hots-replay-core/src/world.rs#L1286) <code>pub fn World::static_sight_sources(&amp;self) -&gt; impl Iterator&lt;Item = (&amp;u64, &amp;SightSource)&gt;</code>
- [L1290](../../../engine/hots-replay-core/src/world.rs#L1290) <code>pub fn World::reveal_permanent_circle(&amp;mut self, team: u8, center: Vec2Fixed, radius: Fixed)</code> Вызовы и конструкции <code>reveal_permanent_circle</code>
- [L1295](../../../engine/hots-replay-core/src/world.rs#L1295) <code>pub fn World::reveal_permanent_rect(&amp;mut self, team: u8, minimum: Vec2Fixed, maximum: Vec2Fixed)</code> Вызовы и конструкции <code>reveal_permanent_rect</code>
- [L1300](../../../engine/hots-replay-core/src/world.rs#L1300) <code>pub fn World::reveal_permanent_diamond( &amp;mut self, team: u8, center: Vec2Fixed, width: Fixed, height: Fixed, )</code> Вызовы и конструкции <code>reveal_permanent_diamond</code>
- [L1311](../../../engine/hots-replay-core/src/world.rs#L1311) <code>pub fn World::upsert_obstacle(&amp;mut self, obstacle: DynamicObstacle)</code> Вызовы и конструкции <code>upsert_dynamic_obstacle, repath_all_moving_units</code>
- [L1317](../../../engine/hots-replay-core/src/world.rs#L1317) <code>pub fn World::remove_obstacle(&amp;mut self, id: u64)</code> Вызовы и конструкции <code>remove_dynamic_obstacle, is_some, repath_all_moving_units</code>
- [L1324](../../../engine/hots-replay-core/src/world.rs#L1324) <code>pub fn World::queue_command(&amp;mut self, command: ReplayCommand)</code> Вызовы и конструкции <code>command_key, partition_point, insert</code>
- [L1332](../../../engine/hots-replay-core/src/world.rs#L1332) <code>pub fn World::drain_events(&amp;mut self) -&gt; impl Iterator&lt;Item = WorldEvent&gt; + &#x27;_</code> Вызовы и конструкции <code>drain</code>
- [L1336](../../../engine/hots-replay-core/src/world.rs#L1336) <code>pub fn World::step(&amp;mut self, loops: u32)</code> Вызовы и конструкции <code>step_with_effects</code>
- [L1342](../../../engine/hots-replay-core/src/world.rs#L1342) <code>pub fn World::step_with_effects( &amp;mut self, loops: u32, mut run_combat_phase: impl FnMut(&amp;mut Self, CombatTickPhase), )</code> Run the caller&#x27;s combat effects after each world update and record the resulting world state. State owned by the caller is outside this trace. · Вызовы и конструкции <code>advance_ability_charges, apply_commands, regenerate_vitals, run_combat_phase, advance_active_abilities, advance_ability_turns</code>
- [L1371](../../../engine/hots-replay-core/src/world.rs#L1371) <code>pub fn World::state_hash(&amp;self) -&gt; u64</code> Вызовы и конструкции <code>write, to_le_bytes, wrapping_mul, values, copied, map_or</code>
- [L1542](../../../engine/hots-replay-core/src/world.rs#L1542) <code>pub fn World::trace(&amp;self) -&gt; &amp;[TraceSample]</code>
- [L1546](../../../engine/hots-replay-core/src/world.rs#L1546) <code>fn World::apply_commands(&amp;mut self)</code> Вызовы и конструкции <code>front, is_some_and, pop_front, expect, contains_key, remove</code>
- [L1784](../../../engine/hots-replay-core/src/world.rs#L1784) <code>fn World::exit_targeting_after_cast( &amp;mut self, unit_id: u32, sequence: u32, link: u32, target: Vec2Fixed, target_unit: Option&lt;u32&gt;, )</code> Вызовы и конструкции <code>copied, remove, push_back</code>
- [L1807](../../../engine/hots-replay-core/src/world.rs#L1807) <code>fn World::start_move_order(&amp;mut self, unit_id: u32, sequence: u32, target: Vec2Fixed)</code> Вызовы и конструкции <code>is_some_and, end_active_ability, get_mut, find_path_at</code>
- [L1837](../../../engine/hots-replay-core/src/world.rs#L1837) <code>fn World::enqueue_or_start(&amp;mut self, unit_id: u32, order: QueuedOrder)</code> Вызовы и конструкции <code>is_some_and, is_empty, contains_key, get_mut, push_back, start_queued_order</code>
- [L1853](../../../engine/hots-replay-core/src/world.rs#L1853) <code>fn World::start_queued_order(&amp;mut self, unit_id: u32, order: QueuedOrder)</code> Вызовы и конструкции <code>is_some_and, resolve_unit_handle, is_none, begin_unit_target_ability_approach, is_some, begin_ability_turn</code>
- [L1888](../../../engine/hots-replay-core/src/world.rs#L1888) <code>fn World::begin_unit_target_ability_approach( &amp;mut self, unit_id: u32, order: &amp;QueuedOrder, ) -&gt; Option&lt;bool&gt;</code> Вызовы и конструкции <code>copied, unit_handle, zip, length, with_length, filter</code>
- [L1949](../../../engine/hots-replay-core/src/world.rs#L1949) <code>fn World::begin_ability_turn(&amp;mut self, unit_id: u32, order: &amp;QueuedOrder) -&gt; bool</code> Вызовы и конструкции <code>copied, unwrap_or, is_within_degrees, insert, get_mut</code>
- [L1991](../../../engine/hots-replay-core/src/world.rs#L1991) <code>fn World::execute_ability_order( &amp;mut self, unit_id: u32, sequence: u32, link: u32, target: Vec2Fixed, target_unit: Option&lt;u32&gt;, turn_to_target: bool, ) -&gt; bool</code> Вызовы и конструкции <code>contains_key, unwrap_or, cloned, is_some_and, is_some, is_none</code>
- [L2117](../../../engine/hots-replay-core/src/world.rs#L2117) <code>fn World::commit_ability_resource_use(&amp;mut self, unit_id: u32, config: &amp;AbilityConfig)</code> Вызовы и конструкции <code>resource_unit_ids, find_map, values, is_some_and, then_some, flatten</code>
- [L2185](../../../engine/hots-replay-core/src/world.rs#L2185) <code>fn World::end_active_ability( &amp;mut self, unit_id: u32, sequence: u32, reason: AbilityEndReason, preempting: bool, ) -&gt; bool</code> Вызовы и конструкции <code>end_active_ability_checked</code>
- [L2195](../../../engine/hots-replay-core/src/world.rs#L2195) <code>fn World::end_active_ability_checked( &amp;mut self, unit_id: u32, sequence: u32, reason: AbilityEndReason, preempting: bool, validation_failure: bool, ) -&gt; bool</code> Вызовы и конструкции <code>cloned, validation_stage_at_loop, active_stage_at_loop, contains, remove, get_mut</code>
- [L2302](../../../engine/hots-replay-core/src/world.rs#L2302) <code>fn World::advance_active_abilities(&amp;mut self)</code> Вызовы и конструкции <code>keys, copied, is_some_and, active_ability_target_unit, get_mut, expect</code>
- [L2354](../../../engine/hots-replay-core/src/world.rs#L2354) <code>fn World::advance_ability_charges(&amp;mut self)</code> Вызовы и конструкции <code>values, insert, resource_owner_key, filter_map, contains_key, then_some</code>
- [L2443](../../../engine/hots-replay-core/src/world.rs#L2443) <code>fn World::refund_ability_charges(&amp;mut self, unit_id: u32, charge: AbilityChargeConfig, refunded: u32)</code> Вызовы и конструкции <code>resource_unit_ids, find_map, values, then_some, unwrap_or, saturating_add</code>
- [L2488](../../../engine/hots-replay-core/src/world.rs#L2488) <code>fn World::regenerate_vitals(&amp;mut self)</code> Вызовы и конструкции <code>from_int, values_mut, clamp</code>
- [L2500](../../../engine/hots-replay-core/src/world.rs#L2500) <code>fn World::advance_ability_turns(&amp;mut self)</code> Вызовы и конструкции <code>keys, copied, cloned, remove, get_mut, unwrap_or</code>
- [L2567](../../../engine/hots-replay-core/src/world.rs#L2567) <code>fn World::refresh_ability_approaches(&amp;mut self)</code> Вызовы и конструкции <code>values, filter_map, front, let, resolve_unit_handle, zip</code>
- [L2590](../../../engine/hots-replay-core/src/world.rs#L2590) <code>fn World::advance_orders(&amp;mut self)</code> Вызовы и конструкции <code>values_mut, contains_key, front, copied, from_int, back</code>
- [L2688](../../../engine/hots-replay-core/src/world.rs#L2688) <code>fn World::advance_queued_orders(&amp;mut self)</code> Вызовы и конструкции <code>keys, copied, get_mut, is_empty, contains_key, pop_front</code>
- [L2721](../../../engine/hots-replay-core/src/world.rs#L2721) <code>fn World::resolve_dynamic_collisions(&amp;mut self)</code> Вызовы и конструкции <code>keys, copied, let, expect, length, from_raw</code>
- [L2790](../../../engine/hots-replay-core/src/world.rs#L2790) <code>fn World::refresh_fog(&amp;mut self)</code> Вызовы и конструкции <code>values, copied, rebuild_static_visibility, update</code>
- [L2815](../../../engine/hots-replay-core/src/world.rs#L2815) <code>fn World::repath_all_moving_units(&amp;mut self)</code> Вызовы и конструкции <code>values_mut, find_path_at</code>
- [L2834](../../../engine/hots-replay-core/src/world.rs#L2834) <code>fn command_key(command: &amp;ReplayCommand) -&gt; (u32, u8, u32)</code>
- [L2842](../../../engine/hots-replay-core/src/world.rs#L2842) <code>fn config() -&gt; UnitConfig</code> Вызовы и конструкции <code>from_ratio, from_int</code>
- [L2857](../../../engine/hots-replay-core/src/world.rs#L2857) <code>fn move_order_matches_captured_isolated_ground_step()</code> Вызовы и конструкции <code>from_raw, config, spawn, configure_ground_motion, set_recorded_motion, queue_command</code>
- [L2877](../../../engine/hots-replay-core/src/world.rs#L2877) <code>fn identical_command_streams_produce_identical_hashes()</code> Вызовы и конструкции <code>run, spawn, from_ints, config, queue_command, step</code>
- [L2902](../../../engine/hots-replay-core/src/world.rs#L2902) <code>fn state_hash_distinguishes_units_with_different_movement_configurations()</code> Вызовы и конструкции <code>spawn, from_ints, config, state_hash, run, from_int</code>
- [L2916](../../../engine/hots-replay-core/src/world.rs#L2916) <code>fn command_order_is_loop_user_then_sequence()</code> Вызовы и конструкции <code>spawn, from_ints, config, queue_command, step, unit</code>
- [L2944](../../../engine/hots-replay-core/src/world.rs#L2944) <code>fn ability_cost_and_cooldown_are_applied_deterministically()</code> Вызовы и конструкции <code>spawn, from_ints, config, configure_unit_vital, from_int, configure_unit_ability</code>
- [L3038](../../../engine/hots-replay-core/src/world.rs#L3038) <code>fn disabled_ability_rejects_targeting_and_execution_without_spending()</code> Вызовы и конструкции <code>spawn, from_ints, config, configure_unit_vital, from_int, configure_unit_ability</code>
- [L3111](../../../engine/hots-replay-core/src/world.rs#L3111) <code>fn targeting_enter_cancel_and_confirm_emit_ordered_retail_lifecycle_events()</code> Вызовы и конструкции <code>spawn, from_ints, config, configure_unit_ability, queue_command, step</code>
- [L3215](../../../engine/hots-replay-core/src/world.rs#L3215) <code>fn targeted_ability_turns_to_current_target_unit_only_when_authored()</code> Вызовы и конструкции <code>spawn, from_ints, config, configure_unit_ability, queue_command, step</code>
- [L3275](../../../engine/hots-replay-core/src/world.rs#L3275) <code>fn authored_ability_timeline_delays_execution_and_blocks_shift_queue_until_finish()</code> Вызовы и конструкции <code>spawn, from_ints, config, configure_unit_ability, queue_command, step</code>
- [L3388](../../../engine/hots-replay-core/src/world.rs#L3388) <code>fn authored_cancel_stage_refunds_cast_cost_and_applies_cancel_cost()</code> Вызовы и конструкции <code>spawn, from_ints, config, configure_unit_vital, from_int, configure_unit_ability</code>
- [L3474](../../../engine/hots-replay-core/src/world.rs#L3474) <code>fn uninterruptible_stage_rejects_external_interrupt()</code> Вызовы и конструкции <code>spawn, from_ints, config, configure_unit_ability, queue_command, step</code>
- [L3521](../../../engine/hots-replay-core/src/world.rs#L3521) <code>fn effect_cooldown_modification_uses_remaining_game_loops()</code> Вызовы и конструкции <code>spawn, from_ints, config, configure_unit_ability, set_unit_ability_cooldown_remaining, unit_ability</code>
- [L3560](../../../engine/hots-replay-core/src/world.rs#L3560) <code>fn queued_move_keeps_the_existing_route()</code> Вызовы и конструкции <code>spawn, from_ints, config, queue_command, step, unit</code>
- [L3588](../../../engine/hots-replay-core/src/world.rs#L3588) <code>fn queued_ability_executes_between_authored_shift_orders()</code> Вызовы и конструкции <code>spawn, from_ints, config, configure_unit_vital, from_int, configure_unit_ability</code>
- [L3679](../../../engine/hots-replay-core/src/world.rs#L3679) <code>fn movement_updates_and_stop_preserves_facing()</code> Вызовы и конструкции <code>spawn, from_ints, config, queue_command, step, unit</code>
- [L3709](../../../engine/hots-replay-core/src/world.rs#L3709) <code>fn authored_force_displacement_preserves_facing_and_cancel_clears_order()</code> Вызовы и конструкции <code>spawn, from_ints, config, unit, queue_command, step</code>
- [L3734](../../../engine/hots-replay-core/src/world.rs#L3734) <code>fn authored_behavior_channel_owns_progress_and_accepts_channel_cancel()</code> Вызовы и конструкции <code>spawn, from_ints, config, configure_unit_ability, queue_command, step</code>
- [L3804](../../../engine/hots-replay-core/src/world.rs#L3804) <code>fn charge_and_cooldown_pools_share_exact_runtime_state()</code> Вызовы и конструкции <code>spawn, from_ints, config, configure_unit_ability, charged, queue_command</code>
- [L3972](../../../engine/hots-replay-core/src/world.rs#L3972) <code>fn player_location_pools_share_across_owned_units_only()</code> Вызовы и конструкции <code>spawn, from_ints, config, set_unit_player_owner, configure_unit_ability, charged</code>
- [L4059](../../../engine/hots-replay-core/src/world.rs#L4059) <code>fn movement_disable_stops_an_already_active_route()</code> Вызовы и конструкции <code>from_ints, spawn, config, queue_command, step, unit</code>
- [L4085](../../../engine/hots-replay-core/src/world.rs#L4085) <code>fn authored_stationary_turn_finishes_before_ability_spend()</code> Вызовы и конструкции <code>spawn, from_ints, config, configure_unit_vital, from_int, configure_unit_ability</code>
- [L4168](../../../engine/hots-replay-core/src/world.rs#L4168) <code>fn world_approaching_target() -&gt; World</code> Вызовы и конструкции <code>spawn, from_ints, config, configure_unit_vital, from_int, configure_unit_ability</code>
- [L4228](../../../engine/hots-replay-core/src/world.rs#L4228) <code>fn target_entering_range_starts_cast_before_another_move_step()</code> Вызовы и конструкции <code>world_approaching_target, current_unit_order, queued_unit_orders, count, unit, from_ints</code>
- [L4244](../../../engine/hots-replay-core/src/world.rs#L4244) <code>fn approach_drops_target_when_its_slot_is_reused()</code> Вызовы и конструкции <code>world_approaching_target, despawn, spawn, from_ints, config, step</code>
- [L4255](../../../engine/hots-replay-core/src/world.rs#L4255) <code>fn unit_target_ability_approaches_live_target_before_spending_and_casting()</code> Вызовы и конструкции <code>world_approaching_target, displace_unit, from_ints, unit, step, unit_vital</code>
- [L4279](../../../engine/hots-replay-core/src/world.rs#L4279) <code>fn validated_stage_failure_cancels_before_the_started_event_escapes()</code> Вызовы и конструкции <code>spawn, from_ints, config, configure_unit_vital, from_int, configure_unit_ability</code>
- [L4350](../../../engine/hots-replay-core/src/world.rs#L4350) <code>fn terminal_cast_checks_target_before_finish_and_uses_cast_refund()</code> Вызовы и конструкции <code>from_ints, spawn, config, configure_unit_vital, from_int, configure_unit_ability</code>
- [L4411](../../../engine/hots-replay-core/src/world.rs#L4411) <code>fn cancelling_a_refundable_charge_cast_restores_the_shared_pool()</code> Вызовы и конструкции <code>spawn, from_ints, config, configure_unit_ability, from_int, queue_command</code>
- [L4476](../../../engine/hots-replay-core/src/world.rs#L4476) <code>fn blocked_structure_can_provide_team_vision()</code> Вызовы и конструкции <code>set_static_cell, pathing, cell_center, upsert_static_sight_source, from_int, step</code>

## [engine/hots-replay-core/testdata/apply_behavior_98785_snapshot07.txt](../../../engine/hots-replay-core/testdata/apply_behavior_98785_snapshot07.txt)

apply: entries c3c510, regions c3c000:c3d000, snapshot_07: decomp/scripts/call_fixture.py


## [engine/hots-replay-core/testdata/behavior_add_98785_snapshot07.txt](../../../engine/hots-replay-core/testdata/behavior_add_98785_snapshot07.txt)

add: entries a57760, regions a57000:a58000, snapshot_07: decomp/scripts/call_fixture.py


## [engine/hots-replay-core/testdata/buff_stack_98785_snapshot07.txt](../../../engine/hots-replay-core/testdata/buff_stack_98785_snapshot07.txt)

stack: entries c1adf0, regions c1a000:c1c000, snapshot_07: decomp/scripts/call_fixture.py


## [engine/hots-replay-core/testdata/effect_runs_98785_snapshot07.txt](../../../engine/hots-replay-core/testdata/effect_runs_98785_snapshot07.txt)

effect runs 0xb2f150 (effect_run.rs), snapshot_07: decomp/scripts/effect_fixture.py


## [engine/hots-replay-core/testdata/grid_98785_snapshot06.txt](../../../engine/hots-replay-core/testdata/grid_98785_snapshot06.txt)

[сессия sim-host, 2026-12-03] unit grid / unit list fixture, snapshot_06, Base98785


## [engine/hots-replay-core/testdata/native_angle_98785.txt](../../../engine/hots-replay-core/testdata/native_angle_98785.txt)

Текстовые данные и списки проекта


## [engine/hots-replay-core/testdata/natives_98785_snapshot07.txt](../../../engine/hots-replay-core/testdata/natives_98785_snapshot07.txt)

Galaxy natives (galaxy_natives.rs), snapshot_07 loops of the trace: decomp/scripts/native_fixture.py


## [engine/hots-replay-core/testdata/ported_98785.txt](../../../engine/hots-replay-core/testdata/ported_98785.txt)

[сессия sim-host, 2026-12-03] Engine functions (Base98785 RVAs, function entries) whose own code is ported into


## [engine/hots-replay-core/testdata/step_98785_snapshot07.txt](../../../engine/hots-replay-core/testdata/step_98785_snapshot07.txt)

tick skeleton (tick.rs), snapshot_07 of the replay of 2026-11-29: decomp/scripts/step_fixture.py


## [engine/hots-replay-core/testdata/sync_98785_snapshot06.txt](../../../engine/hots-replay-core/testdata/sync_98785_snapshot06.txt)

Base98785, snapshot_06: frames 2..131 of snapshot_host.py --sync-records; columns: see decomp/scripts/sync_fixture.py


## [engine/hots-replay-core/testdata/trigger_98785_snapshot07.txt](../../../engine/hots-replay-core/testdata/trigger_98785_snapshot07.txt)

CTrigger::Logic 0xac0c90 (trigger_logic.rs), snapshot_07: decomp/scripts/trigger_fixture.py
