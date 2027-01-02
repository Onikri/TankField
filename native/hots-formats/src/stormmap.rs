use hots_game_data::Blob;
use roxmltree::Document;
use std::sync::Arc;
use thiserror::Error;

#[derive(Debug, Clone)]
pub struct CatalogAction {
    /// Dotted XML path of the actor message (normally `On`).  Keeping the
    /// path makes this extensible to nested actor-message arrays without
    /// leaking an XML DOM into the importer/runtime boundary.
    pub path: Arc<str>,
    pub terms: Arc<str>,
    pub send: Arc<str>,
    /// `true` for an authored `<Remove Terms=... Send=.../>` override. Actor
    /// message arrays are inherited and ordered; retaining the tombstone is
    /// required to remove a parent message before later child `<On>` entries
    /// are appended.
    pub removed: bool,
    /// Authored `Target=` of the message (`_Unit`, `::Host`, `::Creator`, an
    /// actor alias or a concrete actor id). `None` sends to the actor that
    /// owns the event, which is the retail default.
    pub target: Option<Arc<str>>,
    /// Authored `index=` of an `On` override: replaces the inherited entry at
    /// that position of the actor's `On` array instead of appending.
    pub index: Option<Arc<str>>,
    /// An indexed override may author only `Terms` or only `Send`; the other
    /// attribute is kept from the replaced entry.
    pub terms_authored: bool,
    pub send_authored: bool,
}

/// Lossless, ordered view of one XML node inside a catalog record.
///
/// Renderer-oriented `fields` intentionally flatten a small set of scalar
/// values. Gameplay catalogs cannot use that representation: arrays such as
/// `HeroAbilArray`, `TalentTreeArray`, `AbilArray`, costs and effect sets use
/// repeated elements whose identity lives in arbitrary attributes. Keeping
/// every node and attribute lets the gameplay compiler apply Blizzard's
/// authored inheritance/override rules without reparsing XML later.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogNode {
    /// Dotted path relative to the record root. The root itself has an empty
    /// path, so record-level attributes remain available as well.
    pub path: Arc<str>,
    /// Index of the exact parent node in `CatalogRecord::nodes`. This keeps
    /// nested flags/prerequisites attached to the correct repeated array item.
    pub parent: Option<u32>,
    pub attributes: Arc<[(Arc<str>, Arc<str>)]>,
}

impl CatalogNode {
    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_ref())
    }
}

#[derive(Debug, Clone)]
pub struct CatalogRecord {
    pub class: Arc<str>,
    pub id: Arc<str>,
    pub parent: Option<Arc<str>>,
    pub unit_name: Option<Arc<str>>,
    pub fields: Arc<[(Arc<str>, Arc<str>)]>,
    /// Paired actor event terms/messages. `collect_catalog_fields` only keeps
    /// scalar `value`/`FilePath` data, so without this list an `<On
    /// Terms="..." Send="ModelSwap ..."/>` silently disappeared and
    /// the native viewer stayed on construction/birth models forever.
    pub actions: Arc<[CatalogAction]>,
    /// Ordered XML nodes with all attributes preserved for exact gameplay
    /// compilation (abilities, effects, behaviors, talents and command cards).
    pub nodes: Arc<[CatalogNode]>,
}

/// One engine-only gameplay class present in the retail executable's exact
/// class-descriptor hierarchy but not authored as a top-level GameData class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetailEngineOnlyGameplayClass {
    pub family: &'static str,
    pub class: &'static str,
    pub parent_class: &'static str,
}

/// One exact gameplay catalog family exposed by the installed retail data.
///
/// `classes` is an allow-list, not a naming convention. This prevents an
/// unknown `CAbil*`/`CEffect*` tag from silently entering the combat runtime
/// merely because its spelling resembles a supported retail class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetailGameplayCatalogFamily {
    pub family: &'static str,
    pub root_class: &'static str,
    pub classes: &'static [&'static str],
    pub evidence: &'static str,
}

const RETAIL_ABILITY_CLASSES: &[&str] = &[
    "CAbil",
    "CAbilArmMagazine",
    "CAbilAttack",
    "CAbilAugment",
    "CAbilBehavior",
    "CAbilEffect",
    "CAbilEffectInstant",
    "CAbilEffectTarget",
    "CAbilMorph",
    "CAbilMorphPlacement",
    "CAbilMove",
    "CAbilQueue",
    "CAbilQueueable",
    "CAbilRedirect",
    "CAbilRedirectInstant",
    "CAbilRedirectTarget",
    "CAbilRevive",
    "CAbilStop",
    "CAbilTransport",
];

const RETAIL_EFFECT_CLASSES: &[&str] = &[
    "CEffect",
    "CEffectAbortChannelOrders",
    "CEffectAbortMissile",
    "CEffectAddTrackedUnit",
    "CEffectApplyBehavior",
    "CEffectApplyForce",
    "CEffectApplyKinetic",
    "CEffectApplyOffset",
    "CEffectCancelOrder",
    "CEffectClearTrackedUnits",
    "CEffectCreateHealer",
    "CEffectCreatePersistent",
    "CEffectCreateUnit",
    "CEffectDamage",
    "CEffectDestroyPersistent",
    "CEffectEnumArea",
    "CEffectEnumMagazine",
    "CEffectEnumTrackedUnits",
    "CEffectEnumTransport",
    "CEffectIssueOrder",
    "CEffectLaunchMissile",
    "CEffectLaunchMissileAdvanced",
    "CEffectModifyBehaviorBuffDuration",
    "CEffectModifyCatalogNumeric",
    "CEffectModifyPlayer",
    "CEffectModifyTokenCount",
    "CEffectModifyUnit",
    "CEffectRedirectMissile",
    "CEffectReleaseMagazine",
    "CEffectRemoveBehavior",
    "CEffectRemoveKinetic",
    "CEffectRemoveTrackedUnit",
    "CEffectReturnMagazine",
    "CEffectSet",
    "CEffectSwitch",
    "CEffectTeleport",
    "CEffectTransferBehavior",
    "CEffectUseCalldown",
    "CEffectUseMagazine",
];

const RETAIL_BEHAVIOR_CLASSES: &[&str] = &[
    "CBehavior",
    "CBehaviorAbility",
    "CBehaviorBuff",
    "CBehaviorClickResponse",
    "CBehaviorConjoined",
    "CBehaviorCreepSource",
    "CBehaviorCursorOverride",
    "CBehaviorHeroPlaystyle",
    "CBehaviorMousePointUpdater",
    "CBehaviorPathingTypeProbes",
    "CBehaviorReveal",
    "CBehaviorThreat",
    "CBehaviorTimestamp",
    "CBehaviorTokenCounter",
    "CBehaviorTrail",
    "CBehaviorUnitTracker",
    "CBehaviorVeterancy",
    "CBehaviorWander",
];

const RETAIL_VALIDATOR_CLASSES: &[&str] = &[
    "CValidator",
    "CValidatorCombine",
    "CValidatorCompareTrackedUnitsCount",
    "CValidatorCondition",
    "CValidatorEffect",
    "CValidatorEffectAlias",
    "CValidatorEffectCompareDodged",
    "CValidatorEffectCompareEvaded",
    "CValidatorEffectDamage",
    "CValidatorFunction",
    "CValidatorGameCompareTerrain",
    "CValidatorGameCompareTimeOfDay",
    "CValidatorIsUnitTracked",
    "CValidatorLocation",
    "CValidatorLocationArc",
    "CValidatorLocationCanPathingCastTo",
    "CValidatorLocationCompareCliffLevel",
    "CValidatorLocationCompareRange",
    "CValidatorLocationCreep",
    "CValidatorLocationCrossChasm",
    "CValidatorLocationCrossCliff",
    "CValidatorLocationEnumArea",
    "CValidatorLocationGroundPathingNearWall",
    "CValidatorLocationInPlayableMapArea",
    "CValidatorLocationPathable",
    "CValidatorLocationPlacement",
    "CValidatorLocationShrub",
    "CValidatorLocationType",
    "CValidatorLocationVision",
    "CValidatorMissilePlacement",
    "CValidatorPlayer",
    "CValidatorPlayerAI",
    "CValidatorPlayerAlliance",
    "CValidatorPlayerCompareHeroMasteryTier",
    "CValidatorPlayerCompareResult",
    "CValidatorPlayerCompareType",
    "CValidatorPlayerHeroHasMountCategory",
    "CValidatorPlayerRequirement",
    "CValidatorPlayerTalent",
    "CValidatorUnit",
    "CValidatorUnitAbil",
    "CValidatorUnitArmorLevel",
    "CValidatorUnitBehaviorAlias",
    "CValidatorUnitBehaviorState",
    "CValidatorUnitCompareAbilStage",
    "CValidatorUnitCompareAttackPriority",
    "CValidatorUnitCompareBehaviorCount",
    "CValidatorUnitCompareBehaviorDuration",
    "CValidatorUnitCompareBehaviorProbeHits",
    "CValidatorUnitCompareCargo",
    "CValidatorUnitCompareChargeUsed",
    "CValidatorUnitCompareCooldown",
    "CValidatorUnitCompareDamageDealtTime",
    "CValidatorUnitCompareDamageTakenTime",
    "CValidatorUnitCompareDeath",
    "CValidatorUnitCompareField",
    "CValidatorUnitCompareKillCount",
    "CValidatorUnitCompareMarkerCount",
    "CValidatorUnitCompareMoverPhase",
    "CValidatorUnitCompareOrderCount",
    "CValidatorUnitCompareOrderTargetRange",
    "CValidatorUnitCompareSpeed",
    "CValidatorUnitCompareTokenCount",
    "CValidatorUnitCompareVeterancyLevel",
    "CValidatorUnitCompareVital",
    "CValidatorUnitCompareVitality",
    "CValidatorUnitCompareWeaponCooldown",
    "CValidatorUnitCompareWeaponLegacyState",
    "CValidatorUnitCompareWeaponStrafeState",
    "CValidatorUnitDetected",
    "CValidatorUnitFilters",
    "CValidatorUnitFlying",
    "CValidatorUnitHasBehavior",
    "CValidatorUnitHasBehaviorShield",
    "CValidatorUnitIsHero",
    "CValidatorUnitKinetic",
    "CValidatorUnitLastDamagePlayer",
    "CValidatorUnitMissileNullified",
    "CValidatorUnitMover",
    "CValidatorUnitOrder",
    "CValidatorUnitOrderQueue",
    "CValidatorUnitOrderTargetPathable",
    "CValidatorUnitOrderTargetType",
    "CValidatorUnitPathable",
    "CValidatorUnitPathing",
    "CValidatorUnitScanning",
    "CValidatorUnitState",
    "CValidatorUnitTimeElapsed",
    "CValidatorUnitType",
    "CValidatorUnitWeaponAnimating",
    "CValidatorUnitWeaponCanTargetUnit",
    "CValidatorUnitWeaponFiring",
    "CValidatorUnitWeaponPlane",
];

const RETAIL_WEAPON_CLASSES: &[&str] = &["CWeapon", "CWeaponLegacy", "CWeaponStrafe"];
const RETAIL_MOVER_CLASSES: &[&str] = &[
    "CMover",
    "CMoverAvoid",
    "CMoverBounce",
    "CMoverFlock",
    "CMoverMissile",
    "CMoverSkillShot",
];
const RETAIL_KINETIC_CLASSES: &[&str] = &[
    "CKinetic",
    "CKineticDistance",
    "CKineticFollow",
    "CKineticRotate",
    "CKineticSequence",
    "CKineticSet",
    "CKineticTranslate",
];
const RETAIL_ACCUMULATOR_CLASSES: &[&str] = &[
    "CAccumulator",
    "CAccumulatorDistance",
    "CAccumulatorDistanceUnitTraveled",
    "CAccumulatorTimed",
    "CAccumulatorToken",
    "CAccumulatorTrackedUnitCount",
    "CAccumulatorVitals",
];
const RETAIL_REQUIREMENT_CLASSES: &[&str] = &[
    "CRequirement",
    "CRequirementAnd",
    "CRequirementConst",
    "CRequirementCountAbil",
    "CRequirementCountBehavior",
    "CRequirementCountUnit",
    "CRequirementCountUpgrade",
    "CRequirementDiv",
    "CRequirementEq",
    "CRequirementGT",
    "CRequirementGTE",
    "CRequirementLT",
    "CRequirementLTE",
    "CRequirementMod",
    "CRequirementMul",
    "CRequirementNE",
    "CRequirementNode",
    "CRequirementNot",
    "CRequirementOdd",
    "CRequirementOr",
    "CRequirementSum",
    "CRequirementXor",
];
const RETAIL_TARGET_SORT_CLASSES: &[&str] = &[
    "CTargetSort",
    "CTargetSortAlliance",
    "CTargetSortAngle",
    "CTargetSortBehaviorCount",
    "CTargetSortChargeCount",
    "CTargetSortChargeRegen",
    "CTargetSortCooldown",
    "CTargetSortDistance",
    "CTargetSortField",
    "CTargetSortInterruptible",
    "CTargetSortMarker",
    "CTargetSortPriority",
    "CTargetSortRandom",
    "CTargetSortVital",
    "CTargetSortVitalFraction",
];

