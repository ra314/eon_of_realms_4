use super::{BuildingId, PlayerId};
use crate::data::UnitKind;
use crate::data::building::BuildingKind;
use crate::data::map::TilePos;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BuildingInstance {
    pub id: BuildingId,
    pub kind: BuildingKind,
    pub owner: PlayerId,
    /// 0..=100; 0 = destroyed.
    pub hp: u32,
    /// Anchor: for 2×2 buildings, the tile whose left, upper and upper-left neighbours complete
    /// the footprint (`MapState::footprint`).
    pub pos: TilePos,
    /// Church only; at most one relic (REQUIREMENTS.md §10.2).
    pub has_relic: bool,
    /// `Some` only for Markets from the Feudal Age on.
    pub market_offer: Option<MarketOffer>,
    /// Town building → its TC; Farm → its Mill (ARCHITECTURE.md §19.2).
    pub anchor_id: Option<BuildingId>,
    /// False while unfinished: no income, training or research (REQUIREMENTS.md §5.4c).
    pub is_complete: bool,
    /// Blocks completion in the turn of placement.
    pub placed_this_turn: bool,
    /// False after its anchor was destroyed (REQUIREMENTS.md §5.6).
    pub is_active: bool,
    /// Fired its shot this turn (building attacks option, REQUIREMENTS.md §9.6).
    pub has_fired: bool,
    /// Town Center wall levels bought, 0..=`WALL_MAX_LEVEL` (REQUIREMENTS.md §5.12).
    pub wall_level: u8,
    /// Placed by a map with `idle_buildings` (REQUIREMENTS.md §13.2): it stands and works for
    /// the units on it (DEF bonus, resting), but trains and researches nothing.
    pub idle: bool,
}

impl BuildingInstance {
    /// Completed and active: earns, trains, researches and gives its tile DEF bonus.
    pub fn is_working(&self) -> bool {
        self.is_complete && self.is_active
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MarketOffer {
    pub units: [UnitKind; 3],
}
