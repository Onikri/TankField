//! Ability cost registrations, 0xb12100 -> 0xb77ad0 -> 0xb1a800.
//! Ability slots without costs can retire and be reused independently.
use super::{game_time, script_field, StartupWorld};
use hots_replay_core::sync_checksum::subsystems::Input;
use std::collections::BTreeMap;

#[derive(Default, Clone)]
struct Spec {
    link: u16,
    name: String,
    class: String,
    count: usize,
    references: u16,
    charge: bool,
    automatic: bool,
    /// The charges the commands start with (`0xb11ed0` -> `0xaada50`), in command order.
    start: Vec<super::charge_list::Charge>,
    /// The costs at the location Player with the offset of their registration row.
    player: Vec<(usize, PlayerCost)>,
}

/// A cost registered at the location Player (`0xaada50`: `CPlayer+0x1e0` charges, `+0x1f0` cooldowns).
#[derive(Clone)]
pub(super) enum PlayerCost {
    Charge(super::charge_list::Charge),
    Cooldown { link: String, time_start: i32 },
    /// The row order of these commands is not known.
    Unknown,
}

#[derive(Default)]
pub(super) struct Costs {
    by_type: BTreeMap<String, Vec<Spec>>,
    /// The abilities of a unit and the type it was created with. A type change keeps the abilities and only counts
    /// disables (`0x9b9cb0` -> `0xaa65a0` -> `0xaa4610`); they go with the unit (`0xaa5570`).
    owners: BTreeMap<u32, (String, Vec<u32>)>,
    free: Vec<u32>,
    high: u32,
    live: Vec<u32>,
    ticking_attacks: std::collections::BTreeSet<u32>,
    allocations: u32,
    tags: Vec<u32>,
    unsupported: bool,
    /// (player, registration row, cost) of each cost at the location Player, in registration order.
    player_rows: Vec<(u8, u32, PlayerCost)>,
}

impl Costs {
    pub(super) fn layout_summary(world: &StartupWorld, unit_type: &str) -> (bool, usize) {
        match Self::layout(world, unit_type) {
            Some(specs) => (true, specs.len()),
            None => (false, 0),
        }
    }