/// Exact gameplay class membership from the installed Base97771 GameData
/// corpus. The four singleton families are included so all combat catalog
/// dispatch uses the same refusal-by-default registry.
pub const RETAIL_GAMEPLAY_CATALOG_FAMILIES: &[RetailGameplayCatalogFamily] = &[
    RetailGameplayCatalogFamily { family: "hero", root_class: "CHero", classes: &["CHero"], evidence: "Base97771 extracted GameData class corpus" },
    RetailGameplayCatalogFamily { family: "unit", root_class: "CUnit", classes: &["CUnit"], evidence: "Base97771 extracted GameData class corpus" },
    RetailGameplayCatalogFamily { family: "button", root_class: "CButton", classes: &["CButton"], evidence: "Base97771 extracted GameData class corpus" },
    RetailGameplayCatalogFamily { family: "talent", root_class: "CTalent", classes: &["CTalent"], evidence: "Base97771 extracted GameData class corpus" },
    RetailGameplayCatalogFamily { family: "ability", root_class: "CAbil", classes: RETAIL_ABILITY_CLASSES, evidence: "Base97771 extracted GameData class corpus and mods/core.stormmod/base.stormdata/gamedata/abildata.xml" },
    RetailGameplayCatalogFamily { family: "effect", root_class: "CEffect", classes: RETAIL_EFFECT_CLASSES, evidence: "Base97771 extracted GameData class corpus and mods/core.stormmod/base.stormdata/gamedata/effectdata.xml" },
    RetailGameplayCatalogFamily { family: "behavior", root_class: "CBehavior", classes: RETAIL_BEHAVIOR_CLASSES, evidence: "Base97771 extracted GameData class corpus and mods/core.stormmod/base.stormdata/gamedata/behaviordata.xml" },
    RetailGameplayCatalogFamily { family: "validator", root_class: "CValidator", classes: RETAIL_VALIDATOR_CLASSES, evidence: "Base97771 extracted GameData class corpus and mods/core.stormmod/base.stormdata/gamedata/validatordata.xml" },
    RetailGameplayCatalogFamily { family: "weapon", root_class: "CWeapon", classes: RETAIL_WEAPON_CLASSES, evidence: "Base97771 extracted GameData class corpus and mods/core.stormmod/base.stormdata/gamedata/weapondata.xml" },
    RetailGameplayCatalogFamily { family: "mover", root_class: "CMover", classes: RETAIL_MOVER_CLASSES, evidence: "Base97771 extracted GameData class corpus and mods/core.stormmod/base.stormdata/gamedata/moverdata.xml" },
    RetailGameplayCatalogFamily { family: "kinetic", root_class: "CKinetic", classes: RETAIL_KINETIC_CLASSES, evidence: "Base97771 extracted GameData class corpus and installed kinetic GameData defaults" },
    RetailGameplayCatalogFamily { family: "accumulator", root_class: "CAccumulator", classes: RETAIL_ACCUMULATOR_CLASSES, evidence: "Base97771 extracted GameData class corpus and installed accumulator GameData defaults" },
    RetailGameplayCatalogFamily { family: "requirement", root_class: "CRequirement", classes: RETAIL_REQUIREMENT_CLASSES, evidence: "Base97771 extracted GameData class corpus and installed requirement GameData defaults" },
    RetailGameplayCatalogFamily { family: "target-sort", root_class: "CTargetSort", classes: RETAIL_TARGET_SORT_CLASSES, evidence: "Base97771 extracted GameData class corpus and installed target-sort GameData defaults" },
    RetailGameplayCatalogFamily { family: "upgrade", root_class: "CUpgrade", classes: &["CUpgrade"], evidence: "Base97771 extracted GameData class corpus" },
];

/// Exact retail gameplay family for an authored catalog class. Unknown class
/// spellings intentionally return `None`; no prefix or case folding is used.
pub fn retail_gameplay_family_for_class(class: &str) -> Option<&'static str> {
    RETAIL_GAMEPLAY_CATALOG_FAMILIES
        .iter()
        .find(|family| family.classes.contains(&class))
        .map(|family| family.family)
}

/// Exact root class for a registered gameplay family.
pub fn retail_gameplay_family_root_class(family: &str) -> Option<&'static str> {
    RETAIL_GAMEPLAY_CATALOG_FAMILIES
        .iter()
        .find(|entry| entry.family == family)
        .map(|entry| entry.root_class)
}

/// Source of truth for the direct-parent mapping below. Base97771 stores each
/// catalog class in a 96-byte descriptor containing the exact class name and
/// direct parent name. The table was read from the authenticated retail image;
/// no class-name prefix or GameData record ordering is used.
pub const RETAIL_GAMEPLAY_CLASS_HIERARCHY_EVIDENCE: &str =
    "Base97771 HeroesOfTheStorm_x64.exe class descriptors (96-byte name/direct-parent records); catalog accessor RVA 0x20823b0; catalog root slot RVA 0x3383a18; installed CKinetic GameData class defaults";

pub const RETAIL_GAMEPLAY_ENGINE_HIERARCHY_CLASS_COUNT: usize = 239;

pub const RETAIL_GAMEPLAY_ENGINE_ONLY_CLASSES: &[RetailEngineOnlyGameplayClass] = &[
    RetailEngineOnlyGameplayClass {
        family: "effect",
        class: "CEffectModifiable",
        parent_class: "CEffectResponse",
    },
    RetailEngineOnlyGameplayClass {
        family: "effect",
        class: "CEffectResponse",
        parent_class: "CEffect",
    },
    RetailEngineOnlyGameplayClass {
        family: "validator",
        class: "CValidatorEffectCompare",
        parent_class: "CValidatorEffect",
    },
    RetailEngineOnlyGameplayClass {
        family: "validator",
        class: "CValidatorPlayerCompare",
        parent_class: "CValidatorPlayer",
    },
    RetailEngineOnlyGameplayClass {
        family: "validator",
        class: "CValidatorUnitCompare",
        parent_class: "CValidatorUnit",
    },
];

/// Exact family for either a GameData-authored class or one of the five
/// engine-only intermediate classes in the Base97771 descriptor table.
pub fn retail_gameplay_engine_family_for_class(class: &str) -> Option<&'static str> {
    retail_gameplay_family_for_class(class).or_else(|| {
        RETAIL_GAMEPLAY_ENGINE_ONLY_CLASSES
            .iter()
            .find(|entry| entry.class == class)
            .map(|entry| entry.family)
    })
}

fn retail_gameplay_canonical_engine_class(class: &str) -> Option<&'static str> {
    RETAIL_GAMEPLAY_CATALOG_FAMILIES
        .iter()
        .flat_map(|family| family.classes.iter().copied())
        .find(|candidate| *candidate == class)
        .or_else(|| {
            RETAIL_GAMEPLAY_ENGINE_ONLY_CLASSES
                .iter()
                .find(|entry| entry.class == class)
                .map(|entry| entry.class)
        })
}

/// Exact direct parent from the Base97771 retail class descriptors. The
/// compact match lists every non-root edge which differs from the registered
/// family's root; the final branch is restricted to the exact 234-class
/// allow-list and therefore is not prefix-based inference.
pub fn retail_gameplay_direct_parent_class(class: &str) -> Option<&'static str> {
    match class {
        "CHero" | "CUnit" | "CButton" | "CTalent" | "CAbil" | "CEffect" | "CBehavior"
        | "CValidator" | "CWeapon" | "CMover" | "CAccumulator" | "CRequirement"
        | "CRequirementNode" | "CTargetSort" | "CUpgrade" | "CKinetic" => None,

        "CAbilArmMagazine" | "CAbilRevive" => Some("CAbilQueueable"),
        "CAbilEffectInstant" | "CAbilEffectTarget" => Some("CAbilEffect"),
        "CAbilMorphPlacement" => Some("CAbilMorph"),
        "CAbilRedirectInstant" | "CAbilRedirectTarget" => Some("CAbilRedirect"),

        "CKineticDistance" | "CKineticFollow" | "CKineticRotate" | "CKineticSequence"
        | "CKineticSet" | "CKineticTranslate" => Some("CKinetic"),

        "CEffectResponse" => Some("CEffect"),
        "CEffectModifiable" => Some("CEffectResponse"),
        "CEffectCreateHealer" | "CEffectDamage" => Some("CEffectModifiable"),
        "CEffectLaunchMissileAdvanced" => Some("CEffectLaunchMissile"),
        "CEffectAbortChannelOrders"
        | "CEffectAbortMissile"
        | "CEffectAddTrackedUnit"
        | "CEffectApplyBehavior"
        | "CEffectApplyForce"
        | "CEffectApplyKinetic"
        | "CEffectCancelOrder"
        | "CEffectClearTrackedUnits"
        | "CEffectCreatePersistent"
        | "CEffectCreateUnit"
        | "CEffectDestroyPersistent"
        | "CEffectEnumArea"
        | "CEffectEnumMagazine"
        | "CEffectEnumTrackedUnits"
        | "CEffectEnumTransport"
        | "CEffectIssueOrder"
        | "CEffectLaunchMissile"
        | "CEffectModifyBehaviorBuffDuration"
        | "CEffectModifyUnit"
        | "CEffectRedirectMissile"
        | "CEffectReleaseMagazine"
        | "CEffectRemoveBehavior"
        | "CEffectRemoveKinetic"
        | "CEffectRemoveTrackedUnit"
        | "CEffectReturnMagazine"
        | "CEffectTeleport"
        | "CEffectTransferBehavior"
        | "CEffectUseCalldown"
        | "CEffectUseMagazine" => Some("CEffectResponse"),

        "CRequirementAnd"
        | "CRequirementConst"
        | "CRequirementCountAbil"
        | "CRequirementCountBehavior"
        | "CRequirementCountUnit"
        | "CRequirementCountUpgrade"
        | "CRequirementDiv"
        | "CRequirementEq"
        | "CRequirementGT"
        | "CRequirementGTE"
        | "CRequirementLT"
        | "CRequirementLTE"
        | "CRequirementMod"
        | "CRequirementMul"
        | "CRequirementNE"
        | "CRequirementNot"
        | "CRequirementOdd"
        | "CRequirementOr"
        | "CRequirementSum"
        | "CRequirementXor" => Some("CRequirementNode"),

        "CValidatorEffectAlias" | "CValidatorEffectCompare" | "CValidatorEffectDamage" => {
            Some("CValidatorEffect")
        }
        "CValidatorEffectCompareDodged" | "CValidatorEffectCompareEvaded" => {
            Some("CValidatorEffectCompare")
        }
        "CValidatorLocationArc"
        | "CValidatorLocationCanPathingCastTo"
        | "CValidatorLocationCompareCliffLevel"
        | "CValidatorLocationCompareRange"
        | "CValidatorLocationCreep"
        | "CValidatorLocationCrossChasm"
        | "CValidatorLocationCrossCliff"
        | "CValidatorLocationEnumArea"
        | "CValidatorLocationGroundPathingNearWall"
        | "CValidatorLocationInPlayableMapArea"
        | "CValidatorLocationPathable"
        | "CValidatorLocationPlacement"
        | "CValidatorLocationShrub"
        | "CValidatorLocationType"
        | "CValidatorLocationVision"
        | "CValidatorMissilePlacement" => Some("CValidatorLocation"),
        "CValidatorPlayerAI"
        | "CValidatorPlayerAlliance"
        | "CValidatorPlayerCompare"
        | "CValidatorPlayerHeroHasMountCategory"
        | "CValidatorPlayerRequirement"
        | "CValidatorPlayerTalent" => Some("CValidatorPlayer"),
        "CValidatorPlayerCompareHeroMasteryTier"
        | "CValidatorPlayerCompareResult"
        | "CValidatorPlayerCompareType" => Some("CValidatorPlayerCompare"),
        "CValidatorUnitAbil"
        | "CValidatorUnitArmorLevel"
        | "CValidatorUnitBehaviorAlias"
        | "CValidatorUnitBehaviorState"
        | "CValidatorUnitCompare"
        | "CValidatorUnitCompareBehaviorCount"
        | "CValidatorUnitCompareBehaviorDuration"
        | "CValidatorUnitCompareBehaviorProbeHits"
        | "CValidatorUnitCompareTokenCount"
        | "CValidatorUnitDetected"
        | "CValidatorUnitFilters"
        | "CValidatorUnitFlying"
        | "CValidatorUnitHasBehavior"
        | "CValidatorUnitHasBehaviorShield"
        | "CValidatorUnitIsHero"
        | "CValidatorUnitKinetic"
        | "CValidatorUnitLastDamagePlayer"
        | "CValidatorUnitMissileNullified"
        | "CValidatorUnitMover"
        | "CValidatorUnitOrder"
        | "CValidatorUnitOrderQueue"
        | "CValidatorUnitOrderTargetPathable"
        | "CValidatorUnitOrderTargetType"
        | "CValidatorUnitPathable"
        | "CValidatorUnitPathing"
        | "CValidatorUnitScanning"
        | "CValidatorUnitState"
        | "CValidatorUnitTimeElapsed"
        | "CValidatorUnitType"
        | "CValidatorUnitWeaponAnimating"
        | "CValidatorUnitWeaponCanTargetUnit"
        | "CValidatorUnitWeaponFiring"
        | "CValidatorUnitWeaponPlane" => Some("CValidatorUnit"),
        "CValidatorUnitCompareAbilStage"
        | "CValidatorUnitCompareAttackPriority"
        | "CValidatorUnitCompareCargo"
        | "CValidatorUnitCompareChargeUsed"
        | "CValidatorUnitCompareCooldown"
        | "CValidatorUnitCompareDamageDealtTime"
        | "CValidatorUnitCompareDamageTakenTime"
        | "CValidatorUnitCompareDeath"
        | "CValidatorUnitCompareField"
        | "CValidatorUnitCompareKillCount"
        | "CValidatorUnitCompareMarkerCount"
        | "CValidatorUnitCompareMoverPhase"
        | "CValidatorUnitCompareOrderCount"
        | "CValidatorUnitCompareOrderTargetRange"
        | "CValidatorUnitCompareSpeed"
        | "CValidatorUnitCompareVeterancyLevel"
        | "CValidatorUnitCompareVital"
        | "CValidatorUnitCompareVitality"
        | "CValidatorUnitCompareWeaponCooldown"
        | "CValidatorUnitCompareWeaponLegacyState"
        | "CValidatorUnitCompareWeaponStrafeState" => Some("CValidatorUnitCompare"),

        _ => {
            let family = retail_gameplay_family_for_class(class)?;
            let root = retail_gameplay_family_root_class(family)?;
            (class != root).then_some(root)
        }
    }
}

