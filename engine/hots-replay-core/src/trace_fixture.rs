//! [сессия sim-host, 2026-12-03] Test support: the call lists of traced function invocations and the check of every
//! ported function against them in one run.
//!
//! Lines (`decomp/scripts/call_fixture.py`, `effect_fixture.py`, `full_trace_tree.py --fixtures`):
//! `<tag> <loop> <depth> [<entry>] <caller> <site>:<target>[:R][:G] ...` - site = return address of the call inside
//! the function, target = the callee's entry, `:R` / `:G` = the call changed the RNG block / the unit grid.
//!
//! [`full_trace_check`] (test): with `FULL_TRACE_FIXTURES=<folder>` (one `<rva>.txt` per function, written by
//! `full_trace_tree.py <trace> <pe> <report> --ported testdata/ported_98785.txt --fixtures <folder>`) every ported
//! function with a checker is replayed on every invocation of the folder; mismatches are collected, not stopped at,
//! and printed as one table.

/// A call as the trace sees it: (return address, target), image RVAs.
pub type Call = (u32, u32);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TracedCall {
    pub call: Call,
    pub rng: bool,
    pub grid: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub loop_: u32,
    pub depth: u32,
    pub caller: u32,
    pub calls: Vec<TracedCall>,
}

impl Run {
    /// The traced calls without the markers `0:<function>` (a function entered inside a page, `full_trace_tree.py`).
    pub fn call_list(&self) -> Vec<Call> {
        self.calls.iter().filter(|c| c.call.0 != 0).map(|c| c.call).collect()
    }

    /// The calls made by the function's own code (sites in `own`) and the markers of the functions it entered inside
    /// a page; the calls of those (sites outside `own`) are left out.
    pub fn own_calls(&self, own: std::ops::Range<u32>) -> Vec<&TracedCall> {
        self.calls.iter().filter(|c| c.call.0 == 0 || own.contains(&c.call.0)).collect()
    }
}

/// Every line of `text` that starts with `<tag> ` (any tag when `tag` is `None`).
pub fn parse(text: &str, tag: Option<&str>) -> Vec<Run> {
    text.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .filter(|l| tag.is_none_or(|t| l.split_whitespace().next() == Some(t)))
        .map(|line| {
            let parts: Vec<&str> = line.split_whitespace().collect();
            let loop_ = parts[1].parse().unwrap();
            let depth = parts[2].parse().unwrap();
            let heads = parts[3..].iter().take_while(|p| !p.contains(':')).count();
            let caller = u32::from_str_radix(parts[2 + heads], 16).unwrap();
            let calls = parts[3 + heads..]
                .iter()
                .map(|item| {
                    let mut f = item.split(':');
                    let site = u32::from_str_radix(f.next().unwrap(), 16).unwrap();
                    let target = u32::from_str_radix(f.next().unwrap(), 16).unwrap();
                    let marks: Vec<&str> = f.collect();
                    TracedCall { call: (site, target), rng: marks.contains(&"R"), grid: marks.contains(&"G") }
                })
                .collect();
            Run { loop_, depth, caller, calls }
        })
        .collect()
}

/// The port's calls against the traced ones; on a mismatch the first differing position, in hex.
pub fn assert_same_calls(port: &[Call], traced: &[Call]) {
    if port == traced {
        return;
    }
    let at = port.iter().zip(traced).position(|(a, b)| a != b).unwrap_or(port.len().min(traced.len()));
    let show = |c: Option<&Call>| c.map_or("end".to_string(), |c| format!("{:x}:{:x}", c.0, c.1));
    panic!("calls differ at {at} (port {} / trace {} calls): port {} trace {}", port.len(), traced.len(),
           show(port.get(at)), show(traced.get(at)));
}