    fn layout(world: &StartupWorld, unit_type: &str) -> Option<Vec<Spec>> {
        let catalog = &world.script_catalog;
        let order = catalog.link_order.as_ref()?.known_prefix(0);
        let mut layout = BTreeMap::<usize, Spec>::new();
        let mut layers = world.unit_catalog.chain(unit_type).ok()?;
        layers.reverse();
        // Dependencies may expose the same parent array twice. Replaying
        // both appends would undo a child's indexed replacement.
        layers.dedup_by(|a, b| {
            a.id == b.id
                && a.nodes
                    .iter()
                    .filter(|n| {
                        n.path.as_ref() == "AbilArray" || n.path.as_ref() == "BehaviorArray"
                    })
                    .eq(b.nodes.iter().filter(|n| {
                        n.path.as_ref() == "AbilArray" || n.path.as_ref() == "BehaviorArray"
                    }))
        });
        let mut links: Vec<_> = super::ScriptCatalog::array_slots(&layers, "AbilArray")
            .ok()?
            .values()
            .filter_map(|entry| entry.attribute("Link").map(str::to_owned))
            .collect();
        // Repeated unit commands share one reference. A granting behavior
        // acquires its own reference even if the command already exists.
        links.sort_unstable();
        links.dedup();
        // A CBehaviorAbility contributes the commands of its Buttons even
        // when they have no entry in the unit's own AbilArray.
        for entry in super::ScriptCatalog::array_slots(&layers, "BehaviorArray")
            .ok()?
            .values()
        {
            let Some(name) = entry.attribute("Link") else {
                continue;
            };
            if catalog.record_class("behavior", name) != Ok("CBehaviorAbility") {
                continue;
            }
            let (_, behavior) = catalog.record_layers("behavior", name).ok()?;
            for button in super::ScriptCatalog::array_slots(&behavior, "Buttons")
                .ok()?
                .values()
            {
                if let Some((link, _)) = button.attribute("AbilCmd").and_then(|v| v.split_once(','))
                {
                    links.push(link.to_owned());
                }
            }
        }
        for link in links {
            if !catalog.contains("abil", &link)? {
                continue;
            }
            let index = order.iter().position(|v| v.as_ref() == link)?;
            if let Some(spec) = layout.get_mut(&index) {
                spec.references = spec.references.checked_add(1)?;
                continue;
            }
            let (class, layers) = catalog.record_layers("abil", &link).ok()?;
            let value = |path: &str| layers.iter().find_map(|r| script_field(r, path));
            // 0xb77ad0 tests charge and cooldown independently. The
            // supported commands have scalar times and unit-local costs.
            let mut has_charge = false;
            let mut registrations = |field: &str| -> Option<usize> {
                let read = |key: &str| value(&format!("{field}.{key}"));
                let time = |key| game_time(read(key).unwrap_or("0"));
                let cooldown = time("Cooldown.TimeUse")? > 0 || time("Cooldown.TimeStart")? != 0;
                let charge = time("Charge.TimeUse")? != 0
                    || read("Charge.CountUse").unwrap_or("0").parse::<i32>().ok()? != 0;
                has_charge |= charge;
                Some(usize::from(cooldown) + usize::from(charge))
            };
            let count = match class {
                "CAbilEffectTarget" | "CAbilEffectInstant" | "CAbilAugment" | "CAbilMorph" => {
                    registrations("Cost")?
                }
                // Two command slots, not a third one for expiration.
                "CAbilBehavior" => registrations("Cost")? + registrations("OffCost")?,
                "CAbilStop" | "CAbilMove" | "CAbilAttack" | "CAbilQueue" => 0,
                _ => return None,
            };
            // 0xbc1600: an automatic morph ticks (+0x18 |= 0x100, 0xb155e0 counts +0x33); an autocast one is refused.
            let automatic = super::unit_motion::morph::is_automatic(world, &link).ok()?;
            if class == "CAbilMorph" && value("Flags[AutoCast]") == Some("1") {
                return None;
            }
            let start = if has_charge { Self::charges(world, &link, class)? } else { Vec::new() };
            let player = Self::player_costs(world, &link, class, has_charge);
            layout.insert(
                index,
                Spec {
                    player,
                    start,
                    link: index.try_into().ok()?,
                    name: link,
                    references: 1,
                    class: class.to_owned(),
                    count,
                    charge: has_charge,
                    automatic,
                },
            );
        }
        Some(layout.into_values().collect())
    }

    /// The charges of `ability`'s commands. A location other than the unit has its own list, which is refused where the
    /// cost is checked or spent.
    fn charges(world: &StartupWorld, ability: &str, class: &str) -> Option<Vec<super::charge_list::Charge>> {
        use hots_replay_core::catalog_value::{fixed, game_time};
        let catalog = &world.script_catalog;
        let costs: &[&str] = if class == "CAbilBehavior" { &["Cost", "OffCost"] } else { &["Cost"] };
        let mut out = Vec::new();
        for cost in costs {
            let read = |key: &str| catalog.get("abil", ability, &format!("{cost}.Charge.{key}")).ok();
            let charge = super::charge_list::Charge {
                link: catalog.substitute_tokens("abil", ability, read("Link")?),
                location: read("Location")?.to_owned(),
                count_max: fixed(read("CountMax")?)?,
                count_start: fixed(read("CountStart")?)?,
                count_use: fixed(read("CountUse")?)?,
                time_start: game_time(read("TimeStart")?)?,
                time_use: game_time(read("TimeUse")?)?,
            };
            if charge.location == "Unit" {
                out.push(charge);
            }
        }
        Some(out)
    }

