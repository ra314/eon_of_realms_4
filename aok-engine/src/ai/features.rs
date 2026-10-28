//! A state as a fixed vector of numbers, from one player's side (ARCHITECTURE.md §14.7). The
//! evaluation is a weighted sum of these; a learned evaluator would read the same vector.

use super::influence::Threat;
use super::values::{building_value, unit_value};
use crate::data::GameData;
use crate::data::building::BuildingKind;
use crate::data::unit::{Ability, MAX_HP};
use crate::mutation::turn::REST_HP;
use crate::state::{GameState, PlayerId, VisibilityState};
use crate::systems::income::calculate_turn_income;
use serde::{Deserialize, Serialize};

/// Resource amounts are divided by this, so features are of order 1–100.
const SCALE: f32 = 100.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Feature {
    /// Own combat units' worth (cost × HP).
    OwnArmy,
    /// Own Villagers.
    OwnVillagers,
    /// Own non-combat units other than Villagers (Monks): worth.
    OwnSupport,
    /// Enemy combat units the AI can see: worth.
    EnemyArmy,
    /// Enemy non-combat units the AI can see: worth.
    EnemyCivilians,
    /// Own buildings' worth (cost × HP, Town Centers and Castles doubled).
    OwnBuildings,
    /// Enemy buildings the AI knows of: worth.
    EnemyBuildings,
    /// Own Town Centers and Castles: what keeps the player in the game.
    OwnAnchors,
    /// Enemy Town Centers and Castles the AI knows of.
    EnemyAnchors,
    FoodIncome,
    GoldIncome,
    /// Banked food and gold.
    Food,
    Gold,
    Techs,
    /// 0 Dark to 3 Imperial.
    Age,
    /// A tech or Age Up paid for and not yet done.
    PendingResearch,
    PendingAgeUp,
    /// Units the cap still allows.
    UnitCapRoom,
    /// Own units' worth at risk from the enemies in reach (§14.6).
    Exposure,
    /// Enemy units' worth at risk from own units in reach: the other side of `Exposure`.
    EnemyExposure,
    /// Tiles the team has seen at some time, in hundreds: scouting finds the enemy.
    Explored,
    /// Tiles in the team's sight now, in hundreds.
    InSight,
    /// Relics held in own Churches or carried by own Monks.
    Relics,
    /// Opponents eliminated.
    EnemiesDefeated,
    /// 1 when the player itself is eliminated.
    Defeated,
    /// Own units' worth to be regained by resting next turn start: those on a working building
    /// get +20 HP (REQUIREMENTS.md §7.10). Last, so `aok-rl` keeps encoding the first 25.
    Resting,
}

impl Feature {
    pub const ALL: [Feature; 26] = [
        Feature::OwnArmy,
        Feature::OwnVillagers,
        Feature::OwnSupport,
        Feature::EnemyArmy,
        Feature::EnemyCivilians,
        Feature::OwnBuildings,
        Feature::EnemyBuildings,
        Feature::OwnAnchors,
        Feature::EnemyAnchors,
        Feature::FoodIncome,
        Feature::GoldIncome,
        Feature::Food,
        Feature::Gold,
        Feature::Techs,
        Feature::Age,
        Feature::PendingResearch,
        Feature::PendingAgeUp,
        Feature::UnitCapRoom,
        Feature::Exposure,
        Feature::EnemyExposure,
        Feature::Explored,
        Feature::InSight,
        Feature::Relics,
        Feature::EnemiesDefeated,
        Feature::Defeated,
        Feature::Resting,
    ];
    pub const COUNT: usize = Self::ALL.len();
}

#[derive(Clone, Debug, PartialEq)]
pub struct Features {
    pub values: [f32; Feature::COUNT],
}

impl Features {
    pub fn get(&self, f: Feature) -> f32 {
        self.values[f as usize]
    }

    fn add(&mut self, f: Feature, v: f32) {
        self.values[f as usize] += v;
    }
}