/// Root-to-concrete engine class chain. Unknown classes, cross-family edges,
/// and cycles are rejected rather than repaired or guessed.
pub fn retail_gameplay_class_default_chain(class: &str) -> Option<Vec<&'static str>> {
    let family = retail_gameplay_engine_family_for_class(class)?;
    let mut chain = Vec::new();
    let mut current = retail_gameplay_canonical_engine_class(class)?;
    loop {
        if chain.contains(&current) || chain.len() >= RETAIL_GAMEPLAY_ENGINE_HIERARCHY_CLASS_COUNT {
            return None;
        }
        chain.push(current);
        let Some(parent) = retail_gameplay_direct_parent_class(current) else {
            break;
        };
        if retail_gameplay_engine_family_for_class(parent) != Some(family) {
            return None;
        }
        current = parent;
    }
    chain.reverse();
    Some(chain)
}

pub fn parse_catalog(blob: &Blob) -> Result<Arc<[CatalogRecord]>, StormMapFormatError> {
    let text = std::str::from_utf8(blob.bytes()).map_err(|_| StormMapFormatError::Utf8)?;
    let document =
        Document::parse(text).map_err(|error| StormMapFormatError::Xml(error.to_string()))?;
    let mut records = Vec::new();
    for node in document
        .root_element()
        .children()
        .filter(|node| node.is_element())
    {
        // Blizzard catalog defaults are real inherited records, not editor
        // metadata.  Dropping `<CWater default="1">` loses TextureKey,
        // tiling and the default state; the same rule also affects default
        // CActor/CModel fields.  Give each class default a private key so the
        // resolver can apply it only to records of that exact catalog class.
        let class = node.tag_name().name();
        let id = if let Some(id) = node.attribute("id") {
            Arc::<str>::from(id)
        } else if node.attribute("default").is_some_and(|value| value != "0") {
            Arc::<str>::from(format!("__default__:{class}"))
        } else if class.starts_with('S') {
            // HotS ships anonymous top-level structure defaults next to the
            // catalog records that consume them.  For example SMarker owns
            // MatchFlags.Link and MismatchFlags.Id; CEffect.Marker only
            // overrides its Link.  Dropping SMarker therefore changes effect
            // identity even when every CEffect record was parsed losslessly.
            Arc::<str>::from(format!("__struct_default__:{class}"))
        } else {
            continue;
        };
        let mut fields = Vec::new();
        // Catalog constants are top-level scalar records rather than child
        // fields. They participate in the same ordered mod override graph as
        // CUnit/CActor records and are referenced by authored values such as
        // `<Speed value="$HeroBaseMovementSpeed"/>` and hero radius macros.
        // Preserve the source expression; evaluation belongs to the typed
        // resolver, where constants from all active dependency layers exist.
        if node.tag_name().name().eq_ignore_ascii_case("const") {
            if let Some(value) = node.attribute("value") {
                fields.push((Arc::from("Value"), Arc::from(value)));
            }
            if let Some(value) = node.attribute("evaluateAsExpression") {
                fields.push((Arc::from("EvaluateAsExpression"), Arc::from(value)));
            }
        }
        let mut actions = Vec::new();
        for child in node.children().filter(|child| child.is_element()) {
            collect_catalog_fields(child, child.tag_name().name(), &mut fields);
            collect_catalog_actions(child, child.tag_name().name(), &mut actions);
        }
        let mut nodes = Vec::new();
        collect_catalog_nodes(node, "", None, &mut nodes);
        records.push(CatalogRecord {
            class: Arc::from(node.tag_name().name()),
            id,
            parent: node.attribute("parent").map(Arc::from),
            unit_name: node.attribute("unitName").map(Arc::from),
            fields: fields.into(),
            actions: actions.into(),
            nodes: nodes.into(),
        });
    }
    Ok(records.into())
}

fn collect_catalog_nodes(
    node: roxmltree::Node<'_, '_>,
    path: &str,
    parent: Option<u32>,
    nodes: &mut Vec<CatalogNode>,
) {
    let attributes = node
        .attributes()
        .map(|attribute| (Arc::from(attribute.name()), Arc::from(attribute.value())))
        .collect::<Vec<_>>();
    let node_index = nodes.len() as u32;
    nodes.push(CatalogNode {
        path: Arc::from(path),
        parent,
        attributes: attributes.into(),
    });

    for child in node.children().filter(|child| child.is_element()) {
        let child_path = if path.is_empty() {
            child.tag_name().name().to_owned()
        } else {
            format!("{path}.{}", child.tag_name().name())
        };
        collect_catalog_nodes(child, &child_path, Some(node_index), nodes);
    }
}

/// Reads Blizzard GameData include manifests without treating them as catalog
/// records. Catalog override semantics are order-sensitive, so the native
/// viewer must follow `<Includes><Catalog path=.../>` instead of sorting every
/// XML file from every installed mod into one global namespace.
pub fn parse_catalog_includes(blob: &Blob) -> Result<Arc<[Arc<str>]>, StormMapFormatError> {
    let text = std::str::from_utf8(blob.bytes()).map_err(|_| StormMapFormatError::Utf8)?;
    let document =
        Document::parse(text).map_err(|error| StormMapFormatError::Xml(error.to_string()))?;
    let includes = document
        .descendants()
        .filter(|node| node.is_element() && node.has_tag_name("Catalog"))
        .filter_map(|node| node.attribute("path"))
        .filter(|path| !path.trim().is_empty())
        .map(|path| Arc::<str>::from(path.replace('\\', "/")))
        .collect::<Vec<_>>();
    Ok(includes.into())
}

fn collect_catalog_actions(
    node: roxmltree::Node<'_, '_>,
    path: &str,
    actions: &mut Vec<CatalogAction>,
) {
    // Actor model state is authored as paired attributes, for example:
    //   <On Terms="AnimDone; ...; AnimName Build"
    //       Send="ModelSwap Storm_Building_..._Gate"/>
    // Flattening attributes independently would lose that pairing, so retain
    // the small semantic tuple here while keeping the rest of the catalog
    // representation compact.
    if node.has_tag_name("On") || node.has_tag_name("Remove") {
        let index = node.attribute("index").filter(|value| !value.is_empty());
        let (terms, send) = (node.attribute("Terms"), node.attribute("Send"));
        if (terms.is_some() && send.is_some()) || (index.is_some() && (terms.is_some() || send.is_some())) {
            actions.push(CatalogAction {
                path: Arc::from(path),
                terms: Arc::from(terms.unwrap_or_default()),
                send: Arc::from(send.unwrap_or_default()),
                removed: node.has_tag_name("Remove"),
                target: node.attribute("Target").map(Arc::from),
                index: index.map(Arc::from),
                terms_authored: terms.is_some(),
                send_authored: send.is_some(),
            });
        }
    } else if node.has_tag_name("Do") {
        // `CActorEventMacroRunnable` lists unconditional (optionally
        // term-guarded) messages run by `EventMacroRun`. They have no event
        // head, so `Terms` may be absent.
        if let Some(send) = node.attribute("Send") {
            actions.push(CatalogAction {
                path: Arc::from(path),
                terms: Arc::from(node.attribute("Terms").unwrap_or_default()),
                send: Arc::from(send),
                removed: false,
                target: node.attribute("Target").map(Arc::from),
                index: None,
                terms_authored: node.attribute("Terms").is_some(),
                send_authored: true,
            });
        }
    }
    for child in node.children().filter(|child| child.is_element()) {
        let nested = format!("{path}.{}", child.tag_name().name());
        collect_catalog_actions(child, &nested, actions);
    }
}

fn collect_catalog_fields(
    node: roxmltree::Node<'_, '_>,
    path: &str,
    fields: &mut Vec<(Arc<str>, Arc<str>)>,
) {
    // CFootprint is an indexed mini-grid. Preserve the layer identity and row
    // order instead of flattening Check/Place into the same `Layers.Rows`
    // key. Collision, placement and vision are independent in retail data.
    if node.has_tag_name("Layers") {
        if let Some(index) = node.attribute("index") {
            if let Some(area) = node.attribute("Area") {
                fields.push((Arc::from(format!("{path}.{index}.Area")), Arc::from(area)));
            }
            for (ordinal, row) in node
                .children()
                .filter(|child| child.is_element() && child.has_tag_name("Rows"))
                .enumerate()
            {
                if let Some(value) = row.attribute("value") {
                    fields.push((Arc::from(format!("{path}.{index}.Rows")), Arc::from(value)));
                    // Retail overlays may replace only selected footprint
                    // rows (`Rows index="2"`). Keep an indexed alias as well
                    // as the ordered compatibility field so the resolver can
                    // merge sparse mod layers without treating them as a new,
                    // shorter footprint.
                    let row_index = row
                        .attribute("index")
                        .and_then(|value| value.parse::<usize>().ok())
                        .unwrap_or(ordinal);
                    fields.push((
                        Arc::from(format!("{path}.{index}.Rows.{row_index}")),
                        Arc::from(value),
                    ));
                }
            }
            for positive in node
                .descendants()
                .filter(|child| child.is_element() && child.has_tag_name("Positive"))
            {
                if let (Some(flag), Some(value)) =
                    (positive.attribute("index"), positive.attribute("value"))
                {
                    fields.push((
                        Arc::from(format!("{path}.{index}.Positive.{flag}")),
                        Arc::from(value),
                    ));
                }
            }
        }
    }
    // Some HotS renderer data is encoded in attributes on array entries rather
    // than child <... value="..."/> nodes. Preserve the semantic index and
    // multipliers that the CLight runtime needs; flattening only child values
    // loses Key/Fill/Back identity and silently treats all light colors alike.
    if node.has_tag_name("DirectionalLight") {
        if let Some(index) = node.attribute("index") {
            fields.push((Arc::from(format!("{path}.Index")), Arc::from(index)));
        }
        for attribute in ["ColorMultiplier", "SpecColorMultiplier"] {
            if let Some(value) = node.attribute(attribute) {
                fields.push((Arc::from(format!("{path}.{attribute}")), Arc::from(value)));
            }
        }
    } else if node.has_tag_name("Param") {
        if let Some(index) = node.attribute("index") {
            fields.push((Arc::from(format!("{path}.Index")), Arc::from(index)));
        }
    } else if node.has_tag_name("ToDInfoArray") {
        for attribute in ["OperatorHDR", "Colorize", "AmbientEnvironmentMultiplier"] {
            if let Some(value) = node.attribute(attribute) {
                fields.push((Arc::from(format!("{path}.{attribute}")), Arc::from(value)));
            }
        }
    } else if node.has_tag_name("Host") {
        if let Some(subject) = node.attribute("Subject") {
            fields.push((Arc::from(format!("{path}.Subject")), Arc::from(subject)));
        }
    } else if node.has_tag_name("HostSiteOps")
        || node.has_tag_name("LaunchSiteOps")
        || node.has_tag_name("ImpactPointSiteOps")
    {
        if let Some(ops) = node.attribute("Ops") {
            fields.push((Arc::from(format!("{path}.Ops")), Arc::from(ops)));
        }
    } else if node.has_tag_name("AttachQuery")
        || node.has_tag_name("AttachQuerySource")
        || node.has_tag_name("AttachQueryTarget")
    {
        if let Some(methods) = node.attribute("Methods") {
            fields.push((Arc::from(format!("{path}.Methods")), Arc::from(methods)));
        }
        if let Some(fallback) = node.attribute("Fallback") {
            fields.push((Arc::from(format!("{path}.Fallback")), Arc::from(fallback)));
        }
    } else if node.has_tag_name("Aspects") {
        // Actor model selection can live entirely in attributes, for example:
        //   <Aspects RegardsAs="Friendly" Model="TownMoonwellL2"/>
        // The old scalar-only flattener discarded this and consequently lost
        // team variants (and, for actors whose base Model is ##unitName##, the
        // only authored specialization). Keep each relationship as a distinct
        // field so the catalog resolver can apply the same static observer
        // relationship used by the map renderer.
        if let (Some(regards_as), Some(model)) =
            (node.attribute("RegardsAs"), node.attribute("Model"))
        {
            fields.push((
                Arc::from(format!("{path}.{regards_as}.Model")),
                Arc::from(model),
            ));
        }
        // Battlefield of Eternity and Infernal Shrines select the complete
        // Heaven/Hell visual family by the world-owner player id. This is not
        // equivalent to RegardsAs and is serialized as an attribute on the
        // Aspects array entry, so the scalar child flattener cannot see it.
        if let (Some(player_id), Some(model)) = (
            node.attribute("ModelOwnerHasPlayerId"),
            node.attribute("Model"),
        ) {
            fields.push((
                Arc::from(format!("{path}.PlayerId.{}.Model", player_id.trim())),
                Arc::from(model),
            ));
        }
    }

    if let Some(value) = node.attribute("value") {
        fields.push((Arc::from(path), Arc::from(value)));
        // Unit collision and plane arrays use indexed scalar entries such as
        // `<Collide index="Ground" value="1"/>`. Keep an indexed alias while
        // retaining the historical unindexed field for existing consumers.
        if let Some(index) = node.attribute("index") {
            fields.push((Arc::from(format!("{path}.{index}")), Arc::from(value)));
        }
    } else {
        // Newer HotS catalog writers often serialize vector values as X/Y/Z
        // attributes instead of a single comma-separated `value`. Keep the
        // same normalized field shape so CModel ScaleMin/ScaleMax and similar
        // authored vectors remain available to the importer.
        let x = node.attribute("X").or_else(|| node.attribute("x"));
        let y = node.attribute("Y").or_else(|| node.attribute("y"));
        let z = node.attribute("Z").or_else(|| node.attribute("z"));
        if x.is_some() || y.is_some() || z.is_some() {
            // Actor site operators frequently author just one non-zero axis
            // (`<Up Z="-1"/>`, `<LocalOffset Y="-0.5"/>`). Requiring both
            // X and Y discarded those exact rotations/offsets and made
            // compound targeting guides collapse on top of one another.
            // A missing component is the inherited one, which this flat text
            // cannot express; zero is right only where nothing is inherited.
            // Consumers of inherited vectors read `nodes` (CLight does).
            let encoded = format!(
                "{},{},{}",
                x.unwrap_or("0"),
                y.unwrap_or("0"),
                z.unwrap_or("0")
            );
            fields.push((Arc::from(path), Arc::from(encoded)));
        }
    }
    // HotS catalog arrays are not uniform: some animation supplements use a
    // FilePath attribute on RequiredAnimsEx itself, while other records nest a
    // FilePath/value child. Flatten both shapes to the same dotted key so the
    // typed resolver does not need XML-format exceptions.
    if let Some(file_path) = node.attribute("FilePath") {
        fields.push((Arc::from(format!("{path}.FilePath")), Arc::from(file_path)));
    }
    for child in node.children().filter(|child| child.is_element()) {
        let nested = format!("{path}.{}", child.tag_name().name());
        collect_catalog_fields(child, &nested, fields);
    }
}