    /// The rows of one ability are its charge (first, when it has one) and then the cooldowns of `Cost` and
    /// `OffCost`, as `payload` lists them.
    fn player_costs(world: &StartupWorld, ability: &str, class: &str, has_charge: bool) -> Vec<(usize, PlayerCost)> {
        use hots_replay_core::catalog_value::{fixed, game_time};
        let catalog = &world.script_catalog;
        let costs: &[&str] = if class == "CAbilBehavior" { &["Cost", "OffCost"] } else { &["Cost"] };
        let mut out = Vec::new();
        let mut row = usize::from(has_charge);
        for (index, cost) in costs.iter().enumerate() {
            let read = |key: &str| catalog.get("abil", ability, &format!("{cost}.{key}")).ok();
            let time = |key: &str| game_time(read(key).unwrap_or("0")).unwrap_or(0);
            let link = |key: &str| read(key).map(|link| catalog.substitute_tokens("abil", ability, link)).unwrap_or_default();
            let number = |key: &str| read(key).and_then(fixed).unwrap_or(0);
            let count_use = number("Charge.CountUse");
            if time("Charge.TimeUse") != 0 || count_use != 0 {
                if read("Charge.Location") == Some("Player") {
                    let charge = super::charge_list::Charge {
                        link: link("Charge.Link"),
                        location: "Player".into(),
                        count_max: number("Charge.CountMax"),
                        count_start: number("Charge.CountStart"),
                        count_use,
                        time_start: time("Charge.TimeStart"),
                        time_use: time("Charge.TimeUse"),
                    };
                    out.push((0, if index == 0 { PlayerCost::Charge(charge) } else { PlayerCost::Unknown }));
                }
            }
            if time("Cooldown.TimeUse") > 0 || time("Cooldown.TimeStart") != 0 {
                if read("Cooldown.Location") == Some("Player") {
                    out.push((row, PlayerCost::Cooldown { link: link("Cooldown.Link"), time_start: time("Cooldown.TimeStart") }));
                }
                row += 1;
            }
        }
        out
    }

    /// The player's cost registrations, in order; `None` once a slot could not be followed.
    pub(super) fn player_rows(&self) -> Option<&[(u8, u32, PlayerCost)]> {
        (!self.unsupported).then_some(&self.player_rows[..])
    }

    fn register(&mut self, world: &StartupWorld, owner: u32, kind: &str) -> Option<()> {
        if !self.by_type.contains_key(kind) {
            self.by_type
                .insert(kind.to_owned(), Self::layout(world, kind)?);
        }
        let mut handles = Vec::new();
        for spec in &self.by_type[kind] {
            let tag = if let Some(recycled) = self.free.pop() {
                recycled
            } else {
                if self.high >= 1 << 14 {
                    return None;
                }
                let tag = (self.high << 18) | 1;
                self.high += 1;
                tag
            };
            handles.push(tag);
            self.live.push(tag);
            self.allocations = self.allocations.checked_add(1)?;
            self.tags.extend(std::iter::repeat(tag).take(spec.count));
        }
        self.owners.insert(owner, (kind.to_owned(), handles));
        Some(())
    }

    pub(super) fn remove(&mut self, owner: u32) {
        self.ticking_attacks.remove(&owner);
        if let Some((_, handles)) = self.owners.remove(&owner) {
            self.live.retain(|t| !handles.contains(t));
            for tag in handles.into_iter().rev() {
                if self.tags.contains(&tag) || tag & 0x3ffff >= 0x3fffe {
                    self.unsupported = true;
                    return;
                }
                self.free.push(tag + 1);
            }
        }
    }

    /// The abilities of the units created since the last call, in creation order. The engine allocates them when it
    /// creates the unit (`0xa40340`), so a unit a trigger creates after the unit pass has them in that loop's pool.
    pub(super) fn register_new(&mut self, world: &StartupWorld, pool: &mut super::unit_pool::UnitPool) {
        for owner in std::mem::take(&mut pool.new_ability_owners) {
            if self.unsupported {
                break;
            }
            let Some(unit) = pool.get(owner) else {
                self.unsupported = true;
                break;
            };
            let (kind, player) = (unit.unit_type.clone(), unit.owner);
            if self.register(world, owner, &kind).is_none() {
                self.unsupported = true;
                break;
            }
            // Each new ability (0xb13d60, 0xb12870) adds, removes and re-adds its count.
            for spec in &self.by_type[&kind] {
                for _ in 0..3 {
                    pool.tech_event("abil", &spec.name);
                }
            }
            if player < 16 {
                for (&tag, spec) in self.owners[&owner].1.iter().zip(&self.by_type[&kind]) {
                    let first = self.tags.iter().position(|&t| t == tag).unwrap_or(0);
                    for (offset, cost) in &spec.player {
                        self.player_rows.push((player, (first + offset) as u32, cost.clone()));
                    }
                }
            }
            let abilities = self.by_type[&kind].len() as u16;
            let unit = pool.get_mut(owner).expect("registered unit");
            unit.tech_abilities = abilities;
            let charges = unit.charges.get_or_insert_with(Default::default);
            for charge in self.by_type[&kind].iter().flat_map(|spec| &spec.start) {
                charges.start(charge);
            }
        }
    }

