//! Missions (ARCHITECTURE.md §22, `Design Docs/TUTORIAL.md` §7): a map, a fixed setup, objectives,
//! scripted opponents and timed spawns. A `MissionFile` is the RON record; `match_config` turns
//! it into the `MatchConfig` a match starts from, with the rules the engine needs during play in
//! `MatchConfig::mission`.

use crate::data::building::BuildingKind;
use crate::data::map::TilePos;
use crate::data::{Age, CivId, ExperimentFlags, MapId, ResourceCost, TechId, UnitKind};
use crate::script::SeatSwitches;
use crate::state::{
    AiPersonality, Difficulty, MatchConfig, MatchMode, PlayerConfig, PlayerId, VictoryCondition,
};
use serde::{Deserialize, Serialize};

/// The shipped missions: the tutorial, in order. It is the original game's tutorial campaign,
/// Joan of Arc, ripped by `tools/rip_joan_campaign.py` (`Design Docs/TUTORIAL.md`).
pub const LESSONS: &[&str] = &[
    include_str!("../data/missions/joan/joan1.ron"),
    include_str!("../data/missions/joan/joan2.ron"),
    include_str!("../data/missions/joan/joan3.ron"),
    include_str!("../data/missions/joan/joan4.ron"),
    include_str!("../data/missions/joan/joan5.ron"),
    include_str!("../data/missions/joan/joan6.ron"),
];

/// Every shipped lesson, parsed.
pub fn lessons() -> Result<Vec<MissionFile>, ron::error::SpannedError> {
    LESSONS.iter().map(|text| ron::from_str(text)).collect()
}

/// The shipped lesson with this id.
pub fn lesson(id: &str) -> Option<MissionFile> {
    lessons().ok()?.into_iter().find(|m| m.id == id)
}

/// One mission, as written in `aok-engine/data/missions/*.ron`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MissionFile {
    pub id: String,
    pub title: String,
    /// One line on what the mission teaches.
    pub summary: String,
    /// The story told before the mission, a paragraph each.
    #[serde(default)]
    pub briefing: Vec<String>,
    /// The story told after it is won.
    #[serde(default)]
    pub debriefing: Vec<String>,
    /// The map file under `Maps/`, without the extension: `"tutorial/01_road"`, `"high_pass"`.
    pub map: String,
    /// Freeplay rules (random events, hero respawn), as lesson 8; otherwise campaign rules.
    #[serde(default)]
    pub freeplay: bool,
    pub seed: u64,
    pub starting_age: Age,
    #[serde(default = "conquest")]
    pub victory: VictoryCondition,
    pub blackmap: bool,
    pub fog_of_war: bool,
    #[serde(default = "yes")]
    pub heroes: bool,
    #[serde(default = "yes")]
    pub civ_specials: bool,
    #[serde(default)]
    pub random_events: bool,
    /// Player i starts on the map's start position i. Player 0 is the human.
    pub players: Vec<MissionPlayer>,
    #[serde(default)]
    pub objectives: Vec<Objective>,
    #[serde(default)]
    pub spawns: Vec<Spawn>,
    /// Start units not at full health: (tile, HP).
    #[serde(default)]
    pub start_hp: Vec<(TilePos, u32)>,
    /// The mission script that runs it (`crate::script`), by id.
    #[serde(default)]
    pub script: Option<String>,
}

fn conquest() -> VictoryCondition {
    VictoryCondition::Conquest
}