#[derive(Debug, Clone)]
pub struct TerrainCellFlags {
    pub version: u32,
    pub width: u32,
    pub height: u32,
    pub cells: Arc<[u8]>,
}

impl TerrainCellFlags {
    /// Parse StormMap `t3CellFlags` (LFCT). Each byte describes one terrain
    /// cell as a bit mask. Bit 2 (`0x04`) is the authored hidden-terrain flag.
    /// It is commonly combined with the other low bits, so all of `0x04` through
    /// `0x07` hide the base height-field cell. Treating the low nibble as an enum
    /// and comparing it with `0x03` misses the actual openings and removes cliff
    /// topology cells instead.
    pub fn parse(blob: &Blob) -> Result<Self, StormMapFormatError> {
        let bytes = blob.bytes();
        if bytes.get(0..4) != Some(b"LFCT") {
            return Err(StormMapFormatError::Magic("t3CellFlags"));
        }
        let version = u32_at(bytes, 4)?;
        let width = u32_at(bytes, 24)?;
        let height = u32_at(bytes, 28)?;
        if width == 0 || height == 0 {
            return Err(StormMapFormatError::Invalid("t3CellFlags dimensions"));
        }
        let count = (width as usize)
            .checked_mul(height as usize)
            .ok_or(StormMapFormatError::Overflow)?;
        let payload = bytes
            .get(
                32..32usize
                    .checked_add(count)
                    .ok_or(StormMapFormatError::Overflow)?,
            )
            .ok_or(StormMapFormatError::Truncated("t3CellFlags"))?;
        Ok(Self {
            version,
            width,
            height,
            cells: Arc::from(payload),
        })
    }

    pub fn cell(&self, x: usize, y: usize) -> Option<u8> {
        if x >= self.width as usize || y >= self.height as usize {
            return None;
        }
        self.cells.get(y * self.width as usize + x).copied()
    }

    pub fn is_hidden(&self, x: usize, y: usize) -> bool {
        self.cell(x, y)
            .is_some_and(|flags| (flags & Self::HIDDEN_TERRAIN) != 0)
    }

    pub fn hidden_count(&self) -> usize {
        self.cells
            .iter()
            .filter(|flags| (**flags & Self::HIDDEN_TERRAIN) != 0)
            .count()
    }

    pub const HIDDEN_TERRAIN: u8 = 0x04;

    // Compatibility aliases for downstream tools that still use the historical
    // "hole" name. Their semantics are the native LFCT hidden-terrain bit.
    pub fn is_hole(&self, x: usize, y: usize) -> bool {
        self.is_hidden(x, y)
    }

    pub fn hole_count(&self) -> usize {
        self.hidden_count()
    }
}

/// StormMap `CellAttribute_*` payload normalized to the terrain-cell lattice.
///
/// These files are serialized bit arrays: the leading little-endian dword is
/// the number of bits and every terrain cell contributes eight bits. For Pnp
/// those bits are the eight triangular placement sectors around the centre of
/// the terrain quad. Keeping the source byte intact is important: mixed bytes
/// are exact sub-cell contours, not scalar coverage values or flag enums.
#[derive(Debug, Clone)]
pub struct TerrainCellAttribute {
    pub bit_count: u32,
    pub width: u32,
    pub height: u32,
    pub cells: Arc<[u8]>,
}

#[derive(Debug, Clone)]
pub struct MapInfo {
    pub version: u32,
    pub width: u32,
    pub height: u32,
    pub playable_bounds: [u32; 4],
    pub base_height: f32,
    pub fog_type: Arc<str>,
    pub tile_set: Arc<str>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MapRegionShape {
    Rect {
        quad: [f32; 4],
    },
    Circle {
        center: [f32; 2],
        radius: f32,
    },
    Diamond {
        center: [f32; 2],
        width: f32,
        height: f32,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct MapRegion {
    pub id: Arc<str>,
    pub name: Arc<str>,
    pub shapes: Arc<[MapRegionShape]>,
}

fn region_values<const N: usize>(raw: &str) -> Option<[f32; N]> {
    let values = raw
        .split(',')
        .map(str::trim)
        .map(str::parse::<f32>)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    values.try_into().ok()
}

/// Parses the retail StormMap `Regions` XML. Gameplay visibility regions use
/// only these three native primitives across the shipped HotS battlegrounds.
pub fn parse_regions(blob: &Blob) -> Result<Arc<[MapRegion]>, StormMapFormatError> {
    let text = std::str::from_utf8(blob.bytes()).map_err(|_| StormMapFormatError::Utf8)?;
    let document =
        Document::parse(text).map_err(|error| StormMapFormatError::Xml(error.to_string()))?;
    let mut regions = Vec::new();
    for region in document
        .root_element()
        .children()
        .filter(|node| node.is_element() && node.has_tag_name("region"))
    {
        let id = Arc::<str>::from(region.attribute("id").unwrap_or_default());
        let name = Arc::<str>::from(
            region
                .children()
                .find(|node| node.is_element() && node.has_tag_name("name"))
                .and_then(|node| node.attribute("value"))
                .unwrap_or_default(),
        );
        let mut shapes = Vec::new();
        for shape in region
            .children()
            .filter(|node| node.is_element() && node.has_tag_name("shape"))
        {
            let child_value = |tag: &str| {
                shape
                    .children()
                    .find(|node| node.is_element() && node.has_tag_name(tag))
                    .and_then(|node| node.attribute("value"))
            };
            match shape.attribute("type").unwrap_or_default() {
                "rect" => {
                    if let Some(quad) = child_value("quad").and_then(region_values::<4>) {
                        shapes.push(MapRegionShape::Rect { quad });
                    }
                }
                "circle" => {
                    if let (Some(center), Some(radius)) = (
                        child_value("center").and_then(region_values::<2>),
                        child_value("radius").and_then(|value| value.parse::<f32>().ok()),
                    ) {
                        shapes.push(MapRegionShape::Circle { center, radius });
                    }
                }
                "diamond" => {
                    if let (Some(center), Some(width), Some(height)) = (
                        child_value("center").and_then(region_values::<2>),
                        child_value("width").and_then(|value| value.parse::<f32>().ok()),
                        child_value("height").and_then(|value| value.parse::<f32>().ok()),
                    ) {
                        shapes.push(MapRegionShape::Diamond {
                            center,
                            width,
                            height,
                        });
                    }
                }
                _ => {}
            }
        }
        regions.push(MapRegion {
            id,
            name,
            shapes: shapes.into(),
        });
    }
    Ok(regions.into())
}

impl MapInfo {
    /// Parse the retail MapInfo header used by SC2/HotS StormMaps. Playable
    /// bounds are gameplay data: cells outside them are blocked, not inferred
    /// from visible terrain geometry.
    pub fn parse(blob: &Blob) -> Result<Self, StormMapFormatError> {
        let bytes = blob.bytes();
        if bytes.get(0..4) != Some(b"IpaM") && bytes.get(0..4) != Some(b"MapI") {
            return Err(StormMapFormatError::Magic("MapInfo"));
        }
        let mut cursor = 4_usize;
        let read_u32 = |cursor: &mut usize| -> Result<u32, StormMapFormatError> {
            let value = u32_at(bytes, *cursor)?;
            *cursor = (*cursor)
                .checked_add(4)
                .ok_or(StormMapFormatError::Overflow)?;
            Ok(value)
        };
        let read_string = |cursor: &mut usize| -> Result<Arc<str>, StormMapFormatError> {
            let tail = bytes
                .get(*cursor..)
                .ok_or(StormMapFormatError::Invalid("MapInfo string"))?;
            let length = tail
                .iter()
                .position(|byte| *byte == 0)
                .ok_or(StormMapFormatError::Invalid("MapInfo unterminated string"))?;
            let value =
                std::str::from_utf8(&tail[..length]).map_err(|_| StormMapFormatError::Utf8)?;
            *cursor = (*cursor)
                .checked_add(length + 1)
                .ok_or(StormMapFormatError::Overflow)?;
            Ok(Arc::from(value))
        };
        let version = read_u32(&mut cursor)?;
        if version >= 0x18 {
            let _ = read_u32(&mut cursor)?;
            let _ = read_u32(&mut cursor)?;
        }
        let width = read_u32(&mut cursor)?;
        let height = read_u32(&mut cursor)?;
        let small_preview_type = read_u32(&mut cursor)?;
        if small_preview_type == 2 {
            let _ = read_string(&mut cursor)?;
        }
        let large_preview_type = read_u32(&mut cursor)?;
        if large_preview_type == 2 {
            let _ = read_string(&mut cursor)?;
        }
        if version >= 0x1f {
            let _ = read_string(&mut cursor)?;
        }
        if version >= 0x26 {
            let _ = read_string(&mut cursor)?;
        }
        if version >= 0x1f {
            let _ = read_u32(&mut cursor)?;
        }
        let _ = read_u32(&mut cursor)?;
        let fog_type = read_string(&mut cursor)?;
        let tile_set = read_string(&mut cursor)?;
        let playable_bounds = [
            read_u32(&mut cursor)?,
            read_u32(&mut cursor)?,
            read_u32(&mut cursor)?,
            read_u32(&mut cursor)?,
        ];
        let base_height = read_u32(&mut cursor)? as f32 / 4096.0;
        Ok(Self {
            version,
            width,
            height,
            playable_bounds,
            base_height,
            fog_type,
            tile_set,
        })
    }
}

/// [сессия sim-host, 2026-12-03] A player of the MapInfo player list (`0x6d04b0`, 0x1b0-byte entry of the map
/// info object: `+0` id, `+4` control: 1 user, 2 computer, 3 neutral, 4 hostile).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapInfoPlayer {
    pub id: u8,
    pub control: u32,
    pub start_location_id: u32,
    /// `+0x68` fixed-string race catalog id (`Prot`, `Terr`, ...).
    pub race: Arc<str>,
}

/// The engine's stream reads used by the MapInfo loader (`0x6d16e0`, read mode): raw bytes `0x2721b0`,
/// u32 arrays `0x2d53e0`, strings `0x2d4f30`. A string's format follows its destination: a fixed buffer of
/// capacity `cap` (flags & 3 = 0) is a zero-terminated string shorter than `cap`; a growable string is a u16
/// length (a 0 byte after a non-zero length extends it: `(length << 16) + next u16`) and that many non-zero
/// bytes.
struct MapInfoReader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> MapInfoReader<'a> {
    fn take(&mut self, count: usize) -> Result<&[u8], StormMapFormatError> {
        let end = self.at.checked_add(count).ok_or(StormMapFormatError::Overflow)?;
        let out = self.bytes.get(self.at..end).ok_or(StormMapFormatError::Truncated("MapInfo"))?;
        self.at = end;
        Ok(out)
    }

    fn u32(&mut self) -> Result<u32, StormMapFormatError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    fn u16(&mut self) -> Result<u16, StormMapFormatError> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }

    fn fixed_string(&mut self, capacity: usize) -> Result<&'a [u8], StormMapFormatError> {
        let tail = self.bytes.get(self.at..).unwrap_or_default();
        let length = tail.iter().position(|&b| b == 0).ok_or(StormMapFormatError::Truncated("MapInfo string"))?;
        if length >= capacity {
            return Err(StormMapFormatError::Invalid("MapInfo string longer than its buffer"));
        }
        let value = &self.bytes[self.at..self.at + length];
        self.at += length + 1;
        Ok(value)
    }

    fn growable_string(&mut self) -> Result<(), StormMapFormatError> {
        let mut length = u32::from(self.u16()?);
        if length != 0 && self.bytes.get(self.at) == Some(&0) {
            self.at += 1;
            length = (length << 16) + u32::from(self.u16()?);
        }
        if self.take(length as usize)?.contains(&0) {
            return Err(StormMapFormatError::Invalid("MapInfo string with a zero byte"));
        }
        Ok(())
    }

    /// A u32 the loader range-checks (an out-of-range value fails the load).
    fn checked(&mut self, valid: impl Fn(u32) -> bool, what: &'static str) -> Result<u32, StormMapFormatError> {
        let value = self.u32()?;
        if valid(value) { Ok(value) } else { Err(StormMapFormatError::Invalid(what)) }
    }
}