/// The features of `belief` (the AI's view, §14.3) for `player`. The threat both ways is
/// computed on `belief` itself, so a simulated kill also removes the danger it posed.
pub fn extract_features(belief: &GameState, data: &GameData, player: PlayerId) -> Features {
    let threat = Threat::compute(belief, data, player);
    let posed = Threat::posed_by(belief, data, player);
    let mut f = Features {
        values: [0.0; Feature::COUNT],
    };
    let p = belief.player(player);
    let mut own_units = 0u32;
    for u in belief.units.values() {
        let rec = &data.units[&u.kind];
        let value = unit_value(belief, data, u) / SCALE;
        if u.owner == player {
            own_units += 1;
            if rec.abilities.contains(Ability::Build) {
                f.add(Feature::OwnVillagers, 1.0);
            } else if rec.combat_unit {
                f.add(Feature::OwnArmy, value);
            } else {
                f.add(Feature::OwnSupport, value);
            }
            if let Some(pos) = u.pos {
                f.add(
                    Feature::Exposure,
                    value * threat.risk(pos, rec.defense_stat),
                );
            }
            if u.carried_relic {
                f.add(Feature::Relics, 1.0);
            }
            let rests = u
                .pos
                .and_then(|p| belief.building_at(p))
                .is_some_and(|b| b.is_working());
            if rests && u.hp < MAX_HP && !u.is_newly_trained {
                let regained = REST_HP.min(MAX_HP - u.hp) as f32;
                f.add(Feature::Resting, value * regained / u.hp.max(1) as f32);
            }
        } else if !belief.are_friendly(u.owner, player) {
            if rec.combat_unit {
                f.add(Feature::EnemyArmy, value);
            } else {
                f.add(Feature::EnemyCivilians, value);
            }
            if let Some(pos) = u.pos {
                f.add(
                    Feature::EnemyExposure,
                    value * posed.risk(pos, rec.defense_stat),
                );
            }
        }
    }
    for b in belief.buildings.values() {
        let value = building_value(data, b) / SCALE;
        let anchor = matches!(b.kind, BuildingKind::TownCenter | BuildingKind::Castle);
        if b.owner == player {
            f.add(Feature::OwnBuildings, value);
            if anchor {
                f.add(Feature::OwnAnchors, 1.0);
            }
            if b.has_relic && b.is_working() {
                f.add(Feature::Relics, 1.0);
            }
        } else if !belief.are_friendly(b.owner, player) {
            f.add(Feature::EnemyBuildings, value);
            if anchor {
                f.add(Feature::EnemyAnchors, 1.0);
            }
        }
    }
    let vis = &belief.visibility[&belief.team_of(player)];
    for t in &vis.tiles {
        match t {
            VisibilityState::Visible => {
                f.add(Feature::InSight, 0.01);
                f.add(Feature::Explored, 0.01);
            }
            VisibilityState::FogOfWar => f.add(Feature::Explored, 0.01),
            VisibilityState::Blackmap => {}
        }
    }
    let income = calculate_turn_income(belief, data, player);
    f.add(Feature::FoodIncome, income.food as f32 / SCALE);
    f.add(Feature::GoldIncome, income.gold as f32 / SCALE);
    f.add(Feature::Food, p.food as f32 / SCALE);
    f.add(Feature::Gold, p.gold as f32 / SCALE);
    f.add(Feature::Techs, p.researched_techs.len() as f32);
    f.add(Feature::Age, p.age.index() as f32);
    if let Some(pending) = &p.pending_research {
        let age_up = matches!(pending.kind, crate::state::PendingKind::AgeAdvance);
        f.add(
            if age_up {
                Feature::PendingAgeUp
            } else {
                Feature::PendingResearch
            },
            1.0,
        );
    }
    f.add(
        Feature::UnitCapRoom,
        p.unit_cap.saturating_sub(own_units) as f32,
    );
    for q in &belief.players {
        if q.defeated_round.is_some() {
            if q.id == player {
                f.add(Feature::Defeated, 1.0);
            } else if !belief.are_friendly(q.id, player) {
                f.add(Feature::EnemiesDefeated, 1.0);
            }
        }
    }
    f
}
