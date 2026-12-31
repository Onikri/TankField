use hots_import::gameplay_catalog::ResolvedGameplayRecord;
use hots_replay_core::{
    AbilityResourceScope, AbilityTimingStage, CommandKind, Fixed, FogCell, Unit, Vec2Fixed, World,
    LOOPS_PER_SECOND,
};
use std::{
    collections::HashSet,
    sync::{Mutex, OnceLock},
};

pub(crate) type Outcome = Result<bool, &'static str>;

pub(crate) struct Validator<'a> {
    pub record: &'a ResolvedGameplayRecord,
    pub world: &'a World,
    pub scalar: for<'r> fn(&'r ResolvedGameplayRecord, &str) -> Option<&'r str>,
    pub link: fn(&str) -> u32,
    pub compare_int: fn(i32, i32, &str) -> bool,
    pub compare_float: fn(f32, f32, &str) -> bool,
    pub select_unit: &'a dyn Fn(&str, Option<&str>) -> Option<u32>,
    pub select_location: &'a dyn Fn(&str, Option<&str>) -> Option<Vec2Fixed>,
}

impl Validator<'_> {
    fn field(&self, field: &str) -> Option<&str> {
        (self.scalar)(self.record, field).filter(|value| !value.is_empty())
    }

    fn comparison(&self) -> Result<&str, &'static str> {
        let compare = self.field("Compare").unwrap_or("EQ");
        if ["EQ", "NE", "LT", "LE", "GT", "GE"]
            .iter()
            .any(|operator| compare.eq_ignore_ascii_case(operator))
        {
            Ok(compare)
        } else {
            Err("unsupported Compare operator")
        }
    }

    fn expected<T: std::str::FromStr>(&self, default: T) -> Result<T, &'static str> {
        self.field("Value").map_or(Ok(default), |value| {
            value.parse().map_err(|_| "Value is not a numeric literal")
        })
    }

    fn integer(&self, actual: i32) -> Outcome {
        Ok((self.compare_int)(actual, self.expected(0)?, self.comparison()?))
    }

    fn number(&self, actual: f32) -> Outcome {
        let expected = self.expected(0.0_f32)?;
        if !expected.is_finite() {
            return Err("Value is not finite");
        }
        Ok((self.compare_float)(actual, expected, self.comparison()?))
    }

    pub fn flag(&self, field: &str, default: bool) -> Result<bool, &'static str> {
        match self.field(field) {
            None => Ok(default),
            Some(value) if value == "1" || value.eq_ignore_ascii_case("true") => Ok(true),
            Some(value) if value == "0" || value.eq_ignore_ascii_case("false") => Ok(false),
            _ => Err("unsupported boolean field value"),
        }
    }

    fn reference(&self, path: &str) -> Result<Option<&str>, &'static str> {
        if self
            .record
            .scalar(path, "History")
            .is_some_and(|value| !value.is_empty() && !value.eq_ignore_ascii_case("Unknown"))
        {
            return Err("effect history selector is unavailable");
        }
        Ok(self.record.scalar(path, "Effect").filter(|value| !value.is_empty()))
    }

    fn unit(&self, path: &str, default: &str) -> Result<Option<&Unit>, &'static str> {
        let effect = self.reference(path)?;
        let selector = self.field(path).unwrap_or(default);
        if !["Caster", "CasterUnit", "Origin", "Source", "SourceUnit", "Target", "TargetUnit", "TargetOuter"]
            .iter()
            .any(|supported| selector.eq_ignore_ascii_case(supported))
        {
            return Err("unit selector is unavailable");
        }
        let id = (self.select_unit)(selector, effect);
        if id.is_none() && effect.is_some() {
            return Err("referenced effect unit is unavailable");
        }
        Ok(id.and_then(|id| self.world.unit(id)))
    }

    pub fn with_unit(&self, evaluate: impl FnOnce(&Unit) -> Outcome) -> Outcome {
        if let Some(unit) = self.unit("WhichUnit", "Target")? {
            evaluate(unit)
        } else {
            Ok(false)
        }
    }

    fn location(&self, path: &str, default: &str) -> Result<Option<Vec2Fixed>, &'static str> {
        let reference = self.reference(path)?;
        let point = (self.select_location)(self.field(path).unwrap_or(default), reference);
        if point.is_none() && reference.is_some() {
            return Err("referenced effect location is unavailable");
        }
        Ok(point)
    }

    pub fn order_queue(&self, unit: &Unit) -> Outcome {
        if self.field("AbilCmdIndex").is_some_and(|value| value != "0") {
            return Err("order command index is unavailable");
        }
        if ["RequiredCmdFlags", "ExcludedCmdFlags"].iter().any(|path| {
            self.record.nodes_at(path).any(|node| {
                node.attribute("removed") != Some("1")
                    && node.attribute("value") != Some("0")
            })
        }) {
            return Err("order command flags are unavailable");
        }
        let filter = self.order_filter(unit)?;
        let matches = |order: &CommandKind| -> Outcome {
            if !filter.matches(order) {
                return Ok(false);
            }
            let selector = self.field("Target").unwrap_or("Unknown");
            if selector.eq_ignore_ascii_case("Unknown") {
                return Ok(true);
            }
            let (point, target_unit) = match order {
                CommandKind::Move { target } => (*target, None),
                CommandKind::Ability { target, target_unit, .. } => (*target, *target_unit),
                _ => return Err("order target is unavailable"),
            };
            if selector.eq_ignore_ascii_case("TargetUnitOrPoint") {
                if let Some(unit_id) = (self.select_unit)("TargetUnit", self.reference("Target")?) {
                    return Ok(target_unit == Some(unit_id));
                }
                return Ok(target_unit.is_none() && self.location("Target", "TargetPoint")? == Some(point));
            }
            if selector.eq_ignore_ascii_case("TargetPoint") {
                return Ok(target_unit.is_none() && self.location("Target", "TargetPoint")? == Some(point));
            }
            let selected = self.unit("Target", "TargetUnit")?;
            Ok(selected.is_some_and(|unit| target_unit == Some(unit.id)))
        };
        let mut found = false;
        if self.flag("Queued", false)? {
            for order in self.world.queued_unit_orders(unit.id) {
                if matches(&order)? {
                    found = true;
                    break;
                }
            }
        } else if let Some(order) = self.world.current_unit_order(unit.id) {
            found = matches(&order)?;
        }
        Ok(found == self.flag("Find", true)?)
    }

    pub fn order_count(&self, unit: &Unit) -> Outcome {
        let filter = self.order_filter(unit)?;
        let head = self.world.current_unit_order(unit.id).is_some_and(|order| filter.matches(&order));
        let pending = self
            .world
            .queued_unit_orders(unit.id)
            .filter(|order| filter.matches(order))
            .count();
        self.integer(i32::try_from(pending.saturating_add(usize::from(head))).unwrap_or(i32::MAX))
    }

    fn order_filter(&self, unit: &Unit) -> Result<OrderFilter, &'static str> {
        let Some(ability) = self.field("AbilLink") else {
            return Ok(OrderFilter::Any);
        };
        if ability.eq_ignore_ascii_case("move") {
            return Ok(OrderFilter::Move);
        }
        let link = (self.link)(ability);
        if self.world.unit_ability(unit.id, link).is_none() {
            return Err("order ability is not modeled for this unit");
        }
        Ok(OrderFilter::Ability(link))
    }

    pub fn charge_used(&self, unit: &Unit) -> Outcome {
        if self.field("Behavior").is_some() || self.field("Unit").is_some() {
            return Err("non-ability charge pool is unavailable");
        }
        let scope = match self.field("Location") {
            Some(value) if value.eq_ignore_ascii_case("Unit") => Some(AbilityResourceScope::Unit),
            Some(value) if value.eq_ignore_ascii_case("Player") => Some(AbilityResourceScope::Player),
            None => None,
            _ => return Err("unsupported charge pool scope"),
        };
        let configured = self.field("Ability").and_then(|ability| {
            self.world.unit_ability(unit.id, (self.link)(ability))
        });
        let pool = self.field("ChargeLink").map(self.link);
        let selected_balance = configured.and_then(|state| {
            let charge = state.config.charge?;
            if pool.is_some_and(|pool| pool != charge.pool_link)
                || scope.is_some_and(|scope| scope != charge.scope)
            {
                return None;
            }
            Some((charge.maximum, state.charge_count?))
        });
        let (maximum, remaining) = selected_balance
            .or_else(|| self.world.unit_charge_pool_balance(unit.id, pool?, scope?))
            .ok_or("ability charge pool is unavailable or ambiguous")?;
        let used = maximum.checked_sub(remaining).ok_or("invalid ability charge balance")?;
        self.integer(i32::try_from(used).map_err(|_| "used charge count exceeds i32")?)
    }

    pub fn speed(&self, unit: &Unit) -> Outcome {
        if self.field("Type").is_some_and(|kind| !kind.eq_ignore_ascii_case("Current")) {
            return Err("retail speed modifier is unavailable");
        }
        // World velocity is displacement per loop. GameData thresholds
        // express current movement in map units per second.
        self.number(fixed_to_f32(unit.velocity.length()) * LOOPS_PER_SECOND as f32)
    }

    pub fn behavior_duration(
        &self,
        expire_loops: impl Iterator<Item = Option<u32>>,
        has_token: bool,
    ) -> Outcome {
        let now = self.world.game_loop();
        let mut durations = expire_loops.filter(|expiry| expiry.is_none_or(|expiry| expiry > now));
        let Some(first) = durations.next() else {
            if has_token {
                return Err("behavior token has no remaining-duration state");
            }
            return self.flag("SucceedIfUnitLacksBehavior", false);
        };
        if durations.any(|duration| duration != first) {
            return Err("retail selection among multiple behavior expiries is unknown");
        }
        let Some(expiry) = first else {
            return self.flag("SucceedIfBehaviorLacksDuration", false);
        };
        self.number((expiry - now) as f32 / LOOPS_PER_SECOND as f32)
    }

    pub fn compare_field(&self, unit: &Unit) -> Outcome {
        if self.field("Field").is_some_and(|field| field.eq_ignore_ascii_case("Radius")) {
            self.number(fixed_to_f32(unit.config.radius))
        } else {
            Err("effective CUnit field is unavailable")
        }
    }

    pub fn ability_stage(&self, unit: &Unit) -> Outcome {
        let stage = match self.field("AbilityStage").map(str::to_ascii_lowercase).as_deref() {
            Some("prep") => AbilityTimingStage::Prep,
            Some("cast") => AbilityTimingStage::Cast,
            Some("channel") => AbilityTimingStage::Channel,
            Some("outro") => AbilityTimingStage::Outro,
            Some("finish") => AbilityTimingStage::Finish,
            _ => return Err("ability stage is unavailable"),
        };
        let active = self.world.active_ability_timing(unit.id);
        let ability_link = self.field("Ability").map(self.link);
        let matches = active.is_some_and(|timing| {
            ability_link.is_none_or(|link| timing.ability_link == link)
                && self.world.active_ability_validation_stage(unit.id) == Some(stage)
        });
        match self.comparison()? {
            compare if compare.eq_ignore_ascii_case("EQ") => Ok(matches),
            compare if compare.eq_ignore_ascii_case("NE") => Ok(!matches),
            _ => Err("ordering of ability stages is unverified"),
        }
    }

    pub fn behavior_state(&self, active: impl FnOnce(&str) -> bool) -> Outcome {
        let state = self.field("BehaviorState").ok_or("behavior state is missing")?;
        if !["OrdersPaused", "Undetectable"]
            .iter()
            .any(|supported| state.eq_ignore_ascii_case(supported))
        {
            return Err("behavior state is unavailable");
        }
        Ok(active(state) == self.flag("Enabled", false)?)
    }

    pub fn cliff_level(&self, level_at: impl FnOnce(Vec2Fixed) -> Option<u16>) -> Outcome {
        if self.field("OtherLocation").is_some_and(|value| !value.eq_ignore_ascii_case("Unknown")) {
            return Err("relative cliff-level comparison is unverified");
        }
        let Some(point) = self.location("WhichLocation", "TargetPoint")? else {
            return Ok(false);
        };
        let level = level_at(point).ok_or("map cliff levels are unavailable")?;
        self.integer(i32::from(level))
    }

    pub fn ability(&self, unit: &Unit) -> Outcome {
        if self.field("AbilClass").is_some_and(|class| !class.eq_ignore_ascii_case("CAbilUnknown")) {
            return Err("ability class lookup is unavailable");
        }
        let link = self.field("AbilLink").ok_or("ability link is missing")?;
        Ok(self.world.unit_ability(unit.id, (self.link)(link)).is_some() == self.flag("Find", false)?)
    }

    pub fn vision(&self) -> Outcome {
        let Some(player_unit) = self.unit("WhichPlayer", "Caster")? else {
            return Ok(false);
        };
        let Some(point) = self.location("WhichLocation", "TargetPoint")? else {
            return Ok(false);
        };
        let (x, y) = self.world.pathing().world_to_cell(point);
        let visible = self.world.fog().cell(player_unit.team, x, y) == FogCell::Visible;
        Ok(visible == self.flag("Find", true)?)
    }

    pub fn pathing(&self, unit: &Unit) -> Outcome {
        Ok(unit.planned_path().next().is_some() == self.flag("Find", false)?)
    }

    pub fn pathable(&self, unit: &Unit) -> Outcome {
        let Some(goal) = self.location("WhichLocation", "TargetPoint")? else {
            return Ok(false);
        };
        // The runtime pathfinder can snap an obstructed destination.
        // Require a path to the authored point itself.
        let path = self.world.pathing().find_path_at(
            unit.position,
            goal,
            unit.config.radius,
            unit.config.collision_plane,
            self.world.game_loop(),
        );
        Ok((path.last() == Some(&goal)) == self.flag("Find", false)?)
    }
}

enum OrderFilter {
    Any,
    Move,
    Ability(u32),
}

impl OrderFilter {
    fn matches(&self, order: &CommandKind) -> bool {
        match self {
            Self::Any => !matches!(order, CommandKind::Stop),
            Self::Move => matches!(order, CommandKind::Move { .. }),
            Self::Ability(expected) => matches!(order, CommandKind::Ability { link, .. } if link == expected),
        }
    }
}

fn fixed_to_f32(value: Fixed) -> f32 {
    value.raw() as f32 / Fixed::SCALE as f32
}

pub(crate) fn unsupported(record: &ResolvedGameplayRecord, reason: &'static str) -> bool {
    static REPORTED: OnceLock<Mutex<HashSet<(String, String, &'static str)>>> = OnceLock::new();
    let key = (record.class.to_ascii_lowercase(), record.id.to_ascii_lowercase(), reason);
    let should_report = REPORTED
        .get_or_init(Mutex::default)
        .lock()
        .map_or(true, |mut reported| reported.insert(key));
    if should_report {
        crate::write_runtime_log(&format!(
            "[GAMEPLAY] effect_unsupported_validator class={} id={} reason={reason}",
            record.class, record.id,
        ));
    }
    false
}