/// The checkers: (function RVA, name, replay of one invocation - panics on a mismatch).
pub fn checkers() -> Vec<(u32, &'static str, fn(&Run))> {
    vec![
        (0xb2f150, "effect run (effect_run.rs)", |r| {
            crate::effect_run::tests::check_one(r);
        }),
        (0xc3c510, "CEffectApplyBehavior (effect_apply_behavior.rs)", crate::effect_apply_behavior::tests::check_apply),
        (0xa57760, "behavior add (effect_apply_behavior.rs)", |r| {
            crate::effect_apply_behavior::tests::check_add(r);
        }),
        (0xc1adf0, "buff stack (behavior_buff.rs)", crate::behavior_buff::tests::check_stack),
        (0x999550, "unit pass (unit_pass.rs)", crate::unit_pass::tests::check_pass),
        (0x999160, "unit update (unit_update.rs)", crate::unit_update::tests::check_update),
        (0xb927f0, "attack ability tick (unit_weapons.rs)", crate::unit_weapons::tests::check_attack),
        (0xbbce50, "weapons tick (unit_weapons.rs)", crate::unit_weapons::tests::check_weapons),
        (0xc888d0, "weapon tick (weapon_tick.rs)", crate::weapon_tick::tests::check_tick),
        (0xc88740, "attack step (weapon_tick.rs)", crate::weapon_tick::tests::check_attack_step),
        (0xc884e0, "weapon state 4 (weapon_tick.rs)", crate::weapon_tick::tests::check_state_4),
        (0xc88670, "weapon refresh (weapon_tick.rs)", crate::weapon_tick::tests::check_refresh),
        (0xc87480, "weapon search (weapon_tick.rs)", crate::weapon_tick::tests::check_search),
        (0xbdeff0, "weapon chance roll (weapon_tick.rs)", crate::weapon_tick::tests::check_chance),
        (0xbdc9e0, "weapon fire (weapon_fire.rs)", crate::weapon_fire::tests::check_fire),
        (0xc52a40, "CEffectSet (effect_classes.rs)", crate::effect_classes::tests::check_set),
        (0xc52ed0, "CEffectSwitch (effect_classes.rs)", crate::effect_classes::tests::check_switch),
        (0xc45ff0, "CEffectEnumArea (effect_classes.rs)", crate::effect_classes::tests::check_enum_area),
        (0xc45da0, "area units (effect_classes.rs)", crate::effect_classes::tests::check_area_enumerate),
        (0xc4b620, "CEffectLaunchMissile (effect_classes.rs)", crate::effect_classes::tests::check_launch_missile),
        (0xb563d0, "CEffectCreatePersistent (effect_classes.rs)", crate::effect_classes::tests::check_create_persistent),
        (0xc50b40, "CEffectModifyTokenCount (effect_classes.rs)", crate::effect_classes::tests::check_modify_token_count),
        (0xc3c9f0, "CEffectRemoveBehavior (effect_classes.rs)", crate::effect_classes::tests::check_remove_behavior),
        (0xc315b0, "CEffectEnumTrackedUnits (effect_classes.rs)", crate::effect_classes::tests::check_enum_tracked_units),
        (0xc310d0, "CEffectAddTrackedUnit (effect_classes.rs)", crate::effect_classes::tests::check_add_tracked_unit),
        (0xc31340, "CEffectClearTrackedUnits (effect_classes.rs)", crate::effect_classes::tests::check_clear_tracked_units),
        (0xc41270, "CEffectDamage (effect_classes.rs)", crate::effect_classes::tests::check_damage),
        (0xc51c70, "CEffectIssueOrder (effect_classes.rs)", crate::effect_classes::tests::check_issue_order),
        (0xb56470, "CEffectDestroyPersistent (effect_classes.rs)", crate::effect_classes::tests::check_destroy_persistent),
        (0xc3e0e0, "CEffectCreateUnit (effect_classes.rs)", crate::effect_classes::tests::check_create_unit),
        (0xc4c400, "missile launch (unit_create.rs)", crate::unit_create::tests::check_missile_launch),
        (0x996c50, "unit made (unit_create.rs)", crate::unit_create::tests::check_unit_new),
        (0x9b3d10, "unit actor (unit_create.rs)", crate::unit_create::tests::check_unit_actor),
        (0x9badb0, "unit init (unit_create.rs)", crate::unit_create::tests::check_unit_init),
        (0xc19650, "buff refresh (buff_refresh.rs)", crate::buff_refresh::tests::check_refresh),
        (0xc157f0, "buff start (buff_refresh.rs)", crate::buff_refresh::tests::check_start),
        (0xa96180, "behavior effect (behavior_effect.rs)", crate::behavior_effect::tests::check_behavior_effect),
        (0xc16f60, "stack effect 0xc16f60 (behavior_effect.rs)", crate::behavior_effect::tests::check_c16f60),
        (0xc1b620, "stack end (buff_stack_end.rs)", crate::buff_stack_end::tests::check_stack_end),
        (0xa8ed90, "entry walk (entry_list.rs)", crate::entry_list::tests::check_walk),
        (0xa8d710, "entry check (entry_list.rs)", crate::entry_list::tests::check_entry),
        (0xa90e60, "entry pass (entry_list.rs)", crate::entry_list::tests::check_pass),
        (0x204ee00, "effect on unit (galaxy_natives.rs)", crate::galaxy_natives::tests::check_effect_on_unit),
        (0x1ff9020, "VM resume (galaxy_vm_entry.rs)", crate::galaxy_vm_entry::tests::check_resume),
        (0x1ff90f0, "VM call (galaxy_vm_entry.rs)", crate::galaxy_vm_entry::tests::check_call),
        (0x1ff22e0, "VM variadic call (galaxy_vm_entry.rs)", crate::galaxy_vm_entry::tests::check_call_variadic),
        (0x1ff4ab0, "VM call on a thread (galaxy_vm_entry.rs)", crate::galaxy_vm_entry::tests::check_call_with_two),
        (0x1ff4860, "VM thread resume (galaxy_vm_entry.rs)", crate::galaxy_vm_entry::tests::check_resume_thread),
        (0x20dd470, "named event native (trigger_send.rs)", crate::trigger_send::tests::check_send_text),
        (0xbfb7a0, "named event send (trigger_send.rs)", crate::trigger_send::tests::check_send_named),
        (0xbfb130, "named event made (trigger_send.rs)", crate::trigger_send::tests::check_named_event),
        (0xac14c0, "event dispatch (trigger_send.rs)", crate::trigger_send::tests::check_dispatch),
        (0x992580, "unit free (unit_free.rs)", crate::unit_free::tests::check_unit_free),
        (0x9a8520, "grid element (grid_element.rs)", crate::grid_element::tests::check_grid_element),
        (0x978e70, "timer pick (unit_timer.rs)", crate::unit_timer::tests::check_timer),
        (0xa5a570, "behaviors pass (unit_behaviors.rs)", crate::unit_behaviors::tests::check_behaviors_pass),
        (0xc1c7a0, "buff update (buff_update.rs)", crate::buff_update::tests::check_buff_update),
        (0xc1bb60, "buff stack states (buff_stack_state.rs)", crate::buff_stack_state::tests::check_stacks_state),
        (0xa59030, "behaviors taken off (behavior_remove.rs)", crate::behavior_remove::tests::check_remove_behaviors),
        (0xc19a00, "buff stacks taken off (behavior_remove.rs)", crate::behavior_remove::tests::check_remove_stacks),
        (0xc30250, "effect on tracked units (tracked_units.rs)", crate::tracked_units::tests::check_effect_on_tracked),
        (0xb57a70, "persistent start (persistent.rs)", crate::persistent::tests::check_start),
        (0xb58a50, "persistents pass (persistent.rs)", crate::persistent::tests::check_pass),
        (0xb56620, "persistent period effect (persistent.rs)", crate::persistent::tests::check_period_effect),
        (0xb76f60, "angle turn pass (angle_turn.rs)", crate::angle_turn::tests::check_turn_pass),
        (0xc227d0, "angle turn step (angle_turn.rs)", crate::angle_turn::tests::check_turn_step),
        (0xc21cc0, "wanted angle (angle_turn.rs)", crate::angle_turn::tests::check_turn_target),
        (0xb7ff30, "unit move target (move_target.rs)", crate::move_target::tests::check_unit_target),
        (0xc67fe0, "mover target (move_target.rs)", crate::move_target::tests::check_mover_target),
        (0xc675f0, "mover step (move_target.rs)", crate::move_target::tests::check_mover_step),
        (0xc6f2a0, "arc plan (move_target.rs)", crate::move_target::tests::check_arc_plan),
        (0xc8c2e0, "random range (move_target.rs)", crate::move_target::tests::check_random_range),
        (0xb7e790, "unit object start (unit_object_1c8.rs)", crate::unit_object_1c8::tests::check_object_start),
        (0xb3ca40, "unit object launch (unit_object_1c8.rs)", crate::unit_object_1c8::tests::check_object_launch),
        (0xa58ab0, "behaviors event (behavior_value.rs)", crate::behavior_value::tests::check_behaviors_event),
        (0xc39ae0, "value behavior event (behavior_value.rs)", crate::behavior_value::tests::check_value_event),
        (0xc39670, "value behavior queue flush (behavior_value.rs)", crate::behavior_value::tests::check_queue_flush),
        (0xc38f40, "value behavior queue item (behavior_value.rs)", crate::behavior_value::tests::check_queue_item),
        (0xa57ad0, "behavior add with an instance (behavior_adds.rs)", crate::behavior_adds::tests::check_add_with_instance),
        (0x2049310, "behavior add by name (behavior_adds.rs)", crate::behavior_adds::tests::check_add_by_name),
        (0xa40340, "catalog behaviors change (behavior_adds.rs)", crate::behavior_adds::tests::check_catalog_behaviors_change),
        (0x205dfd0, "UnitCreate implementation (unit_create_native.rs)", crate::unit_create_native::tests::check_unit_create),
        (0xb3dfb0, "unit object step (unit_object_step.rs)", crate::unit_object_step::tests::check_object_step),
        (0xb3d7d0, "unit object repeated effect (unit_object_step.rs)", crate::unit_object_step::tests::check_object_repeat),
        (0xb3e030, "unit object check +0x50 (unit_object_step.rs)", crate::unit_object_step::tests::check_object_check),
        (0xb3af10, "unit object effect +0x58 (unit_object_step.rs)", crate::unit_object_step::tests::check_object_effect),
        (0xb3de70, "unit object finish +0x60 (unit_object_step.rs)", crate::unit_object_step::tests::check_object_finish),
        (0xb3b9c0, "unit object effect run (unit_object_step.rs)", crate::unit_object_step::tests::check_run_effect),
        (0x996ac0, "unit pass movement (unit_move_step.rs)", crate::unit_move_step::tests::check_unit_move_pass),
        (0xb80b60, "unit movement step (unit_move_step.rs)", crate::unit_move_step::tests::check_move_step),
        (0xc68570, "mover object step (mover_tick.rs)", crate::mover_tick::tests::check_mover_tick),
        (0xa8e190, "entry run (entry_run.rs)", crate::entry_run::tests::check_entry_run),
        (0xa8e930, "entry run end (entry_run.rs)", crate::entry_run::tests::check_entry_finish),
    ]
}

