use super::{PlayerId, UnitId};
use crate::data::map::TilePos;
use crate::data::tech::MatchupTarget;
use crate::data::{AgeSet, UnitKind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UnitInstance {
    pub id: UnitId,
    pub kind: UnitKind,
    pub owner: PlayerId,
    /// 0..=100.
    pub hp: u32,
    /// `None` while embarked.
    pub pos: Option<TilePos>,
    /// Union of the `ages` of every form this unit has had (ARCHITECTURE.md §8.7).
    pub age_bits: AgeSet,
    pub battles_entered: u8,
    pub has_moved: bool,
    pub has_acted: bool,
    /// Move points for this turn's one move. A move sets them to 0 (any rest is lost); they are
    /// refilled at the owner's StartOfTurn, and by a move power, which allows a second move
    /// (REQUIREMENTS.md §7.8, §8.1).
    pub move_points: u32,
    /// Cleared, with +50 HP, at the owner's next StartOfTurn (REQUIREMENTS.md §7.6).
    pub is_newly_trained: bool,
    pub carried_relic: bool,
    pub transport_passengers: Vec<UnitId>,
    pub embarked_in: Option<UnitId>,
    /// The hero-power modifier on this unit, if any. A new power replaces it (values are
    /// assigned, not added); EndTurn removes it (REQUIREMENTS.md §8.1).
    pub stat_mod: Option<StatMod>,
}

/// A hero power's ATK / DEF / move / range modifier on one unit (ARCHITECTURE.md §8.4).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StatMod {
    pub atk_pct: i32,
    pub def_pct: i32,
    pub move_delta: i32,
    pub range_delta: i32,
    /// `atk_pct` applies only against this target.
    pub vs: Option<MatchupTarget>,
    /// The hero and power that set it, for the battle breakdown.
    pub hero: UnitId,
    pub power_index: u8,
}