/// [сессия sim-host, 2026-12-03] The MapInfo player list, read as the engine's loader `0x6d16e0` reads it:
/// magic `'MapI'` (u32), version (≤ 0x27), the header `0x6cf410` (read here field by field for versions 0x12..=0x27,
/// all retail maps are 0x27; older versions take other paths and are refused), the player count (≤ 16) and the
/// players `0x6d04b0`. The header's checksum (version ≥ 0x18, compared with `0x6cea70`) is not checked.
pub fn parse_map_players(blob: &Blob) -> Result<Vec<MapInfoPlayer>, StormMapFormatError> {
    parse_map_details(blob).map(|details| details.players)
}

/// What `0x9a53c6` / `0x9a6340` take from the map info object (`0x980450`, whose header copy starts at `+0x9f8`): the
/// base height `+0x560` (20.12) and the flags `+0x808`; with the players of [`parse_map_players`].
pub struct MapInfoDetails {
    pub players: Vec<MapInfoPlayer>,
    /// `None` below version 0x13, which has no such field.
    pub base_height: Option<i32>,
    pub flags: u32,
}

pub fn parse_map_details(blob: &Blob) -> Result<MapInfoDetails, StormMapFormatError> {
    let mut r = MapInfoReader { bytes: blob.bytes(), at: 0 };
    if r.u32()? != 0x4d61_7049 {
        return Err(StormMapFormatError::Magic("MapInfo"));
    }
    let version = r.u32()?;
    if !(0x12..=0x27).contains(&version) {
        return Err(StormMapFormatError::Invalid("MapInfo version outside 0x12..=0x27"));
    }
    let v = |at_least: u32| version >= at_least;
    if v(0x18) {
        r.take(8)?; // checksum
    }
    r.checked(|w| (1..=0x100).contains(&w), "MapInfo width")?;
    r.checked(|h| (1..=0x100).contains(&h), "MapInfo height")?;
    if r.checked(|t| t < 3, "MapInfo small preview type")? == 2 {
        r.fixed_string(260)?; // +0x10
    }
    if v(0x16) && r.checked(|t| t <= 2, "MapInfo large preview type")? == 2 {
        r.fixed_string(260)?; // +0x138
    }
    if v(0x1c) {
        r.fixed_string(260)?; // +0x258
    }
    if v(0x25) {
        r.fixed_string(260)?; // +0x378
    }
    if v(0x1d) {
        r.checked(|x| (1..=4).contains(&x), "MapInfo +0x498")?;
    }
    r.checked(|x| x <= 2, "MapInfo +0x49c")?; // version ≥ 0xb
    r.fixed_string(80)?; // +0x4f8 fog
    r.fixed_string(80)?; // +0x4a0 tile set
    for _ in 0..4 {
        r.checked(|b| b <= 0x100, "MapInfo playable bounds")?; // +0x550
    }
    let base_height = if v(0x13) { Some(r.u32()? as i32) } else { None }; // +0x560
    r.checked(|x| x <= 1, "MapInfo +0x568")?; // version ≥ 0xe
    r.fixed_string(260)?; // +0x570
    if v(0x17) {
        r.growable_string()?; // +0x6a8
    }
    if v(0x14) {
        r.checked(|x| x <= 2, "MapInfo +0x690")?;
        r.checked(|x| x.wrapping_add(1) <= 9, "MapInfo +0x694")?;
        r.checked(|x| x.wrapping_add(0x640) <= 0xc80, "MapInfo +0x698")?;
        r.checked(|x| x.wrapping_add(0x4b0) <= 0x960, "MapInfo +0x69c")?;
        r.checked(|x| x <= 0x640, "MapInfo +0x6a0")?;
        r.checked(|x| x <= 0x4b0, "MapInfo +0x6a4")?;
    }
    if v(0x23) {
        r.fixed_string(260)?; // +0x6b8
        r.growable_string()?; // +0x7d8
    }
    if v(0x27) {
        r.growable_string()?; // +0x7f8
    }
    let flags = r.u32()?; // +0x808 (version ≥ 0x12)
    if v(0x15) {
        r.checked(|x| x.wrapping_add(1) <= 2, "MapInfo +0x80c")?;
    }
    if v(0x1e) {
        r.checked(|x| x <= 2, "MapInfo +0x810")?;
    }
    if v(0x20) {
        r.u32()?; // +0x814
    }
    if v(0x19) {
        r.u32()?; // +0x818
        r.u32()?; // +0x81c
    }
    if v(0x1f) {
        r.take(1)?; // +0x820
    }
    if v(0x1a) {
        let count = r.checked(|n| n <= 0x3e7, "MapInfo +0x828 count")?;
        for _ in 0..count {
            r.fixed_string(80)?; // entry +0 (0x68-byte entries at [+0x838])
            r.u32()?; // +0x58
            if v(0x1b) {
                r.u32()?; // +0x5c
            }
            if v(0x24) {
                r.u32()?; // +0x60
            }
        }
    }
    if v(0x26) {
        r.growable_string()?; // +0x7e8
    }
    let count = r.checked(|n| n <= 16, "MapInfo player count")?;
    let players = (0..count)
        .map(|_| {
            let id = r.take(1)?[0];
            let control = r.checked(|c| c <= 4, "MapInfo player control")?;
            r.u32()?; // +0x60 (version ≥ 0xd)
            let race = std::str::from_utf8(r.fixed_string(256)?) // +0x68
                .map_err(|_| StormMapFormatError::Invalid("MapInfo player race string"))?;
            let race: Arc<str> = Arc::from(race);
            r.u32()?; // +0x170
            let start_location_id = r.u32()?; // +0x174 (version ≥ 6)
            r.u32()?; // +0x178 (version ≥ 0xf)
            r.fixed_string(40)?; // +0x180 (version ≥ 0x10)
            Ok::<_, StormMapFormatError>(MapInfoPlayer { id, control, start_location_id, race })
        })
        .collect::<Result<_, _>>()?;
    Ok(MapInfoDetails { players, base_height, flags })
}

impl TerrainCellAttribute {
    pub fn parse(blob: &Blob, width: u32, height: u32) -> Result<Self, StormMapFormatError> {
        if width == 0 || height == 0 {
            return Err(StormMapFormatError::Invalid("CellAttribute dimensions"));
        }
        let cell_count = (width as usize)
            .checked_mul(height as usize)
            .ok_or(StormMapFormatError::Overflow)?;
        let expected_bits = cell_count
            .checked_mul(8)
            .ok_or(StormMapFormatError::Overflow)?;
        let bit_count = u32_at(blob.bytes(), 0)?;
        if bit_count as usize != expected_bits {
            return Err(StormMapFormatError::Invalid("CellAttribute bit count"));
        }
        let payload = blob
            .bytes()
            .get(
                4..4usize
                    .checked_add(cell_count)
                    .ok_or(StormMapFormatError::Overflow)?,
            )
            .ok_or(StormMapFormatError::Truncated("CellAttribute"))?;
        if blob.len() != payload.len() + 4 {
            return Err(StormMapFormatError::Invalid("CellAttribute payload"));
        }
        Ok(Self {
            bit_count,
            width,
            height,
            cells: Arc::from(payload),
        })
    }

    pub fn cell(&self, x: usize, y: usize) -> Option<u8> {
        if x >= self.width as usize || y >= self.height as usize {
            return None;
        }
        self.cells.get(y * self.width as usize + x).copied()
    }

    pub fn set_sector_count(&self) -> usize {
        self.cells
            .iter()
            .map(|cell| cell.count_ones() as usize)
            .sum()
    }

    pub fn mixed_cell_count(&self) -> usize {
        self.cells
            .iter()
            .filter(|cell| **cell != 0 && **cell != u8::MAX)
            .count()
    }
}

#[derive(Debug, Clone)]
pub struct TerrainCliffLevels {
    pub version: u32,
    pub width: u32,
    pub height: u32,
    pub levels: Arc<[u16]>,
}

impl TerrainCliffLevels {
    /// Parse StormMap `t3SyncCliffLevel` (CLIF). Values below 0x40 are stored
    /// directly; packed values keep the level in the upper bits.
    pub fn parse(blob: &Blob) -> Result<Self, StormMapFormatError> {
        let bytes = blob.bytes();
        if bytes.get(0..4) != Some(b"CLIF") {
            return Err(StormMapFormatError::Magic("t3SyncCliffLevel"));
        }
        let version = u32_at(bytes, 4)?;
        let width = u32_at(bytes, 8)?;
        let height = u32_at(bytes, 12)?;
        if width == 0 || height == 0 {
            return Err(StormMapFormatError::Invalid("t3SyncCliffLevel dimensions"));
        }
        let count = (width as usize)
            .checked_mul(height as usize)
            .ok_or(StormMapFormatError::Overflow)?;
        let byte_count = count.checked_mul(2).ok_or(StormMapFormatError::Overflow)?;
        let payload = bytes
            .get(
                32..32usize
                    .checked_add(byte_count)
                    .ok_or(StormMapFormatError::Overflow)?,
            )
            .ok_or(StormMapFormatError::Truncated("t3SyncCliffLevel"))?;
        let levels = payload
            .chunks_exact(2)
            .map(|value| u16::from_le_bytes([value[0], value[1]]))
            .collect::<Vec<_>>();
        Ok(Self {
            version,
            width,
            height,
            levels: levels.into(),
        })
    }

    pub fn level(&self, x: usize, y: usize) -> u16 {
        let x = x.min(self.width as usize - 1);
        let y = y.min(self.height as usize - 1);
        let raw = self.levels[y * self.width as usize + x];
        if raw >= 0x40 {
            raw >> 6
        } else {
            raw
        }
    }

    pub fn decoded_range(&self) -> [u16; 2] {
        let mut min_level = u16::MAX;
        let mut max_level = 0u16;
        for raw in self.levels.iter().copied() {
            let level = if raw >= 0x40 { raw >> 6 } else { raw };
            min_level = min_level.min(level);
            max_level = max_level.max(level);
        }
        if self.levels.is_empty() {
            [0, 0]
        } else {
            [min_level, max_level]
        }
    }
}

#[derive(Debug, Clone)]
pub struct TerrainCliffSet {
    pub index: u32,
    pub name: Arc<str>,
}

#[derive(Debug, Clone, Copy)]
pub struct TerrainCliffCell {
    pub index: u32,
    pub flags: u32,
    pub cliff_set: u32,
    pub variant: u32,
}

#[derive(Debug, Clone)]
pub struct TerrainObjectPlacement {
    /// CCliffDoodad / CTerrainObject catalog id stored by t3Terrain.xml.
    pub name: Arc<str>,
    /// Authored StormMap Z-up position. t3Terrain stores this directly as
    /// `pos="x y z"`; the native scene converts it to (x, z, -y).
    pub position: [f32; 3],
    /// Quarter-turn orientation index from the t3Terrain `rot` attribute.
    pub rotation: u32,
}

#[derive(Debug, Clone)]
pub struct TerrainDocument {
    pub width: u32,
    pub height: u32,
    pub offset: [f32; 3],
    pub scale: [f32; 3],
    pub uv_tiling: [f32; 4],
    pub quantize_bias: f32,
    pub quantize_scale: f32,
    pub standard_height: f32,
    pub tile_set: Arc<str>,
    /// The native terrain texture-set catalog ids indexed by `textureSet.i`.
    /// A map can switch between these sets independently for every 8x8-quad
    /// terrain block (Heaven/Hell maps are the shipped retail example).
    pub texture_set_ids: Arc<[Arc<str>]>,
    /// Flat native texture table indexed as `texture_set * 8 + layer`.
    /// Empty entries are preserved because their numeric position is authored
    /// data; filtering them would shift later texture sets onto wrong layers.
    pub texture_ids: Arc<[Arc<str>]>,
    /// Native texture-set selector for every 8x8-quad terrain block, in
    /// row-major order. Missing lists in single-set maps are represented by a
    /// zero-filled array of the exact derived block dimensions.
    pub block_texture_sets: Arc<[u8]>,
    pub texture_block_dimensions: [u32; 2],
    pub cliff_sets: Arc<[TerrainCliffSet]>,
    pub cliff_cells: Arc<[TerrainCliffCell]>,
    /// Special terrain-replacement doodads authored in t3Terrain.xml. These
    /// are distinct from ordinary Objects placements and from LFCT holes.
    pub terrain_objects: Arc<[TerrainObjectPlacement]>,
    pub heights: Arc<[f32]>,
    /// Native per-vertex terrain-presence/type value from the third uint16 in
    /// every `t3HeightMap` record. Zero means that the retail terrain mesh has
    /// no vertex here; shipped maps use non-zero variants such as 1, 2, and 3.
    /// This is render data. `CellAttribute_Pnp` is pathing/placement data and
    /// must not be substituted for it.
    pub terrain_masks: Arc<[u16]>,
}