/// Replays `runs` with `check`; the panics' messages of the failing invocations.
pub fn replay(runs: &[Run], check: fn(&Run)) -> Vec<String> {
    let mut failures = Vec::new();
    for run in runs {
        if let Err(e) = std::panic::catch_unwind(|| check(run)) {
            let text = e
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default();
            failures.push(format!("loop {} depth {} caller {:x}: {}", run.loop_, run.depth, run.caller,
                                  text.lines().map(str::trim).collect::<Vec<_>>().join(" ")));
        }
    }
    failures
}

/// [`replay`] for a checker that also takes the function's RVA.
pub fn replay_with(runs: &[Run], rva: u32, check: fn(&Run, u32)) -> Vec<String> {
    let mut failures = Vec::new();
    for run in runs {
        if let Err(e) = std::panic::catch_unwind(|| check(run, rva)) {
            let text = e.downcast_ref::<String>().cloned().unwrap_or_default();
            failures.push(format!("{rva:x} loop {} depth {}: {}", run.loop_, run.depth, text));
        }
    }
    failures
}

#[test]
fn parse_both_formats() {
    let runs = parse("# x\neffect 8016 1 b2f9a0 b2f1ea:63f900 b2f207:201f7b0:R\ncall 5 0 c3c510 b25c90 c3c667:a57760:R:G\n",
                     None);
    assert_eq!(runs.len(), 2);
    assert_eq!((runs[0].loop_, runs[0].depth, runs[0].caller), (8016, 1, 0xb2f9a0));
    assert_eq!(runs[0].calls[1], TracedCall { call: (0xb2f207, 0x201f7b0), rng: true, grid: false });
    assert_eq!((runs[1].caller, runs[1].calls[0].grid), (0xb25c90, true));
}

