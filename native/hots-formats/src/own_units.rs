//! What a map of ours has beside the game's own units: a decorated fir boss, a dragon frozen in ice that flies along
//! the lanes, gifts one carries to an altar, a frost about the heroes of a side, day and night. Models, sounds, warnings and what freezes are the
//! installed game's, named and never copied; the numbers follow those of the game's own bosses (`JungleGraveGolem...`, `UnderworldBoss...`) and of
//! Arthas's call of Sindragosa (`ArthasSummonSindragosa...`).
use std::fmt::Write;

#[path = "winter.rs"]
pub(crate) mod winter;

/// The boss as he stands at his camp, and as he goes along a lane with who has taken him.
pub const ENT: [&str; 2] = ["TankFieldEntDefender", "TankFieldEntLaner"];
pub const DRAGON: &str = "TankFieldDragon";
pub const GIFT: &str = "TankFieldGift";
pub const ALTAR: &str = "TankFieldAltar";
/// So many gifts an altar shows about itself.
pub const MOST_GIFTS: usize = 6;

/// The catalogs of a map of ours: its member's name and what stands in it, without the frame around it.
pub fn catalogs() -> Vec<(&'static str, String)> {
    catalogs_for(None)
}

/// `town`: the catalog that leads the names of the town's buildings to a set of ours.
pub(crate) fn catalogs_for(town: Option<&str>) -> Vec<(&'static str, String)> {
    let mut actors = actors();
    let mut models = MODELS.to_owned();
    winter::compose(&mut models, &mut actors, town);
    vec![
        ("UnitData", UNITS.to_owned()),
        ("AbilData", ABILITIES.to_owned()),
        ("BehaviorData", BEHAVIORS.to_owned()),
        ("EffectData", effects()),
        ("MoverData", MOVERS.to_owned()),
        ("ActorData", actors),
        ("ModelData", models),
    ]
}
/// How these are called, by the language of the game.
pub fn names(russian: bool) -> String {
    let all = [
        (ENT[0], "Хранительница Зимнего Покрова", "Winter Veil Guardian"),
        (ENT[1], "Хранительница Зимнего Покрова", "Winter Veil Guardian"),
        (DRAGON, "Синдрагоса", "Sindragosa"),
        (GIFT, "Подношение", "Offering"),
        (ALTAR, "Ледяной алтарь", "Altar of Ice"),
    ];
    let mut out: String = all.iter().map(|(id, ru, en)| format!("Unit/Name/{id}={}\r\n", if russian { ru } else { en })).collect();
    out += if russian { "Behavior/Name/TankFieldChill=Стужа\r\nBehavior/Tooltip/TankFieldChill=Враги рядом замедлены.\r\nBehavior/Name/TankFieldCarries=Подношение\r\n" } else { "Behavior/Name/TankFieldChill=Hoarfrost\r\nBehavior/Tooltip/TankFieldChill=Enemies nearby are slowed.\r\nBehavior/Name/TankFieldCarries=Offering\r\n" };
    out
}

const UNITS: &str = r#"    <CUnit id="TankFieldEntDefender" parent="StormBossMercDefenderParent">
        <LifeStart value="16000"/>
        <LifeMax value="16000"/>
        <AbilArray Link="TankFieldEntToys"/>
        <AbilArray Link="TankFieldEntRoots"/>
        <BehaviorArray Link="GraveGolemDefenderScaling"/>
        <BehaviorArray Link="TankFieldEntToysScan"/>
        <BehaviorArray Link="TankFieldEntRootsScan"/>
        <WeaponArray Link="JungleOgreKingDefender"/>
        <KillXP value="750"/>
    </CUnit>
    <CUnit id="TankFieldEntLaner" parent="StormBossMercLanerParent">
        <LifeStart value="19000"/>
        <LifeMax value="19000"/>
        <AbilArray Link="TankFieldEntToys"/>
        <AbilArray Link="TankFieldEntRoots"/>
        <BehaviorArray Link="GraveGolemLanerScaling"/>
        <BehaviorArray Link="TankFieldEntToysScan"/>
        <BehaviorArray Link="TankFieldEntRootsScan"/>
        <WeaponArray Link="JungleOgreKingLaner"/>
    </CUnit>
    <CUnit id="TankFieldEntToyPresent" parent="MISSILE_INVULNERABLE"/>
    <CUnit id="TankFieldEntToyCane" parent="MISSILE_INVULNERABLE"/>
    <CUnit id="TankFieldEntToyDoll" parent="MISSILE_INVULNERABLE"/>
    <CUnit id="TankFieldDragon">
        <FlagArray index="Uncommandable" value="1"/>
        <FlagArray index="Unselectable" value="1"/>
        <FlagArray index="Untargetable" value="1"/>
        <FlagArray index="Uncloakable" value="1"/>
        <FlagArray index="Invulnerable" value="1"/>
        <FlagArray index="VisionTestCenterOnly" value="1"/>
        <FlagArray index="Unstoppable" value="1"/>
        <FogVisibility value="Visible"/>
        <PlaneArray index="Air" value="1"/>
        <Response value="Nothing"/>
        <Attributes index="ImmuneToAOE" value="1"/>
        <Attributes index="NoMinionAggro" value="1"/>
        <Attributes index="ImmuneToSkillshots" value="1"/>
        <Attributes index="ImmuneToFriendlyAbilities" value="1"/>
        <Mover value="Fly"/>
        <Height value="9.9"/>
        <Speed value="18"/>
        <Acceleration value="24"/>
        <StationaryTurningRate value="240"/>
        <TurningRate value="240"/>
        <Sight value="8"/>
        <Radius value="1.5"/>
        <AbilArray Link="stop"/>
        <AbilArray Link="move"/>
    </CUnit>
    <CUnit id="TankFieldGift">
        <FlagArray index="Unselectable" value="1"/>
        <FlagArray index="Uncommandable" value="1"/>
        <FlagArray index="Untargetable" value="1"/>
        <FlagArray index="Invulnerable" value="1"/>
        <FlagArray index="Unstoppable" value="1"/>
        <FogVisibility value="Visible"/>
        <PlaneArray index="Ground" value="1"/>
        <Response value="Nothing"/>
        <Sight value="3"/>
        <Radius value="0.5"/>
        <BehaviorArray Link="ImmunetoStasisBehavior"/>
        <Attributes index="ImmuneToAOE" value="1"/>
        <Attributes index="NoMinionAggro" value="1"/>
        <Attributes index="ImmuneToSkillshots" value="1"/>
        <Attributes index="ImmuneToFriendlyAbilities" value="1"/>
    </CUnit>
    <CUnit id="TankFieldAltar" parent="TankFieldGift">
        <FlagArray index="Movable" value="0"/>
        <FlagArray index="Turnable" value="0"/>
        <Radius value="1.25"/>
    </CUnit>
"#;
const ABILITIES: &str = r#"    <CAbilEffectInstant id="TankFieldEntToys">
        <Effect value="TankFieldEntToysPersistent"/>
        <Flags index="RequireTargetVision" value="0"/>
        <Cost>
            <Cooldown TimeUse="13"/>
        </Cost>
        <AutoCastFilters value="-;-"/>
        <FinishTime value="0.5"/>
        <UninterruptibleArray index="Cast" value="1"/>
        <UninterruptibleArray index="Channel" value="1"/>
        <UninterruptibleArray index="Finish" value="1"/>
        <SetLastTarget value="Attack"/>
        <CmdButtonArray index="Execute" DefaultButtonFace="GraveGolemBindingRoots"/>
    </CAbilEffectInstant>
    <CAbilEffectInstant id="TankFieldEntRoots">
        <Effect value="TankFieldEntRootsPersistent"/>
        <Flags index="RequireTargetVision" value="0"/>
        <Cost>
            <Cooldown TimeUse="16"/>
        </Cost>
        <AutoCastFilters value="-;-"/>
        <FinishTime value="0.5"/>
        <UninterruptibleArray index="Cast" value="1"/>
        <UninterruptibleArray index="Channel" value="1"/>
        <UninterruptibleArray index="Finish" value="1"/>
        <SetLastTarget value="Attack"/>
        <CmdButtonArray index="Execute" DefaultButtonFace="GraveGolemMegaStun"/>
    </CAbilEffectInstant>
