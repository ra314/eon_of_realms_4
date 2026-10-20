//! Unit records (REQUIREMENTS.md §7, ARCHITECTURE.md §4.2).

use super::{AgeSet, CivId, Experiment, Flag, FlagSet, UnitKind};
use serde::{Deserialize, Serialize};

/// All units and buildings share one max HP.
pub const MAX_HP: u32 = 100;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UnitRecord {
    pub kind: UnitKind,
    /// Ages the unit is available in; drives promotion (REQUIREMENTS.md §3.3).
    pub ages: AgeSet,
    pub speed: u8,
    /// Fixed base range; never derived at runtime.
    pub attack_range: u8,
    /// 0 for heroes: their stats come from `CivRecord::hero_age_stats`.
    pub attack_stat: u32,
    /// 0 for heroes.
    pub defense_stat: u32,
    /// 0 for heroes: their cost comes from `CivRecord::hero_age_stats`.
    pub cost_food: u32,
    pub cost_gold: u32,
    pub sight: u8,
    /// Combat type for the matchup table and tech targets (REQUIREMENTS.md §9.5).
    pub unit_type: UnitType,
    pub abilities: FlagSet<Ability>,
    pub promoted_unit: Option<UnitKind>,
    pub category: UnitCategory,
    /// A ROM `CombatUnit`. Against a striker that is not one, the defender's DEF % is 0
    /// (REQUIREMENTS.md §9.4). False for Villagers and Monks (REQUIREMENTS.md §19 #18).
    pub combat_unit: bool,
    /// Base conversion %: Monk 20, Elite Monk 40, else 0.
    pub convert_rate: u8,
    /// HP per heal: Monk 20, Elite Monk 30, else 0.
    pub heal_amount: u8,
    /// Heroes, Monks, mercenaries and civ special units.
    pub unconvertible: bool,
    /// Trainable only once researched `UnlockUnit` effects give it 2 points.
    pub locked: bool,
    pub is_mercenary: bool,
    pub is_hero: bool,
    /// One of the eight bonus units: trainable only with `MatchConfig.bonus_units`
    /// (REQUIREMENTS.md §18 #21).
    pub bonus_unit: bool,
    pub civ_exclusive: Option<CivId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub experiment: Option<Experiment>,
}

/// Combat type. Villagers and Monks fight as `Inf` (REQUIREMENTS.md §7.1). Tech effects and
/// civ cost deltas that name a "category" in the ROM (`cat=INF`) mean this type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum UnitType {
    Inf,
    Rgd,
    Cav,
    Siege,
}

/// What the unit is, as opposed to how it fights (`UnitType`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum UnitCategory {
    Infantry,
    Cavalry,
    Ranged,
    Siege,
    Naval,
    Villager,
    Monk,
}

/// REQUIREMENTS.md §7.4.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Ability {
    AntiCavalry,
    BuildingsOnly,
    Build,
    CausesFear,
    Convert,
    DesertCharge,
    FirstStrike,
    FishingNet,
    Frenzy,
    Heal,
    HeroPowers,
    ImprovedConvert,
    ImprovedHeal,
    #[serde(rename = "MIN_RANGE_2")]
    MinRange2,
    NoCounterattack,
    NoMoveAndAttack,
    PlainsCharge,
    RelicCapture,
    RapidFire,
    ScaresHorses,
    Scout,
    SeasonedVeteran,
    Skirmish,
    Transport,
    UnitsOnly,
    Volley,
    Woodsman,
    Zeal,
}

impl Flag for Ability {
    const ALL: &'static [Self] = &[
        Self::AntiCavalry,
        Self::BuildingsOnly,
        Self::Build,
        Self::CausesFear,
        Self::Convert,
        Self::DesertCharge,
        Self::FirstStrike,
        Self::FishingNet,
        Self::Frenzy,
        Self::Heal,
        Self::HeroPowers,
        Self::ImprovedConvert,
        Self::ImprovedHeal,
        Self::MinRange2,
        Self::NoCounterattack,
        Self::NoMoveAndAttack,
        Self::PlainsCharge,
        Self::RelicCapture,
        Self::RapidFire,
        Self::ScaresHorses,
        Self::Scout,
        Self::SeasonedVeteran,
        Self::Skirmish,
        Self::Transport,
        Self::UnitsOnly,
        Self::Volley,
        Self::Woodsman,
        Self::Zeal,
    ];
    fn bit(self) -> u32 {
        1 << self as u32
    }
}

pub type AbilitySet = FlagSet<Ability>;