/// All ported functions against a folder of call lists from a whole-frame page trace, in one run.
#[test]
fn full_trace_check() {
    let Ok(folder) = std::env::var("FULL_TRACE_FIXTURES") else {
        eprintln!("FULL_TRACE_FIXTURES not set: skipped");
        return;
    };
    let quiet = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let mut table = Vec::new();
    let mut total_failures = 0;
    for (rva, name, check) in checkers() {
        let path = std::path::Path::new(&folder).join(format!("{rva:x}.txt"));
        let Ok(text) = std::fs::read_to_string(&path) else {
            table.push(format!("{rva:>8x}  {name}: no invocations in the trace"));
            continue;
        };
        let runs = parse(&text, None);
        let failures = replay(&runs, check);
        total_failures += failures.len();
        table.push(format!("{rva:>8x}  {name}: {} invocations, {} match, {} differ", runs.len(),
                           runs.len() - failures.len(), failures.len()));
        for f in &failures {
            table.push(format!("            {f}"));
        }
    }
    // checks over the lists of several functions (a step with the lists of the functions it enters)
    let read = |rva: u32| std::fs::read_to_string(std::path::Path::new(&folder).join(format!("{rva:x}.txt"))).ok();
    if let (Some(steps), Some(inner), Some(walks)) = (read(0x9b6860), read(0x9b5c70), read(0xaa6420)) {
        let steps = parse(&steps, None);
        let failures = crate::unit_components::tests::check_all(&steps, &parse(&inner, None), &parse(&walks, None));
        total_failures += failures.len();
        table.push(format!("{:>8x}  components step + 0x9b5c70 + 0xaa6420 (unit_components.rs): {} invocations, {} \
                            match, {} differ", 0x9b6860, steps.len(), steps.len() - failures.len(), failures.len()));
        table.extend(failures.iter().map(|f| format!("            {f}")));
    }
    // the effect class wrappers (one table entry each)
    let (mut runs_n, mut wrapper_failures) = (0, Vec::new());
    for &(_, wrapper, _) in crate::effect_classes::EXECUTE.iter() {
        if let Some(text) = read(wrapper) {
            let runs = parse(&text, None);
            runs_n += runs.len();
            wrapper_failures.extend(replay_with(&runs, wrapper, crate::effect_classes::tests::check_wrapper));
        }
    }
    total_failures += wrapper_failures.len();
    table.push(format!("{:>8}  effect class wrappers (effect_classes.rs): {runs_n} invocations, {} match, {} differ", "b2xxxx",
                       runs_n - wrapper_failures.len(), wrapper_failures.len()));
    table.extend(wrapper_failures.iter().map(|f| format!("            {f}")));
    std::panic::set_hook(quiet);
    println!("full trace check ({folder}):\n{}", table.join("\n"));
    assert_eq!(total_failures, 0, "{}", table.join("\n"));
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