    pub(super) fn update(
        &mut self,
        world: &StartupWorld,
        pool: &mut super::unit_pool::UnitPool,
        tick: u32,
    ) {
        self.register_new(world, pool);
        // 0x9b5370 -> 0xb8ecf0 starts the mobile turret's attack tick
        // during acquisition. 0xb927f0 keeps it active while a turret exists.
        for &owner in self.owners.keys() {
            let Some(unit) = pool.get(owner) else {
                continue;
            };
            if tick < unit.update_from
                || unit.turret_fidgets.is_empty()
                || !unit.is_alive()
                || self.ticking_attacks.contains(&owner)
                || unit.modified("DisableWeapons")
            {
                continue;
            }
            if world.unit_flag(&unit.unit_type, "Movable") == Ok(true) {
                let acquire =
                    world
                        .script_catalog
                        .get("Unit", &unit.unit_type, "DefaultAcquireLevel");
                if matches!(acquire, Ok("Offensive" | "Defensive" | "2" | "3")) {
                    self.ticking_attacks.insert(owner);
                }
            }
        }
    }

    // 0xb10c30 dispatches to the concrete ability serializer after the
    // slot header. Startup uses point moves and otherwise idle commands.
    fn payload(
        spec: &Spec,
        player: u8,
        disabled: i8,
        (locks, disables): (u8, u16),
        script_disabled: bool,
        ticking: bool,
        first: usize,
        target: Option<[i32; 3]>,
    ) -> Option<Vec<u8>> {
        let mut out = Vec::new();
        let [lo, hi] = spec.link.to_le_bytes();
        out.extend([lo, hi, player]);
        let flags = 0x23u32
            | (u32::from(ticking) << 7)
            | (u32::from(script_disabled) << 3)
            | (u32::from(spec.class == "CAbilAugment") << 6)
            | (u32::from(spec.automatic) << 8);
        out.extend(flags.to_le_bytes());
        // 0xb110c0: +0x31 suppression, +0x32 locks, +0x33, +0x34 disables (u16).
        out.extend([
            lo,
            hi,
            player,
            disabled as u8,
            locks,
            u8::from(ticking || spec.automatic || matches!(spec.class.as_str(), "CAbilQueue" | "CAbilBehavior")),
        ]);
        out.extend(disables.to_le_bytes());
        out.extend(spec.references.to_le_bytes());
        // 0xb19ba0: charge and cooldown are separately terminated lists.
        for i in 0..spec.count {
            if i == usize::from(spec.charge) {
                out.extend(0u32.to_le_bytes());
            }
            out.extend((((first + i) as u32) << 20 | 1).to_le_bytes());
        }
        if spec.count == usize::from(spec.charge) {
            out.extend(0u32.to_le_bytes());
        }
        out.extend([0; 6]);
        let key = |out: &mut Vec<u8>| {
            out.extend(super::data_table::key_hash(b"").to_le_bytes());
            out.extend(u16::MAX.to_le_bytes());
        };
        match spec.class.as_str() {
            "CAbilStop" => {}
            // 0xc017e0 / 0xc04710: command state, initial level and player.
            "CAbilAugment" | "CAbilBehavior" => {
                out.extend(0u32.to_le_bytes());
                out.extend(u32::from(spec.class == "CAbilAugment").to_le_bytes());
                out.push(player);
            }
            "CAbilMove" => {
                let [x, y, z] = target.unwrap_or_default();
                super::xray_words::write_location(&mut out, [x, y, z], None, target.is_some());
                out.push(u8::from(target.is_some()));
            }
            "CAbilAttack" => {
                for v in [
                    0,
                    hots_replay_core::unit_weapons::NO_TARGET_6C,
                    0,
                    0,
                    4096,
                    4096,
                    4096,
                ] {
                    out.extend(v.to_le_bytes());
                }
                super::xray_words::write_location(&mut out, [0; 3], None, false);
            }
            "CAbilQueue" => {
                out.extend([0; 4]);
                key(&mut out);
                out.extend([0; 8]);
            }
            "CAbilMorph" => {
                out.extend([0; 4]);
                out.push(player);
            }
            "CAbilEffectTarget" | "CAbilEffectInstant" => {
                out.extend([0; 4]);
                out.push(player);
                out.extend([0; 8]);
                key(&mut out);
            }
            _ => return None,
        }
        Some(out)
    }