"#;
/// As `GraveGolemBindingRootsCastScan...` and `GraveGolemMegaStunCastScan`: the mind of the camps casts for the game's own bosses alone.
const BEHAVIORS: &str = r#"    <CBehaviorBuff id="TankFieldEntToysScan">
        <Period value="0.25"/>
        <InitialEffect value="TankFieldEntToysSearch"/>
        <PeriodicEffect value="TankFieldEntToysSearch"/>
        <DisableValidatorArray value="CasterInCombat"/>
    </CBehaviorBuff>
    <CBehaviorBuff id="TankFieldEntRootsScan">
        <Period value="0.25"/>
        <InitialEffect value="TankFieldEntRootsSearch"/>
        <PeriodicEffect value="TankFieldEntRootsSearch"/>
        <DisableValidatorArray value="CasterInCombat"/>
    </CBehaviorBuff>
    <CBehaviorBuff id="TankFieldEntBusy">
        <Duration value="4.5"/>
        <InfoFlags index="Hidden" value="1"/>
        <Modification>
            <BehaviorLinkDisableArray value="TankFieldEntToysScan"/>
            <BehaviorLinkDisableArray value="TankFieldEntRootsScan"/>
        </Modification>
    </CBehaviorBuff>
    <CBehaviorBuff id="TankFieldEntRooted" parent="StormRoot">
        <Duration value="2"/>
        <InitialEffect value="TankFieldEntRootsDamage"/>
        <Face value="GraveGolemBindingRoots"/>
    </CBehaviorBuff>
    <CBehaviorBuff id="TankFieldCarries">
        <InfoIcon value="Assets\Textures\storm_ui_minimapicon_raventribute.dds"/>
        <RemoveValidatorArray value="TargetNotDead"/>
    </CBehaviorBuff>
    <CBehaviorBuff id="TankFieldChill">
        <Alignment value="Positive"/>
        <Duration value="30"/>
        <Period value="0.25"/>
        <InitialEffect value="TankFieldChillSearch"/>
        <PeriodicEffect value="TankFieldChillSearch"/>
        <DisplayDuration index="Self" value="1"/>
        <DisplayDuration index="Ally" value="1"/>
        <DisplayDuration index="Enemy" value="1"/>
        <InfoIcon value="Assets\Textures\storm_ui_icon_Arthas_FrosenTempest.dds"/>
    </CBehaviorBuff>
    <CBehaviorBuff id="TankFieldChillHero" parent="StormSlowParent">
        <Duration value="0.75"/>
        <Modification>
            <UnifiedMoveSpeedFactor value="-0.15"/>
        </Modification>
    </CBehaviorBuff>
    <CBehaviorBuff id="TankFieldChillOther" parent="StormSlowParent">
        <Duration value="0.75"/>
        <Modification>
            <UnifiedMoveSpeedFactor value="-0.25"/>
        </Modification>
    </CBehaviorBuff>
"#;
const MOVERS: &str = r#"    <CMoverMissile id="TankFieldEntToyMover">
        <MotionPhases>
            <Driver value="Ballistic"/>
            <Acceleration value="1000"/>
            <Gravity value="12"/>
            <ThrowBandYaw value="-360,-360,-360,-360"/>
            <ThrowBandPitch value="-360,-360,-360,-360"/>
            <YawPitchRoll value="720"/>
            <FlightTime value="1,-1"/>
        </MotionPhases>
    </CMoverMissile>
"#;
/// Two staggered pentagons. Each throw crosses to the opposite side of the crown.
const TOYS: [([f32; 2], &str); 10] = [
    ([3.100, 0.000], "Present"),
    ([-5.600, 0.000], "Cane"),
    ([0.958, 2.948], "Doll"),
    ([-1.730, -5.326], "Present"),
    ([-2.508, 1.822], "Cane"),
    ([4.530, -3.292], "Doll"),
    ([-2.508, -1.822], "Present"),
    ([4.530, 3.292], "Cane"),
    ([0.958, -2.948], "Doll"),
    ([-1.730, 5.326], "Present"),
];
/// How far the roots reach, one ring after another.
const RINGS: [f32; 3] = [3.0, 5.0, 7.0];
const DAMAGE: &str = r#"        <AttributeFactor index="Minion" value="1"/>
        <AttributeFactor index="Merc" value="1"/>
        <AttributeFactor index="Structure" value="1"/>
        <AttributeFactor index="Summoned" value="1"/>
        <AttributeFactor index="MapCreature" value="1"/>
