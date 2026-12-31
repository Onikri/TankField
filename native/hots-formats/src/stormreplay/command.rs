use super::{EventStream, ReplayEvent};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize)]
pub struct CommandPoint {
    /// Coordinates as recorded, with 12 fractional bits.
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct UnitTarget {
    #[serde(rename = "m_tag")]
    pub tag: u32,
    #[serde(rename = "m_targetUnitFlags")]
    pub flags: u32,
    #[serde(rename = "m_timer")]
    pub timer: u32,
    #[serde(rename = "m_snapshotUnitLink")]
    pub snapshot_unit_link: u16,
    #[serde(rename = "m_snapshotControlPlayerId")]
    pub snapshot_control_player_id: Option<u32>,
    #[serde(rename = "m_snapshotUpkeepPlayerId")]
    pub snapshot_upkeep_player_id: Option<u32>,
    #[serde(rename = "m_snapshotPoint")]
    pub snapshot_point: CommandPoint,
}

#[derive(Debug, Deserialize, Serialize)]
pub enum CommandTarget {
    None,
    TargetPoint(CommandPoint),
    TargetUnit(UnitTarget),
    Data(u32),
}

#[derive(Debug, Deserialize, Serialize)]
pub struct AbilityCommand {
    #[serde(rename = "m_abilLink")]
    pub link: u16,
    #[serde(rename = "m_abilCmdIndex")]
    pub index: u8,
    #[serde(rename = "m_abilCmdData")]
    pub data: Option<u32>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Command {
    #[serde(rename = "m_cmdFlags")]
    pub flags: u32,
    #[serde(rename = "m_sequence")]
    pub sequence: u64,
    #[serde(rename = "m_abil")]
    pub ability: Option<AbilityCommand>,
    #[serde(rename = "m_data")]
    pub target: CommandTarget,
    #[serde(rename = "m_vector")]
    pub vector: Option<CommandPoint>,
    #[serde(rename = "m_otherUnit")]
    pub other_unit: Option<u32>,
    #[serde(rename = "m_unitGroup")]
    pub unit_group: Option<u32>,
}

#[derive(Debug, Deserialize, Serialize)]
pub enum SelectionMask {
    None,
    Mask(String),
    OneIndices(Vec<u8>),
    ZeroIndices(Vec<u8>),
}

#[derive(Debug, Deserialize, Serialize)]
pub struct SelectionSubgroup {
    #[serde(rename = "m_unitLink")]
    pub unit_link: u16,
    #[serde(rename = "m_subgroupPriority")]
    pub priority: u8,
    #[serde(rename = "m_intraSubgroupPriority")]
    pub intra_priority: u8,
    #[serde(rename = "m_count")]
    pub count: u8,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct SelectionDelta {
    #[serde(rename = "m_subgroupIndex")]
    pub active_subgroup: u8,
    #[serde(rename = "m_removeMask")]
    pub removed: SelectionMask,
    #[serde(rename = "m_addSubgroups")]
    pub subgroups: Vec<SelectionSubgroup>,
    #[serde(rename = "m_addUnitTags")]
    pub units: Vec<u32>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "event")]
pub enum GameCommand {
    #[serde(rename = "SCmdEvent")]
    Order(Command),
    #[serde(rename = "SCmdUpdateTargetPointEvent")]
    UpdateTargetPoint {
        #[serde(rename = "m_sequence")]
        sequence: Option<u64>,
        #[serde(rename = "m_target")]
        point: CommandPoint,
    },
    #[serde(rename = "SCmdUpdateTargetUnitEvent")]
    UpdateTargetUnit {
        #[serde(rename = "m_sequence")]
        sequence: Option<u64>,
        #[serde(rename = "m_target")]
        unit: UnitTarget,
    },
    #[serde(rename = "SCommandManagerStateEvent")]
    CommandManagerState {
        #[serde(rename = "m_state")]
        state: u8,
        #[serde(rename = "m_sequence")]
        sequence: Option<u64>,
    },
    #[serde(rename = "SSelectionDeltaEvent")]
    Selection {
        #[serde(rename = "m_controlGroupId")]
        control_group: u8,
        #[serde(rename = "m_delta")]
        delta: SelectionDelta,
    },
    #[serde(rename = "SControlGroupUpdateEvent")]
    ControlGroup {
        #[serde(rename = "m_controlGroupIndex")]
        index: u8,
        #[serde(rename = "m_controlGroupUpdate")]
        operation: u8,
        #[serde(rename = "m_mask")]
        mask: SelectionMask,
    },
    #[serde(rename = "SHeroTalentTreeSelectedEvent")]
    Talent {
        #[serde(rename = "m_index")]
        index: u32,
    },
}

impl ReplayEvent<'_> {
    pub fn game_command(&self) -> Result<Option<GameCommand>, serde_json::Error> {
        let kind = self.name.rsplit('.').next().unwrap_or(self.name);
        if self.stream != EventStream::Game
            || !matches!(
                kind,
                "SCmdEvent"
                    | "SCmdUpdateTargetPointEvent"
                    | "SCmdUpdateTargetUnitEvent"
                    | "SCommandManagerStateEvent"
                    | "SSelectionDeltaEvent"
                    | "SControlGroupUpdateEvent"
                    | "SHeroTalentTreeSelectedEvent"
            )
        {
            return Ok(None);
        }
        let mut object = self.payload.as_object().cloned().unwrap_or_default();
        object.insert("event".to_owned(), kind.into());
        serde_json::from_value(serde_json::Value::Object(object)).map(Some)
    }
}