    /// The tag of the unit's ability `name` (`0xaa5040`), `None` when it has none.
    pub(super) fn tag_of(&self, unit: u32, name: &str) -> Option<u32> {
        let (kind, handles) = self.owners.get(&unit)?;
        handles.iter().zip(self.by_type.get(kind)?).find(|(_, spec)| spec.name == name).map(|(&tag, _)| tag)
    }

    pub(super) fn emit_abilities(
        &self,
        units: &super::unit_pool::UnitPool,
        disabled: &std::collections::BTreeSet<(u32, String)>,
        motion: Option<&super::unit_motion::Motion>,
        mut emit: impl FnMut(Input<'_>),
    ) -> Option<()> {
        use hots_replay_core::sync_checksum::subsystems::{Field, Pool, Slot};
        if self.unsupported || self.tags.len() >= 4096 {
            return None;
        }
        let mut data = vec![Vec::new(); self.high as usize];
        for (&owner, (kind, handles)) in &self.owners {
            let order = motion.and_then(|m| m.command_point(owner));
            let unit = units.get(owner)?;
            for (&tag, spec) in handles.iter().zip(&self.by_type[kind]) {
                let first = if spec.count == 0 {
                    0
                } else {
                    self.tags.iter().position(|&t| t == tag)?
                };
                let script_disabled = disabled.contains(&(owner, spec.name.clone()));
                let suppression =
                    i8::from(script_disabled).wrapping_add(unit.ability_suppression(&spec.name, &spec.class));
                let target = order
                    .filter(|(name, _)| *name == spec.name)
                    .map(|(_, point)| point);
                let counts = (
                    unit.ability_locks.get(&spec.name).copied().unwrap_or(0),
                    unit.ability_disables.get(&spec.name).copied().unwrap_or(0),
                );
                data[(tag >> 18) as usize] = Self::payload(
                    spec,
                    unit.owner,
                    suppression,
                    counts,
                    script_disabled,
                    // 0xb927f0 / 0xb8ecf0: +0x18 bit 7 while a turret exists or the weapon mask +0x88 is not 0.
                    spec.class == "CAbilAttack"
                        && (self.ticking_attacks.contains(&owner) || !unit.active_weapons.is_empty()),
                    first,
                    target,
                )?;
            }
        }
        if std::env::var_os("TANK_DBG_ABIL").is_some() { for (o,(k,h)) in &self.owners { for (t,sp) in h.iter().zip(&self.by_type[k]) { eprintln!("TMPABIL {o} {k}:{}:{} {} {}", *t >> 18, data.len(), sp.name, data[(*t >> 18) as usize].iter().map(|b| format!("{b:02x}")).collect::<String>()); } } }
        let mut slots: Vec<_> = data
            .iter()
            .map(|b| Slot {
                tag: 0,
                links: [u16::MAX; 2],
                payload: Field::Bytes(b),
            })
            .collect();
        let index = |t: &u32| (t >> 18) as u16;
        let mut head = [u16::MAX; 4];
        let mut tail = [0; 4];
        for (k, list) in [(0, &self.live), (2, &self.free)] {
            head[k] = list.last().map_or(u16::MAX, index);
            tail[k] = list.len() as u16;
            for (i, &tag) in list.iter().enumerate() {
                let slot = &mut slots[index(&tag) as usize];
                slot.tag = if k == 0 { tag } else { tag ^ (u32::MAX << 18) };
                slot.links = [
                    list.get(i.wrapping_sub(1)).map_or(u16::MAX, index),
                    list.get(i + 1).map_or(u16::MAX, index),
                ];
            }
        }
        let pool = Pool {
            limit: self.high,
            slots: &slots,
            head,
            tail,
            count: self.allocations,
        };
        emit(Input::Pool64(&pool, 0));
        Some(())
    }
    pub(super) fn emit(&self, mut emit: impl FnMut(Input<'_>)) {
        if self.unsupported || self.tags.len() >= 4096 {
            return;
        }
        let n = self.tags.len() as u32;
        let mut rows = Vec::with_capacity(self.tags.len());
        for (i, &tag) in self.tags.iter().enumerate() {
            let i = i as u32;
            let next = if i + 1 < n { i + 1 } else { u32::MAX };
            rows.push(([(i << 20) | 1, i.wrapping_sub(1), next], [1, tag]));
        }
        let meta = [
            n.wrapping_sub(1),
            u32::MAX,
            u32::MAX,
            u32::MAX,
            n,
            n,
            0,
            0,
            0,
        ];
        emit(Input::Pool110(n, &rows, &meta));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_serializes_order_height_and_script_flag_separately() {
        let spec = Spec {
            class: "CAbilMove".into(),
            references: 1,
            link: 24,
            ..Default::default()
        };
        let target = Some([100, 200, -73]);
        let from_script = Costs::payload(&spec, 5, 1, (0, 0), true, false, 0, target).unwrap();
        let from_buff = Costs::payload(&spec, 5, 1, (0, 0), false, false, 0, target).unwrap();
        assert_eq!(from_script[3] ^ from_buff[3], 8);
        assert_eq!(&from_script[7..], &from_buff[7..]);
        assert_eq!(from_script[10], 1);
        assert_eq!(&from_script[42..46], &(-73i32).to_le_bytes());
        assert_eq!(&from_script[54..], &[31, 0, 0, 1]);
    }

    #[test]
    fn costs_are_two_terminated_lists_even_with_two_cooldowns() {
        let mut spec = Spec {
            class: "CAbilBehavior".into(),
            references: 2,
            count: 2,
            ..Default::default()
        };
        let words = |s: &Spec| {
            Costs::payload(s, 1, 0, (0, 0), false, false, 3, None).unwrap()[17..33]
                .chunks_exact(4)
                .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
                .collect::<Vec<_>>()
        };
        assert_eq!(words(&spec), [0, 0x300001, 0x400001, 0]);
        spec.charge = true;
        assert_eq!(words(&spec), [0x300001, 0, 0x400001, 0]);
    }

    #[test]
    fn charge_and_cooldown_register_separate_rows_for_one_owner() {
        let world = super::super::StartupWorld::empty_for_test();
        let mut costs = Costs::default();
        costs.by_type.insert(
            "Caster".into(),
            vec![
                Spec::default(),
                Spec {
                    count: 2,
                    ..Default::default()
                },
            ],
        );
        costs.register(&world, 1, "Caster").unwrap();
        let mut seen = false;
        costs.emit(|input| {
            let Input::Pool110(limit, slots, meta) = input else {
                panic!()
            };
            assert_eq!(limit, 2);
            assert_eq!(slots[0], ([1, u32::MAX, 1], [1, 0x40001]));
            assert_eq!(slots[1], ([0x100001, 0, u32::MAX], [1, 0x40001]));
            assert_eq!(meta[0], 1);
            assert_eq!(&meta[4..6], &[2, 2]);
            seen = true;
        });
        assert!(seen);
        costs.remove(1);
        costs.emit(|_| panic!("retired cost slot must withhold the word"));
    }

    #[test]
    fn recycled_abilities_keep_their_generation() {
        let world = super::super::StartupWorld::empty_for_test();
        let mut costs = Costs::default();
        costs
            .by_type
            .insert("Empty".into(), vec![Spec::default(); 2]);
        costs.by_type.insert(
            "Caster".into(),
            vec![
                Spec {
                    count: 1,
                    ..Default::default()
                };
                3
            ],
        );
        costs.register(&world, 1, "Empty").unwrap();
        costs.remove(1);
        costs.register(&world, 2, "Caster").unwrap();
        assert_eq!(costs.tags, [2, 0x40002, 0x80001]);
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