fn yes() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MissionPlayer {
    pub civ: CivId,
    pub controller: Controller,
    /// 0 = on no team; a shared non-zero value = allied.
    #[serde(default)]
    pub team: u8,
    /// Starting food and gold; 1500 each when unset.
    #[serde(default)]
    pub resources: Option<ResourceCost>,
    /// The seat's own starting age, when not the mission's.
    #[serde(default)]
    pub age: Option<Age>,
    /// Techs the seat starts with, besides the earlier ages'.
    #[serde(default)]
    pub techs: Vec<TechId>,
    /// What a script lets the seat do (`crate::script::SeatSwitches`).
    #[serde(default)]
    pub switches: Option<SeatSwitches>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Controller {
    Human,
    /// The full AI (ARCHITECTURE.md §14).
    Ai {
        personality: AiPersonality,
        difficulty: Difficulty,
    },
    /// Ends its turn at once.
    Dormant,
    /// Moves only as its groups say; units in no group hold.
    Scripted {
        groups: Vec<ScriptedGroup>,
    },
    /// Moves as the mission script orders (`crate::script::Order`); units without orders attack
    /// what they can reach from where they stand.
    Script,
}

/// Some of a scripted player's units and how they act.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScriptedGroup {
    /// The group's units by the tile they start on. Spawns name their group instead.
    #[serde(default)]
    pub units: Vec<TilePos>,
    pub behaviour: Behaviour,
    /// The group holds before this round.
    #[serde(default)]
    pub from_round: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Behaviour {
    /// Never acts; still strikes back when attacked.
    Hold,
    /// Attacks the best target it can reach without moving.
    Guard,
    /// Heads for the first of `to` that holds an enemy building, else the nearest enemy unit in
    /// sight, and attacks whatever it can reach on the way.
    Advance { to: Vec<TilePos> },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Objective {
    pub kind: ObjectiveKind,
    #[serde(default)]
    pub role: ObjectiveRole,
    /// What the objectives panel shows.
    pub text: String,
    /// Can be met only on or before this round.
    #[serde(default)]
    pub by_round: Option<u32>,
    /// Can be met only once this spawn (by index) has happened.
    #[serde(default)]
    pub after_spawn: Option<usize>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObjectiveRole {
    /// The mission is won when every primary objective holds.
    #[default]
    Primary,
    /// Reported; never ends the mission.
    Bonus,
    /// Not shown: a condition for spawns and script steps.
    Hidden,
}

/// Predicates over the state, for player 0 (ARCHITECTURE.md §22.2). Once met, an objective stays
/// met, except `UnitSurvives`, which must hold to the end and loses the mission when it fails.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObjectiveKind {
    /// An own unit matching `unit` stands on one of `area`.
    ReachArea {
        area: Vec<TilePos>,
        unit: UnitFilter,
    },
    /// An own unit matching `unit` is alive.
    UnitSurvives {
        unit: UnitFilter,
    },
    /// `player` has no units left.
    DestroyAllUnits {
        player: PlayerId,
    },
    /// `player` has no building of `kind` left.
    DestroyBuilding {
        player: PlayerId,
        kind: BuildingKind,
    },
    /// At least `count` completed own buildings of `kind`.
    BuildBuilding {
        kind: BuildingKind,
        count: u32,
    },
    /// At least `count` units of `kind` trained during the mission.
    TrainUnit {
        kind: UnitKind,
        count: u32,
    },
    ReachAge {
        age: Age,
    },
    /// The current per-day income (REQUIREMENTS.md §5.7).
    IncomeAtLeast {
        food: u32,
        gold: u32,
    },
    /// An own Church holds a relic.
    DeliverRelic,
    /// An own completed Town Center stands on `tile`.
    ControlTownCenter {
        tile: TilePos,
    },
    /// At least `count` enemy units converted during the mission.
    ConvertUnit {
        count: u32,
    },
    /// At least `count` repairs made during the mission.
    RepairBuilding {
        count: u32,
    },
    /// No Goat, Coin or Ruin is left on any of `tiles`.
    CollectPickups {
        tiles: Vec<TilePos>,
    },
    /// At least `count` techs of `age` researched.
    TechsResearched {
        age: Age,
        count: u32,
    },
    /// A building of `player`'s of `kind` has been in sight.
    SeeBuilding {
        player: PlayerId,
        kind: BuildingKind,
    },
    /// `player` is out of the game (REQUIREMENTS.md §13.6).
    PlayerDefeated {
        player: PlayerId,
    },
    AnyOf(Vec<ObjectiveKind>),
    AllOf(Vec<ObjectiveKind>),
    /// The mission script has set the goal `key` (`crate::script`).
    Script {
        key: u32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnitFilter {
    Hero,
    Kind(UnitKind),
    Any,
}

/// Units that appear during the mission, once, at the start of player 0's turn.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spawn {
    pub when: SpawnWhen,
    pub player: PlayerId,
    /// Each placed on the nearest free tile to its position, at full HP.
    pub units: Vec<(UnitKind, TilePos)>,
    /// Index into the player's scripted groups.
    #[serde(default)]
    pub group: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpawnWhen {
    /// From the start of this round.
    Round(u32),
    /// Once this objective (by index) has been met.
    ObjectiveMet(usize),
    All(Vec<SpawnWhen>),
    Any(Vec<SpawnWhen>),
}

/// What the engine keeps of a mission during play (`MatchConfig::mission`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissionRules {
    pub id: String,
    pub objectives: Vec<Objective>,
    pub spawns: Vec<Spawn>,
    pub start_hp: Vec<(TilePos, u32)>,
    /// Per player.
    pub seats: Vec<SeatRules>,
    #[serde(default, deserialize_with = "crate::serial::before_scripts")]
    pub script: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatRules {
    pub resources: Option<ResourceCost>,
    pub controller: Controller,
    #[serde(default, deserialize_with = "crate::serial::before_scripts")]
    pub age: Option<Age>,
    #[serde(default, deserialize_with = "crate::serial::before_scripts")]
    pub techs: Vec<TechId>,
    #[serde(default, deserialize_with = "crate::serial::before_scripts")]
    pub switches: Option<SeatSwitches>,
}

impl MissionRules {
    /// Whether the mission ends on its objectives (some are primary) rather than by the
    /// victory condition.
    pub fn has_goals(&self) -> bool {
        self.objectives
            .iter()
            .any(|o| o.role == ObjectiveRole::Primary)
    }
}

impl MissionFile {
    /// The match this mission plays. `match_id` seeds nothing in the rules; the AI uses it.
    pub fn match_config(&self, match_id: u64) -> MatchConfig {
        let mode = if self.freeplay {
            MatchMode::SinglePlayerScenario
        } else {
            MatchMode::Tutorial {
                mission: self.id.clone(),
            }
        };
        let player_configs = self
            .players
            .iter()
            .map(|p| {
                let (is_ai, personality, difficulty) = match &p.controller {
                    Controller::Human => (false, None, None),
                    Controller::Ai {
                        personality,
                        difficulty,
                    } => (true, Some(*personality), Some(*difficulty)),
                    Controller::Dormant | Controller::Scripted { .. } | Controller::Script => {
                        (true, None, None)
                    }
                };
                PlayerConfig {
                    civ: p.civ,
                    is_ai,
                    personality,
                    difficulty,
                    ai_cheats: Default::default(),
                    team: p.team,
                    start_position: None,
                }
            })
            .collect();
        MatchConfig {
            match_id,
            seed: self.seed,
            mode,
            map_id: Some(MapId::new(&self.map)),
            map_seed: 0,
            player_configs,
            starting_age: self.starting_age,
            victory_condition: self.victory,
            blackmap: self.blackmap,
            fog_of_war: self.fog_of_war,
            heroes_enabled: self.heroes,
            civ_specials: self.civ_specials,
            random_events: self.random_events,
            bonus_units: false,
            garrison_bonus: false,
            building_attacks: false,
            tc_walls: false,
            wrap_map: false,
            hero_conversion: false,
            experiments: ExperimentFlags::EMPTY,
            // The original's player always moves first in its missions.
            first_player: self.script.as_ref().map(|_| PlayerId(0)),
            mission: Some(MissionRules {
                id: self.id.clone(),
                objectives: self.objectives.clone(),
                spawns: self.spawns.clone(),
                start_hp: self.start_hp.clone(),
                seats: self
                    .players
                    .iter()
                    .map(|p| SeatRules {
                        resources: p.resources,
                        controller: p.controller.clone(),
                        age: p.age,
                        techs: p.techs.clone(),
                        switches: p.switches.clone(),
                    })
                    .collect(),
                script: self.script.clone(),
            }),
        }
    }
}