"#;
fn effects() -> String {
    let mut out = String::new();
    let order = |out: &mut String, name: &str, target: &str, filters: &str, radius: f32| {
        let _ = write!(
            out,
            r#"    <CEffectEnumArea id="TankFieldEnt{name}Search">
        <SearchFilters value="{filters}"/>
        <AreaArray MaxCount="1" Effect="TankFieldEnt{name}Order">
            <Radius value="{radius}"/>
        </AreaArray>
        <MaxCount value="1"/>
        <TargetSorts RequestCount="1" RequestPercentage="1">
            <SortArray value="TSHeroic"/>
        </TargetSorts>
    </CEffectEnumArea>
    <CEffectIssueOrder id="TankFieldEnt{name}Order">
        <WhichUnit Value="Caster"/>
        <Abil value="TankFieldEnt{name}"/>
        <Player Value="Caster"/>
        <Target Value="{target}"/>
    </CEffectIssueOrder>
"#
        );
    };
    order(&mut out, "Toys", "TargetUnitOrPoint", "Visible;Player,Ally,Neutral,Structure,Missile,Item,Stasis,Dead,Invulnerable", 7.0);
    order(&mut out, "Roots", "TargetUnitOrPoint", "Visible;Player,Ally,Neutral,Structure,Missile,Item,Stasis,Dead,Invulnerable", 4.5);
    out += r#"    <CEffectApplyBehavior id="TankFieldEntBusyApply">
        <WhichUnit Value="Caster"/>
        <Behavior value="TankFieldEntBusy"/>
    </CEffectApplyBehavior>
    <CEffectSet id="TankFieldEntBusySet">
        <EffectArray value="SummonedBossSuppressAttackApplyBehavior"/>
        <EffectArray value="TankFieldEntBusyApply"/>
    </CEffectSet>
    <CEffectSet id="TankFieldEntShakes"/>
"#;
    // he shakes, and one toy after another flies off
    let periods: String = std::iter::once("0.75").chain(TOYS.iter().skip(1).map(|_| "0.125")).map(|x| format!("        <PeriodicPeriodArray value=\"{x}\"/>\n")).collect();
    let offsets: String = TOYS.iter().map(|([x, y], _)| format!("        <PeriodicOffsetArray X=\"{x}\" Y=\"{y}\"/>\n")).collect();
    let throws: String = TOYS.iter().map(|(_, toy)| format!("        <PeriodicEffectArray value=\"TankFieldEntThrow{toy}\"/>\n")).collect();
    let _ = write!(
        out,
        "    <CEffectCreatePersistent id=\"TankFieldEntToysPersistent\">\n        <WhichLocation Value=\"CasterPoint\"/>\n        <PeriodCount value=\"{}\"/>\n{periods}{offsets}{throws}        <PeriodicValidator value=\"CasterNotDead\"/>\n        <InitialEffect value=\"TankFieldEntBusySet\"/>\n        <ExpireDelay value=\"0.9\"/>\n        <AINotifySettings AreaEffect=\"TankFieldEntToyArea\">\n            <Flags index=\"HurtsEnemy\" value=\"1\"/>\n        </AINotifySettings>\n    </CEffectCreatePersistent>\n",
        TOYS.len()
    );
    for toy in ["Present", "Cane", "Doll"] {
        let _ = write!(
            out,
            r#"    <CEffectLaunchMissile id="TankFieldEntThrow{toy}">
        <AmmoUnit value="TankFieldEntToy{toy}"/>
        <Movers Link="TankFieldEntToyMover"/>
        <ImpactLocation Value="TargetPoint"/>
        <ImpactEffect value="TankFieldEntToyArea"/>
    </CEffectLaunchMissile>
"#
        );
    }
    let _ = write!(
        out,
        r#"    <CEffectEnumArea id="TankFieldEntToyArea">
        <SearchFilters value="-;Player,Ally,Neutral,ImmuneToAOE,Structure,Missile,Item,Stasis,Dead,Hidden,Invulnerable"/>
        <AreaArray Effect="TankFieldEntToyDamage">
            <Radius value="1.4"/>
        </AreaArray>
    </CEffectEnumArea>
    <CEffectDamage id="TankFieldEntToyDamage" parent="StormSpell">
        <Amount value="150"/>
{DAMAGE}    </CEffectDamage>
    <CEffectDamage id="TankFieldEntRootsDamage" parent="StormSpell">
        <Amount value="350"/>
{DAMAGE}    </CEffectDamage>
    <CEffectApplyBehavior id="TankFieldEntRootsApply">
        <Behavior value="TankFieldEntRooted"/>
    </CEffectApplyBehavior>
"#
    );
    // he digs himself in; then the roots go out from him, ring by ring
    let mut rings = String::new();
    for (k, radius) in RINGS.iter().enumerate() {
        let k = k + 1;
        rings += &format!("        <PeriodicEffectArray value=\"TankFieldEntRing{k}\"/>\n");
        let many = 4 * k + 3;
        let around: String = (0..many)
            .map(|n| {
                let turn = std::f32::consts::TAU * (n as f32 + 0.5 * (k % 2) as f32) / many as f32;
                format!("        <PeriodicOffsetArray X=\"{:.2}\" Y=\"{:.2}\"/>\n", turn.cos() * (radius - 1.0), turn.sin() * (radius - 1.0))
            })
            .collect();
        let _ = write!(
            out,
            r#"    <CEffectSet id="TankFieldEntRing{k}">
        <EffectArray value="TankFieldEntRing{k}Area"/>
        <EffectArray value="TankFieldEntRing{k}Shows"/>
    </CEffectSet>
    <CEffectEnumArea id="TankFieldEntRing{k}Area">
        <ImpactLocation Value="CasterPoint"/>
        <SearchFilters value="-;Player,Ally,Neutral,ImmuneToAOE,Structure,Missile,Item,Stasis,Dead,Hidden,Invulnerable"/>
        <AreaArray Effect="TankFieldEntRootsApply">
            <Radius value="{radius}"/>
        </AreaArray>
    </CEffectEnumArea>
    <CEffectCreatePersistent id="TankFieldEntRing{k}Shows">
        <WhichLocation Value="CasterPoint"/>
        <PeriodCount value="{many}"/>
        <PeriodicPeriodArray value="0"/>
        <PeriodicEffectArray value="TankFieldEntRootGrows"/>
{around}    </CEffectCreatePersistent>
"#
        );
    }
    let _ = write!(
        out,
        r#"    <CEffectSet id="TankFieldEntRootGrows"/>
    <CEffectCreatePersistent id="TankFieldEntRootsPersistent">
        <WhichLocation Value="CasterUnit"/>
        <Flags index="Channeled" value="1"/>
        <PeriodCount value="{}"/>
        <PeriodicPeriodArray value="1.5"/>
        <PeriodicPeriodArray value="0.3125"/>
        <PeriodicPeriodArray value="0.3125"/>
{rings}        <PeriodicValidator value="CasterNotDead"/>
        <InitialEffect value="TankFieldEntBusySet"/>
        <ExpireDelay value="1.25"/>
        <TimeScaleSource Value="Caster"/>
        <AINotifySettings AreaEffect="TankFieldEntRing{}Area">
            <Flags index="HurtsEnemy" value="1"/>
        </AINotifySettings>
    </CEffectCreatePersistent>
    <CEffectEnumArea id="TankFieldChillSearch">
        <ImpactLocation Value="CasterUnit"/>
        <SearchFilters value="-;Player,Ally,Neutral,Structure,Missile,Item,Stasis,Dead,Hidden,Invulnerable"/>
        <AreaArray Effect="TankFieldChillSwitch">
            <Radius value="4.5"/>
        </AreaArray>
    </CEffectEnumArea>
    <CEffectSwitch id="TankFieldChillSwitch">
        <CaseArray Validator="TargetIsHero" Effect="TankFieldChillHeroApply"/>
        <CaseDefault value="TankFieldChillOtherApply"/>
    </CEffectSwitch>
    <CEffectApplyBehavior id="TankFieldChillHeroApply">
        <Behavior value="TankFieldChillHero"/>
    </CEffectApplyBehavior>
    <CEffectApplyBehavior id="TankFieldChillOtherApply">
        <Behavior value="TankFieldChillOther"/>
    </CEffectApplyBehavior>
    <CEffectSet id="TankFieldDragonBreath"/>
"#,
        RINGS.len(),
        RINGS.len()
    );
    out
}
const MODELS: &str = r#"    <CModel id="TankFieldEnt" parent="Unit">
        <Model value="Assets\Doodads\Storm_Doodad_WCAV_SnowTree\Storm_Doodad_WCAV_SnowTree_00.m3"/>
        <ScaleMax X="1.600000" Y="1.600000" Z="1.600000"/>
        <ScaleMin X="1.600000" Y="1.600000" Z="1.600000"/>
        <Radius value="2.500000"/>
        <SelectionRadius value="2.000000"/>
    </CModel>
    <CModel id="TankFieldEntToyPresent" parent="MissileFX">
        <Model value="Assets\Doodads\Storm_Doodad_WinterVeil2016_PresentStack\Storm_Doodad_WinterVeil2016_PresentStack_00.m3"/>
        <ScaleMax X="0.900000" Y="0.900000" Z="0.900000"/>
        <ScaleMin X="0.700000" Y="0.700000" Z="0.700000"/>
    </CModel>
    <CModel id="TankFieldEntToyCane" parent="MissileFX">
        <Model value="Assets\Doodads\Storm_Doodad_WinterVeil2016_CandyCane\Storm_Doodad_WinterVeil2016_CandyCane_01.m3"/>
        <ScaleMax X="0.600000" Y="0.600000" Z="0.600000"/>
        <ScaleMin X="0.600000" Y="0.600000" Z="0.600000"/>
    </CModel>
    <CModel id="TankFieldEntToyDoll" parent="MissileFX">
        <Model value="Assets\Doodads\Storm_Doodad_OWEvent_Doll\Storm_Doodad_OWEvent_Doll.m3"/>
        <ScaleMax X="0.900000" Y="0.900000" Z="0.900000"/>
        <ScaleMin X="0.900000" Y="0.900000" Z="0.900000"/>
    </CModel>
    <CModel id="TankFieldEntRoot" parent="OneShotSpellFX">
        <Model value="Assets\Effects\Storm_Effect_KingsCrest_GraveGolem_Entangle_Impact\Storm_Effect_KingsCrest_GraveGolem_Entangle_Impact.m3"/>
    </CModel>
    <CModel id="TankFieldEntToysWarning" parent="PersistentSpellFX">
        <Model value="Assets\UI\Cursors\Storm_UI_AOECursor_Fantasy_TeamColor\Storm_UI_AOECursor_Fantasy_TeamColor.m3"/>
        <ScaleMax X="7.000000" Y="7.000000" Z="7.000000"/>
        <ScaleMin X="7.000000" Y="7.000000" Z="7.000000"/>
    </CModel>
    <CModel id="TankFieldEntRootsWarning" parent="PersistentSpellFX">
        <Model value="Assets\UI\Cursors\Storm_UI_AOECursor_Fantasy_TeamColor\Storm_UI_AOECursor_Fantasy_TeamColor.m3"/>
        <ScaleMax X="7.700000" Y="7.700000" Z="7.700000"/>
        <ScaleMin X="7.700000" Y="7.700000" Z="7.700000"/>
    </CModel>
    <CModel id="TankFieldDragon" parent="Unit">
        <Model value="Assets\Effects\Storm_Effect_Arthas_Base_Sindragosa\Storm_Effect_Arthas_Base_Sindragosa.m3"/>
        <ScaleMax X="1.650000" Y="1.650000" Z="1.650000"/>
        <ScaleMin X="1.650000" Y="1.650000" Z="1.650000"/>
        <Radius value="4.000000"/>
    </CModel>
    <CModel id="TankFieldDragonIce" parent="PersistentSpellFX">
        <Model value="Assets\Effects\Storm_FX_MeiOW_Base_IceBlock\Storm_FX_MeiOW_Base_IceBlock.m3"/>
        <ScaleMax X="4.200000" Y="4.200000" Z="3.650000"/>
        <ScaleMin X="4.200000" Y="4.200000" Z="3.650000"/>
    </CModel>
    <CModel id="TankFieldGift" parent="Unit">
        <Model value="Assets\Doodads\Storm_Doodad_WinterVeil2016_PresentStack\Storm_Doodad_WinterVeil2016_PresentStack_03.m3"/>
        <ScaleMax X="1.500000" Y="1.500000" Z="1.500000"/>
        <ScaleMin X="1.500000" Y="1.500000" Z="1.500000"/>
    </CModel>
    <CModel id="TankFieldGiftIce" parent="PersistentSpellFX">
        <Model value="Assets\Effects\Storm_FX_MeiOW_Base_IceBlock\Storm_FX_MeiOW_Base_IceBlock.m3"/>
        <ScaleMax X="0.620000" Y="0.620000" Z="0.650000"/>
        <ScaleMin X="0.620000" Y="0.620000" Z="0.650000"/>
    </CModel>
    <CModel id="TankFieldAltar" parent="Unit">
        <Model value="Assets\Doodads\Storm_Doodad_WCAV_MercCampSlab\Storm_Doodad_WCAV_MercCampSlab.m3"/>
    </CModel>