impl TerrainDocument {
    pub fn parse(xml: &Blob, height_map: &Blob) -> Result<Self, StormMapFormatError> {
        let text = std::str::from_utf8(xml.bytes()).map_err(|_| StormMapFormatError::Utf8)?;
        let document =
            Document::parse(text).map_err(|error| StormMapFormatError::Xml(error.to_string()))?;
        let height = document
            .descendants()
            .find(|node| node.has_tag_name("heightMap"))
            .ok_or(StormMapFormatError::Missing("heightMap"))?;
        let [width, map_height] = parse_array::<2, u32>(attribute(height, "dim")?)?;
        let offset = parse_array::<3, f32>(attribute(height, "offset")?)?;
        let scale = parse_array::<3, f32>(attribute(height, "scale")?)?;
        let uv_tiling = parse_array::<4, f32>(attribute(height, "uvtiling")?)?;
        let vert = height
            .children()
            .find(|node| node.has_tag_name("vertData"))
            .ok_or(StormMapFormatError::Missing("vertData"))?;
        let quantize_bias = parse(attribute(vert, "quantizeBias")?)?;
        let quantize_scale = parse(attribute(vert, "quantizeScale")?)?;
        let standard_height = parse(attribute(vert, "standardHeight")?)?;
        let count = (width as usize)
            .checked_mul(map_height as usize)
            .ok_or(StormMapFormatError::Overflow)?;
        let values = height_map
            .bytes()
            .get(32..)
            .ok_or(StormMapFormatError::Truncated("t3HeightMap"))?;
        if values.len() < count.checked_mul(6).ok_or(StormMapFormatError::Overflow)? {
            return Err(StormMapFormatError::Truncated("t3HeightMap"));
        }
        let mut heights = Vec::with_capacity(count);
        let mut terrain_masks = Vec::with_capacity(count);
        for vertex in values.chunks_exact(6).take(count) {
            let base = u16::from_le_bytes(vertex[0..2].try_into().unwrap()) as f32;
            let adjust = u16::from_le_bytes(vertex[2..4].try_into().unwrap()) as f32;
            terrain_masks.push(u16::from_le_bytes(vertex[4..6].try_into().unwrap()));
            heights.push(
                (base * quantize_scale - quantize_bias) * scale[2]
                    + offset[2]
                    + (adjust * quantize_scale - quantize_bias),
            );
        }
        let indexed_names = |list_name: &str, entry_name: &str| {
            let Some(list) = height.children().find(|node| node.has_tag_name(list_name)) else {
                return Vec::<Arc<str>>::new();
            };
            let entries = list
                .children()
                .filter(|node| node.has_tag_name(entry_name))
                .filter_map(|node| {
                    Some((
                        node.attribute("i")?.parse::<usize>().ok()?,
                        Arc::<str>::from(node.attribute("name").unwrap_or("").trim()),
                    ))
                })
                .collect::<Vec<_>>();
            let count = list
                .attribute("num")
                .and_then(|value| value.parse::<usize>().ok())
                .unwrap_or_else(|| {
                    entries
                        .iter()
                        .map(|(index, _)| *index + 1)
                        .max()
                        .unwrap_or(0)
                });
            let mut values = vec![Arc::<str>::from(""); count];
            for (index, value) in entries {
                if let Some(slot) = values.get_mut(index) {
                    *slot = value;
                }
            }
            values
        };
        let texture_set_ids = indexed_names("textureSetList", "textureSet");
        let texture_ids = indexed_names("textureList", "texture");

        // t3Terrain partitions the quad grid into 8x8 blocks. The serialized
        // block list is row-major and its length is therefore ceil((w-1)/8) *
        // ceil((h-1)/8), not width*height and not a pathing-grid dimension.
        let texture_block_dimensions = [
            width.saturating_sub(1).div_ceil(8),
            map_height.saturating_sub(1).div_ceil(8),
        ];
        let block_count = (texture_block_dimensions[0] as usize)
            .checked_mul(texture_block_dimensions[1] as usize)
            .ok_or(StormMapFormatError::Overflow)?;
        let mut block_texture_sets = vec![0_u8; block_count];
        if let Some(list) = height
            .children()
            .find(|node| node.has_tag_name("blockTextureSetList"))
        {
            for node in list
                .children()
                .filter(|node| node.has_tag_name("blockTextureSet"))
            {
                let Some(index) = node
                    .attribute("i")
                    .and_then(|value| value.parse::<usize>().ok())
                else {
                    continue;
                };
                let Some(tile_set) = node
                    .attribute("tileSet")
                    .and_then(|value| value.parse::<u8>().ok())
                else {
                    continue;
                };
                if let Some(slot) = block_texture_sets.get_mut(index) {
                    *slot = tile_set;
                }
            }
        }

        let mut cliff_sets = height
            .descendants()
            .filter(|node| node.has_tag_name("cliffSet"))
            .filter_map(|node| {
                let name = node.attribute("name")?.trim();
                if name.is_empty() {
                    return None;
                }
                Some(TerrainCliffSet {
                    index: node
                        .attribute("i")
                        .and_then(|value| value.parse::<u32>().ok())
                        .unwrap_or(0),
                    name: Arc::from(name),
                })
            })
            .collect::<Vec<_>>();
        cliff_sets.sort_by_key(|entry| entry.index);
        cliff_sets.dedup_by_key(|entry| entry.index);

        let mut cliff_cells = height
            .descendants()
            .filter(|node| node.has_tag_name("cc"))
            .filter_map(|node| {
                Some(TerrainCliffCell {
                    index: node.attribute("i")?.parse::<u32>().ok()?,
                    flags: node
                        .attribute("f")
                        .and_then(|value| value.parse::<u32>().ok())
                        .unwrap_or(0),
                    cliff_set: node
                        .attribute("cid")
                        .and_then(|value| value.parse::<u32>().ok())
                        .unwrap_or(0),
                    variant: node
                        .attribute("cvar")
                        .and_then(|value| value.parse::<u32>().ok())
                        .unwrap_or(0),
                })
            })
            .collect::<Vec<_>>();
        cliff_cells.sort_by_key(|entry| entry.index);
        cliff_cells.dedup_by_key(|entry| entry.index);

        // t3Terrain has a dedicated cliffDoodad array. Retail uses these
        // special terrain objects to replace/hide the ordinary height field
        // under authored Assets/TerrainObjects geometry. They are not part of
        // the StormMap Objects member and therefore must be parsed here.
        let terrain_objects = document
            .descendants()
            .filter(|node| node.has_tag_name("cliffDoodad"))
            .filter_map(|node| {
                let name = node.attribute("name")?.trim();
                if name.is_empty() {
                    return None;
                }
                let position = parse_array::<3, f32>(node.attribute("pos")?).ok()?;
                let rotation = node
                    .attribute("rot")
                    .and_then(|value| value.parse::<i32>().ok())
                    .unwrap_or(0)
                    .rem_euclid(4) as u32;
                Some(TerrainObjectPlacement {
                    name: Arc::from(name),
                    position,
                    rotation,
                })
            })
            .collect::<Vec<_>>();

        Ok(Self {
            width,
            height: map_height,
            offset,
            scale,
            uv_tiling,
            quantize_bias,
            quantize_scale,
            standard_height,
            tile_set: Arc::from(attribute(height, "tileSet")?),
            texture_set_ids: texture_set_ids.into(),
            texture_ids: texture_ids.into(),
            block_texture_sets: block_texture_sets.into(),
            texture_block_dimensions,
            cliff_sets: cliff_sets.into(),
            cliff_cells: cliff_cells.into(),
            terrain_objects: terrain_objects.into(),
            heights: heights.into(),
            terrain_masks: terrain_masks.into(),
        })
    }

    pub fn has_terrain_vertex(&self, x: usize, y: usize) -> bool {
        if x >= self.width as usize || y >= self.height as usize {
            return false;
        }
        self.terrain_masks[y * self.width as usize + x] != 0
    }

    pub fn cliff_cell(&self, index: u32) -> Option<&TerrainCliffCell> {
        self.cliff_cells
            .binary_search_by_key(&index, |entry| entry.index)
            .ok()
            .and_then(|position| self.cliff_cells.get(position))
    }

    pub fn cliff_set_name(&self, index: u32) -> Option<&str> {
        self.cliff_sets
            .binary_search_by_key(&index, |entry| entry.index)
            .ok()
            .and_then(|position| self.cliff_sets.get(position))
            .map(|entry| entry.name.as_ref())
    }
}

#[derive(Debug, Clone)]
pub struct TextureMasks {
    pub width: u32,
    pub height: u32,
    pub layers: Arc<[Arc<[u8]>]>,
}

impl TextureMasks {
    pub fn parse(blob: &Blob) -> Result<Self, StormMapFormatError> {
        let bytes = blob.bytes();
        if bytes.get(0..4) != Some(b"MASK") {
            return Err(StormMapFormatError::Magic("t3TextureMasks"));
        }
        let width = u32_at(bytes, 12)?;
        let height = u32_at(bytes, 16)?;
        if width == 0 || height == 0 || width % 64 != 0 || height % 64 != 0 {
            return Err(StormMapFormatError::Invalid("MASK dimensions"));
        }
        let blocks_x = width as usize / 64;
        let blocks_y = height as usize / 64;
        let bytes_per_layer = blocks_x
            .checked_mul(blocks_y)
            .and_then(|value| value.checked_mul(64 * 32))
            .ok_or(StormMapFormatError::Overflow)?;
        let payload = bytes
            .get(64..)
            .ok_or(StormMapFormatError::Truncated("t3TextureMasks"))?;
        if payload.len() % bytes_per_layer != 0 {
            return Err(StormMapFormatError::Invalid("MASK payload"));
        }
        let layer_count = payload.len() / bytes_per_layer;
        let mut layers = Vec::with_capacity(layer_count);
        for layer_index in 0..layer_count {
            let source =
                &payload[layer_index * bytes_per_layer..(layer_index + 1) * bytes_per_layer];
            let mut decoded = vec![0_u8; width as usize * height as usize];
            for block in 0..blocks_x * blocks_y {
                let block_x = block % blocks_x;
                let block_y = block / blocks_x;
                let packed = &source[block * 64 * 32..(block + 1) * 64 * 32];
                for row in 0..64 {
                    for column_pair in 0..32 {
                        let value = packed[row * 32 + column_pair];
                        let destination =
                            (block_y * 64 + row) * width as usize + block_x * 64 + column_pair * 2;
                        decoded[destination] = value >> 4;
                        decoded[destination + 1] = value & 0x0f;
                    }
                }
            }
            layers.push(Arc::from(decoded));
        }
        Ok(Self {
            width,
            height,
            layers: layers.into(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlacedObjectKind {
    Unit,
    Doodad,
    Point,
}

#[derive(Debug, Clone)]
pub struct PlacedObject {
    pub id: u64,
    pub kind: PlacedObjectKind,
    /// Editor display/name. Point names carry battleground runtime semantics
    /// (for example camp Mob/Captain/Grave Golem markers) and must not be
    /// discarded merely because ObjectPoint also has a generic Type=Normal.
    pub name: Arc<str>,
    pub object_type: Arc<str>,
    pub position: [f32; 3],
    pub rotation: f32,
    pub pitch: f32,
    pub roll: f32,
    pub scale: [f32; 3],
    /// Per-placement RGB tint authored by the Galaxy editor. StormMap stores
    /// this as byte-domain `TintColor="r,g,b"`. It may append an independent
    /// HDR multiplier (`"r,g,b 1.2"`) or use `"NULL 1.2"` when only that
    /// multiplier is overridden.
    pub tint_color: [f32; 4],
    pub variation: u32,
    pub player: u32,
    /// Visual team colour authored independently from gameplay ownership.
    /// HotS uses this heavily for neutral doodads: Battlefield of Eternity's
    /// Heaven crystals, Sky Temple starting platforms and many map accents
    /// have no Player owner but carry TeamColor=11/12 in Objects.
    pub team_color: u32,
    /// Placement flags authored by the Galaxy editor. These are semantic
    /// placement rules, not renderer hints: ignoring them creates objects that
    /// should not exist and interprets relative Z offsets as absolute heights.
    pub height_offset: bool,
    pub height_absolute: bool,
    pub hidden: bool,
    pub no_create: bool,
}

pub fn parse_placed_objects(blob: &Blob) -> Result<Arc<[PlacedObject]>, StormMapFormatError> {
    let text = std::str::from_utf8(blob.bytes()).map_err(|_| StormMapFormatError::Utf8)?;
    let document =
        Document::parse(text).map_err(|error| StormMapFormatError::Xml(error.to_string()))?;
    let mut objects = Vec::new();
    for node in document
        .root_element()
        .children()
        .filter(|node| node.is_element())
    {
        let (kind, type_attribute) = match node.tag_name().name() {
            "ObjectUnit" => (PlacedObjectKind::Unit, "UnitType"),
            "ObjectDoodad" => (PlacedObjectKind::Doodad, "Type"),
            "ObjectPoint" => (PlacedObjectKind::Point, "Type"),
            _ => continue,
        };
        let placement_flag = |name: &str| {
            node.children()
                .filter(|child| child.is_element() && child.has_tag_name("Flag"))
                .any(|flag| {
                    flag.attribute("Index")
                        .is_some_and(|index| index.eq_ignore_ascii_case(name))
                        && flag.attribute("Value").map_or(true, |value| value != "0")
                })
        };
        let tint = parse_editor_tint_color(node.attribute("TintColor"))?;
        let player = parse(node.attribute("Player").unwrap_or("0"))?;
        let team_color = parse(node.attribute("TeamColor").unwrap_or("0"))?;
        objects.push(PlacedObject {
            id: parse(node.attribute("Id").unwrap_or("0"))?,
            kind,
            name: Arc::from(node.attribute("Name").unwrap_or("")),
            object_type: Arc::from(node.attribute(type_attribute).unwrap_or("Unknown")),
            position: parse_csv3(node.attribute("Position").unwrap_or("0,0,0"))?,
            rotation: parse(node.attribute("Rotation").unwrap_or("0"))?,
            pitch: parse(node.attribute("Pitch").unwrap_or("0"))?,
            roll: parse(node.attribute("Roll").unwrap_or("0"))?,
            scale: parse_csv3(node.attribute("Scale").unwrap_or("1,1,1"))?,
            tint_color: tint,
            variation: parse(node.attribute("Variation").unwrap_or("0"))?,
            player,
            // Units often omit TeamColor because their owner supplies it.
            // Doodads can explicitly override it while remaining neutral.
            team_color: if team_color == 0 { player } else { team_color },
            height_offset: placement_flag("HeightOffset"),
            height_absolute: placement_flag("HeightAbsolute"),
            hidden: placement_flag("Hidden"),
            no_create: placement_flag("NoCreate")
                || placement_flag("NotCreated")
                || placement_flag("NotCreatedInGame"),
        });
    }
    Ok(objects.into())
}

#[derive(Debug, Clone)]
pub struct WaterRegion {
    pub water_id: Arc<str>,
    pub bounds: [f32; 4],
    pub flags: u32,
}

pub fn parse_water(blob: &Blob) -> Result<Arc<[WaterRegion]>, StormMapFormatError> {
    let bytes = blob.bytes();
    if bytes.get(0..4) != Some(b"WATR") {
        return Err(StormMapFormatError::Magic("t3Water"));
    }
    let count = u32_at(bytes, 8)? as usize;
    let payload = bytes
        .get(32..32 + count.checked_mul(56).ok_or(StormMapFormatError::Overflow)?)
        .ok_or(StormMapFormatError::Truncated("t3Water"))?;
    Ok(payload
        .chunks_exact(56)
        .map(|record| {
            // Current t3Water chunks are exactly 56 bytes: a 40-byte CWater
            // template id followed by startX/startY/endX/endY.  The previous
            // parser only kept 32 bytes of the id and accidentally interpreted
            // bytes 36..40 of the name as flags.  Long HotS water template ids
            // therefore failed catalog lookup and the surface stayed buried at
            // the terrain's standard height.
            let end = record[..40]
                .iter()
                .position(|byte| *byte == 0)
                .unwrap_or(40);
            let water_id = String::from_utf8_lossy(&record[..end]);
            WaterRegion {
                water_id: Arc::from(water_id.trim()),
                flags: 0,
                bounds: [
                    f32::from_le_bytes(record[40..44].try_into().unwrap()),
                    f32::from_le_bytes(record[44..48].try_into().unwrap()),
                    f32::from_le_bytes(record[48..52].try_into().unwrap()),
                    f32::from_le_bytes(record[52..56].try_into().unwrap()),
                ],
            }
        })
        .collect::<Vec<_>>()
        .into())
}

fn attribute<'a, 'input>(
    node: roxmltree::Node<'a, 'input>,
    name: &'static str,
) -> Result<&'a str, StormMapFormatError> {
    node.attribute(name)
        .ok_or(StormMapFormatError::Missing(name))
}
fn parse<T: std::str::FromStr>(value: &str) -> Result<T, StormMapFormatError> {
    value
        .parse()
        .map_err(|_| StormMapFormatError::Number(value.to_owned()))
}
fn parse_array<const N: usize, T: std::str::FromStr + Copy + Default>(
    value: &str,
) -> Result<[T; N], StormMapFormatError> {
    let parsed = value
        .split(|character: char| character.is_whitespace() || character == ',')
        .filter(|part| !part.is_empty())
        .map(parse)
        .collect::<Result<Vec<T>, _>>()?;
    parsed
        .try_into()
        .map_err(|_| StormMapFormatError::Invalid("vector length"))
}
fn parse_csv3(value: &str) -> Result<[f32; 3], StormMapFormatError> {
    parse_array(value)
}

/// Parses the Galaxy editor's `CColorHDR` text representation used by the
/// `Objects` member. The custom RGB colour and HDR multiplier are independent:
/// `NULL <hdr>` therefore means the default white custom colour, not an invalid
/// vector. The renderer currently carries placement custom colour separately
/// from the map's HDR pipeline, so this function validates the optional HDR
/// token while preserving the authored RGB component without conflating it
/// with opacity.
fn parse_editor_tint_color(value: Option<&str>) -> Result<[f32; 4], StormMapFormatError> {
    let Some(value) = value else {
        return Ok([1.0, 1.0, 1.0, 1.0]);
    };
    let mut fields = value.split_whitespace();
    let color = fields
        .next()
        .ok_or(StormMapFormatError::Invalid("TintColor"))?;
    if let Some(hdr_multiplier) = fields.next() {
        let _: f32 = parse(hdr_multiplier)?;
    }
    if fields.next().is_some() {
        return Err(StormMapFormatError::Invalid("TintColor fields"));
    }
    let rgb = if color.eq_ignore_ascii_case("NULL") {
        [255.0, 255.0, 255.0]
    } else {
        parse_csv3(color)?
    };
    Ok([
        (rgb[0] / 255.0).clamp(0.0, 1.0),
        (rgb[1] / 255.0).clamp(0.0, 1.0),
        (rgb[2] / 255.0).clamp(0.0, 1.0),
        1.0,
    ])
}
fn u32_at(bytes: &[u8], offset: usize) -> Result<u32, StormMapFormatError> {
    Ok(u32::from_le_bytes(
        bytes
            .get(offset..offset + 4)
            .ok_or(StormMapFormatError::Truncated("binary map member"))?
            .try_into()
            .unwrap(),
    ))
}

#[derive(Debug, Error)]
pub enum StormMapFormatError {
    #[error("StormMap XML не UTF-8")]
    Utf8,
    #[error("StormMap XML: {0}")]
    Xml(String),
    #[error("в StormMap отсутствует {0}")]
    Missing(&'static str),
    #[error("StormMap: неверное число {0}")]
    Number(String),
    #[error("неверная сигнатура {0}")]
    Magic(&'static str),
    #[error("обрезан {0}")]
    Truncated(&'static str),
    #[error("некорректный {0}")]
    Invalid(&'static str),
    #[error("переполнение размера StormMap")]
    Overflow,
}

#[cfg(test)]
mod tests {
    use super::{
        parse_catalog, parse_editor_tint_color, parse_regions, retail_gameplay_class_default_chain,
        retail_gameplay_direct_parent_class, retail_gameplay_engine_family_for_class,
        retail_gameplay_family_for_class, retail_gameplay_family_root_class, MapInfo,
        MapRegionShape, TerrainCellAttribute, TerrainCellFlags, TerrainDocument,
        RETAIL_GAMEPLAY_CATALOG_FAMILIES, RETAIL_GAMEPLAY_CLASS_HIERARCHY_EVIDENCE,
        RETAIL_GAMEPLAY_ENGINE_HIERARCHY_CLASS_COUNT, RETAIL_GAMEPLAY_ENGINE_ONLY_CLASSES,
    };
    use hots_game_data::Blob;

    /// [сессия sim-host, 2026-12-03] The installed maps (`hots_release_stormmaps` next to the repository or
    /// `HOTS_STORMMAP_DIR`): every map's player list parses, and Battlefield of Eternity's equals the list the game
    /// holds in snapshot_06 (map info `[0x34f01f8] + 0x9f0`: count `+0x848`, entries `[+0x858]`).
    #[test]
    #[ignore]
    fn map_players_of_the_installed_maps() {
        let root = std::env::var_os("HOTS_STORMMAP_DIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../hots_release_stormmaps"));
        let mut parsed = 0;
        for entry in std::fs::read_dir(&root).expect("stormmap folder") {
            let path = entry.unwrap().path();
            let Ok(map) = hots_game_data::StormMapStorage::open(&path) else { continue };
            let Ok(info) = map.read_member("MapInfo") else { continue };
            let players = super::parse_map_players(&info).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            parsed += 1;
            if path.file_name().and_then(|n| n.to_str()) == Some("Battlefield.of.Eternity.stormmap") {
                let ids: Vec<(u8, u32)> = players.iter().map(|p| (p.id, p.control)).collect();
                let mut expected = vec![(0, 3)];
                expected.extend((1..=10).map(|id| (id, 1)));
                expected.extend([(11, 4), (12, 4), (15, 4)]);
                assert_eq!(ids, expected);
            }
        }
        println!("{parsed} maps");
        assert!(parsed > 30);
    }

    #[test]
    fn lfct_hidden_terrain_is_bit_0x04() {
        let mut bytes = vec![0u8; 32];
        bytes[0..4].copy_from_slice(b"LFCT");
        bytes[4..8].copy_from_slice(&1u32.to_le_bytes());
        bytes[24..28].copy_from_slice(&8u32.to_le_bytes());
        bytes[28..32].copy_from_slice(&1u32.to_le_bytes());
        bytes.extend(0u8..=7u8);

        let flags = TerrainCellFlags::parse(&Blob::from_vec(bytes)).unwrap();

        for x in 0..4 {
            assert!(!flags.is_hidden(x, 0), "value {x:#04x} must stay visible");
        }
        for x in 4..8 {
            assert!(flags.is_hidden(x, 0), "value {x:#04x} must be hidden");
        }
        assert_eq!(flags.hidden_count(), 4);
    }

    #[test]
    fn cell_attribute_preserves_eight_native_sectors_per_cell() {
        let cells = [0x00, 0x71, 0xff, 0x2b];
        let mut bytes = ((cells.len() * 8) as u32).to_le_bytes().to_vec();
        bytes.extend_from_slice(&cells);

        let attribute = TerrainCellAttribute::parse(&Blob::from_vec(bytes), 2, 2).unwrap();

        assert_eq!(attribute.bit_count, 32);
        assert_eq!(attribute.cell(1, 0), Some(0x71));
        assert_eq!(attribute.mixed_cell_count(), 2);
        assert_eq!(attribute.set_sector_count(), 16);
    }

    #[test]
    fn catalog_preserves_actor_model_aspect_attributes() {
        let xml = br#"<?xml version="1.0"?>
            <Catalog>
              <CActorUnit id="TownMoonwellL2">
                <ModelAspectSets>
                  <Aspects RegardsAs="Friendly" Model="TownMoonwellL2"/>
                  <Aspects RegardsAs="Enemy" Model="TownMoonwellL2Red"/>
                  <Aspects ModelOwnerHasPlayerId="11" Model="TownMoonwellHeaven"/>
                  <Aspects ModelOwnerHasPlayerId="12" Model="TownMoonwellHell"/>
                </ModelAspectSets>
              </CActorUnit>
            </Catalog>"#;
        let records = parse_catalog(&Blob::from_vec(xml.to_vec())).unwrap();
        let fields = &records[0].fields;

        assert!(fields.iter().any(|(name, value)| {
            name.as_ref() == "ModelAspectSets.Aspects.Friendly.Model"
                && value.as_ref() == "TownMoonwellL2"
        }));
        assert!(fields.iter().any(|(name, value)| {
            name.as_ref() == "ModelAspectSets.Aspects.Enemy.Model"
                && value.as_ref() == "TownMoonwellL2Red"
        }));
        assert!(fields.iter().any(|(name, value)| {
            name.as_ref() == "ModelAspectSets.Aspects.PlayerId.11.Model"
                && value.as_ref() == "TownMoonwellHeaven"
        }));
        assert!(fields.iter().any(|(name, value)| {
            name.as_ref() == "ModelAspectSets.Aspects.PlayerId.12.Model"
                && value.as_ref() == "TownMoonwellHell"
        }));
    }

    #[test]
    fn catalog_preserves_class_default_records() {
        let xml = br#"<Catalog>
            <CWater default="1">
                <TextureKey value="Assets/Textures/DefaultWater.dds"/>
                <TilingFreq value="0.125,0.125,0.125,0.125"/>
            </CWater>
            <CWater id="River"/>
        </Catalog>"#;
        let records = parse_catalog(&Blob::from_vec(xml.to_vec())).unwrap();

        assert_eq!(records.len(), 2);
        assert_eq!(records[0].id.as_ref(), "__default__:CWater");
        assert!(records[0].fields.iter().any(|(name, value)| {
            name.as_ref() == "TextureKey" && value.as_ref() == "Assets/Textures/DefaultWater.dds"
        }));
    }

    #[test]
    fn catalog_preserves_sparse_footprint_row_indices() {
        let xml = br#"<Catalog>
            <CFootprint id="Footprint5x5Contour">
                <Layers index="Check">
                    <Rows index="0" value="..xx.."/>
                    <Rows index="2" value=".xxxxx"/>
                    <Rows index="3" value=".xxxxx"/>
                </Layers>
            </CFootprint>
        </Catalog>"#;
        let records = parse_catalog(&Blob::from_vec(xml.to_vec())).unwrap();
        let indexed = records[0]
            .fields
            .iter()
            .filter(|(name, _)| name.starts_with("Layers.Check.Rows."))
            .map(|(name, value)| (name.as_ref(), value.as_ref()))
            .collect::<Vec<_>>();

        assert_eq!(
            indexed,
            vec![
                ("Layers.Check.Rows.0", "..xx.."),
                ("Layers.Check.Rows.2", ".xxxxx"),
                ("Layers.Check.Rows.3", ".xxxxx"),
            ]
        );
    }

    #[test]
    fn retail_gameplay_hierarchy_is_exact_and_refuses_unknown_classes() {
        assert_eq!(
            retail_gameplay_class_default_chain("CAbilEffectInstant"),
            Some(vec!["CAbil", "CAbilEffect", "CAbilEffectInstant"])
        );
        assert_eq!(
            retail_gameplay_class_default_chain("CEffectDamage"),
            Some(vec![
                "CEffect",
                "CEffectResponse",
                "CEffectModifiable",
                "CEffectDamage"
            ])
        );
        assert_eq!(
            retail_gameplay_class_default_chain("CRequirementAnd"),
            Some(vec!["CRequirementNode", "CRequirementAnd"])
        );
        assert_eq!(
            retail_gameplay_direct_parent_class("CRequirementNode"),
            None
        );
        assert_eq!(
            retail_gameplay_engine_family_for_class("CEffectResponse"),
            Some("effect")
        );
        assert_eq!(
            retail_gameplay_class_default_chain("CAbilEffectUnknown"),
            None
        );
        assert_eq!(RETAIL_GAMEPLAY_ENGINE_ONLY_CLASSES.len(), 5);
        assert_eq!(RETAIL_GAMEPLAY_ENGINE_HIERARCHY_CLASS_COUNT, 239);
        assert!(RETAIL_GAMEPLAY_CLASS_HIERARCHY_EVIDENCE.contains("Base97771"));

        let registered_count = RETAIL_GAMEPLAY_CATALOG_FAMILIES
            .iter()
            .map(|family| family.classes.len())
            .sum::<usize>();
        assert_eq!(
            registered_count + RETAIL_GAMEPLAY_ENGINE_ONLY_CLASSES.len(),
            239
        );
        for family in RETAIL_GAMEPLAY_CATALOG_FAMILIES {
            for class in family.classes {
                let chain = retail_gameplay_class_default_chain(class)
                    .unwrap_or_else(|| panic!("missing exact class chain for {class}"));
                assert_eq!(chain.last().copied(), Some(*class));
                assert!(chain.iter().all(|entry| {
                    retail_gameplay_engine_family_for_class(entry) == Some(family.family)
                }));
            }
        }

        let all_classes = RETAIL_GAMEPLAY_CATALOG_FAMILIES
            .iter()
            .flat_map(|family| family.classes.iter().copied())
            .chain(
                RETAIL_GAMEPLAY_ENGINE_ONLY_CLASSES
                    .iter()
                    .map(|entry| entry.class),
            )
            .collect::<Vec<_>>();
        let mut depth_counts = [0usize; 5];
        for class in all_classes {
            let depth = retail_gameplay_class_default_chain(class).unwrap().len();
            depth_counts[depth] += 1;
        }
        assert_eq!(depth_counts, [0, 16, 99, 95, 29]);
    }

    #[test]
    fn gameplay_catalog_family_registry_refuses_prefix_and_case_inference() {
        assert_eq!(
            retail_gameplay_family_for_class("CAbilEffectTarget"),
            Some("ability")
        );
        assert_eq!(
            retail_gameplay_family_for_class("CEffectDamage"),
            Some("effect")
        );
        assert_eq!(
            retail_gameplay_family_for_class("CValidatorUnitType"),
            Some("validator")
        );
        assert_eq!(
            retail_gameplay_family_for_class("CKineticRotate"),
            Some("kinetic")
        );
        assert_eq!(retail_gameplay_family_for_class("CAbilInvented"), None);
        assert_eq!(retail_gameplay_family_for_class("CEffectInvented"), None);
        assert_eq!(retail_gameplay_family_for_class("cabilEffectTarget"), None);
        assert_eq!(
            retail_gameplay_family_root_class("target-sort"),
            Some("CTargetSort")
        );
        assert_eq!(retail_gameplay_family_root_class("Target-Sort"), None);

        let mut classes = RETAIL_GAMEPLAY_CATALOG_FAMILIES
            .iter()
            .flat_map(|family| family.classes.iter().copied())
            .collect::<Vec<_>>();
        let registered_count = classes.len();
        classes.sort_unstable();
        classes.dedup();
        assert_eq!(classes.len(), registered_count);
        assert!(RETAIL_GAMEPLAY_CATALOG_FAMILIES
            .iter()
            .all(
                |family| family.classes.contains(&family.root_class) && !family.evidence.is_empty()
            ));
    }

    #[test]
    fn catalog_preserves_anonymous_retail_struct_defaults() {
        let xml = br#"<Catalog>
            <SMarker>
                <Link value="Abil/##id##"/>
                <MatchFlags index="Link" value="1"/>
                <MismatchFlags index="Id" value="1"/>
            </SMarker>
        </Catalog>"#;
        let records = parse_catalog(&Blob::from_vec(xml.to_vec())).unwrap();

        assert_eq!(records.len(), 1);
        assert_eq!(records[0].class.as_ref(), "SMarker");
        assert_eq!(records[0].id.as_ref(), "__struct_default__:SMarker");
        assert!(records[0].nodes.iter().any(|node| {
            node.path.as_ref() == "MatchFlags"
                && node.attribute("index") == Some("Link")
                && node.attribute("value") == Some("1")
        }));
        assert!(records[0].nodes.iter().any(|node| {
            node.path.as_ref() == "MismatchFlags"
                && node.attribute("index") == Some("Id")
                && node.attribute("value") == Some("1")
        }));
    }

    #[test]
    fn catalog_preserves_top_level_constants_and_expressions() {
        let xml = br#"<Catalog>
            <const id="$HeroBaseMovementSpeed" value="4.8398"/>
            <const id="$TwiceHeroSpeed"
                   value="*($HeroBaseMovementSpeed 2)"
                   evaluateAsExpression="1"/>
        </Catalog>"#;
        let records = parse_catalog(&Blob::from_vec(xml.to_vec())).unwrap();

        assert_eq!(records.len(), 2);
        assert_eq!(records[0].class.as_ref(), "const");
        assert!(records[0]
            .fields
            .iter()
            .any(|(name, value)| { name.as_ref() == "Value" && value.as_ref() == "4.8398" }));
        assert!(records[1].fields.iter().any(|(name, value)| {
            name.as_ref() == "EvaluateAsExpression" && value.as_ref() == "1"
        }));
    }

    #[test]
    fn catalog_preserves_lossless_gameplay_arrays_and_attributes() {
        let xml = br#"<Catalog>
            <CHero id="Hanzo">
                <HeroAbilArray Abil="HanzoScatterArrow" Button="HanzoScatterArrow"/>
                <TalentTreeArray Tier="1" Column="2" Talent="HanzoTalentSimpleGeometry"/>
            </CHero>
            <CAbilEffectTarget id="HanzoScatterArrow">
                <CmdButtonArray index="Execute" DefaultButtonFace="HanzoScatterArrow"/>
                <Cost>
                    <Vital index="Energy" value="50"/>
                    <Cooldown TimeUse="10"/>
                </Cost>
            </CAbilEffectTarget>
            <CUnit id="HeroHanzo">
                <AbilArray index="0" Link="HanzoScatterArrow"/>
                <CardLayouts index="0">
                    <LayoutButtons Face="HanzoScatterArrow" Type="AbilCmd"
                                   AbilCmd="HanzoScatterArrow,Execute" Row="0" Column="1"/>
                </CardLayouts>
            </CUnit>
            <CActorAction id="HanzoScatterArrowActor" effectLaunch="HanzoScatterArrowLaunch"/>
        </Catalog>"#;
        let records = parse_catalog(&Blob::from_vec(xml.to_vec())).unwrap();

        let hero = &records[0];
        let hero_ability = hero
            .nodes
            .iter()
            .find(|node| node.path.as_ref() == "HeroAbilArray")
            .unwrap();
        assert_eq!(hero_ability.attribute("Abil"), Some("HanzoScatterArrow"));
        let talent = hero
            .nodes
            .iter()
            .find(|node| node.path.as_ref() == "TalentTreeArray")
            .unwrap();
        assert_eq!(talent.attribute("Tier"), Some("1"));
        assert_eq!(
            talent.attribute("Talent"),
            Some("HanzoTalentSimpleGeometry")
        );
        assert_eq!(talent.parent, Some(0));

        let ability = &records[1];
        assert!(ability.nodes.iter().any(|node| {
            node.path.as_ref() == "Cost.Vital"
                && node.attribute("index") == Some("Energy")
                && node.attribute("value") == Some("50")
        }));
        assert!(ability.nodes.iter().any(|node| {
            node.path.as_ref() == "Cost.Cooldown" && node.attribute("TimeUse") == Some("10")
        }));

        let unit = &records[2];
        assert!(unit.nodes.iter().any(|node| {
            node.path.as_ref() == "CardLayouts.LayoutButtons"
                && node.attribute("AbilCmd") == Some("HanzoScatterArrow,Execute")
        }));
        assert_eq!(
            records[3].nodes[0].attribute("effectLaunch"),
            Some("HanzoScatterArrowLaunch")
        );
    }

    #[test]
    fn map_info_v24_consumes_both_service_dwords_before_dimensions() {
        let mut bytes = b"IpaM".to_vec();
        let mut push_u32 = |value: u32| bytes.extend_from_slice(&value.to_le_bytes());
        push_u32(0x18); // version
        push_u32(0x1122_3344); // service dword 1
        push_u32(0x5566_7788); // service dword 2
        push_u32(256); // map width
        push_u32(216); // map height
        push_u32(0); // small preview type
        push_u32(0); // large preview type
        push_u32(0); // unknown retail field before fog type
        bytes.extend_from_slice(b"BlackNoUnhide\0Braxis\0");
        for value in [9_u32, 14, 247, 196] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        bytes.extend_from_slice(&(8 * 4096_u32).to_le_bytes());

        let info = MapInfo::parse(&Blob::from_vec(bytes)).unwrap();

        assert_eq!(info.version, 0x18);
        assert_eq!((info.width, info.height), (256, 216));
        assert_eq!(info.playable_bounds, [9, 14, 247, 196]);
        assert_eq!(info.base_height, 8.0);
        assert_eq!(info.fog_type.as_ref(), "BlackNoUnhide");
        assert_eq!(info.tile_set.as_ref(), "Braxis");
    }

    #[test]
    fn regions_preserve_retail_visibility_primitives() {
        let xml = br#"<regions>
            <region id="17">
              <name value="BaseVision"/>
              <shape type="rect"><quad value="1, 2, 5, 7"/></shape>
              <shape type="circle">
                <center value="10, 20"/><radius value="3.5"/>
              </shape>
              <shape type="diamond">
                <center value="30, 40"/><width value="8"/><height value="6"/>
              </shape>
            </region>
        </regions>"#;

        let regions = parse_regions(&Blob::from_vec(xml.to_vec())).unwrap();

        assert_eq!(regions.len(), 1);
        assert_eq!(regions[0].id.as_ref(), "17");
        assert_eq!(regions[0].name.as_ref(), "BaseVision");
        assert_eq!(
            regions[0].shapes.as_ref(),
            [
                MapRegionShape::Rect {
                    quad: [1.0, 2.0, 5.0, 7.0],
                },
                MapRegionShape::Circle {
                    center: [10.0, 20.0],
                    radius: 3.5,
                },
                MapRegionShape::Diamond {
                    center: [30.0, 40.0],
                    width: 8.0,
                    height: 6.0,
                },
            ]
        );
    }

    #[test]
    fn object_tint_accepts_editor_hdr_suffix() {
        let tint = parse_editor_tint_color(Some("255,128,0 1.200000")).unwrap();
        assert_eq!(tint, [1.0, 128.0 / 255.0, 0.0, 1.0]);
    }

    #[test]
    fn object_tint_accepts_null_color_with_independent_hdr() {
        let tint = parse_editor_tint_color(Some("NULL 1.700000")).unwrap();
        assert_eq!(tint, [1.0, 1.0, 1.0, 1.0]);
    }

    #[test]
    fn terrain_preserves_native_per_block_texture_sets_and_empty_slots() {
        let xml = br#"<?xml version="1.0"?>
            <terrain version="114">
              <heightMap tileSet="Transition" uvtiling="1 1 0 0" dim="10 10"
                         offset="0 0 0" scale="1 1 1">
                <vertData quantizeBias="0" quantizeScale="1" standardHeight="0"/>
                <textureSetList num="2">
                  <textureSet i="0" name="Light"/>
                  <textureSet i="1" name="Dark"/>
                </textureSetList>
                <textureList num="16">
                  <texture i="0" name="L0"/><texture i="1" name="L1"/>
                  <texture i="2" name="L2"/><texture i="3" name="L3"/>
                  <texture i="4" name="L4"/><texture i="5" name="L5"/>
                  <texture i="6" name="L6"/><texture i="7" name="L7"/>
                  <texture i="8" name="D0"/><texture i="9" name=""/>
                  <texture i="10" name="D2"/><texture i="11" name="D3"/>
                  <texture i="12" name="D4"/><texture i="13" name="D5"/>
                  <texture i="14" name="D6"/><texture i="15" name="D7"/>
                </textureList>
                <blockTextureSetList num="4">
                  <blockTextureSet i="0" tileSet="0"/>
                  <blockTextureSet i="1" tileSet="1"/>
                  <blockTextureSet i="2" tileSet="1"/>
                  <blockTextureSet i="3" tileSet="0"/>
                </blockTextureSetList>
              </heightMap>
            </terrain>"#;
        let mut height_map = vec![0_u8; 32];
        for _ in 0..100 {
            height_map.extend_from_slice(&0_u16.to_le_bytes());
            height_map.extend_from_slice(&0_u16.to_le_bytes());
            height_map.extend_from_slice(&1_u16.to_le_bytes());
        }

        let terrain =
            TerrainDocument::parse(&Blob::from_vec(xml.to_vec()), &Blob::from_vec(height_map))
                .unwrap();

        assert_eq!(terrain.texture_set_ids[0].as_ref(), "Light");
        assert_eq!(terrain.texture_set_ids[1].as_ref(), "Dark");
        assert_eq!(terrain.texture_ids.len(), 16);
        assert_eq!(terrain.texture_ids[8].as_ref(), "D0");
        assert_eq!(terrain.texture_ids[9].as_ref(), "");
        assert_eq!(terrain.texture_ids[10].as_ref(), "D2");
        assert_eq!(terrain.texture_block_dimensions, [2, 2]);
        assert_eq!(terrain.block_texture_sets.as_ref(), [0, 1, 1, 0]);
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