"#;
/// Who digs himself in goes down in so many steps, and comes up in as many.
const DEPTHS: usize = 6;
const DEPTH: f32 = 1.5;
fn actors() -> String {
    let mut out = String::new();
    for k in 1..=DEPTHS {
        let _ = write!(out, "    <CActorSiteOpLocalOffset id=\"TankFieldDepth{k}\">\n        <LocalOffset Z=\"{:.3}\"/>\n    </CActorSiteOpLocalOffset>\n", -DEPTH * k as f32 / DEPTHS as f32);
    }
    let on = |out: &mut String, terms: &str, send: &str| {
        let _ = writeln!(out, "        <On Terms=\"{terms}\" Send=\"{send}\"/>");
    };
    // The fir mesh has only wind loops. Move the entire actor (including
    // decorations) instead of asking the model for missing walk/attack clips.
    for (name, x, y, z) in [
        ("RiseLeft", -0.07, 0.0, 0.12), ("RiseRight", 0.07, 0.0, 0.12),
        ("WindUp", 0.0, 0.18, 0.11), ("Strike", 0.0, -0.38, -0.08),
    ] {
        let _ = writeln!(out, r#"    <CActorSiteOpLocalOffset id="TFFir{name}"><LocalOffset X="{x}" Y="{y}" Z="{z}"/></CActorSiteOpLocalOffset>"#);
    }
    for (k, unit) in ENT.into_iter().enumerate() {
        let _ = writeln!(out, "    <CActorUnit id=\"{unit}\" parent=\"StormCreepStandard\" unitName=\"{unit}\">");
        on(&mut out, "ActorCreation", "AnimPlay Stand Stand PlayForever 0.000000 -1.000000 1.000000 AsTimeScale");
        on(&mut out, "UnitMovementUpdate.*.Walk", "TimerSet 0.125000 StepLeft");
        for (now, offset, next) in [
            ("StepLeft", " TFFirRiseLeft", "PlantLeft"), ("PlantLeft", "", "StepRight"),
            ("StepRight", " TFFirRiseRight", "PlantRight"), ("PlantRight", "", "StepLeft"),
        ] {
            let when = format!("TimerExpired; TimerName {now}");
            on(&mut out, &when, &format!("HostSiteOpsSet ::Host{offset}"));
            on(&mut out, &when, &format!("TimerSet 0.187500 {next}"));
            for stop in ["UnitMovementUpdate.*.Stand", "WeaponStart.*.AttackStart", "Effect.TankFieldEntToysPersistent.Start", "Effect.TankFieldEntRootsPersistent.Start"] {
                on(&mut out, stop, &format!("TimerKill {now}"));
            }
        }
        on(&mut out, "UnitMovementUpdate.*.Stand", "HostSiteOpsSet ::Host");
        on(&mut out, "WeaponStart.*.AttackStart", "HostSiteOpsSet ::Host TFFirWindUp");
        on(&mut out, "WeaponStart.*.AttackStart", "TimerSet 0.187500 FirStrike");
        on(&mut out, "TimerExpired; TimerName FirStrike", "HostSiteOpsSet ::Host TFFirStrike");
        on(&mut out, "TimerExpired; TimerName FirStrike", "TimerSet 0.125000 FirRecover");
        on(&mut out, "TimerExpired; TimerName FirRecover", "HostSiteOpsSet ::Host");
        for cast in ["Effect.TankFieldEntToysPersistent.Start", "Effect.TankFieldEntRootsPersistent.Start"] {
            on(&mut out, cast, "TimerKill FirStrike");
            on(&mut out, cast, "TimerKill FirRecover");
        }
        on(&mut out, "ActorCreation", "StatusSet Shakes 0");
        on(&mut out, "ActorCreation", "StatusSet Depth 0");
        // the toys: he shakes all over
        on(&mut out, "Effect.TankFieldEntToysPersistent.Start", "StatusSet Shakes 30");
        on(&mut out, "Effect.TankFieldEntToysPersistent.Start", "TimerSet 0.062500 Shake");
        on(&mut out, "Effect.TankFieldEntToysPersistent.Start", "Create TankFieldEntShakeSound");
        on(&mut out, "TimerExpired; TimerName Shake; !IsStatus Shakes 0", "HostSiteOpsSet ::Host {SOpRandomPointEarthquake SOpRandomPointEarthquakeRotation}");
        on(&mut out, "TimerExpired; TimerName Shake; !IsStatus Shakes 0", "TimerSet 0.062500 Shake");
        on(&mut out, "TimerExpired; TimerName Shake; IsStatus Shakes 0", "HostSiteOpsSet ::Host");
        on(&mut out, "TimerExpired; TimerName Shake; !IsStatus Shakes 0", "StatusDecrement Shakes");
        // the roots: down into the ground, and up again when they have grown
        for step in 1..=DEPTHS {
            on(&mut out, "Effect.TankFieldEntRootsPersistent.Start", &format!("TimerSet {:.4} Down{step}", 0.125 * step as f32 + 0.125));
            on(&mut out, &format!("TimerExpired; TimerName Down{step}"), &format!("HostSiteOpsSet ::Host TankFieldDepth{step}"));
            on(&mut out, "Effect.TankFieldEntRootsPersistent.Stop", &format!("TimerSet {:.4} Up{step}", 0.0625 * step as f32));
            on(&mut out, &format!("TimerExpired; TimerName Up{step}"), &if step == DEPTHS { "HostSiteOpsSet ::Host".to_owned() } else { format!("HostSiteOpsSet ::Host TankFieldDepth{}", DEPTHS - step) });
        }
        if k == 0 {
            on(&mut out, "Behavior.JungleCreepPassive.Off", "Create Merc_GraveGolem_Vox_Aggro");
            on(&mut out, "Behavior.JungleMercDefenderBirthInvulnerability.On", "SetShowStatusBar");
            on(&mut out, "Behavior.JungleMercDefenderBirthInvulnerability.Off", "SetShowStatusBar 1");
        } else {
            on(&mut out, "ActorCreation", "SetShowStatusBar");
            on(&mut out, "Behavior.MercLanerGraveGolemBirthDelay.Off", "SetShowStatusBar 1");
        }
        let _ = write!(
            out,
            r#"        <Model value="TankFieldEnt"/>
        <BuildModel value="TankFieldEnt"/>
        <PlacementModel value="TankFieldEnt"/>
        <DeathArray index="Normal" ModelLink="TankFieldEnt" SoundLink="Merc_GraveGolem_Death" VoiceLink=""/>
        <CustomUnitStatusFrame value="UnitStatus/{}"/>
        <ModelFlags index="OutlineOccluder" value="1"/>
        <ImpactSound value="UnitMercBoss_Impact"/>
"#,
            if k == 0 { "SuperCreepNeutralUnitStatusFrameTemplate" } else { "SuperCreepUnitStatusFrameTemplate" }
        );
        out += if k == 0 {
            "        <MinimapIconType value=\"Hidden\"/>\n"
        } else {
            "        <MinimapIcon value=\"Assets\\Textures\\storm_ui_minimapicon_minesgolem.dds\"/>\n        <UnitIcon value=\"Assets\\Textures\\storm_ui_icon_gamerecap_herokilled_outline.dds\"/>\n        <MinimapIconIsTeamColored value=\"1\"/>\n        <MinimapUseSelectionColor value=\"0\"/>\n        <MinimapIconScale value=\"0.900000\"/>\n        <MinimapRenderPriority value=\"Merc\"/>\n        <MinimapIconType value=\"Hidden\"/>\n"
        };
        out += "    </CActorUnit>\n";
    }
    for toy in ["Present", "Cane", "Doll"] {
        let _ = write!(
            out,
            r#"    <CActorMissile id="TankFieldEntToy{toy}" parent="StormMissileWithDeath" unitName="TankFieldEntToy{toy}"/>
    <CActorAction id="TankFieldEntThrow{toy}" parent="GenericAttackPointStorm" effectImpact="TankFieldEntToyArea" effectLaunch="TankFieldEntThrow{toy}">
        <LaunchSiteOps Ops="SOpAttachOriginSoft TFWinterCrown"/>
        <Missile value="TankFieldEntToy{toy}"/>
    </CActorAction>
"#
        );
    }
    out += r#"    <CActorSound id="TankFieldEntShakeSound" parent="SoundOneShot">
        <Sound value="Merc_GraveGolem_Root_Vox"/>
    </CActorSound>
    <CActorSound id="TankFieldEntThrowSound" parent="SoundOneShot">
        <On Terms="Effect.TankFieldEntThrowPresent.Start; At Caster" Send="Create"/>
        <Sound value="Merc_GraveGolem_Root_Launch"/>
    </CActorSound>
    <CActorModel id="TankFieldEntToysWarning" parent="StormModelAnimationStyleContinuous">
        <HostSiteOps Ops="SOpShadow SOp2DRotation"/>
        <Inherits index="TeamColor" value="1"/>
        <On Terms="Effect.TankFieldEntToysPersistent.Start; At Caster" Send="Create"/>
        <On Terms="Effect.TankFieldEntToysPersistent.Stop" Send="AnimBracketStop BSD"/>
    </CActorModel>
    <CActorSound id="TankFieldEntDigsSound" parent="SoundOneShot">
        <On Terms="Effect.TankFieldEntRootsPersistent.Start" Send="Create"/>
        <Sound value="Merc_GraveGolem_MegaStun_Windup"/>
    </CActorSound>
    <CActorModel id="TankFieldEntRootsWarning" parent="StormModelAnimationStyleContinuous">
        <Inherits index="TeamColor" value="1"/>
        <On Terms="Effect.TankFieldEntRootsPersistent.Start; At Caster" Send="Create"/>
        <On Terms="Effect.TankFieldEntRing3.Start" Send="AnimBracketStop BSD"/>
        <On Terms="Effect.TankFieldEntRootsPersistent.Stop" Send="AnimBracketStop BSD"/>
        <HostSiteOps Ops="SOpShadow SOp2DRotation"/>
    </CActorModel>
    <CActorModel id="TankFieldEntRoot" parent="StormModelAnimationStyleOneShot">
        <On Terms="Effect.TankFieldEntRootGrows.Start; At Effect" Send="Create"/>
        <HostSiteOps Ops="SOpShadow SOpRotationRandomDisc"/>
    </CActorModel>
    <CActorSound id="TankFieldEntRootSound" parent="SoundOneShot">
        <On Terms="Effect.TankFieldEntRing1.Start; At Caster" Send="Create"/>
        <Sound value="Merc_GraveGolem_Impact_MegaStun"/>
    </CActorSound>
    <CActorModel id="TankFieldEntRootedModel" parent="StormModelAnimationStyleContinuousUnit">
        <On Terms="ActorCreation" Send="Create UnderworldBossRootsImpactSound"/>
        <On Terms="Behavior.TankFieldEntRooted.On" Send="Create"/>
        <On Terms="Behavior.TankFieldEntRooted.Off" Send="AnimBracketStop BSD"/>
        <HostSiteOps Ops="SOpAttachOriginSoft SOpRotationRandomDisc" HoldRotation="1"/>
        <Model value="BindingRootsImpact"/>
        <AutoScaleFactor value="1.000000"/>
    </CActorModel>
    <CActorUnit id="TankFieldDragon" parent="StormUnitBase" unitName="TankFieldDragon">
        <On Terms="ActorCreation" Send="AnimPlay GLStand GLstand PlayForever 0.000000 -1.000000 1.000000 AsTimeScale"/>
        <On Terms="ActorCreation" Send="AnimPlay Fly Stand PlayForever 0.000000 -1.000000 1.000000 AsTimeScale"/>
        <On Terms="ActorCreation" Send="TimerSet 0.500000 Sleep"/>
        <On Terms="TimerExpired; TimerName Sleep" Send="AnimSetPausedAll"/>
        <On Terms="TimerExpired; TimerName Sleep" Send="Create TankFieldDragonIce"/>
        <On Terms="Signal.*.TankFieldSleeps" Send="AnimSetPausedAll"/>
        <On Terms="Signal.*.TankFieldSleeps" Send="Create TankFieldDragonIce"/>
        <On Terms="Signal.*.TankFieldWakes" Send="AnimSetPausedAll 0"/>
        <On Terms="Signal.*.TankFieldWakes" Send="AnimPlay Fly Stand PlayForever 0.000000 -1.000000 0.640000 AsTimeScale"/>
        <On Terms="Signal.*.TankFieldFlies" Send="AnimPlay Fly Stand PlayForever 0.120000 -1.000000 0.880000 AsTimeScale"/>
        <On Terms="Signal.*.TankFieldDescends" Send="AnimPlay Fly Stand PlayForever 0.200000 -1.000000 0.580000 AsTimeScale"/>
        <On Terms="Signal.*.TankFieldWakes" Target="TankFieldDragonIce" Send="AnimBracketStop BSD"/>
        <On Terms="Signal.*.TankFieldWakes" Send="Create TankFieldDragonBreaks"/>
        <On Terms="Signal.*.TankFieldWakes" Send="Create TankFieldDragonWakesSound"/>
        <On Terms="Signal.*.TankFieldFlies" Send="Create TankFieldDragonFliesSound"/>
        <On Terms="Signal.*.TankFieldLands" Target="TankFieldDragonFliesSound" Send="Destroy"/>
        <On Terms="Signal.*.TankFieldLands" Send="Create TankFieldDragonLandsSound"/>
        <StatusBarGroups index="All" value="0"/>
        <MinimapIcon value="Assets\Textures\storm_ui_minimapicon_dragonknight.dds"/>
        <MinimapRenderPriority value="MapMechanic"/>
        <ModelFlags index="OutlineOccluder" value="1"/>
    </CActorUnit>
    <CActorModel id="TankFieldDragonIce" parent="StormModelAnimationStyleContinuous">
        <FogVisibility value="Visible"/>
        <Host Subject="_Unit"/>
        <HostSiteOps Ops="SOpShadow"/>
    </CActorModel>
    <CActorModel id="TankFieldDragonBreaks" parent="StormModelAnimationStyleOneShot">
        <Host Subject="_Unit"/>
        <HostSiteOps Ops="SOpShadow" HoldPosition="1"/>
        <Model value="ArthasSummonSindragosaImpact"/>
        <Scale value="1.800000"/>
    </CActorModel>
    <CActorSound id="TankFieldDragonWakesSound" parent="SoundOneShot">
        <Sound value="ArthasSindragosaCast"/>
    </CActorSound>
    <CActorSound id="TankFieldDragonFliesSound" parent="SoundContinuous">
        <Sound value="ArthasSindragosaFlight"/>
    </CActorSound>
    <CActorSound id="TankFieldDragonLandsSound" parent="SoundOneShot">
        <Sound value="ArthasSindragosaEnd"/>
    </CActorSound>
    <CActorModel id="TankFieldDragonBreath" parent="StormModelAnimationStyleOneShot">
        <On Terms="Effect.TankFieldDragonBreath.Start; At Effect" Send="Create"/>
        <HostSiteOps Ops="SOpShadow SOpRotationRandomDisc"/>
        <Model value="ArthasSummonSindragosaImpact"/>
        <Scale value="1.600000,1.000000,1.000000"/>
    </CActorModel>
    <CActorSound id="TankFieldDragonBreathSound" parent="SoundOneShot">
        <On Terms="Effect.TankFieldDragonBreath.Start; At Effect" Send="Create"/>
        <Sound value="ArthasSindragosaAttackImpact"/>
    </CActorSound>
    <CActorModel id="TankFieldChill" parent="StormModelAnimationStyleContinuousUnit">
        <Macros value="GlobalLoopMacroMore"/>
        <On Terms="Behavior.TankFieldChill.On" Send="Create"/>
        <On Terms="Behavior.TankFieldChill.Off" Send="AnimBracketStop BSD"/>
        <HostSiteOps Ops="SOpForwardNorth" HoldRotation="1"/>
        <Model value="ArthasFrozenTempestBuff"/>
        <Scale value="1.250000"/>
    </CActorModel>
    <CActorModel id="TankFieldChilled" parent="StormModelAnimationStyleContinuousUnit">
        <On Terms="Behavior.TankFieldChillHero.On" Send="Create"/>
        <On Terms="Behavior.TankFieldChillHero.Off" Send="Destroy"/>
        <On Terms="Behavior.TankFieldChillOther.On" Send="Create"/>
        <On Terms="Behavior.TankFieldChillOther.Off" Send="Destroy"/>
        <HostSiteOps Ops="SOpAttachCenterSoft"/>
        <Model value="ArthasFrozenTempestDamage"/>
    </CActorModel>
    <CActorUnit id="TankFieldGift" parent="StormUnitBase" unitName="TankFieldGift">
        <On Terms="ActorCreation" Send="AnimPlay Birth Birth 0 0.000000"/>
        <On Terms="ActorCreation" Send="Create TankFieldGiftIce"/>
        <On Terms="Signal.*.TankFieldTaken" Send="SetOpacity 0.000000 0.150000"/>
        <On Terms="Signal.*.TankFieldTaken" Target="TankFieldGiftIce" Send="AnimBracketStop BSD"/>
        <On Terms="Signal.*.TankFieldLies" Send="SetOpacity 1.000000 0.300000"/>
        <On Terms="Signal.*.TankFieldLies" Send="Create TankFieldGiftIce"/>
        <StatusBarGroups index="All" value="0"/>
        <MinimapIcon value="Assets\Textures\storm_ui_minimapicon_raventribute.dds"/>
        <MinimapRenderPriority value="MapMechanic"/>
    </CActorUnit>
    <CActorModel id="TankFieldGiftIce" parent="StormModelAnimationStyleContinuous">
        <FogVisibility value="Visible"/>
        <Host Subject="_Unit"/>
        <HostSiteOps Ops="SOpAttachOrigin" HoldPosition="1"/>
    </CActorModel>
    <CActorModel id="TankFieldCarried" parent="StormModelAnimationStyleContinuousUnit">
        <On Terms="Behavior.TankFieldCarries.On" Send="Create"/>
        <On Terms="Behavior.TankFieldCarries.Off" Send="Destroy"/>
        <HostSiteOps Ops="SOpAttachOverhead SOpMoveUpBy1Dot5" HoldRotation="1"/>
        <Model value="TankFieldGift"/>
        <Scale value="0.600000"/>
    </CActorModel>
    <CActorSound id="TankFieldCarriedSound" parent="SoundOneShot">
        <On Terms="Behavior.TankFieldCarries.On" Send="Create"/>
        <Sound value="Event_RavenCurse_CollectTributeEnd"/>
    </CActorSound>
    <CActorUnit id="TankFieldAltar" parent="StormUnitBase" unitName="TankFieldAltar">
"#;
    for k in 1..=MOST_GIFTS {
        on(&mut out, &format!("Signal.*.TankFieldBrought{k}"), &format!("Create TankFieldAltarGift{k}"));
        let _ = writeln!(out, r#"        <On Terms="Signal.*.TankFieldEmpty" Target="TankFieldAltarGift{k}" Send="Destroy"/>"#);
    }
    out += r#"        <StatusBarGroups index="All" value="0"/>
        <MinimapIcon value="Assets\Textures\storm_ui_minimapicon_raventribute.dds"/>
        <MinimapRenderPriority value="MapMechanic"/>
    </CActorUnit>
"#;
    for k in 1..=MOST_GIFTS {
        let turn = winter::socket_angle(k);
        let _ = write!(
            out,
            r#"    <CActorSiteOpLocalOffset id="TankFieldAltarSpot{k}">
        <LocalOffset X="{:.2}" Y="{:.2}" Z="0.34"/>
    </CActorSiteOpLocalOffset>
    <CActorModel id="TankFieldAltarGift{k}" parent="StormModelAnimationStyleContinuous">
        <Host Subject="_Unit"/>
        <On Terms="ActorCreation" Send="Create TankFieldAltarSound"/>
        <HostSiteOps Ops="SOpAttachOrigin TankFieldAltarSpot{k}"/>
        <Model value="TankFieldGift"/>
        <Scale value="0.900000"/>
    </CActorModel>
"#,
            turn.sin() * winter::SOCKET_RADIUS,
            -turn.cos() * winter::SOCKET_RADIUS
        );
    }
    out += r#"    <CActorSound id="TankFieldAltarSound" parent="SoundOneShot">
        <Sound value="Event_RavenCurse_TributeSpawn"/>
    </CActorSound>
"#;
    out
}

/// What the rules of a map ask of its script; on ground without these units nothing asks for it (`own::HAS` of the editor), and it does nothing.
pub(crate) const SCRIPT: &str = r#"// ---- day and night by turns: the map's own light by day
trigger TankField_Sun;
string TankField_night;
fixed[2] TankField_long;
fixed TankField_dusk;

bool TankField_Sun_Func (bool testConds, bool runActions) {
    if (!runActions) {
        return true;
    }
    while (TankField_night != "") {
        Wait(TankField_long[0], c_timeGame);
        libGame_gf_SetStormMapLighting(TankField_night, PlayerGroupAll(), TankField_dusk);
        Wait(TankField_long[1], c_timeGame);
        libGame_gf_SetStormMapLighting(libCore_gv_mAPMapLight, PlayerGroupAll(), TankField_dusk);
    }
    return true;
}

void TankField_DayAndNight (string lp_night, fixed lp_day, fixed lp_long, fixed lp_dusk) {
    TankField_night = lp_night;
    TankField_long[0] = MaxF(lp_day, 1.0);
    TankField_long[1] = MaxF(lp_long, 1.0);
    TankField_dusk = lp_dusk;
    if (TankField_Sun == null) {
        TankField_Sun = TriggerCreate("TankField_Sun_Func");
        TriggerExecute(TankField_Sun, false, false);
    }
}

// ---- the frost about the heroes of a side: for so many seconds, those who come to life meanwhile have it too
fixed[3] TankField_chill;

unit TankField_HeroOf (int lp_player) {
    return libGame_gv_players[lp_player].lv_heroUnit;
}

void TankField_ChillGoesOn (fixed lp_passed) {
    int lv_side;
    int lv_player;
    unit lv_hero;
    for (lv_side = 1; lv_side <= 2; lv_side += 1) {
        if (TankField_chill[lv_side] > 0.0) {
            TankField_chill[lv_side] -= lp_passed;
            for (lv_player = lv_side * 5 - 4; lv_player <= lv_side * 5; lv_player += 1) {
                lv_hero = TankField_HeroOf(lv_player);
                if (lv_hero != null && UnitIsAlive(lv_hero) && TankField_chill[lv_side] > 0.25 && UnitHasBehavior2(lv_hero, "TankFieldChill") == false) {
                    UnitBehaviorAdd(lv_hero, "TankFieldChill", lv_hero, 1);
                    UnitBehaviorSetDuration(lv_hero, "TankFieldChill", TankField_chill[lv_side]);
                    UnitBehaviorSetDurationRemaining(lv_hero, "TankFieldChill", TankField_chill[lv_side]);
                }
            }
        }
    }
}

// ---- gifts and altars. A hero takes a gift by coming to it, one at a time; he loses it where he dies, and gives it at an altar of his side's.
const int TankField_mostGifts = 16;
const int TankField_mostAltars = 8;
const int TankField_shownGifts = 6;
trigger TankField_Pulse;
int TankField_gifts;
unit[17] TankField_gift;
point[17] TankField_giftHome;
fixed[17] TankField_giftAgain;
// seconds until it lies at its place again; 0: it lies somewhere
fixed[17] TankField_giftWaits;
// who has it; 0: nobody
int[17] TankField_giftBy;
point[11] TankField_heroAt;
int TankField_altars;
unit[9] TankField_altar;
int[9] TankField_altarNeeds;
fixed[9] TankField_altarRadius;
// whose gifts it takes: the side's computer, 0 for both
int[9] TankField_altarOf;
int[9] TankField_altarBlue;
int[9] TankField_altarRed;

void TankField_GiftLies (int lp_gift, point lp_at) {
    TankField_giftBy[lp_gift] = 0;
    TankField_giftWaits[lp_gift] = 0.0;
    UnitSetPosition(TankField_gift[lp_gift], lp_at, false);
    libNtve_gf_SendActorMessageToUnit(TankField_gift[lp_gift], "Signal TankFieldLies");
}

void TankField_Brings (int lp_gift, int lp_player) {
    int lv_altar;
    int lv_side;
    int lv_many;
    unit lv_hero;
    lv_hero = TankField_HeroOf(lp_player);
    lv_side = libCore_gv_cOMPUTER_TeamOrder;
    if (lp_player > 5) {
        lv_side = libCore_gv_cOMPUTER_TeamChaos;
    }
    for (lv_altar = 1; lv_altar <= TankField_altars; lv_altar += 1) {
        if (UnitIsAlive(TankField_altar[lv_altar]) && UnitGetOwner(TankField_altar[lv_altar]) == 0 && (TankField_altarOf[lv_altar] == 0 || TankField_altarOf[lv_altar] == lv_side) && DistanceBetweenPoints(UnitGetPosition(lv_hero), UnitGetPosition(TankField_altar[lv_altar])) <= TankField_altarRadius[lv_altar]) {
            UnitBehaviorRemove(lv_hero, "TankFieldCarries", 1);
            TankField_giftBy[lp_gift] = 0;
            TankField_giftWaits[lp_gift] = MaxF(TankField_giftAgain[lp_gift], 0.25);
            if (lp_player > 5) {
                TankField_altarRed[lv_altar] += 1;
                lv_many = TankField_altarRed[lv_altar];
            }
            else {
                TankField_altarBlue[lv_altar] += 1;
                lv_many = TankField_altarBlue[lv_altar];
            }
            if (lv_many <= TankField_shownGifts) {
                libNtve_gf_SendActorMessageToUnit(TankField_altar[lv_altar], "Signal TankFieldBrought" + IntToString(lv_many));
            }
            if (lv_many >= TankField_altarNeeds[lv_altar]) {
                UnitSetOwner(TankField_altar[lv_altar], lv_side, true);
            }
            return;
        }
    }
}

bool TankField_Pulse_Func (bool testConds, bool runActions) {
    int lv_gift;
    int lv_player;
    int lv_altar;
    unit lv_hero;
    bool[11] lv_has;
    if (!runActions) {
        return true;
    }
    TankField_ChillGoesOn(0.25);
    // an altar that is nobody's again begins anew
    for (lv_altar = 1; lv_altar <= TankField_altars; lv_altar += 1) {
        if (UnitIsAlive(TankField_altar[lv_altar]) && UnitGetOwner(TankField_altar[lv_altar]) == 0 && (TankField_altarBlue[lv_altar] >= TankField_altarNeeds[lv_altar] || TankField_altarRed[lv_altar] >= TankField_altarNeeds[lv_altar])) {
            TankField_altarBlue[lv_altar] = 0;
            TankField_altarRed[lv_altar] = 0;
            libNtve_gf_SendActorMessageToUnit(TankField_altar[lv_altar], "Signal TankFieldEmpty");
        }
    }
    for (lv_gift = 1; lv_gift <= TankField_gifts; lv_gift += 1) {
        if (TankField_giftBy[lv_gift] > 0) {
            lv_has[TankField_giftBy[lv_gift]] = true;
        }
    }
    for (lv_gift = 1; lv_gift <= TankField_gifts; lv_gift += 1) {
        lv_player = TankField_giftBy[lv_gift];
        if (UnitIsAlive(TankField_gift[lv_gift]) == false) {
            // a rule of the map has taken it away
            if (lv_player > 0) {
                UnitBehaviorRemove(TankField_HeroOf(lv_player), "TankFieldCarries", 1);
                TankField_giftBy[lv_gift] = 0;
            }
            continue;
        }
        if (TankField_giftWaits[lv_gift] > 0.0) {
            TankField_giftWaits[lv_gift] -= 0.25;
            if (TankField_giftWaits[lv_gift] <= 0.0) {
                TankField_GiftLies(lv_gift, TankField_giftHome[lv_gift]);
            }
            continue;
        }
        if (lv_player > 0) {
            lv_hero = TankField_HeroOf(lv_player);
            if (lv_hero == null || UnitIsAlive(lv_hero) == false) {
                TankField_GiftLies(lv_gift, TankField_heroAt[lv_player]);
                continue;
            }
            TankField_heroAt[lv_player] = UnitGetPosition(lv_hero);
            TankField_Brings(lv_gift, lv_player);
            continue;
        }
        for (lv_player = 1; lv_player <= 10; lv_player += 1) {
            lv_hero = TankField_HeroOf(lv_player);
            if (lv_hero != null && lv_has[lv_player] == false && UnitIsAlive(lv_hero) && DistanceBetweenPoints(UnitGetPosition(lv_hero), UnitGetPosition(TankField_gift[lv_gift])) <= 1.75) {
                lv_has[lv_player] = true;
                TankField_giftBy[lv_gift] = lv_player;
                TankField_heroAt[lv_player] = UnitGetPosition(lv_hero);
                UnitBehaviorAdd(lv_hero, "TankFieldCarries", lv_hero, 1);
                libNtve_gf_SendActorMessageToUnit(TankField_gift[lv_gift], "Signal TankFieldTaken");
                break;
            }
        }
    }
    return true;
}

void TankField_PulseBegins () {
    if (TankField_Pulse == null) {
        TankField_Pulse = TriggerCreate("TankField_Pulse_Func");
        TriggerAddEventTimePeriodic(TankField_Pulse, 0.25, c_timeGame);
    }
}

void TankField_Offering (unit lp_gift, fixed lp_again) {
    int lv_gift;
    // the place of one that is gone is free
    for (lv_gift = 1; lv_gift <= TankField_gifts; lv_gift += 1) {
        if (UnitIsAlive(TankField_gift[lv_gift]) == false && TankField_giftBy[lv_gift] == 0) {
            break;
        }
    }
    if (lv_gift > TankField_mostGifts) {
        return;
    }
    if (lv_gift > TankField_gifts) {
        TankField_gifts = lv_gift;
    }
    TankField_gift[lv_gift] = lp_gift;
    TankField_giftHome[lv_gift] = UnitGetPosition(lp_gift);
    TankField_giftAgain[lv_gift] = lp_again;
    TankField_giftWaits[lv_gift] = 0.0;
    TankField_giftBy[lv_gift] = 0;
    TankField_PulseBegins();
}

void TankField_Altar (unit lp_altar, int lp_side, fixed lp_needs, fixed lp_radius) {
    if (TankField_altars >= TankField_mostAltars) {
        return;
    }
    TankField_altars += 1;
    TankField_altar[TankField_altars] = lp_altar;
    TankField_altarOf[TankField_altars] = lp_side;
    TankField_altarNeeds[TankField_altars] = MaxI(FixedToInt(lp_needs), 1);
    TankField_altarRadius[TankField_altars] = lp_radius;
    TankField_altarBlue[TankField_altars] = 0;
    TankField_altarRed[TankField_altars] = 0;
    UnitSetOwner(lp_altar, 0, true);
    TankField_PulseBegins();
}

void TankField_Chill (int lp_side, fixed lp_seconds, fixed lp_heroes, fixed lp_others) {
    int lv_player;
    if (lp_seconds <= 0.0) {
        return;
    }
    for (lv_player = 0; lv_player <= 12; lv_player += 1) {
        CatalogFieldValueSet(c_gameCatalogBehavior, "TankFieldChillHero", "Modification.UnifiedMoveSpeedFactor", lv_player, FixedToString(0.0 - lp_heroes / 100.0, 2));
        CatalogFieldValueSet(c_gameCatalogBehavior, "TankFieldChillOther", "Modification.UnifiedMoveSpeedFactor", lv_player, FixedToString(0.0 - lp_others / 100.0, 2));
    }
    if (lp_side != libCore_gv_cOMPUTER_TeamChaos) {
        TankField_chill[1] = lp_seconds;
    }
    if (lp_side != libCore_gv_cOMPUTER_TeamOrder) {
        TankField_chill[2] = lp_seconds;
    }
    TankField_PulseBegins();
}

// ---- the dragon: asleep in the ice until a rule sends it along the lanes, one flight after another
trigger TankField_Flight;
bool TankField_isInFlight;
int TankField_flightNext;
int TankField_flightLast;
unit[9] TankField_flightBy;
int[9] TankField_flightFor;
fixed[9] TankField_flightFreezes;
// The body of this model hangs under the point that holds it: up to eight above the ground it is still in it.
const fixed TankField_sleepHeight = 9.9;
const fixed TankField_flightHeight = 18.15;

void TankField_Dragon (unit lp_dragon) {
    UnitSetPropertyFixed(lp_dragon, c_unitPropHeight, TankField_sleepHeight);
}

// All of the other side's that is under it but the heroes: Arthas's own call freezes buildings and troops with these two.
void TankField_Freezes (unit lp_dragon, int lp_side, fixed lp_seconds) {
    unitgroup lv_there;
    unit lv_unit;
    int lv_left;
    int lv_enemy;
    string lv_ice;
    int lv_kind;
    // of nobody's: both sides
    for (lv_kind = 0; lv_kind <= 3; lv_kind += 1) {
        lv_enemy = libCore_gv_cOMPUTER_TeamOrder;
        if (lv_kind >= 2) {
            lv_enemy = libCore_gv_cOMPUTER_TeamChaos;
        }
        if (lv_enemy == lp_side) {
            continue;
        }
        if (ModI(lv_kind, 2) == 0) {
            lv_ice = "ArthasSummonSindragosaStructureDebuff";
            lv_there = UnitGroup(null, lv_enemy, RegionCircle(UnitGetPosition(lp_dragon), 10.0), UnitFilter((1 << c_targetFilterStructure), 0, (1 << c_targetFilterMissile), (1 << (c_targetFilterDead - 32)) | (1 << (c_targetFilterHidden - 32))), 0);
        }
        else {
            lv_ice = "ArthasSummonSindragosaUnitDebuff";
            lv_there = UnitGroup(null, lv_enemy, RegionCircle(UnitGetPosition(lp_dragon), 6.0), UnitFilter(0, 0, (1 << c_targetFilterMissile) | (1 << c_targetFilterStructure) | (1 << c_targetFilterHeroic), (1 << (c_targetFilterDead - 32)) | (1 << (c_targetFilterHidden - 32))), 0);
        }
        for (lv_left = UnitGroupCount(lv_there, c_unitCountAll); lv_left > 0; lv_left -= 1) {
            lv_unit = UnitGroupUnitFromEnd(lv_there, lv_left);
            if (UnitHasBehavior2(lv_unit, lv_ice) == false) {
                UnitBehaviorAdd(lv_unit, lv_ice, lp_dragon, 1);
                UnitBehaviorSetDuration(lv_unit, lv_ice, lp_seconds);
                UnitBehaviorSetDurationRemaining(lv_unit, lv_ice, lp_seconds);
            }
        }
    }
}

void TankField_FliesTo (unit lp_dragon, point lp_to, int lp_side, fixed lp_seconds, bool lp_freezes) {
    fixed lv_left;
    fixed lv_waited;
    UnitIssueOrder(lp_dragon, OrderTargetingPoint(AbilityCommand("move", 0), lp_to), c_orderQueueReplace);
    lv_waited = 0.0;
    lv_left = DistanceBetweenPoints(UnitGetPosition(lp_dragon), lp_to);
    while (lv_left > 3.0 && UnitIsAlive(lp_dragon) && lv_waited < 20.0) {
        if (lp_freezes) {
            TankField_Freezes(lp_dragon, lp_side, lp_seconds);
            if (ModF(lv_waited, 0.375) == 0.0) {
                UnitCreateEffectPoint(lp_dragon, "TankFieldDragonBreath", UnitGetPosition(lp_dragon));
            }
        }
        Wait(0.125, c_timeGame);
        lv_waited += 0.125;
        lv_left = DistanceBetweenPoints(UnitGetPosition(lp_dragon), lp_to);
    }
}

void TankField_Flies (unit lp_dragon, int lp_side, fixed lp_seconds) {
    point lv_home;
    fixed lv_facing;
    int lv_lane;
    int lv_step;
    fixed lv_rise;
    int lv_count;
    int lv_at;
    bool lv_forth;
    lv_home = UnitGetPosition(lp_dragon);
    lv_facing = UnitGetFacing(lp_dragon);
    UnitSetOwner(lp_dragon, lp_side, false);
    libNtve_gf_SendActorMessageToUnit(lp_dragon, "Signal TankFieldWakes");
    for (lv_step = 1; lv_step <= 10; lv_step += 1) {
        CameraShake(lv_step, "Light", "Shake", 0.1, 0.2, 1.2);
    }
    Wait(1.5, c_timeGame);
    libNtve_gf_SendActorMessageToUnit(lp_dragon, "Signal TankFieldFlies");
    for (lv_step = 1; lv_step <= 24; lv_step += 1) {
        lv_rise = lv_step / 24.0;
        UnitSetPropertyFixed(lp_dragon, c_unitPropHeight, TankField_sleepHeight + (TankField_flightHeight - TankField_sleepHeight) * lv_rise * lv_rise * (3.0 - 2.0 * lv_rise));
        Wait(0.0625, c_timeGame);
    }
    // the first lane towards the enemy, the next one back, the last one towards him again
    lv_forth = lp_side == libCore_gv_cOMPUTER_TeamOrder;
    for (lv_lane = 1; lv_lane <= libGame_gv_laneCount; lv_lane += 1) {
        lv_count = libGame_gv_laneData[lv_lane].lv_waypointCount;
        for (lv_step = 1; lv_step <= lv_count; lv_step += 1) {
            lv_at = lv_step;
            if (lv_forth == false) {
                lv_at = lv_count + 1 - lv_step;
            }
            TankField_FliesTo(lp_dragon, libGame_gv_laneData[lv_lane].lv_waypoints[lv_at], lp_side, lp_seconds, lv_step > 1);
        }
        lv_forth = lv_forth == false;
    }
    TankField_FliesTo(lp_dragon, lv_home, lp_side, lp_seconds, false);
    libNtve_gf_SendActorMessageToUnit(lp_dragon, "Signal TankFieldDescends");
    for (lv_step = 23; lv_step >= 0; lv_step -= 1) {
        lv_rise = lv_step / 24.0;
        UnitSetPropertyFixed(lp_dragon, c_unitPropHeight, TankField_sleepHeight + (TankField_flightHeight - TankField_sleepHeight) * lv_rise * lv_rise * (3.0 - 2.0 * lv_rise));
        Wait(0.0625, c_timeGame);
    }
    UnitIssueOrder(lp_dragon, Order(AbilityCommand("stop", 0)), c_orderQueueReplace);
    UnitSetPosition(lp_dragon, lv_home, true);
    UnitSetFacing(lp_dragon, lv_facing, 0.5);
    Wait(0.75, c_timeGame);
    libNtve_gf_SendActorMessageToUnit(lp_dragon, "Signal TankFieldLands");
    libNtve_gf_SendActorMessageToUnit(lp_dragon, "Signal TankFieldSleeps");
    UnitSetOwner(lp_dragon, 0, false);
}

bool TankField_Flight_Func (bool testConds, bool runActions) {
    int lv_k;
    if (!runActions) {
        return true;
    }
    while (TankField_flightNext != TankField_flightLast) {
        TankField_flightNext = ModI(TankField_flightNext + 1, 8);
        lv_k = TankField_flightNext;
        TankField_Flies(TankField_flightBy[lv_k], TankField_flightFor[lv_k], TankField_flightFreezes[lv_k]);
    }
    TankField_isInFlight = false;
    return true;
}

void TankField_Fly (unit lp_dragon, int lp_side, fixed lp_seconds) {
    if (TankField_Flight == null) {
        TankField_Flight = TriggerCreate("TankField_Flight_Func");
    }
    TankField_flightLast = ModI(TankField_flightLast + 1, 8);
    TankField_flightBy[TankField_flightLast] = lp_dragon;
    TankField_flightFor[TankField_flightLast] = lp_side;
    TankField_flightFreezes[TankField_flightLast] = lp_seconds;
    if (TankField_isInFlight == false) {
        TankField_isInFlight = true;
        TriggerExecute(TankField_Flight, false, false);
    }
}

"#;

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
